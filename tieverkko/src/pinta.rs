//! Kehitysnäkymän sivutiedosto: OSM-teiden pinta verkon kävelyrivien väritystä varten, F8 ja F11.
//! Pintatieto ei kuulu tieverkon tuotantoformaattiin, joten se kirjoitetaan erilliseen JSON-tiedostoon
//! <alue>-pinta.json, map 'start_node>end_node' -> [[alkupisteindeksi, loppupisteindeksi, taso], ...], jonka kehitys-verkko.html lukee. Ajo: tieverkko pinta
//! LAHDEKANSIO ALUE.db ULOS.json, jossa LAHDEKANSIO sisältää tiedoston geofabrik/finland-latest.osm.pbf.
//! Ei verkkolatauksia eikä rajausta: lähde on jo valmiiksi rajattu.
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

/// Pintaluokka OSM-tageista. Pururata ensin, koska sen pinta voi puuttua ja nimi kertoo sen.
/// Sitten surface-luokka, ja ilman tunnettua surfacea penger (embankment=yes).
pub fn luokka(surface: Option<&str>, embankment: Option<&str>, name: Option<&str>) -> &'static str {
    let s = surface.unwrap_or("");
    if matches!(s, "woodchips" | "bark") || name.is_some_and(|n| n.to_lowercase().contains("pururata")) { return "pururata"; }
    if matches!(s, "asphalt" | "paved" | "concrete" | "paving_stones") { return "asfaltti"; }
    if matches!(s, "gravel" | "fine_gravel" | "compacted" | "unpaved" | "dirt" | "ground" | "sand") { return "hiekka"; }
    if embankment == Some("yes") { return "penger"; }
    "tuntematon"
}

/// Katselimen piirtotaso käyttäjän 9.12.2026 hyväksymän taulukon mukaan, ensimmäinen osuva: pururata; track ajopolkuna;
/// path päällystettynä, pyöräily sallittuna (bicycle=designated tai yes) tai polkuna; muut päällystettyinä asfalttina,
/// päällystämättöminä sorana ja ilman pintaa tuntemattomana. Penger (embankment=yes ilman tunnettua pintaa) piirretään
/// polkuna käyttäjän 9.12.2026 tarkennuksen mukaan.
pub fn taso(highway: &str, pinta: &str, bicycle: Option<&str>) -> &'static str {
    if pinta == "pururata" { return "pururata"; }
    if pinta == "penger" && !matches!(highway, "track" | "path") { return "polku"; }
    if highway == "track" { return "ajopolku"; }
    if highway == "path" {
        if pinta == "asfaltti" { return "polku-paallystetty"; }
        if matches!(bicycle, Some("designated" | "yes")) { return "polku-pyora"; }
        return "polku";
    }
    match pinta { "asfaltti" => "asfaltti", "hiekka" => "sora", _ => "tuntematon" }
}

fn q(s: &str) -> String { format!("'{}'", s.replace('\'', "''")) }

/// Ruudukon solun koko 1e-7 asteen yksiköissä naapurisolmun hakuun.
const SOLU: i32 = 200;
/// Suurin etäisyys rivin pisteestä OSM-solmuun 1e-7 asteen leveysyksiköissä, noin 5 m. Suunnattujen rivien geometria
/// on siirretty sivuun OSM-solmuista (mitattu 00430: noin 2 m), joten piste ei osu solmuun täsmälleen.
const SALLITTU: f64 = 450.0;

/// OSM-solmut ruudukossa: solu -> [(x, y, solmu)].
pub type Ruudukko = HashMap<(i32, i32), Vec<(i32, i32, i64)>>;

/// Lähin OSM-solmu enintään SALLITTU päässä pisteestä.
fn lahin(r: &Ruudukko, p: (i32, i32)) -> Option<i64> {
    let k = (p.1 as f64 / 1e7).to_radians().cos();
    let (cx, cy) = (p.0.div_euclid(SOLU), p.1.div_euclid(SOLU));
    let mut paras: Option<(f64, i64)> = None;
    for dx in -2..=2 { for dy in -1..=1 {
        for &(x, y, id) in r.get(&(cx + dx, cy + dy)).map_or(&[][..], |v| v) {
            let d = (((x - p.0) as f64 * k).powi(2) + ((y - p.1) as f64).powi(2)).sqrt();
            if d <= SALLITTU && paras.is_none_or(|(e, _)| d < e) { paras = Some((d, id)); }
        }
    } }
    paras.map(|(_, id)| id)
}

