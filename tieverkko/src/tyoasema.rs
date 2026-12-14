// Työaseman kopio puhelimen segmenttikannasta, vaihe 1 (ei puhelinta).
// Komennot: `tyoasema luo KANTA.db` ja `tyoasema tuo-vienti KANTA.db VIENTI.geojson`.
// Skeema on sama kuin app/sqlite-store.ts:n SCHEMA. Testi vertaa tekstiä sanatarkasti.
// Moduulia ei ole vielä kytketty main.rs:ään; se kytketään erikseen, katso raportti.
#![allow(dead_code)]

use rusqlite::{params, Connection};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::Path;

/// Sama lause kuin app/sqlite-store.ts:n SCHEMA-merkkijono, sanatarkasti.
pub const SEGMENT_SKEEMA: &str = "\nCREATE TABLE IF NOT EXISTS segment (\n  start_node TEXT NOT NULL, end_node TEXT NOT NULL, end_timestamp INTEGER NOT NULL, average_speed REAL NOT NULL, mode TEXT NOT NULL\n);\n";

/// Työaseman kopion lähdetiedot. Ei ole puhelimen skeemassa.
const LAHDE_META_SKEEMA: &str = "CREATE TABLE IF NOT EXISTS lahde_meta (laite TEXT, sovellusversio TEXT, haettu TEXT, valinta TEXT, tiedosto TEXT NOT NULL, sha256 TEXT NOT NULL);";

/// Segment-taulun sarakkeet, jotka tuonnin pitää pystyä täyttämään.
const SEGMENT_SARAKKEET: [&str; 5] = ["start_node", "end_node", "end_timestamp", "average_speed", "mode"];

pub fn aja(a: &[String]) -> Result<String, String> {
    match a.first().map(String::as_str) {
        Some("luo") if a.len() == 2 => luo(Path::new(&a[1])),
        Some("tuo-vienti") if a.len() == 3 => tuo_vienti(Path::new(&a[1]), Path::new(&a[2])),
        _ => Err("käyttö: tyoasema luo KANTA.db | tyoasema tuo-vienti KANTA.db VIENTI.geojson".into()),
    }
}

/// Luo tyhjän kannan. Olemassa olevaa tiedostoa ei ylikirjoiteta.
pub fn luo(kanta: &Path) -> Result<String, String> {
    if kanta.exists() {
        return Err(format!("{} on jo olemassa, ei ylikirjoiteta", kanta.display()));
    }
    let c = Connection::open(kanta).map_err(|e| e.to_string())?;
    c.execute_batch(SEGMENT_SKEEMA).map_err(|e| e.to_string())?;
    c.execute_batch(LAHDE_META_SKEEMA).map_err(|e| e.to_string())?;
    Ok(format!("luotu {}", kanta.display()))
}

struct Rivi {
    start_node: String,
    end_node: String,
    end_timestamp: i64,
    average_speed: f64,
    mode: String,
}

/// Muodostaa segment-rivin yhdestä GeoJSON-piirteestä. Virheessä palauttaa puuttuvat tai virheelliset sarakkeet.
fn rivi(f: &Value) -> Result<Rivi, Vec<&'static str>> {
    let p = &f["properties"];
    let mut puuttuu = Vec::new();
    let teksti = |v: &Value| match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    };
    let start_node = teksti(&p["start_node"]);
    let end_node = teksti(&p["end_node"]);
    let end_timestamp = p["end_timestamp"].as_i64();
    let average_speed = p["average_speed"].as_f64();
    let mode = p["mode"].as_str().map(str::to_string);
    if start_node.is_none() { puuttuu.push("start_node"); }
    if end_node.is_none() { puuttuu.push("end_node"); }
    if end_timestamp.is_none() { puuttuu.push("end_timestamp"); }
    if average_speed.is_none() { puuttuu.push("average_speed"); }
    if mode.is_none() { puuttuu.push("mode"); }
    match (start_node, end_node, end_timestamp, average_speed, mode) {
        (Some(start_node), Some(end_node), Some(end_timestamp), Some(average_speed), Some(mode)) => {
            Ok(Rivi { start_node, end_node, end_timestamp, average_speed, mode })
        }
        _ => Err(puuttuu),
    }
}

