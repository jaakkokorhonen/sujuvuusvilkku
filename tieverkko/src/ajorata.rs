//! Ajoradan reunaviiva kehityskarttaan: Helsingin ajorata-alueet rajattuina alueen rajaan, tiedosto <alue>-ajorata.geojson.
//! Kehitys-verkko.html piirtää ne ohuena beesinä viivana verkon alle. Ajo: tieverkko ajorata LAHDEKANSIO RAJAKANSIO ALUE ULOS.geojson,
//! jossa LAHDEKANSIO sisältää tiedoston tieverkko-lahteet/helsinki-ajorata.json (EPSG:3067) ja RAJAKANSIO tiedoston postinumerot/ALUE-*.geojson
//! (EPSG:4326). Ulos tulee EPSG:4326 ja ominaisuudet alueen_nimi, osan_leveys, materiaali. Ei verkkolatauksia.
use std::path::{Path, PathBuf};

fn q(s: &str) -> String { format!("'{}'", s.replace('\'', "''")) }

/// Alueen rajatiedosto RAJAKANSIO/postinumerot/ALUE-*.geojson.
fn raja_tiedosto(rajat: &Path, alue: &str) -> Option<PathBuf> {
    std::fs::read_dir(rajat.join("postinumerot")).ok()?
        .filter_map(|e| e.ok()).map(|e| e.path())
        .find(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&format!("{alue}-")) && n.ends_with(".geojson")))
}