/// Kaari 'pienempi solmu, suurempi solmu' -> [(tien indeksi, taso)] kaikille teille, joihin kaari kuuluu.
pub type Kaaret = HashMap<(i64, i64), Vec<(u32, &'static str)>>;

/// Rivin osat sen OSM-teiden kaarista: kukin rivin piste liitetään lähimpään OSM-solmuun, ja kullekin peräkkäiselle
/// solmuparille, joka on jonkin tien kaari, sen tien taso. Kun kaari kuuluu useaan tiehen, valitaan tie, jonka kaaria
/// rivillä on eniten, eli tie jota rivin pisteet seuraavat; tasapelissä pienin tien indeksi. Tunnistamaton kaari saa
/// edellisen tunnistetun kaaren tason, rivin alussa seuraavan. Peräkkäiset samantasoiset kaaret yhdistetään osaksi
/// [alkupisteindeksi, loppupisteindeksi, taso]. Ilman yhtään tunnistettua kaarta koko rivi on yksi tuntematon osa.
pub fn rivin_osat(pisteet: &[(i32, i32)], solmut: &Ruudukko, kaari: &Kaaret) -> Vec<(usize, usize, &'static str)> {
    let n = pisteet.len();
    if n < 2 { return vec![]; }
    let ids: Vec<Option<i64>> = pisteet.iter().map(|&p| lahin(solmut, p)).collect();
    let ehdokkaat: Vec<&[(u32, &'static str)]> = ids.windows(2).map(|i| match (i[0], i[1]) {
        (Some(a), Some(b)) if a != b => kaari.get(&(a.min(b), a.max(b))).map_or(&[][..], |v| &v[..]),
        _ => &[][..],
    }).collect();
    let mut tiet: HashMap<u32, usize> = HashMap::new();
    for e in &ehdokkaat { for &(w, _) in e.iter() { *tiet.entry(w).or_default() += 1; } }
    let tasot: Vec<Option<&'static str>> = ehdokkaat.iter().map(|e| {
        e.iter().max_by(|x, y| tiet[&x.0].cmp(&tiet[&y.0]).then(y.0.cmp(&x.0))).map(|&(_, t)| t)
    }).collect();
    let Some(ensimmainen) = tasot.iter().flatten().next().copied() else { return vec![(0, n - 1, "tuntematon")] };
    let mut osat: Vec<(usize, usize, &'static str)> = Vec::new();
    let mut edellinen = ensimmainen;
    for (i, t) in tasot.iter().enumerate() {
        let t = t.unwrap_or(edellinen);
        edellinen = t;
        match osat.last_mut() { Some(o) if o.2 == t => o.1 = i + 1, _ => osat.push((i, i + 1, t)) }
    }
    osat
}

/// Helsingin kevytliikenneaineiston päällystemateriaali (materiaali-kenttä) pintaluokaksi luokka():n luokilla, tai None,
/// kun materiaali ei kerro päällystettä (Ei tiedossa, Niitty, Muu materiaali) tai sen luokka on epäselvä (Puu, Teräsritilä,
/// Maatiili). Sirotepintaus on sidottu päällyste ja luokitellaan asfaltiksi, käyttäjä 9.12.2026.
pub fn hki_luokka(materiaali: &str) -> Option<&'static str> {
    let surface = match materiaali {
        "Asfalttibetoni" | "Sirotepintaus" => "asphalt",
        "Betonikivi" | "Noppakivi" | "Graniittikivi" | "Nurmikivi" | "Luonnonkivilaatta" | "Betonilaatta" => "paving_stones",
        "Betoni - valettu" => "concrete",
        "Kivituhka" => "fine_gravel",
        "Sora" | "Murske" => "gravel",
        _ => return None,
    };
    Some(luokka(Some(surface), None, None))
}

