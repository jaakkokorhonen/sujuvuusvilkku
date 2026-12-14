//! Pientareet ja jalkakäytävät, rinnakkaisen jalkakäytävän tunnistus, kadun puoli,
//! Helsingin kevyen liikenteen leveys ja alueiden poikittaiset segmentit, issue 42.
//! Spec: tietomalli.md, osiot Segmenttien rakennussäännöt ja Liikkumismuodot tageista.
//! Regressionäyttö: vertailu poistetun Python-rakennuksen scripts/build-network.py tuloksiin, git-historia ennen e492da0.
//!
//! Rajapinta rungolle (main.rs):
//! - `Pientare::new(&con, &osm)` lukee jalkakäytävät ja ajoneuvotiet OSM:stä ja
//!   Helsingin alueet taulusta hki_kevytliikenne.
//! - `sidewalks(o, w, ids, width_cm, no_foot)` palauttaa `Sidewalks`: rakennettavat puolet,
//!   puoli tuntematon ja kulkeeko kävely muualla kuin ajoradalla.
//! - `hki_width(g)`: leveys metreinä alueelta, jonka sisällä on yli puolet viivasta.
//! - `street_side(g)`: kadun puoli viivan kulkusuunnassa, 1 vasen, -1 oikea, 0 ei katua.
//! - `area_rows(o)`: alueiden `area=yes` poikittaiset segmentit kumpaankin suuntaan
//!   (solmut, viiva, siirretty, tagi, kulkutavat).
//! Puhtaat funktiot ottavat koordinaatit `(f64, f64)`-pareina ETRS-TM35FIN-metreinä ja tagit
//! `HashMap<String, String>`. Ne käyttävät vain std:tä; `Pientare` liittää ne runkoon.
#![allow(unexpected_cfgs)] // pientare_vertailu: regressiovertailu ilman runkoa
use std::collections::{HashMap, HashSet};

pub type Pt = (f64, f64);
pub type Tags = HashMap<String, String>;

// Oletuksia, kalibroidaan myöhemmin, tietomalli.md, osio Oletukset, joita kalibroidaan myöhemmin.
pub const FOOT_DIST_M: f64 = 8.0;
pub const FOOT_DIST_BIG_M: f64 = 12.0;
pub const FOOT_BEARING: f64 = 20.0;
pub const FOOT_SHARE: f64 = 0.6;
pub const MAX_AREA_NODES: usize = 200;
/// Virheellinen data, Minervankatu, tietomalli.md, Poistettu virheellinen data.
pub const NO_SIDEWALK_WAYS: [i64; 1] = [8034120];

const VEHICLE: [&str; 17] = [
    "motorway", "trunk", "primary", "secondary", "tertiary", "unclassified", "residential", "road", "service",
    "living_street", "motorway_link", "trunk_link", "primary_link", "secondary_link", "tertiary_link", "winter_road", "ice_road",
];
const NONMOTOR: [&str; 9] = ["footway", "cycleway", "path", "pedestrian", "steps", "track", "bridleway", "crossing", "platform"];

pub fn is_vehicle(h: &str) -> bool {
    VEHICLE.contains(&h)
}
pub fn is_nonmotor(h: &str) -> bool {
    NONMOTOR.contains(&h)
}
fn tag<'a>(t: &'a Tags, k: &str) -> &'a str {
    t.get(k).map(|s| s.as_str()).unwrap_or("")
}
fn yes_or_designated(v: &str) -> bool {
    v == "yes" || v == "designated"
}

/// Erikseen piirretty kävelyväylä: jalkakäytävä (ei suojatie), polku, jolla foot=yes tai designated,
/// tai pyörätie, jolla ei ole foot=no tai use_sidepath (tieliikennelaki 13 § 1 mom).
pub fn is_foot_line(t: &Tags) -> bool {
    let (h, foot) = (tag(t, "highway"), tag(t, "foot"));
    (h == "footway" && tag(t, "footway") != "crossing")
        || (h == "path" && yes_or_designated(foot))
        || (h == "cycleway" && foot != "no" && foot != "use_sidepath")
}

/// OSM width metreinä: ensimmäinen sana, desimaalipilkku sallittu.
pub fn parse_width(v: Option<&String>) -> Option<f64> {
    let w: f64 = v?.replace(',', ".").split_whitespace().next()?.parse().ok()?;
    if w.is_finite() { Some(w) } else { None }
}

// ---------- geometria ----------
fn d2(a: Pt, b: Pt) -> f64 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}
pub fn length(g: &[Pt]) -> f64 {
    g.windows(2).map(|w| d2(w[0], w[1])).sum()
}
pub fn interpolate(g: &[Pt], d: f64) -> Pt {
    if d <= 0.0 {
        return g[0];
    }
    let mut tot = 0.0;
    for w in g.windows(2) {
        let s = d2(w[0], w[1]);
        if d <= tot + s && s > 0.0 {
            let f = (d - tot) / s;
            return (w[0].0 + (w[1].0 - w[0].0) * f, w[0].1 + (w[1].1 - w[0].1) * f);
        }
        tot += s;
    }
    *g.last().unwrap()
}
fn seg_proj(p: Pt, a: Pt, b: Pt) -> (f64, f64) {
    let l2 = (b.0 - a.0).powi(2) + (b.1 - a.1).powi(2);
    let r = if l2 == 0.0 { 0.0 } else { (((p.0 - a.0) * (b.0 - a.0) + (p.1 - a.1) * (b.1 - a.1)) / l2).clamp(0.0, 1.0) };
    (r, d2(p, (a.0 + r * (b.0 - a.0), a.1 + r * (b.1 - a.1))))
}
/// Lähimmän pisteen matka viivan alusta.
pub fn project(g: &[Pt], p: Pt) -> f64 {
    let (mut best, mut m, mut start) = (f64::MAX, 0.0, 0.0);
    for w in g.windows(2) {
        let s = d2(w[0], w[1]);
        let (r, d) = seg_proj(p, w[0], w[1]);
        if d < best {
            best = d;
            m = start + r * s;
        }
        start += s;
    }
    m
}
pub fn distance(g: &[Pt], p: Pt) -> f64 {
    if g.len() == 1 {
        return d2(g[0], p);
    }
    g.windows(2).map(|w| seg_proj(p, w[0], w[1]).1).fold(f64::MAX, f64::min)
}
/// Suunta asteina pohjoisesta myötäpäivään, 2 m kummallekin puolelle matkasta d.
pub fn bearing_at(g: &[Pt], d: f64) -> f64 {
    let l = length(g);
    let a = interpolate(g, (d - 2.0).max(0.0));
    let b = interpolate(g, (d + 2.0).min(l));
    (b.0 - a.0).atan2(b.1 - a.1).to_degrees().rem_euclid(360.0)
}
fn undirected_diff(a: f64, b: f64) -> f64 {
    let diff = ((a - b + 180.0).rem_euclid(360.0) - 180.0).abs();
    diff.min(180.0 - diff)
}
/// Näytepisteet 5 m välein, vähintään päät: matkat viivan alusta.
fn samples(l: f64) -> Vec<f64> {
    let k = ((l / 5.0).floor() as usize + 1).max(2);
    (0..k).map(|i| l * i as f64 / (k - 1) as f64).collect()
}
fn bbox(g: &[Pt]) -> [f64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for p in g {
        b = [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)];
    }
    b
}
fn reversed(g: &[Pt]) -> Vec<Pt> {
    g.iter().rev().copied().collect()
}
pub fn to_pts(c: &[f64]) -> Vec<Pt> {
    c.chunks(2).map(|p| (p[0], p[1])).collect()
}

