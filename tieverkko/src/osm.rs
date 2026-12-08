//! OSM-tiet ja -solmut lähdetietokannasta, risteysvälien palat, renkaiden katkaisu,
//! tagit, kulkutavat ja taajama-alue. tietomalli.md osiot Solmu, Tagit, Segmentti tieverkossa
//! ja Tieverkon sallitut tiet ja pääsysuodatin.
use crate::harm::Map;
use geos::{Geom, Geometry, PreparedGeometry};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

pub type Tags = HashMap<String, String>;

pub struct Way {
    pub id: i64,
    pub nodes: Vec<i64>,
    pub tags: Tags,
    /// Sallitut kulkutavat taulusta osm_way_liikkumismuodot, liikkumismuodot.rs.
    pub allowed: HashSet<&'static str>,
}

pub struct Osm {
    pub ways: Vec<Way>,
    /// ETRS-TM35FIN-metrit
    pub nodes_map: Map<(f64, f64)>,
    pub lonlat: Map<(f64, f64)>,
    /// tiet, joissa solmu on, solmun mukaan
    pub uses: Map<u32>,
    /// (tien indeksi ways-listassa, solmut)
    pub pieces: Vec<(usize, Vec<i64>)>,
    pub cross_ways: HashSet<i64>,
    pub osm_base: String,
    pub fwd: proj::Proj,
    pub inv_proj: proj::Proj,
}

fn set(s: &str) -> HashSet<&'static str> { s.split(' ').map(|x| -> &'static str { Box::leak(x.to_string().into_boxed_str()) }).collect() }
pub static TAGS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| set("motorway trunk primary secondary tertiary unclassified residential living_street pedestrian footway cycleway road path shoulder private service track steps bridleway busway via_ferrata motorway_link trunk_link primary_link secondary_link tertiary_link cycle_lane crossing"));
pub static VEHICLE: LazyLock<HashSet<&'static str>> = LazyLock::new(|| set("motorway trunk primary secondary tertiary unclassified residential road service living_street motorway_link trunk_link primary_link secondary_link tertiary_link winter_road ice_road"));
pub static NONMOTOR: LazyLock<HashSet<&'static str>> = LazyLock::new(|| set("footway cycleway path pedestrian steps track bridleway crossing platform"));
pub fn oneway(t: &Tags) -> i32 {
    let g = |k: &str| t.get(k).map(|s| s.as_str()).unwrap_or("");
    if matches!(g("highway"), "footway" | "pedestrian" | "path" | "steps") || g("footway") == "sidewalk" { return 0; }
    if matches!(g("oneway"), "yes" | "1" | "true") { return 1; }
    if g("oneway") == "-1" { return -1; }
    if g("junction") == "roundabout" && g("oneway") != "no" { return 1; }
    0
}

pub fn tag_of(t: &Tags) -> String {
    let g = |k: &str| t.get(k).map(|s| s.as_str()).unwrap_or("");
    if g("access") == "private" { return "private".into(); }
    if g("footway") == "crossing" || g("cycleway") == "crossing" || g("path") == "crossing" { return "crossing".into(); }
    g("highway").to_string()
}

/// OSM width metreinä: ensimmäinen luku, pilkku desimaalierottimena sallittu.
pub fn width_m(t: &Tags) -> Option<f64> {
    leveys_m(t.get("width")?)
}

/// OSM width -tagin teksti metreinä: pilkku desimaalierottimena, ensimmäinen sana; jäsentymätön on None.
pub fn leveys_m(v: &str) -> Option<f64> {
    v.replace(',', ".").split_whitespace().next()?.parse().ok()
}

impl Osm {
    pub fn coords(&self, ids: &[i64]) -> Vec<f64> {
        ids.iter().flat_map(|n| { let p = self.nodes_map[n]; [p.0, p.1] }).collect()
    }
    /// ETRS-TM35FIN -> lon,lat
    pub fn inv(&self, c: &[f64]) -> Vec<f64> {
        let mut v: Vec<(f64, f64)> = c.chunks(2).map(|p| (p[0], p[1])).collect();
        self.inv_proj.convert_array(&mut v).unwrap();
        v.into_iter().flat_map(|p| [p.0, p.1]).collect()
    }
}