/// Helsingin aineiston alue: pintataso, ulko- ja sisärenkaat metreinä (EPSG:3067) sekä ympäröivä suorakulmio.
pub struct Alue { pub taso: &'static str, pub renkaat: Vec<Vec<(f64, f64)>>, pub laatikko: (f64, f64, f64, f64) }

/// Suurin etäisyys rivin pisteestä alueeseen metreinä. Suunnattujen rivien geometria on siirretty sivuun tien keskilinjalta.
const HKI_SALLITTU: f64 = 3.0;

fn pisteen_etaisyys(p: (f64, f64), a: &Alue) -> f64 {
    let (x0, y0, x1, y1) = a.laatikko;
    if p.0 < x0 - HKI_SALLITTU || p.0 > x1 + HKI_SALLITTU || p.1 < y0 - HKI_SALLITTU || p.1 > y1 + HKI_SALLITTU { return f64::INFINITY; }
    let mut sisalla = false;
    let mut d = f64::INFINITY;
    for r in &a.renkaat { for e in r.windows(2) {
        let (u, v) = (e[0], e[1]);
        if (u.1 > p.1) != (v.1 > p.1) && p.0 < u.0 + (p.1 - u.1) / (v.1 - u.1) * (v.0 - u.0) { sisalla = !sisalla; }
        let (dx, dy) = (v.0 - u.0, v.1 - u.1);
        let l2 = dx * dx + dy * dy;
        let t = if l2 == 0.0 { 0.0 } else { (((p.0 - u.0) * dx + (p.1 - u.1) * dy) / l2).clamp(0.0, 1.0) };
        d = d.min(((p.0 - u.0 - t * dx).powi(2) + (p.1 - u.1 - t * dy).powi(2)).sqrt());
    } }
    if sisalla { 0.0 } else { d }
}

/// Murtoviivan (metreinä) pintataso Helsingin aineistosta: viiva näytteistetään noin 2 m välein, kunkin näytepisteen
/// luokka on alue, jonka sisällä tai enintään HKI_SALLITTU päässä se on (lähin alue), ja taso on luokka, jonka alueella on yli
/// puolet näytepisteistä. Tasapelissä luokan nimen aakkosjärjestyksen ensimmäinen.
pub fn hki_taso(viiva: &[(f64, f64)], alueet: &[Alue]) -> Option<&'static str> {
    let mut naytteet: Vec<(f64, f64)> = vec![];
    for e in viiva.windows(2) {
        let l = ((e[1].0 - e[0].0).powi(2) + (e[1].1 - e[0].1).powi(2)).sqrt();
        let n = (l / 2.0).ceil().max(1.0) as usize;
        for i in 0..n { let t = (i as f64 + 0.5) / n as f64; naytteet.push((e[0].0 + t * (e[1].0 - e[0].0), e[0].1 + t * (e[1].1 - e[0].1))); }
    }
    if naytteet.is_empty() { return None; }
    let mut maarat: BTreeMap<&'static str, usize> = BTreeMap::new();
    for &p in &naytteet {
        let mut paras: Option<(f64, &'static str)> = None;
        for a in alueet {
            let d = pisteen_etaisyys(p, a);
            if d <= HKI_SALLITTU && paras.is_none_or(|(e, _)| d < e) { paras = Some((d, a.taso)); }
        }
        if let Some((_, t)) = paras { *maarat.entry(t).or_default() += 1; }
    }
    let (t, m) = maarat.iter().max_by(|x, y| x.1.cmp(y.1).then(y.0.cmp(x.0))).map(|(t, m)| (*t, *m))?;
    if m * 2 > naytteet.len() { Some(t) } else { None }
}

/// Korvaa rivin tuntemattomat osat Helsingin aineiston tasolla, kun se löytyy, ja yhdistää peräkkäiset samantasoiset osat.
pub fn tayta_hki(osat: Vec<(usize, usize, &'static str)>, viiva: &[(f64, f64)], alueet: &[Alue]) -> Vec<(usize, usize, &'static str)> {
    let mut ulos: Vec<(usize, usize, &'static str)> = Vec::new();
    for (a, b, t) in osat {
        let t = if t == "tuntematon" { hki_taso(&viiva[a..=b], alueet).unwrap_or(t) } else { t };
        match ulos.last_mut() { Some(o) if o.2 == t => o.1 = b, _ => ulos.push((a, b, t)) }
    }
    ulos
}

/// Lukee Helsingin kevytliikenneaineiston (lahde/tieverkko-lahteet/helsinki-kevytliikenne.json, EPSG:3067) alueet, joiden
/// materiaali on tunnettu. Puuttuva tiedosto antaa tyhjän luettelon.
fn lue_hki(lahde: &Path) -> Vec<Alue> {
    let f = lahde.join("tieverkko-lahteet").join("helsinki-kevytliikenne.json");
    let Ok(b) = std::fs::read(&f) else { eprintln!("hki-kevytliikenne puuttuu: {}", f.display()); return vec![] };
    let j: serde_json::Value = serde_json::from_slice(&b).unwrap();
    let ring = |r: &serde_json::Value| -> Vec<(f64, f64)> { r.as_array().unwrap().iter().map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())).collect() };
    let mut alueet = vec![];
    for ft in j["features"].as_array().into_iter().flatten() {
        let Some(l) = ft["properties"]["materiaali"].as_str().and_then(hki_luokka) else { continue };
        let taso = if l == "asfaltti" { "asfaltti" } else { "sora" };
        let g = &ft["geometry"];
        let polyt: Vec<&serde_json::Value> = match g["type"].as_str() {
            Some("Polygon") => vec![&g["coordinates"]],
            Some("MultiPolygon") => g["coordinates"].as_array().unwrap().iter().collect(),
            _ => vec![],
        };
        for poly in polyt {
            let renkaat: Vec<Vec<(f64, f64)>> = poly.as_array().unwrap().iter().map(ring).collect();
            let Some(ulko) = renkaat.first() else { continue };
            let laatikko = ulko.iter().fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |l, p| (l.0.min(p.0), l.1.min(p.1), l.2.max(p.0), l.3.max(p.1)));
            alueet.push(Alue { taso, renkaat, laatikko });
        }
    }
    alueet
}