/// Tuo sovelluksen vientitiedoston segment-tauluun. Jos jokin segment-sarake puuttuu, ei kirjoita mitään.
/// Ohittaa rivit, jotka ovat jo kannassa samoilla viidellä arvolla. Kirjaa lahde_meta-rivin.
pub fn tuo_vienti(kanta: &Path, vienti: &Path) -> Result<String, String> {
    if !kanta.exists() {
        return Err(format!("{} ei ole, aja ensin `tyoasema luo`", kanta.display()));
    }
    let tiedosto = std::fs::read(vienti).map_err(|e| format!("{}: {e}", vienti.display()))?;
    let sha256 = format!("{:x}", Sha256::digest(&tiedosto));
    let geo: Value = serde_json::from_slice(&tiedosto).map_err(|e| format!("{}: {e}", vienti.display()))?;
    let piirteet = geo["features"].as_array().ok_or("GeoJSON ilman features-taulukkoa")?;

    let mut puuttuu: Vec<&str> = Vec::new();
    let mut rivit = Vec::new();
    for f in piirteet {
        match rivi(f) {
            Ok(r) => rivit.push(r),
            Err(p) => {
                for s in p {
                    if !puuttuu.contains(&s) { puuttuu.push(s); }
                }
            }
        }
    }
    if !puuttuu.is_empty() {
        return Err(format!(
            "vientitiedostosta puuttuvat segment-sarakkeet: {}. Kantaan ei kirjoitettu mitään, arvoja ei keksitty.",
            puuttuu.join(", ")
        ));
    }

    let mut ohitetut_ominaisuudet: Vec<String> = Vec::new();
    for f in piirteet {
        if let Some(o) = f["properties"].as_object() {
            for k in o.keys() {
                if !SEGMENT_SARAKKEET.contains(&k.as_str()) && !ohitetut_ominaisuudet.contains(k) {
                    ohitetut_ominaisuudet.push(k.clone());
                }
            }
        }
    }

    let mut c = Connection::open(kanta).map_err(|e| e.to_string())?;
    let tx = c.transaction().map_err(|e| e.to_string())?;
    let (mut lisatty, mut tuplia) = (0usize, 0usize);
    for r in &rivit {
        let olemassa: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM segment WHERE start_node = ?1 AND end_node = ?2 AND end_timestamp = ?3 AND average_speed = ?4 AND mode = ?5",
                params![r.start_node, r.end_node, r.end_timestamp, r.average_speed, r.mode],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        if olemassa > 0 {
            tuplia += 1;
            continue;
        }
        tx.execute(
            "INSERT INTO segment (start_node, end_node, end_timestamp, average_speed, mode) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![r.start_node, r.end_node, r.end_timestamp, r.average_speed, r.mode],
        )
        .map_err(|e| e.to_string())?;
        lisatty += 1;
    }
    let nimi = vienti.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    tx.execute(
        "INSERT INTO lahde_meta (laite, sovellusversio, haettu, valinta, tiedosto, sha256) VALUES (NULL, NULL, NULL, NULL, ?1, ?2)",
        params![nimi, sha256],
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;

    let mut viesti = format!("tuotu {lisatty} segmenttiä, ohitettu {tuplia} tuplaa, lähde {nimi}");
    if !ohitetut_ominaisuudet.is_empty() {
        viesti.push_str(&format!(". Ei segment-saraketta, ohitettu: {}", ohitetut_ominaisuudet.join(", ")));
    }
    Ok(viesti)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sovelluksen SCHEMA-merkkijono app/sqlite-store.ts:stä, backtickien välistä.
    fn ts_schema() -> &'static str {
        let teksti = include_str!("../../app/sqlite-store.ts");
        let alku = teksti.find("const SCHEMA = `").expect("SCHEMA ei löydy") + "const SCHEMA = `".len();
        let loppu = alku + teksti[alku..].find('`').expect("SCHEMA ei pääty");
        &teksti[alku..loppu]
    }

    fn tmp(nimi: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("tyoasema-test-{}-{nimi}", std::process::id()));
        let _ = std::fs::remove_file(&p);
        p
    }

    fn kirjoita(nimi: &str, sisalto: &str) -> std::path::PathBuf {
        let p = tmp(nimi);
        std::fs::write(&p, sisalto).unwrap();
        p
    }

    #[test]
    fn segment_skeema_on_sama_kuin_sovelluksen() {
        assert_eq!(SEGMENT_SKEEMA, ts_schema());
    }

    #[test]
    fn luo_tekee_segment_ja_lahde_meta_taulut_eika_ylikirjoita() {
        let kanta = tmp("luo.db");
        luo(&kanta).unwrap();
        let c = Connection::open(&kanta).unwrap();
        let sarakkeet: Vec<String> = c
            .prepare("PRAGMA table_info(segment)").unwrap()
            .query_map([], |r| r.get::<_, String>(1)).unwrap()
            .map(Result::unwrap).collect();
        assert_eq!(sarakkeet, SEGMENT_SARAKKEET);
        let meta: i64 = c.query_row("SELECT COUNT(*) FROM lahde_meta", [], |r| r.get(0)).unwrap();
        assert_eq!(meta, 0);
        drop(c);
        assert!(luo(&kanta).is_err());
        let _ = std::fs::remove_file(&kanta);
    }

    #[test]
    fn tuonti_ei_kirjoita_kun_segment_sarakkeita_puuttuu() {
        let kanta = tmp("puuttuu.db");
        luo(&kanta).unwrap();
        let vienti = kirjoita(
            "puuttuu.geojson",
            r#"{"type":"FeatureCollection","features":[{"type":"Feature","geometry":{"type":"LineString","coordinates":[[1,2],[3,4]]},"properties":{"average_speed":9.5,"mode":"car","time_window":"12614"}}]}"#,
        );
        let virhe = tuo_vienti(&kanta, &vienti).unwrap_err();
        assert!(virhe.contains("start_node, end_node, end_timestamp"), "{virhe}");
        let c = Connection::open(&kanta).unwrap();
        let segmentit: i64 = c.query_row("SELECT COUNT(*) FROM segment", [], |r| r.get(0)).unwrap();
        let metat: i64 = c.query_row("SELECT COUNT(*) FROM lahde_meta", [], |r| r.get(0)).unwrap();
        assert_eq!((segmentit, metat), (0, 0));
        drop(c);
        let _ = std::fs::remove_file(&kanta);
        let _ = std::fs::remove_file(&vienti);
    }

    #[test]
    fn tuonti_ohittaa_tuplat_ja_kirjaa_lahteen() {
        let kanta = tmp("tuplat.db");
        luo(&kanta).unwrap();
        // Testidata, ei oikeaa kulkua: sarakkeet on annettu suoraan, jotta tuonnin polku tulee testatuksi.
        let vienti = kirjoita(
            "tuplat.geojson",
            r#"{"type":"FeatureCollection","features":[
              {"type":"Feature","geometry":null,"properties":{"start_node":"a","end_node":"b","end_timestamp":100,"average_speed":9.5,"mode":"car","time_window":"1"}},
              {"type":"Feature","geometry":null,"properties":{"start_node":"a","end_node":"b","end_timestamp":100,"average_speed":9.5,"mode":"car","time_window":"1"}},
              {"type":"Feature","geometry":null,"properties":{"start_node":"b","end_node":"c","end_timestamp":200,"average_speed":3.0,"mode":"walk","time_window":"2"}}
            ]}"#,
        );
        let viesti = tuo_vienti(&kanta, &vienti).unwrap();
        assert!(viesti.contains("tuotu 2 segmenttiä, ohitettu 1 tuplaa"), "{viesti}");
        assert!(viesti.contains("time_window"), "{viesti}");
        let c = Connection::open(&kanta).unwrap();
        let segmentit: i64 = c.query_row("SELECT COUNT(*) FROM segment", [], |r| r.get(0)).unwrap();
        let (tiedosto, sha): (String, String) = c
            .query_row("SELECT tiedosto, sha256 FROM lahde_meta", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(segmentit, 2);
        assert_eq!(tiedosto, vienti.file_name().unwrap().to_string_lossy());
        assert_eq!(sha.len(), 64);
        drop(c);
        let _ = std::fs::remove_file(&kanta);
        let _ = std::fs::remove_file(&vienti);
    }
}
