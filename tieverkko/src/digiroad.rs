//! Digiroad tieverkon rakennuksessa, issue 42. Siirto aiemman Python-rakennuksen build-network.py riveistä
//! 179-259 ja 342-376 sekä out-silmukan match-kutsujen ympäristöstä. Lähdekoodi on totuus,
//! spec tietomalli.md osiot Nopeusrajoitus ja Segmenttien rakennussäännöt.
//!
//! Rajapinta rungolle. Koordinaatit ovat ETRS-TM35FIN-metrejä f64-pareina, tagit HashMap<String, String>.
//! Funktiot vastaavat Pythonin funktioita yksi yhteen:
//!
//! - `area_box(Bbox) -> Bbox`: kunnan rajaava suorakulmio ja 100 m reunus, Pythonin `areas.append(box(...))`.
//! - `select_links(raw, &areas) -> Links`: Digiroad-linkit, jotka leikkaavat jotain suorakulmiota,
//!   ensimmäinen saman LINK_ID:n rivi syötejärjestyksessä (ORDER BY OGC_FID), Pythonin `links`.
//! - `linear(rows, &links) -> HashMap<String, Vec<R>>`: lineaarisesti sijoitetut rivit linkeittäin,
//!   Pythonin `linear`. LEV-rivi on `LevRow`, NOP-rivi `NopRow`.
//! - `speed_areas(&links, &nop, &signs) -> HashMap<String, i64>`: nopeusrajoitusalueen linkit merkeistä
//!   C34 ja C35, Pythonin `AREA`. Merkit syötejärjestyksessä (ORDER BY OGC_FID).
//! - `whole_bearing(a, b) -> f64`: suunta asteina pohjoisesta myötäpäivään.
//! - `LinkIndex::new(&links)` ja `match_piece(&index, &links, &coords, &tags) -> Option<Match>`:
//!   Pythonin `tree` ja `match`. Kutsutaan vain, kun palan pituus on yli 0.
//! - `at(&rows, m) -> Vec<&R>`: rivit, joiden väli osuu linkin kohtaan m 0,5 m toleranssilla.
//! - `width_at(&lev, &Match) -> Option<i64>`: palan leveys, out-silmukan `width`.
//! - `node_areas(&pieces, &matches, &area) -> HashMap<i64, i64>`: Pythonin `NODE_AREA`; pieces ovat
//!   (alkusolmu, loppusolmu) samassa järjestyksessä kuin matches.
//! - `digiroad_oneway(&links, &Match) -> Option<i8>`: ajosuunta Digiroadista, kun OSM:n oneway on 0.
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bbox {
    pub minx: f64,
    pub miny: f64,
    pub maxx: f64,
    pub maxy: f64,
}

#[derive(Clone, Debug)]
pub struct Link {
    pub id: String,
    pub coords: Vec<Xy>,
    pub ajosuunta: i64,
    pub linkkityyppi: i64,
    pub tienimi: Option<String>,
}

