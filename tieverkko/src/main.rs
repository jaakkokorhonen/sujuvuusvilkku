//! Tieverkon rakennus Rustilla, issue 42: lukee lähdetietokannan ja rajakansion ja kirjoittaa
//! aluetiedostot. Korvaa aiemmat Python-skriptit build-network.py ja jaa-alueet.py.
//! Säännöt: tietomalli.md osiot Segmentti tieverkossa, Tagit, Solmu ja Segmenttien rakennussäännöt.
//! Ajo kansiossa tieverkko/: cargo run --release -- KOMENTO. Komennot:
//!   LAHDEKANSIO RAJAKANSIO ULOSKANSIO [ALUE ...]  vaatii lähteet kansiossa, muodostaa tieverkot ALUE.db ja pohjakartat ALUE.pmtiles
//!   tieverkot LAHDEKANSIO RAJAKANSIO ULOSKANSIO [ALUE ...]  vaatii lähteet kansiossa ja muodostaa vain tieverkot
//!   pohjakartat RAJAKANSIO ULOSKANSIO [ALUE ...]  vain pohjakartat
//!   hae LAHDEKANSIO  vain lähteiden haku, hae.rs
//!   postinumerot KANSIO  hakee ja siivoaa kaikki Suomen postinumeroalueet, hae.rs
//!   kunnat KANSIO  hakee ja siivoaa kaikki Suomen kunnat, hae.rs
//!   tarkista KANSIO  julkaisun tarkistukset, tarkista.rs
//!   reunaaanestys KERROKSET RASTERIT ETULIITE ULOS.geojson  tien reunan äänestyskoe, reunaaanestys.rs
//! ALUE on postinumero, oletuksena kaikki rajakansion postinumerot/*.geojson. Aluetiedoston nimi on
//! ALUE-SHA256-vVERSIO.db tai .pmtiles, versio ympäristömuuttujasta APP_VERSION_NAME, esimerkiksi 0.1.0.
//! Yksi tiedosto rajauksen sisältä: LAHDEKANSIO RAJAKANSIO --polygon RAJAUS.geojson ULOS.db,
//! esimerkiksi testien test/tieverkkoSQLite.db rajauksella scripts/kehitys-alue.geojson.
//! Valitsin --nopeusalueet ETULIITE kirjoittaa nopeusrajoitusalueen linkit ETULIITE-sql.geojson.
//! Rakennus ei lataa lähteitä, vaan pysähtyy virheeseen, jos odotettua lähdedataa ei löydy. Valitsin --salli-lataus sallii verkkohaun alikomennoissa hae ja pohjakartat. Ilman sitä ohjelma tulostaa, mitä ladataan, arvioidun koon ja keston sekä kohteen, ja pysähtyy.
//! Ympäristömuuttuja TIEVERKKO_REUNAT=POLKU.geojson kirjoittaa ajoneuvoteiden ajoradan reunaviivat virheenjäljitystä varten.
//! Moduulit: lahteet (lähteet muistikantaan), osm (tiet ja palat), digiroad (linkit, leveys, nopeusrajoitus), pientare (jalkakäytävät,
//! pientareet, alueet), harm (harmonisointi), alueet (aluetiedostot), geom (viivafunktiot).
mod aanestys;
mod reunaaanestys;
mod ajolinja;
mod ajorata;
mod alueet;
mod digiroad;
mod drload;
mod geom;
mod hae;
mod harm;
mod korjaukset;
mod lahteet;
mod liikkumismuodot;
mod pinta;
mod risteys;
mod pohjakartat;
mod tarkista;
mod osm;
mod pientare;

use harm::Row;
use osm::{oneway, tag_of, Tags, NONMOTOR, VEHICLE};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

pub struct Seg {
    pub s: i64,
    pub e: i64,
    /// lon,lat-parit asteina
    pub ll: Vec<f64>,
    pub tags: String,
    pub lim: Option<i64>,
    /// Käytetyt lähteet, LAHDE_-bitit; vain meta-rivien valintaan, ei tallennu segment-tauluun, issue 53.
    pub lahteet: u8,
}

/// Maanmittauslaitoksen maastotietokannan tie, tagi mml:mtk_id.
pub const LAHDE_MML: u8 = 1;
/// Helsingin kevyen liikenteen alueen osan_leveys.
pub const LAHDE_HKI: u8 = 2;
/// Ajoneuvotien palat, joilla kävely kulkee jalkakäytävällä tai rinnakkaisella kävelyväylällä, pientare::Sidewalks::walk_elsewhere. Lokiin.
/// Ajoneuvoteiden reunaviivat (tie-id, ensimmäinen solmu, lähde, leveys m, oikea, vasen) ETRS-TM35FIN:ssä, kun
/// ympäristömuuttuja TIEVERKKO_REUNAT on asetettu. Virheenjäljitys, ei tuotantoformaattia.
type Reunaviiva = (i64, i64, &'static str, f64, Vec<f64>, Vec<f64>);
static REUNAVIIVAT: std::sync::Mutex<Vec<Reunaviiva>> = std::sync::Mutex::new(vec![]);

/// Kirjoittaa kerätyt reunaviivat GeoJSONiksi lon,lat-koordinaatein tie-id:n ja solmun mukaan järjestettynä.
fn kirjoita_reunaviivat(o: &osm::Osm, polku: &str) -> usize {
    let mut v = std::mem::take(&mut *REUNAVIIVAT.lock().unwrap());
    v.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    let mut f = std::io::BufWriter::new(std::fs::File::create(polku).unwrap());
    use std::io::Write;
    write!(f, "{{\"type\":\"FeatureCollection\",\"features\":[").unwrap();
    let mut n = 0;
    for (tie, solmu, lahde, leveys, oikea, vasen) in &v {
        for (puoli, c) in [("oikea", oikea), ("vasen", vasen)] {
            if c.len() < 4 { continue; }
            let ll = o.inv(c);
            let k: Vec<String> = ll.chunks(2).map(|p| format!("[{:.7},{:.7}]", p[0], p[1])).collect();
            if n > 0 { write!(f, ",").unwrap(); }
            write!(f, "\n{{\"type\":\"Feature\",\"properties\":{{\"tie\":{tie},\"solmu\":{solmu},\"lahde\":\"{lahde}\",\"leveys\":{leveys:.2},\"puoli\":\"{puoli}\"}},\"geometry\":{{\"type\":\"LineString\",\"coordinates\":[{}]}}}}", k.join(",")).unwrap();
            n += 1;
        }
    }
    writeln!(f, "\n]}}").unwrap();
    n
}

static KAVELY_MUUALLA: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// Digiroad-linkki tai Digiroadin nopeusrajoitusalue.
pub const LAHDE_DR: u8 = 4;

fn ohje() -> ! { eprintln!("{}", include_str!("main.rs").lines().skip(3).take(14).map(|l| &l[4.min(l.len())..]).collect::<Vec<_>>().join("\n")); std::process::exit(2) }

/// Rajakansion kaikki postinumerot, kun alueita ei annettu.
fn kaikki_alueet(rajat: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(std::path::Path::new(rajat).join("postinumerot")).unwrap_or_else(|_| { eprintln!("rajoja ei löytynyt: {rajat}/postinumerot"); std::process::exit(1) })
        .filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".geojson"))
        .map(|n| n.split('-').next().unwrap().to_string()).collect();
    v.sort();
    if v.is_empty() { eprintln!("rajoja ei löytynyt: {rajat}/postinumerot/*.geojson"); std::process::exit(1); }
    v
}

