//! Aluetiedostot, tietomalli.md Pilkkomissääntö: segmentti kuuluu alueeseen, jos yksikin sen piste on
//! postinumeroalueen sisällä. Rajan ylittävä segmentti katkaistaan alueen rajalla, ja osa tallentuu sen
//! alueen tiedostoon, jonka sisällä osan keskipiste on. Rajat luetaan rajakansion postinumerot-kansiosta.
use crate::{geom, hash_node, Seg, LAHDE_DR, LAHDE_HKI, LAHDE_MML};
use geos::{Geom, Geometry};
use rayon::prelude::*;

/// Rajakohdan solmu segmentin päätesolmuista ja rajapisteen tallennetusta koordinaatista,
/// jotta molemmat ajosuunnat ja molemmat alueet saavat saman solmun.
fn rajasolmu(a: i64, b: i64, x: f64, y: f64) -> i64 {
    hash_node(&format!("raja {} {} {} {}", a.min(b), a.max(b), (x * 1e7).round() as i64, (y * 1e7).round() as i64))
}

fn point(x: f64, y: f64) -> Geometry {
    Geometry::create_point(geos::CoordSeq::new_from_vec(&[&[x, y]]).unwrap()).unwrap()
}

fn ring(r: &serde_json::Value) -> String {
    format!("({})", r.as_array().unwrap().iter().map(|p| format!("{} {}", p[0], p[1])).collect::<Vec<_>>().join(", "))
}
fn poly(p: &serde_json::Value) -> String {
    format!("({})", p.as_array().unwrap().iter().map(ring).collect::<Vec<_>>().join(", "))
}
/// GeoJSON Polygon tai MultiPolygon WKT:ksi.
fn wkt(g: &serde_json::Value) -> String {
    match g["type"].as_str().unwrap() {
        "Polygon" => format!("POLYGON {}", poly(&g["coordinates"])),
        _ => format!("MULTIPOLYGON ({})", g["coordinates"].as_array().unwrap().iter().map(poly).collect::<Vec<_>>().join(", ")),
    }
}

/// Lähdetietokannan lahde_meta-rivit area, digiroad ja mml, lahteet.rs.
pub static LAHDE: std::sync::OnceLock<(Option<String>, Option<String>, Option<String>)> = std::sync::OnceLock::new();

fn kunnan_nimi(k: &str) -> String {
    match k { "091" => "Helsinki".into(), "049" => "Espoo".into(), "092" => "Vantaa".into(), "322" => "Kemionsaari".into(), "698" => "Rovaniemi".into(), _ => format!("k{k}") }
}

pub fn write(rajat: &str, out: &str, alueet: &[String], segs: &[Seg], osm_ts: &str) {
    std::fs::create_dir_all(out).unwrap();
    let dir = std::path::Path::new(rajat).join("postinumerot");
    let files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    // Segmenttien rajaavat suorakulmiot kerran; alue käy läpi vain ne, jotka osuvat sen suorakulmioon.
    let bb: Vec<[f64; 4]> = segs.iter().map(|s| {
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for p in s.ll.chunks(2) { b[0] = b[0].min(p[0]); b[1] = b[1].min(p[1]); b[2] = b[2].max(p[0]); b[3] = b[3].max(p[1]); }
        b
    }).collect();
    alueet.par_iter().for_each(|alue| {
        let f = files.iter().find(|p| p.file_name().unwrap().to_string_lossy().starts_with(&format!("{alue}-")) && p.extension().is_some_and(|e| e == "geojson")).unwrap_or_else(|| panic!("aluetta ei löytynyt: {alue}"));
        let gj: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
        let feat = &gj["features"][0];
        let kunta = feat["properties"]["kunta"].as_str().unwrap_or("").to_string();
        let poly = Geometry::new_from_wkt(&wkt(&feat["geometry"])).unwrap();
        let prep = poly.to_prepared_geom().unwrap();
        let boundary = poly.boundary().unwrap();
        let mut whole: Vec<&Seg> = vec![];
        let mut extra: Vec<Seg> = vec![];
        let (ex, ey, eX, eY) = { let e = poly.envelope().unwrap(); (e.get_x_min().unwrap(), e.get_y_min().unwrap(), e.get_x_max().unwrap(), e.get_y_max().unwrap()) };
        for (s, b) in segs.iter().zip(&bb) {
            if b[2] < ex || b[0] > eX || b[3] < ey || b[1] > eY { continue; }
            let n = s.ll.len() / 2;
            let hits = (0..n).filter(|&i| prep.contains(&point(s.ll[2 * i], s.ll[2 * i + 1])).unwrap()).count();
            if hits == 0 { continue; }
            if hits == n { whole.push(s); continue; }
            let l = geom::length(&s.ll);
            if l == 0.0 { whole.push(s); continue; }
            let x = geom::to_geos(&s.ll).intersection(&boundary).unwrap();
            let mut ds: Vec<f64> = vec![];
            for c in geom::parts(&x) {
                for p in c.chunks(2) {
                    let d = (geom::project(&s.ll, p[0], p[1]) * 1e12).round() / 1e12;
                    if d > 1e-9 && d < l - 1e-9 && !ds.contains(&d) { ds.push(d); }
                }
            }
            ds.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let mut kohdat = vec![0.0];
            kohdat.extend(ds.iter().cloned());
            kohdat.push(l);
            let last = kohdat.len() - 1;
            for i in 0..last {
                let pala = if ds.is_empty() { s.ll.clone() } else { geom::substring(&s.ll, kohdat[i], kohdat[i + 1]) };
                let k = geom::interpolate(&pala, geom::length(&pala) * 0.5);
                if !prep.contains(&point(k.0, k.1)).unwrap() { continue; }
                let n = pala.len();
                let alku = if i == 0 { s.s } else { rajasolmu(s.s, s.e, pala[0], pala[1]) };
                let loppu = if i + 1 == last { s.e } else { rajasolmu(s.s, s.e, pala[n - 2], pala[n - 1]) };
                extra.push(Seg { s: alku, e: loppu, ll: pala, tags: s.tags.clone(), lim: s.lim, lahteet: s.lahteet });
            }
        }
        let path = std::path::Path::new(out).join(format!("{alue}.db"));
        let osm_base = serde_json::json!({ kunnan_nimi(&kunta): osm_ts }).to_string().replace("\":\"", "\": \"");
        write_db(&path, whole.into_iter().chain(extra.iter()), &format!("{alue}.geojson"), &osm_base);
        eprintln!("valmis {}", julkaisunimi(&path, alue, ".db").display());
    });
}

