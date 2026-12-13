//! Ajolinjojen tasoitus, käyttäjä 10.12.2026: "kyllä ne ajolinjat voi jatkua smuuthisti. etsi tapa tehdä tämä rustissa
//! ja duckdbssä jo buildivaiheessa". Peräkkäiset saman kulkutavan rivit ketjutetaan DuckDB:ssä tauluun ajolinja, ja Rust
//! tasoittaa ketjun yhtenä viivana Chaikinin 4 kierroksella. Linjan päät ja risteyssolmut pysyvät paikallaan, ja tasoitettu
//! viiva leikataan takaisin riveiksi alkuperäisten solmujen kohdalta. Rivin id, solmut, tagit ja pinta säilyvät.

use std::collections::{HashMap, HashSet};

/// Kulkutaparyhmä SQL:ssä, sama sääntö kuin risteys.rs:n ryhma.
const RYHMA_SQL: &str = "CASE WHEN list_contains(string_split(tags, ','), 'car') THEN 'car' WHEN list_contains(string_split(tags, ','), 'bicycle') THEN 'bicycle' ELSE 'walk' END";

fn ryhma(tags: &str) -> &'static str {
    let t: Vec<&str> = tags.split(',').collect();
    if t.contains(&"car") { "car" } else if t.contains(&"bicycle") { "bicycle" } else { "walk" }
}