/// Risteykset kaikista teistä: solmu, joka on useammalla kuin yhdellä tiellä tai jonka sama tie kulkee
/// kahdesti. Suljetun tien viimeinen solmu on sama kuin ensimmäinen, eikä sitä lasketa toiseen kertaan.
/// Ilman toista ehtoa omaan välisolmuunsa päättyvä tie jäi silmukaksi, jonka alku- ja loppusolmu ovat samat.
pub fn node_uses(ways: &[Way]) -> Map<u32> {
    let mut uses: Map<u32> = Map::default();
    for w in ways {
        let n = if w.nodes.len() > 1 && w.nodes.first() == w.nodes.last() { w.nodes.len() - 1 } else { w.nodes.len() };
        for &x in &w.nodes[..n] { *uses.entry(x).or_insert(0) += 1; }
    }
    uses
}

pub fn load(con: &duckdb::Connection) -> Osm {
    let fwd = proj::Proj::new_known_crs("EPSG:4326", "EPSG:3067", None).unwrap();
    let inv_proj = proj::Proj::new_known_crs("EPSG:3067", "EPSG:4326", None).unwrap();
    let osm_base: String = con.query_row("SELECT value FROM lahde_meta WHERE key = 'osm_base'", [], |r| r.get(0)).unwrap();
    let meta = |k: &str| con.query_row("SELECT value FROM lahde_meta WHERE key = ?", [k], |r| r.get::<_, String>(0)).ok();
    let _ = crate::alueet::LAHDE.set((meta("area"), meta("digiroad"), meta("mml")));
    let mut lonlat: Map<(f64, f64)> = Map::default();
    let mut st = con.prepare("SELECT id, lon, lat FROM osm_node").unwrap();
    let mut ids = vec![];
    let mut pts = vec![];
    for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?, r.get::<_, f64>(2)?))).unwrap() {
        let (i, x, y) = r.unwrap();
        lonlat.insert(i, (x, y));
        ids.push(i);
        pts.push((x, y));
    }
    fwd.convert_array(&mut pts).unwrap();
    let mut nodes_map: Map<(f64, f64)> = Map::default();
    for (i, p) in ids.into_iter().zip(pts) { nodes_map.insert(i, p); }
    let mut ways = vec![];
    use duckdb::types::Value;
    let mut st = con.prepare("SELECT w.id, w.nodes::BIGINT[], to_json(w.tags)::VARCHAR, coalesce(l.liikkumismuodot, [])::VARCHAR FROM osm_way w LEFT JOIN osm_way_liikkumismuodot l USING (id) ORDER BY w.id").unwrap();
    for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Value>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, String>(3)?))).unwrap() {
        let (id, n, t, lm) = r.unwrap();
        // Solmulista luetaan listatyyppinä; muu kuin BIGINT-alkio pysäyttää ajon, jotta solmu ei katoa hiljaa.
        let Value::List(n) = n else { panic!("tien {id} solmut eivät ole lista: {n:?}") };
        let nodes: Vec<i64> = n.into_iter().map(|x| match x { Value::BigInt(v) => v, x => panic!("tien {id} solmu ei ole BIGINT: {x:?}") }).collect();
        let tags: Tags = t.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let allowed = lm.trim_matches(|c| c == '[' || c == ']').split(',').map(str::trim).filter(|x| !x.is_empty())
            .map(|x| -> &'static str { match x { "walk" => "walk", "running" => "running", "bicycle" => "bicycle", "car" => "car", _ => panic!("tuntematon kulkutapa {x}") } }).collect();
        ways.push(Way { id, nodes, tags, allowed });
    }
    let uses = node_uses(&ways);
    // Risteysvälien palat SQL:llä taulusta osm_way tauluun pala, toteutussuunnitelma vaihe 5.
    con.execute_batch(PALAT_SQL).unwrap();
    katkaise_renkaat(con);
    let pieces = lue_palat(con, &ways);
    // Toteutussuunnitelma vaihe 5: palat kirjoitetaan kantaan deltana ja luetaan takaisin taulusta pala.
    kirjoita_palat(con, &ways, &pieces);
    let pieces = lue_palat(con, &ways);
    let cross_ways = ways.iter().filter(|w| {
        let g = |k: &str| w.tags.get(k).map(|s| s.as_str());
        g("footway") == Some("crossing") || g("cycleway") == Some("crossing")
            || (matches!(g("highway"), Some("footway") | Some("cycleway") | Some("path")) && w.tags.contains_key("crossing"))
    }).map(|w| w.id).collect();
    Osm { ways, nodes_map, lonlat, uses, pieces, cross_ways, osm_base, fwd, inv_proj }
}

