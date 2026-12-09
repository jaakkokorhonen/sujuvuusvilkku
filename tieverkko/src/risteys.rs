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
/// Suurin etäisyys metreinä umpipään ja OSM-kääntöpaikan välillä, jotta umpipäässä on kääntöpaikka.
pub const KAANTOPAIKKA_M: f64 = 10.0;

fn ryhma(tags: &str) -> &'static str {
    let t: Vec<&str> = tags.split(',').collect();
    if t.contains(&"car") { "car" } else if t.contains(&"bicycle") { "bicycle" } else { "walk" }
}

/// Käyttäjä 10.12.2026: pistoke on umpipää, jossa ei käännytä, eikä pistoon tehdä U-käännöstä. Umpipää, jonka päätesolmussa
/// tai sen lähellä (KAANTOPAIKKA_M) on OSM-kääntöpaikka (highway=turning_circle tai turning_loop), säilyttää U-käännöksen.
/// Sääntö koskee kaikkia tieluokkia.
fn u_sallittu(paita: usize, p: (f64, f64), kaantopaikat: &[(f64, f64)]) -> bool {
    paita == 2 && kaantopaikat.iter().any(|q| ((q.0 - p.0).powi(2) + (q.1 - p.1).powi(2)).sqrt() <= KAANTOPAIKKA_M)
}

/// OSM-kääntöpaikat paikallisessa metrikoordinaatistossa. Taulu kaantopaikka syntyy lähteiden luvussa.
fn lue_kaantopaikat(con: &duckdb::Connection, k: f64) -> Vec<(f64, f64)> {
    let Ok(mut st) = con.prepare("SELECT lon, lat FROM kaantopaikka ORDER BY id") else { return vec![] };
    st.query_map([], |r| Ok(m(r.get(0)?, r.get(1)?, k))).unwrap().map(|x| x.unwrap()).collect()
}

struct Paa { rivi: usize, alku: bool, p: (f64, f64), d: (f64, f64) }

/// Paikallinen metrikoordinaatisto lat0:n ympärillä.
fn m(lon: f64, lat: f64, k: f64) -> (f64, f64) { (lon * 111320.0 * k, lat * 111320.0) }

