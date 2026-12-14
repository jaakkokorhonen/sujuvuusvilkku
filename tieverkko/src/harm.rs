//! Kulkutieverkon harmonisointi, tietomalli.md osio Segmenttien rakennussäännöt. Kunkin kulkutaparyhmän
//! segmentit yhdistetään vähintään ryhmän rajan pituisiksi: läpikulkusolmut pois ja lyhyiden risteysvälien
//! risteykset yhdeksi solmuksi. Pohja: b42 harm.rs, todettu samaksi kuin Pythonin harmonize_segments.
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

#[derive(Default)]
pub struct IdHasher(u64);
impl Hasher for IdHasher {
    fn finish(&self) -> u64 { self.0 }
    fn write(&mut self, b: &[u8]) { for x in b { self.0 = (self.0 ^ *x as u64).wrapping_mul(0x100000001b3); } }
    fn write_i64(&mut self, i: i64) { self.0 = (i as u64).wrapping_mul(0x9E3779B97F4A7C15); self.0 ^= self.0 >> 29; }
    fn write_u64(&mut self, i: u64) { self.write_i64(i as i64) }
}
pub type H = BuildHasherDefault<IdHasher>;
pub type Map<V> = HashMap<i64, V, H>;
pub type Set = HashSet<i64, H>;

#[derive(Clone)]
pub struct Row {
    pub s: i64,
    pub e: i64,
    pub seq: Vec<i64>,
    /// x0,y0,x1,y1,... ETRS-TM35FIN-metreinä
    pub coords: Vec<f64>,
    pub len: f64,
    pub changed: bool,
    pub tag: String,
    pub modes: Vec<String>,
    pub lim: Option<i64>,
    pub taaj: bool,
    pub alive: bool,
    /// main.rs LAHDE_-bitit
    pub lahteet: u8,
    /// Kadun nimi [fi, sv, OSM name], puuttuva tyhjä; kieli valitaan segmentin kunnan mukaan, alueet::lisaa_nimet.
    pub nimi: Vec<String>,
}

pub fn length(c: &[f64]) -> f64 {
    let mut len = 0.0;
    for i in 1..c.len() / 2 {
        len += ((c[2 * i] - c[2 * i - 2]).powi(2) + (c[2 * i + 1] - c[2 * i - 1]).powi(2)).sqrt();
    }
    len
}

/// Kulkutaparyhmät ja rajat: auto 30 m, pyöräily 25 m, kävely ja juoksu yhdessä 22 m (oletuksia).
pub const GROUPS: [(&[&str], f64); 3] = [(&["car"], 30.0), (&["bicycle"], 25.0), (&["walk", "running"], 22.0)];

pub fn harmonize_all(rows: &mut Vec<Row>, nodes: &Map<(f64, f64)>, cross: &HashSet<(i64, i64)>) {
    for (g, l) in GROUPS { harmonize(rows, nodes, cross, g, l); }
}
#[derive(Default)]
pub struct Adj {
    order: Vec<i64>,
    idx: Map<usize>,
    ns: Vec<Vec<i64>>,
}
impl Adj {
    fn add(&mut self, a: i64, b: i64) {
        let n = self.order.len();
        let i = *self.idx.entry(a).or_insert(n);
        if i == n { self.order.push(a); self.ns.push(vec![]); }
        if !self.ns[i].contains(&b) { self.ns[i].push(b); }
    }
    fn get(&self, a: i64) -> &[i64] {
        match self.idx.get(&a) { Some(&i) => &self.ns[i], None => &[] }
    }
}

fn pair(a: i64, b: i64) -> (i64, i64) { if a < b { (a, b) } else { (b, a) } }

fn gm(r: &Row, group: &[&str]) -> Vec<String> {
    r.modes.iter().filter(|m| group.contains(&m.as_str())).cloned().collect()
}
fn in_group(r: &Row, group: &[&str]) -> bool {
    r.alive && r.modes.iter().any(|m| group.contains(&m.as_str()))
}
// take-funktion vaikutus riviin: ryhmän kulkutavat poistetaan, ilman muita kulkutapoja rivi kuolee.
fn strip(r: &mut Row, group: &[&str]) {
    let others: Vec<String> = r.modes.iter().filter(|m| !group.contains(&m.as_str())).cloned().collect();
    if !others.is_empty() { r.modes = others; } else { r.alive = false; }
}