/// Risteysvälien palat taulusta osm_way tauluun pala. Solmu on risteys, kun sitä käyttää useampi kuin yksi
/// tie tai sama tie kahdesti; suljetun tien viimeistä solmua ei lasketa, kuten node_uses. Tien solmuista
/// otetaan vain taulussa osm_node olevat, ja alle kahden solmun tie ei tuota palaa. Pala katkeaa risteykseen
/// ja tien viimeiseen solmuun, ensimmäinen solmu ei katkaise. id on palan järjestysnumero tien id:n ja
/// palan järjestyksen mukaan.
const PALAT_SQL: &str = "CREATE OR REPLACE TABLE pala AS
WITH w AS (SELECT id, nodes::BIGINT[] n FROM osm_way),
u AS (SELECT x, count(*) c FROM (SELECT unnest(CASE WHEN len(n) > 1 AND n[1] = n[len(n)] THEN n[1:len(n) - 1] ELSE n END) x FROM w) GROUP BY x),
s AS (SELECT id, unnest(n) x, generate_subscripts(n, 1) i FROM w),
f AS (SELECT id, x, row_number() OVER (PARTITION BY id ORDER BY i) - 1 k, count(*) OVER (PARTITION BY id) m
      FROM s WHERE x IN (SELECT id FROM osm_node)),
b AS (SELECT f.id, f.x, f.k, f.m, (f.k > 0 AND (f.k = f.m - 1 OR u.c > 1))::INT r FROM f JOIN u USING (x) WHERE f.m >= 2),
c AS (SELECT *, sum(r) OVER (PARTITION BY id ORDER BY k ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) - r p FROM b),
e AS (SELECT id, x, k, unnest(CASE WHEN r = 1 AND k < m - 1 THEN [p, p + 1] ELSE [p] END) p FROM c),
g AS (SELECT id way_id, p, list(x ORDER BY k) nodes FROM e GROUP BY id, p)
SELECT (row_number() OVER (ORDER BY way_id, p) - 1)::BIGINT id, way_id, nodes FROM g ORDER BY id";

/// Renkaiden ja saman solmuparin palojen katkaisu taulussa pala, tietomalli.md Segmentti tieverkossa.
/// Vähintään kolmen solmun pala katkaistaan, kun se on silmukka tai toisella palalla on samat päätesolmut
/// kummin päin tahansa. Vähintään neljän solmun silmukka katkaistaan kolmeen osaan välisolmuista, jotka
/// ovat lähimpänä kolmannesta ja kahta kolmannesta pituudesta, muu pala kahteen osaan puoliväliä
/// lähimmästä välisolmusta; tasatilanteessa voittaa aiempi solmu. Pituus on ETRS-TM35FIN-metreinä
/// kumulatiivinen summa järjestysnumeron mukaan. Toistetaan, kunnes mikään pala ei katkea.
const RENGAS_SQL: &str = "CREATE OR REPLACE TEMP TABLE pala_uusi AS
WITH p AS (SELECT id, way_id, nodes, len(nodes) l, nodes[1] = nodes[len(nodes)] lp,
             count(*) OVER (PARTITION BY least(nodes[1], nodes[len(nodes)]), greatest(nodes[1], nodes[len(nodes)])) c FROM pala),
