//! Tien reunan äänestyskoe, käyttäjä 13.12.2026: "kokeillaan minkälainen äänestystulos tien reunoista saadaan kun
//! yhdistetään ne kaikki rustilla ja duckdb:llä". Äänestäjät käyttäjän valinnan mukaan: väreistä saatu asfalttialueen
//! leveys (rasteri-laser-pintaluokat), reunakivi korkeudesta (rasteri-laser-kaltevuus), Helsingin ajorata-alue, Digiroadin
//! leveys ja OSM width. Reuna on konfidenssilla painotettu mediaani, ja konfidenssi mitataan datasta (käyttäjä 13.12.2026).
//!
//! Konfidenssi tien ja puolen mukaan: kattavuus / (1 + MAD), jossa kattavuus on lähteen äänten osuus tien poikkileikkauksista
//! ja MAD on mediaani lähteen äänen poikkeamasta muiden lähteiden mediaaniin samassa poikkileikkauksessa.
//!
//! Oletukset ilman lähdettä, kirjattu huoliksi: poikkileikkausväli VALI_M, säde SADE_M. Reunakiven kiinteä kaltevuusraja, joka oli
//! koko rasterin kaltevuuden 98 %:n persentiili.
//!
//! Komento: tieverkko reunaaanestys KERROKSET RASTERIT ETULIITE ULOS.geojson. ULOS on ulkoreuna, ULOS-tiet.geojson tiekohtaiset viivat. KERROKSET sisältää EPSG:3067-tiedostot
//! viiva-osm-tie.geojson, polygoni-hki-ajorata-alue.geojson ja viiva-digiroad-leveys.geojson. RASTERIT sisältää
//! ETULIITE-luokat.bin/.hdr (uint8) ja ETULIITE-korkeus.bin/.hdr (float32, nodata -9999), samassa 0,25 m:n hilassa.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

const VALI_M: f64 = 2.0;
const SADE_M: f64 = 30.0;
/// Etäisyystoleranssi metreinä: viivan päätepiste lisätään poikkileikkaukseksi, jos säännöllisen välin viimeinen
/// poikkileikkaus on tätä kauempana siitä (ks. poikkileikkaukset).
const PISTE_TOL_M: f64 = 1e-6;
/// Digiroadin leveys on ARVO senttimetreinä, joten puolileveys metreinä on ARVO / 100 / 2 = ARVO / DR_ARVO_JAKAJA.
const DR_ARVO_JAKAJA: f64 = 200.0;

struct Rasteri<T> { w: usize, h: usize, x0: f64, y0: f64, p: f64, d: Vec<T> }

fn otsake(p: &Path) -> (usize, usize, f64, f64, f64) {
    let s = std::fs::read_to_string(p).unwrap();
    let luku = |k: &str| s.lines().find(|l| l.trim_start().starts_with(k)).and_then(|l| l.split('=').nth(1)).unwrap().trim().parse::<usize>().unwrap();
    let mi: Vec<f64> = s[s.find("map info").unwrap()..].split('{').nth(1).unwrap().split('}').next().unwrap()
        .split(',').skip(3).take(3).map(|x| x.trim().parse().unwrap()).collect();
    (luku("samples"), luku("lines"), mi[0], mi[1], mi[2])
}

impl<T: Copy> Rasteri<T> {
    fn kohta(&self, x: f64, y: f64) -> Option<(usize, usize)> {
        let c = ((x - self.x0) / self.p).floor(); let r = ((self.y0 - y) / self.p).floor();
        if c < 0.0 || r < 0.0 || c as usize >= self.w || r as usize >= self.h { None } else { Some((r as usize, c as usize)) }
    }
    fn arvo(&self, x: f64, y: f64) -> Option<T> { self.kohta(x, y).map(|(r, c)| self.d[r * self.w + c]) }
}

fn lue_u8(bin: &Path, hdr: &Path) -> Rasteri<u8> {
    let (w, h, x0, y0, p) = otsake(hdr);
    Rasteri { w, h, x0, y0, p, d: std::fs::read(bin).unwrap() }
}

fn lue_f32(bin: &Path, hdr: &Path) -> Rasteri<f32> {
    let (w, h, x0, y0, p) = otsake(hdr);
    let b = std::fs::read(bin).unwrap();
    Rasteri { w, h, x0, y0, p, d: b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect() }
}

/// Kaltevuus (m/m) keskeisdifferenssillä; None, kun jokin naapuri puuttuu.
fn kaltevuus(z: &Rasteri<f32>, r: usize, c: usize) -> Option<f32> {
    if r == 0 || c == 0 || r + 1 >= z.h || c + 1 >= z.w { return None; }
    let g = |rr: usize, cc: usize| { let v = z.d[rr * z.w + cc]; if v <= -9998.0 { None } else { Some(v) } };
    let (a, b, cc_, d) = (g(r, c - 1)?, g(r, c + 1)?, g(r - 1, c)?, g(r + 1, c)?);
    let p = z.p as f32;
    Some((((b - a) / (2.0 * p)).powi(2) + ((d - cc_) / (2.0 * p)).powi(2)).sqrt())
}


/// Asfaltin raja: matka keskeltä ensimmäiseen ei-asfalttipikseliin, kun se on luokkaa 0 (muu) tai 2 (sora tai hiekka).
/// Rasterin luokat (ENVI uint8, luokat.bin): 0 muu, 1 asfaltti, 2 hiekka tai sora, 3 varjo, 4 nodata. Lähde:
/// /Volumes/pullautus/pinnat-00430/luokittele.py, tiedoston alun kommentti (kynnykset: asfaltti s < 0,12 ja v 0,25-0,75,
/// varjo v < 0,25, nodata-pikselit 4).
fn asfaltti(l: &Rasteri<u8>, x: f64, y: f64, nx: f64, ny: f64) -> Option<f64> {
    if l.arvo(x, y)? != 1 { return None; }
    let askel = l.p / 2.0; let mut s = 0.0;
    while s < SADE_M {
        s += askel;
        match l.arvo(x + nx * s, y + ny * s)? { 1 => continue, 0 | 2 => return Some(s), _ => return None }
    }
    None
}

/// Reunakivi, käyttäjä 13.12.2026: "kohta, jossa kaltevuus laskee selvästi ympäristöään jyrkemmäksi". Säteen jyrkin kohta ennen
/// ensimmäistä pikseliä, joka ei ole maanpintaa (luokka 1 asfaltti tai 2 sora tai hiekka; luokat 0 muu, 3 varjo, 4 nodata
/// ovat katsottu ei-maanpinnaksi, ks. asfaltti-funktion kommentti ja luokittele.py). Rakennukset, puut ja varjot jäävät pois,
/// eikä kiinteää kaltevuusrajaa tarvita. Ei ääntä, jos säde ei ala maanpinnalta. Palauttaa matkan ja suunnan: true, kun maanpinta
/// nousee tieltä poispäin. Käyttäjä 13.12.2026: "jos on nouseva, on reunakivi ja ajorata loppuu siihen" ja "jos on laskeva,
/// asvaltin ja pientareen välissä kulkee jalankulkija. tai jos on reunaviiva, reunaviivan ja pientareen välissä".
fn reunakivi(z: &Rasteri<f32>, l: &Rasteri<u8>, x: f64, y: f64, nx: f64, ny: f64) -> Option<(f64, bool)> {
    let askel = z.p / 2.0; let mut s = askel; let mut paras: Option<(f32, f64)> = None;
    while s < SADE_M {
        let (px, py) = (x + nx * s, y + ny * s);
        if !matches!(l.arvo(px, py), Some(1) | Some(2)) { break; }
        if let Some((r, c)) = z.kohta(px, py) {
            if let Some(k) = kaltevuus(z, r, c) { if paras.is_none_or(|(pk, _)| k > pk) { paras = Some((k, s)); } }
        }
        s += askel;
    }
    let (_, d) = paras?;
    let zz = |t: f64| z.arvo(x + nx * t, y + ny * t).filter(|v| *v > -9998.0);
    let (a, b) = (zz(d - z.p)?, zz(d + z.p)?);
    Some((d, b > a))
}

/// Poikkileikkaukset viivan c pisteistä VALI_M:n välein: (järjestys, x, y, oikea normaali nx, ny, matka alusta s).
/// Alkupiste (i=0) on ensimmäinen poikkileikkaus. Viimeinen janan päätepiste lisätään viimeiseksi poikkileikkaukseksi,
/// jos säännöllinen väli ei osu siihen (etäisyys > PISTE_TOL_M), jotta nelikulmio ulottuu tien loppuun asti.
/// Päätepisteen normaali on viimeisen janan normaali, kuten muissakin kohdissa.
fn poikkileikkaukset(c: &[(f64, f64)]) -> Vec<(usize, f64, f64, f64, f64, f64)> {
    let mut out = vec![]; let mut seur = 0.0; let mut kuljettu = 0.0;
    let mut viimeinen = None;
    for w in c.windows(2) {
        let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1); let l = (dx * dx + dy * dy).sqrt();
        if l <= 0.0 { continue; }
        while seur <= kuljettu + l {
            let t = (seur - kuljettu) / l;
            out.push((out.len(), w[0].0 + dx * t, w[0].1 + dy * t, dy / l, -dx / l, seur));
            seur += VALI_M;
        }
        kuljettu += l;
        viimeinen = Some((w[1], dy / l, -dx / l));
    }
    if let (Some((p, nx, ny)), Some(&(_, px, py, _, _, _))) = (viimeinen, out.last()) {
        let (dx, dy) = (p.0 - px, p.1 - py);
        if (dx * dx + dy * dy).sqrt() > PISTE_TOL_M { out.push((out.len(), p.0, p.1, nx, ny, kuljettu)); }
    }
    out
}

/// Tien päätepiste EPSG:3067-pisteessä. tie on tien indeksi, loppu = false alkupäälle, true loppupäälle.
/// (sx, sy) on tien ensimmäinen välipiste alkupäässä ja toiseksi viimeinen loppupäässä. Suunta solmusta tien sisään on (s - p).
#[derive(Clone, Copy)]
struct Paate { tie: usize, loppu: bool, taso: i64, x: f64, y: f64, sx: f64, sy: f64 }

/// Yksikkövektori solmusta tien sisään.
fn suunta(p: &Paate) -> (f64, f64) {
    let (dx, dy) = (p.sx - p.x, p.sy - p.y);
    let l = (dx * dx + dy * dy).sqrt();
    if l > 0.0 { (dx / l, dy / l) } else { (0.0, 0.0) }
}

/// Union-find pariteetilla: solmun juuri ja onko solmu käänteinen juureen nähden. Puu pidetään matalana koon mukaan.
struct Ketjut { ylin: Vec<usize>, kaanto: Vec<bool>, koko: Vec<usize> }

impl Ketjut {
    fn new(n: usize) -> Self { Ketjut { ylin: (0..n).collect(), kaanto: vec![false; n], koko: vec![1; n] } }
    fn etsi(&self, mut a: usize) -> (usize, bool) {
        let mut k = false;
        while self.ylin[a] != a { k ^= self.kaanto[a]; a = self.ylin[a]; }
        (a, k)
    }
    /// Liittää a:n ja b:n. kaanto_ab = true, kun b on käänteinen a:han nähden. Jo samaan ketjuun kuuluvat ohitetaan.
    fn liita(&mut self, a: usize, b: usize, kaanto_ab: bool) {
        let (ra, ka) = self.etsi(a);
        let (rb, kb) = self.etsi(b);
        if ra == rb { return; }
        let q = ka ^ kb ^ kaanto_ab;
        let (lapsi, emo) = if self.koko[ra] < self.koko[rb] { (ra, rb) } else { (rb, ra) };
        self.ylin[lapsi] = emo; self.kaanto[lapsi] = q; self.koko[emo] += self.koko[lapsi];
    }
}

/// Tiet ketjuiksi leveysryhmän väleiksi. Kaksi päätä liittyy samaan väliin, kun ne ovat eri teiden päitä samassa pisteessä
/// ja piste ei ole haarautumissolmu (ks. haarautumat_asteesta). Kahden tien liitos (1 + 1) ei katkaise ketjua, koska tie jatkuu
/// samana osuutena, vaikka liitos on risteys suun luokittelussa (tietomalli.md, Johdettu 14.12.2026, leveysryhmä katkeaa
/// risteykseen). Haarautumissolmu (vähintään kolme suuntaa) katkaisee ketjun. Suu (solmu_suu, pala_paate) käyttää rivin 125
/// risteyksiä (solmut_asteesta), joten haarat ja risteykset ovat kaksi eri joukkoa.
/// Kääntö solmussa: kummallekin tielle yksikkövektori solmusta tien sisään (ks. suunta). Jos vektorit osoittavat vastakkaisiin
/// suuntiin (pistetulo < 0), tiet jatkavat samaa ketjua samaan suuntaan ja kaanto = (loppu_a == loppu_b). Muuten (pistetulo >= 0)
/// kaanto = NOT (loppu_a == loppu_b). Palauttaa (juuri, kaanto) indeksin mukaan; kaanto = tie on käänteinen juureen nähden.
fn ketjuta(n: usize, paatteet: &[Paate], haarat: &HashSet<(i64, u64, u64)>) -> Vec<(usize, bool)> {
    let avain = |taso: i64, x: f64, y: f64| (taso, x.to_bits(), y.to_bits());
    let mut paikat: BTreeMap<(i64, u64, u64), Vec<Paate>> = BTreeMap::new();
    for p in paatteet { paikat.entry(avain(p.taso, p.x, p.y)).or_default().push(*p); }
    let mut k = Ketjut::new(n);
    for (a, ps) in &paikat {
        if ps.len() != 2 || ps[0].tie == ps[1].tie || haarat.contains(a) { continue; }
        let ((ux, uy), (vx, vy)) = (suunta(&ps[0]), suunta(&ps[1]));
        let samat_paat = ps[0].loppu == ps[1].loppu;
        let kaanto = if ux * vx + uy * vy < 0.0 { samat_paat } else { !samat_paat };
        k.liita(ps[0].tie, ps[1].tie, kaanto);
    }
    (0..n).map(|t| k.etsi(t)).collect()
}