/// Postinumeroalueiden tiedostot RAJAKANSIO/postinumerot/<koodi>-*.geojson.
fn alue_tiedostot(rajat: &str, koodit: &[String]) -> Vec<std::path::PathBuf> {
    let d = std::path::Path::new(rajat).join("postinumerot");
    let nimet: Vec<String> = std::fs::read_dir(&d).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).collect();
    koodit.iter().map(|k| match nimet.iter().find(|n| n.starts_with(&format!("{k}-")) && n.ends_with(".geojson")) {
        Some(n) => d.join(n),
        None => { eprintln!("aluetta {k} ei löytynyt: {}", d.display()); std::process::exit(1) }
    }).collect()
}

/// Valitsimen --nopeusalueet ETULIITE arvo, drload::nopeusalueet_geojson.
static NOPEUSALUEET: std::sync::OnceLock<String> = std::sync::OnceLock::new();

fn main() {
    let mut a: Vec<String> = std::env::args().collect();
    if let Some(i) = a.iter().position(|x| x == "--salli-lataus") { a.remove(i); hae::salli_lataus(); }
    if let Some(i) = a.iter().position(|x| x == "--nopeusalueet") {
        if i + 1 >= a.len() { ohje() }
        let e = a.remove(i + 1);
        a.remove(i);
        NOPEUSALUEET.set(e).unwrap();
    }
    let k = a.get(1).cloned().unwrap_or_default();
    match k.as_str() {
        "tarkista" if a.len() == 3 => tarkista::tarkista(&a[2]),
        // Ilman alueita paketit annetaan muuttujassa DIGIROAD_PAKETIT.
        "hae" if a.len() == 3 => hae::hae(std::path::Path::new(&a[2]), &hae::paketit(&[])),
        "postinumerot" if a.len() == 3 => hae::postinumerot(std::path::Path::new(&a[2])),
        "kunnat" if a.len() == 3 => hae::kunnat(std::path::Path::new(&a[2])),
        // Kehitysnäkymän pintatiedosto: tieverkko pinta LAHDEKANSIO ALUE.db ULOS.json, pinta.rs.
        "pinta" if a.len() == 5 => pinta::pinta(std::path::Path::new(&a[2]), std::path::Path::new(&a[3]), std::path::Path::new(&a[4])),
        // Kehitysnäkymän ajoradan reunat: tieverkko ajorata LAHDEKANSIO RAJAKANSIO ALUE ULOS.geojson, ajorata.rs.
        // Tien reunan äänestyskoe: tieverkko reunaaanestys KERROKSET RASTERIT ETULIITE ULOS.geojson, reunaaanestys.rs.
        "reunaaanestys" if a.len() == 6 => reunaaanestys::reunaaanestys(std::path::Path::new(&a[2]), std::path::Path::new(&a[3]), &a[4], std::path::Path::new(&a[5])),
        "ajorata" if a.len() == 6 => ajorata::ajorata(std::path::Path::new(&a[2]), std::path::Path::new(&a[3]), &a[4], std::path::Path::new(&a[5])),
        "pohjakartat" if a.len() >= 4 => {
            pohjakartat_lupa(&a[3]);
            let al = if a.len() > 4 { a[4..].to_vec() } else { kaikki_alueet(&a[2]) };
            pohjakartat::pohjakartat(std::path::Path::new(&a[2]), std::path::Path::new(&a[3]), &al);
        }
        "tieverkot" if a.len() >= 5 => { a.remove(1); tieverkot(a); }
        _ if a.len() >= 4 && !["tarkista", "hae", "postinumerot", "kunnat", "pohjakartat", "tieverkot"].contains(&k.as_str()) => {
            let polygon = a.len() == 6 && a[3] == "--polygon";
            let (rajat, out) = (a[2].clone(), a[3].clone());
            let al = if a.len() > 4 { a[4..].to_vec() } else { kaikki_alueet(&rajat) };
            if !polygon { pohjakartat_lupa(&out); }
            tieverkot(a);
            if !polygon {
                let t = Instant::now();
                pohjakartat::pohjakartat(std::path::Path::new(&rajat), std::path::Path::new(&out), &al);
                eprintln!("pohjakartat {:.0} s", t.elapsed().as_secs_f64());
            }
        }
        _ => ohje(),
    }
}

/// Pohjakartan ote luetaan Protomapsin kokoelmasta verkosta, ellei PROTOMAPS_URL osoita paikalliseen tiedostoon. Lupa tarkistetaan
/// ennen pitkää tieverkkovaihetta, jotta ajo ei pysähdy vasta lopussa.
fn pohjakartat_lupa(out: &str) {
    if std::env::var("PROTOMAPS_URL").map_or(true, |u| u.starts_with("http")) {
        hae::vaadi_lupa("Protomaps-kokoelman listaus build-metadata.protomaps.dev ja pmtiles-ote", &format!("{out}/ALUE.pmtiles"));
    }
}