x AS (SELECT id, l, lp, lp AND l >= 4 kolme FROM p WHERE l >= 3 AND (lp OR c > 1)),
s AS (SELECT id, unnest(nodes) n, generate_subscripts(nodes, 1) - 1 k FROM p WHERE id IN (SELECT id FROM x)),
g AS (SELECT s.id, s.k, ST_Transform(ST_Point(o.lon, o.lat), 'EPSG:4326', 'EPSG:3067', always_xy := true) pt FROM s JOIN osm_node o ON o.id = s.n),
q AS (SELECT id, k, ST_X(pt) px, ST_Y(pt) py FROM g),
d AS (SELECT id, k, coalesce(sqrt((lag(px) OVER w - px) * (lag(px) OVER w - px) + (lag(py) OVER w - py) * (lag(py) OVER w - py)), 0) dd
      FROM q WINDOW w AS (PARTITION BY id ORDER BY k)),
cu AS (SELECT id, k, sum(dd) OVER (PARTITION BY id ORDER BY k ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) cum FROM d),
t AS (SELECT cu.*, last_value(cum) OVER (PARTITION BY id ORDER BY k ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING) tot, x.l, x.kolme FROM cu JOIN x USING (id)),
v1 AS (SELECT id, k b1 FROM t WHERE k BETWEEN 1 AND l - 2 - kolme::INT
       QUALIFY row_number() OVER (PARTITION BY id ORDER BY abs(cum - CASE WHEN kolme THEN tot / 3::DOUBLE ELSE tot / 2::DOUBLE END), k) = 1),
v2 AS (SELECT t.id, t.k b2 FROM t JOIN v1 USING (id) WHERE t.kolme AND t.k BETWEEN v1.b1 + 1 AND t.l - 2
       QUALIFY row_number() OVER (PARTITION BY t.id ORDER BY abs(t.cum - 2::DOUBLE * t.tot / 3::DOUBLE), t.k) = 1),
r AS (SELECT p.id, p.way_id, CASE WHEN v1.b1 IS NULL THEN [p.nodes]
        WHEN v2.b2 IS NULL THEN [p.nodes[1:v1.b1 + 1], p.nodes[v1.b1 + 1:]]
        ELSE [p.nodes[1:v1.b1 + 1], p.nodes[v1.b1 + 1:v2.b2 + 1], p.nodes[v2.b2 + 1:]] END osat
      FROM p LEFT JOIN v1 USING (id) LEFT JOIN v2 USING (id)),
o AS (SELECT id, way_id, unnest(osat) nodes, generate_subscripts(osat, 1) j FROM r)
SELECT (row_number() OVER (ORDER BY id, j) - 1)::BIGINT id, way_id, nodes FROM o ORDER BY id";