/// Risteyssolmut (tietomalli.md, osio Risteys): solmu on risteys, jos se esiintyy vähintään kahden eri tien solmulistassa,
/// tai saman tien solmulistassa kahdesti. Suljetun tien viimeinen solmu on sama kuin ensimmäinen, joten sitä ei lasketa
/// toiseen kertaan. Kahden tien liitos (1 + 1) on risteys. Umpikuja, eli yhden tien pää ilman muita teitä, ei ole risteys.
/// Ehdokkaat ovat kaikki OSM-tien pisteet samalla tasolla. tiet = (taso, OSM-tien pisteet
/// järjestyksessä). Solmu on OSM-solmu, joten pisteet tunnistetaan tarkoilla koordinaateilla.
fn solmut_asteesta(tiet: &[(i64, Vec<(f64, f64)>)]) -> Vec<(i64, f64, f64)> {
    // Avain (taso, x-bitit, y-bitit) -> (eri teitä, enimmäismäärä yhdessä tiessä).
    let mut tiedot: BTreeMap<(i64, u64, u64), (u32, u32)> = BTreeMap::new();
    for (taso, c) in tiet {
        let n = c.len();
        let c = if n > 1 && c[0] == c[n - 1] { &c[..n - 1] } else { &c[..] };
        let mut kertoja: HashMap<(i64, u64, u64), u32> = HashMap::new();
        for &(x, y) in c { *kertoja.entry((*taso, x.to_bits(), y.to_bits())).or_default() += 1; }
        for (avain, k) in kertoja {
            let e = tiedot.entry(avain).or_default();
            e.0 += 1;
            e.1 = e.1.max(k);
        }
    }
    tiedot.into_iter().filter(|(_, (teita, saman_tien_kerrat))| *teita >= 2 || *saman_tien_kerrat >= 2)
        .map(|((t, xb, yb), _)| (t, f64::from_bits(xb), f64::from_bits(yb))).collect()
}

/// Haarautumissolmut asteen mukaan (ketjuta, tietomalli.md, Johdettu 14.12.2026, leveysryhmä katkeaa risteykseen): solmun aste on
/// suuntien määrä. Tie, jonka sisäpiste on solmussa (läpikulku), antaa 2, tien päätepiste antaa 1. Haarautuminen on solmu, jonka
/// aste on vähintään 3, eli läpikulkeva tie ja siihen päättyvä tie (T). Kahden tien liitos (1 + 1) ei ole haarautuminen.
/// Suljetun tien alku ja loppu ovat sama piste, joten se antaa 2 eikä ole haarautuminen. Tiet = (taso, OSM-tien pisteet).
fn haarautumat_asteesta(tiet: &[(i64, Vec<(f64, f64)>)]) -> Vec<(i64, f64, f64)> {
    let mut aste: BTreeMap<(i64, u64, u64), u32> = BTreeMap::new();
    for (taso, c) in tiet {
        let n = c.len();
        for (j, &(x, y)) in c.iter().enumerate() {
            let a = if j == 0 || j + 1 == n { 1 } else { 2 };
            *aste.entry((*taso, x.to_bits(), y.to_bits())).or_default() += a;
        }
    }
    aste.into_iter().filter(|(_, a)| *a >= 3)
        .map(|((t, xb, yb), _)| (t, f64::from_bits(xb), f64::from_bits(yb))).collect()
}

/// Risteyssolmut joukkona (taso, x-bitit, y-bitit): tien pisteen solmuus tarkistetaan tarkoilla koordinaateilla, kuten solmut_asteesta.
fn solmu_joukko(solmut: &[(i64, f64, f64)]) -> HashSet<(i64, u64, u64)> {
    solmut.iter().map(|&(t, x, y)| (t, x.to_bits(), y.to_bits())).collect()
}

/// Tien risteyssolmut matkan mukaan: (matka alkupäästä, x, y) järjestyksessä. Solmu kelpaa vain samalla tasolla kuin tie.
fn solmut_viivalla(c: &[(f64, f64)], taso: i64, solmut: &HashSet<(i64, u64, u64)>) -> Vec<(f64, f64, f64)> {
    let mut out = vec![]; let mut matka = 0.0;
    for (j, &(x, y)) in c.iter().enumerate() {
        if j > 0 { let (dx, dy) = (x - c[j - 1].0, y - c[j - 1].1); matka += (dx * dx + dy * dy).sqrt(); }
        if solmut.contains(&(taso, x.to_bits(), y.to_bits())) { out.push((matka, x, y)); }
    }
    out
}

/// Pisteen palan päiden risteyssolmut: viimeinen solmu ennen matkaa s ja ensimmäinen solmu sen jälkeen. Tien pää ei ole solmu,
/// joten pään puolella palalla ei ole solmua. Peruste: tietomalli.md, osio Risteys.
fn palan_paatteet(solmut: &[(f64, f64, f64)], s: f64) -> Vec<(f64, f64)> {
    solmut.iter().filter(|v| v.0 <= s).last().into_iter().chain(solmut.iter().find(|v| v.0 > s))
        .map(|v| (v.1, v.2)).collect()
}

/// Suupisteet (taulu suu). Säteen osuma tiehen o kelpaa suuksi vain, jos o kulkee palan pään haarautumissolmun kautta
/// (taulu pala_paate, sarake haara = pään solmu on haarautumissolmu, vähintään kolme suuntaa). Peruste (johdettu,
/// koordinaattori 14.12.2026): säteen osuman tarkoitus on tunnistaa risteävä tie; 1+1-liitoksessa toinen tie on saman väylän
/// jatke, joten 1+1-liitos ei tee säteen osumasta suuta. Solmusuu (solmu_suu) käyttää rivin 125 risteysjoukkoa, myös 1+1-liitosta.
/// Saman liikenneympyrän kehä (tie_rengas) ei kelpaa toistensa osumiksi, joten vastakkainen kehäpala saarekkeen yli ei ole suu.
fn suu_sql() -> String {
    format!("CREATE TABLE suu AS SELECT pid FROM (
  SELECT DISTINCT p.pid FROM poikki p JOIN tie t ON t.tie = p.tie JOIN tie o ON o.tie <> t.tie AND o.taso = t.taso AND ST_Intersects(t.geom, o.geom)
    WHERE ST_Intersects(ST_MakeLine(ST_Point(p.x, p.y), ST_Point(p.x + p.nx * {SADE_M}, p.y + p.ny * {SADE_M})), o.geom)
      AND NOT EXISTS (SELECT 1 FROM tie_rengas a JOIN tie_rengas b ON b.rengas = a.rengas WHERE a.tie = t.tie AND b.tie = o.tie)
      AND EXISTS (SELECT 1 FROM pala_paate pp WHERE pp.pid = p.pid AND pp.haara AND ST_Intersects(o.geom, ST_Point(pp.x, pp.y)))
  UNION SELECT pid FROM solmu_suu);")
}

struct Solmut { ruudut: HashMap<(i64, i64, i64), Vec<(f64, f64)>> }

/// Ruudun koko on VALI_M/2, joten solmun etsintä riittää 3×3 ruudun naapurustossa.
fn ruutu(taso: i64, x: f64, y: f64) -> (i64, i64, i64) {
    let h = VALI_M / 2.0;
    (taso, (x / h).floor() as i64, (y / h).floor() as i64)
}

impl Solmut {
    /// solmut: (taso, x, y) risteyssolmuista (taulu solmu).
    fn new(solmut: &[(i64, f64, f64)]) -> Self {
        let mut ruudut: HashMap<(i64, i64, i64), Vec<(f64, f64)>> = HashMap::new();
        for &(taso, x, y) in solmut { ruudut.entry(ruutu(taso, x, y)).or_default().push((x, y)); }
        Solmut { ruudut }
    }

    /// Onko risteyssolmu alle VALI_M/2 päässä pisteestä samalla tasolla.
    fn lahella(&self, taso: i64, x: f64, y: f64) -> bool {
        let h = VALI_M / 2.0;
        let (_, cx, cy) = ruutu(taso, x, y);
        for dx in -1..=1 { for dy in -1..=1 {
            let Some(v) = self.ruudut.get(&(taso, cx + dx, cy + dy)) else { continue };
            if v.iter().any(|&(sx, sy)| ((sx - x).powi(2) + (sy - y).powi(2)).sqrt() < h) { return true; }
        } }
        false
    }
}

/// Digiroad-viivan valinta pisteelle (lahin_dr). Lähin dr-viiva SADE_M:n sisällä, mutta jos OSM-tien nimi (tie.nimi) ja dr-viivan
/// nimi (dr.nimi = Digiroad-linkin TIENIMI_SU) ovat molemmat olemassa, valitaan ensisijaisesti lähin samanniminen dr-viiva
/// (täsmällinen merkkijono trimmin jälkeen). Jos samannimistä ei ole hakusäteellä tai jompikumpi nimi puuttuu, käytetään lähintä.
/// Tasosuodatus silta_alik-arvon mukaan (dr.silta_alik = Digiroad-linkin SILTA_ALIK, LINK_ID:llä).
/// Johdettu koordinaattori 14.12.2026. Lähde: Digiroad Tietolajien kuvaus 2/2026, luku 4.1.5 "Silta, alikulku tai tunneli"
/// (paikallinen kopio selvitykset/digiroad-tietolajien-kuvaus-2-2026.txt rivit 725–761). Koodiarvot:
/// −11 tunneli; −3 ja −2 maan pinnan alla; −1 alikulku; 0 maan pinnalla; 1–5 silta taso 1–5.
/// Pisteen taso = tie-taulun taso (OSM bridge tai layer > 0 → silta). Silta = silta_alik > 0.
/// Sillan piste (taso > 0): sillan dr-viivat SADE_M:n sisällä, jos niitä on; muuten kuten ennen.
/// Maantason piste (taso = 0): silta-dr-viivat pois, jos hakusäteellä on muu dr-viiva; muuten kuten ennen.
/// Muut tasot (negatiiviset, esim. alikulku tai tunneli): ennallaan.
/// Järjestys: ensin tasosuodatus, sitten samanniminen, sitten lähin.
fn lahin_dr_sql() -> String {
    format!("CREATE TABLE lahin_dr AS SELECT pid, coalesce(arg_min(dr_id, e) FILTER (WHERE sama), arg_min(dr_id, e)) dr_id FROM (
  SELECT pid, dr_id, e, sama FROM (
    SELECT p.pid, d.dr_id, ST_Distance(ST_Point(p.x, p.y), d.geom) e, t.taso taso,
      NULLIF(trim(t.nimi), '') IS NOT NULL AND NULLIF(trim(d.nimi), '') IS NOT NULL AND trim(d.nimi) = trim(t.nimi) sama,
      coalesce(d.silta_alik, 0) > 0 silta,
      bool_or(coalesce(d.silta_alik, 0) > 0) OVER (PARTITION BY p.pid) pisteella_silta,
      bool_or(coalesce(d.silta_alik, 0) <= 0) OVER (PARTITION BY p.pid) pisteella_muu
    FROM poikki p JOIN tie t ON t.tie = p.tie JOIN dr d ON ST_DWithin(ST_Point(p.x, p.y), d.geom, {SADE_M}))
  WHERE CASE WHEN taso > 0 THEN NOT pisteella_silta OR silta WHEN taso = 0 THEN NOT silta OR NOT pisteella_muu ELSE TRUE END
) GROUP BY pid;")
}

/// Leveyden ryhmä poikkileikkauksittain. Avain: dr-viivan dr_id, risteysväli ja puoli risteysvälin suunnassa, tai ilman dr-viivaa (tie, puoli).
/// Risteysväli mukana, koska ryhmä ei jatku risteyksen yli (tietomalli.md, osio Risteys).
const LEVEYS_RYHMA_SQL: &str = "CREATE TABLE leveys_ryhma AS SELECT p.pid,
  CASE WHEN ld.dr_id IS NOT NULL THEN 'dr ' || ld.dr_id || ' ' || tv.vali || ' ' || CASE WHEN tv.kaanto THEN CASE p.puoli WHEN 'oikea' THEN 'vasen' ELSE 'oikea' END ELSE p.puoli END
       ELSE 'tie ' || p.tie || ' ' || p.puoli END avain
FROM poikki p LEFT JOIN lahin_dr ld ON ld.pid = p.pid JOIN tie_vali tv ON tv.tie = p.tie;";