pub fn pinta(lahde: &Path, db: &Path, ulos: &Path) {
    let pbf = lahde.join("geofabrik").join("finland-latest.osm.pbf");
    if !pbf.is_file() { eprintln!("pbf puuttuu: {}", pbf.display()); std::process::exit(1); }
    let con = duckdb::Connection::open_in_memory().unwrap();
    con.execute_batch("INSTALL spatial; LOAD spatial").unwrap();
    let p = q(&pbf.to_string_lossy());
    let mut solmu: Ruudukko = HashMap::new();
    let mut st = con.prepare(&format!("SELECT id, round(lon * 1e7)::INTEGER, round(lat * 1e7)::INTEGER FROM ST_ReadOSM({p}) WHERE kind='node'")).unwrap();
    for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i32>(1)?, r.get::<_, i32>(2)?))).unwrap() {
        let (id, x, y) = r.unwrap();
        solmu.entry((x.div_euclid(SOLU), y.div_euclid(SOLU))).or_default().push((x, y, id));
    }
    let mut kaari: Kaaret = HashMap::new();
    // Solmun tiet ja tien taso: varalla, kun rivin pisteitä ei voi liittää OSM-solmuihin, koska risteyssovitus tai
    // tasoitus on siirtänyt niitä. Silloin taso on tien, jolla ovat rivin molemmat päätesolmut.
    let mut solmun_tiet: HashMap<i64, Vec<u32>> = HashMap::new();
    let mut tien_taso: HashMap<u32, &'static str> = HashMap::new();
    let mut st = con.prepare(&format!("SELECT refs, tags['highway'], tags['surface'], tags['embankment'], tags['name'], tags['bicycle']
      FROM ST_ReadOSM({p}) WHERE kind='way' AND tags['highway'] IS NOT NULL")).unwrap();
    let o = |r: &duckdb::Row, i| r.get::<_, Option<String>>(i);
    for (tie, r) in st.query_map([], |r| Ok((r.get::<_, duckdb::types::Value>(0)?, r.get::<_, String>(1)?, o(r, 2)?, o(r, 3)?, o(r, 4)?, o(r, 5)?))).unwrap().enumerate() {
        let (refs, h, s, e, nm, bi) = r.unwrap();
        let duckdb::types::Value::List(refs) = refs else { continue };
        let refs: Vec<i64> = refs.into_iter().filter_map(|v| if let duckdb::types::Value::BigInt(i) = v { Some(i) } else { None }).collect();
        let t = taso(&h, luokka(s.as_deref(), e.as_deref(), nm.as_deref()), bi.as_deref());
        tien_taso.insert(tie as u32, t);
        for &n in &refs { solmun_tiet.entry(n).or_default().push(tie as u32); }
        for w in refs.windows(2) { kaari.entry((w[0].min(w[1]), w[0].max(w[1]))).or_default().push((tie as u32, t)); }
    }
    let hki = lue_hki(lahde);
    let fwd = proj::Proj::new_known_crs("EPSG:4326", "EPSG:3067", None).unwrap();
    let sq = rusqlite::Connection::open(db).unwrap();
    let mut st = sq.prepare("SELECT start_node, end_node, geometry, tags FROM segment").unwrap();
    let mut kartta = serde_json::Map::new();
    let mut maarat: BTreeMap<&str, usize> = BTreeMap::new();
    let mut osiin = 0usize;
    for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, Vec<u8>>(2)?, r.get::<_, String>(3)?))).unwrap() {
        let (s, e, g, tags) = r.unwrap();
        let t: Vec<&str> = tags.split(',').collect();
        if !(t.contains(&"walk") || t.contains(&"bicycle")) || t.contains(&"car") { continue; }
        let pisteet: Vec<(i32, i32)> = g.chunks_exact(8)
            .map(|c| (i32::from_le_bytes(c[0..4].try_into().unwrap()), i32::from_le_bytes(c[4..8].try_into().unwrap()))).collect();
        let mut osat = rivin_osat(&pisteet, &solmu, &kaari);
        if osat.len() == 1 && osat[0].2 == "tuntematon" {
            let te = solmun_tiet.get(&e).cloned().unwrap_or_default();
            if let Some(w) = solmun_tiet.get(&s).and_then(|ts| ts.iter().find(|w| te.contains(w))) { osat[0].2 = tien_taso[w]; }
        }
        if !hki.is_empty() && osat.iter().any(|o| o.2 == "tuntematon") {
            let mut viiva: Vec<(f64, f64)> = pisteet.iter().map(|&(x, y)| (x as f64 / 1e7, y as f64 / 1e7)).collect();
            fwd.convert_array(&mut viiva).unwrap();
            osat = tayta_hki(osat, &viiva, &hki);
        }
        if osat.len() > 1 { osiin += 1; }
        for o in &osat { *maarat.entry(o.2).or_default() += 1; }
        kartta.insert(format!("{s}>{e}"), serde_json::json!(osat.iter().map(|o| serde_json::json!([o.0, o.1, o.2])).collect::<Vec<_>>()));
    }
    std::fs::write(ulos, serde_json::to_string(&kartta).unwrap()).unwrap();
    for (l, m) in &maarat { eprintln!("osia {l} {m}"); }
    eprintln!("yhteensä {} kävelyriviä, joista {osiin} jakautuu osiin, {}", kartta.len(), ulos.display());
}

