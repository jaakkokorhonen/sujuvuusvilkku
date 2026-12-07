//! Rakennuksen lähdetietokanta muistiin, issue 40 ja tietomalli.md Rakennuksen lähdetietokanta.
//! Lukee OSM:n tiet ja niiden solmut Geofabrikin pbf:stä, Digiroadin linkit, leveydet, nopeusrajoitukset ja
//! liikennemerkit, taajama-alueet, Helsingin kevytliikennealueet, maastotietokannan polut ja ajopolut sekä
//! postinumero- ja kuntarajat. Korvaa aiemman skriptin scripts/lahteet-duckdb.py, lauseet ovat samat.
//!   LAHDE  geofabrik/finland-latest.osm.pbf ja tieverkko-lahteet/ (digiroad, liikennemerkit, mml, taajama.json, helsinki-kevytliikenne.json)
//!   RAJAT  postinumerot/*.geojson ja kunnat/*.geojson
//! OSM:n aikaleima luetaan pbf:n otsakkeesta komennolla osmium fileinfo tauluun lahde_meta.
//! ST_Read ei hyväksy tähtipolkuja, joten tiedostot luetellaan yksitellen.
//! Kanta on muistissa. Ympäristömuuttuja TIEVERKKO_KANTA=POLKU.duckdb tallentaa sen tiedostoon vianetsintää varten.
use std::path::{Path, PathBuf};
use std::time::Instant;

// Sama highway-lista kuin scripts/rakenna-alueet.sh osmium tags-filter
const HW: &str = "motorway motorway_link trunk trunk_link primary primary_link secondary secondary_link tertiary tertiary_link unclassified residential living_street service track path steps pedestrian platform footway cycleway bridleway winter_road ice_road";
// Tunnisteet johdetaan kentästä mtk_id, päätös 7.12.2026 tietomallissa: tie MML_WAY + mtk_id ja solmu
// MML_NODE + mtk_id * MML_PISTEET + pisteen järjestysnumero.
const MML_WAY: i64 = 1_000_000_000_000_000;
const MML_NODE: i64 = 2_000_000_000_000_000;
const MML_PISTEET: i64 = 10_000;

fn q(s: impl AsRef<str>) -> String { format!("'{}'", s.as_ref().replace('\'', "''")) }

/// Tiedostot dir/*/*/name aakkosjärjestyksessä kuten Pythonin sorted(glob).
fn files2(dir: &Path, name: &str) -> Vec<String> {
    let mut v = vec![];
    let ls = |d: &Path| -> Vec<PathBuf> { std::fs::read_dir(d).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default() };
    for a in ls(dir) { for b in ls(&a) { let f = b.join(name); if f.is_file() { v.push(f.to_string_lossy().to_string()); } } }
    v.sort();
    v
}

/// Tiedostot dir/*suffix aakkosjärjestyksessä.
fn files1(dir: &Path, suffix: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path())
        .filter(|p| p.is_file() && p.file_name().unwrap().to_string_lossy().ends_with(suffix)).map(|p| p.to_string_lossy().to_string()).collect()).unwrap_or_default();
    v.sort();
    v
}

fn read_all(files: &[String]) -> String {
    if files.is_empty() { eprintln!("tiedostoja ei löytynyt"); std::process::exit(1); }
    files.iter().map(|f| format!("SELECT * FROM ST_Read({})", q(f))).collect::<Vec<_>>().join(" UNION ALL BY NAME ")
}