/// Ryhmät, joissa on vain suupisteitä, eli tieleveys on NULL (tieleveys-taulussa ei ole ei-suupisteen ääntä). Leveys ryhmälle:
/// 1. lähimmän ei-suupisteen tieleveys samalta tieltä ja puolelta (etäisyys indeksiin i:n väliltä, tasatilanteessa pienempi i);
/// 2. muuten Digiroadin leveyden puolikas (dr-taulun ARVO / DR_ARVO_JAKAJA, sama dr_id kuin lahin_dr:ssä);
/// 3. muuten oletus 3 m (geom::OLETUS_W_M / 2).
/// Peruste: tietomalli.md, Päätös 13.12.2026, risteyksen suu ja Päätös 13.12.2026, mittaamaton piste.
/// Suun piste saa saman palan lähimmän mitatun ei-risteyspisteen arvon, muuten varalähteen. Lähteen tunniste on sarakkeessa lahde.
fn leveys_suu_sql() -> String {
    format!("CREATE TABLE leveys_suu_ryhma AS
WITH g AS (SELECT lr.avain, p.tie, p.puoli, min(p.i) lo, max(p.i) hi, median(d.arvo) / {DR_ARVO_JAKAJA:?} dr_w
  FROM poikki p JOIN leveys_ryhma lr ON lr.pid = p.pid LEFT JOIN lahin_dr ld ON ld.pid = p.pid LEFT JOIN dr d ON d.dr_id = ld.dr_id
  WHERE p.pid IN (SELECT pid FROM suu) AND lr.avain NOT IN (SELECT avain FROM tieleveys) GROUP BY ALL),
n AS (SELECT p.tie, p.puoli, p.i, tl.l FROM poikki p JOIN leveys_ryhma lr ON lr.pid = p.pid JOIN tieleveys tl ON tl.avain = lr.avain
  WHERE p.pid NOT IN (SELECT pid FROM suu)),
lahin AS (SELECT g.avain, g.tie, g.puoli, n.l, row_number() OVER (PARTITION BY g.avain, g.tie, g.puoli
  ORDER BY greatest(0, g.lo - n.i, n.i - g.hi), n.i) rn FROM g JOIN n ON n.tie = g.tie AND n.puoli = g.puoli)
SELECT g.avain, g.tie, g.puoli, coalesce(la.l, g.dr_w, {}) l,
  CASE WHEN la.l IS NOT NULL THEN 'naapuri' WHEN g.dr_w IS NOT NULL THEN 'digiroad' ELSE 'oletus' END lahde
FROM g LEFT JOIN (SELECT avain, tie, puoli, l FROM lahin WHERE rn = 1) la USING (avain, tie, puoli);", crate::geom::OLETUS_W_M / 2.0)
}

pub fn reunaaanestys(kerrokset: &Path, rasterit: &Path, etu: &str, ulos: &Path) {
    let t0 = std::time::Instant::now();
    let log = |m: &str| eprintln!("[{:7.1}s] {m}", t0.elapsed().as_secs_f64());
    let l = lue_u8(&rasterit.join(format!("{etu}-luokat.bin")), &rasterit.join(format!("{etu}-luokat.hdr")));
    let z = lue_f32(&rasterit.join(format!("{etu}-korkeus.bin")), &rasterit.join(format!("{etu}-korkeus.hdr")));
    log("rasterit luettu");
    let con = duckdb::Connection::open_in_memory().unwrap();
    con.execute_batch("LOAD spatial").unwrap();
    let q = |n: &str| format!("'{}'", kerrokset.join(n).to_string_lossy().replace('\'', "''"));
    // Bussikatu on ajorata, käyttäjä 14.12.2026: "kyllä bussillekin tehdään kaistat ja sille tulee tien reunat".
    let ajoneuvo: Vec<String> = crate::digiroad::VEHICLE.iter().filter(|h| **h != "service").chain(["busway"].iter()).map(|h| format!("'{h}'")).collect();
    con.execute_batch(&format!("
CREATE TABLE tie AS SELECT row_number() OVER () tie, osm_id, highway, name nimi,
  TRY_CAST(regexp_extract(other_tags, '\"width\"=>\"([0-9.]+)\"', 1) AS DOUBLE) width,
  coalesce(TRY_CAST(regexp_extract(other_tags, '\"layer\"=>\"(-?[0-9]+)\"', 1) AS INTEGER), CASE WHEN other_tags LIKE '%\"bridge\"=>%' THEN 1 WHEN other_tags LIKE '%\"tunnel\"=>%' THEN -1 ELSE 0 END) taso,
  regexp_extract(other_tags, '\"junction\"=>\"(roundabout|circular)\"', 1) <> '' ympyra, geom
FROM ST_Read({}) WHERE highway IN ({});
CREATE TABLE hki AS SELECT ST_Union_Agg(ST_MakeValid(geom)) g FROM ST_Read({});
CREATE TABLE hki_raja AS SELECT ST_Boundary(g) b, g FROM hki;
CREATE TABLE dr AS WITH d0 AS (SELECT row_number() OVER () dr_id, ARVO arvo, LINK_ID link_id, geom FROM ST_Read({}) WHERE ARVO IS NOT NULL)
  SELECT d0.dr_id, d0.arvo, d0.link_id, d0.geom, k.nimi, k.silta_alik FROM d0 LEFT JOIN (SELECT LINK_ID link_id, any_value(TIENIMI_SU) nimi, any_value(SILTA_ALIK) silta_alik FROM ST_Read({}) GROUP BY LINK_ID) k USING (link_id);
CREATE TABLE poikki (pid BIGINT, tie BIGINT, i BIGINT, puoli VARCHAR, x DOUBLE, y DOUBLE, nx DOUBLE, ny DOUBLE);
CREATE TABLE aani (pid BIGINT, lahde VARCHAR, d DOUBLE);
CREATE TABLE piennar (pid BIGINT, d DOUBLE);
CREATE TABLE solmu_suu (pid BIGINT);
CREATE TABLE pala_paate (pid BIGINT, x DOUBLE, y DOUBLE, haara BOOLEAN);",
        q("viiva-osm-tie.geojson"), ajoneuvo.join(","), q("polygoni-hki-ajorata-alue.geojson"), q("viiva-digiroad-leveys.geojson"), q("viiva-digiroad-linkki.geojson"))).unwrap();
    // Poikkileikkaukset ja laseräänet Rustissa.
    let mut st = con.prepare("SELECT tie, width, ST_AsGeoJSON(geom), taso FROM tie ORDER BY tie").unwrap();
    let tiet: Vec<(i64, Option<f64>, String, i64)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).unwrap().map(|x| x.unwrap()).collect();
    // Risteyssolmut kaikista teistä ennen poikkileikkauksia, jotta jokaisen pisteen solmutarkistus näkee koko verkon.
    let geometriat: Vec<(i64, Vec<(f64, f64)>)> = tiet.iter().map(|(_, _, gj, taso)| {
        let g: serde_json::Value = serde_json::from_str(gj).unwrap();
        (*taso, g["coordinates"].as_array().unwrap().iter().map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())).collect())
    }).collect();
    let solmu_pisteet = solmut_asteesta(&geometriat);
    let solmu_n = solmu_pisteet.len();
    let solmu_set = solmu_joukko(&solmu_pisteet);
    let haara_set = solmu_joukko(&haarautumat_asteesta(&geometriat));
    let solmut = Solmut::new(&solmu_pisteet);
    let mut pid = 0i64;
    let mut solmu_pisteita = 0usize;
    {
        let mut ap = con.appender("poikki").unwrap();
        let mut aa = con.appender("aani").unwrap();
        let mut pn = con.appender("piennar").unwrap();
        let mut ss = con.appender("solmu_suu").unwrap();
        let mut pp = con.appender("pala_paate").unwrap();
        for (tie, width, gj, taso) in &tiet {
            let g: serde_json::Value = serde_json::from_str(gj).unwrap();
            let c: Vec<(f64, f64)> = g["coordinates"].as_array().unwrap().iter().map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())).collect();
            let sol = solmut_viivalla(&c, *taso, &solmu_set);
            for (i, x, y, nx, ny, s) in poikkileikkaukset(&c) {
                for (puoli, sx) in [("oikea", 1.0), ("vasen", -1.0)] {
                    let (ux, uy) = (nx * sx, ny * sx);
                    ap.append_row(duckdb::params![pid, tie, i as i64, puoli, x, y, ux, uy]).unwrap();
                    // Palan päiden risteyssolmut (tietomalli.md, osio Risteys). Säteen suu vaatii, että osuttu tie kulkee haara-lipun
                    // päätteen (haarautumissolmu) kautta.
                    for (px, py) in palan_paatteet(&sol, s) {
                        let haara = haara_set.contains(&(*taso, px.to_bits(), py.to_bits()));
                        pp.append_row(duckdb::params![pid, px, py, haara]).unwrap();
                    }
                    // laser_asfaltti (pintaluokka) pois äänestyksestä, vain korkeusrasteri. Käyttäjä 14.12.2026: "ota harmaa kerros
                    // pois ja jätä pelkkä rasteri/tienreunuskivi", "pitäisi olla vain korkeusrasteri".
                    if std::env::var_os("TIEVERKKO_LASER_ASFALTTI").is_some() { if let Some(d) = asfaltti(&l, x, y, ux, uy) { aa.append_row(duckdb::params![pid, "laser_asfaltti", d]).unwrap(); } }
                    // Nouseva kohta on reunakivi ja äänestää ajoradan reunasta; laskeva on piennar, joka kirjataan erikseen.
                    match reunakivi(&z, &l, x, y, ux, uy) {
                        Some((d, true)) => aa.append_row(duckdb::params![pid, "laser_reunakivi", d]).unwrap(),
                        Some((d, false)) => pn.append_row(duckdb::params![pid, d]).unwrap(),
                        None => {}
                    }
                    if let Some(w) = width { aa.append_row(duckdb::params![pid, "osm_width", w / 2.0]).unwrap(); }
                    // Risteyssolmussa (alle VALI_M/2) piste on suu säteistä riippumatta (tietomalli.md, osio Risteys).
                    if solmut.lahella(*taso, x, y) { ss.append_row(duckdb::params![pid]).unwrap(); solmu_pisteita += 1; }
                    pid += 1;
                }
            }
        }
    }
    drop(l); drop(z);
    log(&format!("risteyssolmuja {solmu_n}, solmussa olevia poikkileikkauspisteitä {solmu_pisteita}"));
    log(&format!("pientareita (laskeva, ei ääntä) {}", con.query_row("SELECT count(*) FROM piennar", [], |r| r.get::<_, i64>(0)).unwrap()));
    log(&format!("teitä {}, poikkileikkauksia {pid}", tiet.len()));
    // Helsingin ajorata-alue: lähin ajorata-alueen raja säteellä, kun piste on alueen sisällä.
    con.execute_batch(&format!("
INSERT INTO aani SELECT p.pid, 'hki_ajorata', ST_Distance(ST_Point(p.x, p.y), ST_Intersection(ST_MakeLine(ST_Point(p.x, p.y), ST_Point(p.x + p.nx * {SADE_M}, p.y + p.ny * {SADE_M})), h.b))
FROM poikki p, hki_raja h
WHERE ST_Contains(h.g, ST_Point(p.x, p.y)) AND ST_Intersects(ST_MakeLine(ST_Point(p.x, p.y), ST_Point(p.x + p.nx * {SADE_M}, p.y + p.ny * {SADE_M})), h.b);")).unwrap();
    log("Helsingin äänet");
    // Digiroad: lähimmän leveysviivan ARVO (cm) puolikkaana, lähin enintään säteen päässä.
    con.execute_batch(&format!("
INSERT INTO aani SELECT pid, 'digiroad', arg_min(arvo, e) / {DR_ARVO_JAKAJA:?} FROM (
  SELECT p.pid, d.arvo, ST_Distance(ST_Point(p.x, p.y), d.geom) e FROM poikki p JOIN dr d ON ST_DWithin(ST_Point(p.x, p.y), d.geom, {SADE_M})) GROUP BY pid;")).unwrap();
    log("Digiroadin äänet");
    // Symmetria: liikenneympyrä (OSM junction=roundabout|circular). Toisiinsa liittyvät kehän tiet ovat yksi kohde.
    // Kehä on peilisymmetrinen jokaisen tienhaaran suuntaan: akseli kulkee kehän keskipisteestä haaran liitoskohtaan.
    // Kehän poikkileikkaus P peilataan kunkin akselin yli; lähin saman puolen kehän poikkileikkaus Q antaa mittaavien
    // lähteiden (hki_ajorata, laser_asfaltti, laser_reunakivi) äänten mediaanin. Symmetriaääni P:ssä = näiden mediaani
    // yli haarojen. Muoto tulee OSM:n kehäviivasta, ympyrää ei oleteta. Ei uusia lukuja.
    // Käyttäjä 14.12.2026: "tiedetään että tämä ympyrä on symmetrinen", "tehdään symmetriakerros",
    // "sen pitää olla symmetrinen kunkin tienhaaran suuntaan, niin monta kuin haaroja on".
    con.execute_batch("
CREATE TABLE rengas AS SELECT row_number() OVER () rengas, g, ST_X(ST_Centroid(g)) cx, ST_Y(ST_Centroid(g)) cy FROM (SELECT unnest(ST_Dump(ST_Union_Agg(geom))).geom g FROM (SELECT ST_Buffer(geom, 0.01) geom FROM tie WHERE ympyra));
CREATE TABLE tie_rengas AS SELECT t.tie, r.rengas FROM tie t JOIN rengas r ON t.ympyra AND ST_Intersects(t.geom, r.g);
CREATE TABLE haara AS SELECT DISTINCT r.rengas, ST_X(e) mx, ST_Y(e) my FROM tie t, rengas r,
  LATERAL (SELECT unnest([ST_StartPoint(t.geom), ST_EndPoint(t.geom)]) e) WHERE NOT t.ympyra AND ST_Intersects(e, r.g);
CREATE TABLE kp AS SELECT p.pid, p.puoli, p.x, p.y, tr.rengas FROM poikki p JOIN tie_rengas tr USING (tie);
CREATE TABLE mit AS SELECT pid, median(d) d FROM aani WHERE lahde IN ('hki_ajorata', 'laser_asfaltti', 'laser_reunakivi') AND d IS NOT NULL GROUP BY pid;
CREATE TABLE peili AS SELECT k.pid, k.puoli, k.rengas, h.mx, h.my,
  r.cx + 2 * ((k.x - r.cx) * ux + (k.y - r.cy) * uy) * ux - (k.x - r.cx) px,
  r.cy + 2 * ((k.x - r.cx) * ux + (k.y - r.cy) * uy) * uy - (k.y - r.cy) py
FROM kp k JOIN rengas r USING (rengas) JOIN haara h USING (rengas),
  LATERAL (SELECT (h.mx - r.cx) / sqrt((h.mx - r.cx)^2 + (h.my - r.cy)^2) ux, (h.my - r.cy) / sqrt((h.mx - r.cx)^2 + (h.my - r.cy)^2) uy);
CREATE TABLE peili_q AS SELECT pe.pid, pe.mx, pe.my, arg_min(q.pid, (q.x - pe.px)^2 + (q.y - pe.py)^2) qpid
  FROM peili pe JOIN kp q ON q.rengas = pe.rengas AND q.puoli = pe.puoli GROUP BY ALL;
INSERT INTO aani SELECT pq.pid, 'symmetria', median(m.d) FROM peili_q pq JOIN mit m ON m.pid = pq.qpid GROUP BY pq.pid;").unwrap();
    { let n: i64 = con.query_row("SELECT count(*) FROM haara", [], |r| r.get(0)).unwrap(); log(&format!("liikenneympyröiden haaroja {n}")); }
    { let n: i64 = con.query_row("SELECT count(*) FROM rengas", [], |r| r.get(0)).unwrap(); log(&format!("liikenneympyröitä {n}, symmetriaäänet")); }
    // Konfidenssi ja painotettu mediaani.
    con.execute_batch("
CREATE TABLE a AS SELECT a.*, p.tie, p.puoli FROM aani a JOIN poikki p USING (pid) WHERE a.d IS NOT NULL;
CREATE TABLE muut AS SELECT x.pid, x.lahde, abs(x.d - median(y.d)) poik FROM a x JOIN a y ON y.pid = x.pid AND y.lahde <> x.lahde GROUP BY x.pid, x.lahde, x.d;
-- OSM width:n paino puoleen, käyttäjä 14.12.2026: OSM width (leveydestä) painoarvo puoleen.
-- Helsingin ajorata-alueen paino kolmanneksella ylös (x 4/3), käyttäjä 14.12.2026: Helsingin ajorata-alueen painoarvoa voi vielä nostaa kolmanneksen.
-- Laserrasterin (laser_asfaltti, laser_reunakivi) paino kaksinkertaiseksi, käyttäjä 14.12.2026: tuplaa rasterin painoarvo.
-- Digiroadin paino puoleen ja mediaani kaksi kierrosta, käyttäjä 14.12.2026: 9 pisteen mediaania kaksi kierrosta, Digiroad painoarvo puoleen.
CREATE TABLE luotto AS
WITH n AS (SELECT tie, puoli, count(*) n FROM poikki GROUP BY ALL),
     k AS (SELECT tie, puoli, lahde, count(*) k FROM a GROUP BY ALL),
     m AS (SELECT a.tie, a.puoli, a.lahde, median(muut.poik) mad FROM a JOIN muut USING (pid, lahde) GROUP BY ALL)
SELECT k.tie, k.puoli, k.lahde, k.k / n.n kattavuus, m.mad, (k.k / n.n) / (1 + coalesce(m.mad, 0)) * CASE WHEN k.lahde IN ('osm_width', 'digiroad') THEN 0.5 WHEN k.lahde IN ('laser_asfaltti', 'laser_reunakivi') THEN 2 WHEN k.lahde = 'hki_ajorata' THEN 4.0 / 3 ELSE 1 END c
FROM k JOIN n USING (tie, puoli) LEFT JOIN m USING (tie, puoli, lahde);
CREATE TABLE reuna AS
WITH w AS (SELECT a.pid, a.d, l.c, sum(l.c) OVER (PARTITION BY a.pid ORDER BY a.d, a.lahde) kum, sum(l.c) OVER (PARTITION BY a.pid) yht, count(*) OVER (PARTITION BY a.pid) aania
           FROM a JOIN luotto l USING (tie, puoli, lahde) WHERE l.c > 0)
SELECT p.pid, p.tie, p.i, p.puoli, min(w.d) FILTER (WHERE w.kum >= w.yht / 2) d, any_value(w.aania) aania,
  p.x + p.nx * min(w.d) FILTER (WHERE w.kum >= w.yht / 2) rx, p.y + p.ny * min(w.d) FILTER (WHERE w.kum >= w.yht / 2) ry
FROM w JOIN poikki p USING (pid) GROUP BY p.pid, p.tie, p.i, p.puoli, p.x, p.y, p.nx, p.ny;").unwrap();
    // Tien leveys ensin, risteys levennyksenä. Käyttäjä 14.12.2026: "eikö voisi ensin päätellä teiden leveydet ja vasta
    // sitten niiden väliin piirtää risteyksen?", "kulman muoto on sitä risteystä. vain tien leveys pätee, ja risteys on
    // siihen aina levennys". Suu: poikkileikkauksen säde leikkaa toisen saman tason tien, joka koskee tähän tiehen (yhteinen
    // solmu, tietomalli.md Risteys). Tien leveys per leveysryhmä = mediaani äänestetyistä d:istä suun ulkopuolella.
    // Suun ulkopuolella reuna = tien leveys. Suulla reuna = max(tien leveys, äänestetty d), kun TIEVERKKO_SUU=aanet (oletus),
    // tai tien leveys, kun TIEVERKKO_SUU=ei (vertailu, review 14.12.2026). Ei uusia lukuja.
    // Risteysvälit: tiet ketjutetaan ketjuta-funktiolla (tie_vali). Leveys ei enää ole per risteysväli, ks. leveys_ryhma.
    con.execute_batch("CREATE TABLE tie_vali (tie BIGINT, vali BIGINT, kaanto BOOLEAN)").unwrap();
    {
        let paatteet: Vec<Paate> = {
            let mut st = con.prepare("SELECT tie, taso, ST_X(ST_StartPoint(geom)), ST_Y(ST_StartPoint(geom)), ST_X(ST_EndPoint(geom)), ST_Y(ST_EndPoint(geom)),
                ST_X(ST_PointN(geom, 2)), ST_Y(ST_PointN(geom, 2)), ST_X(ST_PointN(geom, ST_NPoints(geom)::INTEGER - 1)), ST_Y(ST_PointN(geom, ST_NPoints(geom)::INTEGER - 1)) FROM tie").unwrap();
            let mut v = vec![];
            let rivit = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, f64>(2)?, r.get::<_, f64>(3)?, r.get::<_, f64>(4)?, r.get::<_, f64>(5)?,
                r.get::<_, f64>(6)?, r.get::<_, f64>(7)?, r.get::<_, f64>(8)?, r.get::<_, f64>(9)?))).unwrap();
            for r in rivit {
                let (tie, taso, ax, ay, bx, by, s2x, s2y, sbx, sby) = r.unwrap();
                v.push(Paate { tie: tie as usize, loppu: false, taso, x: ax, y: ay, sx: s2x, sy: s2y });
                v.push(Paate { tie: tie as usize, loppu: true, taso, x: bx, y: by, sx: sbx, sy: sby });
            }
            v
        };
        let n = con.query_row("SELECT count(*) + 1 FROM tie", [], |r| r.get::<_, i64>(0)).unwrap() as usize;
        let ketjut = ketjuta(n, &paatteet, &haara_set);
        let mut ap = con.appender("tie_vali").unwrap();
        for t in 1..n { let (v, k) = ketjut[t]; ap.append_row(duckdb::params![t as i64, v as i64, k]).unwrap(); }
    }
    {
        let (nv, nt): (i64, i64) = con.query_row("SELECT count(DISTINCT vali), count(*) FROM tie_vali", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        log(&format!("risteysvälejä {nv}, teitä {nt}"));
    }
    // Hajonta risteysväleittäin: 10–90 %:n väli d:stä, mediaani ja maksimi väleistä. Käyttäjä 14.12.2026: "katsoa koko sitä tien
    // segmenttiä tai jopa risteysväliä". Ei uusia lukuja.
    {
        let (hm, hx): (Option<f64>, Option<f64>) = con.query_row("SELECT median(v), max(v) FROM (SELECT tv.vali, quantile_cont(r.d, 0.9) - quantile_cont(r.d, 0.1) v
            FROM reuna r JOIN tie_vali tv ON tv.tie = r.tie WHERE r.d IS NOT NULL GROUP BY tv.vali)", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        log(&format!("risteysvälien d:n 10–90 %:n väli, mediaani {hm:?} m, maksimi {hx:?} m"));
    }
    let suu_aanet = std::env::var("TIEVERKKO_SUU").map(|v| v != "ei").unwrap_or(true);
    let leveys_suu = leveys_suu_sql();
    let lahin = lahin_dr_sql();
    // Suu = risteyssolmun piste (solmu_suu, tietomalli.md, osio Risteys, myös 1+1) tai säteen leikkaama toinen saman tason tie, jonka
    // täytyy kulkea pisteen palan haarautumissolmun kautta (suu_sql, johdettu koordinaattori 14.12.2026, ei käyttäjän päätös).
    con.execute_batch(&suu_sql()).unwrap();
    con.execute_batch(&format!("
-- Leveyden ryhmä. Käyttäjä 14.12.2026: sitä voi käyttää koko sille osuudelle mikä on ilmoitetusti saman leveyksistä.
-- Osuus on Digiroadin leveysviiva (dr_id), jonka ilmoittama leveys on sama koko viivalla. Poikkileikkauksen lähin dr-viiva
-- SADE_M:n sisällä (sama haku kuin digiroad-äänessä) antaa ryhmän (dr_id, vali, vali_puoli). Ryhmä ei jatku haarautumisen yli:
-- vali on ketjuta-funktion väli, ja ketju katkeaa haarautumissolmuun, jossa on vähintään kolme suuntaa (tietomalli.md,
-- Johdettu 14.12.2026, leveysryhmä katkeaa risteykseen). Kahden tien liitos ei katkaise. Sama dr_id kehän palalla ja sen haaralla saa siis eri ryhmät. Ilman dr-viivaa ryhmä on (tie, puoli),
-- eli OSM-tie, jonka width-tagi on ilmoitettu koko tielle. Tieleveys lasketaan ryhmittäin, ja reuna joinaa saman avaimen.
{lahin}
{LEVEYS_RYHMA_SQL}
CREATE TABLE tieleveys AS SELECT lr.avain, median(r.d) l, count(*) n, quantile_cont(r.d, 0.9) - quantile_cont(r.d, 0.1) vaihtelu
  FROM reuna r JOIN leveys_ryhma lr ON lr.pid = r.pid WHERE r.d IS NOT NULL AND r.pid NOT IN (SELECT pid FROM suu) GROUP BY lr.avain;
{leveys_suu}
CREATE OR REPLACE TABLE reuna AS SELECT p.pid, p.tie, p.i, p.puoli,
  CASE WHEN p.pid IN (SELECT pid FROM suu) THEN
    CASE WHEN {suu_aanet} THEN greatest(coalesce(tl.l, sr.l), coalesce(r.d, coalesce(tl.l, sr.l))) ELSE coalesce(tl.l, sr.l) END
  ELSE coalesce(tl.l, r.d) END d,
  r.aania, 0.0::DOUBLE rx, 0.0::DOUBLE ry
FROM poikki p LEFT JOIN reuna r ON r.pid = p.pid LEFT JOIN leveys_ryhma lr ON lr.pid = p.pid LEFT JOIN tieleveys tl ON tl.avain = lr.avain
  LEFT JOIN leveys_suu_ryhma sr ON sr.avain = lr.avain AND sr.tie = p.tie AND sr.puoli = p.puoli;
UPDATE reuna SET rx = p.x + p.nx * reuna.d, ry = p.y + p.ny * reuna.d FROM poikki p WHERE p.pid = reuna.pid;
UPDATE reuna SET rx = NULL, ry = NULL WHERE d IS NULL;")).unwrap();
    {
        let (ns, nt, nv): (i64, i64, Option<f64>) = con.query_row("SELECT (SELECT count(*) FROM suu), count(*), median(vaihtelu) FROM tieleveys", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap();
        log(&format!("suun poikkileikkauksia {ns}, leveysryhmiä {nt}, leveyden 10–90 %:n vaihtelu mediaani {nv:?} m, suun äänet {suu_aanet}"));
    }
    {
        let mut st = con.prepare("SELECT lahde, count(*) FROM leveys_suu_ryhma GROUP BY lahde ORDER BY lahde").unwrap();
        for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))).unwrap() {
            let (lahde, n) = r.unwrap();
            log(&format!("suu-only leveysryhmä (tie, puoli, avain) lähde {lahde}: {n}"));
        }
    }
    // Tasoitustapa vertailuun, käyttäjä 14.12.2026: "tee toinen vertailuksi chaikinilla ja kolmas risteys::sovita metodilla".
    // mediaani9 (oletus): geom::mediaani9 äänestettyyn d:hen. chaikin: risteys::chaikin 4 kierrosta (kuten ajolinja::tasoita)
    // valmiisiin ulkoreunan viivoihin. sovita ei sovellu sellaisenaan, ks. tasoitustapa.
    let tapa = tasoitustapa();
    log(&format!("tasoitus {tapa}"));
    if tapa == "mediaani9" { tasoita_reuna(&con); }
    let mut st = con.prepare("SELECT lahde, count(*), round(avg(c), 3), round(median(mad), 2) FROM luotto GROUP BY lahde ORDER BY lahde").unwrap();
    for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, Option<f64>>(2)?, r.get::<_, Option<f64>>(3)?))).unwrap() {
        let (lahde, n, c, mad) = r.unwrap();
        log(&format!("konfidenssi {lahde}: tie-puolia {n}, keskimäärin {c:?}, MAD-mediaani {mad:?} m"));
    }
    // Virheenjäljitys: TIEVERKKO_AANET=POLKU.csv kirjoittaa jokaisen äänen ja painon sekä äänestetyn reunan poikkileikkauksittain.
    if let Some(p) = std::env::var_os("TIEVERKKO_AANET") {
        // ryhma_avain = leveysryhmä (leveys_ryhma), dr_link = valitun Digiroad-viivan LINK_ID (lahin_dr).
        con.execute(&format!("COPY (SELECT p.tie, p.i, p.puoli, p.x, p.y, p.nx, p.ny, a.lahde, a.d, l.c paino, l.kattavuus, l.mad, r.d reuna, p.pid IN (SELECT pid FROM suu) suu, lr.avain ryhma_avain, dd.link_id dr_link
  FROM a JOIN poikki p USING (pid) JOIN luotto l ON l.tie = a.tie AND l.puoli = a.puoli AND l.lahde = a.lahde LEFT JOIN reuna r USING (pid)
  LEFT JOIN leveys_ryhma lr USING (pid) LEFT JOIN lahin_dr ld USING (pid) LEFT JOIN dr dd ON dd.dr_id = ld.dr_id
  UNION ALL SELECT p.tie, p.i, p.puoli, p.x, p.y, p.nx, p.ny, 'laser_piennar', n.d, NULL, NULL, NULL, r.d, p.pid IN (SELECT pid FROM suu), lr.avain, dd.link_id FROM piennar n JOIN poikki p USING (pid) LEFT JOIN reuna r USING (pid)
  LEFT JOIN leveys_ryhma lr USING (pid) LEFT JOIN lahin_dr ld USING (pid) LEFT JOIN dr dd ON dd.dr_id = ld.dr_id
  ORDER BY 1, 3, 2, 8) TO '{}' (HEADER)", p.to_string_lossy().replace('\'', "''")), []).unwrap();
    }
    // Ulkoreuna, käyttäjä 13.12.2026: "no siihen varmaan saa jonkun algoritmin että ulkoreuna on reunimmainen ulkona eikä muualla".
    // Tien peräkkäisistä poikkileikkauksista, joissa molemmat puolet on äänestetty, tehdään nelikulmio. Nelikulmiot yhdistetään,
    // ja reuna on yhdistetyn alueen raja. Risteyksessä toisen tien reuna jää toisen tien alueen sisään eikä ole rajalla.
    con.execute_batch("
CREATE TABLE ulkoreuna AS
WITH r AS (SELECT tie, i, max(rx) FILTER (WHERE puoli = 'oikea') ox, max(ry) FILTER (WHERE puoli = 'oikea') oy,
                  max(rx) FILTER (WHERE puoli = 'vasen') vx, max(ry) FILTER (WHERE puoli = 'vasen') vy
           FROM reuna WHERE d IS NOT NULL GROUP BY tie, i HAVING count(*) = 2),
q AS (SELECT *, lead(i) OVER w i2, lead(ox) OVER w ox2, lead(oy) OVER w oy2, lead(vx) OVER w vx2, lead(vy) OVER w vy2 FROM r WINDOW w AS (PARTITION BY tie ORDER BY i)),
p0 AS (SELECT q.tie, ST_MakePolygon(ST_MakeLine([ST_Point(ox, oy), ST_Point(ox2, oy2), ST_Point(vx2, vy2), ST_Point(vx, vy), ST_Point(ox, oy)])) g
      FROM q WHERE i2 = i + 1)
SELECT p0.tie, t.taso, p0.g, ST_IsValid(p0.g) kelpo FROM p0 JOIN tie t USING (tie);").unwrap();
    let (reiat, sailyi_keskisaareke, sailyi_kortteli, pintoja) = ulkoreuna_raja(&con);
    log(&format!("ulkoreunan reiät {reiat}, säilyi kortteli {sailyi_kortteli}, säilyi keskisaareke {sailyi_keskisaareke}, täytetty {}, pintoja {pintoja}", reiat - sailyi_keskisaareke - sailyi_kortteli));
    // Reviewin huolet 13.12.2026: epäkelvot nelikulmiot ennen ST_MakeValidia, puuttuvien nelikulmioiden osuus ja muun kuin
    // tason 0 tiet. Unioni tehdään tasoittain (OSM layer, muuten bridge 1 ja tunnel -1), koska päätöksen 13.12.2026 mukaan
    // eri tasolla kulkeva ajorata ei katkaise alla tai päällä kulkevan tien reunaa.
    let n = |q: &str| con.query_row(q, [], |r| r.get::<_, i64>(0)).unwrap();
    log(&format!("nelikulmioita {}, epäkelpoja ennen korjausta {}, poikkileikkausvälejä {}, joista nelikulmio puuttuu {}, muun kuin tason 0 teitä {}",
        n("SELECT count(*) FROM ulkoreuna"), n("SELECT count(*) FROM ulkoreuna WHERE NOT kelpo"),
        n("SELECT count(*) FROM poikki p WHERE puoli = 'oikea' AND EXISTS (SELECT 1 FROM poikki q WHERE q.tie = p.tie AND q.puoli = 'oikea' AND q.i = p.i + 1)"),
        n("SELECT count(*) FROM poikki p WHERE puoli = 'oikea' AND EXISTS (SELECT 1 FROM poikki q WHERE q.tie = p.tie AND q.puoli = 'oikea' AND q.i = p.i + 1)") - n("SELECT count(*) FROM ulkoreuna"),
        n("SELECT count(*) FROM tie WHERE taso <> 0")));
    {
        let mut st = con.prepare("SELECT taso, ST_AsGeoJSON(g) FROM ulkoreuna_raja WHERE ST_GeometryType(g) = 'LINESTRING' ORDER BY taso").unwrap();
        let viivat: Vec<(i64, String)> = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).unwrap().map(|x| x.unwrap()).collect();
        use std::io::Write;
        let mut f = std::io::BufWriter::new(std::fs::File::create(ulos).unwrap());
        write!(f, "{{\"type\":\"FeatureCollection\",\"crs\":{{\"type\":\"name\",\"properties\":{{\"name\":\"EPSG:3067\"}}}},\"features\":[").unwrap();
        for (n, (taso, g)) in viivat.iter().enumerate() {
            if n > 0 { write!(f, ",").unwrap(); }
            let g = if tapa == "chaikin" { chaikin_geojson(g) } else { g.clone() };
            write!(f, "\n{{\"type\":\"Feature\",\"properties\":{{\"taso\":{taso}}},\"geometry\":{g}}}").unwrap();
        }
        writeln!(f, "\n]}}").unwrap();
        log(&format!("ulkoreunan viivoja {}", viivat.len()));
    }
    let ulos_tiet = ulos.with_file_name(format!("{}-tiet.geojson", ulos.file_stem().unwrap().to_string_lossy()));
    let ulos = ulos_tiet.as_path();
    // Tiekohtaiset reunaviivat: peräkkäiset poikkileikkaukset samalla tiellä ja puolella, katko puuttuvan kohdalla.
    let mut st = con.prepare("SELECT tie, puoli, i, rx, ry, coalesce(aania, 0) FROM reuna WHERE d IS NOT NULL ORDER BY tie, puoli, i").unwrap();
    let rivit: Vec<(i64, String, i64, f64, f64, i64)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))).unwrap().map(|x| x.unwrap()).collect();
    let mut viivat: Vec<(i64, String, Vec<(f64, f64)>, i64)> = vec![];
    let mut edell: Option<(i64, String, i64)> = None;
    for (tie, puoli, i, x, y, n) in rivit {
        let jatkuu = edell.as_ref().is_some_and(|(t, p, ii)| *t == tie && *p == puoli && *ii + 1 == i);
        if !jatkuu { viivat.push((tie, puoli.clone(), vec![], 0)); }
        let v = viivat.last_mut().unwrap(); v.2.push((x, y)); v.3 = v.3.max(n);
        edell = Some((tie, puoli, i));
    }
    use std::io::Write;
    let mut f = std::io::BufWriter::new(std::fs::File::create(ulos).unwrap());
    write!(f, "{{\"type\":\"FeatureCollection\",\"crs\":{{\"type\":\"name\",\"properties\":{{\"name\":\"EPSG:3067\"}}}},\"features\":[").unwrap();
    let mut n = 0;
    for (tie, puoli, c, aania) in viivat.iter().filter(|v| v.2.len() >= 2) {
        let k: Vec<String> = c.iter().map(|p| format!("[{:.2},{:.2}]", p.0, p.1)).collect();
        if n > 0 { write!(f, ",").unwrap(); }
        write!(f, "\n{{\"type\":\"Feature\",\"properties\":{{\"tie\":{tie},\"puoli\":\"{puoli}\",\"aania_enintaan\":{aania}}},\"geometry\":{{\"type\":\"LineString\",\"coordinates\":[{}]}}}}", k.join(",")).unwrap();
        n += 1;
    }
    writeln!(f, "\n]}}").unwrap();
    log(&format!("äänestetyn reunan viivoja {n}"));
}