// ---------- ruudukkoindeksi ----------
struct Grid {
    cell: f64,
    cells: HashMap<(i64, i64), Vec<usize>>,
    boxes: Vec<[f64; 4]>,
}
impl Grid {
    fn new(boxes: Vec<[f64; 4]>, cell: f64) -> Grid {
        let mut cells: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (i, b) in boxes.iter().enumerate() {
            for cx in (b[0] / cell).floor() as i64..=(b[2] / cell).floor() as i64 {
                for cy in (b[1] / cell).floor() as i64..=(b[3] / cell).floor() as i64 {
                    cells.entry((cx, cy)).or_default().push(i);
                }
            }
        }
        Grid { cell, cells, boxes }
    }
    fn query(&self, q: [f64; 4]) -> Vec<usize> {
        let mut out = vec![];
        let mut seen = HashSet::new();
        for cx in (q[0] / self.cell).floor() as i64..=(q[2] / self.cell).floor() as i64 {
            for cy in (q[1] / self.cell).floor() as i64..=(q[3] / self.cell).floor() as i64 {
                for &i in self.cells.get(&(cx, cy)).map(|v| v.as_slice()).unwrap_or(&[]) {
                    let b = self.boxes[i];
                    if b[0] <= q[2] && q[0] <= b[2] && b[1] <= q[3] && q[1] <= b[3] && seen.insert(i) {
                        out.push(i);
                    }
                }
            }
        }
        out.sort_unstable();
        out
    }
}

// ---------- rinnakkainen jalkakäytävä ----------
pub struct FootIndex {
    lines: Vec<Vec<Pt>>,
    grid: Grid,
}
impl FootIndex {
    pub fn new(lines: Vec<Vec<Pt>>) -> FootIndex {
        let lines: Vec<Vec<Pt>> = lines.into_iter().filter(|l| l.len() >= 2).collect();
        let grid = Grid::new(lines.iter().map(|l| bbox(l)).collect(), 50.0);
        FootIndex { lines, grid }
    }
    /// Rinnakkaisen jalkakäytävän tunnistus, tietomalli.md. `centre` ja `shoulder` kulkusuunnassa,
    /// testattava ajoradan reuna on kulkusuunnan oikealla. Jalkakäytävä enintään `dist_m` reunasta,
    /// suuntaero enintään 20° ja kadun oikealla puolella vähintään 60 %:ssa näytepisteistä.
    pub fn parallel_footway(&self, centre: &[Pt], shoulder: &[Pt], dist_m: f64) -> bool {
        if shoulder.len() < 2 || centre.len() < 2 {
            return false;
        }
        let l = length(shoulder);
        if l == 0.0 {
            return false;
        }
        let ds = samples(l);
        let mut hit = 0;
        for &d in &ds {
            let pt = interpolate(shoulder, d);
            let sb = bearing_at(shoulder, d);
            for j in self.grid.query([pt.0 - dist_m, pt.1 - dist_m, pt.0 + dist_m, pt.1 + dist_m]) {
                let fl = &self.lines[j];
                if distance(fl, pt) > dist_m {
                    continue;
                }
                let pj = project(fl, pt);
                let q = interpolate(fl, pj);
                if undirected_diff(sb, bearing_at(fl, pj)) > FOOT_BEARING {
                    continue;
                }
                let pc = project(centre, q);
                let c = interpolate(centre, pc);
                let cb = bearing_at(centre, pc).to_radians();
                if cb.sin() * (q.1 - c.1) - cb.cos() * (q.0 - c.0) < 0.0 {
                    hit += 1;
                    break;
                }
            }
        }
        hit as f64 / ds.len() as f64 >= FOOT_SHARE
    }
}

// ---------- jalkakäytävät ----------
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Sidewalks {
    /// puolet, joille rakennetaan jalkakäytävä, "right" tai "left" OSM-järjestyksessä
    pub built_sides: Vec<String>,
    /// sidewalk=yes ilman puolta: yksi jalkakäytävä tien viivalle
    pub unknown_side: bool,
    /// kävely kulkee jalkakäytävällä, joten ajoradan segmentti ei saa kävelyä
    pub walk_elsewhere: bool,
}

