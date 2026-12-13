//! Viivageometrian apufunktiot litteälle koordinaattilistalle x0,y0,x1,y1,...
//! Lineaarireferointi toistaa GEOS:n (Shapely interpolate ja project), b42 foot.rs.
//! Sivusiirto käyttää GEOS:ia samoin kuin Shapely offset_curve, koska geo-kirjastossa sitä ei ole.
use geos::{Geom, Geometry, CoordSeq};
pub fn dist2(ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    let dx = ax - bx;
    let dy = ay - by;
    (dx * dx + dy * dy).sqrt()
}

pub fn length(c: &[f64]) -> f64 {
    let mut len = 0.0;
    let (mut x0, mut y0) = (c[0], c[1]);
    for i in 1..c.len() / 2 {
        let (x1, y1) = (c[2 * i], c[2 * i + 1]);
        let dx = x1 - x0;
        let dy = y1 - y0;
        len += (dx * dx + dy * dy).sqrt();
        x0 = x1;
        y0 = y1;
    }
    len
}

// LengthIndexedLine.extractPoint
pub fn interpolate(c: &[f64], d: f64) -> (f64, f64) {
    let n = c.len() / 2;
    if d <= 0.0 {
        return (c[0], c[1]);
    }
    let mut total = 0.0;
    for i in 0..n - 1 {
        let (x0, y0, x1, y1) = (c[2 * i], c[2 * i + 1], c[2 * i + 2], c[2 * i + 3]);
        let seg = dist2(x1, y1, x0, y0);
        if d <= total + seg {
            let frac = (d - total) / seg;
            if frac <= 0.0 {
                return (x0, y0);
            }
            if frac >= 1.0 {
                return (x1, y1);
            }
            return ((x1 - x0) * frac + x0, (y1 - y0) * frac + y0);
        }
        total += seg;
    }
    (c[2 * n - 2], c[2 * n - 1])
}

pub fn point_to_segment(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    if ax == bx && ay == by {
        return dist2(px, py, ax, ay);
    }
    let len2 = (bx - ax) * (bx - ax) + (by - ay) * (by - ay);
    let r = ((px - ax) * (bx - ax) + (py - ay) * (by - ay)) / len2;
    if r <= 0.0 {
        return dist2(px, py, ax, ay);
    }
    if r >= 1.0 {
        return dist2(px, py, bx, by);
    }
    let s = ((ay - py) * (bx - ax) - (ax - px) * (by - ay)) / len2;
    s.abs() * len2.sqrt()
}

// LengthIndexOfPoint.indexOfFromStart
pub fn project(c: &[f64], px: f64, py: f64) -> f64 {
    let mut min_distance = f64::MAX;
    let mut pt_measure = 0.0;
    let mut start = 0.0;
    for i in 0..c.len() / 2 - 1 {
        let (x0, y0, x1, y1) = (c[2 * i], c[2 * i + 1], c[2 * i + 2], c[2 * i + 3]);
        let seg_len = dist2(x1, y1, x0, y0);
        let sd = point_to_segment(px, py, x0, y0, x1, y1);
        let pf = if px == x0 && py == y0 {
            0.0
        } else if px == x1 && py == y1 {
            1.0
        } else {
            let dx = x1 - x0;
            let dy = y1 - y0;
            let len2 = dx * dx + dy * dy;
            if len2 <= 0.0 { f64::NAN } else { ((px - x0) * dx + (py - y0) * dy) / len2 }
        };
        let m = if pf <= 0.0 {
            start
        } else if pf <= 1.0 {
            start + pf * seg_len
        } else {
            start + seg_len
        };
        if sd < min_distance && m >= 0.0 {
            pt_measure = m;
            min_distance = sd;
        }
        start += seg_len;
    }
    pt_measure
}

pub fn distance_to_line(c: &[f64], px: f64, py: f64) -> f64 {
    let mut m = f64::MAX;
    for i in 0..c.len() / 2 - 1 {
        let d = point_to_segment(px, py, c[2 * i], c[2 * i + 1], c[2 * i + 2], c[2 * i + 3]);
        if d < m {
            m = d;
        }
    }
    m
}