/// Pysähtyy virheeseen, jos lähteitä puuttuu, ja muodostaa tieverkot. Rakennus ei lataa; lataus on alikomento hae. a: ohjelma, LAHDEKANSIO, RAJAKANSIO, ULOSKANSIO ja alueet,
/// tai ohjelma, LAHDEKANSIO, RAJAKANSIO, --polygon, RAJAUS ja ULOS.db.
fn tieverkot(mut a: Vec<String>) {
    let t0 = Instant::now();
    let rajaus = a.len() == 6 && a[3] == "--polygon";
    if !rajaus && a.len() == 4 { let al = kaikki_alueet(&a[2]); a.extend(al); }
    let alue_tiedostot = if rajaus { vec![std::path::PathBuf::from(&a[4])] } else { alue_tiedostot(&a[2], &a[4..]) };
    // Rajauksen GeoJSON-tiedostossa, kuten scripts/kehitys-alue.geojson, ei ole kuntaa eikä vuotta, joten maakuntaa ei voi
    // johtaa. Silloin paketit annetaan muuttujassa DIGIROAD_PAKETIT.
    let paketit = if rajaus || std::env::var("DIGIROAD_PAKETIT").is_ok() {
        let p = hae::paketit(&[]);
        if p.is_empty() { eprintln!("anna rajauksessa Digiroad-paketit muuttujassa DIGIROAD_PAKETIT, esimerkiksi UUSIMAA"); std::process::exit(1); }
        p
    } else { hae::maakuntapaketit(&alue_tiedostot) };
    eprintln!("Digiroad-paketit {}", paketit.join(","));
    hae::vaadi_lahteet(std::path::Path::new(&a[1]), &paketit);
    if !rajaus {
        alueet::versio();
        std::fs::create_dir_all(std::path::Path::new(&a[3]).join("tyo")).unwrap();
        // Muodostus vie muistia noin 10 Gt ja levyä väliaikaistiedostoille muutaman gigatavun, mitattu 7.12.2026.
        if let Ok(o) = std::process::Command::new("df").arg("-h").arg(&a[3]).output() {
            eprintln!("vapaata levyä: {}", String::from_utf8_lossy(&o.stdout).lines().last().unwrap_or("").split_whitespace().nth(3).unwrap_or("?"));
        }
    }
    let log = |m: &str| eprintln!("[{:7.1}s] {}", t0.elapsed().as_secs_f64(), m);
    // DuckDB:n väliaikaistiedostot: aluetiedostoilla ULOSKANSIO/tyo/duck-tmp, rajauksella ULOS.db:n kansion duck-tmp.
    let tmp = if rajaus { std::path::Path::new(&a[5]).parent().unwrap().join("duck-tmp") } else { std::path::Path::new(&a[3]).join("tyo").join("duck-tmp") };
    let con = lahteet::lue(std::path::Path::new(&a[1]), std::path::Path::new(&a[2]), &tmp, &paketit);
    // Rajauksessa rajakansio poistetaan argumenteista, jolloin muut indeksit pysyvät: a[3] RAJAUS ja a[4] ULOS.
    if rajaus { a.remove(2); }
    liikkumismuodot::luo(&con);
    let mut o = osm::load(&con);
    if rajaus { let n = alueet::rajaa(&con, &mut o, &alueet::rajaus(&a[3])); log(&format!("rajaus {} teitä {n}", a[3])); }
    log(&format!("OSM ways {} nodes {} palat {}", o.ways.len(), o.nodes_map.len(), o.pieces.len()));
    let dr = drload::Dr::load(&con);
    log("Digiroad luettu");
    if let Some(e) = NOPEUSALUEET.get() { drload::nopeusalueet_geojson(&con, e); }
    let pt = pientare::Pientare::new(&con, &o);
    log("pientare-aineistot luettu");
    let taajama = osm::Taajama::load(&con, &o.fwd);
    let matches: Vec<Option<digiroad::Match>> = dr.liitokset(&con, &o);
    // Palan tunniste taulusta pala samassa järjestyksessä kuin o.pieces, osm::lue_palat.
    let pala_id: Vec<i64> = { let mut st = con.prepare("SELECT id FROM pala ORDER BY id").unwrap(); st.query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect() };
    assert_eq!(pala_id.len(), o.pieces.len(), "taulun pala rivit eivät vastaa paloja");
    ehdokkaat(&con, &o, &dr, &pt, &matches, &pala_id);
    let leveys = aanestys::leveys(&con);
    log(&format!("leveys- ja suojatie-ehdokkaat tallennettu, leveys äänestetty {} palalle", leveys.len()));
    // Ajoneuvotien reunojen lähde paloittain: ajorata-alue, Digiroad tai ei mitään.
    let mut rl: std::collections::BTreeMap<&str, usize> = Default::default();
    for (pi, (wi, _)) in o.pieces.iter().enumerate() {
        if !VEHICLE.contains(o.ways[*wi].tags.get("highway").map(|s| s.as_str()).unwrap_or("")) { continue; }
        *rl.entry(leveys.get(&pala_id[pi].to_string()).map(|(l, _)| l.as_str()).unwrap_or("ei")).or_default() += 1;
    }
    log(&format!("ajoneuvotien reunat paloittain {rl:?}"));
    let mut b = Build { o: &o, rows: vec![] };
    let ends: Vec<(i64, i64)> = o.pieces.iter().map(|(_, s)| (s[0], *s.last().unwrap())).collect();
    let ajoneuvo: Vec<bool> = o.pieces.iter().map(|(wi, _)| o.ways[*wi].tags.get("highway").is_some_and(|h| h != "service" && digiroad::VEHICLE.contains(&h.as_str()))).collect();
    let node_area = digiroad::node_areas(&ends, &matches, &dr.area, &ajoneuvo);
    for (pi, (wi, ids)) in o.pieces.iter().enumerate() {
        piece(&mut b, &dr, &pt, &taajama, &node_area, *wi, ids, matches[pi].as_ref(), leveys.get(&pala_id[pi].to_string()));
    }
    log(&format!("ajoneuvotien palat, joilla kävely muualla {}", KAVELY_MUUALLA.load(std::sync::atomic::Ordering::Relaxed)));
    for r in pt.area_rows(&o) { b.out(r.0, r.1, r.2, r.3, r.4, &taajama); }
    // Rivit kulkevat kannan kautta: Rust laskee rivien rakenteen, kirjoittaa ne tauluun rivi ja harmonisointi lukee ne taulusta.
    harm::kirjoita_rivit(&con, &std::mem::take(&mut b.rows));
    let (mut rows, cross) = harm::lue_rivit(&con, &o.cross_ways);
    log(&format!("rivejä ennen harmonisointia {}", rows.len()));
    // Harmonisointi laskee Rustissa verkon läpikäynnillä, ja tulos kulkee taulun rivi kautta deltana.
    harm::harmonize_all(&mut rows, &o.nodes_map, &cross);
    let n = harm::kirjoita_harmonisointi(&con, &rows);
    drop(rows);
    log(&format!("harmonisointi valmis, delta {n} riviä"));
    // Segmentit muodostaa SQL taulusta rivi tauluun segmentti. Rust katkaisee vain taajaman yli 200 m rivit, koska
    // välisolmun tunniste on BLAKE2b-tiiviste ja katkaisukohdat lasketaan GEOS-yhteensopivalla lineaarireferoinnilla.
    let katk = alueet::katkaistavat_rivit(&con);
    alueet::kirjoita_segmentit(&con, katk.iter().flat_map(|(id, r)| { let mut v = vec![]; write_row(&o, r, &mut v); v.into_iter().enumerate().map(move |(i, s)| (*id, i as i64, s)) }));
    drop(katk);
    // Rakennettavat alueet: autoverkon rajasolmut lasketaan vain niiden rajoista, ei kaikista postinumeroalueista.
    let rakennettavat: Vec<String> = if rajaus {
        let nimi = std::path::Path::new(&a[3]).file_name().unwrap().to_string_lossy().to_string();
        alueet::lue_rajaus(&con, &a[3], &nimi);
        vec![nimi]
    } else {
        alueet::lue_rakennettavat(&con, &a[2], &a[4..]);
        a[4..].to_vec()
    };
    let n = alueet::siivoa_kulkutavat(&con, &rakennettavat);
    let nr = alueet::rajoitus_vain_ajoneuvolle(&con);
    // Kääntöpaikan lenkki saa tulotien nopeusrajoituksen, ei Digiroadin lähimmän tien rajoitusta.
    con.execute_batch("UPDATE segmentti r SET lim = (SELECT max(t.lim) FROM segmentti t WHERE t.s < 3000000000000000 AND t.e < 3000000000000000 AND t.lim IS NOT NULL AND (t.s = r.s OR t.e = r.s OR t.s = r.e OR t.e = r.e OR t.s = (r.s - 3000000000000000) // 10 OR t.e = (r.s - 3000000000000000) // 10 OR t.s = (r.e - 3000000000000000) // 10 OR t.e = (r.e - 3000000000000000) // 10)) WHERE (r.s >= 3000000000000000 OR r.e >= 3000000000000000) AND r.lim IS NOT NULL").unwrap();
    log(&format!("nopeusrajoitus poistettu {nr} segmentiltä, joilla ei ole ajoneuvoa"));
    let (kok, kpuuttui) = korjaukset::sovella(&con, &korjaukset::lue(korjaukset::CSV));
    log(&format!("korjaukset.csv: sovellettu {kok}, kohde puuttui {kpuuttui}"));
    let (nfi, nsv, nmol, nei, npilkku, nkunta) = alueet::lisaa_nimet(&con);
    log(&format!("kadun nimet: name:fi {nfi}, name:sv {nsv}, molemmat {nmol}, ei nimeä {nei}, pilkku korvattu {npilkku}, nimellinen ilman kuntaa {nkunta}"));
    let maara: i64 = con.query_row("SELECT count(*) FROM segmentti", [], |r| r.get(0)).unwrap();
    log(&format!("segmenttejä {maara}, kulkutapojen siivouksen delta {n} riviä"));
    let nr = risteys::sovita(&con);
    log(&format!("risteyspäät sovitettu {nr}"));
    let ulk0 = ajolinja::ulkona(&con);
    log(&format!("autorivejä ajorata-alueen ulkona ennen tasoitusta {ulk0:?}"));
    let nl = ajolinja::ketjut(&con);
    log(&format!("ajolinjoja {nl}"));
    let nt = ajolinja::tasoita(&con);
    let pisteet: i64 = con.query_row("SELECT coalesce(sum(len(ll)) // 2, 0) FROM segmentti", [], |r| r.get(0)).unwrap();
    log(&format!("tasoitettu {nt} riviä, pisteitä {pisteet}"));
    log(&format!("autorivejä ajorata-alueen ulkona tasoituksen jälkeen {:?}", ajolinja::ulkona(&con)));
    if let Some(p) = std::env::var_os("TIEVERKKO_REUNAT") { log(&format!("reunaviivoja kirjoitettu {}", kirjoita_reunaviivat(&o, &p.to_string_lossy()))); }
    if rajaus {
        let nimi = std::path::Path::new(&a[3]).file_name().unwrap().to_string_lossy().to_string();
        let osm_base = serde_json::json!({ "koko": o.osm_base }).to_string().replace("\":\"", "\": \"");
        alueet::luo_alue_segmentti(&con);
        log("alueen segmentit luotu");
        alueet::kirjoita_kaikki_alueelle(&con, &nimi);
        log("alueen rivit kirjoitettu");
        alueet::write_db(&con, std::path::Path::new(&a[4]), &nimi, &nimi, &osm_base);
        log("aluetiedosto kirjoitettu");
    } else {
        alueet::write(&con, &a[2], &a[3], &a[4..], &o.osm_base);
    }
    // Muistikanta ja väliaikaistiedostot vapautetaan, kun viimeinen kantaa käyttävä vaihe, aluetiedostojen kirjoitus, on valmis.
    drop(con);
    let _ = std::fs::remove_dir_all(&tmp);
    log("valmis");
}

