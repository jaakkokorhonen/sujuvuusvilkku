//! Lähteiden haku kansioon LAHDEKANSIO. Kukin lähde ladataan vain, jos sitä ei ole paikallisesti.
//! Oma lähde ensin, käyttäjä 9.12.2026: jokainen verkkohaku katsoo ensin lähdekansiosta, onko tiedosto jo olemassa, ja jos on, verkkoon ei oteta yhteyttä.
//! Puuttuvasta kohteesta ohjelma ei lataa, vaan tulostaa URL:n, arvioidun koon ja keston sekä kohteen ja pysähtyy, ellei komennossa ole --salli-lataus.
//! Digiroad-julkaisulista tallennetaan tieverkko-lahteet/digiroad-julkaisulista.txt:hen .lahde-tiedostoineen ensimmäisellä haulla.
//! - geofabrik/finland-latest.osm.pbf ja .md5: Geofabrikin Suomen ote, ODbL 1.0. Tarkistussumma verrataan, ja ero keskeyttää ajon.
//! - tieverkko-lahteet/digiroad/<paketti>/<alue>/ ja liikennemerkit/<paketti>/<alue>/: Digiroadin uusimman julkaisun R-irrotuksen
//!   maakuntapaketit, tietolajit DR_LINKKI, DR_LEVEYS, DR_NOPEUSRAJOITUS ja DR_LIIKENNEMERKIT, CC BY 4.0.
//!   Julkaisu on aina Digitrafficin S3-listauksen uusin kansio digiroad/VVVV_NN/, ja paketit ovat sen Maakuntajako_digiroad_R-kansion
//!   zipit. Ladataan vain rakennettavien alueiden maakuntien paketit, funktio maakuntapaketit. Ehdotus: kaikkia
//!   19:ää ei ladata, koska koko maan paketit veivät levyä noin 9 Gt ja täyttivät levyn 8.12.2026. Ympäristömuuttuja DIGIROAD_PAKETIT, esimerkiksi UUSIMAA,VARSINAIS-SUOMI, ohittaa johdetut paketit.
//!   Paketin osoite kirjoitetaan tiedostoon digiroad/<paketti>/<paketti>.zip.url, jotta julkaisu on tiedossa paketin vieressä. Paketilla ei ole julkaistua tarkistussummaa,
//!   joten ladatun zipin SHA-256 kirjoitetaan ennen purkua tiedostoon digiroad/<paketti>/<paketti>.zip.sha256 sha256sum-muodossa.
//!   Tiiviste säilyy, vaikka zip poistetaan, ja tiedoston muokkauspäivä on hakupäivä. lahteet.rs kirjaa sen tauluun lahde_meta.
//! - tieverkko-lahteet/taajama.json: Digiroad WFS, taso digiroad:dr_taajama_alueet, CC BY 4.0.
//! - tieverkko-lahteet/helsinki-kevytliikenne.json: Helsingin avoin WFS, taso avoindata:YLRE_Katu_ja_viherosat_kevytliikenne_alue, CC BY 4.0.
//! - tieverkko-lahteet/helsinki-ajorata.json: Helsingin avoin WFS, taso avoindata:YLRE_Katu_ja_viherosat_ajorata_alue, CC BY 4.0,
//!   ja sen vieressä helsinki-ajorata.json.lahde riveillä url:, haettu: ja sha256:. Ajoradan reunat, tietomalli.md osio Kulkutapojen sivuttainen sijainti.
//! - tieverkko-lahteet/mml/<nimi>-tieviiva.json: Maanmittauslaitoksen maastotietokanta, kokoelma tieviiva, kohdeluokat
//!   12313 polku ja 12316 ajopolku, CC BY 4.0. Haetaan, kun ympäristömuuttuja MML_BBOX on muodossa
//!   nimi:lon_min,lat_min,lon_max,lat_max, esimerkiksi Rovaniemi:24.73,66.15,27.33,67.18. API-avain luetaan avainnipusta nimellä mml-api-key.
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