/// Avaa muistikannan, lukee lähteet ja palauttaa yhteyden. tmp on DuckDB:n temp_directory.
pub fn lue(lahde: &Path, rajat: &Path, tmp: &Path) -> duckdb::Connection {
    let t0 = Instant::now();
    let pbf = lahde.join("geofabrik").join("finland-latest.osm.pbf");
    let tv = lahde.join("tieverkko-lahteet");
    // Solmujen rajaussuorakulmio lon_min,lon_max,lat_min,lat_max. Oletus on Uudenmaan ja Varsinais-Suomen
    // suorakulmio, latauskoe 6.12.2026 issue 40. Muut alueet antavat ympäristömuuttujan LAHDE_BBOX, esimerkiksi Rovaniemi 24.2,27.9,65.9,67.5.
    let bbox: Vec<f64> = std::env::var("LAHDE_BBOX").unwrap_or("20.9,26.7,59.7,61.2".into()).split(',').map(|x| x.trim().parse().unwrap()).collect();
    let con = match std::env::var("TIEVERKKO_KANTA") {
        Ok(f) => { let _ = std::fs::remove_file(&f); duckdb::Connection::open(&f).unwrap() }
        Err(_) => duckdb::Connection::open_in_memory().unwrap(),
    };
    let run = |name: &str, sql: &str| { let t = Instant::now(); con.execute_batch(sql).unwrap(); eprintln!("{name} {:.1} s", t.elapsed().as_secs_f64()); };
    con.execute_batch("INSTALL spatial; LOAD spatial").unwrap();
    con.execute_batch(&format!("SET temp_directory={}; SET preserve_insertion_order=false", q(tmp.to_string_lossy()))).unwrap();
    let out = std::process::Command::new("osmium").args(["fileinfo", "-g", "header.option.osmosis_replication_timestamp"]).arg(&pbf).output().expect("osmium");
    if !out.status.success() { eprintln!("osmium fileinfo epäonnistui: {}", String::from_utf8_lossy(&out.stderr)); std::process::exit(1); }
    let ts = String::from_utf8_lossy(&out.stdout).trim().to_string();
    con.execute_batch("CREATE TABLE lahde_meta (key VARCHAR PRIMARY KEY, value VARCHAR)").unwrap();
    let meta = |k: &str, v: &str| { con.execute("INSERT INTO lahde_meta VALUES (?, ?)", [k, v]).unwrap(); };
    meta("osm_base", &ts);
    // Tieverkkotiedoston meta-rivit area ja digiroad kertovat OSM-otteen rajauksen ja Digiroadin maakuntapaketit. Alueen raja on rivillä polygon.
    let mut paketit: Vec<String> = files2(&tv.join("digiroad"), "DR_LINKKI.shp").iter()
        .map(|f| Path::new(f).parent().unwrap().parent().unwrap().file_name().unwrap().to_string_lossy().to_string()).collect();
    paketit.sort(); paketit.dedup();
    meta("area", "Geofabrik finland-latest rajattuna postinumeroalueen rajaan");
    meta("digiroad", &format!("Digiroad 2/2026, R-irrotus, maakuntapaketit {}, https://tie.digitraffic.fi/roadnetwork/#/digiroad/2026_02/", paketit.iter().map(|p| format!("{p}.zip")).collect::<Vec<_>>().join(", ")));
    let hw = HW.split(' ').map(q).collect::<Vec<_>>().join(",");
    let p = q(pbf.to_string_lossy());
    let (b0, b1, b2, b3) = (bbox[0], bbox[1], bbox[2], bbox[3]);
    run("osm_way", &format!("CREATE TABLE osm_way AS SELECT id, refs AS nodes, tags FROM ST_ReadOSM({p}) WHERE kind='way' AND tags['highway'] IS NOT NULL AND tags['highway'] IN ({hw})"));
    run("osm_node", &format!("CREATE TABLE osm_node AS SELECT n.id, n.lon, n.lat FROM ST_ReadOSM({p}) n
  WHERE n.kind='node' AND n.lon BETWEEN {b0} AND {b1} AND n.lat BETWEEN {b2} AND {b3}
  AND n.id IN (SELECT DISTINCT unnest(nodes) FROM osm_way)"));
    run("osm_way rajaus", "DELETE FROM osm_way WHERE NOT EXISTS (SELECT 1 FROM osm_node WHERE osm_node.id = nodes[1]) AND NOT EXISTS (SELECT 1 FROM osm_node WHERE osm_node.id = nodes[len(nodes)])");
    // Maanmittauslaitoksen maastotietokannan polut ja ajopolut, tietomalli.md Maastotietokannan polut ja ajopolut.
    // Kohde jää pois, kun OSM-tie on enintään 8 m kohteen keskipisteestä ja suuntaero on enintään 30°. Muut kohteet
    // lisätään OSM-teiksi: polku highway=path ja ajopolku highway=track. Päätepiste liitetään lähimpään OSM-solmuun
    // 8 m:n sisältä, muuten pisteet saavat uuden tunnisteen. Samassa koordinaatissa olevat pisteet ovat sama solmu.
    // Saman koordinaatin pisteistä solmu saa pienimmän luvun.
    let mml = files1(&tv.join("mml"), "-tieviiva.json");
    if !mml.is_empty() {
        let pp = |g: &str| format!("ST_Transform({g}, 'EPSG:4326', 'EPSG:3067', always_xy := true)");
        run("mml", &format!("CREATE TEMP TABLE mml AS SELECT row_number() OVER (ORDER BY mtk_id, kohdeluokka) rid, mtk_id, kohdeluokka kl, ST_Force2D(geom) g FROM ({})
      WHERE kohdeluokka IN (12313, 12316) AND ST_X(ST_StartPoint(ST_Force2D(geom))) BETWEEN {b0} AND {b1} AND ST_Y(ST_StartPoint(ST_Force2D(geom))) BETWEEN {b2} AND {b3}", read_all(&mml)));
        run("mml osm-viivat", &format!("CREATE TEMP TABLE ow AS SELECT w.id, {} g
      FROM osm_way w, unnest(w.nodes) WITH ORDINALITY u(nid, i) JOIN osm_node n ON n.id = u.nid GROUP BY w.id HAVING count(*) > 1", pp("ST_MakeLine(list(ST_Point(n.lon, n.lat) ORDER BY u.i))")));
        run("mml vertailu", &format!("CREATE TEMP TABLE mml_pois AS
      WITH m AS (SELECT rid, {} g FROM mml),
      m2 AS (SELECT rid, ST_LineInterpolatePoint(g, 0.5) p, atan2(ST_Y(ST_EndPoint(g)) - ST_Y(ST_StartPoint(g)), ST_X(ST_EndPoint(g)) - ST_X(ST_StartPoint(g))) a FROM m),
      c AS (SELECT m2.rid, m2.a, ow.g og, ST_LineLocatePoint(ow.g, m2.p) t, 5 / ST_Length(ow.g) d FROM m2 JOIN ow ON ST_DWithin(ow.g, m2.p, 8)),
      c2 AS (SELECT rid, a, ST_LineInterpolatePoint(og, greatest(t - d, 0)) p0, ST_LineInterpolatePoint(og, least(t + d, 1)) p1 FROM c),
      c3 AS (SELECT rid, abs(a - atan2(ST_Y(p1) - ST_Y(p0), ST_X(p1) - ST_X(p0))) * 180 / pi() e FROM c2)
      SELECT DISTINCT rid FROM c3 WHERE least(e % 180, 180 - e % 180) <= 30", pp("g")));
        // Tunnisteiden välit eivät mene päällekkäin, kun mtk_id < 10^11 ja pisteitä on alle MML_PISTEET.
        let raja: (f64, f64, f64) = con.query_row("SELECT coalesce(max(mtk_id), 0)::DOUBLE, coalesce(max(ST_NPoints(g)), 0)::DOUBLE, (count(*) - count(DISTINCT mtk_id))::DOUBLE FROM mml", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap();
        if raja.0 >= 1e11 || raja.1 >= MML_PISTEET as f64 || raja.2 != 0.0 { eprintln!("mtk_id-tunnisteet eivät mahdu väliin: {raja:?}"); std::process::exit(1); }
        run("mml pisteet", "CREATE TEMP TABLE mp AS SELECT m.rid, u.i, len(ST_Dump(ST_Points(m.g))) n, ST_X(u.p) lon, ST_Y(u.p) lat FROM
      (SELECT rid, g FROM mml WHERE rid NOT IN (SELECT rid FROM mml_pois)) m,
      unnest([x.geom FOR x IN ST_Dump(ST_Points(m.g))]) WITH ORDINALITY u(p, i)");
        let pt = pp("ST_Point(lon, lat)");
        run("mml solmut", &format!("CREATE TEMP TABLE mp2 AS WITH
      pt AS (SELECT *, round(lon, 7) rx, round(lat, 7) ry FROM mp),
      paa AS (SELECT DISTINCT rx, ry, lon, lat FROM pt WHERE i = 1 OR i = n),
      osmn AS (SELECT id, {pt} g FROM osm_node),
      kiinni AS (SELECT rx, ry, arg_min(o.id, ST_Distance(o.g, q.g)) oid FROM (SELECT rx, ry, {pt} g FROM paa) q
        JOIN osmn o ON ST_DWithin(o.g, q.g, 8) GROUP BY rx, ry),
      uudet AS (SELECT rx, ry, {MML_NODE} + min(m.mtk_id * {MML_PISTEET} + pt.i) nid FROM pt JOIN mml m ON m.rid = pt.rid WHERE (rx, ry) NOT IN (SELECT rx, ry FROM kiinni) GROUP BY rx, ry)
      SELECT pt.rid, pt.i, pt.lon, pt.lat, coalesce(k.oid, u.nid) nid, k.oid IS NULL uusi FROM pt
      LEFT JOIN kiinni k ON k.rx = pt.rx AND k.ry = pt.ry LEFT JOIN uudet u ON u.rx = pt.rx AND u.ry = pt.ry"));
        run("mml osm_node", "INSERT INTO osm_node SELECT DISTINCT nid, any_value(lon) OVER (PARTITION BY nid), any_value(lat) OVER (PARTITION BY nid) FROM mp2 WHERE uusi");
        // Peräkkäiset pisteet, jotka liittyvät samaan solmuun, ovat yksi solmu, muuten syntyisi nollan mittainen silmukka.
        run("mml osm_way", &format!("INSERT INTO osm_way SELECT {MML_WAY} + mtk_id, list_filter(l, lambda x, i: i = 1 OR x <> l[i - 1]), t FROM (SELECT m.rid, m.mtk_id, list(p.nid ORDER BY p.i) l,
      MAP {{'highway': CASE m.kl WHEN 12313 THEN 'path' ELSE 'track' END, 'source': 'Maanmittauslaitos maastotietokanta', 'mml:mtk_id': m.mtk_id::VARCHAR}}
      t FROM mml m JOIN mp2 p ON p.rid = m.rid GROUP BY m.rid, m.kl, m.mtk_id HAVING count(DISTINCT p.nid) > 1)"));
        meta("mml", "Maanmittauslaitos, maastotietokanta, tieviiva kohdeluokat 12313 ja 12316, CC BY 4.0, https://avoin-paikkatieto.maanmittauslaitos.fi/maastotiedot/features/v1");
        let n = |s: &str| con.query_row(s, [], |r| r.get::<_, i64>(0)).unwrap();
        eprintln!("mml pois {} lisätty {}", n("SELECT count(*) FROM mml_pois"), n(&format!("SELECT count(*) FROM osm_way WHERE id >= {MML_WAY}")));
    }
    for (table, sub, name) in [("dr_linkki", "digiroad", "DR_LINKKI"), ("dr_leveys", "digiroad", "DR_LEVEYS"),
                               ("dr_nopeusrajoitus", "digiroad", "DR_NOPEUSRAJOITUS"), ("dr_liikennemerkit", "liikennemerkit", "DR_LIIKENNEMERKIT")] {
        run(table, &format!("CREATE TABLE {table} AS {}", read_all(&files2(&tv.join(sub), &format!("{name}.shp")))));
    }
    run("taajama", &format!("CREATE TABLE taajama AS {}", read_all(&[tv.join("taajama.json").to_string_lossy().to_string()])));
    run("hki_kevytliikenne", &format!("CREATE TABLE hki_kevytliikenne AS {}", read_all(&[tv.join("helsinki-kevytliikenne.json").to_string_lossy().to_string()])));
    run("postinumeroalue", &format!("CREATE TABLE postinumeroalue AS {}", read_all(&files1(&rajat.join("postinumerot"), ".geojson"))));
    run("kunta", &format!("CREATE TABLE kunta AS {}", read_all(&files1(&rajat.join("kunnat"), ".geojson"))));
    for t in ["osm_way", "osm_node", "dr_linkki", "dr_leveys", "dr_nopeusrajoitus", "dr_liikennemerkit", "taajama", "hki_kevytliikenne", "postinumeroalue", "kunta"] {
        eprintln!("{t} {}", con.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get::<_, i64>(0)).unwrap());
    }
    // Rakennus lukee taulut tallennusjärjestyksessä kuten aiemmin erillisestä tiedostosta. Ilman tätä rinnakkainen
    // luku vaihtaa rivien järjestystä, ja segmenttien määrä vaihteli ajosta toiseen, mitattu 7.12.2026.
    con.execute_batch("SET preserve_insertion_order=true").unwrap();
    eprintln!("lähteet luettu {:.0} s", t0.elapsed().as_secs_f64());
    con
}