/// Shapely substring: osa viivasta matkojen a..b välillä, a <= b.
pub fn substring(c: &[f64], a: f64, b: f64) -> Vec<f64> {
    let (p0, p1) = (interpolate(c, a), interpolate(c, b));
    let mut out = vec![p0.0, p0.1];
    let mut d = 0.0;
    for i in 1..c.len() / 2 {
        d += dist2(c[2 * i], c[2 * i + 1], c[2 * i - 2], c[2 * i - 1]);
        if d > a && d < b { out.push(c[2 * i]); out.push(c[2 * i + 1]); }
    }
    out.push(p1.0); out.push(p1.1);
    out
}

pub fn to_geos(c: &[f64]) -> Geometry {
    let cs = CoordSeq::new_from_buffer(c, c.len() / 2, false, false).unwrap();
    Geometry::create_line_string(cs).unwrap()
}

pub fn from_geos<G: Geom>(g: &G) -> Vec<f64> {
    let cs = g.get_coord_seq().unwrap();
    let n = cs.size().unwrap();
    let mut v = Vec::with_capacity(2 * n);
    for i in 0..n { v.push(cs.get_x(i).unwrap()); v.push(cs.get_y(i).unwrap()); }
    v
}

/// Shapely offset_curve(d): positiivinen vasemmalle. Moniosaisesta tuloksesta pisin osa.
/// Tyhjä tulos palauttaa tyhjän listan.
pub fn offset_curve(c: &[f64], d: f64) -> Vec<f64> {
    let g = to_geos(c);
    let o = match g.offset_curve(d, 16, geos::JoinStyle::Round, 5.0) { Ok(o) => o, Err(_) => return vec![] };
    if o.is_empty().unwrap_or(true) { return vec![]; }
    let n = o.get_num_geometries().unwrap_or(1);
    if o.geometry_type() == geos::GeometryTypes::LineString { return from_geos(&o); }
    let mut best: Vec<f64> = vec![];
    let mut bl = -1.0;
    for i in 0..n {
        let p = o.get_geometry_n(i).unwrap();
        let v = from_geos(&p);
        let l = length(&v);
        if l > bl { bl = l; best = v; }
    }
    best
}

/// Viiva siirrettynä pisteittäin d[i] metriä vasemmalle, negatiivinen oikealle. Vakiosiirto tehdään funktiolla offset_curve,
/// jolloin tulos on sama kuin ennen pisteittäisiä reunoja. Muuten kukin kärki siirtyy viereisten sivujen vasempien normaalien
/// puolittajan suuntaan niin, että etäisyys kummastakin sivusta on d[i]; jyrkässä kulmassa kerroin on enintään 2.
pub fn siirra_pisteittain(c: &[f64], d: &[f64]) -> Vec<f64> {
    let n = c.len() / 2;
    assert_eq!(n, d.len(), "siirtojen määrä ei vastaa pisteitä");
    if n == 0 { return vec![]; }
    if d.iter().all(|x| (x - d[0]).abs() < 1e-9) { return offset_curve(c, d[0]); }
    let normaali = |a: usize, b: usize| -> Option<(f64, f64)> {
        let (dx, dy) = (c[2 * b] - c[2 * a], c[2 * b + 1] - c[2 * a + 1]);
        let l = (dx * dx + dy * dy).sqrt();
        if l > 0.0 { Some((-dy / l, dx / l)) } else { None }
    };
    let mut out = Vec::with_capacity(c.len());
    for i in 0..n {
        let n1 = if i > 0 { normaali(i - 1, i) } else { None };
        let n2 = if i + 1 < n { normaali(i, i + 1) } else { None };
        let (ux, uy) = match (n1, n2) {
            (Some(a), Some(b)) => {
                let (sx, sy) = (a.0 + b.0, a.1 + b.1);
                let l = (sx * sx + sy * sy).sqrt();
                if l < 1e-9 { a } else { let k = 1.0 / ((sx / l) * a.0 + (sy / l) * a.1).max(0.5); (sx / l * k, sy / l * k) }
            }
            (Some(a), None) | (None, Some(a)) => a,
            (None, None) => (0.0, 0.0),
        };
        out.push(c[2 * i] + ux * d[i]);
        out.push(c[2 * i + 1] + uy * d[i]);
    }
    out
}