/// Jalkakäytävien säännöt, tietomalli.md, Segmenttien rakennussäännöt. Rinnakkaisen jalkakäytävän testi tehdään ajoradan
/// reunasta `reuna(puoli)`, OSM-järjestyksessä: reunat ovat samat kuin ajoradan kulkutapojen viivoilla, Helsingin ajorata-alueesta
/// tai Digiroadin leveyden puolikkaana, tietomalli.md osio Kulkutapojen sivuttainen sijainti. `leveys` kertoo, onko reuna tunnettu;
/// tagatulla tiellä ilman leveyttä `reuna` antaa keskiviivan.
pub fn sidewalks(osm_id: i64, t: &Tags, centre: &[Pt], leveys: bool, no_foot: bool, foot: &FootIndex, reuna: impl Fn(&str) -> Vec<Pt>) -> Sidewalks {
    let h = tag(t, "highway");
    let bad = NO_SIDEWALK_WAYS.contains(&osm_id);
    let has_side_keys = t.keys().any(|k| k.starts_with("sidewalk:"));
    let mut s = Sidewalks::default();
    if bad {
        return s;
    }
    if tag(t, "sidewalk") == "yes" && !has_side_keys && !no_foot {
        s.unknown_side = true;
        s.walk_elsewhere = true;
        return s;
    }
    let dist = if h == "residential" || h == "unclassified" { FOOT_DIST_M } else { FOOT_DIST_BIG_M };
    let parallel = |side: &str| {
        let sl = reuna(side);
        if side == "right" { foot.parallel_footway(centre, &sl, dist) } else { foot.parallel_footway(&reversed(centre), &reversed(&sl), dist) }
    };
    let nonempty = |k: &str| t.get(k).map(|v| v.as_str()).filter(|v| !v.is_empty());
    // Puoli ilman mitään sidewalk-tietoa tiellä, jolla toinen puoli on tagattu: sidewalk:left=separate
    // kattaa vain vasemman puolen. Ilman rinnakkaista jalkakäytävää kävely jää ajoradalle, tietomalli.md.
    let mut gap = false;
    for side in ["right", "left"] {
        let sw = nonempty(&format!("sidewalk:{side}")).or(nonempty("sidewalk:both")).unwrap_or(tag(t, "sidewalk"));
        if sw.is_empty() && has_side_keys && !no_foot {
            if !parallel(side) {
                gap = true;
            }
            continue;
        }
        if matches!(sw, "both" | "yes") || sw == side || tag(t, "sidewalk") == "both" || tag(t, "sidewalk") == side {
            if no_foot {
                continue;
            }
            s.walk_elsewhere = true;
            // tagattu jalkakäytävä, joka on myös piirretty erikseen, ei generoida toista kertaa
            // ilman tunnettua leveyttä testi tehdään keskiviivasta, päätös 6.12.2026
            if parallel(side) {
                continue;
            }
            s.built_sides.push(side.to_string());
        } else if sw == "separate" {
            s.walk_elsewhere = true;
        } else if !t.contains_key("sidewalk") && !has_side_keys {
            if leveys && parallel(side) {
                s.walk_elsewhere = true;
            }
        }
    }
    if gap {
        s.walk_elsewhere = false;
    }
    s
}

// ---------- kadun puoli ----------
pub struct VehIndex {
    lines: Vec<(Vec<Pt>, f64)>,
    grid: Grid,
    max_half: f64,
}
impl VehIndex {
    /// Ajoneuvoteiden keskiviivat ja OSM width -tagi.
    pub fn new(ways: Vec<(Vec<Pt>, Option<String>)>) -> VehIndex {
        let lines: Vec<(Vec<Pt>, f64)> = ways
            .into_iter()
            .filter(|w| w.0.len() >= 2)
            .map(|(l, w)| (l, parse_width(w.as_ref()).unwrap_or(0.0).max(0.0) / 2.0))
            .collect();
        let grid = Grid::new(lines.iter().map(|l| bbox(&l.0)).collect(), 50.0);
        let max_half = lines.iter().map(|l| l.1).fold(0.0, f64::max);
        VehIndex { lines, grid, max_half }
    }
    /// Kadun puoli viivalle g sen kulkusuunnassa: 1 vasemmalla, -1 oikealla, 0 ei rinnakkaista katua.
    /// Katu on rinnakkainen, kun ajoradan reuna on enintään 12 m päässä ja suuntaero enintään 20°.
    /// Kukin näytepiste äänestää lähimmän rinnakkaisen kadun puolta.
    pub fn street_side(&self, g: &[Pt]) -> i32 {
        if g.len() < 2 {
            return 0;
        }
        let l = length(g);
        if l == 0.0 {
            return 0;
        }
        let r = FOOT_DIST_BIG_M + self.max_half;
        let mut votes = 0i32;
        for d in samples(l) {
            let pt = interpolate(g, d);
            let gb = bearing_at(g, d);
            let mut best: Option<(f64, Pt)> = None;
            for j in self.grid.query([pt.0 - r, pt.1 - r, pt.0 + r, pt.1 + r]) {
                let (vl, half) = &self.lines[j];
                let edge = distance(vl, pt) - half;
                if edge > FOOT_DIST_BIG_M {
                    continue;
                }
                let pv = project(vl, pt);
                if undirected_diff(gb, bearing_at(vl, pv)) > FOOT_BEARING {
                    continue;
                }
                if best.map_or(true, |b| edge < b.0) {
                    best = Some((edge, interpolate(vl, pv)));
                }
            }
            if let Some((_, q)) = best {
                let b = gb.to_radians();
                votes += if b.sin() * (q.1 - pt.1) - b.cos() * (q.0 - pt.0) > 0.0 { 1 } else { -1 };
            }
        }
        votes.signum()
    }
}