/// Taulu ajolinja(linja, jarjestys, rivi) taulusta segmentti. Rivi jatkuu seuraavaan, kun rivin e on seuraavan s ja
/// kulkutaparyhmä on sama; vastasuunnan rivi (U-käännös) ei ole jatkaja. Useasta jatkajasta valitaan pienin kääntökulma
/// avaimella {'k': kulma, 'i': id}, ja pari hyväksytään vain, kun myös jatkajan paras edeltäjä on tämä rivi, jotta jokainen
/// rivi kuuluu tasan yhteen linjaan. Kehä katkaistaan pienimmän id:n rivin kohdalta. Linjan tunniste on sen ensimmäinen rivi.
pub fn ketjut(con: &duckdb::Connection) -> i64 {
    con.execute_batch(&format!("
CREATE OR REPLACE TEMP TABLE aj_r AS SELECT id, s, e, {RYHMA_SQL} g,
  CASE WHEN len(ll) >= 4 THEN [(ll[3] - ll[1]) * cos(radians(ll[2])), ll[4] - ll[2]] END d0,
  CASE WHEN len(ll) >= 4 THEN [(ll[len(ll) - 1] - ll[len(ll) - 3]) * cos(radians(ll[len(ll)])), ll[len(ll)] - ll[len(ll) - 2]] END d1
FROM segmentti;
CREATE OR REPLACE TEMP TABLE aj_ehd AS
WITH p AS (SELECT a.id r, b.id n, a.d1[1] * b.d0[1] + a.d1[2] * b.d0[2] dot, sqrt(a.d1[1] ^ 2 + a.d1[2] ^ 2) * sqrt(b.d0[1] ^ 2 + b.d0[2] ^ 2) nn
  FROM aj_r a JOIN aj_r b ON b.s = a.e AND b.g = a.g AND b.id <> a.id AND NOT (b.e = a.s))
SELECT r, n, degrees(acos(greatest(-1.0, least(1.0, dot / nn)))) kulma FROM p WHERE nn > 0;
CREATE OR REPLACE TEMP TABLE aj_jatko AS
WITH bn AS (SELECT r, arg_min(n, {{'k': kulma, 'i': n}}) n FROM aj_ehd GROUP BY r),
     br AS (SELECT n, arg_min(r, {{'k': kulma, 'i': r}}) r FROM aj_ehd GROUP BY n)
SELECT bn.r, bn.n FROM bn JOIN br ON br.n = bn.n AND br.r = bn.r;
")).unwrap();
    loop {
        con.execute_batch("
CREATE OR REPLACE TABLE ajolinja AS
WITH RECURSIVE w(linja, jarjestys, rivi) AS (
  SELECT id, 0, id FROM aj_r WHERE id NOT IN (SELECT n FROM aj_jatko)
  UNION ALL SELECT w.linja, w.jarjestys + 1, j.n FROM w JOIN aj_jatko j ON j.r = w.rivi)
SELECT linja, jarjestys, rivi FROM w;").unwrap();
        let puuttuu: i64 = con.query_row("SELECT count(*) FROM aj_r WHERE id NOT IN (SELECT rivi FROM ajolinja)", [], |r| r.get(0)).unwrap();
        if puuttuu == 0 { break; }
        // Saavuttamattomat rivit ovat kehillä: kehän pienimmän id:n riviin tuleva jatko poistetaan, jolloin siitä tulee linjan alku.
        con.execute_batch("
DELETE FROM aj_jatko WHERE n IN (
  WITH RECURSIVE c(alku, rivi) AS (
    SELECT id, id FROM aj_r WHERE id NOT IN (SELECT rivi FROM ajolinja)
    UNION ALL SELECT c.alku, j.n FROM c JOIN aj_jatko j ON j.r = c.rivi WHERE j.n <> c.alku)
  SELECT min(rivi) FROM c GROUP BY alku);").unwrap();
    }
    con.query_row("SELECT count(DISTINCT linja) FROM ajolinja", [], |r| r.get(0)).unwrap()
}

/// Tasoittaa linjan pisteet. `osat` on kunkin rivin pisteet järjestyksessä, `kiinni[k]` kertoo, onko rivin k alkusolmu
/// risteys (k > 0). Palauttaa rivien uudet pisteet. Linjan päät ja risteykset pysyvät, ja muiden rivien rajat leikataan
/// tasoitetun viivan lähimmästä pisteestä järjestyksessä.
pub fn tasoita_linja(osat: &[Vec<(f64, f64)>], kiinni: &[bool], kierrokset: usize) -> Vec<Vec<(f64, f64)>> {
    let mut tulos: Vec<Vec<(f64, f64)>> = vec![];
    let mut k = 0;
    while k < osat.len() {
        // Kiinteiden pisteiden väli: rivit k..l, joiden välissä ei ole risteystä.
        let mut l = k + 1;
        while l < osat.len() && !kiinni[l] { l += 1; }
        let mut v: Vec<(f64, f64)> = vec![];
        let mut rajat: Vec<(f64, f64)> = vec![];
        for (j, o) in osat[k..l].iter().enumerate() {
            if j > 0 { rajat.push(o[0]); }
            for (i, p) in o.iter().enumerate() {
                if i == 0 && v.last().is_some_and(|q: &(f64, f64)| (q.0 - p.0).abs() < 1e-12 && (q.1 - p.1).abs() < 1e-12) { continue; }
                v.push(*p);
            }
        }
        let flat: Vec<f64> = v.iter().flat_map(|p| [p.0, p.1]).collect();
        let t: Vec<(f64, f64)> = crate::risteys::chaikin(&flat, kierrokset).chunks(2).map(|p| (p[0], p[1])).collect();
        let mut leikkaus = vec![0usize];
        for (j, r) in rajat.iter().enumerate() {
            let jaljella = rajat.len() - j;
            let a = leikkaus.last().unwrap() + 1;
            let b = t.len().saturating_sub(1 + jaljella).max(a);
            let i = (a..=b.min(t.len() - 1)).min_by(|&x, &y| {
                let dx = (t[x].0 - r.0).powi(2) + (t[x].1 - r.1).powi(2);
                let dy = (t[y].0 - r.0).powi(2) + (t[y].1 - r.1).powi(2);
                dx.partial_cmp(&dy).unwrap().then(x.cmp(&y))
            }).unwrap();
            leikkaus.push(i);
        }
        leikkaus.push(t.len() - 1);
        for w in leikkaus.windows(2) { tulos.push(t[w[0]..=w[1]].to_vec()); }
        k = l;
    }
    tulos
}

/// Tasoittaa taulun segmentti rivit taulun ajolinja mukaan. Risteys on solmu, jolla on vähintään kolme eri naapurisolmua
/// samassa kulkutaparyhmässä. Palauttaa muutettujen rivien määrän.
pub fn tasoita(con: &duckdb::Connection) -> usize {
    let mut st = con.prepare("SELECT id, s, e, ll, tags FROM segmentti ORDER BY id").unwrap();
    let rivit: Vec<(i64, i64, i64, Vec<f64>, String)> = st.query_map([], |r| {
        let ll: duckdb::types::Value = r.get(3)?;
        let v = match ll { duckdb::types::Value::List(l) => l.into_iter().map(|x| match x { duckdb::types::Value::Double(d) => d, _ => 0.0 }).collect(), _ => vec![] };
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, v, r.get(4)?))
    }).unwrap().map(|x| x.unwrap()).collect();
    let ix: HashMap<i64, usize> = rivit.iter().enumerate().map(|(i, r)| (r.0, i)).collect();
    let mut naapurit: HashMap<(i64, &'static str), HashSet<i64>> = HashMap::new();
    for r in &rivit {
        let g = ryhma(&r.4);
        naapurit.entry((r.1, g)).or_default().insert(r.2);
        naapurit.entry((r.2, g)).or_default().insert(r.1);
    }
    let mut st = con.prepare("SELECT linja, rivi FROM ajolinja ORDER BY linja, jarjestys").unwrap();
    let mut linjat: Vec<(i64, Vec<usize>)> = vec![];
    for x in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))).unwrap() {
        let (l, rivi) = x.unwrap();
        if linjat.last().map(|v| v.0) != Some(l) { linjat.push((l, vec![])); }
        linjat.last_mut().unwrap().1.push(ix[&rivi]);
    }
    let mut paivitys: Vec<(i64, Vec<f64>)> = vec![];
    for (_, jono) in &linjat {
        if jono.iter().any(|&i| rivit[i].3.len() < 4) { continue; }
        let osat: Vec<Vec<(f64, f64)>> = jono.iter().map(|&i| rivit[i].3.chunks(2).map(|p| (p[0], p[1])).collect()).collect();
        let kiinni: Vec<bool> = jono.iter().map(|&i| naapurit.get(&(rivit[i].1, ryhma(&rivit[i].4))).map_or(0, |s| s.len()) >= 3).collect();
        let uudet = tasoita_linja(&osat, &kiinni, 4);
        for (&i, u) in jono.iter().zip(&uudet) {
            let ll: Vec<f64> = u.iter().flat_map(|p| [p.0, p.1]).collect();
            if ll == rivit[i].3 { continue; }
            paivitys.push((rivit[i].0, ll));
        }
    }
    paivita_ll(con, &paivitys)
}

