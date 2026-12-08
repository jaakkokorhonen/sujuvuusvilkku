//! Digiroad tieverkon rakennuksessa, issue 42. Siirto aiemman Python-rakennuksen build-network.py riveistä
//! 179-259 ja 342-376 sekä out-silmukan match-kutsujen ympäristöstä. Lähdekoodi on totuus,
//! spec tietomalli.md osiot Nopeusrajoitus ja Segmenttien rakennussäännöt.
//!
//! Rajapinta rungolle. Koordinaatit ovat ETRS-TM35FIN-metrejä f64-pareina, tagit HashMap<String, String>.
//! Funktiot vastaavat Pythonin funktioita yksi yhteen:
//!
//! - Linkkien valinta (Pythonin `links`) ja lineaaristen rivien liitos linkkeihin (Pythonin `linear`) ovat SQL:ää
//!   muistikannassa, drload.rs taulut dr_valittu, dr_valittu_leveys, dr_valittu_nopeus ja dr_valittu_merkki.
//! - `speed_areas(&links, &nop, &signs) -> HashMap<String, i64>`: nopeusrajoitusalueen linkit merkeistä
//!   C34 ja C35, Pythonin `AREA`. Merkit syötejärjestyksessä (ORDER BY OGC_FID).
//! - `whole_bearing(a, b) -> f64`: suunta asteina pohjoisesta myötäpäivään.
//! - `match_piece(ehdokaslinkit, &coords, &tags) -> Option<Match>`: ehdokkaat SQL:n tilaliitoksesta,
//!   Pythonin `tree` ja `match`. Kutsutaan vain, kun palan pituus on yli 0.
//! - `at(&rows, m) -> Vec<&R>`: rivit, joiden väli osuu linkin kohtaan m 0,5 m toleranssilla.
//! - `width_at(&lev, &Match) -> Option<i64>`: palan leveys, out-silmukan `width`.
//! - `node_areas(&pieces, &matches, &area) -> HashMap<i64, i64>`: Pythonin `NODE_AREA`; pieces ovat
//!   (alkusolmu, loppusolmu) samassa järjestyksessä kuin matches.
//! - `digiroad_oneway(&Match) -> Option<i8>`: ajosuunta Digiroadista, kun OSM:n oneway on 0.
//! - `speed_limit(...) -> (i64, &'static str)`: emitin nopeusrajoitus ja lähde. Kutsutaan vain, kun
//!   segmentin laji ei ole shoulder, rakennettu puuttuu ja highway on ajoneuvotie (`VEHICLE`).
//!   Taajaman tieto `mid_in_taajama` on palan keskipiste taajama-alueella, jonka runko laskee.

use std::collections::{HashMap, HashSet};

pub type Xy = (f64, f64);

pub const TOL_M: f64 = 8.0;
pub const BEARING_DEG: f64 = 30.0;
/// Digiroad LINKKITYYP, autotiet.
pub const VEH_TYPES: [i64; 10] = [1, 2, 3, 4, 5, 6, 7, 10, 11, 12];
/// Pyörätie tai yhdistetty, jalankulkualue.
pub const NONMOTOR_TYPES: [i64; 2] = [8, 9];
pub const VEHICLE: [&str; 17] = [
    "motorway", "trunk", "primary", "secondary", "tertiary", "unclassified", "residential", "road", "service",
    "living_street", "motorway_link", "trunk_link", "primary_link", "secondary_link", "tertiary_link",
    "winter_road", "ice_road",
];
pub const NONMOTOR: [&str; 9] = ["footway", "cycleway", "path", "pedestrian", "steps", "track", "bridleway", "crossing", "platform"];

pub fn is_vehicle(h: &str) -> bool {
    VEHICLE.contains(&h)
}
pub fn is_nonmotor(h: &str) -> bool {
    NONMOTOR.contains(&h)
}

#[derive(Clone, Debug)]
pub struct Link {
    pub id: String,
    pub coords: Vec<Xy>,
    pub ajosuunta: i64,
    pub linkkityyppi: i64,
    pub tienimi: Option<String>,
}