/// Valitut linkit syötejärjestyksessä ja hakemisto LINK_ID:stä.
#[derive(Default)]
pub struct Links {
    pub list: Vec<Link>,
    pub by_id: HashMap<String, usize>,
}
impl Links {
    pub fn get(&self, id: &str) -> Option<&Link> {
        self.by_id.get(id).map(|&i| &self.list[i])
    }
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

fn bbox_of(c: &[Xy]) -> Bbox {
    let mut b = Bbox { minx: f64::INFINITY, miny: f64::INFINITY, maxx: f64::NEG_INFINITY, maxy: f64::NEG_INFINITY };
    for &(x, y) in c {
        b.minx = b.minx.min(x);
        b.miny = b.miny.min(y);
        b.maxx = b.maxx.max(x);
        b.maxy = b.maxy.max(y);
    }
    b
}
fn inside(b: &Bbox, p: Xy) -> bool {
    p.0 >= b.minx && p.0 <= b.maxx && p.1 >= b.miny && p.1 <= b.maxy
}
fn orient(a: Xy, b: Xy, c: Xy) -> f64 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}
fn on_seg(a: Xy, b: Xy, p: Xy) -> bool {
    p.0 >= a.0.min(b.0) && p.0 <= a.0.max(b.0) && p.1 >= a.1.min(b.1) && p.1 <= a.1.max(b.1)
}
fn segs_cross(p1: Xy, p2: Xy, q1: Xy, q2: Xy) -> bool {
    let (d1, d2, d3, d4) = (orient(q1, q2, p1), orient(q1, q2, p2), orient(p1, p2, q1), orient(p1, p2, q2));
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0)) {
        return true;
    }
    (d1 == 0.0 && on_seg(q1, q2, p1))
        || (d2 == 0.0 && on_seg(q1, q2, p2))
        || (d3 == 0.0 && on_seg(p1, p2, q1))
        || (d4 == 0.0 && on_seg(p1, p2, q2))
}
/// Shapelyn LineString.intersects(box): viivan osa suorakulmion sisällä tai reunalla.
pub fn line_intersects_box(c: &[Xy], b: &Bbox) -> bool {
    let lb = bbox_of(c);
    if lb.maxx < b.minx || lb.minx > b.maxx || lb.maxy < b.miny || lb.miny > b.maxy {
        return false;
    }
    if c.iter().any(|&p| inside(b, p)) {
        return true;
    }
    let corners = [(b.minx, b.miny), (b.maxx, b.miny), (b.maxx, b.maxy), (b.minx, b.maxy)];
    c.windows(2).any(|w| (0..4).any(|k| segs_cross(w[0], w[1], corners[k], corners[(k + 1) % 4])))
}

// --- Digiroad-linkit ---

/// Kunnan rajaava suorakulmio ja 100 m reunus.
pub fn area_box(e: Bbox) -> Bbox {
    Bbox { minx: e.minx - 100.0, miny: e.miny - 100.0, maxx: e.maxx + 100.0, maxy: e.maxy + 100.0 }
}

/// Linkit, jotka leikkaavat jotain aluetta; saman LINK_ID:n ensimmäinen rivi.
pub fn select_links<I: IntoIterator<Item = Link>>(raw: I, areas: &[Bbox]) -> Links {
    let mut out = Links::default();
    for l in raw {
        if out.by_id.contains_key(&l.id) {
            continue;
        }
        if areas.iter().any(|a| line_intersects_box(&l.coords, a)) {
            out.by_id.insert(l.id.clone(), out.list.len());
            out.list.push(l);
        }
    }
    out
}

