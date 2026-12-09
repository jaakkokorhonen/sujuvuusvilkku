//! Liikkumismuodot OSM-tageista ja pääsysuodatin muistikannassa, toteutussuunnitelma-duckdb-rust.md vaihe 3.
//! Taulut ovat tietomalli.md:n taulukot sellaisinaan: liikkumismuodot_tageista on osio Liikkumismuodot tageista,
//! sallitut_tiet ja paasysuodatin ovat osion Tieverkon sallitut tiet ja pääsysuodatin kaksi taulukkoa.
//! Tulos on taulu osm_way_liikkumismuodot (id, liikkumismuodot), ja se korvaa osm.rs:n funktion allowed_modes.
//! Kulkutavat ovat segmentin tags-kentän nimet walk, running, bicycle ja car.
use duckdb::Connection;

/// Osion Liikkumismuodot tageista rivit: (ehto SQL:nä tien tageille t, liikkumismuodot, lähde).
/// Ensimmäinen osuva rivi voittaa, siksi pururata on ensin: sen muodot korvaavat tien muodot.
/// Taulukon rivi "highway=cycleway ilman foot-tagia, vaikka tieliikennelaki sallii" on sama ehto kuin rivi 3, eikä se tuo omaa ehtoa.
/// Juoksu kävelyn rinnalla: tietomalli.md:n taulukko mainitsee kävelyn ja juoksun yhdessä muilla riveillä kuin pyörätiellä.
/// Pyörätien foot=yes-rivillä juoksu on **Oletus**, sama kuin aiemmassa allowed_modes-funktiossa, joka lisäsi juoksun aina kävelyn rinnalle.
const TAGEISTA: &[(&str, &str, &str)] = &[
    ("t['surface'] = 'woodchips'", "walk running",
     "päätös 5.12.2026, pururata on juoksemiseen ja talvisin hiihtämiseen, tunnistetaan vain tagilla surface=woodchips; päätös 9.12.2026, pururadalla saa kävellä"),
    ("t['highway'] = 'cycleway' AND t['foot'] IN ('yes', 'designated')", "bicycle walk running",
     "päätös 5.12.2026, foot=designated päätös 5.12.2026; juoksu Oletus"),
    ("t['highway'] = 'cycleway'", "bicycle",
     "päätös 5.12.2026, jalankulkija ei saa kulkea pyörätiellä, jolla ei ole foot-tagia"),
    ("t['highway'] IN ('path', 'pedestrian', 'track') AND t['bicycle'] IN ('no', 'use_sidepath')", "walk running",
     "päätös 5.12.2026 highway=path ja bicycle=no; OSM-wiki Key:bicycle use_sidepath"),
    ("t['highway'] = 'path'", "walk running bicycle",
     "päätös 5.12.2026, poluilla saa yleensä pyöräillä, jos ei ole erikseen kielletty"),
    ("t['highway'] = 'pedestrian'", "walk running bicycle",
     "tieliikennelaki 729/2018 2 § 17 kohta, kävelykatu on jalankulku- ja polkupyöräliikenteelle tarkoitettu"),
    ("t['highway'] = 'track'", "walk running bicycle",
     "OSM-wiki Access restrictions, Finland, päätös 5.12.2026; Suomen oletus bicycle yes"),
    ("t['highway'] = 'footway' AND t['bicycle'] IN ('yes', 'designated')", "walk running bicycle",
     "päätös 5.12.2026, tieliikennelaki 729/2018 18 §"),
    ("t['highway'] = 'footway'", "walk running",
     "päätös 5.12.2026, tieliikennelaki 729/2018 18 §"),
    ("t['highway'] = 'bridleway' AND t['bicycle'] IN ('yes', 'designated')", "walk running bicycle",
     "OSM-wiki Access restrictions, Finland, päätös 5.12.2026; Suomen oletus bicycle no"),
    ("t['highway'] = 'bridleway'", "walk running",
     "OSM-wiki Access restrictions, Finland, päätös 5.12.2026; Suomen oletus bicycle no"),
];