/// Leveys- ja suojatie-ehdokkaat paloittain tauluun ehdokas, toteutussuunnitelma-duckdb-rust.md kohta 3.3. Kohde on palan
/// tunniste taulussa pala; kohdan 6 ehdottama solmupari ei yksilöi palaa, koska rinnakkaisilla paloilla voi olla sama solmupari.
/// Leveyden äänestää aanestys::leveys, ja piece käyttää tulosta. OSM width kirjataan ehdokkaaksi vain, jos se jäsentyy
/// osm::width_m-säännöllä, koska jäsentymätön width ei kelpaa leveydeksi ja piece siirtyy silloin Helsingin osan_leveyteen.
/// Ajoneuvotiellä ehdokas on myös Helsingin ajorata-alueen pisteittäiset reunat, aanestys::ajoradan_reunat.
/// Lähteet: OSM width ja crossing-tagit, Helsingin osan_leveys ja ajorata-alue, Digiroadin DR_LEVEYS ARVO ja liikennemerkki E1 Suojatie
/// palaan liitetyllä linkillä. Arvot ovat lähteen kenttiä sellaisinaan, aanestys.rs.
fn ehdokkaat(con: &duckdb::Connection, o: &osm::Osm, dr: &drload::Dr, pt: &pientare::Pientare, matches: &[Option<digiroad::Match>], pala_id: &[i64]) {
    let mut e1: HashSet<String> = HashSet::new();
    let mut st = con.prepare("SELECT DISTINCT LINK_ID::VARCHAR FROM dr_liikennemerkit WHERE TYYPPI = 'E1' AND LINK_ID IS NOT NULL").unwrap();
    for r in st.query_map([], |r| r.get::<_, String>(0)).unwrap() { e1.insert(r.unwrap()); }
    let mut rivit: Vec<(String, &str, &str, String)> = vec![];
    let mut pisteet: Vec<(i64, i64, i64, f64, f64, bool)> = vec![];
    for (((wi, ids), mt), pid) in o.pieces.iter().zip(matches).zip(pala_id) {
        let w = &o.ways[*wi];
        let t = &w.tags;
        let kohde = pid.to_string();
        // Leveyden ehdokkaat ovat samat kuin funktion piece valinta: ajoneuvotiellä vain Digiroad, muilla teillä OSM width ja
        // Helsingin osan_leveys. Näin saman kohteen ehdokkaat ovat samassa yksikössä.
        if VEHICLE.contains(t.get("highway").map(|s| s.as_str()).unwrap_or("")) {
            if let Some(v) = mt.as_ref().and_then(|m| digiroad::width_at(&dr.lev, m)) { rivit.push((kohde.clone(), "leveys", "digiroad", v.to_string())); }
            // Risteys tietomallin mukaan (tietomalli.md osio Risteys): solmu, jota käyttää useampi tie, solmutunnisteesta.
            // Tihennetyn viivan pisteistä risteyksiä ovat ne kärjet, joiden solmu on risteys, geom::tihennetyt_karjet.
            let c = o.coords(ids);
            let t = geom::tihenna(&c, geom::TIHENNYS_M);
            let mut ris = vec![false; t.len() / 2];
            for (n, j) in ids.iter().zip(geom::tihennetyt_karjet(&c, geom::TIHENNYS_M)) { if o.uses.get(n).is_some_and(|u| *u > 1) { ris[j] = true; } }
            for (i, p) in t.chunks(2).enumerate() { pisteet.push((*pid, w.id, i as i64, p[0], p[1], ris[i])); }
        } else {
            if let Some(v) = t.get("width").filter(|_| osm::width_m(t).is_some()) { rivit.push((kohde.clone(), "leveys", "osm", v.clone())); }
            let g = o.coords(ids);
            if geom::length(&g) > 0.0 { if let Some(x) = pt.hki_width(&g) { rivit.push((kohde.clone(), "leveys", "hki_kevytliikenne", x.to_string())); } }
        }
        if o.cross_ways.contains(&w.id) {
            let tagi = ["footway", "cycleway", "crossing"].iter().find_map(|k| t.get(*k).filter(|v| *k == "crossing" || v.as_str() == "crossing").map(|v| format!("{k}={v}")));
            rivit.push((kohde.clone(), "suojatie", "osm", tagi.unwrap_or_default()));
        }
        if let Some(m) = mt { if e1.contains(&m.link_id) { rivit.push((kohde.clone(), "suojatie", "digiroad", "E1".into())); } }
    }
    aanestys::lisaa_ehdokkaat(con, &rivit);
    // Ajoneuvotien reunat Helsingin ajorata-alueesta ehdokkaiksi, aanestys::ajoradan_reunat.
    // Tiet, jotka jakavat solmun (tietomalli.md osio Risteys), risteyksen suun tunnistukseen.
    let mut solmun_tiet: HashMap<i64, Vec<i64>> = HashMap::new();
    for w in &o.ways { for n in w.nodes.iter().collect::<HashSet<_>>() { solmun_tiet.entry(*n).or_default().push(w.id); } }
    let mut naapurit: HashSet<(i64, i64)> = HashSet::new();
    for t in solmun_tiet.values().filter(|t| t.len() > 1) { for a in t { for b in t { if a != b { naapurit.insert((*a, *b)); } } } }
    let naapurit: Vec<(i64, i64)> = naapurit.into_iter().collect();
    let na = aanestys::ajoradan_reunat(con, &pisteet, &naapurit);
    eprintln!("ajoradan reunat ajorata-alueesta {na} palalle");
    let n = |s: &str| con.query_row(s, [], |r| r.get::<_, i64>(0)).unwrap();
    eprintln!("ehdokkaita leveys {} suojatie {}", n("SELECT count(*) FROM ehdokas WHERE ominaisuus = 'leveys'"), n("SELECT count(*) FROM ehdokas WHERE ominaisuus = 'suojatie'"));
}

