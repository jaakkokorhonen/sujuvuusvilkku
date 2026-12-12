//! Alikomento tarkista: julkaisun tarkistukset aluetiedostoista ALUE.db, julkaisuohjeen vaihe 4.
//! Korvaa sessiorepon työkalut tyokalut/tieverkko/tarkista.mts ja ketjut.py, ehdot ja tulostemuoto ovat samat.
//! Ajo: tieverkko tarkista KANSIO
//! - päällekkäisiä: sama alku- ja loppusolmun pari samalla kulkutavalla useammin kuin kerran. Jalkakäytävän
//!   footway-segmentit ja kahden pisteen segmentit eivät ole mukana, sama sääntö kuin yksikkötestissä.
//! - silmukoita: segmentit, joiden alku- ja loppusolmu ovat samat.
//! - taajama>200m: taajama-tagilla yli 200,5 metrin segmentit, pituus palloetäisyytenä.
//! - rajasolmullisia: segmentit, joiden alku- tai loppusolmu on negatiivinen eli raja- tai välisolmu.
//! - ketjut: saman tien vastakkaisten suuntien taajamaketjut A->B ja B->A samalla tagilla, joiden välisolmut eroavat.
//!   Välisolmu on negatiivinen, ja sillä on tasan kaksi naapuria.
//! - solmut: eri päätesolmut kaikista tiedostoista: maastotietokannan solmut 2e15 alkaen, väli 1e15-2e15,
//!   negatiiviset ja muut eli OSM-solmut.
use std::collections::{HashMap, HashSet};

const R: f64 = 6371008.8;

/// Sama kuin src/network.ts modeBits: kulkutavan sanat viidellä kielellä.
fn mode_bits(tags: &str) -> u8 {
    let mut b = 0;
    for t in tags.split(',') {
        b |= match t.trim() {
            "car" | "autoilu" | "bilkorning" | "coche" | "autoelu" => 1,
            "bicycle" | "pyoraily" | "cykling" | "bicicleta" | "pyoraely" => 2,
            "walk" | "kavely" | "gang" | "a_pie" => 4,
            "running" | "juoksu" | "lopning" | "carrera" => 8,
            _ => 0,
        };
    }
    b
}

/// Sama kuin JavaScriptin JSON.stringify luvulle: kokonaisluku ilman desimaaleja.
fn js(x: f64) -> String { if x.fract() == 0.0 { format!("{}", x as i64) } else { format!("{x}") } }