/// Osion Tieverkon sallitut tiet ja pääsysuodatin ensimmäinen taulukko, OSRM-profiilit foot.lua, bicycle.lua ja car.lua.
/// Pyöräilyn footway ja pedestrian ovat osion Liikkumismuodot tageista ehtoja, ja ne tulevat rivien kautta, päätös 5.12.2026 kohta 2.
const SALLITUT: &[(&str, &str)] = &[
    ("walk", "primary primary_link secondary secondary_link tertiary tertiary_link unclassified residential living_street service track path steps pedestrian platform footway"),
    ("bicycle", "cycleway primary primary_link secondary secondary_link tertiary tertiary_link residential unclassified living_street service track path"),
    ("car", "motorway motorway_link trunk trunk_link primary primary_link secondary secondary_link tertiary tertiary_link unclassified residential living_street service winter_road ice_road"),
];

/// Osion toinen taulukko: luettavat tagit järjestyksessä, ensimmäinen osuma voittaa, ja estävät arvot.
/// Kävely: forestry ei estä, päätös 8.12.2026. agricultural estää vain viljelykaudella, ja viljelykauden toteutus on avoin;
/// koska aluetiedosto on sama koko vuoden, agricultural estää kävelyn aina. Tämä on **Oletus**, sama kuin aiemmin.
/// Pyöräily: dismount estää, koska pyörää taluttava kulkee jalan; käyttäjä 9.12.2026 datareview, OSM-tie 982934837.
/// Autoilu: car.lua:n access_tags_hierarchy ja estävät arvot, lista sama kuin aiemmassa allowed_modes-funktiossa.
const PAASY: &[(&str, &str, &str)] = &[
    ("walk", "foot access", "no delivery use_sidepath agricultural"),
    ("bicycle", "bicycle vehicle access", "no agricultural forestry delivery use_sidepath dismount"),
    ("car", "motorcar motor_vehicle vehicle access",
     "no agricultural forestry emergency psv taxi share_taxi minibus bus foot emergency_vehicle restricted military official customers delivery destination permit residents"),
];

fn lista(s: &str) -> String {
    format!("[{}]", s.split(' ').map(|x| format!("'{x}'")).collect::<Vec<_>>().join(", "))
}