struct Build<'a> {
    o: &'a osm::Osm,
    /// Rivit ja niiden OSM-tie, harm::kirjoita_rivit.
    rows: Vec<(Row, Option<i64>)>,
}

impl<'a> Build<'a> {
    /// Rivi muistiin, ja kaikki rivit kirjoitetaan tauluun rivi; harmonisointi ajetaan ennen taajaman katkaisua. tag on segmentin tagi, modes kulkutavat.
    fn out(&mut self, seq: Vec<i64>, mut line: Vec<f64>, mut changed: bool, tag: String, modes: Vec<String>, taajama: &osm::Taajama) {
        self.out_lim(seq, std::mem::take(&mut line), changed, tag, modes, None, None, 0, vec![], taajama);
        let _ = &mut changed;
    }
    #[allow(clippy::too_many_arguments)]
    fn out_lim(&mut self, seq: Vec<i64>, mut line: Vec<f64>, mut changed: bool, tag: String, modes: Vec<String>, lim: Option<i64>, way: Option<i64>, lahteet: u8, nimi: Vec<String>, taajama: &osm::Taajama) {
        let (s, e) = (seq[0], *seq.last().unwrap());
        if changed && line.len() < 4 { line = self.o.coords(&seq); changed = false; }
        let len = geom::length(&line);
        let mid = geom::interpolate(&line, len * 0.5);
        let taaj = taajama.contains(mid.0, mid.1);
        self.rows.push((Row { s, e, seq, coords: line, len, changed, tag, modes, lim, taaj, alive: true, lahteet, nimi }, way));
    }
}

/// Tieliikennelaki 729/2018, liite 1, merkit C32 ja C34: nopeusrajoitus koskee ajoneuvoa, ei jalankulkijaa.
/// Rivi saa nopeusrajoituksen vain, jos sen kulkutavoissa on car tai bicycle.
fn has_vehicle(modes: &[String]) -> bool { modes.iter().any(|m| m == "car" || m == "bicycle") }

#[cfg(test)]
mod lim_tests {
    use super::{has_vehicle, ajoradan_rivit, kevyen_rivit};
    fn v(a: &[&str]) -> Vec<String> { a.iter().map(|s| s.to_string()).collect() }
    /// Nimi Digiroadista liitetyllä palalla, muuten name:fi ja name:sv, ja OSM name vain kun ne puuttuvat.
    #[test]
    fn kadun_nimen_lahde() {
        use super::{kadun_nimi, Tags};
        let t = |kv: &[(&str, &str)]| -> Tags { kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() };
        let osm = t(&[("name", "Turvapolku"), ("name:fi", "Turvapolku"), ("name:sv", "Värnstigen")]);
        assert_eq!(kadun_nimi(&osm, Some(("Asetelmankuja".into(), "Stillebengränden".into()))), v(&["Asetelmankuja", "Stillebengränden", ""]));
        assert_eq!(kadun_nimi(&osm, None), v(&["Turvapolku", "Värnstigen", ""]));
        assert_eq!(kadun_nimi(&t(&[("name", "Storgatan")]), None), v(&["", "", "Storgatan"]));
        assert_eq!(kadun_nimi(&t(&[]), None), v(&["", "", ""]));
    }
    #[test]
    fn ajoradan_kulkutavat_omille_riveille() {
        let m = ["car", "bicycle", "walk", "running"];
        assert_eq!(ajoradan_rivit(&m, true, false), vec![(vec!["car"], 0.25), (vec!["bicycle"], 0.375), (vec!["walk", "running"], -0.5)]);
        assert_eq!(ajoradan_rivit(&m, false, false), vec![(vec!["car"], 0.0), (vec!["bicycle"], 0.375), (vec!["walk", "running"], -0.5)]);
        assert_eq!(ajoradan_rivit(&m, true, true), vec![(vec!["car"], 0.0), (vec!["bicycle"], 0.0), (vec!["walk", "running"], 0.0)]);
        assert_eq!(ajoradan_rivit(&["car"], true, false), vec![(vec!["car"], 0.25)]);
    }
    #[test]
    fn kevyen_liikenteen_kulkutavat_omille_riveille() {
        assert_eq!(kevyen_rivit(&["bicycle", "walk", "running"]), vec![vec!["bicycle"], vec!["walk", "running"]]);
        assert_eq!(kevyen_rivit(&["walk", "running"]), vec![vec!["walk", "running"]]);
    }
    #[test]
    fn kavelyrivi_ei_saa_rajoitusta() {
        assert!(!has_vehicle(&v(&["walk", "running"])));
        assert!(has_vehicle(&v(&["car"])));
        assert!(has_vehicle(&v(&["bicycle", "walk"])));
    }
    #[test]
    fn oneway_bicycle_ajoneuvotiella() {
        use super::bike_dirs;
        assert_eq!(bike_dirs(Some("no"), &[1]), vec![1, -1]);
        assert_eq!(bike_dirs(Some("yes"), &[1, -1]), vec![1]);
        assert_eq!(bike_dirs(Some("-1"), &[1, -1]), vec![-1]);
        assert_eq!(bike_dirs(None, &[-1]), vec![-1]);
    }
    #[test]
    fn oneway_koskee_vain_ajoneuvoja() {
        use super::road_modes;
        // oneway=yes: vastasuuntaan vain kävely ja juoksu
        assert_eq!(road_modes(-1, &[1], &[1], false, false, false, false, false), vec!["walk", "running"]);
        assert_eq!(road_modes(1, &[1], &[1], false, false, false, false, false), vec!["car", "bicycle", "walk", "running"]);
        // oneway:bicycle=no: pyörä myös vastavirtaan
        assert_eq!(road_modes(-1, &[1], &[1, -1], false, false, false, false, false), vec!["bicycle", "walk", "running"]);
    }
}

