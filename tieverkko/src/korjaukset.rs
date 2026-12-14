//! Käsin tehdyt korjaukset tiedostosta tieverkko/korjaukset.csv. Tiedosto käännetään binääriin, joten korjaukset
//! kulkevat versionhallinnassa koodin mukana ja säilyvät, kun raaka-aineisto ladataan uudelleen. Kohde on OSM-solmujen
//! suunnattu pari `S>E`, koska OSM-tunniste pysyy samana aineistoversiosta toiseen. Korjaus, jonka kohdetta ei löydy,
//! kirjoitetaan varoituksena lokiin, jotta vanhentunut korjaus tarkistetaan eikä ohiteta hiljaa.
//!
//! Tyypit:
//! - `poista_rivi`: kohteen rivit poistetaan; arvo tyhjä tai kulkutapa (esim. `car`), jolloin vain sen kulkutavan rivi.
//! - `kulkutapa`: arvo `+walk` lisää ja `-walk` poistaa kulkutavan kohteen riveiltä.
//! - `nopeusrajoitus`: arvo luku tai tyhjä (NULL) kohteen ajoneuvoriveille.

pub const CSV: &str = include_str!("../korjaukset.csv");

#[derive(Debug, PartialEq)]
pub struct Korjaus { pub tyyppi: String, pub s: i64, pub e: i64, pub arvo: String, pub rivi: usize }

/// Lukee korjaukset. Paniikki virheellisestä rivistä, koska väärin kirjoitettu korjaus ei saa jäädä huomaamatta.
pub fn lue(csv: &str) -> Vec<Korjaus> {
    let mut out = vec![];
    for (i, l) in csv.lines().enumerate().skip(1) {
        if l.trim().is_empty() { continue; }
        let k: Vec<&str> = l.splitn(4, ',').collect();
        assert!(k.len() >= 3, "korjaukset.csv rivi {}: liian vähän kenttiä", i + 1);
        let (s, e) = k[1].split_once('>').unwrap_or_else(|| panic!("korjaukset.csv rivi {}: kohde ei ole muotoa S>E", i + 1));
        let s: i64 = s.trim().parse().unwrap_or_else(|_| panic!("korjaukset.csv rivi {}: solmu {s}", i + 1));
        let e: i64 = e.trim().parse().unwrap_or_else(|_| panic!("korjaukset.csv rivi {}: solmu {e}", i + 1));
        let tyyppi = k[0].trim().to_string();
        assert!(["poista_rivi", "kulkutapa", "nopeusrajoitus"].contains(&tyyppi.as_str()), "korjaukset.csv rivi {}: tuntematon tyyppi {tyyppi}", i + 1);
        out.push(Korjaus { tyyppi, s, e, arvo: k[2].trim().to_string(), rivi: i + 1 });
    }
    out
}

/// Soveltaa korjaukset tauluun segmentti. Palauttaa (sovellettu, kohde puuttui).
pub fn sovella(con: &duckdb::Connection, korjaukset: &[Korjaus]) -> (usize, usize) {
    let (mut ok, mut puuttui) = (0, 0);
    for k in korjaukset {
        let n = match k.tyyppi.as_str() {
            "poista_rivi" if k.arvo.is_empty() => con.execute("DELETE FROM segmentti WHERE s = ? AND e = ?", duckdb::params![k.s, k.e]).unwrap(),
            "poista_rivi" => con.execute("DELETE FROM segmentti WHERE s = ? AND e = ? AND list_contains(string_split(tags, ','), ?)", duckdb::params![k.s, k.e, k.arvo]).unwrap(),
            "kulkutapa" => {
                let (lisaa, tapa) = (k.arvo.starts_with('+'), k.arvo.trim_start_matches(['+', '-']));
                if lisaa {
                    con.execute("UPDATE segmentti SET tags = array_to_string(list_concat(string_split(tags, ',')[1:1], [?], string_split(tags, ',')[2:]), ',')
                                 WHERE s = ? AND e = ? AND NOT list_contains(string_split(tags, ','), ?)", duckdb::params![tapa, k.s, k.e, tapa]).unwrap()
                } else {
                    con.execute("UPDATE segmentti SET tags = array_to_string(list_filter(string_split(tags, ','), lambda x: x <> ?), ',')
                                 WHERE s = ? AND e = ? AND list_contains(string_split(tags, ','), ?)", duckdb::params![tapa, k.s, k.e, tapa]).unwrap()
                }
            }
            _ => {
                let v: Option<i64> = if k.arvo.is_empty() { None } else { Some(k.arvo.parse().unwrap_or_else(|_| panic!("korjaukset.csv rivi {}: arvo {}", k.rivi, k.arvo))) };
                con.execute("UPDATE segmentti SET lim = ? WHERE s = ? AND e = ? AND list_has_any(string_split(tags, ','), ['car', 'bicycle'])", duckdb::params![v, k.s, k.e]).unwrap()
            }
        };
        if n == 0 {
            eprintln!("VAROITUS korjaukset.csv rivi {}: kohdetta {}>{} ei löytynyt, tarkista korjaus", k.rivi, k.s, k.e);
            puuttui += 1;
        } else {
            ok += 1;
        }
    }
    // Rivi, jolle jää vain tie ja taajama, ei kelpaa segmentiksi.
    con.execute_batch("DELETE FROM segmentti WHERE len(list_filter(string_split(tags, ','), lambda x: x IN ('car', 'bicycle', 'walk', 'running'))) = 0").unwrap();
    (ok, puuttui)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kanta() -> duckdb::Connection {
        let con = duckdb::Connection::open_in_memory().unwrap();
        con.execute_batch("CREATE TABLE segmentti (id BIGINT, s BIGINT, e BIGINT, ll DOUBLE[], tags VARCHAR, lim BIGINT, lahteet UTINYINT);
            INSERT INTO segmentti VALUES (1, 1, 2, [], 'residential,car,taajama', 30, 0), (2, 1, 2, [], 'residential,walk,running,taajama', NULL, 0),
            (3, 2, 1, [], 'residential,car,taajama', 30, 0)").unwrap();
        con
    }

    #[test]
    fn tiedosto_on_luettavissa() { lue(CSV); }

    #[test]
    fn poisto_rajaa_kulkutavan_ja_puuttuva_varoittaa() {
        let con = kanta();
        let k = lue("tyyppi,kohde,arvo,perustelu,paivays,tekija\npoista_rivi,1>2,car,testi,2026-12-09,x\nnopeusrajoitus,9>9,,testi,2026-12-09,x\n");
        assert_eq!(sovella(&con, &k), (1, 1));
        let n: i64 = con.query_row("SELECT count(*) FROM segmentti", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 2);
    }

    #[test]
    fn kulkutavan_poisto_ja_nopeusrajoitus() {
        let con = kanta();
        let k = lue("h\nkulkutapa,1>2,-walk,t,d,x\nnopeusrajoitus,2>1,,t,d,x\n");
        assert_eq!(sovella(&con, &k), (2, 0));
        let t: String = con.query_row("SELECT string_agg(tags, ';' ORDER BY id) FROM segmentti", [], |r| r.get(0)).unwrap();
        assert_eq!(t, "residential,car,taajama;residential,running,taajama;residential,car,taajama");
        let l: Option<i64> = con.query_row("SELECT lim FROM segmentti WHERE id = 3", [], |r| r.get(0)).unwrap();
        assert_eq!(l, None);
    }
}