/// Ulkoreunan viivat tasoittain nelikulmioiden unionin rajasta. Käyttäjä 14.12.2026: "jos risteyksellä on reunat, sen sisään
/// ei jätetä reunoja jos ei ole liikenneympyrä". Tämä risteyssolmun kuperan peitteen sääntö on poistettu. Johdettu koordinaattorin
/// ohje 14.12.2026: kortteli on OSM-keskiviivojen ympäröimä alue.
///
/// Pinnat (taulu pinta) muodostetaan samalla tasolla olevien reunaäänestyksen teiden (taulu tie) keskiviivoista: unioni noodaa
/// viivat, ST_Polygonize antaa kortteleiden ja muiden keskiviivojen ympäröimät alueet. Unionin sisärengas (reikä) säilyy, jos
/// se sisältää jonkin saman tason pinnan ST_PointOnSurface-pisteen (kortteli). Muut reiät täytetään (ajoradan rakoja).
///
/// Säilytetään aina: liikenneympyrän keskisaareke (reikä, joka sisältää kehän keskipisteen; kehä = OSM-tiet, joilla on
/// junction=roundabout|circular, ST_Polygonize-kehäalueeksi, keskipiste = ST_Centroid), ei kokorajaa (TAI-ehto kortteliehdon kanssa).
/// Palauttaa (reiät, säilyneet keskisaarekkeet, säilyneet korttelit (ei keskisaarekkeita), pintoja).
fn ulkoreuna_raja(con: &duckdb::Connection) -> (i64, i64, i64, i64) {
    con.execute_batch("
CREATE TABLE ympyra_alue AS SELECT g FROM (SELECT unnest(ST_Dump(p)).geom g FROM (SELECT ST_Polygonize(list(geom)) p FROM tie WHERE ympyra)) WHERE ST_GeometryType(g) = 'POLYGON';
CREATE TABLE ympyra_keskus AS SELECT ST_Centroid(g) k FROM ympyra_alue;
CREATE TABLE pinta AS
WITH v AS (SELECT taso, unnest(ST_Dump(ST_Union_Agg(geom))).geom viiva FROM tie GROUP BY taso),
p AS (SELECT taso, ST_Polygonize(list(viiva)) pol FROM v GROUP BY taso)
SELECT taso, g FROM (SELECT taso, unnest(ST_Dump(pol)).geom g FROM p) WHERE ST_GeometryType(g) = 'POLYGON';
CREATE TABLE ulkoreuna_osa AS SELECT row_number() OVER () oid, taso, g FROM (SELECT taso, unnest(ST_Dump(ST_Union_Agg(ST_MakeValid(g)))).geom g FROM ulkoreuna GROUP BY taso);
CREATE TABLE ulkoreuna_reika AS
SELECT o.oid, o.taso, k, ST_InteriorRingN(o.g, k) r, ST_MakePolygon(ST_InteriorRingN(o.g, k)) hp
FROM ulkoreuna_osa o, LATERAL (SELECT unnest(range(1, ST_NumInteriorRings(o.g) + 1)) k) WHERE ST_GeometryType(o.g) = 'POLYGON';
ALTER TABLE ulkoreuna_reika ADD COLUMN ympyra BOOLEAN;
UPDATE ulkoreuna_reika SET ympyra = EXISTS (SELECT 1 FROM ympyra_keskus y WHERE ST_Contains(hp, y.k));
ALTER TABLE ulkoreuna_reika ADD COLUMN kortteli BOOLEAN;
UPDATE ulkoreuna_reika SET kortteli = EXISTS (SELECT 1 FROM pinta n WHERE n.taso = ulkoreuna_reika.taso AND ST_Contains(hp, ST_PointOnSurface(n.g)));
CREATE TABLE ulkoreuna_taytetty AS
SELECT o.oid, o.taso, CASE WHEN k.r IS NULL THEN ST_MakePolygon(ST_ExteriorRing(o.g)) ELSE ST_MakePolygon(ST_ExteriorRing(o.g), k.r) END g
FROM ulkoreuna_osa o LEFT JOIN (SELECT oid, list(r) r FROM ulkoreuna_reika WHERE ympyra OR kortteli GROUP BY oid) k USING (oid);
CREATE TABLE ulkoreuna_raja AS
SELECT taso, unnest(ST_Dump(ST_LineMerge(ST_Boundary(ST_Union_Agg(g))))).geom g FROM ulkoreuna_taytetty GROUP BY taso;").unwrap();
    con.query_row("SELECT (SELECT count(*) FROM ulkoreuna_reika), (SELECT count(*) FROM ulkoreuna_reika WHERE ympyra),
        (SELECT count(*) FROM ulkoreuna_reika WHERE kortteli AND NOT ympyra), (SELECT count(*) FROM pinta)",
        [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).unwrap()
}

/// Äänestetyn etäisyyden tasoitus kuten tieverkon rakennuksessa (tietomalli.md, "Viivan tasoitus"): geom::mediaani9 kullekin
/// tie+puoli-sarjalle järjestyksessä i. Puuttuva d tai väliin jäävä i katkaisee sarjan; kukin pätkä tasoitetaan erikseen
/// eikä aukkoja täytetä. Syöte on (i, d) i:n mukaan järjestettynä.
fn tasoita_patkittain(s: &[(i64, Option<f64>)]) -> Vec<Option<f64>> {
    let mut out = vec![None; s.len()];
    let mut k = 0;
    while k < s.len() {
        if s[k].1.is_none() { k += 1; continue; }
        let mut j = k + 1;
        while j < s.len() && s[j].1.is_some() && s[j].0 == s[j - 1].0 + 1 { j += 1; }
        let d: Vec<f64> = s[k..j].iter().map(|x| x.1.unwrap()).collect();
        for (o, m) in out[k..j].iter_mut().zip(crate::geom::mediaani9(&crate::geom::mediaani9(&d))) { *o = Some(m); }
        k = j;
    }
    out
}

/// Korvaa reuna-taulun d:n tasoitetulla ja laskee rx, ry siitä. Äänestetty d säilyy sarakkeessa d_aanestetty.
fn tasoita_reuna(con: &duckdb::Connection) {
    let mut rivit: Vec<(i64, i64, String, i64, Option<f64>)> = Vec::new();
    {
        let mut st = con.prepare("SELECT pid, tie, puoli, i, d FROM reuna ORDER BY tie, puoli, i").unwrap();
        for r in st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))).unwrap() { rivit.push(r.unwrap()); }
    }
    con.execute_batch("CREATE TEMP TABLE reuna_tasoitus (pid BIGINT, d DOUBLE)").unwrap();
    {
        let mut ap = con.appender("reuna_tasoitus").unwrap();
        let mut a = 0;
        while a < rivit.len() {
            let mut b = a + 1;
            while b < rivit.len() && rivit[b].1 == rivit[a].1 && rivit[b].2 == rivit[a].2 { b += 1; }
            let s: Vec<(i64, Option<f64>)> = rivit[a..b].iter().map(|r| (r.3, r.4)).collect();
            for (r, d) in rivit[a..b].iter().zip(tasoita_patkittain(&s)) { ap.append_row(duckdb::params![r.0, d]).unwrap(); }
            a = b;
        }
    }
    con.execute_batch("ALTER TABLE reuna ADD COLUMN d_aanestetty DOUBLE; UPDATE reuna SET d_aanestetty = d;
UPDATE reuna SET d = t.d, rx = p.x + p.nx * t.d, ry = p.y + p.ny * t.d FROM reuna_tasoitus t, poikki p WHERE reuna.pid = t.pid AND p.pid = t.pid;
DROP TABLE reuna_tasoitus").unwrap();
}