/// Sovittaa päät taulussa segmentti (ll DOUBLE[]). Palauttaa siirrettyjen päiden määrän.
pub fn sovita(con: &duckdb::Connection) -> usize {
    let mut st = con.prepare("SELECT id, s, e, ll, tags FROM segmentti ORDER BY s, e, tags, ll::VARCHAR").unwrap();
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
    let pol = lue_polygonit(con, &rivit, k);
    let kaantopaikat: Vec<(f64, f64)> = lue_kaantopaikat(con, k);
    let (mut u_ehdokkaat, mut u_ennen) = (0usize, 0usize);
    eprintln!("risteys: ajoratapolygoneja {}", pol.len());
    let mut uudet: Vec<(usize, bool, Vec<(f64, f64)>)> = vec![];
    let (mut u_tehty, mut u_umpipaat) = (0usize, 0usize);
    // Saapuva pää (rivin loppu) ja lähtevä pää (toisen rivin alku) pariutetaan ahneesti pienimmän siirron mukaan,
    // ja kumpikin pää siirtyy parin kohtaamispisteeseen. Vastasuunnan rivi (U-käännös) ei ole pari.
    // Pariton pää siirtyy lähimpään jo valittuun vastakkaisen roolin pisteeseen RAJA_M:n sisällä.
    // Solmut avainjärjestyksessä: saman rivin molempien päiden siirrot vaikuttavat toisiinsa, joten järjestys ei saa riippua HashMapista.
    for paat in jarjestyksessa(&solmut) {
        if paat.len() < 2 { continue; }
        if paat.len() == 2 && !u_sallittu(2, paat[0].p, &kaantopaikat) && rivit[paat[0].rivi].1 == rivit[paat[1].rivi].2 && rivit[paat[0].rivi].2 == rivit[paat[1].rivi].1 { u_umpipaat += 1; }
        let mut parit: Vec<(f64, usize, usize, (f64, f64))> = vec![];
        for (ia, a) in paat.iter().enumerate() {
            if a.alku { continue; }
            for (ib, b) in paat.iter().enumerate() {
                if !b.alku || a.rivi == b.rivi { continue; }
                let (ra, rb) = (&rivit[a.rivi], &rivit[b.rivi]);
                let u = ra.1 == rb.2 && ra.2 == rb.1;
                if u {
                    // U-käännös vain umpipäässä, ja vain polygonin reunaa seuraten.
                    if paat.len() == 2 { u_ennen += 1; }
                    if u_sallittu(paat.len(), a.p, &kaantopaikat) { parit.push((0.0, ia, ib, a.p)); u_ehdokkaat += 1; }
                    continue;
                }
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
        parit.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap().then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
        let mut piste: Vec<Option<(f64, f64)>> = vec![None; paat.len()];
        let mut polut: Vec<Option<Vec<(f64, f64)>>> = vec![None; paat.len()];
        for (_, ia, ib, x) in parit {
            if piste[ia].is_some() || piste[ib].is_some() { continue; }
            let (ra, rb) = (&rivit[paat[ia].rivi], &rivit[paat[ib].rivi]);
            let u = ra.1 == rb.2 && ra.2 == rb.1;
            match polku(&pol, &paat[ia], &paat[ib], u) {
                Some((pa, pb)) => { if u { u_tehty += 1; } piste[ia] = Some(*pa.last().unwrap()); piste[ib] = piste[ia]; polut[ia] = Some(pa); polut[ib] = Some(pb); }
                None if !u => { piste[ia] = Some(x); piste[ib] = Some(x); }
                None => {}
            }
        }
        let valitut: Vec<(bool, (f64, f64))> = paat.iter().zip(&piste).filter_map(|(p, x)| x.map(|x| (p.alku, x))).collect();
        for (i, p) in paat.iter().enumerate() {
            let x = piste[i].or_else(|| valitut.iter().filter(|(alku, _)| *alku != p.alku)
                .map(|(_, x)| (*x, ((x.0 - p.p.0).powi(2) + (x.1 - p.p.1).powi(2)).sqrt()))
                .filter(|(_, s)| *s <= RAJA_M).min_by(|a, b| a.1.partial_cmp(&b.1).unwrap()).map(|(x, _)| x));
            if let Some(v) = polut[i].clone() { uudet.push((p.rivi, p.alku, v)); continue; }
            if let Some(x) = x { if ((x.0 - p.p.0).powi(2) + (x.1 - p.p.1).powi(2)).sqrt() > 0.01 { uudet.push((p.rivi, p.alku, vec![x])); } }
        }
    }
    eprintln!("risteys: U-käännösehdokkaita ennen sääntöä {u_ennen}, sääntöä noudattavia {u_ehdokkaat}, polku löytyi {u_tehty}, pistoja (ei U-käännöstä) {u_umpipaat}");
    for (i, alku, v) in &uudet {
        let (i, alku) = (*i, *alku);
        let x = if alku { *v.last().unwrap() } else { v[0] };
        let r = &mut rivit[i];
        // Polun alkua pidemmälle menevät pisteet pois, jotta viiva ei mene ensin ohi ja palaa.
        if v.len() > 1 {
            let t = (x.0 / (111320.0 * k), x.1 / 111320.0);
            let d = |r: &[f64], j: usize| ((r[2 * j] - t.0) * k).powi(2) + (r[2 * j + 1] - t.1).powi(2);
            loop {
                let n = r.3.len() / 2;
                if n <= 2 { break; }
                if alku { if d(&r.3, 1) < d(&r.3, 0) { r.3.drain(0..2); } else { break; } }
                else if d(&r.3, n - 2) < d(&r.3, n - 1) { r.3.truncate(2 * n - 2); } else { break; }
            }
        }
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
        if v.len() > 1 {
            let ll: Vec<f64> = v.iter().flat_map(|q| [q.0 / (111320.0 * k), q.1 / 111320.0]).collect();
            if alku { let mut uusi = ll[..ll.len() - 2].to_vec(); uusi.extend_from_slice(&r.3); r.3 = uusi; } else { r.3.extend_from_slice(&ll[2..]); }
        }
    }
    let mut up = con.prepare("UPDATE segmentti SET ll = ?::DOUBLE[] WHERE id = ?").unwrap();
    let mut muuttuneet: Vec<usize> = uudet.iter().map(|u| u.0).collect();
    muuttuneet.sort(); muuttuneet.dedup();
    for i in muuttuneet {
        rivit[i].3 = chaikin(&rivit[i].3, 4);
        let r = &rivit[i];
        let lista = format!("[{}]", r.3.iter().map(|v| format!("{v:.9}")).collect::<Vec<_>>().join(","));
        up.execute(duckdb::params![lista, r.0]).unwrap();
    }
    uudet.len()
}

/// Ajoratapolygonit paikallisessa metrikoordinaatistossa ja niiden rajaavat suorakulmiot.
type Polygonit = Vec<(geos::Geometry, [f64; 4])>;

/// WKT:n lon,lat-parit paikallisiksi metreiksi.
fn wkt_m(w: &str, k: f64) -> (String, [f64; 4]) {
    let mut out = String::new();
    let mut num = String::new();
    let mut pari: Vec<f64> = vec![];
    let mut bb = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    let mut lopeta = |num: &mut String, pari: &mut Vec<f64>, out: &mut String| {
        if num.is_empty() { return; }
        pari.push(num.parse().unwrap());
        num.clear();
        if pari.len() == 2 {
            let (x, y) = m(pari[0], pari[1], k);
            bb = [bb[0].min(x), bb[1].min(y), bb[2].max(x), bb[3].max(y)];
            out.push_str(&format!("{x:.3} {y:.3}"));
            pari.clear();
        }
    };
    for c in w.chars() {
        if c.is_ascii_digit() || c == '.' || c == '-' || c == 'e' && !num.is_empty() { num.push(c); continue; }
        lopeta(&mut num, &mut pari, &mut out);
        if c == ' ' && !pari.is_empty() { continue; }
        if c == ' ' && out.ends_with(|ch: char| ch.is_ascii_digit()) { continue; }
        out.push(c);
    }
    lopeta(&mut num, &mut pari, &mut out);
    (out, bb)
}

fn lue_polygonit(con: &duckdb::Connection, rivit: &[(i64, i64, i64, Vec<f64>, String)], k: f64) -> Polygonit {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for r in rivit { for p in r.3.chunks(2) { if p.len() == 2 { x0 = x0.min(p[0]); x1 = x1.max(p[0]); y0 = y0.min(p[1]); y1 = y1.max(p[1]); } } }
    if !x0.is_finite() { return vec![]; }
    let q = format!("WITH g AS (SELECT ST_Transform(ST_MakeValid(geom), 'EPSG:3067', 'EPSG:4326', always_xy := true) g FROM hki_ajorata WHERE geom IS NOT NULL)
        SELECT ST_AsText(g) t FROM g WHERE ST_Intersects(g, ST_MakeEnvelope({x0}, {y0}, {x1}, {y1})) ORDER BY t");
    let Ok(mut st) = con.prepare(&q) else { return vec![] };
    let w: Vec<String> = st.query_map([], |r| r.get(0)).unwrap().filter_map(|x| x.ok()).collect();
    w.iter().filter_map(|w| { let (t, bb) = wkt_m(w, k); geos::Geometry::new_from_wkt(&t).ok().map(|g| (g, bb)) }).collect()
}

fn piste(p: (f64, f64)) -> geos::Geometry { geos::Geometry::new_from_wkt(&format!("POINT ({} {})", p.0, p.1)).unwrap() }
fn xy(g: &geos::Geometry) -> (f64, f64) { use geos::Geom; (g.get_x().unwrap(), g.get_y().unwrap()) }

/// Käyttäjä 9.12.2026: ajolinja seuraa ajoratapolygonin reunan muotoa. Saapuvan pään a ja lähtevän pään b välille
/// tehdään polku polygonin reunan suuntaisesti samalla etäisyydellä reunasta kuin päät. Palauttaa a:n jatkon ja b:n alun,
/// jotka kohtaavat polun puolivälissä. Kääntöpaikalla (u = U-käännös) polku kiertää tien pään ympäri.
fn polku(pol: &Polygonit, a: &Paa, b: &Paa, u: bool) -> Option<(Vec<(f64, f64)>, Vec<(f64, f64)>)> {
    use geos::Geom;
    let c = ((a.p.0 + b.p.0) / 2.0, (a.p.1 + b.p.1) / 2.0);
    let r = 30.0;
    let lahella: Vec<geos::Geometry> = pol.iter().filter(|(_, bb)| bb[0] < c.0 + r && bb[2] > c.0 - r && bb[1] < c.1 + r && bb[3] > c.1 - r).map(|(g, _)| Clone::clone(g)).collect();
    if lahella.is_empty() { return None; }
    let un = geos::Geometry::create_geometry_collection(lahella).ok()?.unary_union().ok()?;
    let (pa, pb) = (piste(a.p), piste(b.p));
    let raja = un.boundary().ok()?;
    // Etäisyys reunasta mitataan 8 m ennen päätä, jotta kääntöpaikan tai risteyksen levennys ei pienennä sitä.
    let (qa, qb) = (piste((a.p.0 + 8.0 * a.d.0, a.p.1 + 8.0 * a.d.1)), piste((b.p.0 + 8.0 * b.d.0, b.p.1 + 8.0 * b.d.1)));
    let sa = qa.distance(&raja).ok()? * if un.contains(&qa).ok()? { 1.0 } else { -1.0 };
    let sb = qb.distance(&raja).ok()? * if un.contains(&qb).ok()? { 1.0 } else { -1.0 };
    if (sa - sb).abs() > 1.5 || sa.abs() > 6.0 { return None; }
    let e = (sa + sb) / 2.0;
    let ins = if e.abs() < 0.05 { un } else { un.buffer(-e, 8).ok()? };
    let bd = ins.boundary().ok()?;
    let mut paras: Option<(f64, geos::Geometry)> = None;
    for i in 0..bd.get_num_geometries().ok()?.max(1) {
        let g = geos::Geometry::new_from_wkt(&bd.get_geometry_n(i).ok()?.to_wkt().ok()?).ok()?;
        let d = g.distance(&pa).ok()? + g.distance(&pb).ok()?;
        if paras.as_ref().is_none_or(|(pd, _)| d < *pd) { paras = Some((d, g)); }
    }
    let (d, ring) = paras?;
    if d > if u { 20.0 } else { 6.0 } { return None; }
    let l = ring.length().ok()?;
    // Kääntöpaikalla polku alkaa kohdasta, jossa rivi vielä kulkee kaistallaan, eikä tien päästä, joka on levennyksen keskellä.
    let (ta, tb) = if u { (ring.project(&qa).ok()?, ring.project(&qb).ok()?) } else { (ring.project(&pa).ok()?, ring.project(&pb).ok()?) };
    let eteen = (tb - ta).rem_euclid(l);
    let naytteet = |pit: f64, suunta: f64| -> Vec<(f64, f64)> {
        let n = (pit.ceil() as usize).max(1);
        (0..=n).map(|i| xy(&ring.interpolate((ta + suunta * pit * i as f64 / n as f64).rem_euclid(l)).unwrap())).collect()
    };
    let (pf, pt) = (naytteet(eteen, 1.0), naytteet(l - eteen, -1.0));
    let p = if u {
        // Kääntöpaikka: kaari, jonka keskikohta on kauempana tien suunnassa eli tien päässä.
        let ulos = |v: &Vec<(f64, f64)>| { let q = v[v.len() / 2]; (q.0 - c.0) * -a.d.0 + (q.1 - c.1) * -a.d.1 };
        let p = if ulos(&pf) >= ulos(&pt) { pf } else { pt };
        if p.len() > 80 { return None; }
        p
    } else {
        let p = if eteen <= l - eteen { pf } else { pt };
        let jae = ((b.p.0 - a.p.0).powi(2) + (b.p.1 - a.p.1).powi(2)).sqrt();
        if (p.len() - 1) as f64 > 1.5 * jae + 3.0 { return None; }
        p
    };
    let m = p.len() / 2;
    Some((p[..=m].to_vec(), p[m..].to_vec()))
}

/// Chaikinin kulmanleikkaus, käyttäjä 9.12.2026: jokainen väli korvataan pisteillä 1/4 ja 3/4, päätepisteet pysyvät.
/// Affiininen, joten toimii suoraan lon,lat-pareille.
pub fn chaikin(ll: &[f64], kierrokset: usize) -> Vec<f64> {
    let mut v: Vec<(f64, f64)> = ll.chunks(2).map(|p| (p[0], p[1])).collect();
    for _ in 0..kierrokset {
        if v.len() < 3 { break; }
        let mut u = vec![v[0]];
        for w in v.windows(2) {
            let ((x0, y0), (x1, y1)) = (w[0], w[1]);
            u.push((0.75 * x0 + 0.25 * x1, 0.75 * y0 + 0.25 * y1));
            u.push((0.25 * x0 + 0.75 * x1, 0.25 * y0 + 0.75 * y1));
        }
        u.push(*v.last().unwrap());
        v = u;
    }
    v.iter().flat_map(|p| [p.0, p.1]).collect()
}

/// HashMapin arvot avainjärjestyksessä, jotta ajojen tulos ei riipu satunnaisesta iterointijärjestyksestä.
fn jarjestyksessa<K: Ord, V>(m: &HashMap<K, V>) -> Vec<&V> {
    let mut v: Vec<(&K, &V)> = m.iter().collect();
    v.sort_by(|a, b| a.0.cmp(b.0));
    v.into_iter().map(|(_, x)| x).collect()
}

#[cfg(test)]
mod testit {
    use super::*;

    #[test]
    fn pisto_ei_saa_u_kaantoa_kaantopaikka_saa() {
        let kp = [(100.0, 100.0)];
        assert!(u_sallittu(2, (103.0, 100.0), &kp));
        assert!(!u_sallittu(2, (150.0, 100.0), &kp));
        assert!(!u_sallittu(2, (100.0, 100.0), &[]));
        assert!(!u_sallittu(3, (100.0, 100.0), &kp));
    }

    #[test]
    fn solmut_kasitellaan_avainjarjestyksessa() {
        for _ in 0..20 {
            let mut m: HashMap<(i64, &'static str), i64> = HashMap::new();
            for i in (0..50).rev() { m.insert((i, if i % 2 == 0 { "a" } else { "b" }), i); }
            let v: Vec<i64> = jarjestyksessa(&m).into_iter().copied().collect();
            assert_eq!(v, (0..50).collect::<Vec<_>>());
        }
    }
}
