//! Risteyssolmujen päiden yhteensovitus, käyttäjä 9.12.2026: jokainen rivi siirretään sivuun erikseen, joten saman
//! solmun ja kulkutaparyhmän rivien siirretyt päät eivät kohtaa. Kahden pään viivojen jatkeiden leikkauspiste on
//! ehdokas, kun se on enintään RAJA_M kummastakin päästä ja suuntaero on yli 30°. Pää siirtyy lähimpään hyväksyttyyn
//! ehdokkaaseen. Suorassa jatkeessa (suuntaero alle 30°) päät siirtyvät yhteiseen keskipisteeseen.
//! Solmujen tunnisteet eivät muutu, vain viivan päätepisteen koordinaatti.

use std::collections::HashMap;

/// Suurin siirto metreinä, noin kaksi kertaa reunaetäisyys.
pub const RAJA_M: f64 = 6.0;
/// Matka metreinä, jolla pään siirto liukuu nollaan.
pub const LIUKU_M: f64 = 10.0;

fn ryhma(tags: &str) -> &'static str {
    let t: Vec<&str> = tags.split(',').collect();
    if t.contains(&"car") { "car" } else if t.contains(&"bicycle") { "bicycle" } else { "walk" }
}

struct Paa { rivi: usize, alku: bool, p: (f64, f64), d: (f64, f64) }

/// Paikallinen metrikoordinaatisto lat0:n ympärillä.
fn m(lon: f64, lat: f64, k: f64) -> (f64, f64) { (lon * 111320.0 * k, lat * 111320.0) }