/// Nopeusrajoitusalueen läpikäynnin linkit (drload.rs dr_alue_linkki) syötejärjestyksessä ja hakemisto LINK_ID:stä.
#[derive(Default)]
pub struct Links {
    pub list: Vec<Link>,
    pub by_id: HashMap<String, usize>,
}
impl Links {
    pub fn contains(&self, id: &str) -> bool {
        self.by_id.contains_key(id)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LevRow {
    pub alku_m: f64,
    pub loppu_m: f64,
    pub arvo: Option<i64>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct NopRow {
    pub alku_m: f64,
    pub loppu_m: f64,
    pub vaik_suunt: Option<i64>,
    pub arvo: Option<i64>,
}
pub trait Span {
    fn span(&self) -> (f64, f64);
}
impl Span for LevRow {
    fn span(&self) -> (f64, f64) {
        (self.alku_m, self.loppu_m)
    }
}
impl Span for NopRow {
    fn span(&self) -> (f64, f64) {
        (self.alku_m, self.loppu_m)
    }
}

#[derive(Clone, Debug)]
pub struct Sign {
    pub link_id: String,
    pub tyyppi: String,
    pub arvo: Option<String>,
    pub liiksuunta: Option<i64>,
}

/// Pythonin match-tulos (LINK_ID, etäisyys, kohta linkillä m, samansuuntainen).
#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    pub link_id: String,
    pub dist: f64,
    pub m: f64,
    pub agree: bool,
    /// Valitun linkin AJOSUUNTA, jotta ajosuunta ei vaadi linkkiä muistiin.
    pub ajosuunta: i64,
}

// --- viivageometria, GEOSin LengthIndexedLine ja Distance samoin laskentajärjestyksin ---

fn seg_len(a: Xy, b: Xy) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    (dx * dx + dy * dy).sqrt()
}
pub fn length(c: &[Xy]) -> f64 {
    c.windows(2).map(|w| seg_len(w[0], w[1])).sum()
}
/// Shapelyn interpolate: piste matkan d kohdalla, rajattuna viivalle.
pub fn interpolate(c: &[Xy], d: f64) -> Xy {
    if d <= 0.0 {
        return c[0];
    }
    let mut cum = 0.0;
    for w in c.windows(2) {
        let l = seg_len(w[0], w[1]);
        if cum + l >= d && l > 0.0 {
            let f = (d - cum) / l;
            return (w[0].0 + f * (w[1].0 - w[0].0), w[0].1 + f * (w[1].1 - w[0].1));
        }
        cum += l;
    }
    *c.last().unwrap()
}
fn proj_factor(p: Xy, a: Xy, b: Xy) -> f64 {
    if a == b {
        return 0.0;
    }
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let r = ((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy);
    r.clamp(0.0, 1.0)
}
fn pt_seg_dist(p: Xy, a: Xy, b: Xy) -> f64 {
    if a == b {
        return seg_len(p, a);
    }
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let r = ((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2;
    if r <= 0.0 {
        return seg_len(p, a);
    }
    if r >= 1.0 {
        return seg_len(p, b);
    }
    let s = ((a.1 - p.1) * dx - (a.0 - p.0) * dy) / len2;
    s.abs() * len2.sqrt()
}
/// Shapelyn distance viivalta pisteeseen.
pub fn distance(c: &[Xy], p: Xy) -> f64 {
    if c.len() == 1 {
        return seg_len(c[0], p);
    }
    c.windows(2).map(|w| pt_seg_dist(p, w[0], w[1])).fold(f64::INFINITY, f64::min)
}
/// Shapelyn project: lähimmän pisteen matka viivan alusta.
pub fn project(c: &[Xy], p: Xy) -> f64 {
    let mut best = f64::INFINITY;
    let mut res = 0.0;
    let mut cum = 0.0;
    for w in c.windows(2) {
        let f = proj_factor(p, w[0], w[1]);
        let q = (w[0].0 + f * (w[1].0 - w[0].0), w[0].1 + f * (w[1].1 - w[0].1));
        let d = seg_len(q, p);
        let l = seg_len(w[0], w[1]);
        if d < best {
            best = d;
            res = cum + f * l;
        }
        cum += l;
    }
    res
}

// Linkkien valinta kuntien suorakulmioilla ja lineaaristen rivien liitos linkkeihin ovat SQL:ää, drload.rs.

/// Pythonin round(x, 1) merkkijonona; Rustin muotoilu pyöristää tarkasta desimaaliarvosta kuten Python.
fn key(p: Xy) -> (String, String) {
    (fmt1(p.0), fmt1(p.1))
}
fn fmt1(x: f64) -> String {
    let s = format!("{:.1}", x);
    if s == "-0.0" { "0.0".into() } else { s }
}

/// Nopeusrajoitusalueet merkeistä C34 ja C35, tietomalli.md Nopeusrajoitus. LIIKSUUNTA 4 kohti
/// linkin loppua, muut kohti alkua. Palauttaa linkin arvon; myöhempi merkki korvaa aiemman.
#[cfg(test)]
pub fn speed_areas(links: &Links, nop: &HashMap<String, Vec<NopRow>>, signs: &[Sign]) -> HashMap<String, i64> {
    speed_areas_lahde(links, nop, signs).into_iter().map(|(k, (v, _))| (k, v)).collect()
}

/// Kuten speed_areas, mutta arvon lisäksi lähtömerkin indeksi syötteessä `signs`.
pub fn speed_areas_lahde(links: &Links, nop: &HashMap<String, Vec<NopRow>>, signs: &[Sign]) -> HashMap<String, (i64, usize)> {
    let signs: Vec<(usize, &Sign)> = signs.iter().enumerate().filter(|(_, s)| links.contains(&s.link_id)).collect();
    let mut val: HashMap<&str, HashSet<i64>> = HashMap::new();
    for (lid, rows) in nop {
        let e = val.entry(lid.as_str()).or_default();
        for r in rows {
            if let Some(a) = r.arvo {
                e.insert(a);
            }
        }
    }
    let mut at_: HashMap<(String, String), Vec<usize>> = HashMap::new();
    for (i, l) in links.list.iter().enumerate() {
        at_.entry(key(l.coords[0])).or_default().push(i);
        at_.entry(key(*l.coords.last().unwrap())).or_default().push(i);
    }
    let parse = |s: &Sign| -> Option<i64> {
        s.arvo.as_deref().filter(|a| !a.is_empty()).map(|a| a.parse::<i64>().expect("C34 ARVO kokonaisluku"))
    };
    let c35: HashSet<&str> = signs.iter().filter(|(_, s)| s.tyyppi == "C35").map(|(_, s)| s.link_id.as_str()).collect();
    let mut c34: HashMap<&str, HashSet<i64>> = HashMap::new();
    for (_, s) in &signs {
        if s.tyyppi == "C34" {
            if let Some(v) = parse(s) {
                c34.entry(s.link_id.as_str()).or_default().insert(v);
            }
        }
    }
    let mut area = HashMap::new();
    let empty = HashSet::new();
    for &(si, s) in &signs {
        if s.tyyppi != "C34" {
            continue;
        }
        let Some(v) = parse(s) else { continue };
        let l0 = links.by_id[&s.link_id];
        let c = &links.list[l0].coords;
        let mut seen: HashSet<usize> = HashSet::from([l0]);
        let mut q = vec![if s.liiksuunta == Some(4) { *c.last().unwrap() } else { c[0] }];
        while let Some(e) = q.pop() {
            let ke = key(e);
            for &n in at_.get(&ke).map(|v| v.as_slice()).unwrap_or(&[]) {
                let nid = links.list[n].id.as_str();
                if seen.contains(&n) || !val.get(nid).unwrap_or(&empty).contains(&v) {
                    continue;
                }
                seen.insert(n);
                let c34n = c34.get(nid).unwrap_or(&empty);
                if c35.contains(nid) || (!c34n.is_empty() && !c34n.contains(&v)) {
                    continue;
                }
                let cc = &links.list[n].coords;
                q.push(if key(cc[0]) == ke { *cc.last().unwrap() } else { cc[0] });
            }
        }
        for n in seen {
            area.insert(links.list[n].id.clone(), (v, si));
        }
    }
    area
}

pub fn whole_bearing(a: Xy, b: Xy) -> f64 {
    (b.0 - a.0).atan2(b.1 - a.1).to_degrees().rem_euclid(360.0)
}
/// Pythonin (x + 180) % 360 - 180, jonka jakojäännös on jakajan merkkinen.
fn pymod(a: f64, b: f64) -> f64 {
    let r = a % b;
    if r != 0.0 && (r < 0.0) != (b < 0.0) { r + b } else { r }
}

/// Palan keskipiste, josta liitoksen ehdokkaat haetaan.
pub fn midpoint(g: &[Xy]) -> Xy {
    interpolate(g, 0.5 * length(g))
}

/// OSM-palan liitos Digiroad-linkkiin, Pythonin match. Ehdokkaat ovat linkkejä dr_valittu-järjestyksessä;
/// drload.rs lukee kannasta vain SQL:n varmasti valitseman linkin tai epävarman palan ehdokkaat taulusta
/// pala_linkki_ehdokas. Valinta on geometrinen: lähin linkki enintään TOL_M päässä palan keskipisteestä,
/// oikeaa tyyppiä ja suuntaero enintään BEARING_DEG; palvelutie vain samalla nimellä. Tasatilanteessa ensimmäinen ehdokas.
pub fn match_piece<'a, I: IntoIterator<Item = &'a Link>>(cands: I, g: &[Xy], t: &HashMap<String, String>) -> Option<Match> {
    let h = t.get("highway").map(String::as_str).unwrap_or("");
    let types: &[i64] = if is_vehicle(h) { &VEH_TYPES } else if is_nonmotor(h) { &NONMOTOR_TYPES } else { &[] };
    let (a, b) = (g[0], *g.last().unwrap());
    let mid = midpoint(g);
    let sb = whole_bearing(a, b);
    let mut best: Option<Match> = None;
    for l in cands {
        if !types.contains(&l.linkkityyppi) {
            continue;
        }
        if h == "service" {
            let name = t.get("name").map(String::as_str).unwrap_or("");
            if name.is_empty() || Some(name) != l.tienimi.as_deref() {
                continue;
            }
        }
        let lg = &l.coords;
        let dd = distance(lg, mid);
        if dd > TOL_M {
            continue;
        }
        let m = project(lg, mid);
        let (ma, mb) = (project(lg, a), project(lg, b));
        if ma == mb {
            continue;
        }
        let lb = whole_bearing(interpolate(lg, ma.min(mb)), interpolate(lg, ma.max(mb)));
        let diff = pymod(sb - lb + 180.0, 360.0) - 180.0;
        let diff = diff.abs();
        let und = diff.min(180.0 - diff);
        if und > BEARING_DEG {
            continue;
        }
        if best.as_ref().map_or(true, |bm| dd < bm.dist) {
            best = Some(Match { link_id: l.id.clone(), dist: dd, m, agree: diff < 90.0, ajosuunta: l.ajosuunta });
        }
    }
    best
}

pub fn at<R: Span>(rows: &[R], m: f64) -> Vec<&R> {
    rows.iter().filter(|r| {
        let (a, b) = r.span();
        a - 0.5 <= m && m <= b + 0.5
    }).collect()
}

/// Palan leveys senttimetreinä: ensimmäinen leveysrivi liitoskohdassa.
pub fn width_at(lev: &HashMap<String, Vec<LevRow>>, mt: &Match) -> Option<i64> {
    lev.get(&mt.link_id).and_then(|rows| at(rows, mt.m).first().and_then(|r| r.arvo))
}

/// Alueen rajoitus solmuille: aluelinkkiin liitetyn palan päätesolmut saavat alueen arvon,
/// myöhempi pala korvaa aiemman. Digiroadiin liittämättömät ajoneuvotien palat muodostavat yhtenäisiä
/// ryhmiä; ryhmä saa alueen arvon kaikkiin solmuihinsa, jos se koskettaa alueen solmuja ja niillä on
/// yksi ja sama arvo. Ryhmä, joka koskettaa kahta eri arvoa, ei saa kumpaakaan, koska alue ei etene
/// eri arvon C34:n yli. Kävely- ja pyörätiet eivät levitä arvoa.
pub fn node_areas(pieces: &[(i64, i64)], matches: &[Option<Match>], area: &HashMap<String, i64>, ajoneuvo: &[bool]) -> HashMap<i64, i64> {
    let mut out = HashMap::new();
    for (&(s, e), mt) in pieces.iter().zip(matches) {
        if let Some(v) = mt.as_ref().and_then(|m| area.get(&m.link_id)) {
            out.insert(s, *v);
            out.insert(e, *v);
        }
    }
    // Union-find liittämättömien ajoneuvopalojen solmuille.
    let mut isa: HashMap<i64, i64> = HashMap::new();
    fn juuri(isa: &mut HashMap<i64, i64>, x: i64) -> i64 {
        let mut r = x;
        while let Some(&p) = isa.get(&r) { if p == r { break; } r = p; }
        isa.insert(x, r);
        r
    }
    for (i, (&(s, e), mt)) in pieces.iter().zip(matches).enumerate() {
        if mt.is_some() || !ajoneuvo[i] { continue; }
        isa.entry(s).or_insert(s);
        isa.entry(e).or_insert(e);
        let (a, b) = (juuri(&mut isa, s), juuri(&mut isa, e));
        if a != b { isa.insert(a, b); }
    }
    let solmut: Vec<i64> = isa.keys().copied().collect();
    let mut arvot: HashMap<i64, std::collections::BTreeSet<i64>> = HashMap::new();
    let mut ryhma: Vec<(i64, i64)> = vec![];
    for n in solmut {
        let r = juuri(&mut isa, n);
        ryhma.push((n, r));
        if let Some(&v) = out.get(&n) { arvot.entry(r).or_default().insert(v); }
    }
    for (n, r) in ryhma {
        if let Some(a) = arvot.get(&r) {
            if a.len() == 1 && !out.contains_key(&n) { out.insert(n, *a.iter().next().unwrap()); }
        }
    }
    out
}

/// Ajosuunta Digiroadista, kun OSM:n oneway on 0: 1 OSM-järjestykseen, -1 vastaan, None ei rajoitusta.
pub fn digiroad_oneway(mt: &Match) -> Option<i8> {
    match mt.ajosuunta {
        4 => Some(if mt.agree { 1 } else { -1 }),
        3 => Some(if mt.agree { -1 } else { 1 }),
        _ => None,
    }
}

/// Ajoneuvotien segmentin nopeusrajoitus ja lähde. direction 1 = OSM-järjestys, -1 = vastaan.
/// Järjestys: Digiroad, nopeusrajoitusalue liittymättömälle tielle, pihakatu ja kävelykatu 20,
/// taajama 50, muuten 80.
pub fn speed_limit(
    mt: Option<&Match>,
    nop: &HashMap<String, Vec<NopRow>>,
    direction: i8,
    node_area_start: Option<i64>,
    node_area_end: Option<i64>,
    highway: &str,
    mid_in_taajama: bool,
) -> (i64, &'static str) {
    if let Some(m) = mt {
        let dirv = if direction == 1 { m.agree } else { !m.agree };
        let want = if dirv { 2 } else { 3 };
        let rows = nop.get(&m.link_id).map(|v| v.as_slice()).unwrap_or(&[]);
        if let Some(r) = at(rows, m.m).into_iter().find(|r| matches!(r.vaik_suunt, Some(1)) || r.vaik_suunt == Some(want)) {
            if let Some(lim) = r.arvo.filter(|&v| v != 0) {
                return (lim, "digiroad");
            }
        }
    } else if highway != "living_street" && highway != "pedestrian" {
        // Pihakatu ja kävelykatu: laki 43 § ja 44 § voittavat alueen arvon, kun Digiroadissa ei ole arvoa.
        let a = node_area_start.filter(|&v| v != 0).or(node_area_end.filter(|&v| v != 0));
        if let Some(v) = a {
            return (v, "alue");
        }
    }
    if highway == "living_street" || highway == "pedestrian" {
        (20, "laki20")
    } else if mid_in_taajama {
        (50, "taajama50")
    } else {
        (80, "ulko80")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn links(v: Vec<(&str, Vec<Xy>, i64, i64)>) -> Links {
        let raw = v.into_iter().map(|(id, c, aj, ty)| Link { id: id.into(), coords: c, ajosuunta: aj, linkkityyppi: ty, tienimi: None });
        let mut out = Links::default();
        for l in raw { out.by_id.insert(l.id.clone(), out.list.len()); out.list.push(l); }
        out
    }

    #[test]
    fn alue_etenee_merkin_takana_ja_pysahtyy_c35() {
        let l = links(vec![
            ("a", vec![(0.0, 0.0), (100.0, 0.0)], 2, 1),
            ("b", vec![(100.0, 0.0), (200.0, 0.0)], 2, 1),
            ("c", vec![(200.0, 0.0), (300.0, 0.0)], 2, 1),
            ("z", vec![(-100.0, 0.0), (0.0, 0.0)], 2, 1),
        ]);
        let row = |v| vec![NopRow { alku_m: 0.0, loppu_m: 100.0, vaik_suunt: Some(1), arvo: Some(v) }];
        let nop: HashMap<_, _> = [("a", 30), ("b", 30), ("c", 30), ("z", 30)].into_iter().map(|(k, v)| (k.to_string(), row(v))).collect();
        let s = |id: &str, t: &str| Sign { link_id: id.into(), tyyppi: t.into(), arvo: Some("30".into()), liiksuunta: Some(4) };
        let a = speed_areas(&l, &nop, &[s("a", "C34"), s("c", "C35")]);
        let mut k: Vec<_> = a.keys().cloned().collect();
        k.sort();
        // c saa arvon, koska se nähdään, mutta ei jatka; z on merkin edessä.
        assert_eq!(k, vec!["a", "b", "c"]);
    }

    #[test]
    fn alueen_lahde_on_myohempi_merkki() {
        let l = links(vec![("a", vec![(0.0, 0.0), (100.0, 0.0)], 2, 1), ("b", vec![(100.0, 0.0), (200.0, 0.0)], 2, 1)]);
        let row = vec![NopRow { alku_m: 0.0, loppu_m: 100.0, vaik_suunt: Some(1), arvo: Some(30) }];
        let nop: HashMap<_, _> = ["a", "b"].into_iter().map(|k| (k.to_string(), row.clone())).collect();
        let s = |id: &str| Sign { link_id: id.into(), tyyppi: "C34".into(), arvo: Some("30".into()), liiksuunta: Some(4) };
        let a = speed_areas_lahde(&l, &nop, &[s("a"), s("b")]);
        assert_eq!(a["a"], (30, 0));
        assert_eq!(a["b"], (30, 1));
    }

    #[test]
    fn liittymaton_tie_saa_alueen_arvon_solmusta() {
        let nop = HashMap::new();
        assert_eq!(speed_limit(None, &nop, 1, None, Some(30), "service", true), (30, "alue"));
        assert_eq!(speed_limit(None, &nop, 1, None, None, "living_street", true), (20, "laki20"));
        assert_eq!(speed_limit(None, &nop, 1, None, None, "residential", false), (80, "ulko80"));
    }

    #[test]
    fn digiroad_rajoitus_suunnan_mukaan() {
        let mt = Match { link_id: "a".into(), dist: 0.0, m: 50.0, agree: false, ajosuunta: 2 };
        let nop: HashMap<_, _> = [("a".to_string(), vec![
            NopRow { alku_m: 0.0, loppu_m: 100.0, vaik_suunt: Some(2), arvo: Some(60) },
            NopRow { alku_m: 0.0, loppu_m: 100.0, vaik_suunt: Some(3), arvo: Some(40) },
        ])].into_iter().collect();
        assert_eq!(speed_limit(Some(&mt), &nop, 1, None, None, "primary", true), (40, "digiroad"));
        assert_eq!(speed_limit(Some(&mt), &nop, -1, None, None, "primary", true), (60, "digiroad"));
    }

    #[test]
    fn liitos_hylkaa_poikittaisen_linkin() {
        let l = links(vec![("x", vec![(0.0, -50.0), (0.0, 50.0)], 2, 3), ("y", vec![(-50.0, 2.0), (50.0, 2.0)], 2, 3)]);

        let t: HashMap<String, String> = [("highway".to_string(), "residential".to_string())].into_iter().collect();
        let m = match_piece(&l.list, &[(20.0, 0.0), (-20.0, 0.0)], &t).unwrap();
        assert_eq!(m.link_id, "y");
        assert!(!m.agree);
        assert_eq!(digiroad_oneway(&m), None);
    }

    #[test]
    fn ajosuunta_tulee_liitoksen_tuloksesta() {
        // Linkki y on yksisuuntainen (4) mutta pala kulkee sitä vastaan, joten ajosuunta on -1 ilman linkkilistaa.
        let l = links(vec![("y", vec![(-50.0, 2.0), (50.0, 2.0)], 4, 3)]);
        let t: HashMap<String, String> = [("highway".to_string(), "residential".to_string())].into_iter().collect();
        let m = match_piece(&l.list, &[(20.0, 0.0), (-20.0, 0.0)], &t).unwrap();
        drop(l);
        assert_eq!(m.ajosuunta, 4);
        assert_eq!(digiroad_oneway(&m), Some(-1));
    }
}
