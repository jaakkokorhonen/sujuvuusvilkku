//! Delta-taulut, ehdokkaat ja äänestys muistikannassa, toteutussuunnitelma-duckdb-rust.md kohdat 3.2 Delta-protokolla
//! ja 3.3 Äänestys.
//! - Delta-taulu `<kohdetaulu>_delta` sisältää kohdetaulun sarakkeet ja sarakkeen `muutos` arvoilla lisays, muutos ja poisto.
//!   Yksi SQL-ajo soveltaa deltan: ensin poistetaan muuttuvat ja poistuvat rivit kohdetaulun avaimella, sitten lisätään uudet ja muuttuneet.
//! - Ehdokkaat ovat taulussa `ehdokas` sarakkein kohde, ominaisuus, lahde, arvo ja paino. Säännöt ovat taulussa
//!   `aanestys_saanto`, jossa jokaisella rivillä on peruste: lähde tai merkintä oletus.
//! - Arvo on lähteen kenttä sellaisenaan tekstinä, eikä yksiköitä muunneta: OSM width metreinä tagin tekstinä,
//!   Helsingin osan_leveys metreinä ja Digiroadin DR_LEVEYS ARVO senttimetreinä.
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
  SELECT kohde, arg_max(arvo, paino) arvo, arg_max(lahde, paino) lahde FROM ehdokas WHERE ominaisuus = 'solmun_paikka' GROUP BY kohde)
WHERE lahde <> 'osm'").unwrap();
    sovella_delta(con, "osm_node", &["id"])
}


/// Leveyden äänestys: kohteen voittaa suurimman painon ehdokas taulun aanestys_saanto säännöillä, ja tulos kirjoitetaan
/// tauluun leveys sarakkein kohde, lahde ja arvo. Arvo on lähteen teksti sellaisenaan, joten yksikkö riippuu lähteestä:
/// digiroad senttimetreinä, osm ja hki_kevytliikenne metreinä. Palauttaa tuloksen kohteittain.
pub fn leveys(con: &Connection) -> std::collections::HashMap<String, (String, String)> {
    con.execute_batch("CREATE OR REPLACE TABLE leveys AS
SELECT kohde, v.lahde, v.arvo FROM (SELECT kohde, arg_max({'lahde': lahde, 'arvo': arvo}, paino) v FROM ehdokas WHERE ominaisuus = 'leveys' GROUP BY kohde)").unwrap();
    let mut st = con.prepare("SELECT kohde, lahde, arvo FROM leveys").unwrap();
    st.query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get::<_, String>(1)?, r.get::<_, String>(2)?)))).unwrap().map(|r| r.unwrap()).collect()
}