/// Sovellusversio, jonka kanssa aluetiedostot ovat yhteensopivia. Luetaan ympäristömuuttujasta
/// APP_VERSION_NAME, jolla julkaisutyönkulku antaa saman versionimen Androidin käännökselle, julkaisu.md.
/// Pakollinen, koska versio on osa julkaisunimeä, eikä oletusarvolle ole lähdettä.
pub fn versio() -> String {
    std::env::var("APP_VERSION_NAME").unwrap_or_else(|_| { eprintln!("anna sovellusversio ympäristömuuttujassa APP_VERSION_NAME, esimerkiksi 0.1.0"); std::process::exit(2) })
}

/// Nimeää valmiin aluetiedoston julkaisunimelle <postinumero>-<sha256>-v<versio><pääte>, käyttäjä 8.12.2026:
/// "nimi on postinumero ja hashi. Ja sitten se sovelluksen versio, minkä kanssa se on yhteensopiva."
/// Tiiviste on valmiin tiedoston SHA-256 kokonaan heksana, 64 merkkiä. GitHubin ohje ei mainitse
/// liitenimelle pituusrajaa, https://docs.github.com/en/rest/releases/assets, tarkistettu 8.12.2026.
/// Saman alueen vanhat tiedostot samassa kansiossa poistetaan, jotta kansioon jää yksi tiedosto alueelle.
pub fn julkaisunimi(path: &std::path::Path, alue: &str, paate: &str) -> std::path::PathBuf {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    std::io::copy(&mut std::fs::File::open(path).unwrap(), &mut h).unwrap();
    let hex: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let uusi = path.with_file_name(format!("{alue}-{hex}-v{}{paate}", versio()));
    let dir = path.parent().unwrap();
    for e in std::fs::read_dir(dir).unwrap().filter_map(|e| e.ok()) {
        let n = e.file_name().to_string_lossy().to_string();
        if n.starts_with(&format!("{alue}-")) && n.ends_with(paate) && e.path() != uusi { let _ = std::fs::remove_file(e.path()); }
    }
    std::fs::rename(path, &uusi).unwrap();
    uusi
}