fn katkaise_renkaat(con: &duckdb::Connection) {
    con.execute_batch("LOAD spatial").unwrap();
    loop {
        con.execute_batch(RENGAS_SQL).unwrap();
        let (vanha, uusi): (i64, i64) = con.query_row("SELECT (SELECT count(*) FROM pala), (SELECT count(*) FROM pala_uusi)", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        con.execute_batch("CREATE OR REPLACE TABLE pala AS SELECT * FROM pala_uusi ORDER BY id; DROP TABLE pala_uusi").unwrap();
        if uusi == vanha { break; }
    }
}

/// Palat tauluun pala deltana, toteutussuunnitelma kohta 3.2 ja vaihe 5. id on palan järjestysnumero,
/// joten lukeminen id-järjestyksessä antaa saman järjestyksen kuin laskenta.
fn kirjoita_palat(con: &duckdb::Connection, ways: &[Way], pieces: &[(usize, Vec<i64>)]) {
    con.execute_batch("CREATE OR REPLACE TABLE pala (id BIGINT PRIMARY KEY, way_id BIGINT, nodes BIGINT[])").unwrap();
    crate::aanestys::luo_delta(con, "pala");
    {
        let mut ap = con.appender("pala_delta").unwrap();
        for (i, (wi, s)) in pieces.iter().enumerate() {
            ap.append_row(duckdb::params![i as i64, ways[*wi].id, duckdb::types::Value::List(s.iter().map(|&n| duckdb::types::Value::BigInt(n)).collect()), "lisays"]).unwrap();
        }
    }
    crate::aanestys::sovella_delta(con, "pala", &["id"]);
}

/// Palat taulusta pala id-järjestyksessä, way_id muunnetaan tien indeksiksi ways-listassa.
/// Solmut luetaan listatyyppinä; muu kuin BIGINT-arvo pysäyttää ajon, jotta solmu ei katoa palasta hiljaa.
pub fn lue_palat(con: &duckdb::Connection, ways: &[Way]) -> Vec<(usize, Vec<i64>)> {
    use duckdb::types::Value;
    let wi: HashMap<i64, usize> = ways.iter().enumerate().map(|(i, w)| (w.id, i)).collect();
    let mut st = con.prepare("SELECT id, way_id, nodes FROM pala ORDER BY id").unwrap();
    st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, Value>(2)?))).unwrap().map(|r| {
        let (id, w, n) = r.unwrap();
        let Value::List(l) = n else { panic!("palan {id} solmut eivät ole lista: {n:?}") };
        let nodes = l.into_iter().map(|x| match x { Value::BigInt(v) => v, x => panic!("palan {id} solmu ei ole BIGINT: {x:?}") }).collect();
        (*wi.get(&w).unwrap_or_else(|| panic!("palan {id} tie {w} puuttuu")), nodes)
    }).collect()
}

