//! Delta-taulut, ehdokkaat ja äänestys muistikannassa, toteutussuunnitelma-duckdb-rust.md kohdat 3.2 Delta-protokolla
//! ja 3.3 Äänestys.
//! - Delta-taulu `<kohdetaulu>_delta` sisältää kohdetaulun sarakkeet ja sarakkeen `muutos` arvoilla lisays, muutos ja poisto.
//!   Yksi SQL-ajo soveltaa deltan: ensin poistetaan muuttuvat ja poistuvat rivit kohdetaulun avaimella, sitten lisätään uudet ja muuttuneet.
//! - Ehdokkaat ovat taulussa `ehdokas` sarakkein kohde, ominaisuus, lahde, arvo ja paino. Säännöt ovat taulussa
//!   `aanestys_saanto`, jossa jokaisella rivillä on peruste: lähde tai merkintä oletus.
//! - Arvo on lähteen kenttä sellaisenaan tekstinä, eikä yksiköitä muunneta: OSM width metreinä tagin tekstinä,
//!   Helsingin osan_leveys metreinä ja Digiroadin DR_LEVEYS ARVO senttimetreinä. Helsingin ajorata-alueen arvo on
//!   pisteittäiset reunat metreinä muodossa "d_O d_V;d_O d_V;...", funktio ajoradan_reunat.
use duckdb::Connection;

/// Luo tyhjän delta-taulun kohdetaulun sarakkeilla ja sarakkeella muutos.
pub fn luo_delta(con: &Connection, kohdetaulu: &str) {
    con.execute_batch(&format!("CREATE OR REPLACE TABLE {kohdetaulu}_delta AS SELECT *, NULL::VARCHAR muutos FROM {kohdetaulu} LIMIT 0")).unwrap();
}

/// Soveltaa delta-taulun kohdetauluun yhdellä SQL-ajolla ja poistaa delta-taulun. Palauttaa deltan rivimäärän.
/// Tuntematon muutos-arvo keskeyttää ajon, jotta virheellinen delta ei jää osittain sovelletuksi.
pub fn sovella_delta(con: &Connection, kohdetaulu: &str, avain: &[&str]) -> i64 {
    let d = format!("{kohdetaulu}_delta");
    let n: i64 = con.query_row(&format!("SELECT count(*) FROM {d}"), [], |r| r.get(0)).unwrap();
    let vaarat: i64 = con.query_row(&format!("SELECT count(*) FROM {d} WHERE muutos IS NULL OR muutos NOT IN ('lisays', 'muutos', 'poisto')"), [], |r| r.get(0)).unwrap();
    if vaarat > 0 { eprintln!("{d}: {vaarat} riviä, joiden muutos ei ole lisays, muutos tai poisto"); std::process::exit(1); }
    let k = avain.join(", ");
    con.execute_batch(&format!("BEGIN;
DELETE FROM {kohdetaulu} WHERE ({k}) IN (SELECT ({k}) FROM {d} WHERE muutos IN ('muutos', 'poisto'));
INSERT INTO {kohdetaulu} BY NAME SELECT * EXCLUDE (muutos) FROM {d} WHERE muutos IN ('lisays', 'muutos');
DROP TABLE {d};
COMMIT;")).unwrap();
    n
}

/// Ehdokas- ja sääntötaulut. Painot ovat oletuksia, kunnes kenttädata näyttää tarpeen, toteutussuunnitelma kohta 6.
/// Säännöt toistavat nykyisen tuloksen, toteutussuunnitelma kohta 3.3 Nykyinen tulos.
pub fn luo_taulut(con: &Connection) {
    con.execute_batch("CREATE TABLE IF NOT EXISTS ehdokas (kohde VARCHAR, ominaisuus VARCHAR, lahde VARCHAR, arvo VARCHAR, paino DOUBLE);
CREATE TABLE IF NOT EXISTS aanestys_saanto (ominaisuus VARCHAR, lahde VARCHAR, paino DOUBLE, peruste VARCHAR);
DELETE FROM aanestys_saanto;
INSERT INTO aanestys_saanto VALUES
 ('solmun_paikka', 'osm', 2, 'oletus: OSM-solmu voittaa, kun maastotietokannan piste on 8 metrin sisällä, nykyinen tulos lahteet.rs'),
 ('solmun_paikka', 'mtk', 1, 'oletus: maastotietokannan piste, tietomalli.md Maastotietokannan polut ja ajopolut'),
 ('leveys', 'hki_ajorata', 4, 'käyttäjän päätös 9.12.2026, sanamuoto sessiorepossa, ajoneuvotiellä Helsingin ajorata-alueen reunat ensin, tietomalli.md osio Kulkutapojen sivuttainen sijainti'),
 ('leveys', 'osm', 3, 'oletus: nykyinen järjestys kevyen liikenteen tiellä main.rs, OSM width ensin; ajoneuvotiellä ehdokas on vain Digiroad, issue 38'),
 ('leveys', 'hki_kevytliikenne', 2, 'oletus: nykyinen järjestys kevyen liikenteen tiellä main.rs, Helsingin osan_leveys, kun OSM width puuttuu'),
 ('leveys', 'digiroad', 1, 'oletus: ajoneuvotien leveys main.rs, Digiroad DR_LEVEYS ARVO'),
 ('suojatie', 'osm', 2, 'oletus: nykyinen tulos osm.rs cross_ways, OSM crossing-tagit'),
 ('suojatie', 'digiroad', 1, 'oletus: Digiroad DR_LIIKENNEMERKIT TYYPPI E1 Suojatie, liikennemerkkiluettelo, liitetyllä linkillä')").unwrap();
}

/// Lisää ehdokkaat Appenderilla, paino taulusta aanestys_saanto. rivit: kohde, ominaisuus, lahde, arvo.
pub fn lisaa_ehdokkaat(con: &Connection, rivit: &[(String, &str, &str, String)]) {
    let mut paino = std::collections::HashMap::new();
    let mut st = con.prepare("SELECT ominaisuus, lahde, paino FROM aanestys_saanto").unwrap();
    for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, f64>(2)?))).unwrap() {
        let (o, l, p) = r.unwrap();
        paino.insert((o, l), p);
    }
    let mut ap = con.appender("ehdokas").unwrap();
    for (kohde, om, lahde, arvo) in rivit {
        let p = *paino.get(&(om.to_string(), lahde.to_string())).unwrap_or_else(|| panic!("säännötön ehdokas {om} {lahde}"));
        ap.append_row(duckdb::params![kohde, om, lahde, arvo, p]).unwrap();
    }
}

