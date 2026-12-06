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

/// Geometrian osien koordinaatit; tyhjä geometria ei anna osia.
pub fn parts(g: &Geometry) -> Vec<Vec<f64>> {
    if g.is_empty().unwrap_or(true) { return vec![]; }
    let n = g.get_num_geometries().unwrap_or(1);
    match g.geometry_type() {
        geos::GeometryTypes::Point | geos::GeometryTypes::LineString => vec![from_geos(g)],
        _ => (0..n).flat_map(|i| { let p = g.get_geometry_n(i).unwrap(); if p.is_empty().unwrap_or(true) { None } else { Some(from_geos(&p)) } }).collect(),
    }
}