// ---------- Helsingin kevyen liikenteen leveys ----------
/// Ulkorengas ja reiät.
pub type Polygon = Vec<Vec<Pt>>;
pub struct HkiIndex {
    areas: Vec<(Vec<Polygon>, f64)>,
    grid: Grid,
}
fn point_in_polygons(p: Pt, polys: &[Polygon]) -> bool {
    polys.iter().any(|poly| {
        let mut inside = false;
        for ring in poly {
            for e in ring.windows(2) {
                let (a, b) = (e[0], e[1]);
                if (a.1 > p.1) != (b.1 > p.1) && p.0 < a.0 + (p.1 - a.1) / (b.1 - a.1) * (b.0 - a.0) {
                    inside = !inside;
                }
            }
        }
        inside
    })
}
/// Janan a-b leikkausparametrit renkaiden sivujen kanssa, päät mukaan lukien, järjestettynä.
fn cut_params(a: Pt, b: Pt, polys: &[Polygon]) -> Vec<f64> {
    let mut ts = vec![0.0, 1.0];
    for ring in polys.iter().flatten() {
        for e in ring.windows(2) {
            let (c, d) = (e[0], e[1]);
            // renkaan kärki janalla tai sen vieressä, myös janan suuntaisella sivulla
            let (tc, dc) = seg_proj(c, a, b);
            if dc <= 0.01 {
                ts.push(tc);
            }
            let den = (b.0 - a.0) * (d.1 - c.1) - (b.1 - a.1) * (d.0 - c.0);
            if den == 0.0 {
                continue;
            }
            let t = ((c.0 - a.0) * (d.1 - c.1) - (c.1 - a.1) * (d.0 - c.0)) / den;
            let u = ((c.0 - a.0) * (b.1 - a.1) - (c.1 - a.1) * (b.0 - a.0)) / den;
            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                ts.push(t);
            }
        }
    }
    ts.sort_by(|x, y| x.partial_cmp(y).unwrap());
    ts
}
/// Viivan pituus monikulmioiden sisällä.
pub fn length_inside(g: &[Pt], polys: &[Polygon]) -> f64 {
    let mut tot = 0.0;
    for w in g.windows(2) {
        let (a, b) = (w[0], w[1]);
        let l = d2(a, b);
        for k in cut_params(a, b, polys).windows(2) {
            let m = (k[0] + k[1]) / 2.0;
            if k[1] > k[0] && point_in_polygons((a.0 + (b.0 - a.0) * m, a.1 + (b.1 - a.1) * m), polys) {
                tot += (k[1] - k[0]) * l;
            }
        }
    }
    tot
}
impl HkiIndex {
    pub fn new(areas: Vec<(Vec<Polygon>, f64)>) -> HkiIndex {
        let areas: Vec<(Vec<Polygon>, f64)> = areas.into_iter().filter(|a| a.1 > 0.0 && !a.0.is_empty()).collect();
        let grid = Grid::new(areas.iter().map(|a| bbox(&a.0.iter().flat_map(|p| p[0].iter().copied()).collect::<Vec<Pt>>())).collect(), 100.0);
        HkiIndex { areas, grid }
    }
    /// Leveys siltä alueelta, jonka sisällä on yli puolet viivasta; useasta suurimman osuuden alue.
    pub fn width(&self, g: &[Pt]) -> Option<f64> {
        if g.len() < 2 {
            return None;
        }
        let l = length(g);
        if l == 0.0 {
            return None;
        }
        let mut best: Option<(f64, f64)> = None;
        for i in self.grid.query(bbox(g)) {
            let sh = length_inside(g, &self.areas[i].0) / l;
            if sh > 0.5 && best.map_or(true, |b| sh > b.0) {
                best = Some((sh, self.areas[i].1));
            }
        }
        best.map(|b| b.1)
    }
}