pub const GEOFABRIK: &str = "https://download.geofabrik.de/europe/finland-latest.osm.pbf";
/// Digitrafficin roadnetwork-ämpärin S3-listaus, ListObjectsV2. Juuren /roadnetwork/digiroad/ ei listaa, vaan palauttaa NoSuchKey, tutkittu curlilla 8.12.2026.
const DIGITRAFFIC_S3: &str = "https://tie.digitraffic.fi/roadnetwork/";
pub const TAAJAMA: &str = "https://avoinapi.vaylapilvi.fi/vaylatiedot/digiroad/ows?service=WFS&version=2.0.0&request=GetFeature&typeNames=digiroad:dr_taajama_alueet&outputFormat=application/json&srsName=EPSG:4326";
pub const HKI: &str = "https://kartta.hel.fi/ws/geoserver/avoindata/wfs?service=WFS&version=2.0.0&request=GetFeature&typeNames=avoindata:YLRE_Katu_ja_viherosat_kevytliikenne_alue&outputFormat=application/json&srsName=EPSG:3067";
pub const HKI_AJORATA: &str = "https://kartta.hel.fi/ws/geoserver/avoindata/wfs?service=WFS&version=2.0.0&request=GetFeature&typeNames=avoindata:YLRE_Katu_ja_viherosat_ajorata_alue&outputFormat=application/json&srsName=EPSG:3067";
pub const MML: &str = "https://avoin-paikkatieto.maanmittauslaitos.fi/maastotiedot/features/v1/collections/tieviiva/items";
const UA: &str = "sujuvuusvilkku-tieverkko";

/// Verkkohaku sallitaan vain, kun käyttäjä antaa --salli-lataus. main.rs kutsuu salli_lataus().
static SALLI_LATAUS: AtomicBool = AtomicBool::new(false);

pub fn salli_lataus() { SALLI_LATAUS.store(true, Ordering::Relaxed); }

/// Lupa verkkohakuun. Ilman lupaa palautetaan viesti, jossa on URL, arvioitu koko ja kesto ja kohde.
pub fn lupa(url: &str, minne: &str) -> Result<(), String> {
    if SALLI_LATAUS.load(Ordering::Relaxed) { return Ok(()); }
    Err(lupa_viesti(url, minne))
}

fn lupa_viesti(url: &str, minne: &str) -> String {
    format!("Verkkohaku ei ole sallittu ilman lupaa, eikä kohdetta löytynyt lähdekansiosta.\nLadataan: {url}\nArvioitu koko: tuntematon\nArvioitu kesto: tuntematon\nTallennetaan: {minne}\nAja uudelleen lisäämällä --salli-lataus, kun olet hyväksynyt latauksen.")
}

/// Pysähtyy virheeseen, ellei lupaa ole. Kutsutaan ennen jokaista verkkokutsua ja ennen pitkiä verkkovaiheita.
pub fn vaadi_lupa(url: &str, minne: &str) {
    if let Err(v) = lupa(url, minne) { eprintln!("{v}"); std::process::exit(1) }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(1800))).build().into()
}

fn get(url: &str, minne: &str) -> Vec<u8> {
    vaadi_lupa(url, minne);
    let mut v = vec![];
    agent().get(url).header("User-Agent", UA).call().unwrap_or_else(|e| { eprintln!("haku epäonnistui {url}: {e}"); std::process::exit(1) })
        .into_body().into_reader().read_to_end(&mut v).unwrap();
    v
}

/// Lataa tiedostoon väliaikaisnimen kautta, jotta keskeytynyt lataus ei jää paikalliseksi lähteeksi.
fn lataa(url: &str, f: &Path) {
    vaadi_lupa(url, &f.display().to_string());
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    let tmp = f.with_extension("lataus");
    let mut r = agent().get(url).header("User-Agent", UA).call().unwrap_or_else(|e| { eprintln!("haku epäonnistui {url}: {e}"); std::process::exit(1) }).into_body().into_reader();
    let mut out = std::fs::File::create(&tmp).unwrap();
    std::io::copy(&mut r, &mut out).unwrap();
    std::fs::rename(&tmp, f).unwrap();
    eprintln!("ladattu {}", f.display());
}

/// Tiedoston SHA-256 heksana. Käyttäjä 8.12.2026: hashi kerätään, jotta tiedetään, mitä tiedostoa on käytetty.
pub fn sha256_tiedosto(f: &Path) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    std::io::copy(&mut std::fs::File::open(f).unwrap(), &mut h).unwrap();
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Hakee WFS-vastauksen ja pysähtyy, jos vastaus ei ole HTTP 200 tai GeoJSON-FeatureCollection. Ei vaihtoehtoista lähdettä,
/// käyttäjän hyväksymä ehdotus 8.12.2026.
fn hae_wfs(url: &str, f: &Path) {
    vaadi_lupa(url, &f.display().to_string());
    let virhe =|syy: String| -> ! { eprintln!("WFS-haku pysähtyi: {url}\nsyy: {syy}"); std::process::exit(1) };
    let cfg = agent().get(url).header("User-Agent", UA).config().http_status_as_error(false).build();
    let vastaus = cfg.call().unwrap_or_else(|e| virhe(e.to_string()));
    let tila = vastaus.status().as_u16();
    let mut v = vec![];
    vastaus.into_body().into_reader().read_to_end(&mut v).unwrap_or_else(|e| virhe(e.to_string()));
    if tila != 200 { virhe(format!("HTTP {tila}: {}", String::from_utf8_lossy(&v[..v.len().min(300)]))); }
    let d: serde_json::Value = serde_json::from_slice(&v).unwrap_or_else(|e| virhe(format!("vastaus ei ole JSON: {e}: {}", String::from_utf8_lossy(&v[..v.len().min(300)]))));
    if d["type"] != "FeatureCollection" || !d["features"].is_array() { virhe(format!("vastaus ei ole GeoJSON-FeatureCollection, type {}", d["type"])); }
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, &v).unwrap();
    eprintln!("ladattu {} ({} kohdetta)", f.display(), d["features"].as_array().unwrap().len());
}