/// Päivittää taulun segmentti sarakkeen ll riveille (id, ll) yhdellä joukkokyselyllä: rivit appenderilla väliaikaiseen
/// tauluun ja siitä yksi UPDATE. Arvot pyöristetään 9 desimaaliin samoin kuin aiempi rivikohtainen tekstimuotoinen UPDATE.
pub fn paivita_ll(con: &duckdb::Connection, rivit: &[(i64, Vec<f64>)]) -> usize {
    con.execute_batch("CREATE OR REPLACE TEMP TABLE ll_paivitys (id BIGINT, ll DOUBLE[])").unwrap();
    {
        let mut ap = con.appender("ll_paivitys").unwrap();
        for (id, ll) in rivit {
            let v = duckdb::types::Value::List(ll.iter().map(|x| duckdb::types::Value::Double(format!("{x:.9}").parse().unwrap())).collect());
            ap.append_row(duckdb::params![id, v]).unwrap();
        }
    }
    con.execute_batch("UPDATE segmentti SET ll = p.ll FROM ll_paivitys p WHERE segmentti.id = p.id; DROP TABLE ll_paivitys").unwrap();
    rivit.len()
}

/// Autorivit, joilla on vähintään yksi piste Helsingin ajorata-alueen ulkopuolella. Ilman taulua hki_ajorata palauttaa None.
pub fn ulkona(con: &duckdb::Connection) -> Option<i64> {
    con.query_row("
WITH a AS (SELECT ST_Transform(ST_MakeValid(geom), 'EPSG:3067', 'EPSG:4326', always_xy := true) g FROM hki_ajorata WHERE geom IS NOT NULL),
p AS (SELECT id, ST_Point(ll[2 * i + 1], ll[2 * i + 2]) pt FROM segmentti, range(len(ll) // 2) t(i) WHERE list_contains(string_split(tags, ','), 'car'))
SELECT count(DISTINCT id) FROM p WHERE NOT EXISTS (SELECT 1 FROM a WHERE ST_Contains(a.g, p.pt))", [], |r| r.get(0)).ok()
}

#[cfg(test)]
mod testit {
    use super::*;

    #[test]
    fn ketjut_valitsee_pienimman_kulman_ja_jokainen_rivi_kerran() {
        let con = duckdb::Connection::open_in_memory().unwrap();
        // 1 -> 2 jatkuu suoraan riviin 2 -> 3 (0°), ei riviin 2 -> 4 (90°). Vastasuunta 2 -> 1 ei jatka riviä 1.
        // Kehä 10 -> 11 -> 12 -> 10 katkeaa pienimmän id:n riviltä.
        con.execute_batch("CREATE TABLE segmentti (id BIGINT, s BIGINT, e BIGINT, ll DOUBLE[], tags VARCHAR);
INSERT INTO segmentti VALUES
 (1, 1, 2, [24.0, 60.0, 24.001, 60.0], 'tertiary,car'),
 (2, 2, 3, [24.001, 60.0, 24.002, 60.0], 'tertiary,car'),
 (3, 2, 4, [24.001, 60.0, 24.001, 60.001], 'tertiary,car'),
 (4, 2, 1, [24.001, 60.0, 24.0, 60.0], 'tertiary,car'),
 (5, 2, 3, [24.001, 60.0, 24.002, 60.0], 'cycleway,bicycle'),
 (20, 10, 11, [25.0, 60.0, 25.001, 60.0], 'footway,walk'),
 (21, 11, 12, [25.001, 60.0, 25.0, 60.001], 'footway,walk'),
 (22, 12, 10, [25.0, 60.001, 25.0, 60.0], 'footway,walk');").unwrap();
        ketjut(&con);
        let v: Vec<(i64, i64, i64)> = con.prepare("SELECT linja, jarjestys, rivi FROM ajolinja ORDER BY linja, jarjestys").unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(|x| x.unwrap()).collect();
        assert_eq!(v, vec![(1, 0, 1), (1, 1, 2), (3, 0, 3), (4, 0, 4), (5, 0, 5), (20, 0, 20), (20, 1, 21), (20, 2, 22)]);
    }

    #[test]
    fn tasoitus_pitaa_paat_ja_risteyksen_ja_rivit_jatkuvat() {
        let a = vec![(0.0, 0.0), (10.0, 0.0)];
        let b = vec![(10.0, 0.0), (10.0, 10.0)];
        let c = vec![(10.0, 10.0), (20.0, 10.0)];
        let u = tasoita_linja(&[a.clone(), b.clone(), c.clone()], &[false, false, false], 4);
        assert_eq!(u.len(), 3);
        assert_eq!(u[0][0], (0.0, 0.0));
        assert_eq!(*u[2].last().unwrap(), (20.0, 10.0));
        assert_eq!(*u[0].last().unwrap(), u[1][0]);
        assert_eq!(*u[1].last().unwrap(), u[2][0]);
        // Kulma (10, 0) pyöristyy: raja ei ole enää alkuperäisessä solmupisteessä.
        assert!(*u[0].last().unwrap() != (10.0, 0.0));
        // Risteys rivin b alussa pysyy paikallaan.
        let r = tasoita_linja(&[a, b, c], &[false, true, false], 4);
        assert_eq!(*r[0].last().unwrap(), (10.0, 0.0));
        assert_eq!(r[1][0], (10.0, 0.0));
        assert!(r.iter().all(|x| x.len() >= 2));
    }
}