/// Lineaarisesti sijoitetut rivit linkeittäin, vain valituille linkeille.
pub fn linear<R, I: IntoIterator<Item = (String, R)>>(rows: I, links: &Links) -> HashMap<String, Vec<R>> {
    let mut out: HashMap<String, Vec<R>> = HashMap::new();
    for (id, r) in rows {
        if links.contains(&id) {
            out.entry(id).or_default().push(r);
        }
    }
    out
}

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
pub fn speed_areas(links: &Links, nop: &HashMap<String, Vec<NopRow>>, signs: &[Sign]) -> HashMap<String, i64> {
    let signs: Vec<&Sign> = signs.iter().filter(|s| links.contains(&s.link_id)).collect();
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
    let c35: HashSet<&str> = signs.iter().filter(|s| s.tyyppi == "C35").map(|s| s.link_id.as_str()).collect();
    let mut c34: HashMap<&str, HashSet<i64>> = HashMap::new();
    for s in &signs {
        if s.tyyppi == "C34" {
            if let Some(v) = parse(s) {
                c34.entry(s.link_id.as_str()).or_default().insert(v);
            }
        }
    }
    let mut area = HashMap::new();
    let empty = HashSet::new();
    for s in &signs {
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
            area.insert(links.list[n].id.clone(), v);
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

/// Ruudukkohakemisto linkkien rajaaville suorakulmioille, Pythonin STRtree.
pub struct LinkIndex {
    cell: f64,
    grid: HashMap<(i64, i64), Vec<usize>>,
    boxes: Vec<Bbox>,
}
impl LinkIndex {
    pub fn new(links: &Links) -> Self {
        let cell = 100.0;
        let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        let boxes: Vec<Bbox> = links.list.iter().map(|l| bbox_of(&l.coords)).collect();
        for (i, b) in boxes.iter().enumerate() {
            for gx in (b.minx / cell).floor() as i64..=(b.maxx / cell).floor() as i64 {
                for gy in (b.miny / cell).floor() as i64..=(b.maxy / cell).floor() as i64 {
                    grid.entry((gx, gy)).or_default().push(i);
                }
            }
        }
        LinkIndex { cell, grid, boxes }
    }
    /// Linkit, joiden rajaava suorakulmio leikkaa annetun, nousevassa järjestyksessä.
    pub fn query(&self, q: &Bbox) -> Vec<usize> {
        let mut out = Vec::new();
        for gx in (q.minx / self.cell).floor() as i64..=(q.maxx / self.cell).floor() as i64 {
            for gy in (q.miny / self.cell).floor() as i64..=(q.maxy / self.cell).floor() as i64 {
                if let Some(v) = self.grid.get(&(gx, gy)) {
                    out.extend(v.iter().copied().filter(|&i| {
                        let b = &self.boxes[i];
                        !(b.maxx < q.minx || b.minx > q.maxx || b.maxy < q.miny || b.miny > q.maxy)
                    }));
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// OSM-palan liitos Digiroad-linkkiin, Pythonin match. Lähin linkki enintään TOL_M päässä palan
/// keskipisteestä, oikeaa tyyppiä ja suuntaero enintään BEARING_DEG; palvelutie vain samalla nimellä.
pub fn match_piece(index: &LinkIndex, links: &Links, g: &[Xy], t: &HashMap<String, String>) -> Option<Match> {
    let h = t.get("highway").map(String::as_str).unwrap_or("");
    let types: &[i64] = if is_vehicle(h) { &VEH_TYPES } else if is_nonmotor(h) { &NONMOTOR_TYPES } else { &[] };
    let (a, b) = (g[0], *g.last().unwrap());
    let mid = interpolate(g, 0.5 * length(g));
    let sb = whole_bearing(a, b);
    let q = Bbox { minx: mid.0 - TOL_M, miny: mid.1 - TOL_M, maxx: mid.0 + TOL_M, maxy: mid.1 + TOL_M };
    let mut best: Option<Match> = None;
    for i in index.query(&q) {
        let l = &links.list[i];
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
            best = Some(Match { link_id: l.id.clone(), dist: dd, m, agree: diff < 90.0 });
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
/// myöhempi pala korvaa aiemman.
pub fn node_areas(pieces: &[(i64, i64)], matches: &[Option<Match>], area: &HashMap<String, i64>) -> HashMap<i64, i64> {
    let mut out = HashMap::new();
    for (&(s, e), mt) in pieces.iter().zip(matches) {
        if let Some(v) = mt.as_ref().and_then(|m| area.get(&m.link_id)) {
            out.insert(s, *v);
            out.insert(e, *v);
        }
    }
    out
}

/// Ajosuunta Digiroadista, kun OSM:n oneway on 0: 1 OSM-järjestykseen, -1 vastaan, None ei rajoitusta.
pub fn digiroad_oneway(links: &Links, mt: &Match) -> Option<i8> {
    match links.get(&mt.link_id)?.ajosuunta {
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
    } else {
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
        select_links(raw, &[Bbox { minx: -1e9, miny: -1e9, maxx: 1e9, maxy: 1e9 }])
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
    fn liittymaton_tie_saa_alueen_arvon_solmusta() {
        let nop = HashMap::new();
        assert_eq!(speed_limit(None, &nop, 1, None, Some(30), "service", true), (30, "alue"));
        assert_eq!(speed_limit(None, &nop, 1, None, None, "living_street", true), (20, "laki20"));
        assert_eq!(speed_limit(None, &nop, 1, None, None, "residential", false), (80, "ulko80"));
    }

    #[test]
    fn digiroad_rajoitus_suunnan_mukaan() {
        let mt = Match { link_id: "a".into(), dist: 0.0, m: 50.0, agree: false };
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
        let idx = LinkIndex::new(&l);
        let t: HashMap<String, String> = [("highway".to_string(), "residential".to_string())].into_iter().collect();
        let m = match_piece(&idx, &l, &[(20.0, 0.0), (-20.0, 0.0)], &t).unwrap();
        assert_eq!(m.link_id, "y");
        assert!(!m.agree);
        assert_eq!(digiroad_oneway(&l, &m), None);
    }
}