#[allow(clippy::too_many_arguments)]
fn piece(b: &mut Build, dr: &drload::Dr, pt: &pientare::Pientare, taajama: &osm::Taajama, node_area: &HashMap<i64, i64>, wi: usize, ids: &[i64], mt: Option<&digiroad::Match>, lev: Option<&(String, String)>) {
    let o = b.o;
    let w = &o.ways[wi];
    let t: &Tags = &w.tags;
    let tag = tag_of(t);
    let h = t.get("highway").map(|s| s.as_str()).unwrap_or("");
    let allowed = &w.allowed;
    let g = o.coords(ids);
    // Leveys äänestyksestä, aanestys::leveys: ajoneuvotiellä Digiroad senttimetreinä, kevyen liikenteen tiellä OSM width
    // tai Helsingin osan_leveys metreinä. Ehdokkaat kirjaa funktio ehdokkaat.
    let lev_m = |lahde: &str| lev.filter(|(l, _)| l == lahde).map(|(_, a)| a.as_str());
    let nimi = kadun_nimi(t, mt.map(|m| dr.nimet.get(&m.link_id).cloned().unwrap_or_default()));
    let lahde0 = std::cell::Cell::new(if t.contains_key("mml:mtk_id") { LAHDE_MML } else { 0 } | if mt.is_some() { LAHDE_DR } else { 0 });
    // Ajoradan reunat OSM-järjestyksessä, tietomalli.md osio Kulkutapojen sivuttainen sijainti: Helsingin ajorata-alueen
    // pisteittäiset d_O ja d_V, muuten Digiroadin leveyden W puolikas kummallekin puolelle, muuten ei reunoja.
    let reunat: Option<geom::Reunat> = if let Some(a) = lev_m("hki_ajorata") {
        lahde0.set(lahde0.get() | LAHDE_HKI);
        let (mut ro, mut rv) = aanestys::reunat_arvosta(a);
        // Mittaamaton puoli (NA) ei äänestä; siinä varalähde kuten ilman ehdokasta, päätös 13.12.2026.
        let vara = mt.and_then(|m| digiroad::width_at(&dr.lev, m)).map(|v| v as f64 / 200.0).unwrap_or(geom::OLETUS_W_M / 2.0);
        for x in ro.iter_mut().chain(rv.iter_mut()) { if x.is_nan() { *x = vara; } }
        Some(geom::Reunat { o: ro, v: rv, tihea: true })
    } else {
        Some(lev_m("digiroad").map(|a| geom::Reunat::vakio(ids.len(), a.parse::<i64>().unwrap() as f64 / 200.0))
            // Käyttäjä 9.12.2026: väylällä on aina vähintään kaksi kaistaa; leveys tuntematon -> oletus W = 6 m.
            .unwrap_or_else(|| geom::Reunat::vakio(ids.len(), geom::OLETUS_W_M / 2.0)))
    };
    if std::env::var_os("TIEVERKKO_REUNAT").is_some() && h != "service" && digiroad::VEHICLE.contains(&h) {
        let lahde = if lev_m("hki_ajorata").is_some() { "hki_ajorata" } else if lev_m("digiroad").is_some() { "digiroad" } else { "oletus" };
        let r = reunat.as_ref().unwrap();
        let mut lev: Vec<f64> = r.o.iter().zip(&r.v).map(|(a, b)| a + b).collect();
        lev.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let (oikea, vasen) = r.reunaviivat(&o.coords(ids));
        REUNAVIIVAT.lock().unwrap().push((w.id, ids[0], lahde, lev.get(lev.len() / 2).copied().unwrap_or(0.0), oikea, vasen));
    }
    // emit: direction 1 = OSM-järjestys, -1 = vastaan
    let emit = |b: &mut Build, direction: i32, kind: &str, offset_frac: f64, rakennettu: bool, modes: &[&str], keep_right: f64, shift: f64| {
        let modes: Vec<String> = modes.iter().filter(|m| allowed.contains(**m)).map(|m| m.to_string()).collect();
        if modes.is_empty() { return; }
        let seq: Vec<i64> = if direction == 1 { ids.to_vec() } else { ids.iter().rev().cloned().collect() };
        let mut line = o.coords(&seq);
        if offset_frac != 0.0 { if let Some(r) = &reunat { line = if direction == 1 { r.siirra(&line, offset_frac) } else { r.kaanna().siirra(&line, offset_frac) }; } }
        if shift != 0.0 { line = geom::offset_curve(&line, if direction == 1 { shift } else { -shift }); }
        if keep_right != 0.0 { line = geom::offset_curve(&line, -keep_right); }
        let mut lim = None;
        let mut lahteet = lahde0.get();
        if kind != "shoulder" && !rakennettu && VEHICLE.contains(h) {
            let len = geom::length(&g); let mp = geom::interpolate(&g, len * 0.5);
            if let Some((v, lahde)) = digiroad::speed_limit(mt, &dr.nop, direction as i8, node_area.get(&ids[0]).cloned(), node_area.get(ids.last().unwrap()).cloned(), h, taajama.contains(mp.0, mp.1)) {
                lim = Some(v);
                if lahde == "digiroad" || lahde == "alue" { lahteet |= LAHDE_DR; }
            }
        }
        let changed = (offset_frac != 0.0 && reunat.is_some()) || keep_right != 0.0 || shift != 0.0;
        b.out_lim(seq, line, changed, kind.to_string(), modes, lim, Some(w.id), lahteet, nimi.clone(), taajama);
    };
    if VEHICLE.contains(h) {
        let mut ow = oneway(t);
        if ow == 0 { if let Some(d) = mt.and_then(|m| digiroad::digiroad_oneway(m)) { ow = d as i32; } }
        let dirs: Vec<i32> = if ow != 0 { vec![ow] } else { vec![1, -1] };
        let tv = |k: &str| t.get(k).map(|s| s.as_str());
        let no_foot = matches!(tv("foot"), Some("no") | Some("use_sidepath")) || h == "motorway";
        let no_bike = matches!(tv("bicycle"), Some("no") | Some("use_sidepath")) || h == "motorway";
        let sh = tv("shoulder").unwrap_or("");
        let mut shoulder_dirs = vec![];
        if matches!(sh, "yes" | "both" | "left" | "right") {
            for &dv in &dirs { let side = if dv == 1 { "right" } else { "left" }; if sh == "yes" || sh == "both" || sh == side { shoulder_dirs.push(dv); } }
        }
        // Jalkakäytävät: pientare-moduuli päättää, rakennetaanko ja millä puolilla.
        let sw = pt.sidewalks(o, w, ids, reunat.as_ref(), no_foot);
        if sw.walk_elsewhere { KAVELY_MUUALLA.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }
        let cyc = |side: &str| -> Option<&str> {
            tv(&format!("cycleway:{side}")).or(tv("cycleway:both")).or(if side == "right" || ow == 0 { tv("cycleway") } else { None })
        };
        let mut lane_dirs_all = HashSet::new();
        for side in ["right", "left"] {
            if matches!(cyc(side), Some("lane") | Some("track")) { lane_dirs_all.insert(if ow != 0 { ow } else if side == "right" { 1 } else { -1 }); }
        }
        // Pyörän ajosuunnat: oneway:bicycle ohittaa auton ajosuunnan, OSM Key:oneway:bicycle.
        let bike_dirs = bike_dirs(tv("oneway:bicycle"), &dirs);
        for dv in [1, -1] {
            let modes = road_modes(dv, &dirs, &bike_dirs, no_bike, no_foot || sw.walk_elsewhere, shoulder_dirs.contains(&dv), lane_dirs_all.contains(&dv), h == "living_street");
            for (m, f) in ajoradan_rivit(&modes, ow == 0, h == "living_street") { emit(b, dv, &tag, f, false, &m, 0.0, 0.0); }
        }
        // Piennar: pyörä ajosuuntaan ja kävely vastasuuntaan omina segmentteinään samalla viivalla 0,5 W,
        // tietomalli.md osio Kulkutapojen sivuttainen sijainti, skenaario 2.
        for &dv in &shoulder_dirs {
            emit(b, dv, "shoulder", 0.5, false, &["bicycle"], 0.0, 0.0);
            if !no_foot { emit(b, -dv, "shoulder", -0.5, false, &["walk", "running"], 0.0, 0.0); }
        }
        for side in ["right", "left"] {
            let v = match cyc(side) { Some(v @ ("lane" | "track")) => v, _ => continue };
            let ktag = if v == "lane" { "cycle_lane" } else { "cycleway" };
            let dv = if ow != 0 { ow } else if side == "right" { 1 } else { -1 };
            let rot = (side == "right") == (dv == 1);
            emit(b, dv, ktag, if rot { 0.5 } else { -0.5 }, true, &["bicycle"], 0.0, 0.0);
        }
        if sw.unknown_side { for dv in [1, -1] { emit(b, dv, "footway", 0.0, true, &["walk", "running"], 0.0, 0.0); } }
        for side in &sw.built_sides {
            for dv in [1, -1] {
                let rot = (side.as_str() == "right") == (dv == 1);
                emit(b, dv, "footway", if rot { 0.5 } else { -0.5 }, true, &["walk", "running"], 0.0, 0.0);
            }
        }
    } else if NONMOTOR.contains(h) || NONMOTOR.contains(tag.as_str()) {
        let tv = |k: &str| t.get(k).map(|s| s.as_str());
        // Liikkumismuodot tageista tulevat muistikannan taulusta, liikkumismuodot.rs; emit suodattaa ne tien sallittuihin.
        let modes: Vec<&str> = ["bicycle", "walk", "running"].into_iter().filter(|m| allowed.contains(m)).collect();
        let kr = if let Some(a) = lev_m("osm") { osm::leveys_m(a).unwrap() / 4.0 } else if let Some(a) = lev_m("hki_kevytliikenne") { lahde0.set(lahde0.get() | LAHDE_HKI); a.parse::<f64>().unwrap() / 4.0 } else { 0.0 };
        let mut bow = 0;
        if h == "cycleway" {
            let onew = tv("oneway").unwrap_or("");
            if matches!(onew, "yes" | "1" | "true") || tv("oneway:bicycle") == Some("yes") { bow = 1; }
            else if onew == "-1" || tv("oneway:bicycle") == Some("-1") { bow = -1; }
            if tv("oneway:bicycle") == Some("no") { bow = 0; }
        }
        let ss = if h == "cycleway" && tv("segregated") == Some("yes") && modes.contains(&"walk") && kr != 0.0 { pt.street_side(&g) } else { 0 };
        if bow != 0 {
            emit(b, bow, &tag, 0.0, false, &["bicycle"], 0.0, 0.0);
            if modes.contains(&"walk") { for dv in [1, -1] { emit(b, dv, &tag, 0.0, false, &["walk", "running"], kr, 0.0); } }
        } else if ss != 0 {
            // Eroteltu pyörätie: pyöräily kadun puolelle, kävely kadusta poispäin.
            let half = kr;
            for dv in [1, -1] {
                emit(b, dv, &tag, 0.0, false, &["bicycle"], half / 2.0, ss as f64 * half);
                emit(b, dv, "footway", 0.0, true, &["walk", "running"], half / 2.0, -(ss as f64) * half);
            }
        } else {
            // Pyörä ja kävely omina riveinään samalle viivalle, tietomalli.md osio Kulkutapojen sivuttainen sijainti.
            for dv in [1, -1] { for m in kevyen_rivit(&modes) {
                // Käyttäjä 9.12.2026: kaksi kulkutapaa ei koskaan samalla viivalla; yhteisellä väylällä pyörä w/4 oikealle, kävely w/4 vasemmalle.
                let yhteinen = kevyen_rivit(&modes).len() > 1;
                let w4 = kr.max(geom::KEVYT_SIIRTO_M);
                let s = if !yhteinen { 0.0 } else if m.contains(&"bicycle") { -w4 } else { w4 };
                emit(b, dv, &tag, 0.0, false, &m, if yhteinen { 0.0 } else { kr }, if dv == 1 { s } else { -s });
            } }
        }
    }
}

