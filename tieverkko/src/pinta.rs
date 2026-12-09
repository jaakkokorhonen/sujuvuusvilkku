//! Kehitysnäkymän sivutiedosto: OSM-teiden pinta kävely- ja juoksuverkon väritystä varten, F8.
//! Pintatieto ei kuulu tieverkon tuotantoformaattiin, joten se kirjoitetaan erilliseen GeoJSON-tiedostoon,
//! jonka kehitys-verkko.html piirtää. Ajo: tieverkko pinta LAHDEKANSIO ULOS.geojson, jossa LAHDEKANSIO sisältää
//! tiedoston geofabrik/finland-latest.osm.pbf. Ei verkkolatauksia eikä rajausta: lähde on jo valmiiksi rajattu.
use std::path::Path;

/// Kävely- ja juoksuverkon tietyypit, joille pinta piirretään; osm.rs NONMOTOR ilman ylityksiä ja laitureita.
pub const TYYPIT: [&str; 7] = ["footway", "cycleway", "path", "pedestrian", "steps", "track", "bridleway"];

/// Pinnan luokka kuten openstreetmap-carton carto_highway_int_surface, functions.sql rivit 77–88 (commit 104dc51):
/// unpaved, paved tai None. Pururata (woodchips) on carton luettelossa unpaved, eikä carto erota sitä muuten.
pub fn int_surface(surface: Option<&str>) -> Option<&'static str> {
    match surface? {
        "unpaved" | "compacted" | "dirt" | "earth" | "fine_gravel" | "grass" | "grass_paver" | "gravel" | "ground" | "mud" | "pebblestone"
        | "salt" | "sand" | "woodchips" | "clay" | "ice" | "snow" => Some("unpaved"),
        "paved" | "asphalt" | "cobblestone" | "cobblestone:flattened" | "sett" | "concrete" | "concrete:lanes" | "concrete:plates"
        | "paving_stones" | "metal" | "wood" | "unhewn_cobblestone" => Some("paved"),
        _ => None,
    }
}

/// Carton piirtoluokka: highway, mutta path ylennetään kuten carto_path_type, functions.sql rivit 28–39:
/// bicycle=designated cycleway, muuten horse=designated bridleway, muuten path.
pub fn luokka<'a>(highway: &'a str, bicycle: Option<&str>, horse: Option<&str>) -> &'a str {
    if highway != "path" { return highway; }
    if bicycle == Some("designated") { "cycleway" } else if horse == Some("designated") { "bridleway" } else { "path" }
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
      SELECT w.id, w.tags['highway'], w.tags['surface'], w.tags['tracktype'], w.tags['bicycle'], w.tags['horse'], w.tags['name'],
        string_agg(n.lon::VARCHAR || ' ' || n.lat::VARCHAR, ',' ORDER BY u.i)
      FROM w JOIN u ON u.id = w.id JOIN n ON n.id = u.r
      GROUP BY w.id, w.tags HAVING count(*) >= 2 ORDER BY w.id");
    let mut st = con.prepare(&sql).unwrap();
    let mut maarat: std::collections::BTreeMap<String, usize> = Default::default();
    let o = |r: &duckdb::Row, i| r.get::<_, Option<String>>(i);
    let fs: Vec<serde_json::Value> = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, o(r, 2)?, o(r, 3)?, o(r, 4)?, o(r, 5)?,
        o(r, 6)?, r.get::<_, String>(7)?))).unwrap()
        .map(|x| {
            let (id, h, s, tt, bi, ho, nm, c) = x.unwrap();
            let pinta = int_surface(s.as_deref());
            let carto = luokka(&h, bi.as_deref(), ho.as_deref()).to_string();
            *maarat.entry(format!("{carto} {}", pinta.unwrap_or("null"))).or_default() += 1;
            let coords: Vec<[f64; 2]> = c.split(',').map(|p| { let mut it = p.split(' ').map(|v| v.parse::<f64>().unwrap()); [it.next().unwrap(), it.next().unwrap()] }).collect();
            serde_json::json!({ "type": "Feature",
                "properties": { "osm_id": id, "highway": h, "carto": carto, "surface": s, "int_surface": pinta, "tracktype": tt, "name": nm },
                "geometry": { "type": "LineString", "coordinates": coords } })
        }).collect();
    let n = fs.len();
    std::fs::write(ulos, serde_json::to_string(&serde_json::json!({ "type": "FeatureCollection", "features": fs })).unwrap()).unwrap();
    for (l, m) in &maarat { eprintln!("{l} {m}"); }
    eprintln!("yhteensä {n} tietä, {}", ulos.display());
}

#[cfg(test)]
mod tests {
    use super::{int_surface, luokka};
    #[test]
    fn pintaluokat() {
        assert_eq!(int_surface(Some("asphalt")), Some("paved"));
        assert_eq!(int_surface(Some("paving_stones")), Some("paved"));
        assert_eq!(int_surface(Some("fine_gravel")), Some("unpaved"));
        assert_eq!(int_surface(Some("woodchips")), Some("unpaved"));
        assert_eq!(int_surface(Some("bark")), None);
        assert_eq!(int_surface(None), None);
    }
    #[test]
    fn path_ylennys() {
        assert_eq!(luokka("path", Some("designated"), Some("designated")), "cycleway");
        assert_eq!(luokka("path", Some("yes"), Some("designated")), "bridleway");
        assert_eq!(luokka("path", None, None), "path");
        assert_eq!(luokka("footway", Some("designated"), None), "footway");
    }
}
