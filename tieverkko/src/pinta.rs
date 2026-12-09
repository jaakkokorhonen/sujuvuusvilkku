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

/// Katselimen piirtotaso käyttäjän 9.12.2026 hyväksymän taulukon mukaan, ensimmäinen osuva: pururata; track ajopolkuna;
/// path päällystettynä, pyöräily sallittuna (bicycle=designated tai yes) tai polkuna; muut päällystettyinä asfalttina,
/// päällystämättöminä sorana ja ilman pintaa tuntemattomana. Penger (embankment=yes ilman tunnettua pintaa) piirretään
/// polkuna käyttäjän 9.12.2026 tarkennuksen mukaan. Reitti tai latu on erillinen lisäkaista.
pub fn taso(highway: &str, pinta: &str, bicycle: Option<&str>) -> &'static str {
    if pinta == "pururata" { return "pururata"; }
    if pinta == "penger" && !matches!(highway, "track" | "path") { return "polku"; }
    if highway == "track" { return "ajopolku"; }
    if highway == "path" {
        if pinta == "asfaltti" { return "polku-paallystetty"; }
        if matches!(bicycle, Some("designated" | "yes")) { return "polku-pyora"; }
        return "polku";
    }
    match pinta { "asfaltti" => "asfaltti", "hiekka" => "sora", _ => "tuntematon" }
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
      u AS (SELECT id, unnest(refs) r, generate_subscripts(refs, 1) i FROM w),
      rj AS (SELECT unnest(refs) wid, unnest(ref_types) t, tags['route'] || ':' || coalesce(tags['name'], '') rn FROM ST_ReadOSM({p})
        WHERE kind='relation' AND tags['route'] IN ('hiking','foot','walking','running','fitness_trail','piste')),
      rel AS (SELECT wid, string_agg(DISTINCT rn, ';') rn FROM rj WHERE t='way' GROUP BY wid)
      SELECT w.id, w.tags['highway'], w.tags['surface'], w.tags['embankment'], w.tags['name'],
        string_agg(n.lon::VARCHAR || ' ' || n.lat::VARCHAR, ',' ORDER BY u.i),
        w.tags['bicycle'], w.tags['tracktype'], w.tags['piste:type'], any_value(rel.rn)
      FROM w JOIN u ON u.id = w.id JOIN n ON n.id = u.r LEFT JOIN rel ON rel.wid = w.id
      GROUP BY w.id, w.tags HAVING count(*) >= 2 ORDER BY w.id");
    let mut st = con.prepare(&sql).unwrap();
    let mut maarat: std::collections::BTreeMap<&str, usize> = Default::default();
    let o = |r: &duckdb::Row, i| r.get::<_, Option<String>>(i);
    let fs: Vec<serde_json::Value> = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, o(r, 2)?, o(r, 3)?, o(r, 4)?,
        r.get::<_, String>(5)?, o(r, 6)?, o(r, 7)?, o(r, 8)?, o(r, 9)?))).unwrap()
        .map(|x| {
            let (id, h, s, e, nm, c, bi, tt, piste, rel) = x.unwrap();
            let l = luokka(s.as_deref(), e.as_deref(), nm.as_deref());
            let t = taso(&h, l, bi.as_deref());
            let reitti = piste.is_some() || rel.is_some();
            *maarat.entry(t).or_default() += 1;
            if reitti { *maarat.entry("reitti (lisäkaista)").or_default() += 1; }
            let coords: Vec<[f64; 2]> = c.split(',').map(|p| { let mut it = p.split(' ').map(|v| v.parse::<f64>().unwrap()); [it.next().unwrap(), it.next().unwrap()] }).collect();
            serde_json::json!({ "type": "Feature",
                "properties": { "osm_id": id, "highway": h, "surface": s, "embankment": e, "name": nm, "pinta": l, "taso": t,
                    "reitti": reitti, "bicycle": bi, "tracktype": tt, "piste_type": piste, "relaatio": rel },
                "geometry": { "type": "LineString", "coordinates": coords } })
        }).collect();
    let n = fs.len();
    std::fs::write(ulos, serde_json::to_string(&serde_json::json!({ "type": "FeatureCollection", "features": fs })).unwrap()).unwrap();
    for (l, m) in &maarat { eprintln!("{l} {m}"); }
    eprintln!("yhteensä {n} tietä, {}", ulos.display());
}

#[cfg(test)]
mod tests {
    use super::{luokka, taso};
    #[test]
    fn tasot() {
        assert_eq!(taso("footway", "asfaltti", None), "asfaltti");
        assert_eq!(taso("steps", "asfaltti", None), "asfaltti");
        assert_eq!(taso("cycleway", "hiekka", None), "sora");
        assert_eq!(taso("footway", "penger", None), "polku");
        assert_eq!(taso("path", "hiekka", None), "polku");
        assert_eq!(taso("path", "tuntematon", Some("no")), "polku");
        assert_eq!(taso("path", "hiekka", Some("designated")), "polku-pyora");
        assert_eq!(taso("path", "tuntematon", Some("yes")), "polku-pyora");
        assert_eq!(taso("path", "pururata", None), "pururata");
        assert_eq!(taso("track", "hiekka", None), "ajopolku");
        assert_eq!(taso("path", "asfaltti", Some("designated")), "polku-paallystetty");
        assert_eq!(taso("pedestrian", "tuntematon", None), "tuntematon");
    }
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