/// Kadun nimi [fi, sv, OSM name], käyttäjä 9.12.2026: Digiroadiin liitetyllä palalla linkin TIENIMI_SU ja TIENIMI_RU,
/// muuten OSM-tien name:fi ja name:sv. OSM name otetaan vain, kun name:fi ja name:sv puuttuvat; sen kielen valitsee
/// segmentin kunta, alueet::lisaa_nimet.
fn kadun_nimi(t: &Tags, dr: Option<(String, String)>) -> Vec<String> {
    if let Some((fi, sv)) = dr { return vec![fi, sv, String::new()]; }
    let g = |k: &str| t.get(k).map(|s| s.trim().to_string()).unwrap_or_default();
    let (fi, sv) = (g("name:fi"), g("name:sv"));
    let n = if fi.is_empty() && sv.is_empty() { g("name") } else { String::new() };
    vec![fi, sv, n]
}

/// Ajoneuvotien pyöräilysuunnat: `oneway:bicycle=no` molemmat, `yes`/`1`/`true` OSM-järjestys,
/// `-1` vastaan, muuten auton suunnat `car_dirs`.
fn bike_dirs(ob: Option<&str>, car_dirs: &[i32]) -> Vec<i32> {
    match ob {
        Some("no") => vec![1, -1],
        Some("yes" | "1" | "true") => vec![1],
        Some("-1") => vec![-1],
        _ => car_dirs.to_vec(),
    }
}