/// Ajorata-alueen reunojen mittausväli, käyttäjän päätös 9.12.2026, sanamuoto sessiorepossa, 5 m välein.
pub const TIHENNYS_M: f64 = 5.0;

/// Leveyden oletus, kun reunapolygonia eikä Digiroadin leveyttä ole: kaksi 3 m kaistaa, käyttäjä 9.12.2026.
pub const OLETUS_W_M: f64 = 6.0;
/// Yhteisen pyörä- ja kävelytien siirto w/4, kun w = 3 m, käyttäjä 9.12.2026.
pub const KEVYT_SIIRTO_M: f64 = 0.75;
/// Kävelyn keskikohta ajoradan reunan ulkopuolella pientareella, käyttäjä 9.12.2026.
pub const KAVELY_ULKONA_M: f64 = 0.2;

/// Liukuva mediaani yhdeksästä naapurista (±20 m), jotta risteyksen suu (enintään 4 pistettä) ei levitä viivaa.
pub fn mediaani9(x: &[f64]) -> Vec<f64> {
    let n = x.len();
    (0..n).map(|i| {
        // Ikkuna ±4 pistettä, päissä yksipuolinen: viivan pää on risteyksessä, jonka suu levittäisi reunan.
        let mut w: Vec<f64> = x[i.saturating_sub(4)..(i + 5).min(n)].to_vec();
        w.sort_by(|a, b| a.partial_cmp(b).unwrap());
        w[w.len() / 2]
    }).collect()
}

/// Alkuperäisten kärkien järjestysnumerot funktion tihenna tuloksessa samalla välillä: kärjen i paikka on kärkeä edeltävien
/// sivujen osien määrän summa.
pub fn tihennetyt_karjet(c: &[f64], vali: f64) -> Vec<usize> {
    let n = c.len() / 2;
    let mut out = Vec::with_capacity(n); let mut k0 = 0;
    for i in 0..n {
        out.push(k0);
        if i + 1 < n {
            let (dx, dy) = (c[2 * i + 2] - c[2 * i], c[2 * i + 3] - c[2 * i + 1]);
            k0 += ((dx * dx + dy * dy).sqrt() / vali).ceil().max(1.0) as usize;
        }
    }
    out
}

/// Viiva tihennettynä: alkuperäiset kärjet säilyvät, ja kukin sivu jaetaan yhtä pitkiin osiin, enintään `vali` metriä.
/// Tasajako antaa käännetylle viivalle käännetyt pisteet, joten molemmat kulkusuunnat käyttävät samoja mittauksia.
pub fn tihenna(c: &[f64], vali: f64) -> Vec<f64> {
    let n = c.len() / 2;
    let mut out = Vec::with_capacity(c.len());
    for i in 0..n {
        out.push(c[2 * i]); out.push(c[2 * i + 1]);
        if i + 1 < n {
            let (dx, dy) = (c[2 * i + 2] - c[2 * i], c[2 * i + 3] - c[2 * i + 1]);
            let k = ((dx * dx + dy * dy).sqrt() / vali).ceil().max(1.0) as usize;
            for j in 1..k { let t = j as f64 / k as f64; out.push(c[2 * i] + dx * t); out.push(c[2 * i + 1] + dy * t); }
        }
    }
    out
}

