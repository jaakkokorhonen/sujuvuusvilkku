//! Rakennuksen lähdetietokanta muistiin, issue 40 ja tietomalli.md Rakennuksen lähdetietokanta.
//! Lukee OSM:n tiet ja niiden solmut Geofabrikin pbf:stä, Digiroadin linkit, leveydet, nopeusrajoitukset ja
//! liikennemerkit, taajama-alueet, Helsingin kevytliikennealueet, maastotietokannan polut ja ajopolut sekä
//! postinumero- ja kuntarajat. Korvaa aiemman skriptin scripts/lahteet-duckdb.py, lauseet ovat samat.
//!   LAHDE  geofabrik/finland-latest.osm.pbf ja tieverkko-lahteet/ (digiroad, liikennemerkit, mml, taajama.json, helsinki-kevytliikenne.json, helsinki-ajorata.json)
//!   RAJAT  postinumerot/*.geojson ja kunnat/*.geojson
//! OSM:n aikaleima luetaan pbf:n otsakkeesta tauluun lahde_meta.
//! Jokaisesta lähteestä kirjataan tauluun lahde_meta avaimet <lähde>_url, <lähde>_haettu ja <lähde>_sha256, periaatteiden
//! toimenpide 4. Käyttäjä 8.12.2026: kaikista lähteistä lähdeviittaus, mistä datan saa haettua, ja hashi, jotta tiedetään,
//! mitä tiedostoa on käytetty, vaikka alkuperäistä ei olisi säilytetty. Hakupäivä on tiedoston muokkauspäivä, koska lataus
//! kirjoittaa tiedoston kerran eikä hakupäivää tallenneta muualle.
//! ST_Read ei hyväksy tähtipolkuja, joten tiedostot luetellaan yksitellen.
//! Kanta on aina muistissa, periaate Tietokantafunktiot ja Rust vuorottelevat saman muistikannan päällä. temp_directory on vain ylivuotoa varten.
use std::path::{Path, PathBuf};
use std::time::Instant;

