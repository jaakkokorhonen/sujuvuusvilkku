//! Alikomento taajama-alue: taajama-alue Digiroadin nopeusrajoituksista. Korvaa skriptin scripts/taajama-alue.py.
//! Tieliikennelaki 729/2018 9 §: taajamassa 50 km/h ja taajaman ulkopuolella 80 km/h, jos liikennemerkillä ei ole
//! osoitettu muuta. Alue muodostetaan teistä, joiden nopeusrajoitus on enintään 50 km/h. Päätös 5.12.2026,
//! tietomalli.md, osio Segmentti tieverkossa. Tieverkon muodostus käyttää nykyään Digiroadin tasoa
//! digiroad:dr_taajama_alueet, tietomalli.md osio Nopeusrajoitus.
//! Ajo: tieverkko taajama-alue DIGIROAD_KANSIO ULOS.geojson
//! DIGIROAD_KANSIO sisältää tiedostot **/DR_NOPEUSRAJOITUS.shp. Lisenssi CC BY 4.0, Source: Fintraffic, digitraffic.fi.
use geos::{Geom, Geometry};
use serde_json::{json, Value};
use std::path::Path;

const KUNNAT: [(i64, &str); 4] = [(91, "Helsinki"), (49, "Espoo"), (92, "Vantaa"), (322, "Kemiönsaari")];
const PUSKURI_M: f64 = 50.0; // oletus ilman lähdettä, tulos hyväksytty 5.12.2026
const YKSINKERTAISTUS_M: f64 = 5.0; // oletus ilman lähdettä, pienentää tiedostoa

fn shp(d: &Path, v: &mut Vec<String>) {
    for e in std::fs::read_dir(d).unwrap().filter_map(|e| e.ok()) {
        let p = e.path();
        if p.is_dir() { shp(&p, v); } else if p.file_name().unwrap() == "DR_NOPEUSRAJOITUS.shp" { v.push(p.to_string_lossy().to_string()); }
    }
}

/// Rengas lon,lat-pareiksi kuuden desimaalin tarkkuudella, ulkokehä vastapäivään ja aukot myötäpäivään, RFC 7946.
fn rengas(g: &Geometry, tr: &proj::Proj, ulko: bool) -> Value {
    let cs = g.get_coord_seq().unwrap();
    let mut p: Vec<(f64, f64)> = (0..cs.size().unwrap()).map(|i| {
        let (x, y) = tr.convert((cs.get_x(i).unwrap(), cs.get_y(i).unwrap())).unwrap();
        ((x * 1e6).round() / 1e6, (y * 1e6).round() / 1e6)
    }).collect();
    let a: f64 = p.windows(2).map(|w| w[0].0 * w[1].1 - w[1].0 * w[0].1).sum();
    if (a > 0.0) != ulko { p.reverse(); }
    Value::Array(p.into_iter().map(|(x, y)| json!([x, y])).collect())
}

fn polygoni(g: &Geometry, tr: &proj::Proj) -> Value {
    let mut r = vec![rengas(&g.get_exterior_ring().unwrap().clone(), tr, true)];
    for i in 0..g.get_num_interior_rings().unwrap() { r.push(rengas(&g.get_interior_ring_n(i as u32).unwrap().clone(), tr, false)); }
    Value::Array(r)
}

pub fn taajama_alue(a: &[String]) {
    let mut files = vec![];
    shp(Path::new(&a[0]), &mut files);
    files.sort();
    let con = duckdb::Connection::open_in_memory().unwrap();
    con.execute_batch("INSTALL spatial; LOAD spatial").unwrap();
    let tr = proj::Proj::new_known_crs("EPSG:3067", "EPSG:4326", None).unwrap();
    let mut viivat: Vec<Vec<Geometry>> = KUNNAT.iter().map(|_| vec![]).collect();
    for f in &files {
        let mut st = con.prepare("SELECT KUNTAKOODI::BIGINT, ST_AsWKB(ST_Force2D(geom)) FROM ST_Read(?) WHERE ARVO <= 50 AND ST_NPoints(geom) > 1").unwrap();
        for r in st.query_map([f], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Vec<u8>>(1)?))).unwrap() {
            let (k, wkb) = r.unwrap();
            if let Some(i) = KUNNAT.iter().position(|x| x.0 == k) { viivat[i].push(Geometry::new_from_wkb(&wkb).unwrap()); }
        }
    }
    let mut feats = vec![];
    let mut yhteenveto = vec![];
    for (i, (k, nimi)) in KUNNAT.iter().enumerate() {
        let puskurit: Vec<Geometry> = viivat[i].iter().map(|l| l.buffer(PUSKURI_M, 16).unwrap()).collect();
        let g = Geometry::create_geometry_collection(puskurit).unwrap().unary_union().unwrap();
        let osat: Vec<Geometry> = (0..g.get_num_geometries().unwrap()).map(|j| g.get_geometry_n(j).unwrap().clone()).collect();
        let tayt: Vec<Geometry> = osat.iter().map(|p| Geometry::create_polygon(p.get_exterior_ring().unwrap().clone(), vec![]).unwrap()).collect();
        let g = Geometry::create_multipolygon(tayt).unwrap().buffer(0.0, 16).unwrap().topology_preserve_simplify(YKSINKERTAISTUS_M).unwrap();
        let polys: Vec<Value> = (0..g.get_num_geometries().unwrap()).map(|j| polygoni(&g.get_geometry_n(j).unwrap().clone(), &tr)).collect();
        let geom = if g.geometry_type() == geos::GeometryTypes::Polygon { json!({"type": "Polygon", "coordinates": polys[0]}) } else { json!({"type": "MultiPolygon", "coordinates": polys}) };
        yhteenveto.push(format!("'{nimi}': {}", geom["coordinates"].as_array().unwrap().len()));
        feats.push(json!({"type": "Feature", "geometry": geom, "properties": {"kunta": nimi, "KUNTAKOODI": k, "nopeusrajoitus": 50}}));
    }
    let out = json!({"type": "FeatureCollection", "properties": {
        "kuvaus": format!("Taajama-alue: Digiroad 2/2026 nopeusrajoitukset ARVO <= 50 km/h, puskuri {} m, aukot täytetty, yksinkertaistus {} m. Alueen ulkopuolella oletus 80 km/h, tieliikennelaki 9 §.", PUSKURI_M, YKSINKERTAISTUS_M),
        "lahde": "Source: Fintraffic, digitraffic.fi, license CC 4.0 BY"}, "features": feats});
    std::fs::write(&a[1], out.to_string()).unwrap();
    println!("{} {{{}}}", a[1], yhteenveto.join(", "));
}