/// Taajama-alueet ETRS-TM35FIN-koordinaateissa, tietomalli.md Nopeusrajoitus.
pub struct Taajama { prep: PreparedGeometry<'static> }

impl Taajama {
    pub fn load(con: &duckdb::Connection, fwd: &proj::Proj) -> Taajama {
        let mut st = con.prepare("SELECT ST_AsWKB(geom) FROM taajama ORDER BY OGC_FID, rowid").unwrap();
        let gs: Vec<Geometry> = st.query_map([], |r| r.get::<_, Vec<u8>>(0)).unwrap().map(|b| Geometry::new_from_wkb(&b.unwrap()).unwrap()).collect();
        let coll = Geometry::create_geometry_collection(gs).unwrap();
        let u = coll.unary_union().unwrap();
        let t = u.transform_xy(|x, y| { let p = fwd.convert((x, y)).unwrap(); Some((p.0, p.1)) }).unwrap();
        let g: &'static Geometry = Box::leak(Box::new(t));
        Taajama { prep: g.to_prepared_geom().unwrap() }
    }
    pub fn contains(&self, x: f64, y: f64) -> bool {
        self.prep.contains(&Geometry::create_point(geos::CoordSeq::new_from_vec(&[&[x, y]]).unwrap()).unwrap()).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regressio: OSM-tie 32654393 Rovaniemellä päättyy omaan välisolmuunsa 367111517, ja alueen 96460
    /// tieverkkoon tuli segmentti, jonka alku- ja loppusolmu olivat 367111517.
    #[test]
    fn omaan_valisolmuunsa_paattyvan_tien_solmu_on_risteys() {
        let nodes = vec![367111515, 12923550001, 6050805837, 367111516, 367111517, 367111518, 6050805829, 6050805830, 6050805831, 6050805832, 6050805833, 6050805834, 6050805835, 6050805836, 367111517];
        let uses = node_uses(&[Way { id: 32654393, nodes, tags: Tags::default(), allowed: HashSet::new() }]);
        assert_eq!(uses[&367111517], 2);
        assert_eq!(uses[&367111518], 1);
    }

    /// Palat säilyvät kannan kautta kulkiessaan, toteutussuunnitelma vaihe 5: sama Rovaniemen tie 32654393
    /// katkaistuna risteyssolmusta 367111517, kirjoitettuna tauluun pala ja luettuna takaisin id-järjestyksessä.
    #[test]
    fn palat_kannan_kautta_samat() {
        let nodes = vec![367111515, 12923550001, 6050805837, 367111516, 367111517, 367111518, 6050805829, 6050805830, 6050805831, 6050805832, 6050805833, 6050805834, 6050805835, 6050805836, 367111517];
        let ways = vec![Way { id: 32654393, nodes: nodes.clone(), tags: Tags::default(), allowed: HashSet::new() }];
        let pieces = vec![(0, nodes[..5].to_vec()), (0, nodes[4..].to_vec())];
        let con = duckdb::Connection::open_in_memory().unwrap();
        kirjoita_palat(&con, &ways, &pieces);
        assert_eq!(lue_palat(&con, &ways), pieces);
    }

    /// Palat SQL:llä: Rovaniemen tie 32654393 katkeaa omaan välisolmuunsa 367111517, osm_node-taulusta
    /// puuttuva solmu 367111516 jätetään pois, tie 2 jakaa solmun 367111515 ja tie 3 jää yhden solmun takia pois.
    #[test]
    fn palat_sql_katkaisee_risteyksiin() {
        let con = duckdb::Connection::open_in_memory().unwrap();
        con.execute_batch("CREATE TABLE osm_way (id BIGINT, nodes BIGINT[]); CREATE TABLE osm_node (id BIGINT);
            INSERT INTO osm_way VALUES (32654393, [367111515, 12923550001, 367111516, 367111517, 367111518, 6050805829, 367111517]),
              (2, [1, 367111515, 3]), (3, [1, 99]);
            INSERT INTO osm_node SELECT DISTINCT x FROM (SELECT unnest(nodes) x FROM osm_way) WHERE x NOT IN (367111516, 99)").unwrap();
        con.execute_batch(PALAT_SQL).unwrap();
        let ways: Vec<Way> = [2, 3, 32654393].iter().map(|&id| Way { id, nodes: vec![], tags: Tags::default(), allowed: HashSet::new() }).collect();
        assert_eq!(lue_palat(&con, &ways), vec![
            (0, vec![1, 367111515]), (0, vec![367111515, 3]),
            (2, vec![367111515, 12923550001, 367111517]), (2, vec![367111517, 367111518, 6050805829, 367111517]),
        ]);
    }

    /// Renkaat SQL:llä: noin 111 metrin neliön silmukka 1-2-3-4-1 katkeaa kolmeen osaan solmuista 2 ja 4,
    /// ja saman solmuparin 10-12 rinnakkaiset palat kahteen osaan välisolmustaan.
    #[test]
    fn renkaat_sql_katkaisee_silmukan_ja_rinnakkaiset() {
        let con = duckdb::Connection::open_in_memory().unwrap();
        con.execute_batch("INSTALL spatial; CREATE TABLE osm_way (id BIGINT, nodes BIGINT[]); CREATE TABLE osm_node (id BIGINT, lon DOUBLE, lat DOUBLE);
            INSERT INTO osm_way VALUES (1, [1, 2, 3, 4, 1]), (2, [10, 11, 12]), (3, [10, 13, 12]);
            INSERT INTO osm_node VALUES (1, 25.0, 60.0), (2, 25.002, 60.0), (3, 25.002, 60.001), (4, 25.0, 60.001),
              (10, 25.1, 60.0), (11, 25.101, 60.0005), (12, 25.102, 60.0), (13, 25.101, 59.9995)").unwrap();
        con.execute_batch(PALAT_SQL).unwrap();
        katkaise_renkaat(&con);
        let ways: Vec<Way> = [1, 2, 3].iter().map(|&id| Way { id, nodes: vec![], tags: Tags::default(), allowed: HashSet::new() }).collect();
        assert_eq!(lue_palat(&con, &ways), vec![
            (0, vec![1, 2]), (0, vec![2, 3, 4]), (0, vec![4, 1]),
            (1, vec![10, 11]), (1, vec![11, 12]), (2, vec![10, 13]), (2, vec![13, 12]),
        ]);
    }
}