pub fn tarkista(dir: &str) {
    let mut files: Vec<String> = std::fs::read_dir(dir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".db")).collect();
    files.sort();
    let (mut tn, mut tseg, mut tclash, mut tloop, mut tlong, mut tneg, mut tmax) = (0, 0, 0, 0, 0, 0, 0f64);
    let (mut parit, mut eri) = (0, 0);
    let mut ex: Vec<String> = vec![];
    let mut solmut: HashSet<i64> = HashSet::new();
    for f in &files {
        let c = rusqlite::Connection::open_with_flags(format!("{dir}/{f}"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let mut st = c.prepare("SELECT start_node, end_node, geometry, tags FROM segment").unwrap();
        let rows: Vec<(i64, i64, Vec<u8>, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).unwrap().map(|r| r.unwrap()).collect();
        let mut seen: HashMap<(i64, i64), u8> = HashMap::new();
        let (mut clash, mut long, mut neg, mut max_t, mut lp) = (0, 0, 0, 0f64, 0);
        for (a, b, u, t) in &rows {
            solmut.insert(*a); solmut.insert(*b);
            if a == b { lp += 1; }
            if *a < 0 || *b < 0 { neg += 1; }
            let tl: Vec<&str> = t.split(',').collect();
            if tl.contains(&"taajama") {
                let p = |i: usize| i32::from_le_bytes(u[i..i + 4].try_into().unwrap()) as f64 / 1e7;
                let mut l = 0.0;
                let mut i = 8;
                while i < u.len() {
                    let (x0, y0, x1, y1) = (p(i - 8), p(i - 4), p(i), p(i + 4));
                    let rad = std::f64::consts::PI / 180.0;
                    let dx = (x1 - x0) * rad * ((y0 + y1) / 2.0 * rad).cos();
                    let dy = (y1 - y0) * rad;
                    l += R * (dx * dx + dy * dy).sqrt();
                    i += 8;
                }
                if l > 200.5 { long += 1; }
                max_t = max_t.max(l);
            }
            if u.len() <= 16 || tl[0] == "footway" { continue; }
            let bits = mode_bits(t);
            let e = seen.entry((*a, *b)).or_insert(0);
            if *e & bits != 0 { clash += 1; }
            *e |= bits;
        }
        println!("{f} {} päällekkäisiä {clash} silmukoita {lp} taajama>200m {long} rajasolmullisia {neg} pisin taajama {:.1}", rows.len(), max_t);
        tn += 1; tseg += rows.len(); tclash += clash; tloop += lp; tlong += long; tneg += neg; tmax = tmax.max(max_t);
        let (p, e) = ketjut(&rows, f, &mut ex);
        parit += p; eri += e;
    }
    println!("YHTEENSÄ {{\"n\":{tn},\"seg\":{tseg},\"clash\":{tclash},\"loop\":{tloop},\"long\":{tlong},\"neg\":{tneg},\"maxT\":{}}}", js(tmax));
    println!("{{'ketjupareja': {parit}, 'eri_valisolmut': {eri}}}");
    println!("[{}]", ex.join(", "));
    let mtk = solmut.iter().filter(|&&n| n >= 2_000_000_000_000_000).count();
    let vali = solmut.iter().filter(|&&n| (1_000_000_000_000_000..2_000_000_000_000_000).contains(&n)).count();
    let neg = solmut.iter().filter(|&&n| n < 0).count();
    println!("mtk-solmuja {mtk} väli 1e15-2e15 {vali} negatiivisia eli raja- ja välisolmuja {neg} OSM {}", solmut.len() - mtk - vali - neg);
}

/// Ketju: A -> n1 -> ... -> B, jossa välisolmut ovat negatiivisia ja niillä on tasan kaksi naapuria.
/// Virhe: ketju A->B ja ketju B->A samalla tagilla, mutta välisolmujen joukot eroavat.
fn ketjut(rows: &[(i64, i64, Vec<u8>, String)], f: &str, ex: &mut Vec<String>) -> (usize, usize) {
    let mut out: HashMap<i64, Vec<(i64, &str)>> = HashMap::new();
    let mut order: Vec<i64> = vec![];
    let mut nb: HashMap<i64, HashSet<i64>> = HashMap::new();
    for (s, e, _, t) in rows {
        if !out.contains_key(s) { order.push(*s); }
        out.entry(*s).or_default().push((*e, t.as_str()));
        nb.entry(*s).or_default().insert(*e);
        nb.entry(*e).or_default().insert(*s);
    }
    let mid = |n: i64| n < 0 && nb.get(&n).map_or(0, |x| x.len()) == 2;
    let empty = vec![];
    let mut chains: HashMap<(i64, i64, &str), Vec<Vec<i64>>> = HashMap::new();
    let mut corder: Vec<(i64, i64, &str)> = vec![];
    for &a in &order {
        if mid(a) { continue; }
        for &(n, t) in &out[&a] {
            if !mid(n) { continue; }
            let mut seq = vec![n];
            let mut prev = a;
            loop {
                let nx: Vec<&(i64, &str)> = out.get(seq.last().unwrap()).unwrap_or(&empty).iter().filter(|(e, tt)| *e != prev && *tt == t).collect();
                if nx.len() != 1 { break; }
                prev = *seq.last().unwrap();
                let x = nx[0].0;
                if mid(x) && !seq.contains(&x) { seq.push(x); } else {
                    let k = (a, x, t);
                    let mut s = seq.clone(); s.sort();
                    let v = chains.entry(k).or_insert_with(|| { corder.push(k); vec![] });
                    if !v.contains(&s) { v.push(s); }
                    break;
                }
            }
        }
    }
    let (mut pairs, mut bad) = (0, 0);
    for k in &corder {
        let (a, b, t) = *k;
        if a < b {
            if let Some(w) = chains.get(&(b, a, t)) {
                pairs += 1;
                let v = &chains[k];
                if !v.iter().any(|x| w.contains(x)) {
                    bad += 1;
                    if ex.len() < 3 { ex.push(format!("('{f}', {a}, {b}, '{t}')")); }
                }
            }
        }
    }
    (pairs, bad)
}