// ---------- alueet ----------
/// Kävely- ja pyöräväylän kulkutavat, tietomalli.md, osio Liikkumismuodot tageista.
pub fn nonmotor_modes(t: &Tags) -> Vec<&'static str> {
    let h = tag(t, "highway");
    let bike_no = matches!(tag(t, "bicycle"), "no" | "use_sidepath");
    let bike_yes = yes_or_designated(tag(t, "bicycle"));
    if tag(t, "surface") == "woodchips" {
        return vec!["running"];
    }
    let mut m: Vec<&'static str> = vec![];
    match h {
        "cycleway" => {
            m.push("bicycle");
            if yes_or_designated(tag(t, "foot")) {
                m.extend(["walk", "running"]);
            }
            return m;
        }
        "path" | "pedestrian" | "track" if !bike_no => m.push("bicycle"),
        "footway" | "bridleway" if bike_yes => m.push("bicycle"),
        _ => {}
    }
    m.extend(["walk", "running"]);
    m
}
fn polygon_area(r: &[Pt]) -> f64 {
    r.windows(2).map(|w| w[0].0 * w[1].1 - w[1].0 * w[0].1).sum::<f64>() / 2.0
}
fn segs_cross(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    let o = |p: Pt, q: Pt, r: Pt| (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
    o(c, d, a) * o(c, d, b) < 0.0 && o(a, b, c) * o(a, b, d) < 0.0
}
/// Rengas on yksinkertainen: sivut eivät leikkaa toisiaan.
fn ring_is_simple(r: &[Pt]) -> bool {
    let n = r.len() - 1;
    for i in 0..n {
        for j in i + 2..n {
            if !(i == 0 && j == n - 1) && segs_cross(r[i], r[i + 1], r[j], r[j + 1]) {
                return false;
            }
        }
    }
    true
}
/// Suora a-b pysyy alueen sisällä 1 cm toleranssilla: alueen ulkopuolisen osan jokainen piste on
/// enintään 1 cm renkaasta, kuten Shapelyn `poly.buffer(0.01).covers(line)` poistetussa Python-rakennuksessa.
fn segment_inside(a: Pt, b: Pt, ring: &[Pt]) -> bool {
    let poly = vec![vec![ring.to_vec()]];
    cut_params(a, b, &poly).windows(2).all(|k| {
        if k[1] - k[0] < 1e-12 {
            return true;
        }
        let m = (k[0] + k[1]) / 2.0;
        let p = (a.0 + (b.0 - a.0) * m, a.1 + (b.1 - a.1) * m);
        point_in_polygons(p, &poly) || near_ring_covers(a, b, ring, 0.01, k[0], k[1])
    })
}
/// Janan a-b parametriväli t0..t1 on kokonaan enintään r:n päässä renkaan sivuista. Kunkin sivun
/// r-ympäristö on kupera, joten sen ja janan leikkaus on yksi väli; välien yhdiste peittää t0..t1.
fn near_ring_covers(a: Pt, b: Pt, ring: &[Pt], r: f64, t0: f64, t1: f64) -> bool {
    let d = (b.0 - a.0, b.1 - a.1);
    let mut iv: Vec<(f64, f64)> = vec![];
    // ympyrä c, r: |a + t d - c|^2 <= r^2
    let circle = |c: Pt| -> Option<(f64, f64)> {
        let f = (a.0 - c.0, a.1 - c.1);
        let qa = d.0 * d.0 + d.1 * d.1;
        let qb = 2.0 * (f.0 * d.0 + f.1 * d.1);
        let qc = f.0 * f.0 + f.1 * f.1 - r * r;
        let disc = qb * qb - 4.0 * qa * qc;
        if qa == 0.0 || disc < 0.0 { return None; }
        let s = disc.sqrt();
        Some(((-qb - s) / (2.0 * qa), (-qb + s) / (2.0 * qa)))
    };
    // lineaarinen ehto lo <= v0 + t dv <= hi
    let lin = |v0: f64, dv: f64, lo: f64, hi: f64| -> Option<(f64, f64)> {
        if dv == 0.0 { return if v0 >= lo && v0 <= hi { Some((f64::NEG_INFINITY, f64::INFINITY)) } else { None }; }
        let (x, y) = ((lo - v0) / dv, (hi - v0) / dv);
        Some((x.min(y), x.max(y)))
    };
    for e in ring.windows(2) {
        let (c, q) = (e[0], e[1]);
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for x in [circle(c), circle(q)].into_iter().flatten() { lo = lo.min(x.0); hi = hi.max(x.1); }
        let l = d2(c, q);
        if l > 0.0 {
            let (ux, uy) = ((q.0 - c.0) / l, (q.1 - c.1) / l);
            let (u0, du) = ((a.0 - c.0) * ux + (a.1 - c.1) * uy, d.0 * ux + d.1 * uy);
            let (v0, dv) = (-(a.0 - c.0) * uy + (a.1 - c.1) * ux, -d.0 * uy + d.1 * ux);
            if let (Some(x), Some(y)) = (lin(u0, du, 0.0, l), lin(v0, dv, -r, r)) {
                let (s0, s1) = (x.0.max(y.0), x.1.min(y.1));
                if s0 <= s1 { lo = lo.min(s0); hi = hi.max(s1); }
            }
        }
        if lo <= hi { iv.push((lo, hi)); }
    }
    iv.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
    let mut reach = t0;
    for (lo, hi) in iv {
        if lo > reach + 1e-12 { break; }
        reach = reach.max(hi);
        if reach >= t1 { return true; }
    }
    reach >= t1
}

/// Alueen `area=yes` poikittaiset segmentit kuten OpenTripPlannerin areaVisibility:
/// kaikkien muiden teiden kanssa yhteisten reunasolmujen välille, kun suora pysyy alueen
/// sisällä eikä pari ole jo reunan pala. Ei yli 200 solmun alueille. `ring` ja `coords`
/// suljettuna renkaana, `allowed` on tien sallitut kulkutavat. Palauttaa (a, b, kulkutavat).
pub fn area_crossings(
    ring: &[i64],
    coords: &[Pt],
    t: &Tags,
    allowed: &dyn Fn(&str) -> bool,
    is_shared: impl Fn(i64) -> bool,
    is_edge: impl Fn(i64, i64) -> bool,
) -> Vec<(i64, i64, Vec<&'static str>)> {
    let mut out = vec![];
    if tag(t, "area") != "yes" || ring.len() < 4 || ring[0] != ring[ring.len() - 1] || !is_nonmotor(tag(t, "highway")) {
        return out;
    }
    if ring.len() - 1 > MAX_AREA_NODES || polygon_area(coords) == 0.0 || !ring_is_simple(coords) {
        return out;
    }
    let mut modes = nonmotor_modes(t);
    modes.retain(|m| allowed(m));
    if modes.is_empty() {
        return out;
    }
    let mut shared: Vec<(i64, Pt)> = vec![];
    for (i, &n) in ring[..ring.len() - 1].iter().enumerate() {
        if is_shared(n) && !shared.iter().any(|s| s.0 == n) {
            shared.push((n, coords[i]));
        }
    }
    for i in 0..shared.len() {
        for j in i + 1..shared.len() {
            let ((a, pa), (b, pb)) = (shared[i], shared[j]);
            if is_edge(a, b) || is_edge(b, a) || !segment_inside(pa, pb, coords) {
                continue;
            }
            out.push((a, b, modes.clone()));
        }
    }
    out
}

// ---------- pyöräyhteys rinnakkaiselle pyörätielle ----------
/// Rinnakkainen pyörätie: `highway=cycleway` tai `highway=path` ja `bicycle=designated` tai `yes`.
pub fn is_cycle_line(t: &Tags) -> bool {
    let h = tag(t, "highway");
    h == "cycleway" || (h == "path" && yes_or_designated(tag(t, "bicycle")))
}

/// Tie solmussa: (tien id, solmut, tagit, salliiko pyörän).
pub type NodeWay<'a> = (i64, &'a [i64], &'a Tags, bool);

/// Pyöräyhteydet `bicycle=use_sidepath`-tien rinnakkaiselle pyörätielle. Pyörän sallivan tien
/// päätesolmu `e` saa yhteyden, kun solmun kautta kulkee ajoneuvotie, jolla on `bicycle=use_sidepath`,
/// eikä solmussa ole muuta pyörän sallivaa tietä. Kohde on lähin `targets`-solmu enintään
/// rinnakkaisen jalkakäytävän rajan päässä solmusta: `FOOT_DIST_M` asuin- ja luokittelemattomille
/// teille, muille `FOOT_DIST_BIG_M`; tasatilanteessa pienempi solmun tunniste. Ilman kohdetta umpipää jää.
/// `ways` ovat kaikki tiet, `at(n)` solmun teiden indeksit, `pt(n)` solmun metrikoordinaatit ja
/// `targets` pyörätiesolmut. Palauttaa parit (e, kohde) tien ja solmun järjestyksessä, kukin päätesolmu kerran.
pub fn sidepath_links(ways: &[NodeWay], at: impl Fn(i64) -> Vec<usize>, pt: impl Fn(i64) -> Option<Pt>, targets: &[(i64, Pt)]) -> Vec<(i64, i64)> {
    let grid = Grid::new(targets.iter().map(|t| [t.1 .0, t.1 .1, t.1 .0, t.1 .1]).collect(), 50.0);
    let mut out = vec![];
    let mut seen = HashSet::new();
    for (wi, &(_, nodes, _, bike)) in ways.iter().enumerate() {
        if !bike || nodes.len() < 2 {
            continue;
        }
        for e in [nodes[0], nodes[nodes.len() - 1]] {
            let Some(p) = pt(e) else { continue };
            if seen.contains(&e) {
                continue;
            }
            let others: Vec<usize> = at(e).into_iter().filter(|&j| j != wi).collect();
            if others.iter().any(|&j| ways[j].3) {
                continue;
            }
            let side = others.iter().map(|&j| ways[j].2).filter(|t| is_vehicle(tag(t, "highway")) && tag(t, "bicycle") == "use_sidepath");
            let Some(dist) = side.map(|t| if matches!(tag(t, "highway"), "residential" | "unclassified") { FOOT_DIST_M } else { FOOT_DIST_BIG_M }).reduce(f64::max) else { continue };
            let mut best: Option<(f64, i64)> = None;
            for i in grid.query([p.0 - dist, p.1 - dist, p.0 + dist, p.1 + dist]) {
                let (n, q) = targets[i];
                let d = d2(p, q);
                if n != e && d <= dist && best.is_none_or(|b| (d, n) < b) {
                    best = Some((d, n));
                }
            }
            if let Some((_, n)) = best {
                seen.insert(e);
                out.push((e, n));
            }
        }
    }
    out
}

// ---------- liitos runkoon ----------
#[cfg(not(pientare_vertailu))]
pub use runko::Pientare;
#[cfg(not(pientare_vertailu))]
mod runko {
    use super::*;
    use crate::osm::{Osm, Way};
    use geos::Geom;

    pub struct Pientare {
        foot: FootIndex,
        veh: VehIndex,
        hki: HkiIndex,
    }
    fn polygons(g: &geos::Geometry) -> Vec<Polygon> {
        let ring = |r: geos::ConstGeometry| to_pts(&crate::geom::from_geos(&r));
        match g.geometry_type() {
            geos::GeometryTypes::Polygon => {
                let mut p = vec![ring(g.get_exterior_ring().unwrap())];
                for i in 0..g.get_num_interior_rings().unwrap_or(0) {
                    p.push(ring(g.get_interior_ring_n(i as u32).unwrap()));
                }
                vec![p]
            }
            geos::GeometryTypes::MultiPolygon | geos::GeometryTypes::GeometryCollection => (0..g.get_num_geometries().unwrap_or(0))
                .flat_map(|i| polygons(&g.get_geometry_n(i).unwrap().clone()))
                .collect(),
            _ => vec![],
        }
    }
    impl Pientare {
        pub fn new(con: &duckdb::Connection, o: &Osm) -> Pientare {
            let line = |w: &Way| -> Vec<Pt> { w.nodes.iter().filter_map(|n| o.nodes_map.get(n).copied()).collect() };
            let foot = FootIndex::new(o.ways.iter().filter(|w| is_foot_line(&w.tags)).map(line).collect());
            let veh = VehIndex::new(o.ways.iter().filter(|w| is_vehicle(tag(&w.tags, "highway"))).map(|w| (line(w), w.tags.get("width").cloned())).collect());
            let mut st = con
                .prepare("SELECT ST_AsWKB(geom), osan_leveys::DOUBLE FROM hki_kevytliikenne WHERE geom IS NOT NULL AND coalesce(osan_leveys, 0) > 0 ORDER BY OGC_FID")
                .unwrap();
            let areas: Vec<(Vec<Polygon>, f64)> = st
                .query_map([], |r| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, f64>(1)?)))
                .unwrap()
                .map(|x| {
                    let (b, w) = x.unwrap();
                    let g = geos::Geometry::new_from_wkb(&b).unwrap();
                    let g = g.make_valid().unwrap_or(g);
                    (polygons(&g), w)
                })
                .collect();
            Pientare { foot, veh, hki: HkiIndex::new(areas) }
        }
        pub fn sidewalks(&self, _o: &Osm, w: &Way, ids: &[i64], reunat: Option<&crate::geom::Reunat>, no_foot: bool) -> Sidewalks {
            let g = _o.coords(ids);
            let c = to_pts(&g);
            let nolla = crate::geom::Reunat::vakio(ids.len(), 0.0);
            let r = reunat.unwrap_or(&nolla);
            sidewalks(w.id, &w.tags, &c, reunat.is_some(), no_foot, &self.foot, |side| to_pts(&r.siirra(&g, if side == "right" { 0.5 } else { -0.5 })))
        }
        pub fn hki_width(&self, g: &[f64]) -> Option<f64> {
            self.hki.width(&to_pts(g))
        }
        pub fn street_side(&self, g: &[f64]) -> i32 {
            self.veh.street_side(&to_pts(g))
        }
        /// Alueiden poikittaiset segmentit kumpaankin suuntaan: (solmut, viiva, siirretty, tagi, kulkutavat).
        pub fn area_rows(&self, o: &Osm) -> Vec<(Vec<i64>, Vec<f64>, bool, String, Vec<String>)> {
            let edges: HashSet<(i64, i64)> = o.pieces.iter().map(|(_, s)| (s[0], *s.last().unwrap())).collect();
            let mut out = vec![];
            for w in &o.ways {
                if tag(&w.tags, "area") != "yes" {
                    continue;
                }
                let ring: Vec<i64> = w.nodes.iter().copied().filter(|n| o.nodes_map.contains_key(n)).collect();
                let coords: Vec<Pt> = ring.iter().map(|n| o.nodes_map[n]).collect();
                let allowed = &w.allowed;
                let kind = crate::osm::tag_of(&w.tags);
                for (a, b, modes) in area_crossings(&ring, &coords, &w.tags, &|m| allowed.contains(m), |n| o.uses.get(&n).copied().unwrap_or(0) > 1, |a, b| edges.contains(&(a, b))) {
                    for seq in [vec![a, b], vec![b, a]] {
                        let line = o.coords(&seq);
                        out.push((seq, line, false, kind.clone(), modes.iter().map(|m| m.to_string()).collect()));
                    }
                }
            }
            out.extend(self.sidepath_rows(o));
            out
        }
        /// Pyöräyhteydet `bicycle=use_sidepath`-tieltä rinnakkaiselle pyörätielle kumpaankin suuntaan,
        /// tagi `cycleway` ja kulkutapa `bicycle`. Kohteena vain pyörätien palojen päätesolmut, jotta yhteys
        /// liittyy verkon solmuun.
        pub fn sidepath_rows(&self, o: &Osm) -> Vec<(Vec<i64>, Vec<f64>, bool, String, Vec<String>)> {
            let ways: Vec<NodeWay> = o.ways.iter().map(|w| (w.id, w.nodes.as_slice(), &w.tags, w.allowed.contains("bicycle"))).collect();
            let mut at: HashMap<i64, Vec<usize>> = HashMap::new();
            for (i, w) in o.ways.iter().enumerate() {
                for &n in &w.nodes {
                    let v = at.entry(n).or_default();
                    if v.last() != Some(&i) {
                        v.push(i);
                    }
                }
            }
            let mut targets: Vec<(i64, Pt)> = o
                .pieces
                .iter()
                .filter(|(wi, _)| is_cycle_line(&o.ways[*wi].tags) && o.ways[*wi].allowed.contains("bicycle"))
                .flat_map(|(_, s)| [s[0], *s.last().unwrap()])
                .filter_map(|n| o.nodes_map.get(&n).map(|p| (n, *p)))
                .collect();
            targets.sort_by_key(|t| t.0);
            targets.dedup_by_key(|t| t.0);
            let links = sidepath_links(&ways, |n| at.get(&n).cloned().unwrap_or_default(), |n| o.nodes_map.get(&n).copied(), &targets);
            let mut out = vec![];
            for (a, b) in links {
                for seq in [vec![a, b], vec![b, a]] {
                    let line = o.coords(&seq);
                    out.push((seq, line, false, "cycleway".to_string(), vec!["bicycle".to_string()]));
                }
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tags(kv: &[(&str, &str)]) -> Tags {
        kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }
    // suora viiva siirtyy normaalinsa suuntaan
    fn shift(g: &[Pt], d: f64) -> Vec<Pt> {
        let (a, b) = (g[0], g[g.len() - 1]);
        let l = d2(a, b);
        let (nx, ny) = (-(b.1 - a.1) / l * d, (b.0 - a.0) / l * d);
        g.iter().map(|p| (p.0 + nx, p.1 + ny)).collect()
    }
    const ROAD: [Pt; 2] = [(0.0, 0.0), (0.0, 100.0)];
    // ajoradan reunat leveydestä w cm, puolikas kummallekin puolelle
    fn rw(w: f64) -> impl Fn(&str) -> Vec<Pt> {
        move |side| shift(&ROAD, if side == "right" { -1.0 } else { 1.0 } * w / 200.0)
    }

    // huoltotie 1 päättyy solmuun 10 use_sidepath-tiellä 2; pyörätien solmu 20 etäisyydellä `d`
    fn sidepath_case(road: &str, d: f64, extra_bike: bool) -> Vec<(i64, i64)> {
        let service = tags(&[("highway", "service")]);
        let side = tags(&[("highway", road), ("bicycle", "use_sidepath")]);
        let cyc = tags(&[("highway", "cycleway")]);
        let (n1, n2, n3) = ([1i64, 10], [11i64, 10, 12], [10i64, 13]);
        let mut ways: Vec<NodeWay> = vec![(1, &n1, &service, true), (2, &n2, &side, false)];
        if extra_bike {
            ways.push((3, &n3, &cyc, true));
        }
        let pt = |n: i64| -> Option<Pt> { Some(match n { 1 => (0.0, -50.0), 10 => (0.0, 0.0), 11 => (-50.0, 0.0), 12 => (50.0, 0.0), 13 => (0.0, 30.0), _ => (5.0, d) }) };
        let at = |n: i64| -> Vec<usize> { ways.iter().enumerate().filter(|(_, w)| w.1.contains(&n)).map(|(i, _)| i).collect() };
        sidepath_links(&ways, at, pt, &[(20, (5.0, d)), (21, (100.0, 100.0))])
    }

    #[test]
    fn sidepath_link_within_foot_limit() {
        assert_eq!(sidepath_case("secondary", 10.0, false), vec![(10, 20)]);
        // 5 m sivulle ja 11 m eteen on yli 12 m
        assert!(sidepath_case("secondary", 11.0, false).is_empty());
        // asuinkadulla raja on 8 m
        assert!(sidepath_case("residential", 7.0, false).is_empty());
        assert_eq!(sidepath_case("residential", 6.0, false), vec![(10, 20)]);
        // solmussa jatkuu muu pyörärivi
        assert!(sidepath_case("secondary", 10.0, true).is_empty());
        // ilman use_sidepath ei yhteyttä
        assert!(sidepath_case("tertiary_no", 10.0, false).is_empty());
        assert!(is_cycle_line(&tags(&[("highway", "path"), ("bicycle", "yes")])));
        assert!(!is_cycle_line(&tags(&[("highway", "path")])));
    }

    #[test]
    fn foot_line_path_and_cycleway_per_spec() {
        assert!(is_foot_line(&tags(&[("highway", "path"), ("foot", "yes")])));
        assert!(is_foot_line(&tags(&[("highway", "path"), ("foot", "designated")])));
        assert!(!is_foot_line(&tags(&[("highway", "path")])));
        assert!(is_foot_line(&tags(&[("highway", "cycleway")])));
        assert!(!is_foot_line(&tags(&[("highway", "cycleway"), ("foot", "no")])));
        assert!(!is_foot_line(&tags(&[("highway", "cycleway"), ("foot", "use_sidepath")])));
        assert!(!is_foot_line(&tags(&[("highway", "footway"), ("footway", "crossing")])));
    }

    #[test]
    fn sidewalk_yes_without_side_is_unknown_side() {
        let t = tags(&[("highway", "residential"), ("sidewalk", "yes")]);
        let s = sidewalks(1, &t, &ROAD, true, false, &FootIndex::new(vec![]), rw(800.0));
        assert!(s.unknown_side && s.walk_elsewhere && s.built_sides.is_empty());
    }

    #[test]
    fn sidewalk_both_builds_both_sides() {
        let t = tags(&[("highway", "residential"), ("sidewalk", "both")]);
        let s = sidewalks(1, &t, &ROAD, true, false, &FootIndex::new(vec![]), rw(800.0));
        assert_eq!(s.built_sides, vec!["right", "left"]);
    }

    #[test]
    fn drawn_parallel_footway_suppresses_tagged_sidewalk() {
        // katu pohjoiseen, leveys 8 m, jalkakäytävä 6 m itään eli oikealle
        let foot = FootIndex::new(vec![vec![(6.0, 0.0), (6.0, 100.0)]]);
        let t = tags(&[("highway", "residential"), ("sidewalk", "right")]);
        let s = sidewalks(1, &t, &ROAD, true, false, &foot, rw(800.0));
        assert!(s.built_sides.is_empty() && s.walk_elsewhere);
    }

    #[test]
    fn untagged_road_with_parallel_footway_has_walk_elsewhere_only_with_width() {
        let foot = FootIndex::new(vec![vec![(6.0, 0.0), (6.0, 100.0)]]);
        let t = tags(&[("highway", "residential")]);
        assert!(sidewalks(1, &t, &ROAD, true, false, &foot, rw(800.0)).walk_elsewhere);
        assert!(!sidewalks(1, &t, &ROAD, false, false, &foot, rw(0.0)).walk_elsewhere);
    }

    #[test]
    fn parallel_footway_from_polygon_edge_not_half_width() {
        // Jalkakäytävä 11 m oikealla: Digiroadin 4 m leveydellä reuna 2 m, etäisyys 9 m yli asuinkadun 8 m rajan.
        // Ajorata-alueen reuna 5 m oikealla tuo sen 6 m päähän, ja kävely on muualla.
        let foot = FootIndex::new(vec![vec![(11.0, 0.0), (11.0, 100.0)]]);
        let t = tags(&[("highway", "residential")]);
        assert!(!sidewalks(1, &t, &ROAD, true, false, &foot, rw(400.0)).walk_elsewhere);
        let reuna = |side: &str| shift(&ROAD, if side == "right" { -5.0 } else { 4.0 });
        assert!(sidewalks(1, &t, &ROAD, true, false, &foot, reuna).walk_elsewhere);
    }

    #[test]
    fn separate_on_one_side_leaves_walk_on_road() {
        // Kuninkaantammentie: sidewalk:left=separate, oikea puoli merkitsemättä
        let t = tags(&[("highway", "tertiary"), ("foot", "yes"), ("sidewalk:left", "separate")]);
        assert!(!sidewalks(1, &t, &ROAD, true, false, &FootIndex::new(vec![]), rw(800.0)).walk_elsewhere);
        // oikealla piirretty jalkakäytävä kattaa puuttuvan puolen
        let foot = FootIndex::new(vec![vec![(6.0, 0.0), (6.0, 100.0)]]);
        assert!(sidewalks(1, &t, &ROAD, true, false, &foot, rw(800.0)).walk_elsewhere);
        let t2 = tags(&[("highway", "tertiary"), ("sidewalk:left", "separate"), ("sidewalk:right", "no")]);
        assert!(sidewalks(1, &t2, &ROAD, true, false, &FootIndex::new(vec![]), rw(800.0)).walk_elsewhere);
    }

    #[test]
    fn street_side_left() {
        // pyörätie pohjoiseen, katu 6 m lännessä eli vasemmalla
        let veh = VehIndex::new(vec![(vec![(-6.0, 0.0), (-6.0, 100.0)], None)]);
        assert_eq!(veh.street_side(&ROAD), 1);
        assert_eq!(veh.street_side(&reversed(&ROAD)), -1);
    }

    #[test]
    fn helsinki_width_from_area_covering_most_of_line() {
        let sq = vec![vec![(-5.0, -5.0), (5.0, -5.0), (5.0, 105.0), (-5.0, 105.0), (-5.0, -5.0)]];
        let hki = HkiIndex::new(vec![(vec![sq], 3.0)]);
        assert_eq!(hki.width(&ROAD), Some(3.0));
        assert_eq!(hki.width(&[(0.0, 0.0), (0.0, 300.0)]), None);
    }

    #[test]
    fn area_crossing_only_inside_l_shaped_square() {
        let c = vec![(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (10.0, 10.0), (10.0, 20.0), (0.0, 20.0), (0.0, 0.0)];
        let ring = vec![1, 2, 3, 4, 5, 6, 1];
        let t = tags(&[("highway", "pedestrian"), ("area", "yes")]);
        let out = area_crossings(&ring, &c, &t, &|_| true, |n| [1, 2, 3, 5].contains(&n), |a, b| (a, b) == (1, 2));
        let pairs: Vec<(i64, i64)> = out.iter().map(|x| (x.0, x.1)).collect();
        assert!(pairs.contains(&(1, 3)) && pairs.contains(&(1, 5)));
        assert!(!pairs.contains(&(1, 2)) && !pairs.contains(&(2, 5)) && !pairs.contains(&(3, 5)));
    }

    // Alue OSM 1442103497 alueella 00430, ETRS-TM35FIN miinus (383600, 6682250): suora solmusta
    // 13232480743 (kärki 8) solmuun 13232480766 (kärki 15) kulkee kärjen 13232480767 ohi 1,9 cm alueen
    // ulkopuolella. Ulko-osan keskikohta on alle 1 cm reunasta, mutta suora ei pysy alueen sisällä
    // 1 cm toleranssilla, joten poikittaista segmenttiä ei tehdä, kuten Shapelyn buffer(0.01).covers.
    #[test]
    fn area_crossing_rejects_line_two_cm_outside_near_vertex() {
        let r: Vec<Pt> = vec![(25.3855137592, 8.1075409101), (20.6756546660, 8.1908589704), (20.9521874953, 15.9944927841), (23.0135658239, 23.8526586024), (25.9600776116, 30.4678258840), (30.6646408628, 27.7879616609), (51.5651529947, 15.8542791996), (58.0481909560, 12.1593087967), (57.2891352547, 10.7569819884), (56.7736950068, 9.1797184292), (56.5651217972, 6.9797128672), (49.1415359854, 7.2275176607), (32.7295203254, 7.7953567728), (32.9992543904, 12.4341058228), (33.7540277587, 17.0016658567), (27.0539998058, 18.7532731695), (26.0456636574, 14.0489180768), (25.3855137592, 8.1075409101)];
        assert!(!segment_inside(r[8], r[15], &r));
        assert!(segment_inside(r[8], r[13], &r));
    }
}
