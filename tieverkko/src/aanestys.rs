//! Delta-taulut, ehdokkaat ja äänestys muistikannassa, toteutussuunnitelma-duckdb-rust.md kohdat 3.2 Delta-protokolla
//! ja 3.3 Äänestys.
//! - Delta-taulu `<kohdetaulu>_delta` sisältää kohdetaulun sarakkeet ja sarakkeen `muutos` arvoilla lisays, muutos ja poisto.
//!   Yksi SQL-ajo soveltaa deltan: ensin poistetaan muuttuvat ja poistuvat rivit kohdetaulun avaimella, sitten lisätään uudet ja muuttuneet.
//! - Ehdokkaat ovat taulussa `ehdokas` sarakkein kohde, ominaisuus, lahde, arvo ja paino. Säännöt ovat taulussa
//!   `aanestys_saanto`, jossa jokaisella rivillä on peruste: lähde tai merkintä oletus.
//! - Arvo on lähteen kenttä sellaisenaan tekstinä, eikä yksiköitä muunneta: OSM width metreinä tagin tekstinä,
//!   Helsingin osan_leveys metreinä ja Digiroadin DR_LEVEYS ARVO senttimetreinä. kaupunkien ajoratapolygonien arvo on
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

/// Ehdokas- ja sääntötaulut. Lähteillä on pätemisjärjestys eikä niitä äänestetä, käyttäjän päätös 13.12.2026,
/// tietomalli.md osio Lähteiden pätemisjärjestys. Paino on järjestys: suurin paino pätee, ja muut lähteet käytetään vain,
/// kun sitä ei ole. Järjestys on kaupunkien ajoratapolygonit, kaupunkien kevyen liikenteen alueet, Digiroad, maastotietokanta
/// ja viimeisenä OSM.
pub fn luo_taulut(con: &Connection) {
    con.execute_batch("CREATE TABLE IF NOT EXISTS ehdokas (kohde VARCHAR, ominaisuus VARCHAR, lahde VARCHAR, arvo VARCHAR, paino DOUBLE);
CREATE TABLE IF NOT EXISTS aanestys_saanto (ominaisuus VARCHAR, lahde VARCHAR, paino DOUBLE, peruste VARCHAR);
DELETE FROM aanestys_saanto;
INSERT INTO aanestys_saanto VALUES
 ('solmun_paikka', 'mtk', 2, 'pätemisjärjestys, käyttäjän päätös 13.12.2026: maastotietokanta pätee ennen OSM:ää'),
 ('solmun_paikka', 'osm', 1, 'pätemisjärjestys, käyttäjän päätös 13.12.2026: OSM viimeisenä, koska se on käyttäjien ilmoittamaa'),
 ('leveys', 'kaupunki_ajorata', 4, 'käyttäjän päätökset 9.12.2026 ja 13.12.2026: Helsingin, Tampereen ja Turun ajoratapolygonit samalla tasolla ensin, tietomalli.md osio Kulkutapojen sivuttainen sijainti'),
 ('leveys', 'hki_kevytliikenne', 3, 'tietomalli.md osio Kulkutapojen sivuttainen sijainti: Helsingin osan_leveys ennen OSM:n widthiä'),
 ('leveys', 'digiroad', 2, 'pätemisjärjestys, käyttäjän päätös 13.12.2026: Digiroad pätee ennen OSM:ää'),
 ('leveys', 'osm', 1, 'pätemisjärjestys, käyttäjän päätös 13.12.2026: OSM viimeisenä'),
 ('suojatie', 'digiroad', 2, 'pätemisjärjestys, käyttäjän päätös 13.12.2026: Digiroad DR_LIIKENNEMERKIT TYYPPI E1 Suojatie ensin'),
 ('suojatie', 'osm', 1, 'pätemisjärjestys, käyttäjän päätös 13.12.2026: OSM crossing-tagit viimeisenä')").unwrap();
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

/// Kohtisuoran janan pituus metreinä. Pidempi ajorata-alue ei kapene, ja piste on risteyksessä.
pub const REUNA_JANA_M: f64 = 40.0;

/// Ajoradan reunat Helsingin ajorata-alueesta, tietomalli.md osio Kulkutapojen sivuttainen sijainti. pisteet ovat ajoneuvotien
/// palojen 5 m välein tihennetyt pisteet, geom::tihenna (pala, tie, järjestys, x, y) ETRS-TM35FIN-metreinä. Kussakin pisteessä kohtisuora jana, pituus REUNA_JANA_M,
/// leikataan yhdistettyyn ajorata-alueeseen, ja pisteestä alkavan osan pituus on etäisyys reunaan oikealle d_O ja vasemmalle d_V.
/// Piste on risteyksessä, kun jana osuu toisen tien ajoradan keskiviivaan yli metrin päässä pisteestä tai alue ei kapene janan
/// matkalla. Risteyksen piste ja alueen ulkopuolinen piste saavat lähimmän risteyksen ulkopuolisen pisteen arvot. Palasta, jolla
/// sellaista pistettä ei ole, ei tule ehdokasta. Tulos on taulussa ajorata_reuna ja ehdokkaina lähteellä kaupunki_ajorata.
/// Palauttaa ehdokkaiden määrän.
pub fn ajoradan_reunat(con: &Connection, pisteet: &[(i64, i64, i64, f64, f64)]) -> i64 {
    con.execute_batch("CREATE OR REPLACE TABLE ajorata_piste (kohde BIGINT, way_id BIGINT, i BIGINT, x DOUBLE, y DOUBLE)").unwrap();
    {
        let mut ap = con.appender("ajorata_piste").unwrap();
        for (k, w, i, x, y) in pisteet { ap.append_row(duckdb::params![k, w, i, x, y]).unwrap(); }
    }
    let l = REUNA_JANA_M;
    con.execute_batch(&format!("
CREATE OR REPLACE TEMP TABLE ajorata_alue AS SELECT ST_MakeValid(geom) geom FROM kaupunki_ajorata WHERE geom IS NOT NULL;
CREATE OR REPLACE TEMP TABLE ajorata_viiva AS SELECT kohde, way_id, ST_MakeLine(list(ST_Point(x, y) ORDER BY i)) g FROM ajorata_piste GROUP BY kohde, way_id HAVING count(*) > 1;
CREATE OR REPLACE TEMP TABLE sade AS
WITH p AS (SELECT *, coalesce(lead(x) OVER w, x) - coalesce(lag(x) OVER w, x) dx, coalesce(lead(y) OVER w, y) - coalesce(lag(y) OVER w, y) dy
           FROM ajorata_piste WINDOW w AS (PARTITION BY kohde ORDER BY i)),
n AS (SELECT kohde, way_id, i, x, y, -dy / sqrt(dx * dx + dy * dy) ux, dx / sqrt(dx * dx + dy * dy) uy FROM p WHERE dx * dx + dy * dy > 0)
SELECT n.*, puoli, ST_MakeLine(ST_Point(x, y), ST_Point(x + puoli * ux * {l}, y + puoli * uy * {l})) g FROM n, (VALUES (1), (-1)) v(puoli);
CREATE OR REPLACE TEMP TABLE sade_alue AS
SELECT s.kohde, s.i, s.puoli, ST_Union_Agg(a.geom) u FROM sade s JOIN ajorata_alue a ON ST_Intersects(s.g, a.geom) GROUP BY ALL;
CREATE OR REPLACE TEMP TABLE sade_d AS
SELECT kohde, i, puoli, max(ST_Length(o)) FILTER (WHERE ST_Distance(o, ST_Point(x, y)) < 0.01) d FROM (
  SELECT s.kohde, s.i, s.puoli, s.x, s.y, unnest(ST_Dump(ST_Intersection(s.g, a.u))).geom o FROM sade s JOIN sade_alue a USING (kohde, i, puoli))
GROUP BY ALL;
CREATE OR REPLACE TABLE ajorata_reuna AS
WITH m AS (
  SELECT s.kohde, s.way_id, s.i, s.x, s.y, s.puoli, d.d,
    d.d IS NULL OR d.d >= {l} - 0.01 OR EXISTS (SELECT 1 FROM ajorata_viiva v WHERE v.way_id <> s.way_id AND d.d > 1
      AND ST_Intersects(v.g, ST_MakeLine(ST_Point(s.x + s.puoli * s.ux, s.y + s.puoli * s.uy), ST_Point(s.x + s.puoli * s.ux * d.d, s.y + s.puoli * s.uy * d.d)))) risteys
  FROM sade s LEFT JOIN sade_d d USING (kohde, i, puoli)),
p AS (SELECT kohde, i, any_value(x) x, any_value(y) y, max(d) FILTER (WHERE puoli = -1) d_o, max(d) FILTER (WHERE puoli = 1) d_v, bool_or(risteys) risteys FROM m GROUP BY kohde, i),
kaikki AS (SELECT a.kohde, a.i, a.x, a.y, p.d_o, p.d_v, coalesce(p.risteys, true) risteys FROM ajorata_piste a LEFT JOIN p USING (kohde, i))
SELECT k.kohde, k.i, k.risteys, (arg_min([h.d_o, h.d_v], (h.x - k.x) ^ 2 + (h.y - k.y) ^ 2 + abs(h.i - k.i) * 1e-9 + h.i * 1e-12)) dd
FROM kaikki k LEFT JOIN kaikki h ON h.kohde = k.kohde AND NOT h.risteys GROUP BY ALL;
INSERT INTO ehdokas SELECT kohde::VARCHAR, 'leveys', 'kaupunki_ajorata', string_agg(printf('%.2f %.2f', dd[1], dd[2]), ';' ORDER BY i),
  (SELECT paino FROM aanestys_saanto WHERE ominaisuus = 'leveys' AND lahde = 'kaupunki_ajorata')
FROM ajorata_reuna GROUP BY kohde HAVING bool_and(dd IS NOT NULL);
")).unwrap();
    con.query_row("SELECT count(*) FROM ehdokas WHERE lahde = 'kaupunki_ajorata'", [], |r| r.get(0)).unwrap()
}

/// Ehdokkaan kaupunki_ajorata arvo pisteittäisiksi reunoiksi (d_O, d_V) metreinä.
pub fn reunat_arvosta(a: &str) -> (Vec<f64>, Vec<f64>) {
    a.split(';').map(|p| { let mut it = p.split(' ').map(|x| x.parse::<f64>().unwrap()); (it.next().unwrap(), it.next().unwrap()) }).unzip()
}

#[cfg(test)]
mod testit {
    use super::*;

    /// Pätemisjärjestys, käyttäjän päätös 13.12.2026: Digiroad pätee ennen OSM:ää, maastotietokanta ennen OSM:ää,
    /// ja OSM käytetään vain, kun muuta lähdettä ei ole.
    #[test]
    fn patemisjarjestys_digiroad_ja_maastotietokanta_ennen_osmia() {
        let con = Connection::open_in_memory().unwrap();
        con.execute_batch("INSTALL spatial; LOAD spatial; CREATE TABLE osm_node (id BIGINT, lon DOUBLE, lat DOUBLE); INSERT INTO osm_node VALUES (7, 25.0, 60.0)").unwrap();
        luo_taulut(&con);
        let r = |k: &str, o: &'static str, l: &'static str, a: &str| (k.to_string(), o, l, a.to_string());
        lisaa_ehdokkaat(&con, &[r("1", "leveys", "osm", "3"), r("1", "leveys", "digiroad", "650"), r("2", "leveys", "osm", "4"),
            r("7", "solmun_paikka", "osm", "POINT (25 60)"), r("7", "solmun_paikka", "mtk", "POINT (25.00001 60.00001)")]);
        let l = leveys(&con);
        assert_eq!(l["1"], ("digiroad".to_string(), "650".to_string()));
        assert_eq!(l["2"], ("osm".to_string(), "4".to_string()));
        assert_eq!(solmun_paikka(&con), 1);
        let (lon, lat): (f64, f64) = con.query_row("SELECT lon, lat FROM osm_node WHERE id = 7", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!((lon, lat), (25.00001, 60.00001));
    }
    // Katu 1 pohjoiseen x = 0, ajorata x -4..6 eli d_O 6 ja d_V 4. Poikkikatu 2 y = 50, ajorata y 45..55.
    #[test]
    fn reunat_ajorata_alueesta_ja_risteys_lahimmasta() {
        let con = Connection::open_in_memory().unwrap();
        con.execute_batch("INSTALL spatial; LOAD spatial; CREATE TABLE kaupunki_ajorata AS SELECT ST_GeomFromText(w) geom FROM (VALUES
 ('POLYGON((-4 -10, 6 -10, 6 110, -4 110, -4 -10))'), ('POLYGON((-60 45, 60 45, 60 55, -60 55, -60 45))')) t(w)").unwrap();
        luo_taulut(&con);
        let mut p = vec![];
        for (i, y) in [0.0, 20.0, 50.0, 80.0, 100.0].iter().enumerate() { p.push((1, 1, i as i64, 0.0, *y)); }
        for (i, x) in [-50.0, 0.0, 50.0].iter().enumerate() { p.push((2, 2, i as i64, *x, 50.0)); }
        // Katu 3 ajorata-alueen ulkopuolella ei saa ehdokasta.
        p.push((3, 3, 0, 500.0, 0.0)); p.push((3, 3, 1, 500.0, 10.0));
        assert_eq!(ajoradan_reunat(&con, &p), 2);
        let a: String = con.query_row("SELECT arvo FROM ehdokas WHERE kohde = '1'", [], |r| r.get(0)).unwrap();
        assert_eq!(a, "6.00 4.00;6.00 4.00;6.00 4.00;6.00 4.00;6.00 4.00");
        let r: bool = con.query_row("SELECT risteys FROM ajorata_reuna WHERE kohde = 1 AND i = 2", [], |r| r.get(0)).unwrap();
        assert!(r);
        // Poikkikadun pisteet x = -50 ja 50: reunat 5 ja 5, risteyspiste x = 0 saa lähimmän arvot.
        let a: String = con.query_row("SELECT arvo FROM ehdokas WHERE kohde = '2'", [], |r| r.get(0)).unwrap();
        assert_eq!(a, "5.00 5.00;5.00 5.00;5.00 5.00");
        assert_eq!(reunat_arvosta("6.00 4.00;1.5 2"), (vec![6.0, 1.5], vec![4.0, 2.0]));
    }
}