/// Sovittaa päät taulussa segmentti (ll DOUBLE[]). Palauttaa siirrettyjen päiden määrän.
pub fn sovita(con: &duckdb::Connection) -> usize {
    let mut st = con.prepare("SELECT id, s, e, ll, tags FROM segmentti").unwrap();
    let mut rivit: Vec<(i64, i64, i64, Vec<f64>, String)> = st.query_map([], |r| {
        let ll: duckdb::types::Value = r.get(3)?;
        let v = match ll { duckdb::types::Value::List(l) => l.into_iter().map(|x| match x { duckdb::types::Value::Double(d) => d, _ => 0.0 }).collect(), _ => vec![] };
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, v, r.get(4)?))
    }).unwrap().map(|x| x.unwrap()).collect();
    let lat0 = rivit.iter().find(|r| r.3.len() >= 2).map(|r| r.3[1]).unwrap_or(60.0);
    let k = lat0.to_radians().cos();
    let mut solmut: HashMap<(i64, &'static str), Vec<Paa>> = HashMap::new();
    for (i, r) in rivit.iter().enumerate() {
        let n = r.3.len() / 2;
        if n < 2 { continue; }
        let g = ryhma(&r.4);
        for alku in [true, false] {
            let (a, b) = if alku { (0, 1) } else { (n - 1, n - 2) };
            let p = m(r.3[2 * a], r.3[2 * a + 1], k);
            let q = m(r.3[2 * b], r.3[2 * b + 1], k);
            let (dx, dy) = (q.0 - p.0, q.1 - p.1);
            let l = (dx * dx + dy * dy).sqrt();
            if l < 1e-6 { continue; }
            solmut.entry((if alku { r.1 } else { r.2 }, g)).or_default().push(Paa { rivi: i, alku, p, d: (dx / l, dy / l) });
        }
    }
    let mut uudet: Vec<(usize, bool, (f64, f64))> = vec![];
    // Saapuva pää (rivin loppu) ja lähtevä pää (toisen rivin alku) pariutetaan ahneesti pienimmän siirron mukaan,
    // ja kumpikin pää siirtyy parin kohtaamispisteeseen. Vastasuunnan rivi (U-käännös) ei ole pari.
    // Pariton pää siirtyy lähimpään jo valittuun vastakkaisen roolin pisteeseen RAJA_M:n sisällä.
    for paat in solmut.values() {
        if paat.len() < 2 { continue; }
        let mut parit: Vec<(f64, usize, usize, (f64, f64))> = vec![];
        for (ia, a) in paat.iter().enumerate() {
            if a.alku { continue; }
            for (ib, b) in paat.iter().enumerate() {
                if !b.alku || a.rivi == b.rivi { continue; }
                let (ra, rb) = (&rivit[a.rivi], &rivit[b.rivi]);
                if ra.1 == rb.2 && ra.2 == rb.1 { continue; }
                let cos = a.d.0 * b.d.0 + a.d.1 * b.d.1;
                let x = if cos < -0.866 {
                    ((a.p.0 + b.p.0) / 2.0, (a.p.1 + b.p.1) / 2.0)
                } else if cos > 0.866 {
                    continue;
                } else {
                    let det = a.d.0 * (-b.d.1) - a.d.1 * (-b.d.0);
                    if det.abs() < 1e-9 { continue; }
                    let (rx, ry) = (b.p.0 - a.p.0, b.p.1 - a.p.1);
                    let t = (rx * (-b.d.1) - ry * (-b.d.0)) / det;
                    let u = (a.d.0 * ry - a.d.1 * rx) / det;
                    if t.abs() > RAJA_M || u.abs() > RAJA_M { continue; }
                    (a.p.0 + t * a.d.0, a.p.1 + t * a.d.1)
                };
                let sa = ((x.0 - a.p.0).powi(2) + (x.1 - a.p.1).powi(2)).sqrt();
                let sb = ((x.0 - b.p.0).powi(2) + (x.1 - b.p.1).powi(2)).sqrt();
                if sa > RAJA_M || sb > RAJA_M { continue; }
                parit.push((sa + sb, ia, ib, x));
            }
        }
        parit.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
        let mut piste: Vec<Option<(f64, f64)>> = vec![None; paat.len()];
        for (_, ia, ib, x) in parit { if piste[ia].is_none() && piste[ib].is_none() { piste[ia] = Some(x); piste[ib] = Some(x); } }
        let valitut: Vec<(bool, (f64, f64))> = paat.iter().zip(&piste).filter_map(|(p, x)| x.map(|x| (p.alku, x))).collect();
        for (i, p) in paat.iter().enumerate() {
            let x = piste[i].or_else(|| valitut.iter().filter(|(alku, _)| *alku != p.alku)
                .map(|(_, x)| (*x, ((x.0 - p.p.0).powi(2) + (x.1 - p.p.1).powi(2)).sqrt()))
                .filter(|(_, s)| *s <= RAJA_M).min_by(|a, b| a.1.partial_cmp(&b.1).unwrap()).map(|(x, _)| x));
            if let Some(x) = x { if ((x.0 - p.p.0).powi(2) + (x.1 - p.p.1).powi(2)).sqrt() > 0.01 { uudet.push((p.rivi, p.alku, x)); } }
        }
    }
    for &(i, alku, x) in &uudet {
        let r = &mut rivit[i];
        let n = r.3.len() / 2;
        // Siirto liukuu pois LIUKU_M:n matkalla, jotta viivaan ei tule taitetta pään viereen; enintään puoli riviä.
        let j0 = if alku { 0 } else { n - 1 };
        let (dx, dy) = (x.0 / (111320.0 * k) - r.3[2 * j0], x.1 / 111320.0 - r.3[2 * j0 + 1]);
        let pit: f64 = (1..n).map(|i| (((r.3[2 * i] - r.3[2 * i - 2]) * 111320.0 * k).powi(2) + ((r.3[2 * i + 1] - r.3[2 * i - 1]) * 111320.0).powi(2)).sqrt()).sum();
        let liuku = LIUKU_M.min(pit / 2.0).max(1e-6);
        let mut matka = 0.0;
        for s in 0..n {
            let j = if alku { s } else { n - 1 - s };
            if s > 0 {
                let jp = if alku { j - 1 } else { j + 1 };
                matka += (((r.3[2 * j] - r.3[2 * jp]) * 111320.0 * k).powi(2) + ((r.3[2 * j + 1] - r.3[2 * jp + 1]) * 111320.0).powi(2)).sqrt();
            }
            let w = 1.0 - matka / liuku;
            if w <= 0.0 { break; }
            r.3[2 * j] += dx * w;
            r.3[2 * j + 1] += dy * w;
        }
    }
    let mut up = con.prepare("UPDATE segmentti SET ll = ?::DOUBLE[] WHERE id = ?").unwrap();
    let mut muuttuneet: Vec<usize> = uudet.iter().map(|u| u.0).collect();
    muuttuneet.sort(); muuttuneet.dedup();
    for i in muuttuneet {
        let r = &rivit[i];
        let lista = format!("[{}]", r.3.iter().map(|v| format!("{v:.9}")).collect::<Vec<_>>().join(","));
        up.execute(duckdb::params![lista, r.0]).unwrap();
    }
    uudet.len()
}