/// TIEVERKKO_TASOITUS: mediaani9 (oletus) tai chaikin. risteys::sovita on sidottu segmentti-tauluun (OSM-solmut s, e,
/// ajoratapolygonit, kääntöpaikat) ja pariuttaa ajolinjojen päitä solmussa; ulkoreunan viivoilla ei ole solmuja eikä päitä
/// pariutettavaksi, joten sitä ei voi käyttää ilman uutta merkitystä ja lukuja.
fn tasoitustapa() -> String {
    let t = std::env::var("TIEVERKKO_TASOITUS").unwrap_or_else(|_| "mediaani9".into());
    match t.as_str() {
        "mediaani9" | "chaikin" => t,
        "sovita" => panic!("TIEVERKKO_TASOITUS=sovita: risteys::sovita ei sovellu ulkoreunaan sellaisenaan (ei solmuja eikä pariutettavia päitä)"),
        _ => panic!("TIEVERKKO_TASOITUS: tuntematon {t}, sallitut mediaani9 | chaikin"),
    }
}

/// LineString-GeoJSON tasoitettuna risteys::chaikin-funktiolla 4 kierrosta. Suljetun renkaan alku- ja loppupiste pysyvät.
fn chaikin_geojson(g: &str) -> String {
    let mut v: serde_json::Value = serde_json::from_str(g).unwrap();
    let ll: Vec<f64> = v["coordinates"].as_array().unwrap().iter().flat_map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()]).collect();
    let t = crate::risteys::chaikin(&ll, 3); // 3 kierrosta, käyttäjä 14.12.2026: kokeile vielä testialua Chaikinin 3 kierroksella
    v["coordinates"] = serde_json::Value::Array(t.chunks(2).map(|p| serde_json::json!([p[0], p[1]])).collect());
    v.to_string()
}