/// Ajoradan reunat pisteittäin viivan suunnassa metreinä: o keskiviivasta oikealle d_O ja v vasemmalle d_V,
/// tietomalli.md osio Kulkutapojen sivuttainen sijainti. Digiroadin leveydestä W molemmat ovat W/2.
#[derive(Clone, Debug, PartialEq)]
pub struct Reunat { pub o: Vec<f64>, pub v: Vec<f64>, pub tihea: bool }
impl Reunat {
    pub fn vakio(n: usize, d: f64) -> Reunat { Reunat { o: vec![d; n], v: vec![d; n], tihea: false } }
    /// Reunat vastakkaiseen kulkusuuntaan: järjestys käännetään ja puolet vaihtuvat.
    pub fn kaanna(&self) -> Reunat { Reunat { o: self.v.iter().rev().copied().collect(), v: self.o.iter().rev().copied().collect(), tihea: self.tihea } }
    /// Viiva siirrettynä osuudella f leveydestä W kulkusuunnan oikealle, kun W on kaksi kertaa oman puolen d: f > 0 siirtää
    /// oikealle 2 f d_O ja f < 0 vasemmalle 2 |f| d_V. Auto 0,25, pyörä 0,375 ja kävely -0,5 ovat siis 0,5 d, 0,75 d ja d.
    pub fn siirra(&self, c: &[f64], f: f64) -> Vec<f64> {
        // Kävely (f = -0,5) pientareella: keskikohta KAVELY_ULKONA_M ajoradan reunan ulkopuolella, käyttäjä 9.12.2026.
        let lisa = if f <= -0.5 + 1e-9 { KAVELY_ULKONA_M } else { 0.0 };
        self.siirra_lisalla(c, f, lisa)
    }
    /// Ajoradan reunaviivat (oikea, vasen) viivan c kulkusuuntaan: siirto d_O oikealle ja d_V vasemmalle samoilla
    /// pisteittäisillä reunoilla ja mediaanilla kuin kaistojen siirrossa, ilman kävelyn lisäystä KAVELY_ULKONA_M.
    /// Virheenjäljitys, ympäristömuuttuja TIEVERKKO_REUNAT; vasemman reunan määritelmä on oletus, review 13.12.2026.
    pub fn reunaviivat(&self, c: &[f64]) -> (Vec<f64>, Vec<f64>) {
        (self.siirra_lisalla(c, 0.5, 0.0), self.siirra_lisalla(c, -0.5, 0.0))
    }
    fn siirra_lisalla(&self, c: &[f64], f: f64, lisa: f64) -> Vec<f64> {
        // Pisteittäiset reunat tasoitetaan mediaanilla yhdeksästä naapurista, jotta liittymän levennys ei tee viivaan piikkiä.
        let puoli = if f >= 0.0 { &self.o } else { &self.v };
        let r = if self.tihea { mediaani9(puoli) } else { puoli.clone() };
        let d: Vec<f64> = r.iter().map(|x| -2.0 * f * x + lisa).collect();
        if self.tihea { siirra_pisteittain(&tihenna(c, TIHENNYS_M), &d) } else { siirra_pisteittain(c, &d) }
    }
}

/// Geometrian osien koordinaatit; tyhjä geometria ei anna osia.
pub fn parts(g: &Geometry) -> Vec<Vec<f64>> {
    if g.is_empty().unwrap_or(true) { return vec![]; }
    let n = g.get_num_geometries().unwrap_or(1);
    match g.geometry_type() {
        geos::GeometryTypes::Point | geos::GeometryTypes::LineString => vec![from_geos(g)],
        _ => (0..n).flat_map(|i| { let p = g.get_geometry_n(i).unwrap(); if p.is_empty().unwrap_or(true) { None } else { Some(from_geos(&p)) } }).collect(),
    }
}

#[cfg(test)]
mod reunatestit {
    use super::*;
    #[test]
    fn tihennetyt_karjet_osuvat_karkiin() {
        let c = [0.0, 0.0, 12.0, 0.0, 12.0, 3.0, 12.0, 3.0, 20.0, 3.0];
        let t = tihenna(&c, 5.0);
        let k = tihennetyt_karjet(&c, 5.0);
        assert_eq!(k.len(), 5);
        for (i, j) in k.iter().enumerate() { assert_eq!((t[2 * j], t[2 * j + 1]), (c[2 * i], c[2 * i + 1])); }
    }