/// Solmujen paikan äänestys maastotietokannan ja OSM:n välillä. Ehdokkaat ovat OSM-solmut, joihin maastotietokannan
/// päätepiste liitettiin, ja liitetyt pisteet. Kohteen voittaa suurimman painon ehdokas, ja jos voittaja ei ole OSM,
/// solmun paikka kirjoitetaan tauluun osm_node_delta ja sovelletaan. Palauttaa muuttuneiden solmujen määrän.
pub fn solmun_paikka(con: &Connection) -> i64 {
    luo_delta(con, "osm_node");
    con.execute_batch("INSERT INTO osm_node_delta BY NAME
SELECT kohde::BIGINT id, ST_X(ST_GeomFromText(arvo)) lon, ST_Y(ST_GeomFromText(arvo)) lat, 'muutos' muutos FROM (
  SELECT kohde, arg_max(arvo, {'p': paino, 'l': lahde, 'a': arvo}) arvo, arg_max(lahde, {'p': paino, 'l': lahde, 'a': arvo}) lahde FROM ehdokas WHERE ominaisuus = 'solmun_paikka' GROUP BY kohde)
WHERE lahde <> 'osm'").unwrap();
    sovella_delta(con, "osm_node", &["id"])
}


/// Leveyden äänestys: kohteen voittaa suurimman painon ehdokas taulun aanestys_saanto säännöillä, ja tulos kirjoitetaan
/// tauluun leveys sarakkein kohde, lahde ja arvo. Arvo on lähteen teksti sellaisenaan, joten yksikkö riippuu lähteestä:
/// digiroad senttimetreinä, osm ja hki_kevytliikenne metreinä. Palauttaa tuloksen kohteittain.
pub fn leveys(con: &Connection) -> std::collections::HashMap<String, (String, String)> {
    con.execute_batch("CREATE OR REPLACE TABLE leveys AS
SELECT kohde, v.lahde, v.arvo FROM (SELECT kohde, arg_max({'lahde': lahde, 'arvo': arvo}, {'p': paino, 'l': lahde, 'a': arvo}) v FROM ehdokas WHERE ominaisuus = 'leveys' GROUP BY kohde)").unwrap();
    let mut st = con.prepare("SELECT kohde, lahde, arvo FROM leveys").unwrap();
    st.query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get::<_, String>(1)?, r.get::<_, String>(2)?)))).unwrap().map(|r| r.unwrap()).collect()
}