/// S3-listauksen <tagi>-arvot ListObjectsV2-vastauksesta. Listaus on lyhyt, alle 1000 avainta, joten sivutusta ei tarvita, IsTruncated tarkistetaan.
fn s3_lista(prefix: &str, tagi: &str, minne: &str) -> Vec<String> {
    let url = format!("{DIGITRAFFIC_S3}?list-type=2&delimiter=/&prefix={prefix}");
    let x = String::from_utf8(get(&url, minne)).unwrap();
    if x.contains("<IsTruncated>true</IsTruncated>") { eprintln!("S3-listaus katkesi: {url}"); std::process::exit(1); }
    x.split(&format!("<{tagi}>")).skip(1).filter_map(|o| o.split_once(&format!("</{tagi}>")).map(|(a, _)| a.to_string())).collect()
}

/// Digiroad-julkaisulistan tiedostonimi lähdekansiossa, tieverkko-lahteet/digiroad-julkaisulista.txt.
const JULKAISULISTA: &str = "digiroad-julkaisulista.txt";

/// Julkaisulistan tekstimuoto: rivi julkaisu: ja kullekin paketille rivi paketti:.
fn julkaisulista_teksti(julkaisu: &str, paketit: &[String]) -> String {
    let mut s = format!("julkaisu: {julkaisu}\n");
    for p in paketit { s.push_str(&format!("paketti: {p}\n")); }
    s
}

fn julkaisulista_lue(teksti: &str) -> (String, Vec<String>) {
    let julkaisu = teksti.lines().find_map(|r| r.strip_prefix("julkaisu: ")).unwrap_or("").to_string();
    let paketit = teksti.lines().filter_map(|r| r.strip_prefix("paketti: ")).map(str::to_string).collect();
    (julkaisu, paketit)
}

/// Uusin Digiroad-julkaisu: suurin kansio digiroad/VVVV_NN/, ja sen Maakuntajako_digiroad_R-pakettien nimet ilman .zip-päätettä.
/// Ensin luetaan tieverkko-lahteet/digiroad-julkaisulista.txt. Jos sitä ei ole, listaus haetaan S3:sta (vaatii luvan),
/// ja tulos kirjoitetaan tiedostoon .lahde-tiedostoineen.
pub fn digiroad_uusin(tv: &Path) -> (String, Vec<String>) {
    let f = tv.join(JULKAISULISTA);
    if f.is_file() {
        let (julkaisu, paketit) = julkaisulista_lue(&std::fs::read_to_string(&f).unwrap());
        if julkaisu.is_empty() || paketit.is_empty() { eprintln!("julkaisulista on tyhjä tai rikki: {}", f.display()); std::process::exit(1) }
        return (julkaisu, paketit);
    }
    let minne = f.display().to_string();
    let julkaisut: Vec<String> = s3_lista("digiroad/", "Prefix", &minne).into_iter().filter(|p| p != "digiroad/").collect();
    let Some(uusin) = julkaisut.into_iter().max() else { eprintln!("Digiroad-julkaisuja ei löytynyt: {DIGITRAFFIC_S3}"); std::process::exit(1) };
    let kansio = format!("{uusin}Maakuntajako_digiroad_R/");
    let paketit: Vec<String> = s3_lista(&kansio, "Key", &minne).iter()
        .filter_map(|k| k.strip_prefix(&kansio).and_then(|n| n.strip_suffix(".zip")).map(str::to_string)).collect();
    if paketit.is_empty() { eprintln!("julkaisussa ei paketteja: {DIGITRAFFIC_S3}{kansio}"); std::process::exit(1); }
    let julkaisu = format!("{DIGITRAFFIC_S3}{kansio}");
    std::fs::create_dir_all(tv).unwrap();
    std::fs::write(&f, julkaisulista_teksti(&julkaisu, &paketit)).unwrap();
    std::fs::write(format!("{}.lahde", f.display()), lahde_rivit(DIGITRAFFIC_S3, &paiva(), &sha256_tiedosto(&f))).unwrap();
    (julkaisu, paketit)
}