/// Rajaa ajoradat alueen rajaan ja kirjoittaa ne GeoJSON-tiedostoon EPSG:4326. Ajoradat, jotka eivät leikkaa rajaa, jätetään pois.
pub fn ajorata(lahde: &Path, rajat: &Path, alue: &str, ulos: &Path) {
    let ajorata = lahde.join("tieverkko-lahteet").join("helsinki-ajorata.json");
    if !ajorata.is_file() { eprintln!("ajorata puuttuu: {}", ajorata.display()); std::process::exit(1); }
    let Some(raja) = raja_tiedosto(rajat, alue) else {
        eprintln!("aluetta {alue} ei löytynyt: {}", rajat.join("postinumerot").display());
        std::process::exit(1)
    };
    let con = duckdb::Connection::open_in_memory().unwrap();
    con.execute_batch("LOAD spatial").unwrap();
    let (r, a, u) = (q(&raja.to_string_lossy()), q(&ajorata.to_string_lossy()), q(&ulos.to_string_lossy()));
    // Rajan GeoJSON on EPSG:4326, ajoradat EPSG:3067, joten raja muunnetaan 3067:ksi ennen leikkausta.
    con.execute_batch(&format!("CREATE TEMP TABLE raja AS
        SELECT ST_Transform(ST_Union_Agg(ST_MakeValid(geom)), 'EPSG:4326', 'EPSG:3067', always_xy := true) geom FROM ST_Read({r})")).unwrap();
    if ulos.exists() { std::fs::remove_file(ulos).unwrap(); }
    let n: i64 = con.query_row(&format!("SELECT count(*) FROM ST_Read({a}) a, raja WHERE ST_Intersects(ST_MakeValid(a.geom), raja.geom)"), [], |r| r.get(0)).unwrap();
    con.execute_batch(&format!("COPY (
        SELECT alueen_nimi, osan_leveys::DOUBLE osan_leveys, materiaali,
               ST_Transform(g, 'EPSG:3067', 'EPSG:4326', always_xy := true) geom
        FROM (SELECT a.alueen_nimi, a.osan_leveys, a.materiaali,
                     ST_CollectionExtract(ST_Intersection(ST_MakeValid(a.geom), raja.geom), 3) g
              FROM ST_Read({a}) a, raja WHERE ST_Intersects(ST_MakeValid(a.geom), raja.geom))
        WHERE NOT ST_IsEmpty(g)
    ) TO {u} WITH (FORMAT GDAL, DRIVER 'GeoJSON')")).unwrap();
    eprintln!("ajoradat {alue}: {n} kohdetta leikkaa rajaa, tallennettu {}", ulos.display());
}

#[cfg(test)]
mod tests {
    use super::ajorata;
    use std::path::Path;

    fn kirjoita(p: &Path, s: &str) { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, s).unwrap(); }

    #[test]
    fn rajaa_alueen_rajaan_ja_muuntaa_wgs84() {
        let dir = std::env::temp_dir().join(format!("ajorata-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // Raja EPSG:4326: noin 24.90-24.95 E, 60.20-60.25 N.
        kirjoita(&dir.join("rajat/postinumerot/00430-Testi.geojson"), r#"{"type":"FeatureCollection","features":[{"type":"Feature","properties":{"posti_alue":"00430"},
            "geometry":{"type":"Polygon","coordinates":[[[24.90,60.20],[24.95,60.20],[24.95,60.25],[24.90,60.25],[24.90,60.20]]]}}]}"#);
        // Ajorata EPSG:3067 (ETRS-TM35FIN). Ensimmäinen kohde leikkaa rajan reunan, toinen on rajan ulkopuolella.
        let (x, y) = (385_000.0_f64, 6_678_500.0_f64);
        kirjoita(&dir.join("lahde/tieverkko-lahteet/helsinki-ajorata.json"), &format!(r#"{{"type":"FeatureCollection",
            "crs":{{"type":"name","properties":{{"name":"urn:ogc:def:crs:EPSG::3067"}}}},"features":[
            {{"type":"Feature","properties":{{"alueen_nimi":"Leikkaava","osan_leveys":4.5,"materiaali":"Betonikivi"}},
              "geometry":{{"type":"Polygon","coordinates":[[[{x0},{y0}],[{x1},{y0}],[{x1},{y1}],[{x0},{y1}],[{x0},{y0}]]]}}}},
            {{"type":"Feature","properties":{{"alueen_nimi":"Ulkona","osan_leveys":3.0,"materiaali":"Asfaltti"}},
              "geometry":{{"type":"Polygon","coordinates":[[[{f0},{f0}],[{f1},{f0}],[{f1},{f1}],[{f0},{f1}],[{f0},{f0}]]]}}}}
            ]}}"#,
            x0 = x - 2000.0, x1 = x + 2000.0, y0 = y - 2000.0, y1 = y + 2000.0, f0 = 500_000.0, f1 = 501_000.0));
        let ulos = dir.join("00430-ajorata.geojson");
        ajorata(&dir.join("lahde"), &dir.join("rajat"), "00430", &ulos);
        let s = std::fs::read_to_string(&ulos).unwrap();
        let g: serde_json::Value = serde_json::from_str(&s).unwrap();
        let f = g["features"].as_array().unwrap();
        // Ulkona-kohde jää pois, leikkaava kohde jää ja on rajattu.
        assert_eq!(f.len(), 1, "{s}");
        assert_eq!(f[0]["properties"]["alueen_nimi"], "Leikkaava");
        assert_eq!(f[0]["properties"]["materiaali"], "Betonikivi");
        assert_eq!(f[0]["properties"]["osan_leveys"], 4.5);
        // Koordinaatit WGS84: lon noin 24.9, lat noin 60.2, ja kaikki pisteet rajan sisällä.
        let mut n = 0;
        fn pisteet(v: &serde_json::Value, n: &mut usize) {
            if let Some(a) = v.as_array() {
                if a.len() == 2 && a[0].is_f64() {
                    let (lon, lat) = (a[0].as_f64().unwrap(), a[1].as_f64().unwrap());
                    assert!((24.9 - 1e-6..=24.95 + 1e-6).contains(&lon), "lon {lon}");
                    assert!((60.20 - 1e-6..=60.25 + 1e-6).contains(&lat), "lat {lat}");
                    *n += 1;
                } else { for c in a { pisteet(c, n); } }
            }
        }
        pisteet(&f[0]["geometry"]["coordinates"], &mut n);
        assert!(n >= 4);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
