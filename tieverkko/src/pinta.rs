//! Kehitysnäkymän sivutiedosto: OSM-teiden pinta kävely- ja juoksuverkon väritystä varten, F8.
//! Pintatieto ei kuulu tieverkon tuotantoformaattiin, joten se kirjoitetaan erilliseen GeoJSON-tiedostoon,
//! jonka kehitys-verkko.html piirtää. Ajo: tieverkko pinta LAHDEKANSIO ULOS.geojson, jossa LAHDEKANSIO sisältää
//! tiedoston geofabrik/finland-latest.osm.pbf. Ei verkkolatauksia eikä rajausta: lähde on jo valmiiksi rajattu.
use std::path::Path;

/// Kävely- ja juoksuverkon tietyypit, joille pinta piirretään; osm.rs NONMOTOR ilman ylityksiä ja laitureita.
pub const TYYPIT: [&str; 7] = ["footway", "cycleway", "path", "pedestrian", "steps", "track", "bridleway"];

/// Pintaluokka OSM-tageista. Pururata ensin, koska sen pinta voi puuttua ja nimi kertoo sen.
/// Sitten surface-luokka, ja ilman tunnettua surfacea penger (embankment=yes).
pub fn luokka(surface: Option<&str>, embankment: Option<&str>, name: Option<&str>) -> &'static str {
    let s = surface.unwrap_or("");
    if matches!(s, "woodchips" | "bark") || name.is_some_and(|n| n.to_lowercase().contains("pururata")) { return "pururata"; }
    if matches!(s, "asphalt" | "paved" | "concrete" | "paving_stones") { return "asfaltti"; }
    if matches!(s, "gravel" | "fine_gravel" | "compacted" | "unpaved" | "dirt" | "ground" | "sand") { return "hiekka"; }
    if embankment == Some("yes") { return "penger"; }
    "tuntematon"
}

fn q(s: &str) -> String { format!("'{}'", s.replace('\'', "''")) }

pub fn pinta(lahde: &Path, ulos: &Path) {
    let pbf = lahde.join("geofabrik").join("finland-latest.osm.pbf");
    if !pbf.is_file() { eprintln!("pbf puuttuu: {}", pbf.display()); std::process::exit(1); }
    let con = duckdb::Connection::open_in_memory().unwrap();
    con.execute_batch("INSTALL spatial; LOAD spatial").unwrap();
    let p = q(&pbf.to_string_lossy());
    let hw = TYYPIT.iter().map(|t| q(t)).collect::<Vec<_>>().join(",");
    let sql = format!("WITH w AS (SELECT id, refs, tags FROM ST_ReadOSM({p}) WHERE kind='way' AND tags['highway'] IN ({hw})),
      n AS (SELECT id, lon, lat FROM ST_ReadOSM({p}) WHERE kind='node' AND id IN (SELECT unnest(refs) FROM w)),
      u AS (SELECT id, unnest(refs) r, generate_subscripts(refs, 1) i FROM w)
      SELECT w.id, w.tags['highway'], w.tags['surface'], w.tags['embankment'], w.tags['name'],
        string_agg(n.lon::VARCHAR || ' ' || n.lat::VARCHAR, ',' ORDER BY u.i)
      FROM w JOIN u ON u.id = w.id JOIN n ON n.id = u.r
      GROUP BY w.id, w.tags HAVING count(*) >= 2 ORDER BY w.id");
    let mut st = con.prepare(&sql).unwrap();
    let mut maarat: std::collections::BTreeMap<&str, usize> = Default::default();
    let fs: Vec<serde_json::Value> = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?,
        r.get::<_, Option<String>>(3)?, r.get::<_, Option<String>>(4)?, r.get::<_, String>(5)?))).unwrap()
        .map(|x| {
            let (id, h, s, e, nm, c) = x.unwrap();
            let l = luokka(s.as_deref(), e.as_deref(), nm.as_deref());
            *maarat.entry(l).or_default() += 1;
            let coords: Vec<[f64; 2]> = c.split(',').map(|p| { let mut it = p.split(' ').map(|v| v.parse::<f64>().unwrap()); [it.next().unwrap(), it.next().unwrap()] }).collect();
            serde_json::json!({ "type": "Feature",
                "properties": { "osm_id": id, "highway": h, "surface": s, "embankment": e, "name": nm, "pinta": l },
                "geometry": { "type": "LineString", "coordinates": coords } })
        }).collect();
    let n = fs.len();
    std::fs::write(ulos, serde_json::to_string(&serde_json::json!({ "type": "FeatureCollection", "features": fs })).unwrap()).unwrap();
    for (l, m) in &maarat { eprintln!("{l} {m}"); }
    eprintln!("yhteensä {n} tietä, {}", ulos.display());
}

#[cfg(test)]
mod tests {
    use super::luokka;
    #[test]
    fn pintaluokat() {
        assert_eq!(luokka(Some("asphalt"), None, None), "asfaltti");
        assert_eq!(luokka(Some("paving_stones"), Some("yes"), None), "asfaltti");
        assert_eq!(luokka(Some("fine_gravel"), None, None), "hiekka");
        assert_eq!(luokka(Some("ground"), None, None), "hiekka");
        assert_eq!(luokka(None, Some("yes"), None), "penger");
        assert_eq!(luokka(Some("woodchips"), None, None), "pururata");
        assert_eq!(luokka(Some("gravel"), None, Some("Paloheinän Pururata")), "pururata");
        assert_eq!(luokka(None, None, Some("Kuninkaantammentie")), "tuntematon");
    }
}