/// Paketit, joiden kansio digiroad/<paketti>/ puuttuu lähdekansiosta. Vain ne tarvitsevat verkkoa.
pub fn puuttuvat(tv: &Path, paketit: &[String]) -> Vec<String> {
    paketit.iter().filter(|p| !tv.join("digiroad").join(p).is_dir()).cloned().collect()
}

/// .lahde-tiedoston rivit url:, haettu: ja sha256:.
pub fn lahde_rivit(url: &str, haettu: &str, sha: &str) -> String { format!("url: {url}\nhaettu: {haettu}\nsha256: {sha}\n") }

/// Tämä päivä muodossa VVVV-KK-PP UTC:nä.
fn paiva() -> String {
    let (y, m, d, _) = crate::lahteet::pvm(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

fn md5_tiedosto(f: &Path) -> String {
    use md5::{Digest, Md5};
    let mut h = Md5::new();
    std::io::copy(&mut std::fs::File::open(f).unwrap(), &mut h).unwrap();
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Rakennettavien alueiden Digiroad-maakuntapaketit. Postinumeroalueen GeoJSON-ominaisuudet kunta ja vuosi kertovat kunnan ja
/// luokitusvuoden. Tilastokeskuksen luokitusavain kunta_1_<vuosi>0101#maakunta_1_<vuosi>0101 antaa kunnan maakunnan ja
/// luokitus maakunta_1_<vuosi>0101 sen nimen. Paketin nimi on maakunnan nimi suuraakkosin ilman ääkkösiä, esimerkiksi
/// Päijät-Häme on PAIJAT-HAME, verrattu julkaisun 2026_02 kaikkiin 19 pakettiin 8.12.2026.
/// Tunnettu raja: alueen tie, joka jatkuu naapurimaakuntaan, saa Digiroad-tiedot vain oman maakunnan paketista.
pub fn maakuntapaketit(alueet: &[std::path::PathBuf]) -> Vec<String> {
    let mut kunnat: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> = Default::default();
    for f in alueet {
        let gj: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
        let pr = if gj.get("properties").is_some() { &gj["properties"] } else { &gj["features"][0]["properties"] };
        let (Some(k), Some(v)) = (pr["kunta"].as_str(), pr["vuosi"].as_i64()) else { eprintln!("alueelta puuttuu kunta tai vuosi: {}", f.display()); std::process::exit(1) };
        kunnat.entry(v.to_string()).or_default().insert(k.to_string());
    }
    let mut out = std::collections::BTreeSet::new();
    for (v, ks) in kunnat {
        let api = "https://data.stat.fi/api/classifications/v2";
        let minne = "ei tallenneta, vain paketin nimi päätellään";
        let avain: serde_json::Value = serde_json::from_slice(&get(&format!("{api}/correspondenceTables/kunta_1_{v}0101%23maakunta_1_{v}0101/maps?content=data&meta=min&lang=fi&format=json"), minne)).unwrap();
        let nimet: serde_json::Value = serde_json::from_slice(&get(&format!("{api}/classifications/maakunta_1_{v}0101/classificationItems?content=data&meta=min&lang=fi&format=json"), minne)).unwrap();
        let koodi = |s: &serde_json::Value| s.as_str().and_then(|x| x.rsplit('/').next()).unwrap_or("").to_string();
        for k in ks {
            let Some(m) = avain.as_array().unwrap().iter().find(|r| koodi(&r["sourceLocalId"]) == k).map(|r| koodi(&r["targetLocalId"])) else { eprintln!("kunnalle {k} ei maakuntaa vuonna {v}"); std::process::exit(1) };
            let nimi = nimet.as_array().unwrap().iter().find(|i| i["code"].as_str() == Some(m.as_str())).and_then(|i| i["classificationItemNames"][0]["name"].as_str()).unwrap();
            out.insert(nimi.to_uppercase().replace('Ä', "A").replace('Ö', "O").replace('Å', "A"));
        }
    }
    out.into_iter().collect()
}

/// DIGIROAD_PAKETIT, jos annettu, muuten tarve.
pub fn paketit(tarve: &[String]) -> Vec<String> {
    match std::env::var("DIGIROAD_PAKETIT") {
        Ok(v) => v.split(',').map(str::trim).filter(|p| !p.is_empty()).map(str::to_string).collect(),
        Err(_) => tarve.to_vec(),
    }
}

pub fn hae(lahde: &Path, paketit: &[String]) {
    let pbf = lahde.join("geofabrik").join("finland-latest.osm.pbf");
    let md5 = lahde.join("geofabrik").join("finland-latest.osm.pbf.md5");
    if !pbf.is_file() || std::fs::metadata(&pbf).unwrap().len() == 0 { lataa(GEOFABRIK, &pbf); lataa(&format!("{GEOFABRIK}.md5"), &md5); }
    if !md5.is_file() { eprintln!("tarkistussumma puuttuu: {}", md5.display()); std::process::exit(1); }
    let odotettu = std::fs::read_to_string(&md5).unwrap().split_whitespace().next().unwrap_or("").to_string();
    if md5_tiedosto(&pbf) != odotettu { eprintln!("md5-virhe: {}", pbf.display()); std::process::exit(1); }
    let tv = lahde.join("tieverkko-lahteet");
    // Ilman paketteja haetaan ote ja WFS-lähteet, ja Digiroad ohitetaan. Näin toimii alikomento hae ilman muuttujaa DIGIROAD_PAKETIT.
    if paketit.is_empty() { eprintln!("Digiroad-paketteja ei annettu, Digiroad ohitetaan"); }
    // Paketit, jotka ovat jo lähdekansiossa, käytetään sellaisenaan. Julkaisulista luetaan vain, kun jotakin puuttuu.
    let puuttuva = puuttuvat(&tv, paketit);
    if !puuttuva.is_empty() {
        let (julkaisu, kaikki) = digiroad_uusin(&tv);
        eprintln!("Digiroad-julkaisu {julkaisu}, paketteja {}", kaikki.len());
        for p in &puuttuva {
            if !kaikki.contains(p) { eprintln!("pakettia {p} ei ole julkaisussa {julkaisu}"); std::process::exit(1) }
        }
        for p in &puuttuva {
            let zip = tv.join(format!("{p}.zip"));
            let url = format!("{julkaisu}{p}.zip");
            lataa(&url, &zip);
            let tiiviste = sha256_tiedosto(&zip);
            pura(&zip, &tv, p);
            let d = tv.join("digiroad").join(p);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join(format!("{p}.zip.sha256")), format!("{tiiviste}  {p}.zip\n")).unwrap();
            std::fs::write(d.join(format!("{p}.zip.url")), format!("{url}\n")).unwrap();
            std::fs::remove_file(&zip).unwrap();
        }
    }
    for (url, nimi) in [(TAAJAMA, "taajama.json"), (HKI, "helsinki-kevytliikenne.json")] {
        let f = tv.join(nimi);
        if !f.is_file() { hae_wfs(url, &f); }
    }
    let f = tv.join("helsinki-ajorata.json");
    if !f.is_file() {
        hae_wfs(HKI_AJORATA, &f);
        std::fs::write(f.with_extension("json.lahde"), lahde_rivit(HKI_AJORATA, &paiva(), &sha256_tiedosto(&f))).unwrap();
    }
    if let Ok(v) = std::env::var("MML_BBOX") { mml(&tv, &v); }
}

/// Rakennuksen odottamat lähdetiedostot, jotka puuttuvat kansiosta lahde. Rakennus ei lataa mitään, vaan pysähtyy, jos lista ei ole tyhjä.
/// Syy: väärä lähdekansio sai rakennuksen 13.12.2026 lataamaan koko Suomen otteen ja rakentamaan siitä, ja muisti loppui.
pub fn puuttuvat_lahteet(lahde: &Path, paketit: &[String]) -> Vec<String> {
    let tv = lahde.join("tieverkko-lahteet");
    let mut f = vec![lahde.join("geofabrik").join("finland-latest.osm.pbf"), lahde.join("geofabrik").join("finland-latest.osm.pbf.md5")];
    for n in ["taajama.json", "helsinki-kevytliikenne.json", "helsinki-ajorata.json"] { f.push(tv.join(n)); }
    if let Ok(v) = std::env::var("MML_BBOX") {
        if let Some((nimi, _)) = v.split_once(':') { f.push(tv.join("mml").join(format!("{}-tieviiva.json", ilman_aakkosia(nimi)))); }
    }
    let mut puuttuu: Vec<String> = f.iter().filter(|x| !x.is_file() || std::fs::metadata(x).map_or(true, |m| m.len() == 0)).map(|x| x.display().to_string()).collect();
    puuttuu.extend(puuttuvat(&tv, paketit).iter().map(|p| tv.join("digiroad").join(p).display().to_string()));
    puuttuu
}

/// Pysähtyy virheeseen, jos odotettua lähdedataa ei löydy, ja tarkistaa otteen md5:n. Ei verkkoyhteyttä.
pub fn vaadi_lahteet(lahde: &Path, paketit: &[String]) {
    let p = puuttuvat_lahteet(lahde, paketit);
    if !p.is_empty() {
        eprintln!("Odotettua lähdedataa ei löydy lähdekansiosta {}:", lahde.display());
        for x in &p { eprintln!("  puuttuu {x}"); }
        eprintln!("Tarkista, että LAHDEKANSIO on lähteiden juuri, jossa ovat geofabrik/ ja tieverkko-lahteet/. Puuttuvat lähteet haetaan erikseen alikomennolla hae.");
        std::process::exit(1);
    }
    let pbf = lahde.join("geofabrik").join("finland-latest.osm.pbf");
    let odotettu = std::fs::read_to_string(pbf.with_extension("pbf.md5")).unwrap().split_whitespace().next().unwrap_or("").to_string();
    let laskettu = md5_tiedosto(&pbf);
    if laskettu != odotettu { eprintln!("md5-virhe: {}, odotettu {odotettu}, laskettu {laskettu}", pbf.display()); std::process::exit(1); }
}

/// Purkaa paketista rakennuksen tietolajit: <alue>/DR_X.* kansioon digiroad/<paketti>/<alue>/ tai liikennemerkit/<paketti>/<alue>/.
fn pura(zip: &Path, tv: &Path, paketti: &str) {
    let mut a = zip::ZipArchive::new(std::fs::File::open(zip).unwrap()).unwrap();
    for i in 0..a.len() {
        let mut e = a.by_index(i).unwrap();
        let nimi = e.name().to_string();
        let Some((alue, tiedosto)) = nimi.rsplit_once('/') else { continue };
        let laji = tiedosto.split('.').next().unwrap_or("");
        let kansio = match laji { "DR_LINKKI" | "DR_LEVEYS" | "DR_NOPEUSRAJOITUS" => "digiroad", "DR_LIIKENNEMERKIT" => "liikennemerkit", _ => continue };
        let f = tv.join(kansio).join(paketti).join(alue).join(tiedosto);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::io::copy(&mut e, &mut std::fs::File::create(&f).unwrap()).unwrap();
    }
    eprintln!("purettu {paketti}");
}

fn mml(tv: &Path, v: &str) {
    let (nimi, bbox) = v.split_once(':').expect("MML_BBOX nimi:lon_min,lat_min,lon_max,lat_max");
    let f = tv.join("mml").join(format!("{}-tieviiva.json", ilman_aakkosia(nimi)));
    if f.is_file() { return; }
    // Lupa ennen API-avaimen lukemista avainnipusta.
    vaadi_lupa(MML, &f.display().to_string());
    let out = std::process::Command::new("security").args(["find-generic-password", "-s", "mml-api-key", "-w"]).output().unwrap();
    let key = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let mut feats: Vec<serde_json::Value> = vec![];
    for kl in [12313, 12316] {
        let mut url = Some(format!("{MML}?f=json&limit=10000&bbox={bbox}&kohdeluokka={kl}&api-key={key}"));
        while let Some(u) = url {
            let d: serde_json::Value = serde_json::from_slice(&get(&u, &f.display().to_string())).unwrap();
            feats.extend(d["features"].as_array().unwrap().iter().cloned());
            url = d["links"].as_array().and_then(|l| l.iter().find(|l| l["rel"] == "next")).and_then(|l| l["href"].as_str())
                .map(|h| if h.contains("api-key=") { h.to_string() } else { format!("{h}&api-key={key}") });
        }
        eprintln!("MML tieviiva {kl} {}", feats.iter().filter(|f| f["properties"]["kohdeluokka"] == kl).count());
    }
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, serde_json::json!({"type": "FeatureCollection", "features": feats}).to_string()).unwrap();
}

pub const PAAVO: &str = "https://geo.stat.fi/geoserver/postialue/wfs?service=WFS&version=2.0.0&request=GetFeature&typeNames=postialue:pno_2026&outputFormat=application/json&srsName=EPSG:4326";
const PNO_KENTAT: [&str; 7] = ["posti_alue", "nimi", "namn", "kunta", "kuntanro", "pinta_ala", "vuosi"];
pub const KUNNAT: &str = "https://geo.stat.fi/geoserver/tilastointialueet/wfs?service=WFS&version=2.0.0&request=GetFeature&typeNames=tilastointialueet:kunta1000k_2026&outputFormat=application/json&srsName=EPSG:4326";
/// Kentät sessiorepon lahteet/rajat/kunnat-tiedostoista, luettu 8.12.2026. Lähteen id ja name jäävät pois.
const KUNTA_KENTAT: [&str; 4] = ["kunta", "nimi", "namn", "vuosi"];

/// Tiedostonimiin ei ä/ö/å: ä ja å tulevat a:ksi, ö o:ksi (tietomalli.md, Lähdeaineistojen sijainti).
pub fn ilman_aakkosia(s: &str) -> String {
    s.chars().map(|c| match c { 'ä' | 'å' => 'a', 'Ä' | 'Å' => 'A', 'ö' => 'o', 'Ö' => 'O', c => c }).collect()
}

/// Tiedostonimi <postinumero>-<nimi>.geojson: " - " ja välilyönnit viivoiksi, peräkkäiset viivat yhdeksi, ei ä/ö/å.
pub fn pno_tiedostonimi(posti_alue: &str, nimi: &str) -> String {
    let n = ilman_aakkosia(nimi).replace(" - ", "-").replace(' ', "-");
    let mut s = String::new();
    for c in n.chars() { if !(c == '-' && s.ends_with('-')) { s.push(c); } }
    format!("{posti_alue}-{}.geojson", s.trim_matches('-'))
}

fn pyorista(x: f64) -> f64 { (x * 1e8).round() / 1e8 }

/// Ulkokehä vastapäivään ja reiät myötäpäivään, RFC 7946, koordinaatit kahdeksaan desimaaliin.
fn korjaa_monikulmio(m: &mut serde_json::Value) {
    for (i, kehä) in m.as_array_mut().unwrap().iter_mut().enumerate() {
        let mut k: Vec<[f64; 2]> = kehä.as_array().unwrap().iter()
            .map(|p| [pyorista(p[0].as_f64().unwrap()), pyorista(p[1].as_f64().unwrap())]).collect();
        let ala: f64 = k.windows(2).map(|w| w[0][0] * w[1][1] - w[1][0] * w[0][1]).sum();
        if (i == 0) != (ala > 0.0) { k.reverse(); }
        *kehä = serde_json::json!(k);
    }
}

/// Hakee kaikki Suomen postinumeroalueet Tilastokeskuksen Paavo-aineistosta, CC BY 4.0, kansioon KANSIO omiksi tiedostoikseen
/// ja poistaa tiedostot, joiden aluetta ei ole enää lähteessä.
pub fn postinumerot(kansio: &Path) { alueet_kansioon(PAAVO, &PNO_KENTAT, "posti_alue", kansio) }

/// Hakee kaikki Suomen kunnat Tilastokeskuksen kuntarajoista 1:1 000 000, CC BY 4.0, kuten postinumerot,
/// tiedostonimellä <kuntanumero>-<nimi>.geojson.
pub fn kunnat(kansio: &Path) { alueet_kansioon(KUNNAT, &KUNTA_KENTAT, "kunta", kansio) }

fn alueet_kansioon(url: &str, kentat: &[&str], tunnus: &str, kansio: &Path) {
    // Jos kansiossa on jo aluetiedostoja, ne käytetään eikä verkkoon oteta yhteyttä.
    let paikalliset = std::fs::read_dir(kansio).map(|rd| rd.filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().ends_with(".geojson")).count()).unwrap_or(0);
    if paikalliset > 0 { eprintln!("{paikalliset} aluetta löytyi kansiosta {}, ei haeta verkosta", kansio.display()); return; }
    let d: serde_json::Value = serde_json::from_slice(&get(url, &format!("{}/*.geojson", kansio.display()))).unwrap();
    std::fs::create_dir_all(kansio).unwrap();
    let mut kirjoitetut = std::collections::HashSet::new();
    for f in d["features"].as_array().unwrap() {
        let mut g = f["geometry"].clone();
        match g["type"].as_str() {
            Some("Polygon") => korjaa_monikulmio(&mut g["coordinates"]),
            Some("MultiPolygon") => for m in g["coordinates"].as_array_mut().unwrap() { korjaa_monikulmio(m) },
            t => { eprintln!("tuntematon geometria {t:?}"); std::process::exit(1) }
        }
        let p = &f["properties"];
        let mut props = serde_json::Map::new();
        for k in kentat { props.insert((*k).into(), p[*k].clone()); }
        let nimi = pno_tiedostonimi(p[tunnus].as_str().unwrap(), p["nimi"].as_str().unwrap());
        let mut feat = serde_json::Map::new();
        feat.insert("type".into(), "Feature".into());
        feat.insert("properties".into(), props.into());
        feat.insert("geometry".into(), g);
        let mut fc = serde_json::Map::new();
        fc.insert("type".into(), "FeatureCollection".into());
        fc.insert("features".into(), serde_json::json!([feat]));
        std::fs::write(kansio.join(&nimi), serde_json::to_string_pretty(&fc).unwrap() + "\n").unwrap();
        kirjoitetut.insert(nimi);
    }
    let mut poistetut = vec![];
    for e in std::fs::read_dir(kansio).unwrap() {
        let n = e.unwrap().file_name().to_string_lossy().to_string();
        if n.ends_with(".geojson") && !kirjoitetut.contains(&n) { std::fs::remove_file(kansio.join(&n)).unwrap(); poistetut.push(n); }
    }
    eprintln!("alueita {}, poistettu {}", kirjoitetut.len(), poistetut.len());
    for n in poistetut { eprintln!("poistettu {n}"); }
}

