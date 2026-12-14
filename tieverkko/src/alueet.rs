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

/// Rajakatkaisu vuorottelee kannan ja Rustin kesken, toteutussuunnitelma-duckdb-rust.md luku 3.1 Rajakatkaisu ja
/// rajasolmut. SQL luokittelee alueen ja segmentin parit varmoihin: segmentti on varmasti kokonaan alueen sisällä, kun
/// alue sisältää sen aidosti (ST_ContainsProperly) ja sen etäisyys alueen rajaan on yli 1e-9 astetta, ja varmasti ulkona,
/// kun sen etäisyys alueeseen on yli 1e-9 astetta. Varmasti sisällä olevat rivit SQL kirjoittaa itse. Muut parit,
/// rajan ylittävät ja rajan lähellä olevat, Rust lukee kannasta ja luokittelee ja katkaisee GEOS:lla, kuten ennen.
/// Alueen rivijärjestys on ennallaan: ensin kokonaan sisällä olevat segmentit tunnisteen järjestyksessä, sitten palat.
pub fn write(con: &duckdb::Connection, rajat: &str, out: &str, alueet: &[String], osm_ts: &str) {
    std::fs::create_dir_all(out).unwrap();
    let dir = std::path::Path::new(rajat).join("postinumerot");
    let files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    luo_alue_segmentti(con);
    // Alueiden rajat ovat taulussa alueraja, ks. lue_rakennettavat, joka kutsutaan ennen siivoa_kulkutavat.
    con.execute_batch("CREATE OR REPLACE TABLE alue_kokonaan (alue VARCHAR, id BIGINT, varma BOOLEAN)").unwrap();
    let tiedostot: Vec<(String, std::path::PathBuf)> = alueet.iter().map(|alue| (alue.clone(), alueen_tiedosto(&files, alue))).collect();
    tarkista_pisteet(con);
    con.execute_batch("CREATE OR REPLACE TABLE alue_luokka AS
WITH g AS (SELECT id, ST_MakeLine(list_transform(range(len(ll) // 2), lambda i: ST_Point(ll[2 * i + 1], ll[2 * i + 2]))) geom FROM segmentti)
SELECT r.alue, g.id, ST_ContainsProperly(r.geom, g.geom) AND ST_Distance(ST_Boundary(r.geom), g.geom) > 1e-9 varma
FROM g JOIN alueraja r ON ST_DWithin(r.geom, g.geom, 1e-9);
INSERT INTO alue_kokonaan SELECT alue, id, true FROM alue_luokka WHERE varma").unwrap();
    let varmat: i64 = con.query_row("SELECT count(*) FROM alue_kokonaan", [], |r| r.get(0)).unwrap();
    let kaikki: i64 = con.query_row("SELECT count(*) FROM segmentti", [], |r| r.get(0)).unwrap();
    // Rust lukee vain epävarmat parit, alue kerrallaan.
    let mut raja: std::collections::HashMap<String, Vec<(i64, Seg)>> = std::collections::HashMap::new();
    {
        use duckdb::types::Value;
        let mut st = con.prepare("SELECT l.alue, s.id, s.s, s.e, s.ll, s.tags, s.lim, s.lahteet FROM alue_luokka l JOIN segmentti s USING (id) WHERE NOT l.varma ORDER BY l.alue, s.id").unwrap();
        let rivit = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?, r.get::<_, Value>(4)?, r.get::<_, String>(5)?, r.get::<_, Option<i64>>(6)?, r.get::<_, u8>(7)?))).unwrap();
        for x in rivit {
            let (alue, id, s, e, ll, tags, lim, lahteet) = x.unwrap();
            let ll = match ll { Value::List(l) => l.into_iter().map(|v| match v { Value::Double(v) => v, v => panic!("segmentin {id} koordinaatti ei ole DOUBLE: {v:?}") }).collect(), v => panic!("segmentin {id} ll ei ole lista: {v:?}") };
            raja.entry(alue).or_default().push((id, Seg { s, e, ll, tags, lim, lahteet }));
        }
    }
    let luettu: usize = raja.values().map(|v| v.len()).sum();
    eprintln!("rajakatkaisu: SQL luokitteli {varmat} paria varmasti sisälle, Rust luki {luettu} rajan lähellä olevaa paria, segmenttejä {kaikki}");
    let tyhja = vec![];
    // Rajakatkaisu lasketaan GEOS:lla alueittain rinnakkain, ja alueen segmentit kulkevat taulun alue_segmentti kautta.
    let tulos: Vec<(String, String, Vec<i64>, Vec<Seg>)> = tiedostot.par_iter().map(|(alue, f)| {
        let gj: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
        let feat = &gj["features"][0];
        let kunta = feat["properties"]["kunta"].as_str().unwrap_or("").to_string();
        let poly = Geometry::new_from_wkt(&wkt(&feat["geometry"])).unwrap();
        let prep = poly.to_prepared_geom().unwrap();
        let boundary = poly.boundary().unwrap();
        let mut whole: Vec<i64> = vec![];
        let mut extra: Vec<Seg> = vec![];
        for (j, s) in raja.get(alue).unwrap_or(&tyhja).iter().map(|(j, s)| (*j, s)) {
            let n = s.ll.len() / 2;
            let hits = (0..n).filter(|&i| prep.contains(&point(s.ll[2 * i], s.ll[2 * i + 1])).unwrap()).count();
            if hits == 0 { continue; }
            if hits == n { whole.push(j); continue; }
            let l = geom::length(&s.ll);
            if l == 0.0 { whole.push(j); continue; }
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

        (alue.clone(), kunta, whole, extra)
    }).collect();
    {
        let mut ap = con.appender("alue_kokonaan").unwrap();
        for (alue, _, whole, _) in &tulos { for j in whole { ap.append_row(duckdb::params![alue, j, false]).unwrap(); } }
    }
    // Kokonaan sisällä olevat rivit SQL:llä; geometria aluetiedoston muodossa little-endian Int32, kiintopiste 1e-7 astetta.
    let sql_rivit = con.execute(&format!("INSERT INTO alue_segmentti
SELECT k.alue, row_number() OVER (PARTITION BY k.alue ORDER BY k.id) - 1, s.s, s.e, {GEOMETRIA_SQL}, s.tags, s.lim, s.lahteet
FROM alue_kokonaan k JOIN segmentti s USING (id)"), []).unwrap();
    eprintln!("rajakatkaisu: SQL kirjoitti {sql_rivit} kokonaan sisällä olevaa riviä, niistä varmoja {varmat}");
    let mut kunnat = vec![];
    for (alue, kunta, _, extra) in tulos {
        // Palat jatkavat alueen kokonaan sisällä olevien rivien perään.
        let alku: i64 = con.query_row("SELECT count(*) FROM alue_segmentti WHERE alue = ?", [&alue], |r| r.get(0)).unwrap();
        kirjoita_alue_segmentit(con, &alue, alku, extra.iter());
        kunnat.push((alue, kunta));
    }
    con.execute_batch("DROP TABLE alueraja; DROP TABLE alue_kokonaan; DROP TABLE alue_luokka").unwrap();
    for (alue, kunta) in kunnat {
        let path = std::path::Path::new(out).join(format!("{alue}.db"));
        let osm_base = serde_json::json!({ kunnan_nimi(&kunta): osm_ts }).to_string().replace("\":\"", "\": \"");
        write_db(con, &path, &alue, &format!("{alue}.geojson"), &osm_base);
        eprintln!("valmis {}", julkaisunimi(&path, alue.as_str(), ".db").display());
    }
}

/// Alueen raja tauluun alueraja. Rajatiedostossa ei ole saraketta, joka järjestäisi rivit, ja Rust lukee rajan
/// features[0]:sta, joten tiedosto, jossa on muu kuin yksi rivi, pysäyttää ajon.
/// Alueen raja postinumerot-kansion tiedostosta, jonka nimi alkaa "<alue>-" ja päättyy ".geojson".
fn alueen_tiedosto(files: &[std::path::PathBuf], alue: &str) -> std::path::PathBuf {
    files.iter().find(|p| p.file_name().unwrap().to_string_lossy().starts_with(&format!("{alue}-")) && p.extension().is_some_and(|e| e == "geojson"))
        .unwrap_or_else(|| panic!("aluetta ei löytynyt: {alue}")).clone()
}

/// Rakennettavien alueiden rajat taulussa alueraja, samoista tiedostoista kuin rakennuksessa. Autoverkon rajasolmut lasketaan
/// näistä (poista_saavuttamaton_auto), joten kutsu on ennen siivoa_kulkutavat. Palauttaa ei mitään, taulu on tilassa.
pub fn lue_rakennettavat(con: &duckdb::Connection, rajat: &str, alueet: &[String]) {
    let dir = std::path::Path::new(rajat).join("postinumerot");
    let files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    con.execute_batch("CREATE OR REPLACE TABLE alueraja (alue VARCHAR, geom GEOMETRY)").unwrap();
    for alue in alueet { lue_raja(con, alue, &alueen_tiedosto(&files, alue)); }
}

/// Rajauksessa rakennettava alue on rajauksen polygoni, nimenä nimi. Taulu alueraja kuten lue_rakennettavat.
pub fn lue_rajaus(con: &duckdb::Connection, polygoni: &str, nimi: &str) {
    con.execute_batch("CREATE OR REPLACE TABLE alueraja (alue VARCHAR, geom GEOMETRY)").unwrap();
    con.execute("INSERT INTO alueraja SELECT ?, ST_Union_Agg(geom) FROM ST_Read(?)", [nimi, polygoni]).unwrap();
}

fn lue_raja(con: &duckdb::Connection, alue: &str, f: &std::path::Path) {
    let n: i64 = con.query_row("SELECT count(*) FROM ST_Read(?)", [f.to_str().unwrap()], |r| r.get(0)).unwrap();
    assert!(n == 1, "aluerajatiedostossa {} on {n} riviä, odotettiin yhtä", f.display());
    con.execute("INSERT INTO alueraja SELECT ?, geom FROM ST_Read(?)", [alue, f.to_str().unwrap()]).unwrap();
}

/// Segmentti, jonka ll:ssä on alle kaksi pistettä, ei ole viiva, joten se pysäyttää ajon ennen ST_MakeLinea.
fn tarkista_pisteet(con: &duckdb::Connection) {
    let huono: Option<i64> = con.query_row("SELECT min(id) FROM segmentti WHERE len(ll) < 4", [], |r| r.get(0)).unwrap();
    if let Some(id) = huono { panic!("segmentin {id} ll:ssä on alle kaksi pistettä"); }
}

#[cfg(test)]
mod pienet_testit {
    use super::*;

    fn alue() -> Vec<String> { vec!["00430".to_string()] }

    fn kanta() -> duckdb::Connection {
        let con = duckdb::Connection::open_in_memory().unwrap();
        con.execute_batch("INSTALL spatial; LOAD spatial; CREATE TABLE alueraja (alue VARCHAR, geom GEOMETRY)").unwrap();
        con
    }

    /// SQL muodostaa rivistä segmentin solmujen lon,lat-pisteillä, tagit tie, kulkutavat ja taajama, kuollut rivi jää pois,
    /// taajaman yli 200 m rivi tulee vain Rustin osista, ja tunniste on järjestysnumero rivin ja osan mukaan.
    #[test]
    fn segmentit_sql_rivista() {
        let con = kanta();
        con.execute_batch("CREATE TABLE osm_node (id BIGINT, lon DOUBLE, lat DOUBLE); INSERT INTO osm_node VALUES (1, 24.0, 60.0), (2, 24.1, 60.1), (3, 24.2, 60.2);
CREATE TABLE rivi (id BIGINT, s BIGINT, e BIGINT, seq BIGINT[], coords DOUBLE[], len DOUBLE, changed BOOLEAN, tag VARCHAR, modes VARCHAR[], lim BIGINT, taaj BOOLEAN, alive BOOLEAN, lahteet UTINYINT, nimi VARCHAR[]);
INSERT INTO rivi VALUES (0, 1, 2, [1, 2], [], 100, false, 'tie', ['car', 'walk'], 30, true, true, 0, []),
 (1, 2, 3, [2, 3], [], 100, false, 'tie', [], NULL, false, false, 0, []),
 (2, 2, 3, [2, 3], [], 300, false, 'tie', [], NULL, true, true, 0, []),
 (3, 3, 1, [3, 1], [], 300, false, 'polku', ['walk'], NULL, false, true, 2, [])").unwrap();
        let k = katkaistavat_rivit(&con);
        assert_eq!(k.iter().map(|(i, _)| *i).collect::<Vec<_>>(), vec![2]);
        let seg = |s, e| Seg { s, e, ll: vec![0.0, 0.0, 1.0, 1.0], tags: "x".into(), lim: None, lahteet: 0 };
        kirjoita_segmentit(&con, vec![(2, 0, seg(2, -5)), (2, 1, seg(-5, 3))].into_iter());
        let v: Vec<(i64, i64, i64, String, Vec<f64>)> = con.prepare("SELECT id, s, e, tags, ll FROM segmentti ORDER BY id").unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, match r.get::<_, duckdb::types::Value>(4)? {
                duckdb::types::Value::List(l) => l.into_iter().map(|x| match x { duckdb::types::Value::Double(d) => d, _ => panic!() }).collect(), _ => panic!() })))
            .unwrap().map(|x| x.unwrap()).collect();
        assert_eq!(v, vec![(0, 1, 2, "tie,car,walk,taajama".into(), vec![24.0, 60.0, 24.1, 60.1]), (1, 2, -5, "x".into(), vec![0.0, 0.0, 1.0, 1.0]),
            (2, -5, 3, "x".into(), vec![0.0, 0.0, 1.0, 1.0]), (3, 3, 1, "polku,walk".into(), vec![24.2, 60.2, 24.0, 60.0])]);
    }

    /// Pyöristyksen jälkeen peräkkäiset identtiset pisteet poistuvat sekä SQL:ssä että Rustissa, ja vähintään kaksi pistettä jää.
    #[test]
    fn toistuva_piste_poistuu() {
        let con = kanta();
        con.execute_batch("CREATE TABLE s (ll DOUBLE[])").unwrap();
        let tap: Vec<(Vec<f64>, usize)> = vec![
            (vec![24.0, 60.0, 24.00000001, 60.00000001, 24.1, 60.1], 2),
            (vec![24.0, 60.0, 24.00000001, 60.0], 2),
            (vec![24.0, 60.0, 24.1, 60.1, 24.2, 60.2], 3)];
        for (ll, n) in tap {
            let b = geometria_blob(&ll);
            assert_eq!(b.len(), n * 8, "{ll:?}");
            con.execute_batch("DELETE FROM s").unwrap();
            con.execute(&format!("INSERT INTO s VALUES ([{}])", ll.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")), []).unwrap();
            let sql: Vec<u8> = con.query_row(&format!("SELECT {GEOMETRIA_SQL} FROM s"), [], |r| r.get(0)).unwrap();
            assert_eq!(sql, b, "{ll:?}");
        }
    }

    /// Ajoradan kävely ei pääty umpipäähän, josta auto jatkuu: poisto etenee naapuriin, molemmat suunnat poistuvat,
    /// tien oikea pää, rajasolmu ja kävelyn risteys jäävät, ja autoa kantavalta segmentiltä poistuu vain kävely.
    #[test]
    fn kavelyn_umpipaa_poistuu() {
        let con = kanta();
        con.execute_batch("CREATE TABLE rivi (id BIGINT, s BIGINT, e BIGINT, seq BIGINT[], modes VARCHAR[], alive BOOLEAN);
INSERT INTO rivi VALUES (0, 9, 8, [9, 1, 5, 3, 13, 8], ['car'], true), (1, 6, 7, [6, 7], ['car'], true), (2, 20, 21, [20, 22, 21], ['car'], false),
 (3, 30, 31, [30, 31], ['car'], true), (4, 31, 32, [31, 32], ['car'], true);
CREATE TABLE segmentti (id BIGINT PRIMARY KEY, s BIGINT, e BIGINT, ll DOUBLE[], tags VARCHAR, lim BIGINT, lahteet UTINYINT);
INSERT INTO segmentti VALUES (0, 1, 2, [], 'tertiary,walk,running,taajama', NULL, 0), (1, 2, 3, [], 'tertiary,walk,running,taajama', NULL, 0),
 (2, 2, 4, [], 'footway,walk,running', NULL, 0), (3, 6, 7, [], 'tertiary,car,walk,running', NULL, 0),
 (4, 10, -11, [], 'tertiary,walk,running', NULL, 0), (5, 10, 4, [], 'footway,walk,running', NULL, 0),
 (6, 12, 13, [], 'tertiary,walk,running', NULL, 0), (7, 13, 12, [], 'tertiary,walk,running', NULL, 0), (8, 12, 4, [], 'footway,walk', NULL, 0),
 (9, 20, 22, [], 'tertiary,walk', NULL, 0), (10, 22, 4, [], 'footway,walk', NULL, 0),
 (11, 31, 40, [], 'residential,car,bicycle,walk,running', NULL, 0), (12, 40, 4, [], 'footway,walk', NULL, 0)").unwrap();
        assert_eq!(poista_kavelyn_umpipaat(&con), 5);
        let v: Vec<(i64, String)> = con.prepare("SELECT id, tags FROM segmentti ORDER BY id").unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|x| x.unwrap()).collect();
        let odotettu = [(2, "footway,walk,running"), (3, "tertiary,car,walk,running"), (4, "tertiary,walk,running"), (5, "footway,walk,running"),
            (8, "footway,walk"), (9, "tertiary,walk"), (10, "footway,walk"), (11, "residential,car,bicycle"), (12, "footway,walk")];
        assert_eq!(v, odotettu.iter().map(|(i, t)| (*i, t.to_string())).collect::<Vec<_>>());
    }

    /// Pihakadun, kävelykadun, huoltotien ja metsätien kävely jää umpipäässäkin, tertiary-tien kävely poistuu.
    #[test]
    fn huoltotien_kavely_jaa() {
        let con = kanta();
        con.execute_batch("CREATE TABLE rivi (id BIGINT, s BIGINT, e BIGINT, seq BIGINT[], modes VARCHAR[], alive BOOLEAN);
INSERT INTO rivi VALUES (0, 9, 8, [9, 1, 5, 3, 13, 8], ['car'], true);
CREATE TABLE segmentti (id BIGINT PRIMARY KEY, s BIGINT, e BIGINT, ll DOUBLE[], tags VARCHAR, lim BIGINT, lahteet UTINYINT);
INSERT INTO segmentti VALUES (0, 1, 2, [], 'service,walk,running', NULL, 0), (1, 5, 2, [], 'living_street,walk', NULL, 0),
 (2, 3, 4, [], 'tertiary,walk', NULL, 0), (3, 13, 4, [], 'track,walk', NULL, 0), (4, 20, 21, [], 'service,car', NULL, 0),
 (5, 22, 23, [], 'living_street,car', NULL, 0), (6, 24, 25, [], 'tertiary,car', NULL, 0), (7, 26, 27, [], 'track,car', NULL, 0)").unwrap();
        assert_eq!(poista_kavelyn_umpipaat(&con), 1);
        let v: Vec<i64> = con.prepare("SELECT id FROM segmentti WHERE id < 4 ORDER BY id").unwrap()
            .query_map([], |r| r.get(0)).unwrap().map(|x| x.unwrap()).collect();
        assert_eq!(v, vec![0, 1, 3]);
    }

    /// Yksisuuntainen pysäköintikäytävä, johon pääsee vain permit-käytävän kautta, irtoaa: car poistuu ja segmentti,
    /// jolle ei jää kulkutapaa, poistuu. Kaksisuuntainen pääosa rajasolmusta 1 ja katkaistun tien päästä 4 jää,
    /// samoin rajasolmuun -9 päättyvä yksisuuntainen segmentti. Umpikuja 3->5->3 molempiin suuntiin jää.
    #[test]
    fn saavuttamaton_auto_poistuu() {
        let con = kanta();
        con.execute_batch("CREATE TABLE osm_node (id BIGINT, lon DOUBLE, lat DOUBLE); INSERT INTO osm_node (id) VALUES (1), (2), (3), (4), (5), (6), (7), (8), (30), (31);
CREATE TABLE osm_way (id BIGINT, nodes BIGINT[]); INSERT INTO osm_way VALUES (1, [100, 1, 2, 3, 4, 101]), (2, [30, 31, 3]);
CREATE TABLE pala (id BIGINT, way_id BIGINT, nodes BIGINT[]); INSERT INTO pala VALUES (0, 1, [1, 2, 3, 4]);
CREATE TABLE segmentti (id BIGINT PRIMARY KEY, s BIGINT, e BIGINT, ll DOUBLE[], tags VARCHAR, lim BIGINT, lahteet UTINYINT);
INSERT INTO segmentti VALUES (0, 1, 2, [], 'tertiary,car', NULL, 0), (1, 2, 1, [], 'tertiary,car', NULL, 0),
 (2, 2, 3, [], 'tertiary,car', NULL, 0), (3, 3, 2, [], 'tertiary,car', NULL, 0), (4, 3, 4, [], 'tertiary,car', NULL, 0),
 (5, 4, 3, [], 'tertiary,car', NULL, 0), (6, 3, 5, [], 'service,car', NULL, 0), (7, 5, 3, [], 'service,car', NULL, 0),
 (8, 2, 6, [], 'service,walk', NULL, 0), (9, 6, 7, [], 'service,car,walk', NULL, 0), (10, 7, 8, [], 'service,car', NULL, 0),
 (11, 8, 2, [], 'service,walk', NULL, 0), (12, 7, -9, [], 'service,car', NULL, 0)").unwrap();
        assert_eq!(poista_saavuttamaton_auto(&con, &alue()), 2);
        let v: Vec<(i64, String)> = con.prepare("SELECT id, tags FROM segmentti WHERE id >= 8 ORDER BY id").unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|x| x.unwrap()).collect();
        let odotettu = [(8, "service,walk"), (9, "service,walk"), (11, "service,walk"), (12, "service,car")];
        assert_eq!(v, odotettu.iter().map(|(i, t)| (*i, t.to_string())).collect::<Vec<_>>());
        let m: i64 = con.query_row("SELECT count(*) FROM segmentti WHERE id < 8", [], |r| r.get(0)).unwrap();
        assert_eq!(m, 8);
    }

    /// Digiroadiin liitetty yksisuuntainen tie 9->3, jolle ei pääse pääosasta, säilyttää car-merkinnän, koska siitä
    /// pääsee pääosaan. Sama OSM-tie 10->3 ilman Digiroadia ja Digiroadin tie 11->12, joka ei yhdy pääosaan, menettävät sen.
    #[test]
    fn digiroadin_yksisuuntainen_tulotie_jaa() {
        let con = kanta();
        con.execute_batch("CREATE TABLE osm_node (id BIGINT, lon DOUBLE, lat DOUBLE); INSERT INTO osm_node (id) VALUES (1), (2), (3), (9), (10), (11), (12);
CREATE TABLE osm_way (id BIGINT, nodes BIGINT[]); INSERT INTO osm_way VALUES (1, [100, 1, 2, 3]);
CREATE TABLE pala (id BIGINT, way_id BIGINT, nodes BIGINT[]); INSERT INTO pala VALUES (0, 1, [1, 2, 3]);
CREATE TABLE segmentti (id BIGINT PRIMARY KEY, s BIGINT, e BIGINT, ll DOUBLE[], tags VARCHAR, lim BIGINT, lahteet UTINYINT);
INSERT INTO segmentti VALUES (0, 1, 2, [], 'tertiary,car', NULL, 0), (1, 2, 1, [], 'tertiary,car', NULL, 0),
 (2, 2, 3, [], 'tertiary,car', NULL, 0), (3, 3, 2, [], 'tertiary,car', NULL, 0),
 (4, 9, 3, [], 'residential,car', NULL, 4), (5, 10, 3, [], 'residential,car', NULL, 0), (6, 11, 12, [], 'residential,car', NULL, 4)").unwrap();
        assert_eq!(poista_saavuttamaton_auto(&con, &alue()), 2);
        let v: Vec<i64> = con.prepare("SELECT id FROM segmentti ORDER BY id").unwrap()
            .query_map([], |r| r.get(0)).unwrap().map(|x| x.unwrap()).collect();
        assert_eq!(v, vec![0, 1, 2, 3, 4]);
    }

    /// Alueen polygoni on 0..10 x 0..10. Kaksisuuntainen tie 1-2-3 on sisällä, ja yksisuuntainen tie 3->4 jatkuu
    /// polygonin ulkopuolelle umpipäähän. Simple-lähteessä solmu 4 puuttuu taulusta osm_node, complete_ways-rajauksessa
    /// se on taulussa mutta polygonin ulkopuolella. Molemmissa solmu 3 on rajasolmu, joten tulotie ja sisäpuolinen osa säilyvät.
    #[test]
    fn rajan_yli_jatkuva_tie_sailyy() {
        for complete in [false, true] {
            let con = kanta();
            let solmut = if complete { "(1, 1.0, 5.0), (2, 4.0, 5.0), (3, 7.0, 5.0), (4, 12.0, 5.0)" } else { "(1, 1.0, 5.0), (2, 4.0, 5.0), (3, 7.0, 5.0)" };
            con.execute_batch(&format!("CREATE TABLE osm_node (id BIGINT, lon DOUBLE, lat DOUBLE); INSERT INTO osm_node VALUES {solmut};
CREATE TABLE osm_way (id BIGINT, nodes BIGINT[]); INSERT INTO osm_way VALUES (1, [1, 2, 3, 4]);
CREATE TABLE pala (id BIGINT, way_id BIGINT, nodes BIGINT[]); INSERT INTO pala VALUES (0, 1, [1, 2, 3, 4]);
CREATE TABLE segmentti (id BIGINT PRIMARY KEY, s BIGINT, e BIGINT, ll DOUBLE[], tags VARCHAR, lim BIGINT, lahteet UTINYINT);
INSERT INTO segmentti VALUES (0, 1, 2, [], 'tertiary,car', NULL, 0), (1, 2, 1, [], 'tertiary,car', NULL, 0),
 (2, 2, 3, [], 'tertiary,car', NULL, 0), (3, 3, 2, [], 'tertiary,car', NULL, 0), (4, 3, 4, [], 'tertiary,car', NULL, 0);
INSERT INTO alueraja VALUES ('00430', ST_GeomFromText('POLYGON((0 0, 10 0, 10 10, 0 10, 0 0))'))")).unwrap();
            assert_eq!(poista_saavuttamaton_auto(&con, &alue()), 0, "complete = {complete}");
            let car: i64 = con.query_row("SELECT count(*) FROM segmentti WHERE list_contains(string_split(tags, ',')[2:], 'car')", [], |r| r.get(0)).unwrap();
            assert_eq!(car, 5, "complete = {complete}");
        }
    }

    /// Kaksi aluetta taulussa, 00430 (0..10) ja 00431 (10..20). Tie 1-2 on kaksisuuntainen: solmu 1 (5 5) on 00430:ssa, ja
    /// solmu 2 (15 5) on 00431:ssä. Kolmio 4-5-6 on kokonaan 00430:ssa ja kulkee kaksisuuntaisesti.
    /// Jos vain 00430 rakennetaan, solmu 2 on rakentamattomalla alueella, joten solmu 1 on rajasolmu. Pääosa alkaa solmusta 1,
    /// kolmio ei yllä siihen, ja kolmion kuusi car-segmenttiä poistuvat. Jos 00431 rakennetaan, rajasolmua ei ole, pääosa alkaa
    /// tiheimmästä solmusta 4, ja tie 1-2 poistuu. Vain rakennettavien alueiden raja määrää, mikä on rajasolmu.
    #[test]
    fn rakentamattoman_alueen_naapuri_on_rajasolmu() {
        for (alueet, odotettu) in [(vec!["00430".to_string()], 6), (vec!["00430".to_string(), "00431".to_string()], 2)] {
            let con = kanta();
            con.execute_batch("CREATE TABLE osm_node (id BIGINT, lon DOUBLE, lat DOUBLE);
INSERT INTO osm_node VALUES (1, 5.0, 5.0), (2, 15.0, 5.0), (4, 2.0, 2.0), (5, 4.0, 2.0), (6, 3.0, 4.0);
CREATE TABLE osm_way (id BIGINT, nodes BIGINT[]); INSERT INTO osm_way VALUES (1, [1, 2]), (2, [4, 5, 6, 4]);
CREATE TABLE pala (id BIGINT, way_id BIGINT, nodes BIGINT[]); INSERT INTO pala VALUES (0, 1, [1, 2]), (1, 2, [4, 5, 6, 4]);
CREATE TABLE segmentti (id BIGINT PRIMARY KEY, s BIGINT, e BIGINT, ll DOUBLE[], tags VARCHAR, lim BIGINT, lahteet UTINYINT);
INSERT INTO segmentti VALUES (0, 1, 2, [], 'tertiary,car', NULL, 0), (1, 2, 1, [], 'tertiary,car', NULL, 0),
 (2, 4, 5, [], 'tertiary,car', NULL, 0), (3, 5, 4, [], 'tertiary,car', NULL, 0), (4, 5, 6, [], 'tertiary,car', NULL, 0),
 (5, 6, 5, [], 'tertiary,car', NULL, 0), (6, 6, 4, [], 'tertiary,car', NULL, 0), (7, 4, 6, [], 'tertiary,car', NULL, 0);
INSERT INTO alueraja VALUES ('00430', ST_GeomFromText('POLYGON((0 0, 10 0, 10 10, 0 10, 0 0))')),
  ('00431', ST_GeomFromText('POLYGON((10 0, 20 0, 20 10, 10 10, 10 0))'))").unwrap();
            assert_eq!(poista_saavuttamaton_auto(&con, &alueet), odotettu, "rakennettavat {alueet:?}");
        }
    }

    #[test]
    #[should_panic(expected = "segmentin 7 ll:ssä on alle kaksi pistettä")]
    fn yhden_pisteen_segmentti_pysayttaa() {
        let con = kanta();
        con.execute_batch("CREATE TABLE segmentti (id BIGINT, ll DOUBLE[]); INSERT INTO segmentti VALUES (1, [24.0, 60.0, 24.1, 60.1]), (7, [24.0, 60.0])").unwrap();
        tarkista_pisteet(&con);
    }

    #[test]
    fn kahden_pisteen_segmentti_kelpaa() {
        let con = kanta();
        con.execute_batch("CREATE TABLE segmentti (id BIGINT, ll DOUBLE[]); INSERT INTO segmentti VALUES (1, [24.0, 60.0, 24.1, 60.1])").unwrap();
        tarkista_pisteet(&con);
    }

    fn rajatiedosto(nimi: &str, n: usize) -> std::path::PathBuf {
        let f = std::env::temp_dir().join(format!("{nimi}-{}.geojson", std::process::id()));
        let feat = r#"{"type":"Feature","properties":{"posti_alue":"00000"},"geometry":{"type":"Polygon","coordinates":[[[24,60],[25,60],[25,61],[24,60]]]}}"#;
        std::fs::write(&f, format!(r#"{{"type":"FeatureCollection","features":[{}]}}"#, vec![feat; n].join(","))).unwrap();
        f
    }

    #[test]
    #[should_panic(expected = "on 2 riviä, odotettiin yhtä")]
    fn kahden_rivin_rajatiedosto_pysayttaa() {
        lue_raja(&kanta(), "00000", &rajatiedosto("raja2", 2));
    }

    /// Nimitagit kunnan kielillä ensisijainen ensin, Ahvenanmaalla vain ruotsiksi, OSM name ensisijaiselle kielelle,
    /// pilkku välilyönniksi, ilman kuntaa ei nimeä, ja sarake nimi poistuu.
    #[test]
    fn nimet_kunnan_kielilla() {
        let con = kanta();
        con.execute_batch("CREATE TABLE kunta (kunta VARCHAR, geom GEOMETRY);
INSERT INTO kunta VALUES ('091', ST_GeomFromText('POLYGON((0 0, 10 0, 10 10, 0 10, 0 0))')), ('478', ST_GeomFromText('POLYGON((10 0, 20 0, 20 10, 10 10, 10 0))')),
  ('005', ST_GeomFromText('POLYGON((20 0, 30 0, 30 10, 20 10, 20 0))')), ('599', ST_GeomFromText('POLYGON((30 0, 40 0, 40 10, 30 10, 30 0))'));
CREATE TABLE kunta_kieli (kuntanumero VARCHAR, ensisijainen VARCHAR, toissijainen VARCHAR);
INSERT INTO kunta_kieli VALUES ('091', 'fi', 'sv'), ('478', 'sv', NULL), ('005', 'fi', NULL), ('599', 'sv', 'fi');
CREATE TABLE segmentti (id BIGINT, s BIGINT, e BIGINT, ll DOUBLE[], tags VARCHAR, lim BIGINT, lahteet UTINYINT, nimi VARCHAR[]);
INSERT INTO segmentti VALUES (1, 1, 2, [1, 1, 2, 2], 'residential,car', NULL, 0, ['Turvapolku', 'Värnstigen', '']),
  (2, 1, 2, [11, 1, 12, 2], 'residential,car', NULL, 0, ['Torikatu', 'Torggatan', '']),
  (3, 1, 2, [21, 1, 22, 2], 'residential,car', NULL, 0, ['', '', 'Kylä, tie']),
  (4, 1, 2, [31, 1, 32, 2], 'residential,car', NULL, 0, ['Kauppakatu', 'Handelsgatan', '']),
  (5, 1, 2, [41, 1, 42, 2], 'residential,car', NULL, 0, ['Ulkona', '', '']),
  (6, 1, 2, [1, 1, 2, 2], 'footway,walk', NULL, 0, ['', '', '']),
  (7, 1, 2, [1, 1, 2, 2], 'footway,walk', NULL, 0, NULL)").unwrap();
        let n = lisaa_nimet(&con);
        let v: Vec<String> = con.prepare("SELECT tags FROM segmentti ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().map(|x| x.unwrap()).collect();
        assert_eq!(v, vec!["residential,car,name:fi:Turvapolku,name:sv:Värnstigen", "residential,car,name:sv:Torggatan",
            "residential,car,name:fi:Kylä  tie", "residential,car,name:sv:Handelsgatan,name:fi:Kauppakatu", "residential,car", "footway,walk", "footway,walk"]);
        assert_eq!(n, (3, 3, 2, 3, 1, 1));
        let sarake: i64 = con.query_row("SELECT count(*) FROM duckdb_columns() WHERE table_name = 'segmentti' AND column_name = 'nimi'", [], |r| r.get(0)).unwrap();
        assert_eq!(sarake, 0);
    }

    #[test]
    fn yhden_rivin_rajatiedosto_luetaan() {
        let con = kanta();
        lue_raja(&con, "00000", &rajatiedosto("raja1", 1));
        let n: i64 = con.query_row("SELECT count(*) FROM alueraja", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
    }
}

/// Taulu alue_segmentti: alueen segmentit rajakatkaisun jälkeen järjestysnumeron n mukaan. Geometria on aluetiedoston
/// muodossa, little-endian Int32 lon,lat, kiintopiste 1e-7 astetta.
pub fn luo_alue_segmentti(con: &duckdb::Connection) {
    con.execute_batch("CREATE OR REPLACE TABLE alue_segmentti (alue VARCHAR, n BIGINT, start_node BIGINT, end_node BIGINT, geometry BLOB, tags VARCHAR, nopeusrajoitus BIGINT, lahteet UTINYINT)").unwrap();
}

/// Taulun segmentti s-rivin ll aluetiedoston geometriaksi SQL:llä: little-endian Int32 lon,lat, kiintopiste 1e-7 astetta.
/// Pyöristyksen jälkeen peräkkäiset identtiset pisteet poistetaan kuten funktiossa geometria_blob. Piste säilyy, kun se
/// eroaa edellisestä pisteestä, ja vertailu lukee vain kaksi pistettä, joten kysely on lineaarinen rivin pistemäärässä.
const GEOMETRIA_SQL: &str = "unhex(array_to_string(list_transform(list_transform(flatten(CASE
  WHEN len(list_filter(range(len(s.ll) // 2), lambda i: i = 0 OR round(s.ll[2 * i + 1] * 1e7)::BIGINT <> round(s.ll[2 * i - 1] * 1e7)::BIGINT OR round(s.ll[2 * i + 2] * 1e7)::BIGINT <> round(s.ll[2 * i] * 1e7)::BIGINT)) >= 2
  THEN list_transform(list_filter(range(len(s.ll) // 2), lambda i: i = 0 OR round(s.ll[2 * i + 1] * 1e7)::BIGINT <> round(s.ll[2 * i - 1] * 1e7)::BIGINT OR round(s.ll[2 * i + 2] * 1e7)::BIGINT <> round(s.ll[2 * i] * 1e7)::BIGINT),
    lambda i: [round(s.ll[2 * i + 1] * 1e7)::BIGINT, round(s.ll[2 * i + 2] * 1e7)::BIGINT])
  ELSE [[round(s.ll[1] * 1e7)::BIGINT, round(s.ll[2] * 1e7)::BIGINT], [round(s.ll[len(s.ll) - 1] * 1e7)::BIGINT, round(s.ll[len(s.ll)] * 1e7)::BIGINT]] END),
  lambda v: lpad(to_hex(v & 4294967295), 8, '0')), lambda h: h[7:8] || h[5:6] || h[3:4] || h[1:2]), ''))";

/// Pisteet ll (lon,lat,...) aluetiedoston geometriaksi: little-endian Int32, kiintopiste 1e-7 astetta. Peräkkäiset pisteet,
/// jotka ovat pyöristyksen jälkeen samat, kirjoitetaan kerran; jos jäljelle jäisi yksi piste, kirjoitetaan ensimmäinen ja viimeinen.
pub fn geometria_blob(ll: &[f64]) -> Vec<u8> {
    let p: Vec<(i32, i32)> = ll.chunks(2).map(|c| ((c[0] * 1e7).round() as i32, (c[1] * 1e7).round() as i32)).collect();
    let mut q: Vec<(i32, i32)> = vec![];
    for &x in &p { if q.last() != Some(&x) { q.push(x); } }
    if q.len() < 2 && !p.is_empty() { q = vec![p[0], p[p.len() - 1]]; }
    q.iter().flat_map(|&(x, y)| x.to_le_bytes().into_iter().chain(y.to_le_bytes())).collect()
}

/// Rajausajon alue: kaikki taulun segmentti rivit tunnisteen järjestyksessä tauluun alue_segmentti SQL:llä, jolloin
/// segmentit eivät kulje Rustin muistin kautta.
pub fn kirjoita_kaikki_alueelle(con: &duckdb::Connection, alue: &str) {
    con.execute(&format!("INSERT INTO alue_segmentti
SELECT ?, row_number() OVER (ORDER BY s.id) - 1, s.s, s.e, {GEOMETRIA_SQL}, s.tags, s.lim, s.lahteet FROM segmentti s"), [alue]).unwrap();
}

/// Rivit järjestysnumerosta alku alkaen.
pub fn kirjoita_alue_segmentit<'a>(con: &duckdb::Connection, alue: &str, alku: i64, segs: impl Iterator<Item = &'a Seg>) {
    let mut ap = con.appender("alue_segmentti").unwrap();
    for (i, s) in segs.enumerate() {
        let blob = geometria_blob(&s.ll);
        ap.append_row(duckdb::params![alue, alku + i as i64, s.s, s.e, blob, s.tags, s.lim, s.lahteet]).unwrap();
    }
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

/// Yksi tieverkkotiedosto: segmentit ja meta-taulu, tietomalli.md Segmentti tieverkossa. Rivit tulevat taulusta
/// alue_segmentti, ja DuckDB:n sqlite-laajennus kirjoittaa ne INSERT ... SELECT -lauseella. Skeeman ja VACUUMin tekee
/// rusqlite, koska tiedoston pitää pysyä tavulleen samana: laajennuksen CREATE TABLE kirjoittaa skeemaan DuckDB:n
/// tyyppinimet (VARCHAR, BIGINT), VACUUM ei onnistu laajennuksen avoimen transaktion sisällä, ja tiedoston otsakkeeseen
/// jää viimeksi kirjoittaneen SQLiten versio (laajennuksessa 3.39.1, rusqlitessa 3.46.0), mitattu 8.12.2026.
pub fn write_db(con: &duckdb::Connection, path: &std::path::Path, alue: &str, polygon: &str, osm_base: &str) {
    let _ = std::fs::remove_file(&path);
    rusqlite::Connection::open(&path).unwrap().execute_batch("PRAGMA journal_mode=OFF; PRAGMA synchronous=OFF; CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL); CREATE TABLE segment (start_node INTEGER NOT NULL, end_node INTEGER NOT NULL, geometry BLOB NOT NULL, tags TEXT NOT NULL, nopeusrajoitus INTEGER);").unwrap();
    let lahteet: u8 = con.query_row("SELECT coalesce(bit_or(lahteet), 0) FROM alue_segmentti WHERE alue = ?", [alue], |r| r.get(0)).unwrap();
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
        meta.push(("helsinki", "Helsinki avoindata:YLRE_Katu_ja_viherosat_kevytliikenne_alue osan_leveys ja avoindata:YLRE_Katu_ja_viherosat_ajorata_alue ajoradan reunat, CC BY 4.0".into()));
        attribution.push_str("\nHelsingin kaupunki, CC BY 4.0");
    }
    if lahteet & LAHDE_MML != 0 {
        if let Some(m) = LAHDE.get().and_then(|l| l.2.clone()) {
            meta.push(("mml", m));
            attribution.push_str("\nMaanmittauslaitos, maastotietokanta, CC BY 4.0");
        }
    }
    meta.push(("attribution", attribution));
    // Laajennus on DuckDB:n välimuistissa; LOAD ei lataa verkosta.
    con.execute_batch("LOAD sqlite").unwrap();
    con.execute("ATTACH ? AS aluetiedosto (TYPE SQLITE)", [path.to_str().unwrap()]).unwrap();
    con.execute_batch("BEGIN").unwrap();
    con.execute("INSERT INTO aluetiedosto.segment SELECT start_node, end_node, geometry, tags, nopeusrajoitus FROM alue_segmentti WHERE alue = ? ORDER BY n", [alue]).unwrap();
    for (k, v) in meta { con.execute("INSERT INTO aluetiedosto.meta VALUES (?, ?)", [k, v.as_str()]).unwrap(); }
    con.execute_batch("COMMIT; DETACH aluetiedosto").unwrap();
    rusqlite::Connection::open(&path).unwrap().execute_batch("VACUUM").unwrap();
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

/// Elävät taajaman yli 200 m rivit taulusta rivi tunnisteen järjestyksessä; vain nämä Rust katkaisee, main.rs write_row.
pub fn katkaistavat_rivit(con: &duckdb::Connection) -> Vec<(i64, crate::harm::Row)> {
    use duckdb::types::Value;
    let lista = |v: Value| -> Vec<Value> { match v { Value::List(l) => l, v => panic!("rivin lista ei ole lista: {v:?}") } };
    let mut st = con.prepare("SELECT id, s, e, seq, coords, len, changed, tag, modes, lim, taaj, lahteet, nimi FROM rivi WHERE alive AND taaj AND len > 200 ORDER BY id").unwrap();
    st.query_map([], |r| Ok((r.get::<_, i64>(0)?, crate::harm::Row {
        s: r.get(1)?, e: r.get(2)?,
        seq: lista(r.get(3)?).into_iter().map(|x| match x { Value::BigInt(v) => v, x => panic!("solmu ei ole BIGINT: {x:?}") }).collect(),
        coords: lista(r.get(4)?).into_iter().map(|x| match x { Value::Double(v) => v, x => panic!("koordinaatti ei ole DOUBLE: {x:?}") }).collect(),
        len: r.get(5)?, changed: r.get(6)?, tag: r.get(7)?,
        modes: lista(r.get(8)?).into_iter().map(|x| match x { Value::Text(v) => v, x => panic!("kulkutapa ei ole teksti: {x:?}") }).collect(),
        lim: r.get(9)?, taaj: r.get(10)?, alive: true, lahteet: r.get(11)?,
        nimi: lista(r.get(12)?).into_iter().map(|x| match x { Value::Text(v) => v, x => panic!("nimi ei ole teksti: {x:?}") }).collect() }))).unwrap().map(|x| x.unwrap()).collect()
}

/// Taulu segmentti taulusta rivi delta-protokollalla, toteutussuunnitelma-duckdb-rust.md kohta 3.2. katk on Rustin
/// katkaisemien rivien segmentit (rivin tunniste, osan järjestys, segmentti). Muut elävät rivit SQL muuntaa yhdeksi
/// segmentiksi: muuttumattoman rivin pisteet ovat solmujen lon,lat taulusta osm_node, muuttuneen rivin koordinaatit
/// muunnetaan ST_Transformilla. Tagit ovat tie, kulkutavat ja taajama. Tunniste on järjestysnumero rivin ja osan mukaan.
pub fn kirjoita_segmentit(con: &duckdb::Connection, katk: impl Iterator<Item = (i64, i64, Seg)>) {
    use duckdb::types::Value;
    con.execute_batch("CREATE OR REPLACE TEMP TABLE segmentti_osa (rivi BIGINT, osa BIGINT, s BIGINT, e BIGINT, ll DOUBLE[], tags VARCHAR, lim BIGINT, lahteet UTINYINT)").unwrap();
    {
        let mut ap = con.appender("segmentti_osa").unwrap();
        for (rivi, osa, s) in katk {
            ap.append_row(duckdb::params![rivi, osa, s.s, s.e, Value::List(s.ll.iter().map(|&x| Value::Double(x)).collect()), s.tags, s.lim, s.lahteet]).unwrap();
        }
    }
    con.execute_batch("INSERT INTO segmentti_osa
WITH r AS (SELECT * FROM rivi WHERE alive AND NOT (taaj AND len > 200)),
p AS (
  SELECT r.id, u.i, n.lon x, n.lat y FROM r, unnest(r.seq) WITH ORDINALITY u(nid, i) JOIN osm_node n ON n.id = u.nid WHERE NOT r.changed
  UNION ALL
  SELECT id, i, ST_X(g), ST_Y(g) FROM (
    SELECT r.id, u.i, ST_Transform(ST_Point(r.coords[2 * u.i + 1], r.coords[2 * u.i + 2]), 'EPSG:3067', 'EPSG:4326', true) g
    FROM r, unnest(range(len(r.coords) // 2)) u(i) WHERE r.changed)),
l AS (SELECT id, flatten(list([x, y] ORDER BY i)) ll FROM p GROUP BY id)
SELECT r.id, 0, r.s, r.e, l.ll, array_to_string(list_concat([r.tag], r.modes, CASE WHEN r.taaj THEN ['taajama'] ELSE [] END), ','), r.lim, r.lahteet
FROM r JOIN l USING (id);
CREATE OR REPLACE TABLE segmentti (id BIGINT PRIMARY KEY, s BIGINT, e BIGINT, ll DOUBLE[], tags VARCHAR, lim BIGINT, lahteet UTINYINT, nimi VARCHAR[])").unwrap();
    crate::aanestys::luo_delta(con, "segmentti");
    con.execute_batch("INSERT INTO segmentti_delta SELECT row_number() OVER (ORDER BY o.rivi, o.osa) - 1, o.s, o.e, o.ll, o.tags, o.lim, o.lahteet, r.nimi, 'lisays'
FROM segmentti_osa o LEFT JOIN rivi r ON r.id = o.rivi;
DROP TABLE segmentti_osa").unwrap();
    crate::aanestys::sovella_delta(con, "segmentti", &["id"]);
}

/// Kadun nimen tagit, käyttäjä 9.12.2026 ja tietomalli.md Segmentti: segmentin tags-listan loppuun name:<kieli>:<nimi>
/// segmentin kunnan kielillä taulusta kunta_kieli, ensisijainen kieli ensin. Kunta on se taulun kunta kunta, jonka
/// sisällä segmentin keskipiste on; päällekkäisistä pienin kuntanumero. Nimi kielellä on sarakkeen nimi fi- tai sv-alkio;
/// kun kumpaakaan ei ole, OSM name on ensisijaisen kielen nimi. Pilkku korvataan välilyönnillä, koska tags on pilkuin
/// eroteltu. Segmentti ilman kuntaa tai nimeä ei saa name-tagia. Sarake nimi poistetaan lopuksi. Palauttaa
/// (name:fi, name:sv, molemmat, ei nimeä, pilkkuja korvattu, ei kuntaa).
pub fn lisaa_nimet(con: &duckdb::Connection) -> (i64, i64, i64, i64, i64, i64) {
    let kieli: i64 = con.query_row("SELECT count(*) FROM duckdb_tables() WHERE table_name = 'kunta_kieli'", [], |r| r.get(0)).unwrap();
    let k = if kieli > 0 { "SELECT ensisijainen, toissijainen, kuntanumero FROM kunta_kieli" } else { "SELECT NULL::VARCHAR ensisijainen, NULL::VARCHAR toissijainen, NULL::VARCHAR kuntanumero WHERE false" };
    con.execute_batch(&format!("CREATE OR REPLACE TEMP TABLE seg_nimi AS
WITH g AS (SELECT id, nimi, ST_LineInterpolatePoint(ST_MakeLine(list_transform(range(len(ll) // 2), lambda i: ST_Point(ll[2 * i + 1], ll[2 * i + 2]))), 0.5) p
  FROM segmentti WHERE nimi IS NOT NULL AND len(list_filter(nimi, lambda x: x <> '')) > 0),
kk AS ({k}),
gk AS (SELECT g.id, g.nimi, kk.ensisijainen e1, nullif(kk.toissijainen, '') e2 FROM g JOIN kunta ku ON ST_Within(g.p, ku.geom) JOIN kk ON kk.kuntanumero = ku.kunta
  QUALIFY row_number() OVER (PARTITION BY g.id ORDER BY ku.kunta) = 1),
n AS (SELECT id, e1, e2, CASE WHEN nimi[1] = '' AND nimi[2] = '' THEN [nimi[3], ''] ELSE [nimi[1], nimi[2]] END nn,
  nimi[1] = '' AND nimi[2] = '' osm FROM gk),
l AS (SELECT id, list_filter([[e1, CASE WHEN osm THEN nn[1] WHEN e1 = 'fi' THEN nn[1] WHEN e1 = 'sv' THEN nn[2] END],
  [e2, CASE WHEN osm OR e2 IS NULL THEN NULL WHEN e2 = 'fi' THEN nn[1] WHEN e2 = 'sv' THEN nn[2] END]], lambda x: x[1] IS NOT NULL AND coalesce(x[2], '') <> '') t FROM n)
SELECT id, t FROM l WHERE len(t) > 0")).unwrap();
    let q = |s: &str| con.query_row(s, [], |r| r.get::<_, i64>(0)).unwrap();
    let ei_kuntaa = q(&format!("SELECT count(*) FROM segmentti g WHERE nimi IS NOT NULL AND len(list_filter(nimi, lambda x: x <> '')) > 0
  AND NOT EXISTS (SELECT 1 FROM kunta ku JOIN ({k}) kk ON kk.kuntanumero = ku.kunta
    WHERE ST_Within(ST_LineInterpolatePoint(ST_MakeLine(list_transform(range(len(g.ll) // 2), lambda i: ST_Point(g.ll[2 * i + 1], g.ll[2 * i + 2]))), 0.5), ku.geom))"));
    let pilkku = q("SELECT count(*) FROM seg_nimi, unnest(t) u(x) WHERE contains(x[2], ',')");
    let fi = q("SELECT count(*) FROM seg_nimi WHERE list_contains(list_transform(t, lambda x: x[1]), 'fi')");
    let sv = q("SELECT count(*) FROM seg_nimi WHERE list_contains(list_transform(t, lambda x: x[1]), 'sv')");
    let mol = q("SELECT count(*) FROM seg_nimi WHERE len(t) = 2");
    con.execute_batch("UPDATE segmentti g SET tags = g.tags || ',' || array_to_string(list_transform(n.t, lambda x: 'name:' || x[1] || ':' || replace(x[2], ',', ' ')), ',')
FROM seg_nimi n WHERE g.id = n.id;
DROP TABLE seg_nimi; ALTER TABLE segmentti DROP COLUMN nimi").unwrap();
    let ei = q("SELECT count(*) FROM segmentti WHERE NOT contains(tags, ',name:')");
    (fi, sv, mol, ei, pilkku, ei_kuntaa)
}

/// Nopeusrajoitus vain ajoneuvon segmentille: tieliikennelaki 729/2018 liite, C32 ja C34 osoittavat ajoneuvon
/// suurimman sallitun nopeuden. Segmentti, jonka kulkutavoissa ei ole car eikä bicycle, saa NULL. Palauttaa rivimäärän.
pub fn rajoitus_vain_ajoneuvolle(con: &duckdb::Connection) -> usize {
    con.execute("UPDATE segmentti SET lim = NULL WHERE lim IS NOT NULL AND NOT list_has_any(string_split(tags, ','), ['car', 'bicycle'])", []).unwrap()
}

/// Kulkutapojen siivous SQL:llä deltana. Suunnattu solmupari ja kulkutapa yksilöivät segmentin, tietomalli.md Segmentti
/// tieverkossa. Taajaman katkaisu välisolmuista voi tehdä samasta yhteisestä polun osasta saman palan usealle riville,
/// kun risteysryhmän viivat jatkuvat tunnistesolmuun samaa reittiä. Kulkutapa jää ensimmäiselle segmentille tunnisteen
/// ja tagin sijainnin järjestyksessä; tagien ensimmäinen osa on tie ja taajama säilyy aina. Segmentti, jolle ei jää muuta
/// kulkutapaa kuin taajama, poistetaan. Palauttaa deltan rivimäärän.
pub fn siivoa_kulkutavat(con: &duckdb::Connection, rakennettavat: &[String]) -> i64 {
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
    let n = crate::aanestys::sovella_delta(con, "segmentti", &["id"]) + poista_kavelyn_umpipaat(con);
    let auto = poista_saavuttamaton_auto(con, rakennettavat);
    eprintln!("autoverkon pääosasta irrallisia car-segmenttejä {auto}");
    n + auto
}

/// Autolla kuljettavan segmentin on oltava yhteydessä autoverkon pääosaan molempiin suuntiin. Pääosa on suunnatun
/// car-verkon vahvasti yhtenäinen komponentti, joka sisältää ulkomaailman: rajasolmuista pääsee ulos ja ulkoa
/// rajasolmuihin. Rajasolmu on negatiivinen tunniste tai solmu, jonka vieressä tien osm_way solmulistassa on solmu,
/// jota ei ole taulussa osm_node, eli alueen reunalla katkaistun tien pää, tai solmu tiellä, jolla ei ole palaa
/// taulussa pala, eli rajauksessa pois jääneellä tiellä. Johdettu koordinaattori 14.12.2026: rajasolmu on myös solmu,
/// jonka naapuri on rakennettavan alueen polygonin (taulu alueraja, rakennettavat alueet, ks. lue_rakennettavat) ulkopuolella,
/// jolloin rajasolmu riippuu alueen rajasta eikä rajaustavasta (osmium simple vs complete_ways). Jos rajasolmuja ei ole, lähtösolmu on
/// solmu, jossa on eniten car-segmenttien päitä, tasatilanteessa pienin tunniste. Pääosa on lähtösolmuista
/// eteenpäin ja taaksepäin saavutettavien solmujen leikkaus. Segmentti kuuluu pääosaan, kun molemmat päät ovat
/// pääosassa tai jompikumpi pää on rajasolmu. Digiroadiin liitetty segmentti, lahteet-bitti LAHDE_DR, säilyy myös, kun
/// kumpikin pää on yhteydessä pääosaan ainakin toiseen suuntaan, eli lähtösolmuista pääsee päähän tai päästä lähtösolmuihin:
/// Digiroad näyttää yksisuuntaisen ajoneuvotien, esim. Asetelmankuja AJOSUUNTA 3, vaikka sisääntulo puuttuu aineistosta.
/// Muilta car-segmenteiltä poistetaan car; segmentti, jolle ei jää muuta
/// kulkutapaa kuin taajama, poistetaan. Palauttaa deltan rivimäärän eli car-merkinnän menettäneiden segmenttien määrän.
pub fn poista_saavuttamaton_auto(con: &duckdb::Connection, rakennettavat: &[String]) -> i64 {
    assert!(!rakennettavat.is_empty(), "rakennettavia alueita ei ole");
    // Rakennettavat alueet SQL-listana. Alueen nimi on postinumero tai rajauksen tiedostonimi, joista lainausmerkit poistetaan.
    let lista = rakennettavat.iter().map(|a| format!("'{}'", a.replace('\'', "''"))).collect::<Vec<_>>().join(",");
    crate::aanestys::luo_delta(con, "segmentti");
    con.execute_batch(&format!("CREATE OR REPLACE TEMP TABLE auto_reuna AS
SELECT g.id, g.s, g.e, g.lahteet FROM segmentti g WHERE list_contains(string_split(g.tags, ',')[2:], 'car');
CREATE OR REPLACE TEMP TABLE auto_raja AS
WITH solmut AS (SELECT s x FROM auto_reuna UNION SELECT e FROM auto_reuna),
w AS (SELECT nodes::BIGINT[] n FROM osm_way),
naapuri AS (
  SELECT n[i] x, n[i - 1] y FROM w, range(2, len(n) + 1) r(i)
  UNION ALL SELECT n[i], n[i + 1] FROM w, range(1, len(n)) r(i)),
ulko AS (
  SELECT DISTINCT o.id FROM osm_node o, (SELECT ST_Union_Agg(geom) g FROM alueraja WHERE alue IN ({lista})) a
  WHERE o.id IN (SELECT y FROM naapuri) AND NOT ST_Contains(a.g, ST_Point(o.lon, o.lat))),
vieras AS (
  SELECT DISTINCT x FROM naapuri WHERE y NOT IN (SELECT id FROM osm_node) OR y IN (SELECT id FROM ulko)
  UNION SELECT unnest(nodes::BIGINT[]) FROM osm_way WHERE id NOT IN (SELECT way_id FROM pala))
SELECT x FROM solmut WHERE x < 0 OR x IN (SELECT x FROM vieras);
CREATE OR REPLACE TEMP TABLE auto_alku AS
SELECT x FROM auto_raja
UNION ALL
SELECT x FROM (SELECT x, count(*) c FROM (SELECT s x FROM auto_reuna UNION ALL SELECT e FROM auto_reuna) GROUP BY x ORDER BY c DESC, x LIMIT 1)
WHERE NOT EXISTS (SELECT 1 FROM auto_raja);
CREATE OR REPLACE TEMP TABLE auto_paa AS
WITH RECURSIVE eteen(x) AS (SELECT x FROM auto_alku UNION SELECT r.e FROM auto_reuna r JOIN eteen ON r.s = eteen.x),
taakse(x) AS (SELECT x FROM auto_alku UNION SELECT r.s FROM auto_reuna r JOIN taakse ON r.e = taakse.x)
SELECT x, count(*) = 2 paa FROM (SELECT DISTINCT x, 1 k FROM eteen UNION ALL SELECT DISTINCT x, 2 FROM taakse) GROUP BY x;
INSERT INTO segmentti_delta BY NAME
WITH irti AS (
  SELECT id FROM auto_reuna r
  WHERE NOT ((r.s IN (SELECT x FROM auto_paa WHERE paa) AND r.e IN (SELECT x FROM auto_paa WHERE paa))
    OR (r.lahteet & {LAHDE_DR} <> 0 AND r.s IN (SELECT x FROM auto_paa) AND r.e IN (SELECT x FROM auto_paa))
    OR r.s IN (SELECT x FROM auto_raja) OR r.e IN (SELECT x FROM auto_raja))),
uusi AS (
  SELECT g.*, list_concat([t[1]], list_filter(t[2:], lambda x: x <> 'car')) u
  FROM (SELECT *, string_split(tags, ',') t FROM segmentti) g WHERE g.id IN (SELECT id FROM irti))
SELECT * EXCLUDE (u, t) REPLACE (array_to_string(u, ',') AS tags),
  CASE WHEN len(list_filter(u[2:], lambda x: x <> 'taajama')) = 0 THEN 'poisto' ELSE 'muutos' END muutos
FROM uusi;
DROP TABLE auto_reuna; DROP TABLE auto_raja; DROP TABLE auto_alku; DROP TABLE auto_paa")).unwrap();
    crate::aanestys::sovella_delta(con, "segmentti", &["id"])
}

/// Ajoneuvotien ajoradan kävely ei pääty kävelyn umpikujaan, jossa tie jatkuu autolle, esim. foot=no-liikenneympyrään.
/// Ajoradan rivi on segmentti, jonka tie on jonkin autosegmentin tie eikä living_street, pedestrian, service tai track,
/// koska pihakadulla jalankulku on sallittu koko kadulla (tieliikennelaki 43 §) ja huoltotiellä kävellään ajoradalla. Solmu on kävelyn umpipää, kun siihen päättyvät
/// kävelysegmentit kulkevat kaikki saman solmuparin välillä. Auto jatkuu solmusta, kun solmu on elävän autorivin
/// välisolmu tai päätesolmu vähintään kahdella eri solmuparilla; tien oikea pää ei siis täytä ehtoa. Rajasolmuun,
/// negatiivinen tunniste, ei kosketa. Umpipään ajoradan segmentiltä poistetaan walk ja running; segmentti, jolle ei jää
/// muuta kulkutapaa kuin taajama, poistetaan. Toistetaan deltoina, kunnes muutoksia ei tule, koska poisto voi tehdä
/// naapurista uuden umpipään. Palauttaa deltojen rivimäärän yhteensä.
pub fn poista_kavelyn_umpipaat(con: &duckdb::Connection) -> i64 {
    let mut yht = 0;
    loop {
        crate::aanestys::luo_delta(con, "segmentti");
        con.execute_batch("INSERT INTO segmentti_delta BY NAME
WITH t AS (SELECT id, string_split(tags, ',') t FROM segmentti),
luokka AS (SELECT DISTINCT t[1] l FROM t WHERE list_contains(t[2:], 'car') AND t[1] NOT IN ('living_street', 'pedestrian', 'service', 'track')),
w AS (SELECT g.id, g.s, g.e FROM segmentti g JOIN t USING (id) WHERE list_has_any(t.t[2:], ['walk', 'running'])),
paa AS (SELECT id, s x, least(s, e) a, greatest(s, e) b FROM w UNION ALL SELECT id, e, least(s, e), greatest(s, e) FROM w),
aste AS (SELECT x, count(DISTINCT (a, b)) n FROM paa GROUP BY x),
autot AS (SELECT s, e, seq FROM rivi WHERE alive AND list_contains(modes, 'car')),
jatkuu AS (
  SELECT DISTINCT u.x FROM autot, unnest(list_slice(seq, 2, len(seq) - 1)) u(x)
  UNION
  SELECT x FROM (SELECT s x, least(s, e) a, greatest(s, e) b FROM autot UNION ALL SELECT e, least(s, e), greatest(s, e) FROM autot)
  GROUP BY x HAVING count(DISTINCT (a, b)) >= 2),
umpi AS (SELECT DISTINCT p.id FROM paa p JOIN aste USING (x) JOIN jatkuu USING (x) WHERE aste.n = 1 AND p.x > 0),
uusi AS (
  SELECT g.*, list_concat([t.t[1]], list_filter(t.t[2:], lambda x: x NOT IN ('walk', 'running'))) u
  FROM segmentti g JOIN t USING (id) JOIN luokka ON t.t[1] = luokka.l WHERE g.id IN (SELECT id FROM umpi))
SELECT * EXCLUDE (u) REPLACE (array_to_string(u, ',') AS tags),
  CASE WHEN len(list_filter(u[2:], lambda x: x <> 'taajama')) = 0 THEN 'poisto' ELSE 'muutos' END muutos
FROM uusi").unwrap();
        let n = crate::aanestys::sovella_delta(con, "segmentti", &["id"]);
        if n == 0 { return yht; }
        yht += n;
    }
}