/// Ajoradan kulkutavat kulkutaparyhmittäin omiksi riveiksi ja kunkin sivusiirto osuutena leveydestä W kulkusuunnan oikealle,
/// tietomalli.md osio Kulkutapojen sivuttainen sijainti: auto 0,25 W kaksisuuntaisella ja 0 yksisuuntaisella, pyörä 0,375 W,
/// kävely 0,5 W kulkusuunnan vasemmalle eli vastaantulevaa liikennettä kohti, 13 § 3 mom. Pihakadulla kaikki keskiviivalle.
/// W on kaksi kertaa oman puolen reunan etäisyys d, joten osuudet ovat 0,5 d, 0,75 d ja d; reunat geom::Reunat.
/// Tuntematon leveys pitää viivan keskiviivalla funktiossa piece.
fn ajoradan_rivit(modes: &[&'static str], kaksisuuntainen: bool, living: bool) -> Vec<(Vec<&'static str>, f64)> {
    let ryhmat: [(&[&str], f64); 3] = [(&["car"], if kaksisuuntainen { 0.25 } else { 0.0 }), (&["bicycle"], 0.375), (&["walk", "running"], -0.5)];
    ryhmat.iter().filter_map(|(g, f)| {
        let m: Vec<&'static str> = modes.iter().copied().filter(|x| g.contains(x)).collect();
        if m.is_empty() { None } else { Some((m, if living { 0.0 } else { *f })) }
    }).collect()
}

/// Kevyen liikenteen tien kulkutavat ryhmittäin omiksi riveiksi: bicycle ja walk,running.
fn kevyen_rivit<'a>(modes: &[&'a str]) -> Vec<Vec<&'a str>> {
    [&["bicycle"][..], &["walk", "running"][..]].iter()
        .map(|g| modes.iter().copied().filter(|x| g.contains(x)).collect::<Vec<_>>()).filter(|m| !m.is_empty()).collect()
}

/// Ajoradan segmentin kulkutavat suuntaan `dv`. oneway koskee ajoneuvoja: auto kulkee `car_dirs`,
/// pyörä `bike_dirs`, kävely ja juoksu aina molempiin suuntiin, ellei kävely ole muualla tai pientareella.
#[allow(clippy::too_many_arguments)]
fn road_modes(dv: i32, car_dirs: &[i32], bike_dirs: &[i32], no_bike: bool, no_walk: bool, shoulder: bool, lane: bool, living: bool) -> Vec<&'static str> {
    let mut m = vec![];
    if car_dirs.contains(&dv) { m.push("car"); }
    if living {
        if bike_dirs.contains(&dv) && !no_bike { m.push("bicycle"); }
        m.extend(["walk", "running"]);
        return m;
    }
    if !no_bike && bike_dirs.contains(&dv) && !shoulder && !lane { m.push("bicycle"); }
    if !no_walk && !shoulder { m.extend(["walk", "running"]); }
    m
}

/// Taajaman pilkkomissääntö, tietomalli.md: osien määrä pituuden mukaan.
fn osien_maara(p: f64) -> usize {
    if p <= 200.0 { return 1; }
    if p > 1000.0 { return (p / 200.0).ceil() as usize; }
    for (raja, osia) in [(800.0, 6), (500.0, 5), (400.0, 4), (300.0, 3), (200.0, 2)] { if p > raja { return osia; } }
    1
}

/// Solmutunniste negatiivisena, alle 2^48, sama molemmille ajosuunnille.
pub fn hash_node(s: &str) -> i64 {
    use blake2::digest::{Update, VariableOutput};
    let mut h = blake2::Blake2bVar::new(6).unwrap();
    h.update(s.as_bytes());
    let mut out = [0u8; 6];
    h.finalize_variable(&mut out).unwrap();
    -(out.iter().fold(0i64, |a, &x| (a << 8) | x as i64)) - 1
}

fn valisolmu(a: i64, b: i64, i: usize, k: usize) -> i64 {
    let (lo, hi, j) = if a <= b { (a, b, i) } else { (b, a, k - i) };
    hash_node(&format!("{lo} {hi} {j} {k}"))
}

fn katkaisukohdat(o: &osm::Osm, line: &[f64], seq: &[i64]) -> Vec<usize> {
    let l = geom::length(line);
    let k = (l / 200.0).ceil() as usize;
    if k < 2 || seq.len() < 3 { return vec![]; }
    let d: Vec<f64> = seq.iter().map(|n| { let p = o.nodes_map[n]; geom::project(line, p.0, p.1) }).collect();
    let mut out: Vec<usize> = vec![];
    for i in 1..k {
        let tgt = l * i as f64 / k as f64;
        let mut j = 1;
        for m in 1..seq.len() - 1 { if (d[m] - tgt).abs() < (d[j] - tgt).abs() { j = m; } }
        if out.last().is_none_or(|&x| j > x) { out.push(j); }
    }
    out
}

fn write_row(o: &osm::Osm, r: &Row, segs: &mut Vec<Seg>) {
    let mut tags = vec![r.tag.clone()];
    tags.extend(r.modes.iter().cloned());
    if r.taaj { tags.push("taajama".into()); }
    let tags = tags.join(",");
    // Kulkutavat voivat muuttua emitin jälkeen, joten sääntö sovelletaan vasta kirjoitettaessa.
    let lim = if has_vehicle(&r.modes) { r.lim } else { None };
    let line = &r.coords;
    let ll = geom::length(line);
    let cut = if r.taaj && ll > 200.0 { katkaisukohdat(o, line, &r.seq) } else { vec![] };
    let mut rajat = vec![0];
    rajat.extend(cut.iter().cloned());
    rajat.push(r.seq.len() - 1);
    for w in rajat.windows(2) {
        let (x, y) = (w[0], w[1]);
        let pala: Vec<f64> = if cut.is_empty() { line.clone() } else if r.changed {
            let a = if x > 0 { let p = o.nodes_map[&r.seq[x]]; geom::project(line, p.0, p.1) } else { 0.0 };
            let b = if y < r.seq.len() - 1 { let p = o.nodes_map[&r.seq[y]]; geom::project(line, p.0, p.1) } else { ll };
            geom::substring(line, a, b)
        } else { o.coords(&r.seq[x..=y]) };
        let (a_, b_) = if cut.is_empty() { (r.s, r.e) } else { (r.seq[x], r.seq[y]) };
        let pl = geom::length(&pala);
        let k = if r.taaj { osien_maara(pl) } else { 1 };
        if k == 1 {
            let lonlat = if r.changed { o.inv(&pala) } else { r.seq[x..=y].iter().flat_map(|n| { let p = o.lonlat[n]; [p.0, p.1] }).collect() };
            segs.push(Seg { s: a_, e: b_, ll: lonlat, tags: tags.clone(), lim, lahteet: r.lahteet });
            continue;
        }
        let mut ends = vec![a_];
        for i in 1..k { ends.push(valisolmu(a_, b_, i, k)); }
        ends.push(b_);
        for i in 0..k {
            let q = geom::substring(&pala, pl * i as f64 / k as f64, pl * (i + 1) as f64 / k as f64);
            segs.push(Seg { s: ends[i], e: ends[i + 1], ll: o.inv(&q), tags: tags.clone(), lim, lahteet: r.lahteet });
        }
    }
}