/// Yksi tieverkkotiedosto: segmentit ja meta-taulu, tietomalli.md Segmentti tieverkossa.
pub fn write_db<'a>(path: &std::path::Path, segs: impl Iterator<Item = &'a Seg>, polygon: &str, osm_base: &str) {
    let _ = std::fs::remove_file(&path);
    let mut db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch("PRAGMA journal_mode=OFF; PRAGMA synchronous=OFF; CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL); CREATE TABLE segment (start_node INTEGER NOT NULL, end_node INTEGER NOT NULL, geometry BLOB NOT NULL, tags TEXT NOT NULL, nopeusrajoitus INTEGER);").unwrap();
    let tx = db.transaction().unwrap();
    {
        let mut ins = tx.prepare("INSERT INTO segment VALUES (?,?,?,?,?)").unwrap();
        let mut lahteet = 0u8;
        for s in segs {
            lahteet |= s.lahteet;
            let blob: Vec<u8> = s.ll.iter().flat_map(|v| ((v * 1e7).round() as i32).to_le_bytes()).collect();
            ins.execute(rusqlite::params![s.s, s.e, blob, s.tags, s.lim]).unwrap();
        }
        // Lähteen meta-rivi ja attribution-maininta vain, jos alueen segmenteissä on lähteen kohteita, issue 53.
        let mut meta: Vec<(&str, String)> = vec![
            ("polygon", polygon.to_string()),
            ("area", LAHDE.get().and_then(|l| l.0.clone()).unwrap_or_else(|| "Helsinki r34914, Espoo r36097, Vantaa r34920, Kemiönsaari r20579739,20579740,20579742,20579743 (Overpass area, alikomento tieverkko hae)".into())),
            ("osm_base", osm_base.to_string()),
        ];
        let mut attribution = String::from("© OpenStreetMapin tekijät, ODbL");
        if lahteet & LAHDE_DR != 0 {
            // Rivi tulee lähdekannan lahde_meta-rivistä digiroad, jonka osoitteet lahteet.rs lukee pakettien .zip.url-tiedostoista.
            meta.push(("digiroad", LAHDE.get().and_then(|l| l.1.clone()).unwrap_or_else(|| "puuttuu".into())));
            attribution.push_str("\nSource: Fintraffic, digitraffic.fi, license CC 4.0 BY");
        }
        meta.extend([
            ("taajama", "Digiroad WFS digiroad:dr_taajama_alueet, https://avoinapi.vaylapilvi.fi/vaylatiedot/digiroad/ows".to_string()),
            ("directed", "true: rivi start_node -> end_node on yksi kulkusuunta".into()),
            ("geometry", "little-endian Int32 lon,lat, kiintopiste 1e-7 astetta".into()),
            ("rules", "tieverkko/ (Rust), tietomalli.md Segmenttien rakennussäännöt ja Liikkumismuodot tageista".into()),
        ]);
        if lahteet & LAHDE_HKI != 0 {
            meta.push(("helsinki", "Helsinki avoindata:YLRE_Katu_ja_viherosat_kevytliikenne_alue osan_leveys, CC BY 4.0".into()));
            attribution.push_str("\nHelsingin kaupunki, CC BY 4.0");
        }
        if lahteet & LAHDE_MML != 0 {
            if let Some(m) = LAHDE.get().and_then(|l| l.2.clone()) {
                meta.push(("mml", m));
                attribution.push_str("\nMaanmittauslaitos, maastotietokanta, CC BY 4.0");
            }
        }
        meta.push(("attribution", attribution));
        for (k, v) in meta { tx.execute("INSERT INTO meta VALUES (?,?)", rusqlite::params![k, v]).unwrap(); }
    }
    tx.commit().unwrap();
    db.execute_batch("VACUUM").unwrap();
}

/// Rajauksen GeoJSON, Feature tai FeatureCollection, GEOS-geometriaksi.
pub fn rajaus(path: &str) -> Geometry {
    let gj: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let g = if gj.get("geometry").is_some() { &gj["geometry"] } else { &gj["features"][0]["geometry"] };
    Geometry::new_from_wkt(&wkt(g)).unwrap()
}

/// Tie on mukana, jos jokin sen solmu on rajauksen sisällä, sama sääntö kuin aiemman
/// Python-rakennuksen --polygon, issue 29. Risteykset ja renkaiden katkaisu on laskettu
/// kaikista teistä ennen rajausta, joten tie katkeaa samoista solmuista kuin aluetiedostoissa.
/// Rajauksen ulkopuolisten teiden palat poistetaan taulusta pala deltana, toteutussuunnitelma vaihe 5.
/// Palauttaa mukaan tulleiden teiden määrän.
pub fn rajaa(con: &duckdb::Connection, o: &mut crate::osm::Osm, alue: &Geometry) -> usize {
    let prep = alue.to_prepared_geom().unwrap();
    let keep: Vec<bool> = o.ways.iter().map(|w| w.nodes.iter().any(|n| o.lonlat.get(n).is_some_and(|p| prep.contains(&point(p.0, p.1)).unwrap()))).collect();
    crate::aanestys::luo_delta(con, "pala");
    {
        // Palan id on sen järjestysnumero taulussa pala, osm::lue_palat lukee id-järjestyksessä.
        let mut ap = con.appender("pala_delta").unwrap();
        for (pi, (wi, _)) in o.pieces.iter().enumerate() {
            if !keep[*wi] { ap.append_row(duckdb::params![pi as i64, o.ways[*wi].id, duckdb::types::Value::Null, "poisto"]).unwrap(); }
        }
    }
    crate::aanestys::sovella_delta(con, "pala", &["id"]);
    let mut i = 0;
    o.ways.retain(|_| { i += 1; keep[i - 1] });
    o.pieces = crate::osm::lue_palat(con, &o.ways);
    o.ways.len()
}

