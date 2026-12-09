//! Kehitysnäkymän sivutiedosto: OSM-teiden pinta verkon kävelyrivien väritystä varten, F8 ja F11.
//! Pintatieto ei kuulu tieverkon tuotantoformaattiin, joten se kirjoitetaan erilliseen JSON-tiedostoon
//! <alue>-pinta.json, map 'start_node>end_node' -> taso, jonka kehitys-verkko.html lukee. Ajo: tieverkko pinta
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

/// Rivin taso sen OSM-teiden kaarista: kukin rivin piste liitetään lähimpään OSM-solmuun, ja kullekin peräkkäiselle
/// solmuparille, joka on jonkin tien kaari, sen tien taso; pisin yhteispituus voittaa. Yhdistetyllä rivillä tämä on
/// pidemmän osan pinta. Ilman yhtään tunnistettua kaarta taso on tuntematon.
pub fn rivin_taso(pisteet: &[(i32, i32)], solmut: &Ruudukko, kaari: &HashMap<(i64, i64), &'static str>) -> &'static str {
    let mut pituus: BTreeMap<&'static str, f64> = BTreeMap::new();
    let ids: Vec<Option<i64>> = pisteet.iter().map(|&p| lahin(solmut, p)).collect();
    for (w, i) in pisteet.windows(2).zip(ids.windows(2)) {
        let (Some(a), Some(b)) = (i[0], i[1]) else { continue };
        let Some(&t) = kaari.get(&(a.min(b), a.max(b))) else { continue };
        let k = ((w[0].1 + w[1].1) as f64 / 2e7).to_radians().cos();
        let (dx, dy) = ((w[1].0 - w[0].0) as f64 * k, (w[1].1 - w[0].1) as f64);
        *pituus.entry(t).or_default() += (dx * dx + dy * dy).sqrt();
    }
    pituus.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).map_or("tuntematon", |(t, _)| t)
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
    let mut kaari: HashMap<(i64, i64), &'static str> = HashMap::new();
    let mut st = con.prepare(&format!("SELECT refs, tags['highway'], tags['surface'], tags['embankment'], tags['name'], tags['bicycle']
      FROM ST_ReadOSM({p}) WHERE kind='way' AND tags['highway'] IS NOT NULL")).unwrap();
    let o = |r: &duckdb::Row, i| r.get::<_, Option<String>>(i);
    for r in st.query_map([], |r| Ok((r.get::<_, duckdb::types::Value>(0)?, r.get::<_, String>(1)?, o(r, 2)?, o(r, 3)?, o(r, 4)?, o(r, 5)?))).unwrap() {
        let (refs, h, s, e, nm, bi) = r.unwrap();
        let duckdb::types::Value::List(refs) = refs else { continue };
        let refs: Vec<i64> = refs.into_iter().filter_map(|v| if let duckdb::types::Value::BigInt(i) = v { Some(i) } else { None }).collect();
        let t = taso(&h, luokka(s.as_deref(), e.as_deref(), nm.as_deref()), bi.as_deref());
        for w in refs.windows(2) { kaari.insert((w[0].min(w[1]), w[0].max(w[1])), t); }
    }
    let sq = rusqlite::Connection::open(db).unwrap();
    let mut st = sq.prepare("SELECT start_node, end_node, geometry, tags FROM segment").unwrap();
    let mut kartta = serde_json::Map::new();
    let mut maarat: BTreeMap<&str, usize> = BTreeMap::new();
    for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, Vec<u8>>(2)?, r.get::<_, String>(3)?))).unwrap() {
        let (s, e, g, tags) = r.unwrap();
        let t: Vec<&str> = tags.split(',').collect();
        if !t.contains(&"walk") || t.contains(&"car") { continue; }
        let pisteet: Vec<(i32, i32)> = g.chunks_exact(8)
            .map(|c| (i32::from_le_bytes(c[0..4].try_into().unwrap()), i32::from_le_bytes(c[4..8].try_into().unwrap()))).collect();
        let taso = rivin_taso(&pisteet, &solmu, &kaari);
        *maarat.entry(taso).or_default() += 1;
        kartta.insert(format!("{s}>{e}"), taso.into());
    }
    std::fs::write(ulos, serde_json::to_string(&kartta).unwrap()).unwrap();
    for (l, m) in &maarat { eprintln!("{l} {m}"); }
    eprintln!("yhteensä {} kävelyriviä, {}", maarat.values().sum::<usize>(), ulos.display());
}

#[cfg(test)]
mod tests {
    use super::{luokka, rivin_taso, taso, Ruudukko, SOLU};
    use std::collections::HashMap;
    #[test]
    fn rivin_taso_pidemman_osan_mukaan() {
        let mut solmut: Ruudukko = HashMap::new();
        for (x, y, id) in [(0, 0, 1), (1000, 0, 2), (4000, 0, 3)] { solmut.entry((x / SOLU, y / SOLU)).or_default().push((x, y, id)); }
        let kaari: HashMap<(i64, i64), &str> = [((1, 2), "sora"), ((2, 3), "asfaltti")].into_iter().collect();
        assert_eq!(rivin_taso(&[(0, 0), (1000, 0), (4000, 0)], &solmut, &kaari), "asfaltti");
        // Sivuun siirretty suunnattu rivi, noin 2 m solmuista.
        assert_eq!(rivin_taso(&[(1010, 17), (10, 17)], &solmut, &kaari), "sora");
        assert_eq!(rivin_taso(&[(0, 0), (0, 3000)], &solmut, &kaari), "tuntematon");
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