// Luettavat highway-arvot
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
/// paketit ovat alueiden Digiroad-maakuntapaketit, hae::maakuntapaketit, ja vain niiden data luetaan.
pub fn lue(lahde: &Path, rajat: &Path, tmp: &Path, paketit: &[String]) -> duckdb::Connection {
    let t0 = Instant::now();
    let pbf = lahde.join("geofabrik").join("finland-latest.osm.pbf");
    let tv = lahde.join("tieverkko-lahteet");
    let con = duckdb::Connection::open_in_memory().unwrap();
    let run = |name: &str, sql: &str| { let t = Instant::now(); con.execute_batch(sql).unwrap(); eprintln!("{name} {:.1} s", t.elapsed().as_secs_f64()); };
    con.execute_batch("INSTALL spatial; LOAD spatial").unwrap();
    con.execute_batch(&format!("SET temp_directory={}; SET preserve_insertion_order=false", q(tmp.to_string_lossy()))).unwrap();
    let ts = osm_aikaleima(&pbf);
    con.execute_batch("CREATE TABLE lahde_meta (key VARCHAR PRIMARY KEY, value VARCHAR)").unwrap();
    let meta = |k: &str, v: &str| { con.execute("INSERT INTO lahde_meta VALUES (?, ?)", [k, v]).unwrap(); };
    meta("osm_base", &ts);
    let lahde_viite = |nimi: &str, url: &str, haettu: &str, sha: &str| { meta(&format!("{nimi}_url"), url); meta(&format!("{nimi}_haettu"), haettu); meta(&format!("{nimi}_sha256"), sha); };
    let tiedosto = |nimi: &str, url: &str, f: &Path| lahde_viite(nimi, url, &muokattu(f), &crate::hae::sha256_tiedosto(f));
    tiedosto("osm", crate::hae::GEOFABRIK, &pbf);
    // Tieverkkotiedoston meta-rivit area ja digiroad kertovat OSM-otteen rajauksen ja Digiroadin maakuntapaketit. Alueen raja on rivillä polygon.
    // Tiedoston paketti on kansion <sub>/<paketti>/<alue>/ nimi. Vain alueiden paketit luetaan.
    let paketin = |fs: Vec<String>| -> Vec<String> { fs.into_iter().filter(|f| Path::new(f).parent().unwrap().parent().unwrap().file_name()
        .is_some_and(|n| paketit.iter().any(|p| *p == n.to_string_lossy()))).collect() };
    for p in paketit {
        if paketin(files2(&tv.join("digiroad"), "DR_LINKKI.shp")).iter().all(|f| !f.contains(&format!("/{p}/"))) { eprintln!("Digiroad-paketti {p} puuttuu kansiosta {}", tv.join("digiroad").display()); std::process::exit(1); }
    }
    meta("area", "Geofabrik finland-latest rajattuna postinumeroalueen rajaan");
    // Paketin osoite luetaan tiedostosta digiroad/<paketti>/<paketti>.zip.url, jonka hae.rs kirjoittaa latauksen yhteydessä,
    // eikä julkaisua kirjoiteta koodiin. Puuttuva osoite pysäyttää rakennuksen, koska julkaistavaan tiedostoon ei kirjoiteta puuttuu-arvoa.
    // Julkaisu on osoitteen kansio digiroad/VVVV_NN/.
    let url = |p: &str| -> String {
        let f = tv.join("digiroad").join(p).join(format!("{p}.zip.url"));
        std::fs::read_to_string(&f).map(|s| s.trim().to_string()).unwrap_or_else(|_| { eprintln!("Digiroad-paketin osoite puuttuu: {}", f.display()); std::process::exit(1) })
    };
    let julkaisu = |u: &str| u.split("/digiroad/").nth(1).and_then(|s| s.split('/').next()).unwrap_or_else(|| { eprintln!("osoitteesta puuttuu julkaisu: {u}"); std::process::exit(1) }).to_string();
    meta("digiroad", &format!("Digiroad R-irrotus, maakuntapaketit {}", paketit.iter().map(|p| { let u = url(p); format!("{p}.zip julkaisu {} {u}", julkaisu(&u)) }).collect::<Vec<_>>().join(", ")));
    // Digiroad-paketin zip poistetaan purun jälkeen, joten tiiviste luetaan tiedostosta, jonka hae.rs kirjoitti ennen purkua.
    // Ennen tätä muutosta puretuilla paketeilla tiedostoa ei ole, ja silloin tiiviste lasketaan kansion digiroad-paketit
    // zipistä, josta paketti purettiin. Oletus, käyttäjän sanoja ei ole. Hakupäivä on silloin zipin muokkauspäivä.
    for p in paketit {
        let f = tv.join("digiroad").join(p).join(format!("{p}.zip.sha256"));
        let zip = tv.join("digiroad-paketit").join(format!("{p}.zip"));
        let (haettu, sha) = match std::fs::read_to_string(&f) {
            Ok(s) => (muokattu(&f), s.split_whitespace().next().unwrap_or("").to_string()),
            Err(_) if zip.is_file() => (muokattu(&zip), crate::hae::sha256_tiedosto(&zip)),
            Err(_) => { eprintln!("Digiroad-paketin tiiviste puuttuu: {}", f.display()); std::process::exit(1) }
        };
        lahde_viite(&format!("digiroad_{p}"), &url(p), &haettu, &sha);
    }
    tiedosto("taajama", crate::hae::TAAJAMA, &tv.join("taajama.json"));
    tiedosto("hki_kevytliikenne", crate::hae::HKI, &tv.join("helsinki-kevytliikenne.json"));
    let ajorata = tv.join("helsinki-ajorata.json");
    if ajorata.is_file() { tiedosto("hki_ajorata", crate::hae::HKI_AJORATA, &ajorata); }
    // Postinumeroalueet ovat yksi tiedosto aluetta kohden, ja Paavon vastausta ei säilytetä. Tiiviste lasketaan
    // sha256sum-luettelosta, jossa on rivi tiiviste, kaksi välilyöntiä ja tiedostonimi kullekin tiedostolle nimijärjestyksessä,
    // kuten komento sha256sum *.geojson | sha256sum antaa. Hakupäivä on uusimman tiedoston muokkauspäivä.
    let pno = files1(&rajat.join("postinumerot"), ".geojson");
    let luettelo: String = pno.iter().map(|f| format!("{}  {}\n", crate::hae::sha256_tiedosto(Path::new(f)), Path::new(f).file_name().unwrap().to_string_lossy())).collect();
    let uusin = pno.iter().map(|f| muokattu(Path::new(f))).max().unwrap_or_default();
    lahde_viite("postinumeroalue", crate::hae::PAAVO, &uusin, &{ use sha2::{Digest, Sha256}; Sha256::digest(luettelo.as_bytes()).iter().map(|b| format!("{b:02x}")).collect::<String>() });
    let hw = HW.split(' ').map(q).collect::<Vec<_>>().join(",");
    let p = q(pbf.to_string_lossy());
    let tiet = format!("SELECT id, refs, tags FROM ST_ReadOSM({p}) WHERE kind='way' AND tags['highway'] IS NOT NULL AND tags['highway'] IN ({hw})");
    // Kaikki tiet luetaan. Testiajo käyttää alueen rajaan tarkasti leikattua lähdettä, käyttäjä 8.12.2026.
    run("osm_way", &format!("CREATE TABLE osm_way AS SELECT id, refs AS nodes, tags FROM ({tiet})"));
    run("osm_node", &format!("CREATE TABLE osm_node AS SELECT n.id, n.lon, n.lat FROM ST_ReadOSM({p}) n
  WHERE n.kind='node' AND n.id IN (SELECT DISTINCT unnest(nodes) FROM osm_way)"));
    // Maanmittauslaitoksen maastotietokannan polut ja ajopolut, tietomalli.md Maastotietokannan polut ja ajopolut.
    // Kohde jää pois, kun OSM-tie on enintään 8 m kohteen keskipisteestä ja suuntaero on enintään 30°. Muut kohteet
    // lisätään OSM-teiksi: polku highway=path ja ajopolku highway=track. Päätepiste liitetään lähimpään OSM-solmuun
    // 8 m:n sisältä, muuten pisteet saavat uuden tunnisteen. Samassa koordinaatissa olevat pisteet ovat sama solmu.
    // Saman koordinaatin pisteistä solmu saa pienimmän luvun.
    let mml = files1(&tv.join("mml"), "-tieviiva.json");
    if !mml.is_empty() {
        let pp = |g: &str| format!("ST_Transform({g}, 'EPSG:4326', 'EPSG:3067', always_xy := true)");
        run("mml", &format!("CREATE TEMP TABLE mml AS SELECT row_number() OVER (ORDER BY mtk_id, kohdeluokka) rid, mtk_id, kohdeluokka kl, ST_Force2D(geom) g FROM ({})
      WHERE kohdeluokka IN (12313, 12316)", read_all(&mml)));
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
      kiinni AS (SELECT rx, ry, arg_min(o.id, {{'d': ST_Distance(o.g, q.g), 'i': o.id}}) oid FROM (SELECT rx, ry, {pt} g FROM paa) q
        JOIN osmn o ON ST_DWithin(o.g, q.g, 8) GROUP BY rx, ry),
      uudet AS (SELECT rx, ry, {MML_NODE} + min(m.mtk_id * {MML_PISTEET} + pt.i) nid FROM pt JOIN mml m ON m.rid = pt.rid WHERE (rx, ry) NOT IN (SELECT rx, ry FROM kiinni) GROUP BY rx, ry)
      SELECT pt.rid, pt.i, pt.lon, pt.lat, coalesce(k.oid, u.nid) nid, k.oid IS NULL uusi FROM pt
      LEFT JOIN kiinni k ON k.rx = pt.rx AND k.ry = pt.ry LEFT JOIN uudet u ON u.rx = pt.rx AND u.ry = pt.ry"));
        // Solmun paikan äänestys: OSM-solmu ja siihen liitetyt maastotietokannan pisteet ovat ehdokkaita, aanestys.rs.
        crate::aanestys::luo_taulut(&con);
        run("solmun paikka ehdokkaat", "INSERT INTO ehdokas SELECT e.kohde, 'solmun_paikka', e.lahde, e.arvo, s.paino FROM (
      SELECT DISTINCT nid::VARCHAR kohde, 'mtk' lahde, ST_AsText(ST_Point(lon, lat)) arvo FROM mp2 WHERE NOT uusi
      UNION ALL SELECT id::VARCHAR, 'osm', ST_AsText(ST_Point(lon, lat)) FROM osm_node WHERE id IN (SELECT nid FROM mp2 WHERE NOT uusi)) e
      JOIN aanestys_saanto s ON s.ominaisuus = 'solmun_paikka' AND s.lahde = e.lahde");
        let t = Instant::now();
        let muuttui = crate::aanestys::solmun_paikka(&con);
        eprintln!("solmun paikka äänestetty, muuttui {muuttui} {:.1} s", t.elapsed().as_secs_f64());
        run("mml osm_node", "INSERT INTO osm_node SELECT DISTINCT nid, min(lon) OVER (PARTITION BY nid), min(lat) OVER (PARTITION BY nid) FROM mp2 WHERE uusi");
        // Peräkkäiset pisteet, jotka liittyvät samaan solmuun, ovat yksi solmu, muuten syntyisi nollan mittainen silmukka.
        run("mml osm_way", &format!("INSERT INTO osm_way SELECT {MML_WAY} + mtk_id, list_filter(l, lambda x, i: i = 1 OR x <> l[i - 1]), t FROM (SELECT m.rid, m.mtk_id, list(p.nid ORDER BY p.i) l,
      MAP {{'highway': CASE m.kl WHEN 12313 THEN 'path' ELSE 'track' END, 'source': 'Maanmittauslaitos maastotietokanta', 'mml:mtk_id': m.mtk_id::VARCHAR}}
      t FROM mml m JOIN mp2 p ON p.rid = m.rid GROUP BY m.rid, m.kl, m.mtk_id HAVING count(DISTINCT p.nid) > 1)"));
        for f in &mml { let nimi = Path::new(f).file_name().unwrap().to_string_lossy().trim_end_matches("-tieviiva.json").to_string(); tiedosto(&format!("mml_{nimi}"), crate::hae::MML, Path::new(f)); }
        meta("mml", "Maanmittauslaitos, maastotietokanta, tieviiva kohdeluokat 12313 ja 12316, CC BY 4.0, https://avoin-paikkatieto.maanmittauslaitos.fi/maastotiedot/features/v1");
        let n = |s: &str| con.query_row(s, [], |r| r.get::<_, i64>(0)).unwrap();
        eprintln!("mml pois {} lisätty {}", n("SELECT count(*) FROM mml_pois"), n(&format!("SELECT count(*) FROM osm_way WHERE id >= {MML_WAY}")));
    }
    for (table, sub, name) in [("dr_linkki", "digiroad", "DR_LINKKI"), ("dr_leveys", "digiroad", "DR_LEVEYS"),
                               ("dr_nopeusrajoitus", "digiroad", "DR_NOPEUSRAJOITUS"), ("dr_liikennemerkit", "liikennemerkit", "DR_LIIKENNEMERKIT")] {
        run(table, &format!("CREATE TABLE {table} AS {}", read_all(&paketin(files2(&tv.join(sub), &format!("{name}.shp"))))));
    }
    run("taajama", &format!("CREATE TABLE taajama AS {}", read_all(&[tv.join("taajama.json").to_string_lossy().to_string()])));
    run("hki_kevytliikenne", &format!("CREATE TABLE hki_kevytliikenne AS {}", read_all(&[tv.join("helsinki-kevytliikenne.json").to_string_lossy().to_string()])));
    // Kaupunkien ajorata-alueet, ajoradan reunat, tietomalli.md osio Kulkutapojen sivuttainen sijainti. Puuttuva tiedosto antaa
    // tyhjän taulun, jolloin reunat tulevat Digiroadin leveydestä kuten ennen lähteen lisäystä.
    // Taulu kaupunki_ajorata sisältää kaupunkien ajoratapolygonit EPSG:3067:ssä. Kaupungit eivät ole päällekkäisiä, joten
    // Helsingin, Tampereen ja Turun polygonit ovat samalla tasolla, käyttäjän päätös 13.12.2026.
    if ajorata.is_file() { run("kaupunki_ajorata", &format!("CREATE TABLE kaupunki_ajorata AS SELECT geom FROM ({})", read_all(&[ajorata.to_string_lossy().to_string()]))); }
    else { eprintln!("Helsingin ajorata-alue puuttuu: {}", ajorata.display()); run("kaupunki_ajorata", "CREATE TABLE kaupunki_ajorata (geom GEOMETRY)"); }
    for (nimi, url, f) in kaupunki_ajorata(&con, &rajat.join("katualueet")) { tiedosto(&nimi, url, &f); }
    run("postinumeroalue", &format!("CREATE TABLE postinumeroalue AS {}", read_all(&files1(&rajat.join("postinumerot"), ".geojson"))));
    run("kunta", &format!("CREATE TABLE kunta AS {}", read_all(&files1(&rajat.join("kunnat"), ".geojson"))));
    kunta_kieli(&con, &lahde.join("kunnat-kieli"));
    crate::aanestys::luo_taulut(&con);
    for t in ["osm_way", "osm_node", "dr_linkki", "dr_leveys", "dr_nopeusrajoitus", "dr_liikennemerkit", "taajama", "hki_kevytliikenne", "kaupunki_ajorata", "postinumeroalue", "kunta"] {
        eprintln!("{t} {}", con.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get::<_, i64>(0)).unwrap());
    }
    // Rakennus lukee taulut tallennusjärjestyksessä kuten aiemmin erillisestä tiedostosta. Ilman tätä rinnakkainen
    // luku vaihtaa rivien järjestystä, ja segmenttien määrä vaihteli ajosta toiseen, mitattu 7.12.2026.
    con.execute_batch("SET preserve_insertion_order=true").unwrap();
    eprintln!("lähteet luettu {:.0} s", t0.elapsed().as_secs_f64());
    con
}

/// Tampereen katualueen osien WFS-taso, reu1-raportti.md.
pub const TAMPERE_KATU: &str = "https://geodata.tampere.fi/geoserver/ows?service=WFS&version=2.0.0&request=GetFeature&typeNames=locus:Katualueen_osa_katu_RpaStreetPart_Polygon_gsview&outputFormat=application/json";
/// Turun katualueiden WFS-taso, reu1-raportti.md.
pub const TURKU_KATU: &str = "https://turku.asiointi.fi/teklaogcweb/wfs.ashx?service=WFS&version=1.1.0&request=GetFeature&typeName=GIS:Katualueet";

/// Tampereen ja Turun ajoratapolygonit tauluun kaupunki_ajorata kansiosta katualueet, tietomalli.md osio Kulkutapojen sivuttainen
/// sijainti. Tampereen tiedosto tampere-katualueen-osa-katu.geojson on EPSG:3878 ilman crs-kenttää, ja ajorataa ovat rivit,
/// joiden katuosalaji alkaa sanalla AJORATA. Turun tiedosto turku-katualueet.gml on EPSG:3877, ja ajorataa ovat rivit, joiden
/// Katuosalaji on Ajorata. Rajaus on sama kuin data-arvio-raportti.md:n leveyksien ristiintarkistuksessa. Puuttuva tiedosto
/// ohitetaan. Palauttaa luettujen tiedostojen lähdeviitteet: nimi, osoite ja tiedosto.
fn kaupunki_ajorata(con: &duckdb::Connection, dir: &Path) -> Vec<(String, &'static str, PathBuf)> {
    let mut v = vec![];
    // GDAL nimeää Turun GML:n geometriasarakkeen elementin mukaan Geometry, Tampereen GeoJSONin geom.
    for (nimi, url, tiedosto, crs, g, ehto) in [
        ("tampere_ajorata", TAMPERE_KATU, "tampere-katualueen-osa-katu.geojson", "EPSG:3878", "geom", "katuosalaji LIKE 'AJORATA%'"),
        ("turku_ajorata", TURKU_KATU, "turku-katualueet.gml", "EPSG:3877", "Geometry", "Katuosalaji = 'Ajorata'"),
    ] {
        let f = dir.join(tiedosto);
        if !f.is_file() { eprintln!("{nimi} ohitettu, tiedosto puuttuu: {}", f.display()); continue; }
        con.execute_batch(&format!("INSERT INTO kaupunki_ajorata SELECT ST_Transform({g}, '{crs}', 'EPSG:3067', always_xy := true) FROM ST_Read({})
            WHERE {ehto} AND {g} IS NOT NULL AND ST_GeometryType({g}) IN ('POLYGON', 'MULTIPOLYGON')", q(f.to_string_lossy()))).unwrap();
        v.push((nimi.to_string(), url, f));
    }
    v
}

/// Kuntien ensisijainen ja toissijainen kieli tauluun kunta_kieli tiedostosta kunnat-kieli/kuntien-kielet.csv, käyttäjä 9.12.2026.
/// Sarakkeet kuntanumero, nimi_fi, nimi_sv, ensisijainen, toissijainen ja lahde. Tyhjä toissijainen on NULL.
/// Kielet VNA 1385/2022 ja Ahvenanmaalla itsehallintolaki 1144/1991 36 §, kunnat Tilastokeskuksen luokituksesta 2026.
/// Osoite ja hakupäivä luetaan tiedoston .lahde-riveiltä url: ja haettu:, tiiviste lasketaan tiedostosta.
/// Puuttuva kansio ohitetaan kuten maastotietokanta, koska testiajon leikatuissa lähteissä sitä ei ole.
fn kunta_kieli(con: &duckdb::Connection, dir: &Path) {
    let f = dir.join("kuntien-kielet.csv");
    if !f.is_file() { eprintln!("kunta_kieli ohitettu, tiedosto puuttuu: {}", f.display()); return; }
    let l = dir.join("kuntien-kielet.csv.lahde");
    let teksti = std::fs::read_to_string(&l).unwrap_or_else(|_| { eprintln!("lähdetiedosto puuttuu: {}", l.display()); std::process::exit(1) });
    let rivi = |k: &str| teksti.lines().find_map(|r| r.strip_prefix(k)).map(|v| v.trim().to_string())
        .unwrap_or_else(|| { eprintln!("{} ei sisällä riviä {k}", l.display()); std::process::exit(1) });
    con.execute_batch(&format!("CREATE TABLE kunta_kieli AS SELECT * FROM read_csv({}, header=true, all_varchar=true)", q(f.to_string_lossy()))).unwrap();
    for (k, v) in [("kunta_kieli_url", rivi("url:")), ("kunta_kieli_haettu", rivi("haettu:")), ("kunta_kieli_sha256", crate::hae::sha256_tiedosto(&f))] {
        con.execute("INSERT INTO lahde_meta VALUES (?, ?)", [k, v.as_str()]).unwrap();
    }
    eprintln!("kunta_kieli {}", con.query_row("SELECT count(*) FROM kunta_kieli", [], |r| r.get::<_, i64>(0)).unwrap());
}

/// Päivämäärä YYYY-MM-DD päivien määrästä vuoden 1970 alusta, algoritmi days_from_civil käänteisenä, Howard Hinnant,
/// https://howardhinnant.github.io/date_algorithms.html.
pub(crate) fn pvm(sek: i64) -> (i64, i64, i64, i64) {
    let z = sek.div_euclid(86400) + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m, d, sek.rem_euclid(86400))
}

/// Tiedoston muokkauspäivä UTC:nä, hakupäivä.
fn muokattu(f: &Path) -> String {
    let s = std::fs::metadata(f).unwrap().modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let (y, m, d, _) = pvm(s);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Protobufin varint.
fn varint(b: &[u8], i: &mut usize) -> u64 {
    let (mut v, mut s) = (0u64, 0);
    loop { let x = b[*i]; *i += 1; v |= ((x & 0x7f) as u64) << s; s += 7; if x < 0x80 { return v; } }
}

/// Protobuf-viestin kentät (numero, arvo): varint-kentän arvo on luku, pituuskentän arvo on tavut.
fn kentat(b: &[u8]) -> Vec<(u64, u64, &[u8])> {
    let (mut i, mut v) = (0, vec![]);
    while i < b.len() {
        let k = varint(b, &mut i);
        match k & 7 {
            0 => { let x = varint(b, &mut i); v.push((k >> 3, x, &b[0..0])); }
            2 => { let n = varint(b, &mut i) as usize; v.push((k >> 3, 0, &b[i..i + n])); i += n; }
            1 => i += 8,
            5 => i += 4,
            t => panic!("tuntematon protobuf-tyyppi {t}"),
        }
    }
    v
}

/// OSM PBF -tiedoston aikaleima otsakkeesta, kuten osmium fileinfo -g header.option.osmosis_replication_timestamp.
/// Rakenne https://wiki.openstreetmap.org/wiki/PBF_Format: 4 tavun pituus, BlobHeader (1 type = OSMHeader, 3 datasize),
/// Blob (1 raw tai 3 zlib_data) ja sen sisällä HeaderBlock, jonka kenttä 32 osmosis_replication_timestamp on sekunteja vuoden 1970 alusta.
/// Korvaa ulkoisen osmium-ohjelman, periaatteiden toimenpide 7.
fn osm_aikaleima(pbf: &Path) -> String {
    use std::io::Read;
    let mut f = std::fs::File::open(pbf).unwrap_or_else(|e| { eprintln!("pbf puuttuu {}: {e}", pbf.display()); std::process::exit(1) });
    let mut n = [0u8; 4];
    f.read_exact(&mut n).unwrap();
    let mut hdr = vec![0u8; u32::from_be_bytes(n) as usize];
    f.read_exact(&mut hdr).unwrap();
    let k = kentat(&hdr);
    if !k.iter().any(|x| x.0 == 1 && x.2 == b"OSMHeader") { eprintln!("pbf ei ala OSMHeader-lohkolla: {}", pbf.display()); std::process::exit(1); }
    let koko = k.iter().find(|x| x.0 == 3).unwrap().1 as usize;
    let mut blob = vec![0u8; koko];
    f.read_exact(&mut blob).unwrap();
    let bk = kentat(&blob);
    let data = if let Some(r) = bk.iter().find(|x| x.0 == 1) { r.2.to_vec() } else {
        let z = bk.iter().find(|x| x.0 == 3).expect("otsake ei ole raw eikä zlib");
        let mut v = vec![];
        flate2::read::ZlibDecoder::new(z.2).read_to_end(&mut v).unwrap();
        v
    };
    let Some(t) = kentat(&data).iter().find(|x| x.0 == 32).map(|x| x.1 as i64) else { eprintln!("pbf:n otsakkeessa ei ole aikaleimaa: {}", pbf.display()); std::process::exit(1) };
    let (y, m, d, s) = pvm(t);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600, s / 60 % 60, s % 60)
}

#[cfg(test)]
mod tests {
    /// Kuntien kielet sessiorepon tiedostosta: Helsinki fi/sv, Inkoo sv/fi, Askola fi ilman toissijaista, ja lahde_meta-avaimet.
    /// Tampereen ja Turun ajoratapolygonit tulevat tauluun kaupunki_ajorata EPSG:3067:ssä, ja muut katuosat jäävät pois.
    /// Koordinaatit ovat todellisten tiedostojen ensimmäisistä kohteista, Tampere EPSG:3878 ja Turku EPSG:3877.
    #[test]
    fn kaupunki_ajorata_tampere_ja_turku() {
        let dir = std::env::temp_dir().join(format!("kaupunki-ajorata-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ruutu = |x: f64, y: f64| format!("[[[{x},{y}],[{},{y}],[{},{}],[{x},{}],[{x},{y}]]]", x + 10.0, x + 10.0, y + 10.0, y + 10.0);
        std::fs::write(dir.join("tampere-katualueen-osa-katu.geojson"), format!(r#"{{"type":"FeatureCollection","features":[
            {{"type":"Feature","properties":{{"katuosalaji":"AJORATA"}},"geometry":{{"type":"Polygon","coordinates":{}}}}},
            {{"type":"Feature","properties":{{"katuosalaji":"PYSÄKÖINTIALUE"}},"geometry":{{"type":"Polygon","coordinates":{}}}}}]}}"#,
            ruutu(24484822.0, 6821395.0), ruutu(24484900.0, 6821395.0))).unwrap();
        let gml = |id: i64, laji: &str, x: f64, y: f64| format!(r#"<gml:featureMember><GIS:Katualueet gml:id="Katualueet.{id}"><GIS:Katuosalaji>{laji}</GIS:Katuosalaji>
            <GIS:Geometry><gml:Polygon srsName="http://www.opengis.net/gml/srs/epsg.xml#3877"><gml:exterior><gml:LinearRing><gml:posList>{x} {y} {} {y} {} {} {x} {} {x} {y}</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></GIS:Geometry>
            </GIS:Katualueet></gml:featureMember>"#, x + 10.0, x + 10.0, y + 10.0, y + 10.0);
        std::fs::write(dir.join("turku-katualueet.gml"), format!(r#"<?xml version="1.0" encoding="utf-8"?>
<wfs:FeatureCollection xmlns:wfs="http://www.opengis.net/wfs" xmlns:gml="http://www.opengis.net/gml" xmlns:GIS="http://www.tekla.com/schemas/GIS">{}{}</wfs:FeatureCollection>"#,
            gml(1, "Ajorata", 23457115.0, 6697413.0), gml(2, "Jalkakäytävä", 23457200.0, 6697413.0))).unwrap();
        let con = duckdb::Connection::open_in_memory().unwrap();
        con.execute_batch("INSTALL spatial; LOAD spatial; CREATE TABLE kaupunki_ajorata (geom GEOMETRY)").unwrap();
        let v = super::kaupunki_ajorata(&con, &dir);
        assert_eq!(v.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["tampere_ajorata", "turku_ajorata"]);
        let mut st = con.prepare("SELECT ST_X(ST_Centroid(geom)), ST_Y(ST_Centroid(geom)) FROM kaupunki_ajorata ORDER BY 1").unwrap();
        let p: Vec<(f64, f64)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|r| r.unwrap()).collect();
        assert_eq!(p.len(), 2, "{p:?}");
        // EPSG:3067:ssä Turku on noin 237 000 itään ja 6 704 000 pohjoiseen, Tampere noin 325 000 ja 6 823 000.
        assert!((230_000.0..250_000.0).contains(&p[0].0) && (6_700_000.0..6_720_000.0).contains(&p[0].1), "{p:?}");
        assert!((320_000.0..335_000.0).contains(&p[1].0) && (6_815_000.0..6_830_000.0).contains(&p[1].1), "{p:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn kunta_kieli_csv() {
        let dir = std::path::Path::new("/Users/jaakkokorhonen/Claude/sujuvuusvilkku-sessio/lahteet/kunnat-kieli");
        if !dir.join("kuntien-kielet.csv").is_file() { return; }
        let con = duckdb::Connection::open_in_memory().unwrap();
        con.execute_batch("CREATE TABLE lahde_meta (key VARCHAR PRIMARY KEY, value VARCHAR)").unwrap();
        super::kunta_kieli(&con, dir);
        let kieli = |k: &str| con.query_row("SELECT ensisijainen, toissijainen FROM kunta_kieli WHERE kuntanumero = ?", [k],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))).unwrap();
        assert_eq!(kieli("091"), ("fi".into(), Some("sv".into())));
        assert_eq!(kieli("149"), ("sv".into(), Some("fi".into())));
        assert_eq!(kieli("018"), ("fi".into(), None));
        let n: i64 = con.query_row("SELECT count(*) FROM lahde_meta WHERE key IN ('kunta_kieli_url', 'kunta_kieli_haettu', 'kunta_kieli_sha256') AND value <> ''", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 3);
    }

    /// Aikaleima on sama kuin osmium fileinfo antaa sessiorepon otteelle, 2026-12-04T21:21:30Z 8.12.2026.
    #[test]
    fn osm_aikaleima_kuten_osmium() {
        let pbf = std::path::Path::new("/Users/jaakkokorhonen/Claude/sujuvuusvilkku-sessio/lahteet/geofabrik/finland-latest.osm.pbf");
        if !pbf.is_file() { return; }
        let odotettu = std::process::Command::new("osmium").args(["fileinfo", "-g", "header.option.osmosis_replication_timestamp"]).arg(pbf).output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        if odotettu.is_empty() { return; }
        assert_eq!(super::osm_aikaleima(pbf), odotettu);
    }
}