/// Kohtisuoran janan pituus metreinä. Oletus: tietomallissa ei ole lähdettä säteen enimmäispituudelle (jäljitys 13.12.2026).
pub const REUNA_JANA_M: f64 = 40.0;

/// Ajoradan reunat Helsingin ajorata-alueesta, tietomalli.md osio Kulkutapojen sivuttainen sijainti. pisteet ovat ajoneuvotien
/// palojen 5 m välein tihennetyt pisteet, geom::tihenna (pala, tie, järjestys, x, y) ETRS-TM35FIN-metreinä. Kussakin pisteessä kohtisuora jana, pituus REUNA_JANA_M,
/// leikataan yhdistettyyn ajorata-alueeseen, ja pisteestä alkavan osan pituus on etäisyys reunaan oikealle d_O ja vasemmalle d_V.
/// Piste on risteyksessä, kun se on solmu, joka esiintyy useamman tien solmulistassa, tietomalli.md osio Risteys
/// (kutsuja antaa tiedon, pisteet-kentän viimeinen arvo). Eri tasossa ylittävä silta tai ramppi ei ole risteys, tietomalli.md
/// osio Poikkileikkaus risteävällä ajoradalla, päätös 13.12.2026. Säde osuu risteävään ajorataan, kun se leikkaa sellaisen tien
/// keskiviivan, joka jakaa solmun mitattavan tien kanssa (naapurit: tiepari a, b), päätös 13.12.2026 risteyksen suusta. Silloin
/// sen puolen etäisyys on saman palan lähimmän mitatun ei-risteyspisteen etäisyys. Säde, joka ei löydä reunaa janan matkalla,
/// on mittaamaton (päätös 13.12.2026, reuna ei näy janan matkalla). Ajorata-alueen ulkopuolinen puoli ei äänestä
/// (arvo NA), päätös 13.12.2026 mittaamattomasta pisteestä, ja kutsuja käyttää siinä varalähdettä. Palasta, jolla
/// ei ole yhtään mitattua puolta, ei tule ehdokasta. Tulos on taulussa ajorata_reuna ja ehdokkaina lähteellä hki_ajorata.
/// Palauttaa ehdokkaiden määrän.
pub fn ajoradan_reunat(con: &Connection, pisteet: &[(i64, i64, i64, f64, f64, bool)], naapurit: &[(i64, i64)]) -> i64 {
    con.execute_batch("CREATE OR REPLACE TABLE ajorata_naapuri (a BIGINT, b BIGINT)").unwrap();
    {
        let mut ap = con.appender("ajorata_naapuri").unwrap();
        for (a, b) in naapurit { ap.append_row(duckdb::params![a, b]).unwrap(); }
    }
    con.execute_batch("CREATE OR REPLACE TABLE ajorata_piste (kohde BIGINT, way_id BIGINT, i BIGINT, x DOUBLE, y DOUBLE, solmu_risteys BOOLEAN)").unwrap();
    {
        let mut ap = con.appender("ajorata_piste").unwrap();
        for (k, w, i, x, y, r) in pisteet { ap.append_row(duckdb::params![k, w, i, x, y, r]).unwrap(); }
    }
    let l = REUNA_JANA_M;
    con.execute_batch(&format!("
CREATE OR REPLACE TEMP TABLE ajorata_alue AS SELECT ST_MakeValid(geom) geom FROM hki_ajorata WHERE geom IS NOT NULL;
CREATE OR REPLACE TEMP TABLE sade AS
WITH p AS (SELECT *, coalesce(lead(x) OVER w, x) - coalesce(lag(x) OVER w, x) dx, coalesce(lead(y) OVER w, y) - coalesce(lag(y) OVER w, y) dy
           FROM ajorata_piste WINDOW w AS (PARTITION BY kohde ORDER BY i)),
n AS (SELECT kohde, way_id, i, x, y, solmu_risteys, -dy / sqrt(dx * dx + dy * dy) ux, dx / sqrt(dx * dx + dy * dy) uy FROM p WHERE dx * dx + dy * dy > 0)
SELECT n.*, puoli, ST_MakeLine(ST_Point(x, y), ST_Point(x + puoli * ux * {l}, y + puoli * uy * {l})) g FROM n, (VALUES (1), (-1)) v(puoli);
CREATE OR REPLACE TEMP TABLE sade_alue AS
SELECT s.kohde, s.i, s.puoli, ST_Union_Agg(a.geom) u FROM sade s JOIN ajorata_alue a ON ST_Intersects(s.g, a.geom) GROUP BY ALL;
CREATE OR REPLACE TEMP TABLE sade_d AS
SELECT kohde, i, puoli, max(ST_Length(o)) FILTER (WHERE ST_Distance(o, ST_Point(x, y)) < 0.01) d FROM (
  SELECT s.kohde, s.i, s.puoli, s.x, s.y, unnest(ST_Dump(ST_Intersection(s.g, a.u))).geom o FROM sade s JOIN sade_alue a USING (kohde, i, puoli))
GROUP BY ALL;
CREATE OR REPLACE TEMP TABLE ajorata_viiva AS SELECT kohde, way_id, ST_MakeLine(list(ST_Point(x, y) ORDER BY i)) g FROM ajorata_piste GROUP BY kohde, way_id HAVING count(*) > 1;
CREATE OR REPLACE TABLE ajorata_m AS
  SELECT s.kohde, s.way_id, s.i, s.x, s.y, s.ux, s.uy, s.puoli, d.d,
    s.solmu_risteys OR (d.d IS NOT NULL AND EXISTS (SELECT 1 FROM ajorata_naapuri n JOIN ajorata_viiva v ON v.way_id = n.b WHERE n.a = s.way_id
      AND ST_Intersects(v.g, ST_MakeLine(ST_Point(s.x, s.y), ST_Point(s.x + s.puoli * s.ux * d.d, s.y + s.puoli * s.uy * d.d))))) risteys
  FROM sade s LEFT JOIN (SELECT kohde, i, puoli, CASE WHEN d < {l} - 0.01 THEN d END d FROM sade_d) d USING (kohde, i, puoli);
CREATE OR REPLACE TABLE ajorata_reuna AS
WITH k AS (SELECT a.kohde, a.i, a.x, a.y, v.puoli, m.d, coalesce(m.risteys OR a.solmu_risteys, a.solmu_risteys) risteys
           FROM ajorata_piste a CROSS JOIN (VALUES (1), (-1)) v(puoli) LEFT JOIN ajorata_m m ON m.kohde = a.kohde AND m.i = a.i AND m.puoli = v.puoli),
r AS (SELECT k.kohde, k.i, k.puoli, bool_or(k.risteys) risteys,
        CASE WHEN any_value(k.d) IS NULL THEN NULL WHEN NOT bool_or(k.risteys) THEN any_value(k.d)
             ELSE arg_min(h.d, (h.x - k.x) ^ 2 + (h.y - k.y) ^ 2 + abs(h.i - k.i) * 1e-9 + h.i * 1e-12) END d
      FROM k LEFT JOIN k h ON h.kohde = k.kohde AND h.puoli = k.puoli AND NOT h.risteys AND h.d IS NOT NULL AND k.risteys
      GROUP BY k.kohde, k.i, k.puoli)
SELECT kohde, i, bool_or(risteys) risteys, [max(d) FILTER (WHERE puoli = -1), max(d) FILTER (WHERE puoli = 1)] dd FROM r GROUP BY kohde, i;
INSERT INTO ehdokas SELECT kohde::VARCHAR, 'leveys', 'hki_ajorata',
  string_agg(coalesce(printf('%.2f', dd[1]), 'NA') || ' ' || coalesce(printf('%.2f', dd[2]), 'NA'), ';' ORDER BY i),
  (SELECT paino FROM aanestys_saanto WHERE ominaisuus = 'leveys' AND lahde = 'hki_ajorata')
FROM ajorata_reuna GROUP BY kohde HAVING bool_or(dd[1] IS NOT NULL OR dd[2] IS NOT NULL);
")).unwrap();
    // Virheenjäljitys: TIEVERKKO_REUNAT_SADE=POLKU.csv kirjoittaa säteet (EPSG:3067), mitatun etäisyyden ja risteysmerkinnän.
    if let Some(p) = std::env::var_os("TIEVERKKO_REUNAT_SADE") {
        con.execute(&format!("COPY (SELECT m.kohde, m.way_id, m.i, m.puoli, m.x, m.y, m.ux, m.uy, m.d, m.risteys, r.risteys piste_risteys, r.dd FROM ajorata_m m JOIN ajorata_reuna r USING (kohde, i) ORDER BY kohde, i, puoli) TO '{}' (HEADER)", p.to_string_lossy().replace('\'', "''")), []).unwrap();
    }
    con.query_row("SELECT count(*) FROM ehdokas WHERE lahde = 'hki_ajorata'", [], |r| r.get(0)).unwrap()
}

/// Ehdokkaan hki_ajorata arvo pisteittäisiksi reunoiksi (d_O, d_V) metreinä.
/// Mittaamaton puoli NA on NaN.
pub fn reunat_arvosta(a: &str) -> (Vec<f64>, Vec<f64>) {
    a.split(';').map(|p| { let mut it = p.split(' ').map(|x| if x == "NA" { f64::NAN } else { x.parse::<f64>().unwrap() }); (it.next().unwrap(), it.next().unwrap()) }).unzip()
}

#[cfg(test)]
mod testit {
    use super::*;
    // Katu 1 pohjoiseen x = 0, ajorata x -4..6 eli d_O 6 ja d_V 4. Poikkikatu 2 y = 50, ajorata y 45..55.
    #[test]
    fn reunat_ajorata_alueesta_ja_risteys_lahimmasta() {
        let con = Connection::open_in_memory().unwrap();
        con.execute_batch("INSTALL spatial; LOAD spatial; CREATE TABLE hki_ajorata AS SELECT ST_GeomFromText(w) geom FROM (VALUES
 ('POLYGON((-4 -10, 6 -10, 6 110, -4 110, -4 -10))'), ('POLYGON((-60 45, 60 45, 60 55, -60 55, -60 45))')) t(w)").unwrap();
        luo_taulut(&con);
        let mut p = vec![];
        for (i, y) in [0.0, 20.0, 50.0, 80.0, 100.0].iter().enumerate() { p.push((1, 1, i as i64, 0.0, *y, *y == 50.0)); }
        for (i, x) in [-50.0, 0.0, 50.0].iter().enumerate() { p.push((2, 2, i as i64, *x, 50.0, *x == 0.0)); }
        // Katu 3 ajorata-alueen ulkopuolella ei saa ehdokasta.
        p.push((3, 3, 0, 500.0, 0.0, false)); p.push((3, 3, 1, 500.0, 10.0, false));
        assert_eq!(ajoradan_reunat(&con, &p, &[(1, 2), (2, 1)]), 2);
        let a: String = con.query_row("SELECT arvo FROM ehdokas WHERE kohde = '1'", [], |r| r.get(0)).unwrap();
        // Risteyspisteen y = 50 säde kulkee poikkikadun ajorataa pitkin eikä löydä reunaa 40 m:n matkalla: mittaamaton (NA), päätös 13.12.2026.
        assert_eq!(a, "6.00 4.00;6.00 4.00;NA NA;6.00 4.00;6.00 4.00");
        let r: bool = con.query_row("SELECT risteys FROM ajorata_reuna WHERE kohde = 1 AND i = 2", [], |r| r.get(0)).unwrap();
        assert!(r);
        // Poikkikadun pisteet x = -50 ja 50: reunat 5 ja 5. Risteyspisteen x = 0 säde kulkee kadun 1 ajorataa pitkin eikä löydä
        // reunaa 40 m:n matkalla, joten se on mittaamaton (NA), päätös 13.12.2026.
        let a: String = con.query_row("SELECT arvo FROM ehdokas WHERE kohde = '2'", [], |r| r.get(0)).unwrap();
        assert_eq!(a, "5.00 5.00;NA NA;5.00 5.00");
        assert_eq!(reunat_arvosta("6.00 4.00;1.5 2"), (vec![6.0, 1.5], vec![4.0, 2.0]));
    }
}