#[cfg(test)]
mod testit {
    use super::*;

    #[test]
    fn poikkileikkaus_oikea_normaali_on_kulkusuunnan_oikealla() {
        let p = poikkileikkaukset(&[(0.0, 0.0), (10.0, 0.0)]);
        assert_eq!(p.len(), 6);
        assert!((p[0].3 - 0.0).abs() < 1e-12 && (p[0].4 + 1.0).abs() < 1e-12, "itään kulkiessa oikea on etelä");
    }

    #[test]
    fn poikkileikkaus_paattyy_tien_paatepisteeseen() {
        // 9 m tie: säännölliset 0, 2, 4, 6, 8 m ja päätepiste 9 m viimeisenä (i=5). Nelikulmio ulottuu loppuun.
        let p = poikkileikkaukset(&[(0.0, 0.0), (5.0, 0.0), (9.0, 0.0)]);
        assert_eq!(p.len(), 6);
        assert_eq!((p[0].0, p[0].1, p[0].2, p[0].5), (0, 0.0, 0.0, 0.0), "i=0 on alkupiste");
        let v = p[p.len() - 1];
        assert_eq!((v.0, v.1, v.2), (5, 9.0, 0.0), "viimeinen poikkileikkaus on tien päätepisteessä");
        assert!((v.3 - 0.0).abs() < 1e-12 && (v.4 + 1.0).abs() < 1e-12, "päätepisteen normaali on viimeisen janan normaali");
        assert!((v.5 - 9.0).abs() < 1e-12);
    }

    #[test]
    fn poikkileikkaus_ei_lisaa_paatetta_kun_se_osuu_valiin() {
        let p = poikkileikkaukset(&[(0.0, 0.0), (10.0, 0.0)]);
        assert_eq!(p.last().unwrap().1, 10.0);
        assert_eq!(p.len(), 6);
    }

    #[test]
    fn asfaltin_raja_vain_naekyvaan_luokkaan() {
        // 1 x 8 rivi, 1 m pikselit: asfalttia 0..4, sitten muu (0) tai varjo (3).
        let mk = |loppu: u8| Rasteri { w: 8, h: 1, x0: 0.0, y0: 1.0, p: 1.0, d: vec![1, 1, 1, 1, loppu, loppu, loppu, loppu] };
        assert!((asfaltti(&mk(0), 0.5, 0.5, 1.0, 0.0).unwrap() - 3.5).abs() < 1e-9);
        assert_eq!(asfaltti(&mk(3), 0.5, 0.5, 1.0, 0.0), None);
    }

    /// Päätepiste p ja tien toinen piste s (tien ainoa muu piste, kun tie on kaksipisteinen).
    fn paate(tie: usize, loppu: bool, x: f64, y: f64, sx: f64, sy: f64) -> Paate { Paate { tie, loppu, taso: 0, x, y, sx, sy } }

    #[test]
    fn ketju_kolme_tieta_keskimmainen_kaantyy() {
        // Tie 1: 0→1, tie 2: 2→1 (käänteinen), tie 3: 2→3. Solmut (1,0) ja (2,0), kummassakin kaksi päätä.
        let paatteet = [paate(1, false, 0.0, 0.0, 1.0, 0.0), paate(1, true, 1.0, 0.0, 0.0, 0.0),
                        paate(2, false, 2.0, 0.0, 1.0, 0.0), paate(2, true, 1.0, 0.0, 2.0, 0.0),
                        paate(3, false, 2.0, 0.0, 3.0, 0.0), paate(3, true, 3.0, 0.0, 2.0, 0.0)];
        let k = ketjuta(4, &paatteet, &HashSet::new());
        assert_eq!(k[1].0, k[2].0);
        assert_eq!(k[2].0, k[3].0);
        assert!(k[1].1 != k[2].1, "keskimmäinen tie on käänteinen");
        assert_eq!(k[1].1, k[3].1, "reunimmaiset tiet kulkevat samaan suuntaan");
    }

    #[test]
    fn ketju_vastakkaiset_tiet_kaantavat_puolen() {
        // Tie 1: 0→1, tie 2: 2→1. Päät kohtaavat, joten tiet ovat samassa välissä ja suunnat vastakkaiset.
        // Välin puoli kääntyy tielle 2, koska sen oikea ja vasen ovat välissä päinvastoin.
        let paatteet = [paate(1, false, 0.0, 0.0, 1.0, 0.0), paate(1, true, 1.0, 0.0, 0.0, 0.0),
                        paate(2, false, 2.0, 0.0, 1.0, 0.0), paate(2, true, 1.0, 0.0, 2.0, 0.0)];
        let k = ketjuta(3, &paatteet, &HashSet::new());
        assert_eq!(k[1].0, k[2].0);
        assert!(k[1].1 != k[2].1, "vastakkaiseen suuntaan piirretty tie on käänteinen");
    }

    #[test]
    fn ketju_haarautuminen_ei_kaanna_puolta() {
        // Data: tie 45 (osm 17244798, trunk, taso 1) ja tie 89 (osm 55587098, trunk_link, taso 1) alkavat samasta solmusta
        // ja menevät samaan suuntaan (kulmaero pieni, tulo > 0): haarautuminen, ei käännös. Puoli ei kääntyisi.
        let solmu = (383976.1805193473, 6679595.80392712);
        let (e1, e2) = ((383927.86910150864, 6679571.572233127), (383917.36209375726, 6679577.500695339));
        let p = |tie, loppu, e: (f64, f64)| Paate { tie, loppu, taso: 1, x: solmu.0, y: solmu.1, sx: e.0, sy: e.1 };
        let paatteet = [p(1, false, e1), Paate { tie: 1, loppu: true, taso: 1, x: e1.0, y: e1.1, sx: solmu.0, sy: solmu.1 },
                        p(2, false, e2), Paate { tie: 2, loppu: true, taso: 1, x: e2.0, y: e2.1, sx: solmu.0, sy: solmu.1 }];
        let k = ketjuta(3, &paatteet, &HashSet::new());
        assert_eq!(k[1].0, k[2].0);
        assert_eq!(k[1].1, k[2].1, "haarautuvat tiet samalla puolella, tie 2 ei saa kääntyä");
    }

    #[test]
    fn ketju_katkeaa_haaraan() {
        // Sama ketju, mutta tie 4 alkaa solmusta (1,0): solmussa kolme päätä, joten A ja B eivät liity.
        let paatteet = [paate(1, false, 0.0, 0.0, 1.0, 0.0), paate(1, true, 1.0, 0.0, 0.0, 0.0),
                        paate(2, false, 2.0, 0.0, 1.0, 0.0), paate(2, true, 1.0, 0.0, 2.0, 0.0),
                        paate(3, false, 2.0, 0.0, 3.0, 0.0), paate(3, true, 3.0, 0.0, 2.0, 0.0),
                        paate(4, false, 1.0, 0.0, 1.0, 5.0), paate(4, true, 1.0, 5.0, 1.0, 0.0)];
        let k = ketjuta(5, &paatteet, &HashSet::new());
        assert_ne!(k[1].0, k[2].0, "haara katkaisee ketjun");
        assert_eq!(k[2].0, k[3].0);
    }

    #[test]
    fn ketju_katkeaa_haarautumaan() {
        // Tie 1 päättyy pisteeseen (1,0), johon tie 2 alkaa. Tie 3 kulkee pisteen läpi, joten solmu on haarautuminen (aste 3)
        // ja väli katkeaa. Ilman haaraa sama liitos ketjuuntuu (ks. liitos_ei_katkaise_leveysryhmaa).
        let paatteet = [paate(1, false, 0.0, 0.0, 1.0, 0.0), paate(1, true, 1.0, 0.0, 0.0, 0.0),
                        paate(2, false, 1.0, 0.0, 2.0, 0.0), paate(2, true, 2.0, 0.0, 1.0, 0.0)];
        let haara: HashSet<(i64, u64, u64)> = [(0, 1.0f64.to_bits(), 0.0f64.to_bits())].into_iter().collect();
        let k = ketjuta(3, &paatteet, &haara);
        assert_ne!(k[1].0, k[2].0, "haarautuminen katkaisee ketjun");
    }

    #[test]
    fn liitos_ei_katkaise_leveysryhmaa() {
        // Kaksi tietä 1+1 liitoksessa (1,0): sama leveysryhmä, mutta liitoksen piste on suu (rivi 125 risteys).
        let tiet = [(0i64, vec![(0.0, 0.0), (1.0, 0.0)]), (0, vec![(1.0, 0.0), (2.0, 0.0)])];
        assert!(haarautumat_asteesta(&tiet).is_empty(), "kahden tien liitos ei ole haarautuminen");
        assert_eq!(solmut_asteesta(&tiet), vec![(0, 1.0, 0.0)], "liitos on risteys, eli suu");
        let paatteet = [paate(1, false, 0.0, 0.0, 1.0, 0.0), paate(1, true, 1.0, 0.0, 0.0, 0.0),
                        paate(2, false, 1.0, 0.0, 2.0, 0.0), paate(2, true, 2.0, 0.0, 1.0, 0.0)];
        let k = ketjuta(3, &paatteet, &solmu_joukko(&haarautumat_asteesta(&tiet)));
        assert_eq!(k[1].0, k[2].0, "liitos ei katkaise ryhmää");
    }

    #[test]
    fn t_haarautuminen_on_haara() {
        // Tie 1 kulkee (1,0) läpi, tie 2 päättyy siihen: läpikulku 2 + päätös 1 = 3 suuntaa.
        let tiet = [(0i64, vec![(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)]), (0, vec![(1.0, 0.0), (1.0, 1.0)])];
        assert_eq!(haarautumat_asteesta(&tiet), vec![(0, 1.0, 0.0)], "T on haarautuminen");
    }

    /// Solmut asteesta, tiet (taso, pisteet), järjestettyinä (x, y).
    fn solmut_testi(tiet: &[(i64, &[(f64, f64)])]) -> Vec<(f64, f64)> {
        let t: Vec<(i64, Vec<(f64, f64)>)> = tiet.iter().map(|(taso, c)| (*taso, c.to_vec())).collect();
        let mut v: Vec<(f64, f64)> = solmut_asteesta(&t).into_iter().map(|(_, x, y)| (x, y)).collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v
    }

    #[test]
    fn liitos_on_risteys_umpikuja_ei() {
        // Umpikuja: yksi tie, päät (0 0) ja (10 0), ei muita teitä. Ei ole risteys.
        let umpikuja = solmut_testi(&[(0, &[(0.0, 0.0), (10.0, 0.0)])]);
        assert!(umpikuja.is_empty(), "umpikuja ei ole risteys: {umpikuja:?}");
        // Liitos: kaksi tietä päättyy samaan pisteeseen (10 0). Kahden tien liitos (1 + 1) on risteys.
        let liitos = solmut_testi(&[(0, &[(0.0, 0.0), (10.0, 0.0)]), (0, &[(10.0, 0.0), (20.0, 0.0)])]);
        assert_eq!(liitos, vec![(10.0, 0.0)], "kahden tien liitos on risteys");
    }