/// Segmentit tauluun segmentti delta-protokollalla, toteutussuunnitelma-duckdb-rust.md kohta 3.2. Segmentin tunniste on
/// sen järjestysnumero, ja lue_segmentit lukee tunnisteen järjestyksessä.
pub fn kirjoita_segmentit(con: &duckdb::Connection, segs: &[Seg]) {
    use duckdb::types::Value;
    con.execute_batch("CREATE OR REPLACE TABLE segmentti (id BIGINT PRIMARY KEY, s BIGINT, e BIGINT, ll DOUBLE[], tags VARCHAR, lim BIGINT, lahteet UTINYINT)").unwrap();
    crate::aanestys::luo_delta(con, "segmentti");
    {
        let mut ap = con.appender("segmentti_delta").unwrap();
        for (i, s) in segs.iter().enumerate() {
            ap.append_row(duckdb::params![i as i64, s.s, s.e, Value::List(s.ll.iter().map(|&x| Value::Double(x)).collect()), s.tags, s.lim, s.lahteet, "lisays"]).unwrap();
        }
    }
    crate::aanestys::sovella_delta(con, "segmentti", &["id"]);
}

/// Kulkutapojen siivous SQL:llä deltana. Suunnattu solmupari ja kulkutapa yksilöivät segmentin, tietomalli.md Segmentti
/// tieverkossa. Taajaman katkaisu välisolmuista voi tehdä samasta yhteisestä polun osasta saman palan usealle riville,
/// kun risteysryhmän viivat jatkuvat tunnistesolmuun samaa reittiä. Kulkutapa jää ensimmäiselle segmentille tunnisteen
/// ja tagin sijainnin järjestyksessä; tagien ensimmäinen osa on tie ja taajama säilyy aina. Segmentti, jolle ei jää muuta
/// kulkutapaa kuin taajama, poistetaan. Palauttaa deltan rivimäärän.
pub fn siivoa_kulkutavat(con: &duckdb::Connection) -> i64 {
    crate::aanestys::luo_delta(con, "segmentti");
    con.execute_batch("INSERT INTO segmentti_delta BY NAME
WITH osa AS (
  SELECT g.id, g.s, g.e, u.osa, u.pos FROM segmentti g, unnest(string_split(g.tags, ',')) WITH ORDINALITY AS u(osa, pos)),
pidetty AS (
  SELECT id, osa, pos FROM osa
  QUALIFY pos = 1 OR osa = 'taajama' OR row_number() OVER (PARTITION BY s, e, osa, pos = 1 ORDER BY id, pos) = 1),
uusi AS (
  SELECT id, string_agg(osa, ',' ORDER BY pos) tags, bool_or(pos > 1 AND osa <> 'taajama') jaa FROM pidetty GROUP BY id)
SELECT g.* REPLACE (u.tags AS tags), CASE WHEN u.jaa THEN 'muutos' ELSE 'poisto' END muutos
FROM segmentti g JOIN uusi u USING (id) WHERE NOT u.jaa OR u.tags <> g.tags").unwrap();
    crate::aanestys::sovella_delta(con, "segmentti", &["id"])
}

/// Segmentit taulusta segmentti tunnisteen järjestyksessä.
pub fn lue_segmentit(con: &duckdb::Connection) -> Vec<Seg> {
    use duckdb::types::Value;
    let mut st = con.prepare("SELECT id, s, e, ll, tags, lim, lahteet FROM segmentti ORDER BY id").unwrap();
    st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, Value>(3)?, r.get::<_, String>(4)?,
        r.get::<_, Option<i64>>(5)?, r.get::<_, u8>(6)?))).unwrap().map(|x| {
        let (id, s, e, ll, tags, lim, lahteet) = x.unwrap();
        let ll = match ll { Value::List(l) => l.into_iter().map(|v| match v { Value::Double(v) => v, v => panic!("segmentin {id} koordinaatti ei ole DOUBLE: {v:?}") }).collect(), v => panic!("segmentin {id} ll ei ole lista: {v:?}") };
        Seg { s, e, ll, tags, lim, lahteet }
    }).collect()
}