pub fn harmonize(rows: &mut Vec<Row>, _nodes: &Map<(f64, f64)>, cross: &HashSet<(i64, i64)>, group: &[&str], min_len: f64) {
    let keep_crossing = !group.contains(&"car");
    let fixed = |r: &Row| keep_crossing && cross.contains(&(r.s, r.e));
    let mut protected = Set::default();
    if keep_crossing {
        for r in rows.iter() {
            if cross.contains(&(r.s, r.e)) { protected.insert(r.s); protected.insert(r.e); }
        }
    }
    // Umpipäät
    let mut nb0 = Adj::default();
    for r in rows.iter() {
        if in_group(r, group) { nb0.add(r.s, r.e); nb0.add(r.e, r.s); }
    }
    let mut dead_branch: HashSet<(i64, i64)> = HashSet::new();
    for k in 0..nb0.order.len() {
        let d = nb0.order[k];
        if nb0.ns[k].len() != 1 { continue; }
        let (mut prev, mut cur) = (d, nb0.ns[k][0]);
        dead_branch.insert(pair(prev, cur));
        while nb0.get(cur).len() == 2 {
            let nxt = *nb0.get(cur).iter().find(|&&x| x != prev).unwrap();
            prev = cur;
            cur = nxt;
            dead_branch.insert(pair(prev, cur));
            if cur == d { break; }
        }
        dead_branch.insert(pair(d, cur));
    }
    // Vaihe 1
    let mut changed = true;
    while changed {
        changed = false;
        let mut into: Map<Vec<usize>> = Map::default();
        let mut outof: Map<Vec<usize>> = Map::default();
        let mut nb = Adj::default();
        let mut pairs: HashSet<(i64, i64)> = HashSet::new();
        for (i, r) in rows.iter().enumerate() {
            if !in_group(r, group) { continue; }
            into.entry(r.e).or_default().push(i);
            outof.entry(r.s).or_default().push(i);
            nb.add(r.s, r.e);
            nb.add(r.e, r.s);
            pairs.insert(pair(r.s, r.e));
        }
        let mut done = Set::default();
        let empty: Vec<usize> = vec![];
        for k in 0..nb.order.len() {
            let n = nb.order[k];
            let ns = &nb.ns[k];
            if ns.len() != 2 || done.contains(&n) || protected.contains(&n) { continue; }
            let (a_, b_) = (ns[0], ns[1]);
            if a_ == b_ || pairs.contains(&pair(a_, b_)) || done.contains(&a_) || done.contains(&b_) { continue; }
            let inn = into.get(&n).unwrap_or(&empty);
            let out = outof.get(&n).unwrap_or(&empty);
            let mut plan: Vec<(usize, usize)> = vec![];
            let mut ok = true;
            for &i in inn {
                let m: Vec<usize> = out.iter().cloned().filter(|&j| rows[j].e != rows[i].s).collect();
                if m.len() != 1 { ok = false; break; }
                plan.push((i, m[0]));
            }
            if !ok || plan.is_empty() || plan.len() != out.len() { continue; }
            let js: HashSet<usize> = plan.iter().map(|p| p.1).collect();
            if js.len() != plan.len() { continue; }
            if plan.iter().any(|&(i, j)| fixed(&rows[i]) || fixed(&rows[j])) { continue; }
            // Nopeusrajoituksen vaihtuminen on segmentin raja kuten risteys: eri rajoitukset eivät yhdisty.
            if plan.iter().any(|&(i, j)| rows[i].lim != rows[j].lim) { continue; }
            // Rivit yhdistyvät vain, kun ryhmän kulkutavat ovat samat. Muuten yhdistetty rivi saisi vain yhteiset
            // kulkutavat ja strip poistaisi muut, esim. walk,running ja running antaisivat pelkän juoksun ja kävely katkeaisi.
            if plan.iter().any(|&(i, j)| {
                let (mut a, mut b) = (gm(&rows[i], group), gm(&rows[j], group));
                a.sort(); b.sort();
                a != b
            }) { continue; }
            for &(i, j) in &plan {
                let gj = gm(&rows[j], group);
                let modes: Vec<String> = gm(&rows[i], group).into_iter().filter(|m| gj.contains(m)).collect();
                let (ri, rj) = (&rows[i], &rows[j]);
                let longer = if ri.len >= rj.len { ri } else { rj };
                let mut coords = ri.coords.clone();
                coords.extend_from_slice(&rj.coords[2..]);
                let mut seq = ri.seq.clone();
                seq.extend_from_slice(&rj.seq[1..]);
                let new = Row {
                    s: ri.s, e: rj.e, seq, len: length(&coords), coords, changed: ri.changed || rj.changed,
                    tag: longer.tag.clone(), lim: longer.lim, taaj: longer.taaj, modes, alive: true, lahteet: ri.lahteet | rj.lahteet, nimi: longer.nimi.clone(),
                };
                strip(&mut rows[i], group);
                strip(&mut rows[j], group);
                rows.push(new);
            }
            done.insert(n); done.insert(a_); done.insert(b_);
            changed = true;
        }
    }
    // Vaihe 2
    let mut nb = Adj::default();
    for r in rows.iter() {
        if in_group(r, group) { nb.add(r.s, r.e); nb.add(r.e, r.s); }
    }
    let mut parent: Map<i64> = Map::default();
    let mut parent_order: Vec<i64> = vec![];
    fn find(parent: &Map<i64>, mut x: i64) -> i64 {
        loop {
            let p = *parent.get(&x).unwrap_or(&x);
            if p == x { return x; }
            x = p;
        }
    }
    for r in rows.iter() {
        if in_group(r, group) && !fixed(r) && !protected.contains(&r.s) && !protected.contains(&r.e)
            && nb.get(r.s).len() >= 3 && nb.get(r.e).len() >= 3 && r.len < min_len
        {
            let (a_, b_) = (find(&parent, r.s), find(&parent, r.e));
            if a_ != b_ {
                if !parent.contains_key(&a_) { parent_order.push(a_); }
                parent.insert(a_, b_);
            }
        }
    }
    let mut groups: Map<Vec<i64>> = Map::default();
    let mut group_order: Vec<i64> = vec![];
    for &n in &parent_order {
        let root = find(&parent, n);
        if !groups.contains_key(&root) { group_order.push(root); }
        groups.entry(root).or_default().push(n);
    }
    for &root in &group_order {
        let g = groups.get_mut(&root).unwrap();
        if !g.contains(&root) { g.push(root); }
    }
    let mut rep: Map<i64> = Map::default();
    for root in &group_order {
        let g = &groups[root];
        let r0 = *g.iter().max_by(|&&a, &&b| (nb.get(a).len(), -a).cmp(&(nb.get(b).len(), -b))).unwrap();
        for &n in g { rep.insert(n, r0); }
    }
    // Ryhmän sisäiset rivit: molemmat päät samassa edustajassa. Lasketaan uudelleen, kun ryhmiä jää pois.
    let inner_of = |rep: &Map<i64>| -> Map<Vec<usize>> {
        let mut inner: Map<Vec<usize>> = Map::default();
        for (i, r) in rows.iter().enumerate() {
            if in_group(r, group) {
                if let (Some(a), Some(b)) = (rep.get(&r.s), rep.get(&r.e)) {
                    if a == b { inner.entry(r.s).or_default().push(i); }
                }
            }
        }
        inner
    };
    let mut inner = inner_of(&rep);
    let empty: Vec<usize> = vec![];
    // Lyhin suunnattu yhteys, Dijkstra; keko järjestää (matka, solmu) kuten heapq.
    let shortest = |rows: &Vec<Row>, inner: &Map<Vec<usize>>, a: i64, b: i64| -> Option<Vec<usize>> {
        let mut dist: Map<f64> = Map::default();
        let mut prev_row: Map<usize> = Map::default();
        let mut heap: BinaryHeap<std::cmp::Reverse<(u64, i64)>> = BinaryHeap::new();
        dist.insert(a, 0.0);
        heap.push(std::cmp::Reverse((0.0f64.to_bits(), a)));
        while let Some(std::cmp::Reverse((db, u))) = heap.pop() {
            let d0 = f64::from_bits(db);
            if u == b { break; }
            if d0 > *dist.get(&u).unwrap_or(&1e18) { continue; }
            for &ri in inner.get(&u).unwrap_or(&empty) {
                let r = &rows[ri];
                let nd = d0 + r.len;
                if nd < *dist.get(&r.e).unwrap_or(&1e18) {
                    dist.insert(r.e, nd);
                    prev_row.insert(r.e, ri);
                    heap.push(std::cmp::Reverse((nd.to_bits(), r.e)));
                }
            }
        }
        if !prev_row.contains_key(&b) && a != b { return None; }
        let mut path = vec![];
        let mut x = b;
        while x != a { let ri = prev_row[&x]; path.push(ri); x = rows[ri].s; }
        path.reverse();
        Some(path)
    };
    let chain = |rows: &Vec<Row>, path: &[usize]| -> (Vec<f64>, Vec<i64>) {
        let (mut c, mut sq): (Vec<f64>, Vec<i64>) = (vec![], vec![]);
        for &ri in path {
            let r = &rows[ri];
            if !c.is_empty() { c.extend_from_slice(&r.coords[2..]); sq.extend_from_slice(&r.seq[1..]); }
            else { c = r.coords.clone(); sq = r.seq.clone(); }
        }
        (c, sq)
    };
    // Tarkistus ennen yhdistämistä, tietomalli.md:529: liikenneympyrässä ajoradan segmentti vain sallittuun suuntaan. Jos ryhmän
    // ulkopuolelle lähtevä rivi pitäisi kiinnittää edustajaan, eikä ryhmän sisältä ole polkua, ryhmää ei yhdistetä.
    // Synteettistä viivaa ei tehdä, vaan solmut jäävät erillisiksi risteyksiksi.
    let mut epaonnistuneet: Vec<i64> = vec![];
    for i in 0..rows.len() {
        if !in_group(&rows[i], group) { continue; }
        let (rs, re) = (rows[i].s, rows[i].e);
        if !rep.contains_key(&rs) && !rep.contains_key(&re) { continue; }
        let s_ = *rep.get(&rs).unwrap_or(&rs);
        let e_ = *rep.get(&re).unwrap_or(&re);
        if dead_branch.contains(&pair(rs, re)) && s_ == rs && e_ == re { continue; }
        if s_ == e_ { continue; }
        let s_ok = s_ == rs || shortest(rows, &inner, s_, rs).map_or(false, |p| !p.is_empty());
        let e_ok = e_ == re || shortest(rows, &inner, re, e_).map_or(false, |p| !p.is_empty());
        if !s_ok || !e_ok {
            epaonnistuneet.extend([rs, re].iter().filter_map(|n| rep.get(n).copied()));
        }
    }
    epaonnistuneet.sort();
    epaonnistuneet.dedup();
    let yhdistamatta = epaonnistuneet.len();
    if yhdistamatta > 0 {
        rep.retain(|_, v| !epaonnistuneet.contains(&*v));
        inner = inner_of(&rep);
    }
    eprintln!("harmonisointi {:?}: {} / {} risteysryhmää jäi yhdistämättä (tietomalli.md:529)", group, yhdistamatta, group_order.len());
    // Rivit kootaan ensin erikseen ja muutokset tehdään vasta, kun kaikki polut on löytynyt. Jos polku puuttuu,
    // ryhmää ei yhdistetä eikä rivejä muuteta lainkaan.
    let n0 = rows.len();
    let mut uudet: Vec<Row> = vec![];
    let mut kasitellyt: Vec<usize> = vec![];
    for i in 0..n0 {
        if !in_group(&rows[i], group) || (!rep.contains_key(&rows[i].s) && !rep.contains_key(&rows[i].e)) { continue; }
        let (rs, re) = (rows[i].s, rows[i].e);
        let s_ = *rep.get(&rs).unwrap_or(&rs);
        let e_ = *rep.get(&re).unwrap_or(&re);
        // Umpihaaran rivi jää ennalleen vain, jos sen päät ovat jo edustajia. Muuten sisärivit kuolevat ja
        // ryhmän solmussa päättyvä ulkorivi jäisi irralleen, joten se liitetään edustajaan kuten muutkin.
        if dead_branch.contains(&pair(rs, re)) && s_ == rs && e_ == re { continue; }
        if s_ == e_ { kasitellyt.push(i); continue; }
        let mut c = rows[i].coords.clone();
        let mut sq = rows[i].seq.clone();
        let mut lh = rows[i].lahteet;
        if s_ != rs {
            match shortest(rows, &inner, s_, rs) {
                Some(path) if !path.is_empty() => {
                    for &k in &path { lh |= rows[k].lahteet; }
                    let (mut pc, mut ps) = chain(rows, &path);
                    pc.extend_from_slice(&c[2..]); ps.extend_from_slice(&sq[1..]);
                    c = pc; sq = ps;
                }
                _ => {
                    eprintln!("harmonisointi {:?}: solmusta {} ei ole polkua solmuun {}, ryhmää ei yhdistetä (tietomalli.md:529)", group, s_, rs);
                    return;
                }
            }
        }
        if e_ != re {
            match shortest(rows, &inner, re, e_) {
                Some(path) if !path.is_empty() => {
                    for &k in &path { lh |= rows[k].lahteet; }
                    let (pc, ps) = chain(rows, &path);
                    c.extend_from_slice(&pc[2..]); sq.extend_from_slice(&ps[1..]);
                }
                _ => {
                    eprintln!("harmonisointi {:?}: solmusta {} ei ole polkua solmuun {}, ryhmää ei yhdistetä (tietomalli.md:529)", group, re, e_);
                    return;
                }
            }
        }
        let modes = gm(&rows[i], group);
        uudet.push(Row {
            s: s_, e: e_, seq: sq, len: length(&c), coords: c, changed: true,
            tag: rows[i].tag.clone(), lim: rows[i].lim, taaj: rows[i].taaj, modes, alive: true, lahteet: lh, nimi: rows[i].nimi.clone(),
        });
        kasitellyt.push(i);
    }
    for &i in &kasitellyt { strip(&mut rows[i], group); }
    rows.extend(uudet);
    // Suunnattu solmupari ja kulkutapa yksilöivät segmentin, tietomalli.md Segmentti tieverkossa.
    // Kun risteysryhmä yhdistetään, eri reittejä ryhmään tulevat rivit voivat saada saman
    // solmuparin, esimerkiksi rinnakkaiset polut. Kulkutapa jää vain lyhimmälle riville.
    let mut best: HashMap<(i64, i64, String), usize> = HashMap::new();
    let mut drops: Vec<(usize, String)> = vec![];
    for i in 0..rows.len() {
        if !in_group(&rows[i], group) { continue; }
        for m in gm(&rows[i], group) {
            let k = (rows[i].s, rows[i].e, m.clone());
            match best.get(&k).copied() {
                Some(j) if rows[j].len <= rows[i].len => drops.push((i, m)),
                Some(j) => { drops.push((j, m)); best.insert(k, i); }
                None => { best.insert(k, i); }
            }
        }
    }
    for (i, m) in drops {
        rows[i].modes.retain(|x| *x != m);
        if rows[i].modes.is_empty() { rows[i].alive = false; }
    }
}