    #[test]
    fn reunat_pisteittain_ja_kaannetty() {
        // Viiva pohjoiseen, d_O 6 alussa ja 2 lopussa, d_V 4.
        let c = [0.0, 0.0, 0.0, 10.0, 0.0, 20.0];
        let r = Reunat { o: vec![6.0, 4.0, 2.0], v: vec![4.0, 4.0, 4.0], tihea: false };
        // auto 0,25 W eli 0,5 d_O oikealle eli itään
        assert_eq!(r.siirra(&c, 0.25), vec![3.0, 0.0, 2.0, 10.0, 1.0, 20.0]);
        // kävely -0,5 W eli d_V vasemmalle ja KAVELY_ULKONA_M reunan ulkopuolelle, käyttäjä 9.12.2026
        let k = r.siirra(&c, -0.5);
        let ulos = 4.0 + KAVELY_ULKONA_M;
        assert!((k[0] + ulos).abs() < 1e-9 && (k[k.len() - 2] + ulos).abs() < 1e-9, "{k:?}");
        // vastasuunta: oikea puoli on alkuperäinen vasen
        let rk = r.kaanna();
        assert_eq!(rk.o, vec![4.0, 4.0, 4.0]);
        assert_eq!(rk.v, vec![2.0, 4.0, 6.0]);
        // Digiroad W = 800 cm: sama kuin aiempi offset_curve(-W/100 * f)
        // tihennys 5 m: 10 m sivu kahtia, käännetty viiva antaa käännetyt pisteet
        let t = tihenna(&c, 5.0);
        assert_eq!(t, vec![0.0, 0.0, 0.0, 5.0, 0.0, 10.0, 0.0, 15.0, 0.0, 20.0]);
        let k2: Vec<f64> = tihenna(&[0.0, 20.0, 0.0, 10.0, 0.0, 0.0], 5.0).chunks(2).rev().flatten().copied().collect();
        assert_eq!(k2, t);
        // Pisteittäinen reuna, jossa päässä risteyksen suu (12 m): mediaani poistaa sen, auto pysyy 0,5 d = 2 m.
        let rt = Reunat { o: vec![12.0, 4.0, 4.0, 4.0, 4.0], v: vec![4.0; 5], tihea: true };
        let s = rt.siirra(&c, 0.25);
        assert!((s[0] - 2.0).abs() < 1e-9 && (s[s.len() - 2] - 2.0).abs() < 1e-9, "{s:?}");
        assert_eq!(Reunat::vakio(3, 4.0).siirra(&c, 0.375), offset_curve(&c, -3.0));
    }

    #[test]
    fn reunaviivojen_vali_on_leveys_ja_oikea_reuna_oikealla() {
        // Itään kulkeva suora, leveys L = 7 m eli d = 3,5 m kummallekin puolelle.
        let c = vec![0.0, 0.0, 10.0, 0.0, 20.0, 0.0];
        let (o, v) = Reunat::vakio(3, 3.5).reunaviivat(&c);
        // Vakioleveydellä GEOS voi jättää suoran välipisteet pois, joten verrataan kaikkia jäljelle jääneitä pisteitä.
        assert!(o.len() >= 4 && v.len() >= 4);
        for (po, pv) in o.chunks(2).zip(v.chunks(2)) {
            assert!((pv[1] - po[1] - 7.0).abs() < 1e-6, "reunojen väli ei ole 7 m");
            assert!(po[1] < 0.0 && pv[1] > 0.0, "oikea reuna ei ole kulkusuunnan oikealla");
        }
        // Pisteittäiset eri leveydet: oikealla 2 m, vasemmalla 5 m.
        let (o, v) = Reunat { o: vec![2.0; 3], v: vec![5.0; 3], tihea: false }.reunaviivat(&c);
        assert!(o.chunks(2).all(|p| (p[1] + 2.0).abs() < 1e-6) && v.chunks(2).all(|p| (p[1] - 5.0).abs() < 1e-6));
        // Pisteittäin vaihtuva leveys kulkee pisteittäisen siirron kautta, ja pisteitä on yhtä monta kuin viivassa.
        let (o, v) = Reunat { o: vec![2.0, 3.0, 4.0], v: vec![5.0, 5.5, 5.0], tihea: false }.reunaviivat(&c);
        assert_eq!((o.len(), v.len()), (6, 6));
        for i in 0..3 { assert!((v[2 * i + 1] - o[2 * i + 1] - [7.0, 8.5, 9.0][i]).abs() < 1e-6, "pisteittäinen leveys väärin"); }
    }
}
