//! Ajolinjojen tasoitus, käyttäjä 10.12.2026: "kyllä ne ajolinjat voi jatkua smuuthisti. etsi tapa tehdä tämä rustissa
//! ja duckdbssä jo buildivaiheessa". Peräkkäiset saman kulkutavan rivit ketjutetaan DuckDB:ssä tauluun ajolinja, ja Rust
//! tasoittaa ketjun yhtenä viivana Chaikinin 4 kierroksella. Linjan päät ja risteyssolmut pysyvät paikallaan, ja tasoitettu
//! viiva leikataan takaisin riveiksi alkuperäisten solmujen kohdalta. Rivin id, solmut, tagit ja pinta säilyvät.

/// Kulkutaparyhmä SQL:ssä, sama sääntö kuin risteys.rs:n ryhma.
const RYHMA_SQL: &str = "CASE WHEN list_contains(string_split(tags, ','), 'car') THEN 'car' WHEN list_contains(string_split(tags, ','), 'bicycle') THEN 'bicycle' ELSE 'walk' END";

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
}