#[cfg(test)]
mod testit {
    use super::*;
    #[test]
    fn tiedostonimi_kuten_sessiorepossa() {
        assert_eq!(pno_tiedostonimi("00100", "Helsinki keskusta - Etu-Töölö"), "00100-Helsinki-keskusta-Etu-Toolo.geojson");
    }
    #[test]
    fn tiedostonimessa_ei_aakkosia() {
        assert_eq!(pno_tiedostonimi("00220", "Jätkäsaari"), "00220-Jatkasaari.geojson");
        assert_eq!(pno_tiedostonimi("00930", "Östersundom Åbo Ärtti"), "00930-Ostersundom-Abo-Artti.geojson");
        assert_eq!(ilman_aakkosia("äöåÄÖÅ"), "aoaAOA");
    }
    #[test]
    fn lahde_rivit_url_haettu_sha() {
        assert_eq!(lahde_rivit("u", "2026-12-09", "ab"), "url: u\nhaettu: 2026-12-09\nsha256: ab\n");
        assert_eq!(paiva().len(), 10);
    }
    #[test]
    fn ilman_lupaa_ei_verkkoa() {
        let s = lupa("https://esim.pl/x", "kohde.txt").unwrap_err();
        assert!(s.contains("Ladataan: https://esim.pl/x") && s.contains("Tallennetaan: kohde.txt") && s.contains("Arvioitu koko: tuntematon"));
    }
    #[test]
    fn julkaisulista_kierros() {
        let t = julkaisulista_teksti("https://x/2026_02/M/", &["UUSIMAA".to_string(), "PAIJAT-HAME".to_string()]);
        assert_eq!(julkaisulista_lue(&t), ("https://x/2026_02/M/".to_string(), vec!["UUSIMAA".to_string(), "PAIJAT-HAME".to_string()]));
    }
    #[test]
    fn paikalliset_paketit_ilman_verkkoa() {
        let tv = std::env::temp_dir().join(format!("tieverkko-t6-{}", std::process::id()));
        std::fs::create_dir_all(tv.join("digiroad").join("UUSIMAA")).unwrap();
        let p = vec!["UUSIMAA".to_string(), "PAIJAT-HAME".to_string()];
        assert_eq!(puuttuvat(&tv, &p), vec!["PAIJAT-HAME".to_string()]);
        std::fs::remove_dir_all(&tv).unwrap();
    }
    #[test]
    fn rakennus_vaatii_lahteet_eika_lataa() {
        let l = std::env::temp_dir().join(format!("tieverkko-lv-{}", std::process::id()));
        let tv = l.join("tieverkko-lahteet");
        std::fs::create_dir_all(tv.join("digiroad").join("UUSIMAA")).unwrap();
        let p = vec!["UUSIMAA".to_string()];
        // Väärä juuri, kuten 13.12.2026: tieverkko-lahteet annettu juureksi.
        assert!(puuttuvat_lahteet(&tv, &p).iter().any(|x| x.ends_with("finland-latest.osm.pbf")));
        std::fs::create_dir_all(l.join("geofabrik")).unwrap();
        for f in [l.join("geofabrik/finland-latest.osm.pbf"), l.join("geofabrik/finland-latest.osm.pbf.md5"), tv.join("taajama.json"), tv.join("helsinki-kevytliikenne.json"), tv.join("helsinki-ajorata.json")] {
            std::fs::write(f, "x").unwrap();
        }
        assert_eq!(puuttuvat_lahteet(&l, &p), Vec::<String>::new());
        assert_eq!(puuttuvat_lahteet(&l, &["PAIJAT-HAME".to_string()]).len(), 1);
        std::fs::remove_dir_all(&l).unwrap();
    }
    #[test]
    fn ulkokeha_vastapaivaan() {
        let mut m = serde_json::json!([[[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [0.0, 0.0]]]);
        korjaa_monikulmio(&mut m);
        assert_eq!(m, serde_json::json!([[[0.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.0, 0.0]]]));
    }
}