/// Tekstilista DuckDB-arvoksi.
pub fn teksti(v: &[String]) -> duckdb::types::Value { duckdb::types::Value::List(v.iter().map(|m| duckdb::types::Value::Text(m.clone())).collect()) }

/// Rivit tauluun rivi delta-protokollalla, toteutussuunnitelma-duckdb-rust.md kohta 3.2. Rivin tunniste on sen
/// järjestysnumero; harmonisointi lukee rivit tunnisteen järjestyksessä, lue_rivit. way on rivin OSM-tie, jos rivi tulee palasta.
pub fn kirjoita_rivit(con: &duckdb::Connection, rivit: &[(Row, Option<i64>)]) {
    use duckdb::types::Value;
    con.execute_batch("CREATE OR REPLACE TABLE rivi (id BIGINT PRIMARY KEY, s BIGINT, e BIGINT, seq BIGINT[], coords DOUBLE[], len DOUBLE,
 changed BOOLEAN, tag VARCHAR, modes VARCHAR[], lim BIGINT, taaj BOOLEAN, alive BOOLEAN, lahteet UTINYINT, way BIGINT, nimi VARCHAR[])").unwrap();
    crate::aanestys::luo_delta(con, "rivi");
    {
        let mut ap = con.appender("rivi_delta").unwrap();
        for (i, (r, way)) in rivit.iter().enumerate() {
            ap.append_row(duckdb::params![i as i64, r.s, r.e, Value::List(r.seq.iter().map(|&n| Value::BigInt(n)).collect()),
                Value::List(r.coords.iter().map(|&x| Value::Double(x)).collect()), r.len, r.changed, r.tag,
                Value::List(r.modes.iter().map(|m| Value::Text(m.clone())).collect()), r.lim, r.taaj, r.alive, r.lahteet, way, teksti(&r.nimi), "lisays"]).unwrap();
        }
    }
    crate::aanestys::sovella_delta(con, "rivi", &["id"]);
}