#[cfg(test)]
mod tests {
    use super::{hki_luokka, hki_taso, luokka, rivin_osat, taso, tayta_hki, Alue, Kaaret, Ruudukko, SOLU};
    use std::collections::HashMap;
    fn ruudukko(p: &[(i32, i32, i64)]) -> Ruudukko {
        let mut solmut: Ruudukko = HashMap::new();
        for &(x, y, id) in p { solmut.entry((x / SOLU, y / SOLU)).or_default().push((x, y, id)); }
        solmut
    }
    #[test]
    fn rivin_osat_tasoittain() {
        let solmut = ruudukko(&[(0, 0, 1), (1000, 0, 2), (2000, 0, 3), (4000, 0, 4)]);
        let kaari: Kaaret = [((1, 2), vec![(0, "asfaltti")]), ((2, 3), vec![(0, "asfaltti")]), ((3, 4), vec![(1, "sora")])].into_iter().collect();
        assert_eq!(rivin_osat(&[(0, 0), (1000, 0), (2000, 0), (4000, 0)], &solmut, &kaari), vec![(0, 2, "asfaltti"), (2, 3, "sora")]);
        // Sivuun siirretty suunnattu rivi, noin 2 m solmuista.
        assert_eq!(rivin_osat(&[(4010, 17), (2010, 17)], &solmut, &kaari), vec![(0, 1, "sora")]);
        assert_eq!(rivin_osat(&[(0, 0), (0, 3000)], &solmut, &kaari), vec![(0, 1, "tuntematon")]);
        // Tunnistamaton välipiste saa edellisen osan tason.
        assert_eq!(rivin_osat(&[(0, 0), (1000, 0), (1500, 3000), (2000, 0)], &solmut, &kaari), vec![(0, 3, "asfaltti")]);
    }
    #[test]
    fn yhteinen_kaari_rivin_tien_mukaan() {
        // Kaari 2-3 kuuluu sekä soratiehen 0 että asfalttitiehen 1; rivi seuraa tietä 0, joten kaari on sora,
        // vaikka asfalttitie luettiin viimeisenä.
        let solmut = ruudukko(&[(0, 0, 1), (1000, 0, 2), (2000, 0, 3)]);
        let kaari: Kaaret = [((1, 2), vec![(0, "sora")]), ((2, 3), vec![(0, "sora"), (1, "asfaltti")])].into_iter().collect();
        assert_eq!(rivin_osat(&[(0, 0), (1000, 0), (2000, 0)], &solmut, &kaari), vec![(0, 2, "sora")]);
    }
    #[test]
    fn tasot() {
        assert_eq!(taso("footway", "asfaltti", None), "asfaltti");
        assert_eq!(taso("steps", "asfaltti", None), "asfaltti");
        assert_eq!(taso("cycleway", "hiekka", None), "sora");
        assert_eq!(taso("footway", "penger", None), "polku");
        assert_eq!(taso("path", "hiekka", None), "polku");
        assert_eq!(taso("path", "tuntematon", Some("no")), "polku");
        assert_eq!(taso("path", "hiekka", Some("designated")), "polku-pyora");
        assert_eq!(taso("path", "tuntematon", Some("yes")), "polku-pyora");
        assert_eq!(taso("path", "pururata", None), "pururata");
        assert_eq!(taso("track", "hiekka", None), "ajopolku");
        assert_eq!(taso("path", "asfaltti", Some("designated")), "polku-paallystetty");
        assert_eq!(taso("pedestrian", "tuntematon", None), "tuntematon");
    }
    fn alue(taso: &'static str, x0: f64, y0: f64, x1: f64, y1: f64) -> Alue {
        Alue { taso, renkaat: vec![vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)]], laatikko: (x0, y0, x1, y1) }
    }
    #[test]
    fn hki_materiaalit() {
        assert_eq!(hki_luokka("Asfalttibetoni"), Some("asfaltti"));
        assert_eq!(hki_luokka("Betonikivi"), Some("asfaltti"));
        assert_eq!(hki_luokka("Kivituhka"), Some("hiekka"));
        assert_eq!(hki_luokka("Sora"), Some("hiekka"));
        assert_eq!(hki_luokka("Ei tiedossa"), None);
        assert_eq!(hki_luokka("Niitty"), None);
    }
    #[test]
    fn hki_taso_alueesta() {
        let alueet = [alue("asfaltti", 0.0, 0.0, 100.0, 2.0), alue("sora", 100.0, 0.0, 200.0, 2.0)];
        // Alueen sisällä ja sivuun siirrettynä (2 m alueen ulkopuolella).
        assert_eq!(hki_taso(&[(10.0, 1.0), (90.0, 1.0)], &alueet), Some("asfaltti"));
        assert_eq!(hki_taso(&[(10.0, 4.0), (90.0, 4.0)], &alueet), Some("asfaltti"));
        assert_eq!(hki_taso(&[(110.0, 1.0), (190.0, 1.0)], &alueet), Some("sora"));
        // Yli puolet viivasta alueella: enemmistö ratkaisee.
        assert_eq!(hki_taso(&[(40.0, 1.0), (140.0, 1.0)], &alueet), Some("asfaltti"));
        // Kaukana alueista ei tasoa.
        assert_eq!(hki_taso(&[(10.0, 50.0), (90.0, 50.0)], &alueet), None);
    }
    #[test]
    fn hki_taytto_vain_tuntemattomille() {
        let alueet = [alue("asfaltti", 0.0, 0.0, 100.0, 2.0)];
        let viiva = [(0.0, 1.0), (50.0, 1.0), (100.0, 1.0)];
        assert_eq!(tayta_hki(vec![(0, 2, "tuntematon")], &viiva, &alueet), vec![(0, 2, "asfaltti")]);
        assert_eq!(tayta_hki(vec![(0, 1, "sora"), (1, 2, "tuntematon")], &viiva, &alueet), vec![(0, 1, "sora"), (1, 2, "asfaltti")]);
        assert_eq!(tayta_hki(vec![(0, 1, "asfaltti"), (1, 2, "tuntematon")], &viiva, &alueet), vec![(0, 2, "asfaltti")]);
        assert_eq!(tayta_hki(vec![(0, 2, "tuntematon")], &viiva, &[]), vec![(0, 2, "tuntematon")]);
    }
    #[test]
    fn pintaluokat() {
        assert_eq!(luokka(Some("asphalt"), None, None), "asfaltti");
        assert_eq!(luokka(Some("paving_stones"), Some("yes"), None), "asfaltti");
        assert_eq!(luokka(Some("fine_gravel"), None, None), "hiekka");
        assert_eq!(luokka(Some("ground"), None, None), "hiekka");
        assert_eq!(luokka(None, Some("yes"), None), "penger");
        assert_eq!(luokka(Some("woodchips"), None, None), "pururata");
        assert_eq!(luokka(Some("gravel"), None, Some("Paloheinän Pururata")), "pururata");
        assert_eq!(luokka(None, None, Some("Kuninkaantammentie")), "tuntematon");
    }
}