/// Luo taulut ja laskee jokaiselle osm_way-tielle sallitut liikkumismuodot tauluun osm_way_liikkumismuodot.
/// Tie, jolla ei ole yhtään sallittua muotoa, jää taulusta pois.
pub fn luo(con: &Connection) {
    let mut sql = String::from(
        "CREATE OR REPLACE TABLE liikkumismuodot_tageista (ehto VARCHAR, liikkumismuodot VARCHAR[], lahde VARCHAR);
CREATE OR REPLACE TABLE sallitut_tiet (kulkutapa VARCHAR, highway VARCHAR[]);
CREATE OR REPLACE TABLE paasysuodatin (kulkutapa VARCHAR, luettava_tagi VARCHAR[], estavat_arvot VARCHAR[]);\n");
    for (e, m, l) in TAGEISTA {
        sql += &format!("INSERT INTO liikkumismuodot_tageista VALUES ('{}', {}, '{}');\n", e.replace('\'', "''"), lista(m), l);
    }
    for (k, h) in SALLITUT { sql += &format!("INSERT INTO sallitut_tiet VALUES ('{k}', {});\n", lista(h)); }
    for (k, t, e) in PAASY { sql += &format!("INSERT INTO paasysuodatin VALUES ('{k}', {}, {});\n", lista(t), lista(e)); }
    con.execute_batch(&sql).unwrap();
    // Ehdot luetaan taulusta lisäysjärjestyksessä, ja niistä tehdään CASE, jossa ensimmäinen osuva rivi voittaa.
    let mut st = con.prepare("SELECT ehto, liikkumismuodot::VARCHAR FROM liikkumismuodot_tageista ORDER BY rowid").unwrap();
    let rivit: Vec<(String, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|r| r.unwrap()).collect();
    let case: String = rivit.iter().map(|(e, m)| format!(" WHEN {e} THEN {}", lista(m.trim_matches(|c| c == '[' || c == ']').replace(", ", " ").as_str()))).collect();
    // Tie, jota taulukko Liikkumismuodot tageista ei koske, saa sallittujen teiden kulkutavat; juoksu kävelyn rinnalla on Oletus,
    // sama kuin aiemmin. Juoksulle luetaan kävelyn pääsytagit, Oletus, sama kuin aiemmin.
    con.execute_batch(&format!(
        "CREATE OR REPLACE TABLE osm_way_liikkumismuodot AS
WITH p AS (
  SELECT w.id, w.tags t, CASE{case} ELSE NULL END lm FROM osm_way w),
o AS (
  SELECT p.id, p.t, coalesce(p.lm, (
    SELECT CASE WHEN list_contains(list(s.kulkutapa), 'walk') THEN list_append(list(s.kulkutapa), 'running') ELSE list(s.kulkutapa) END
    FROM sallitut_tiet s WHERE list_contains(s.highway, p.t['highway']))) lm FROM p),
m AS (SELECT id, t, unnest(lm) muoto FROM o WHERE lm IS NOT NULL)
SELECT m.id, list(m.muoto ORDER BY m.muoto) liikkumismuodot
FROM m JOIN paasysuodatin a ON a.kulkutapa = CASE m.muoto WHEN 'running' THEN 'walk' ELSE m.muoto END
WHERE NOT coalesce(list_contains(a.estavat_arvot,
  list_filter(list_transform(a.luettava_tagi, lambda k: m.t[k]), lambda v: v IS NOT NULL)[1]), false)
GROUP BY m.id"
    )).unwrap();
}

#[cfg(test)]
mod tests {
    /// OSM-tie 982934837: kävelykatu, bicycle=dismount ja foot=designated saa kävelyn ja juoksun mutta ei pyöräilyä.
    /// Informal-polku 1331894267 saa kaikki kolme, koska informal=yes ei estä kävelyä.
    #[test]
    fn dismount_estaa_pyorailyn() {
        let con = duckdb::Connection::open_in_memory().unwrap();
        con.execute_batch("CREATE TABLE osm_way AS SELECT * FROM (VALUES
            (982934837, MAP {'highway': 'pedestrian', 'bicycle': 'dismount', 'foot': 'designated'}),
            (1331894267, MAP {'highway': 'path', 'informal': 'yes', 'mtb': 'yes'})) v(id, tags)").unwrap();
        super::luo(&con);
        let mut st = con.prepare("SELECT id, liikkumismuodot::VARCHAR FROM osm_way_liikkumismuodot ORDER BY id").unwrap();
        let r: Vec<(i64, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|r| r.unwrap()).collect();
        assert_eq!(r, vec![(982934837, "[running, walk]".to_string()), (1331894267, "[bicycle, running, walk]".to_string())]);
    }

    /// Pururata surface=woodchips saa kävelyn ja juoksun, päätös 9.12.2026, mutta ei pyöräilyä, vaikka highway=path.
    #[test]
    fn pururadalla_saa_kavella() {
        let con = duckdb::Connection::open_in_memory().unwrap();
        con.execute_batch("CREATE TABLE osm_way AS SELECT * FROM (VALUES
            (1, MAP {'highway': 'path', 'surface': 'woodchips'})) v(id, tags)").unwrap();
        super::luo(&con);
        let r: String = con.query_row("SELECT liikkumismuodot::VARCHAR FROM osm_way_liikkumismuodot WHERE id = 1", [], |r| r.get(0)).unwrap();
        assert_eq!(r, "[running, walk]");
    }
}