/// Rivit taulusta rivi tunnisteen järjestyksessä ja suojatieparit: rivien päätesolmuparit, joiden tie on suojatietie cross_ways.
/// Listan alkio, joka ei ole odotettua tyyppiä, pysäyttää ajon, jotta arvo ei katoa hiljaa.
pub fn lue_rivit(con: &duckdb::Connection, cross_ways: &HashSet<i64>) -> (Vec<Row>, HashSet<(i64, i64)>) {
    let mut cross = HashSet::new();
    let mut rows = vec![];
    kay_rivit(con, |_, r, way| {
        if way.is_some_and(|w| cross_ways.contains(&w)) { cross.insert((r.s, r.e)); }
        rows.push(r);
    });
    (rows, cross)
}

/// Käy taulun rivi rivit tunnisteen järjestyksessä yksi kerrallaan, jotta kutsuja ei tarvitse kaikkia rivejä muistiin.
fn kay_rivit(con: &duckdb::Connection, mut f: impl FnMut(i64, Row, Option<i64>)) {
    use duckdb::types::Value;
    let lista = |id: i64, v: Value| -> Vec<Value> { match v { Value::List(l) => l, v => panic!("rivin {id} lista ei ole lista: {v:?}") } };
    let mut st = con.prepare("SELECT id, s, e, seq, coords, len, changed, tag, modes, lim, taaj, alive, lahteet, way, nimi FROM rivi ORDER BY id").unwrap();
    let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, Value>(3)?, r.get::<_, Value>(4)?,
        r.get::<_, f64>(5)?, r.get::<_, bool>(6)?, r.get::<_, String>(7)?, r.get::<_, Value>(8)?, r.get::<_, Option<i64>>(9)?,
        r.get::<_, bool>(10)?, r.get::<_, bool>(11)?, r.get::<_, u8>(12)?, r.get::<_, Option<i64>>(13)?, r.get::<_, Value>(14)?))).unwrap();
    for x in rows {
        let (id, s, e, seq, coords, len, changed, tag, modes, lim, taaj, alive, lahteet, way, nimi) = x.unwrap();
        let seq = lista(id, seq).into_iter().map(|x| match x { Value::BigInt(v) => v, x => panic!("rivin {id} solmu ei ole BIGINT: {x:?}") }).collect();
        let coords = lista(id, coords).into_iter().map(|x| match x { Value::Double(v) => v, x => panic!("rivin {id} koordinaatti ei ole DOUBLE: {x:?}") }).collect();
        let modes = lista(id, modes).into_iter().map(|x| match x { Value::Text(v) => v, x => panic!("rivin {id} kulkutapa ei ole teksti: {x:?}") }).collect();
        let nimi = lista(id, nimi).into_iter().map(|x| match x { Value::Text(v) => v, x => panic!("rivin {id} nimi ei ole teksti: {x:?}") }).collect();
        f(id, Row { s, e, seq, coords, len, changed, tag, modes, lim, taaj, alive, lahteet, nimi }, way);
    }
}