    #[test]
    fn saman_tien_kaksi_kertaa_on_risteys() {
        // Tie kulkee (10 0) kahdesti: ensin välipisteenä, sitten lopussa välipisteenä. Sama tie kahdesti on risteys.
        let s = solmut_testi(&[(0, &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0), (10.0, 0.0)])]);
        assert_eq!(s, vec![(10.0, 0.0)], "saman tien solmulistassa kahdesti on risteys");
    }

    #[test]
    fn suljetun_tien_loppusolmua_ei_lasketa_kahdesti() {
        // Suljettu kolmio: ensimmäinen ja viimeinen solmu ovat sama (0 0), eikä se ole risteys.
        let s = solmut_testi(&[(0, &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 0.0)])]);
        assert!(s.is_empty(), "suljetun tien alku ja loppu eivät ole risteys: {s:?}");
    }

    #[test]
    fn t_lapikulku_ja_paate_on_solmu() {
        // Tie kulkee (30 0) läpi sisäpisteenä (aste 2), ja sivutie päättyy siihen (aste 1): yhteensä 3.
        let s = solmut_testi(&[(0, &[(20.0, 0.0), (30.0, 0.0), (40.0, 0.0)]), (0, &[(30.0, 0.0), (30.0, 10.0)])]);
        assert_eq!(s, vec![(30.0, 0.0)], "T: läpikulku + päättyvä on solmu");
    }

    #[test]
    fn kaksi_lapikulkevaa_on_solmu() {
        // Kaksi tietä kulkee (50 0) läpi sisäpisteinä: aste 2 + 2 = 4.
        let s = solmut_testi(&[(0, &[(50.0, -10.0), (50.0, 0.0), (50.0, 10.0)]), (0, &[(40.0, 0.0), (50.0, 0.0), (60.0, 0.0)])]);
        assert_eq!(s, vec![(50.0, 0.0)], "kahden läpikulun kohtaaminen on risteys");
    }

    #[test]
    fn solmu_eri_tasolla_ei_yhdisty() {
        // Tasolla 0 on vain yksi tien pää (5 0). Tasolla 1 kaksi tietä kohtaa (5 0), joten se on risteys vain tasolla 1.
        let t = vec![(0i64, vec![(0.0, 0.0), (5.0, 0.0)]), (1, vec![(5.0, 0.0), (10.0, 0.0)]), (1, vec![(5.0, 0.0), (5.0, 5.0)])];
        assert_eq!(solmut_asteesta(&t), vec![(1, 5.0, 0.0)], "eri tasot eivät yhdisty");
    }

    #[test]
    fn solmu_suu_vaikka_sade_ei_leikkaa() {
        // Tie 152 i=0:n kaltainen tapaus: solmu (1, 0) tasolla 0. Pisteen säde ei leikkaa muuta tietä, mutta piste on solmussa.
        // Toisella tasolla ja 2 m päässä ei ole solmua.
        let s = Solmut::new(&[(0, 1.0, 0.0), (0, 5.0, 5.0)]);
        assert!(s.lahella(0, 1.0, 0.0), "solmun kohdalla");
        assert!(s.lahella(0, 1.4, 0.0), "alle VALI_M/2 solmusta");
        assert!(!s.lahella(0, 2.0, 0.0), "yli VALI_M/2 solmusta ei ole solmussa");
        assert!(!s.lahella(1, 1.0, 0.0), "toisella tasolla ei ole solmua");
        assert!(Solmut::new(&[(0, 1.1, 0.0)]).lahella(0, 0.9, 0.0), "ruudun raja ei katkaise hakua");
    }

    #[test]
    fn tasoitus_katkeaa_puuttuvaan_ja_i_aukkoon() {
        let s = [(0, Some(1.0)), (1, Some(9.0)), (2, Some(1.0)), (3, None), (4, Some(5.0)), (6, Some(7.0)), (7, Some(3.0)), (8, Some(4.0))];
        let t = tasoita_patkittain(&s);
        // Pätkä 0..=2: mediaani [1,9,1] = 1 joka kohdassa. NULL säilyy. i=4 yksin. i=6..=8 [7,3,4] -> 4.
        assert_eq!(t, vec![Some(1.0), Some(1.0), Some(1.0), None, Some(5.0), Some(4.0), Some(4.0), Some(4.0)]);
    }

    #[test]
    fn leveysryhma_ei_jatku_risteyksen_yli() {
        // Kehän palat 265 ja 266 ovat samassa risteysvälissä (vali 10) ja haara 115 omassa (vali 30). Kaikilla sama dr_id 7.
        // Kehä saa yhden ryhmän, haara oman, joten haaran leveys ei tule kehän mediaanista.
        let con = duckdb::Connection::open_in_memory().unwrap();
        con.execute_batch("CREATE TABLE poikki (pid BIGINT, tie BIGINT, puoli VARCHAR);
            CREATE TABLE lahin_dr (pid BIGINT, dr_id BIGINT);
            CREATE TABLE tie_vali (tie BIGINT, vali BIGINT, kaanto BOOLEAN);
            INSERT INTO poikki VALUES (1, 265, 'oikea'), (2, 266, 'oikea'), (3, 115, 'oikea');
            INSERT INTO lahin_dr VALUES (1, 7), (2, 7), (3, 7);
            INSERT INTO tie_vali VALUES (265, 10, false), (266, 10, false), (115, 30, false);").unwrap();
        con.execute_batch(LEVEYS_RYHMA_SQL).unwrap();
        let (kehan_sama, haara_eri): (bool, bool) = con.query_row(
            "SELECT (SELECT avain FROM leveys_ryhma WHERE pid = 1) = (SELECT avain FROM leveys_ryhma WHERE pid = 2),
                    (SELECT avain FROM leveys_ryhma WHERE pid = 1) <> (SELECT avain FROM leveys_ryhma WHERE pid = 3)",
            [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert!(kehan_sama, "saman risteysvälin palat jakavat ryhmän");
        assert!(haara_eri, "haara risteyksen takana saa oman ryhmän, vaikka dr_id on sama");
    }

    /// Tieleveys pisteelle kuten reunaaanestys: ryhmän tieleveys, muuten suu-only-ryhmän leveys leveys_suu_ryhma-taulusta.
    fn leveys_suu_testi(alustus: &str) -> duckdb::Connection {
        let con = duckdb::Connection::open_in_memory().unwrap();
        con.execute_batch("CREATE TABLE poikki (pid BIGINT, tie BIGINT, i BIGINT, puoli VARCHAR);
            CREATE TABLE suu (pid BIGINT);
            CREATE TABLE leveys_ryhma (pid BIGINT, avain VARCHAR);
            CREATE TABLE tieleveys (avain VARCHAR, l DOUBLE);
            CREATE TABLE lahin_dr (pid BIGINT, dr_id BIGINT);
            CREATE TABLE dr (dr_id BIGINT, arvo BIGINT);").unwrap();
        con.execute_batch(alustus).unwrap();
        con.execute_batch(&leveys_suu_sql()).unwrap();
        con
    }

    fn leveys_pisteelle(con: &duckdb::Connection, pid: i64) -> f64 {
        con.query_row(&format!(
            "SELECT coalesce(tl.l, sr.l) FROM poikki p JOIN leveys_ryhma lr ON lr.pid = p.pid
             LEFT JOIN tieleveys tl ON tl.avain = lr.avain
             LEFT JOIN leveys_suu_ryhma sr ON sr.avain = lr.avain AND sr.tie = p.tie AND sr.puoli = p.puoli
             WHERE p.pid = {pid}"), [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn suu_ryhma_saa_lahimman_ei_suupisteen_leveyden_samalta_tieltä() {
        // Tie 5 oikea: ei-suupiste pid 2 (i 9, ryhmä A, leveys 4 m) ja suu-only-ryhmä B pid 1 (i 10). Tie 6 ei saa 5:n leveyttä.
        let con = leveys_suu_testi("
            INSERT INTO poikki VALUES (1, 5, 10, 'oikea'), (2, 5, 9, 'oikea'), (3, 6, 10, 'oikea');
            INSERT INTO suu VALUES (1), (3);
            INSERT INTO leveys_ryhma VALUES (1, 'B'), (2, 'A'), (3, 'C');
            INSERT INTO tieleveys VALUES ('A', 4.0);");
        assert_eq!(leveys_pisteelle(&con, 1), 4.0, "suu-only-ryhmä saa naapurin leveyden");
        let lahde: String = con.query_row("SELECT lahde FROM leveys_suu_ryhma WHERE avain = 'B'", [], |r| r.get(0)).unwrap();
        assert_eq!(lahde, "naapuri");
    }

    #[test]
    fn suu_tie_ilman_dr_ja_naapuria_saa_3_m() {
        // Tie 7 on vain suupisteitä, ei dr-viivaa eikä ei-suupistettä: oletus 3 m (OLETUS_W_M / 2).
        let con = leveys_suu_testi("
            INSERT INTO poikki VALUES (1, 7, 3, 'oikea');
            INSERT INTO suu VALUES (1);
            INSERT INTO leveys_ryhma VALUES (1, 'tie 7 oikea');");
        assert_eq!(leveys_pisteelle(&con, 1), 3.0, "varalähde 3 m");
        let lahde: String = con.query_row("SELECT lahde FROM leveys_suu_ryhma", [], |r| r.get(0)).unwrap();
        assert_eq!(lahde, "oletus");
    }

    #[test]
    fn suu_ryhma_ilman_naapuria_saa_digiroadin_puolikkaan() {
        // Dr-ryhma, jossa vain suupisteitä ja dr arvo 700 cm: leveys 3.5 m, ei 3 m.
        let con = leveys_suu_testi("
            INSERT INTO poikki VALUES (1, 8, 3, 'vasen');
            INSERT INTO suu VALUES (1);
            INSERT INTO leveys_ryhma VALUES (1, 'dr 42 0 vasen');
            INSERT INTO lahin_dr VALUES (1, 42);
            INSERT INTO dr VALUES (42, 700);");
        assert_eq!(leveys_pisteelle(&con, 1), 3.5, "varalähde Digiroadin puolikas");
        let lahde: String = con.query_row("SELECT lahde FROM leveys_suu_ryhma", [], |r| r.get(0)).unwrap();
        assert_eq!(lahde, "digiroad");
    }

    /// Digiroad-viivan valinta (lahin_dr): samanniminen ensin, kun molemmilla on nimi ja se on SADE_M:n sisällä.
    /// Johdettu koordinaattori 14.12.2026: lähin Digiroad-viiva voi olla toisen tien; sama nimi ensin.
    #[test]
    fn lahin_dr_valitsee_samannimisen_ensin() {
        let con = duckdb::Connection::open_in_memory().unwrap();
        con.execute_batch("LOAD spatial;
            CREATE TABLE tie (tie BIGINT, nimi VARCHAR, taso BIGINT);
            CREATE TABLE poikki (pid BIGINT, tie BIGINT, x DOUBLE, y DOUBLE);
            CREATE TABLE dr (dr_id BIGINT, nimi VARCHAR, silta_alik BIGINT, geom GEOMETRY);
            -- tie 231 'Foo': lähin dr 'Bar' 1 m, samanniminen 'Foo' 4 m -> Foo
            -- tie 5 ilman nimeä: lähin dr 'Bar' 1 m
            -- tie 6 'Baz': ei samannimistä -> lähin 'Bar'
            -- tie 7 'Qux': samannimisen 'Qux' dr 40 m, yli SADE_M (30) -> lähin 'Bar'
            INSERT INTO tie VALUES (231, 'Foo', 0), (5, NULL, 0), (6, 'Baz', 0), (7, 'Qux', 0);
            INSERT INTO poikki VALUES (1, 231, 0, 0), (2, 5, 0, 0), (3, 6, 0, 0), (4, 7, 0, 0);
            INSERT INTO dr VALUES
              (1, 'Bar', 0, ST_GeomFromText('LINESTRING(-10 1,10 1)')),
              (2, 'Foo', 0, ST_GeomFromText('LINESTRING(-10 4,10 4)')),
              (3, 'Qux', 0, ST_GeomFromText('LINESTRING(-10 40,10 40)'));").unwrap();
        con.execute_batch(&lahin_dr_sql()).unwrap();
        let valittu = |pid: i64| -> i64 { con.query_row(&format!("SELECT dr_id FROM lahin_dr WHERE pid = {pid}"), [], |r| r.get(0)).unwrap() };
        assert_eq!(valittu(1), 2, "samanniminen 4 m päässä voittaa lähimmän eri nimisen 1 m päässä");
        assert_eq!(valittu(2), 1, "tie ilman nimeä: lähin");
        assert_eq!(valittu(3), 1, "ei samannimistä: lähin");
        assert_eq!(valittu(4), 1, "samannimisen dr yli SADE_M:n ei kelpaa: lähin");
    }

    /// Tasosuodatus (lahin_dr_sql, Digiroad SILTA_ALIK, luku 4.1.5): tien 89 i15:n kaltainen sillan piste.
    /// Johdettu koordinaattori 14.12.2026.
    #[test]
    fn lahin_dr_sillan_piste_valitsee_siltalinkin() {
        let con = duckdb::Connection::open_in_memory().unwrap();
        con.execute_batch("LOAD spatial;
            CREATE TABLE tie (tie BIGINT, nimi VARCHAR, taso BIGINT);
            CREATE TABLE poikki (pid BIGINT, tie BIGINT, x DOUBLE, y DOUBLE);
            CREATE TABLE dr (dr_id BIGINT, nimi VARCHAR, silta_alik BIGINT, geom GEOMETRY);
            -- tie 89 taso 1 (silta): siltalinkki 0,195 m, alikulkulinkki 0,189 m -> siltalinkki
            INSERT INTO tie VALUES (89, NULL, 1);
            INSERT INTO poikki VALUES (1, 89, 0, 0), (2, 89, 50, 0);
            INSERT INTO dr VALUES
              (1, NULL, 1, ST_GeomFromText('LINESTRING(-10 0.195,10 0.195)')),
              (2, NULL, -1, ST_GeomFromText('LINESTRING(-10 -0.189,10 -0.189)')),
              (3, NULL, 0, ST_GeomFromText('LINESTRING(40 5,60 5)'));").unwrap();
        con.execute_batch(&lahin_dr_sql()).unwrap();
        let valittu = |pid: i64| -> i64 { con.query_row(&format!("SELECT dr_id FROM lahin_dr WHERE pid = {pid}"), [], |r| r.get(0)).unwrap() };
        assert_eq!(valittu(1), 1, "sillan pisteelle valitaan siltalinkki, vaikka alikulkulinkki on lähempänä");
        assert_eq!(valittu(2), 3, "sillan pisteen 2 lähin on maan pinnan linkki, silta-linkkiä ei ole SADE_M:n sisällä");
    }

    /// Maantason piste (taso 0): lähin on siltalinkki, toinen maantason linkki on hakusäteellä -> maantason linkki.
    #[test]
    fn lahin_dr_maantason_piste_ohittaa_siltalinkin() {
        let con = duckdb::Connection::open_in_memory().unwrap();
        con.execute_batch("LOAD spatial;
            CREATE TABLE tie (tie BIGINT, nimi VARCHAR, taso BIGINT);
            CREATE TABLE poikki (pid BIGINT, tie BIGINT, x DOUBLE, y DOUBLE);
            CREATE TABLE dr (dr_id BIGINT, nimi VARCHAR, silta_alik BIGINT, geom GEOMETRY);
            INSERT INTO tie VALUES (1, NULL, 0);
            INSERT INTO poikki VALUES (1, 1, 0, 0), (2, 1, 100, 0);
            INSERT INTO dr VALUES
              (1, NULL, 1, ST_GeomFromText('LINESTRING(-10 1,10 1)')),
              (2, NULL, 0, ST_GeomFromText('LINESTRING(-10 4,10 4)')),
              (3, NULL, 2, ST_GeomFromText('LINESTRING(90 1,110 1)'));").unwrap();
        con.execute_batch(&lahin_dr_sql()).unwrap();
        let valittu = |pid: i64| -> i64 { con.query_row(&format!("SELECT dr_id FROM lahin_dr WHERE pid = {pid}"), [], |r| r.get(0)).unwrap() };
        assert_eq!(valittu(1), 2, "maantason piste ohittaa siltalinkin, kun maantason linkki on hakusäteellä");
        assert_eq!(valittu(2), 3, "ilman maantason linkkiä siltalinkki kelpaa (kuten ennen)");
    }

    /// Ulkoreuna 30 m neliöstä reikineen (WKT). Jos `ympyra`, kehä 5–25 m (ring-viiva), jonka keskipiste on (15, 15).
    fn ulkoreuna_testi(ulkoreuna: &str, ympyra: bool) -> duckdb::Connection {
        let con = duckdb::Connection::open_in_memory().unwrap();
        con.execute_batch("LOAD spatial;
CREATE TABLE tie (taso BIGINT, ympyra BOOLEAN, geom GEOMETRY);
CREATE TABLE ulkoreuna (tie BIGINT, taso BIGINT, g GEOMETRY);").unwrap();
        con.execute_batch(&format!("INSERT INTO ulkoreuna VALUES (1, 0, ST_GeomFromText('{ulkoreuna}'))")).unwrap();
        if ympyra {
            con.execute_batch("INSERT INTO tie VALUES (0, true, ST_GeomFromText('LINESTRING(5 5,25 5,25 25,5 25,5 5)'))").unwrap();
        }
        con
    }

    const KESKISAAREKE: &str = "POLYGON((0 0,30 0,30 30,0 30,0 0),(10 10,20 10,20 20,10 20,10 10))";
    const KESKISAAREKE_JA_RAKO: &str = "POLYGON((0 0,30 0,30 30,0 30,0 0),(10 10,20 10,20 20,10 20,10 10),(6 6,8 6,8 8,6 8,6 6))";
    const RAKO_VAIN: &str = "POLYGON((0 0,30 0,30 30,0 30,0 0),(6 6,8 6,8 8,6 8,6 6))";
    /// Ajoradan rako: 0,4 × 10 m reikä kahden rinnakkaisen nelikulmion välissä. Keskiviivat ovat kaksi rinnakkaista viivaa,
    /// eivät muodosta pintaa, joka sisältää reiän, joten reikä täytetään.
    const AJORATA_RAKO: &str = "POLYGON((0 0,30 0,30 30,0 30,0 0),(14.8 10,15.2 10,15.2 20,14.8 20,14.8 10))";

    /// Kortteli: neljä katua kehänä (30 m neliö), keskellä iso reikä. Keskiviivat muodostavat 20 m neliön, jonka sisällä on reikä.
    #[test]
    fn kortteli_reika_sailyy() {
        let con = ulkoreuna_testi(KESKISAAREKE, false);
        con.execute_batch("INSERT INTO tie VALUES (0, false, ST_GeomFromText('LINESTRING(5 5,25 5)')),
            (0, false, ST_GeomFromText('LINESTRING(25 5,25 25)')), (0, false, ST_GeomFromText('LINESTRING(25 25,5 25)')),
            (0, false, ST_GeomFromText('LINESTRING(5 25,5 5)'))").unwrap();
        assert_eq!(ulkoreuna_raja(&con), (1, 0, 1, 1), "kortteli sisältää reiän pisteen, joten reikä säilyy");
        let rivit: i64 = con.query_row("SELECT count(*) FROM ulkoreuna_raja", [], |r| r.get(0)).unwrap();
        assert_eq!(rivit, 2, "ulkorengas ja säilynyt iso reikä");
        let reika: i64 = con.query_row("SELECT count(*) FROM ulkoreuna_raja WHERE ST_XMin(g) = 10", [], |r| r.get(0)).unwrap();
        assert_eq!(reika, 1, "kadun sisäreuna on olemassa");
    }

    /// Ajoradan rako: reikä ei sisällä minkään pinnan pistettä, joten se täytetään.
    #[test]
    fn ajoradan_rako_taytetaan() {
        let con = ulkoreuna_testi(AJORATA_RAKO, false);
        con.execute_batch("INSERT INTO tie VALUES (0, false, ST_GeomFromText('LINESTRING(5 0,5 30)')),
            (0, false, ST_GeomFromText('LINESTRING(25 0,25 30)'))").unwrap();
        assert_eq!(ulkoreuna_raja(&con), (1, 0, 0, 0), "reikä ei ole minkään pinnan sisällä");
        let rivit: i64 = con.query_row("SELECT count(*) FROM ulkoreuna_raja", [], |r| r.get(0)).unwrap();
        assert_eq!(rivit, 1, "reunalla on vain ulkorengas");
    }

    #[test]
    fn liikenneympyran_keskisaarekkeen_reika_sailyy() {
        let con = ulkoreuna_testi(KESKISAAREKE, true);
        assert_eq!(ulkoreuna_raja(&con), (1, 1, 0, 1), "reikä sisältää kehän keskipisteen");
        let rivit: i64 = con.query_row("SELECT count(*) FROM ulkoreuna_raja", [], |r| r.get(0)).unwrap();
        assert_eq!(rivit, 2, "ulkorengas ja säilynyt keskisaareke");
        let saareke: i64 = con.query_row("SELECT count(*) FROM ulkoreuna_raja WHERE ST_XMin(g) = 10", [], |r| r.get(0)).unwrap();
        assert_eq!(saareke, 1, "säilyneen reunan x-alku on keskisaarekkeen reunalla");
    }

    #[test]
    fn kehan_rako_taytetaan() {
        // Keskisaareke säilyy. Kehän sisällä oleva toinen reikä (6–8 m) ei sisällä kehän pinnan pistettä (15, 15), joten se täytetään.
        let con = ulkoreuna_testi(KESKISAAREKE_JA_RAKO, true);
        assert_eq!(ulkoreuna_raja(&con), (2, 1, 0, 1), "kaksi reikää, keskisaareke säilyy ja rako täytetään");
        let rivit: i64 = con.query_row("SELECT count(*) FROM ulkoreuna_raja", [], |r| r.get(0)).unwrap();
        assert_eq!(rivit, 2, "ulkorengas ja keskisaareke");
        let rako: i64 = con.query_row("SELECT count(*) FROM ulkoreuna_raja WHERE ST_XMin(g) = 6", [], |r| r.get(0)).unwrap();
        assert_eq!(rako, 0, "rako on täytetty");
    }

    #[test]
    fn kehan_rako_ilman_keskisaareketta_taytetaan() {
        // Kehä on, mutta reikä (6–8 m) ei sisällä kehän keskipistettä eikä kehän pinnan pistettä, joten se täytetään.
        let con = ulkoreuna_testi(RAKO_VAIN, true);
        assert_eq!(ulkoreuna_raja(&con), (1, 0, 0, 1), "reikä ei ole keskisaareke eikä kortteli");
        let rivit: i64 = con.query_row("SELECT count(*) FROM ulkoreuna_raja", [], |r| r.get(0)).unwrap();
        assert_eq!(rivit, 1, "vain ulkorengas");
    }

    /// Suun testi: tiet (tie, taso, viiva) ja renkaat (tie, rengas). Poikkileikkaukset, palat ja suu-SQL kuten reunaaanestys.
    /// Palauttaa suupisteet (x, y, puoli).
    fn suu_testi(tiet: &[(i64, i64, Vec<(f64, f64)>)], renkaat: &[(i64, i64)]) -> Vec<(f64, f64, String)> {
        let con = duckdb::Connection::open_in_memory().unwrap();
        con.execute_batch("LOAD spatial;
CREATE TABLE tie (tie BIGINT, taso BIGINT, geom GEOMETRY);
CREATE TABLE tie_rengas (tie BIGINT, rengas BIGINT);
CREATE TABLE poikki (pid BIGINT, tie BIGINT, i BIGINT, puoli VARCHAR, x DOUBLE, y DOUBLE, nx DOUBLE, ny DOUBLE);
CREATE TABLE pala_paate (pid BIGINT, x DOUBLE, y DOUBLE, haara BOOLEAN);
CREATE TABLE solmu_suu (pid BIGINT);").unwrap();
        let geometriat: Vec<(i64, Vec<(f64, f64)>)> = tiet.iter().map(|(_, taso, c)| (*taso, c.clone())).collect();
        let joukko = solmu_joukko(&solmut_asteesta(&geometriat));
        let haarat = solmu_joukko(&haarautumat_asteesta(&geometriat));
        let mut pid = 0i64;
        for (t, taso, c) in tiet {
            let wkt = format!("LINESTRING({})", c.iter().map(|(x, y)| format!("{x} {y}")).collect::<Vec<_>>().join(","));
            con.execute("INSERT INTO tie VALUES (?, ?, ST_GeomFromText(?))", duckdb::params![*t, *taso, wkt]).unwrap();
            for &(tr, r) in renkaat { if tr == *t { con.execute("INSERT INTO tie_rengas VALUES (?, ?)", duckdb::params![tr, r]).unwrap(); } }
            let sol = solmut_viivalla(c, *taso, &joukko);
            for (i, x, y, nx, ny, s) in poikkileikkaukset(c) {
                for (puoli, sx) in [("oikea", 1.0), ("vasen", -1.0)] {
                    let (ux, uy) = (nx * sx, ny * sx);
                    con.execute("INSERT INTO poikki VALUES (?, ?, ?, ?, ?, ?, ?, ?)", duckdb::params![pid, *t, i as i64, puoli, x, y, ux, uy]).unwrap();
                    for (px, py) in palan_paatteet(&sol, s) {
                        let haara = haarat.contains(&(*taso, px.to_bits(), py.to_bits()));
                        con.execute("INSERT INTO pala_paate VALUES (?, ?, ?, ?)", duckdb::params![pid, px, py, haara]).unwrap();
                    }
                    pid += 1;
                }
            }
        }
        con.execute_batch(&suu_sql()).unwrap();
        let mut st = con.prepare("SELECT p.x, p.y, p.puoli FROM poikki p JOIN suu s USING (pid)").unwrap();
        st.query_map([], |r| Ok((r.get::<_, f64>(0)?, r.get::<_, f64>(1)?, r.get::<_, String>(2)?))).unwrap().map(|x| x.unwrap()).collect()
    }

    #[test]
    fn rinnakkainen_ajorata_1_1_liitoksen_kautta_ei_ole_suu() {
        // Tie 1 kulkee x-akselilla. Ajorata 2 kulkee 10 m pohjoisessa ja liittyy tiehen 1 päässä (100, 0), 1+1-liitoksessa.
        // Liitos on rivin 125 risteys, mutta ei haarautuma (aste 2). Tie 1 on yhtenä palana 0..100, jonka pää on (100, 0).
        // Säde pisteistä x 50..90 osuu ajoradaan 2, mutta ajorata 2 kulkee vain 1+1-liitoksen kautta, joten ei suu.
        let suut = suu_testi(&[(1, 0, vec![(0.0, 0.0), (100.0, 0.0)]), (2, 0, vec![(50.0, 10.0), (90.0, 10.0), (100.0, 0.0)])], &[]);
        assert!(!suut.iter().any(|(x, y, p)| *x == 60.0 && *y == 0.0 && p == "vasen"), "1+1-liitoksen kautta kulkeva tie ei ole säteen suu: {suut:?}");
        assert!(suut.is_empty(), "ei suupisteitä ilman haarautumaa: {suut:?}");
    }

    #[test]
    fn saede_osuu_tiehen_joka_kulkee_palan_paan_solmun_kautta() {
        // Tie 1 kulkee x-akselilla, solmu (20, 0) on tien 2 ja tien 3 kohtaaminen. Tie 3 kulkee solmun kautta V-muotona.
        // Pisteen (30, 0) palan pää on (20, 0), ja pohjoinen säde osuu tiehen 3 pisteessä (30, 10), joka kulkee solmun kautta.
        let suut = suu_testi(&[(1, 0, vec![(0.0, 0.0), (20.0, 0.0), (100.0, 0.0)]), (2, 0, vec![(20.0, 0.0), (20.0, 30.0)]),
                               (3, 0, vec![(40.0, 20.0), (20.0, 0.0), (0.0, 20.0)])], &[]);
        assert!(suut.iter().any(|(x, y, p)| *x == 30.0 && *y == 0.0 && p == "vasen"), "osuma tiehen, joka kulkee solmun kautta, on suu: {suut:?}");
    }

    #[test]
    fn saede_osuu_tiehen_joka_ei_kulje_solmun_kautta_ei_ole_suu() {
        // Sama risteys (20, 0), mutta tie 3 ei kulje sen kautta. Pisteen (50, 0) palan pää on (20, 0), ja pohjoinen säde
        // osuu tiehen 3 pisteessä (50, 20). Tie 3 ei ole palan pään solmun kautta, joten piste ei ole suu.
        let suut = suu_testi(&[(1, 0, vec![(0.0, 0.0), (20.0, 0.0), (100.0, 0.0)]), (2, 0, vec![(20.0, 0.0), (20.0, 30.0)]),
                               (3, 0, vec![(40.0, 20.0), (60.0, 20.0)])], &[]);
        assert!(!suut.iter().any(|(x, y, p)| *x == 50.0 && *y == 0.0 && p == "vasen"), "osuma tiehen ilman solmua ei ole suu: {suut:?}");
    }

    #[test]
    fn t_risteyksen_sivutie_on_suu_palan_paassa() {
        // Tie 1 kulkee x-akselilla ja sen välipisteenä on solmu (20, 0). Sivutie 2 alkaa solmusta ja kulkee vinosti pohjoiseen.
        // Piste (14, 0) on palassa, jonka loppu on solmussa (20, 0). Pohjoinen säde osuu sivutiehen pisteessä (14, 18).
        let suut = suu_testi(&[(1, 0, vec![(0.0, 0.0), (20.0, 0.0), (100.0, 0.0)]), (2, 0, vec![(20.0, 0.0), (10.0, 30.0)])], &[]);
        assert!(suut.iter().any(|(x, y, p)| *x == 14.0 && *y == 0.0 && p == "vasen"), "T-risteyksen sivutie on suu: {suut:?}");
    }

    #[test]
    fn liikenneympyran_vastakkainen_kehapala_ei_ole_suu() {
        // Kehä 5–25 m on kahdessa palassa (tie 1 ja 2, rengas 1). Solmu (25, 25) on haaran (tie 3) kohdalla, joten tie 1:n
        // pisteen (15, 5) palan loppu on solmussa ja tie 2 kulkee sen kautta. Pohjoinen säde osuu tie 2:een saarekkeen yli.
        let a = (1, 0, vec![(5.0, 5.0), (25.0, 5.0), (25.0, 25.0)]);
        let b = (2, 0, vec![(25.0, 25.0), (5.0, 25.0), (5.0, 5.0)]);
        let haara = (3, 0, vec![(25.0, 25.0), (40.0, 40.0)]);
        let osuu = |s: &Vec<(f64, f64, String)>| s.iter().any(|(x, y, p)| *x == 15.0 && *y == 5.0 && p == "vasen");
        let ilman = suu_testi(&[a.clone(), b.clone(), haara.clone()], &[]);
        assert!(osuu(&ilman), "ilman kehäehtoa osuma kelpaisi: {ilman:?}");
        let kehassa = suu_testi(&[a, b, haara], &[(1, 1), (2, 1)]);
        assert!(!osuu(&kehassa), "saman kehän pala ei ole suu: {kehassa:?}");
    }

    #[test]
    fn geojson_koordinaatti_jasentyy_kuten_str_parse() {
        // Todellinen 00430-koordinaatti viiva-osm-tie.geojson:sta. Ilman float_roundtrip-ominaisuutta serde_json
        // antaa tästä 1 ulp:n eron str::parse::<f64>-tulokseen.
        let teksti = "[383339.02691089164,6681674.071331134997308]";
        let v: serde_json::Value = serde_json::from_str(teksti).unwrap();
        let x = v[0].as_f64().unwrap();
        let y = v[1].as_f64().unwrap();
        assert_eq!(x, "383339.02691089164".parse::<f64>().unwrap(), "x: serde_json {x:?}");
        assert_eq!(y, "6681674.071331134997308".parse::<f64>().unwrap(), "y: serde_json {y:?}");
    }
}