/// Harmonisoinnin tulos tauluun rivi deltana, toteutussuunnitelma-duckdb-rust.md kohta 3.2. Harmonisointi muuttaa
/// olemassa olevista riveistä vain kulkutapoja ja alive-tietoa, joten ennen-tilaksi riittää (modes, alive) riveittäin;
/// muuttuneet rivit ovat muutos ja uudet rivit, tunnisteet ennen-tilan pituudesta alkaen, lisays. Muuttuneen rivin
/// OSM-tie way otetaan taulusta. Jos harmonisointi on muuttanut olemassa olevasta rivistä muuta kuin kentät modes
/// ja alive, ajo pysähtyy, koska delta ei kirjoittaisi muutosta. Uuden rivin way jää NULLiksi: uusi rivi yhdistää
/// kaksi riviä tai jatkaa riviä muiden rivien polulla, joten sillä ei ole yksikäsitteistä OSM-tietä.
/// Palauttaa deltan rivimäärän.
pub fn kirjoita_harmonisointi(con: &duckdb::Connection, rows: &[Row]) -> i64 {
    use duckdb::types::Value;
    // Ennen-tila luetaan taulusta rivi kerrallaan eikä Rust-kopiosta; muistiin jää vain muuttuneiden rivien tunnisteet.
    let mut ennen = 0usize;
    let mut muuttuneet = HashSet::new();
    kay_rivit(con, |id, a, _| {
        let i = id as usize;
        assert!(i == ennen, "taulun rivi tunniste {id} ei ole järjestysnumero {ennen}");
        ennen += 1;
        let b = rows.get(i).unwrap_or_else(|| panic!("harmonisointi poisti rivejä: taulussa rivi {i}, jälkeen {}", rows.len()));
        let sama = a.s == b.s && a.e == b.e && a.seq == b.seq && a.coords == b.coords && a.len.to_bits() == b.len.to_bits()
            && a.changed == b.changed && a.tag == b.tag && a.lim == b.lim && a.taaj == b.taaj && a.lahteet == b.lahteet && a.nimi == b.nimi;
        assert!(sama, "harmonisointi muutti rivistä {i} muuta kuin kentät modes ja alive");
        if a.modes != b.modes || a.alive != b.alive { muuttuneet.insert(i); }
    });
    crate::aanestys::luo_delta(con, "rivi");
    {
        let mut ap = con.appender("rivi_delta").unwrap();
        for (i, r) in rows.iter().enumerate() {
            let muutos = if i >= ennen { "lisays" } else if muuttuneet.contains(&i) { "muutos" } else { continue };
            ap.append_row(duckdb::params![i as i64, r.s, r.e, Value::List(r.seq.iter().map(|&n| Value::BigInt(n)).collect()),
                Value::List(r.coords.iter().map(|&x| Value::Double(x)).collect()), r.len, r.changed, r.tag,
                Value::List(r.modes.iter().map(|m| Value::Text(m.clone())).collect()), r.lim, r.taaj, r.alive, r.lahteet, Value::Null, teksti(&r.nimi), muutos]).unwrap();
        }
    }
    con.execute_batch("UPDATE rivi_delta d SET way = r.way FROM rivi r WHERE d.id = r.id AND d.muutos = 'muutos'").unwrap();
    crate::aanestys::sovella_delta(con, "rivi", &["id"])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rivi(s: i64, e: i64, x0: f64, x1: f64, lim: Option<i64>) -> Row {
        let coords = vec![x0, 0.0, x1, 0.0];
        Row { s, e, seq: vec![s, e], len: length(&coords), coords, changed: false, tag: "residential".into(),
              modes: vec!["car".into()], lim, taaj: true, alive: true, lahteet: 0, nimi: vec![] }
    }

    fn elavat(lim2: Option<i64>) -> Vec<(i64, i64, Option<i64>)> {
        // 1 -> 2 -> 3, solmu 2 on läpikulkusolmu
        let mut rows = vec![rivi(1, 2, 0.0, 10.0, Some(30)), rivi(2, 3, 10.0, 15.0, lim2)];
        let mut nodes = Map::default();
        for (n, x) in [(1, 0.0), (2, 10.0), (3, 15.0)] { nodes.insert(n, (x, 0.0)); }
        harmonize(&mut rows, &nodes, &HashSet::new(), &["car"], 30.0);
        rows.iter().filter(|r| r.alive).map(|r| (r.s, r.e, r.lim)).collect()
    }

    /// Yhdistetty rivi saa pidemmän osan nimen kuten tagin, käyttäjä 9.12.2026.
    #[test]
    fn yhdistetty_saa_pidemman_nimen() {
        let mut a = rivi(1, 2, 0.0, 10.0, Some(30));
        a.nimi = vec!["Pitkä".into(), "Lång".into(), String::new()];
        let mut b = rivi(2, 3, 10.0, 15.0, Some(30));
        b.nimi = vec!["Lyhyt".into(), String::new(), String::new()];
        let mut rows = vec![b, a];
        rows.swap(0, 1);
        let mut nodes = Map::default();
        for (n, x) in [(1, 0.0), (2, 10.0), (3, 15.0)] { nodes.insert(n, (x, 0.0)); }
        harmonize(&mut rows, &nodes, &HashSet::new(), &["car"], 30.0);
        let elava: Vec<&Row> = rows.iter().filter(|r| r.alive).collect();
        assert_eq!(elava.len(), 1);
        assert_eq!(elava[0].nimi, vec!["Pitkä".to_string(), "Lång".into(), String::new()]);
    }

    #[test]
    fn sama_rajoitus_yhdistyy_lapikulkusolmun_yli() {
        assert_eq!(elavat(Some(30)), vec![(1, 3, Some(30))]);
    }

    #[test]
    fn umpihaaran_ulkorivi_liitetaan_ryhman_edustajaan() {
        // Risteysryhmä {10, 11} rivillä 10 -> 11 (5 m), edustaja 10. Solmusta 11 lähtevät umpihaarat 11 -> 3 ja 11 -> 99.
        let mut rows = vec![rivi(1, 10, -50.0, 0.0, None), rivi(2, 10, 50.0, 0.0, None), rivi(10, 11, 0.0, 5.0, None),
                            rivi(11, 3, 5.0, 60.0, None), rivi(11, 99, 5.0, 90.0, None)];
        let mut nodes = Map::default();
        for (n, x) in [(1, -50.0), (2, 50.0), (10, 0.0), (11, 5.0), (3, 60.0), (99, 90.0)] { nodes.insert(n, (x, 0.0)); }
        harmonize(&mut rows, &nodes, &HashSet::new(), &["car"], 30.0);
        let mut e: Vec<(i64, i64)> = rows.iter().filter(|r| r.alive).map(|r| (r.s, r.e)).collect();
        e.sort();
        assert_eq!(e, vec![(1, 10), (2, 10), (10, 3), (10, 99)]);
    }

    #[test]
    fn eri_kulkutavat_eivat_yhdisty_ja_kavely_jaa() {
        // 1 -> 2 walk,running ja 2 -> 3 running: ennen korjausta tulos oli 1 -> 3 running ja kävely katosi.
        let mut a = rivi(1, 2, 0.0, 10.0, None);
        a.modes = vec!["walk".into(), "running".into()];
        let mut b = rivi(2, 3, 10.0, 15.0, None);
        b.modes = vec!["running".into()];
        let mut rows = vec![a, b];
        let mut nodes = Map::default();
        for (n, x) in [(1, 0.0), (2, 10.0), (3, 15.0)] { nodes.insert(n, (x, 0.0)); }
        harmonize(&mut rows, &nodes, &HashSet::new(), &["walk", "running"], 22.0);
        let e: Vec<(i64, i64, Vec<String>)> = rows.iter().filter(|r| r.alive).map(|r| (r.s, r.e, r.modes.clone())).collect();
        assert_eq!(e, vec![(1, 2, vec!["walk".to_string(), "running".to_string()]), (2, 3, vec!["running".to_string()])]);
    }

    #[test]
    fn eri_rajoitus_ei_yhdisty() {
        assert_eq!(elavat(Some(40)), vec![(1, 2, Some(30)), (2, 3, Some(40))]);
    }

    /// Kaksi risteyssolmua 10 ja 11 alle rajan, niiden välinen rivi 10 -> 11 on yksisuuntainen. Kaksisuuntainen
    /// rivi 3 <-> 11 liittyy solmuun 11. Edustaja on 10, eikä polkua 11 -> 10 ole, joten ryhmää ei yhdistetä:
    /// synteettistä riviä ei tehdä, tietomalli.md:529.
    #[test]
    fn yksisuuntainen_lyhyt_vali_ei_yhdista_ryhmaa() {
        let mut rows = vec![rivi(1, 10, -50.0, 0.0, None), rivi(2, 10, 50.0, 0.0, None), rivi(10, 11, 0.0, 5.0, None),
                            rivi(11, 3, 5.0, 60.0, None), rivi(3, 11, 60.0, 5.0, None), rivi(11, 99, 5.0, 90.0, None)];
        let mut nodes = Map::default();
        for (n, x) in [(1, -50.0), (2, 50.0), (10, 0.0), (11, 5.0), (3, 60.0), (99, 90.0)] { nodes.insert(n, (x, 0.0)); }
        harmonize(&mut rows, &nodes, &HashSet::new(), &["car"], 30.0);
        let mut e: Vec<(i64, i64)> = rows.iter().filter(|r| r.alive).map(|r| (r.s, r.e)).collect();
        e.sort();
        assert_eq!(e, vec![(1, 10), (2, 10), (3, 11), (10, 11), (11, 3), (11, 99)]);
    }
}
