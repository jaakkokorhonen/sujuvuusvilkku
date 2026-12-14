//! Digiroad-aineistojen luku lähdetietokannasta digiroad-moduulin tyyppeihin: linkit kuntien
//! rajaavien suorakulmioiden sisältä, leveys, nopeusrajoitus ja merkit C34 ja C35.
use crate::digiroad::{self, LevRow, Link, Match, NopRow};
use geos::{Geom, Geometry};
use std::collections::HashMap;

pub struct Dr {
    pub lev: HashMap<String, Vec<LevRow>>,
    pub nop: HashMap<String, Vec<NopRow>>,
    pub area: HashMap<String, i64>,
    /// Linkin kadun nimi (TIENIMI_SU, TIENIMI_RU), tyhjä kun puuttuu.
    pub nimet: HashMap<String, (String, String)>,
}

fn coords(g: &Geometry) -> Vec<(f64, f64)> {
    let mut out = vec![];
    let n = g.get_num_geometries().unwrap_or(1);
    if g.geometry_type() == geos::GeometryTypes::LineString {
        let v = crate::geom::from_geos(g);
        return v.chunks(2).map(|p| (p[0], p[1])).collect();
    }
    for i in 0..n {
        let p = g.get_geometry_n(i).unwrap();
        let v = crate::geom::from_geos(&p);
        out.extend(v.chunks(2).map(|p| (p[0], p[1])));
    }
    out
}

/// Lukee taulusta dr_valittu vain ehdon `ehto` täyttävät linkit järjestyksessä ord. Sarake i on linkin
/// järjestysnumero nollasta, sama kuin pala_linkki_ehdokas- ja pala_linkki-taulujen i.
fn lue_linkit(con: &duckdb::Connection, ehto: &str) -> Vec<(usize, Link)> {
    let mut st = con.prepare(&format!("
WITH l AS (SELECT row_number() OVER (ORDER BY ord) - 1 i, * FROM dr_valittu)
SELECT i, link_id, ajosuunta, linkkityyppi, tienimi, ST_AsWKB(geom) FROM l WHERE {ehto} ORDER BY ord")).unwrap();
    st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?, r.get::<_, Option<String>>(4)?, r.get::<_, Vec<u8>>(5)?)))
        .unwrap()
        .map(|x| {
            let (i, id, ajosuunta, linkkityyppi, tienimi, g) = x.unwrap();
            (i as usize, Link { id, coords: coords(&Geometry::new_from_wkb(&g).unwrap()), ajosuunta, linkkityyppi, tienimi })
        })
        .collect()
}

/// Liitoksen varmuusmarginaalit. Koordinaatit ovat ETRS-TM35FIN-metrejä, suuruusluokka 1e6, jolloin f64:n
/// pienin askel on noin 1e-10 m; SQL:n ja Rustin laskujen ero on muutama askel eli luokkaa 1e-9 m.
/// MARG_M on etäisyysmarginaali ja projektiopisteiden tasapelien raja. Suuntaero lasketaan projektiopisteiden
/// välisestä jänteestä: kun jänne on vähintään MIN_JANNE_M, MARG_M:n sisäinen pisteiden ero kääntää suuntaa
/// enintään noin 2e-6 rad eli 1e-4 astetta, joten MARG_DEG = 1e-3 astetta kattaa sen kymmenkertaisesti.
const MARG_M: f64 = 1e-6;
const MARG_DEG: f64 = 1e-3;
const MIN_JANNE_M: f64 = 1.0;

/// Nopeusrajoitusalue, tietomalli.md Nopeusrajoitusalue, SQL:n rekursiivisena CTE:nä tauluun nopeusalue_sql
/// (link_id, arvo, merkki), merkki on lähtömerkin ord taulussa dr_valittu_merkki. Alku C34-merkin linkki, LIIKSUUNTA 4
/// kohti linkin loppua ja muut kohti alkua; eteneminen yhteisen päätepisteen (0,1 m pyöristys printf '%.1f') kautta
/// linkkeihin, joiden nopeusriveillä on merkin arvo; alue ei etene linkille, jolla on C35 tai eri arvon C34
/// (tietomalli.md Nopeusrajoitusalue); lähtölinkkiin ei palata. Taulussa rivi linkin ja arvon parille, jolloin
/// vastakkaisten merkkien linkki kuuluu molempiin alueisiin. Palauttaa linkin arvon, myöhempi merkki voittaa.
pub fn nopeusalue(con: &duckdb::Connection) -> HashMap<String, i64> {
    con.execute_batch("
CREATE OR REPLACE TABLE nopeusalue_sql AS
WITH RECURSIVE
l AS (SELECT link_id, printf('%.1f,%.1f', ST_X(ST_StartPoint(geom)), ST_Y(ST_StartPoint(geom))) a,
             printf('%.1f,%.1f', ST_X(ST_EndPoint(geom)), ST_Y(ST_EndPoint(geom))) b FROM dr_valittu),
v AS (SELECT DISTINCT link_id, arvo FROM dr_valittu_nopeus WHERE arvo IS NOT NULL),
c34 AS (SELECT ord, link_id, TRY_CAST(arvo AS BIGINT) arvo, liiksuunta FROM dr_valittu_merkki
        WHERE tyyppi = 'C34' AND TRY_CAST(arvo AS BIGINT) IS NOT NULL),
c34l AS (SELECT link_id, list(DISTINCT arvo) arvot FROM c34 GROUP BY link_id),
c35 AS (SELECT DISTINCT link_id FROM dr_valittu_merkki WHERE tyyppi = 'C35'),
k(merkki, arvo, alku, link_id, piste) AS (
  SELECT s.ord, s.arvo, s.link_id, s.link_id, CASE WHEN s.liiksuunta = 4 THEN l.b ELSE l.a END FROM c34 s JOIN l USING (link_id)
  UNION
  SELECT k.merkki, k.arvo, k.alku, n.link_id, CASE WHEN n.a = k.piste THEN n.b ELSE n.a END
  FROM k JOIN l n ON n.a = k.piste OR n.b = k.piste
  JOIN v ON v.link_id = n.link_id AND v.arvo = k.arvo
  LEFT JOIN c34l cl ON cl.link_id = n.link_id
  WHERE n.link_id <> k.alku AND n.link_id NOT IN (SELECT link_id FROM c35)
    AND (cl.arvot IS NULL OR (len(cl.arvot) = 1 AND cl.arvot[1] = k.arvo)))
SELECT link_id, arvo, max(merkki) merkki FROM k GROUP BY link_id, arvo ORDER BY link_id, arvo;
").unwrap();
    let mut st = con.prepare("SELECT link_id, arg_max(arvo, {'m': merkki, 'a': arvo}) FROM nopeusalue_sql GROUP BY link_id").unwrap();
    let area: HashMap<String, i64> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|x| x.unwrap()).collect();
    eprintln!("nopeusalue: linkkejä {}", area.len());
    area
}

/// Valitsin --nopeusalueet ETULIITE: taulu nopeusalue_sql tiedostoon ETULIITE-sql.geojson (nimi säilyy, kehitys-verkko.html
/// lukee sen), Digiroad-linkin viiva WGS84:ssä, ominaisuudet arvo, linkki ja lahde (lähtömerkin LINK_ID).
pub fn nopeusalueet_geojson(con: &duckdb::Connection, etuliite: &str) {
    let p = format!("{etuliite}-sql.geojson");
    let _ = std::fs::remove_file(&p);
    let f = p.replace('\'', "''");
    con.execute_batch(&format!("
COPY (SELECT a.arvo, a.link_id linkki, m.link_id lahde, ST_Transform(l.geom, 'EPSG:3067', 'EPSG:4326', always_xy := true) geom
      FROM nopeusalue_sql a JOIN dr_valittu l USING (link_id) LEFT JOIN dr_valittu_merkki m ON m.ord = a.merkki ORDER BY a.link_id)
TO '{f}' WITH (FORMAT GDAL, DRIVER 'GeoJSON');")).unwrap();
    eprintln!("nopeusalueet kirjoitettu {p}");
}

impl Dr {
    /// Toteutussuunnitelma vaihe 6: joukko-operaatiot ovat SQL:ää muistikannassa ja tulos tauluissa.
    /// Taulu dr_valittu: linkit, jotka leikkaavat jonkin kunnan rajaavaa suorakulmiota ja 100 m reunusta,
    /// saman LINK_ID:n ensimmäinen leikkaava rivi syötejärjestyksessä (OGC_FID, rowid), sarake ord säilyttää järjestyksen.
    /// Taulut dr_valittu_leveys, dr_valittu_nopeus ja dr_valittu_merkki: lineaariset rivit ja merkit C34 ja C35
    /// valituille linkeille syötejärjestyksessä. Rust lukee tulokset; nopeusrajoitusalue on SQL:ää, nopeusalue.
    pub fn load(con: &duckdb::Connection) -> Dr {
        con.execute_batch("
CREATE OR REPLACE TABLE dr_valittu AS
WITH alue AS (SELECT ST_XMin(e) - 100 minx, ST_YMin(e) - 100 miny, ST_XMax(e) + 100 maxx, ST_YMax(e) + 100 maxy
              FROM (SELECT ST_Transform(ST_Envelope(geom), 'EPSG:4326', 'EPSG:3067', always_xy := true) e FROM kunta)),
r AS (SELECT row_number() OVER (ORDER BY OGC_FID, rowid) ord, LINK_ID::VARCHAR link_id, COALESCE(AJOSUUNTA::BIGINT, 0) ajosuunta,
             COALESCE(LINKKITYYP::BIGINT, 0) linkkityyppi, TIENIMI_SU::VARCHAR tienimi, TIENIMI_RU::VARCHAR tienimi_ru, ST_Force2D(geom) geom FROM dr_linkki)
SELECT * FROM r WHERE EXISTS (SELECT 1 FROM alue a WHERE ST_Intersects(r.geom, ST_MakeEnvelope(a.minx, a.miny, a.maxx, a.maxy)))
QUALIFY row_number() OVER (PARTITION BY link_id ORDER BY ord) = 1 ORDER BY ord;
CREATE OR REPLACE TABLE dr_valittu_leveys AS SELECT row_number() OVER (ORDER BY OGC_FID, rowid) ord, LINK_ID::VARCHAR link_id, ALKU_M::DOUBLE alku_m, LOPPU_M::DOUBLE loppu_m, ARVO::BIGINT arvo
  FROM dr_leveys WHERE LINK_ID::VARCHAR IN (SELECT link_id FROM dr_valittu) ORDER BY OGC_FID, rowid;
CREATE OR REPLACE TABLE dr_valittu_nopeus AS SELECT row_number() OVER (ORDER BY OGC_FID, rowid) ord, LINK_ID::VARCHAR link_id, ALKU_M::DOUBLE alku_m, LOPPU_M::DOUBLE loppu_m, VAIK_SUUNT::BIGINT vaik_suunt, ARVO::BIGINT arvo
  FROM dr_nopeusrajoitus WHERE LINK_ID::VARCHAR IN (SELECT link_id FROM dr_valittu) ORDER BY OGC_FID, rowid;
CREATE OR REPLACE TABLE dr_valittu_merkki AS SELECT row_number() OVER (ORDER BY OGC_FID, rowid) ord, LINK_ID::VARCHAR link_id, TYYPPI::VARCHAR tyyppi, ARVO::VARCHAR arvo, LIIKSUUNTA::BIGINT liiksuunta
  FROM dr_liikennemerkit WHERE TYYPPI IN ('C34', 'C35') AND LINK_ID::VARCHAR IN (SELECT link_id FROM dr_valittu) ORDER BY OGC_FID, rowid;
").unwrap();
        let mut lev: HashMap<String, Vec<LevRow>> = HashMap::new();
        let mut st = con.prepare("SELECT link_id, alku_m, loppu_m, arvo FROM dr_valittu_leveys ORDER BY ord").unwrap();
        for x in st.query_map([], |r| Ok((r.get::<_, String>(0)?, LevRow { alku_m: r.get(1)?, loppu_m: r.get(2)?, arvo: r.get(3)? }))).unwrap() {
            let (id, r) = x.unwrap(); lev.entry(id).or_default().push(r);
        }
        let mut nop: HashMap<String, Vec<NopRow>> = HashMap::new();
        let mut st = con.prepare("SELECT link_id, alku_m, loppu_m, vaik_suunt, arvo FROM dr_valittu_nopeus ORDER BY ord").unwrap();
        for x in st.query_map([], |r| Ok((r.get::<_, String>(0)?, NopRow { alku_m: r.get(1)?, loppu_m: r.get(2)?, vaik_suunt: r.get(3)?, arvo: r.get(4)? }))).unwrap() {
            let (id, r) = x.unwrap(); nop.entry(id).or_default().push(r);
        }
        let area = nopeusalue(con);
        let mut nimet: HashMap<String, (String, String)> = HashMap::new();
        let mut st = con.prepare("SELECT link_id, coalesce(trim(tienimi), ''), coalesce(trim(tienimi_ru), '') FROM dr_valittu WHERE coalesce(trim(tienimi), '') <> '' OR coalesce(trim(tienimi_ru), '') <> ''").unwrap();
        for x in st.query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get::<_, String>(1)?, r.get::<_, String>(2)?)))).unwrap() {
            let (id, n) = x.unwrap(); nimet.insert(id, n);
        }
        Dr { lev, nop, area, nimet }
    }
    /// Palojen liitos linkkeihin, toteutussuunnitelma vaihe 6 ja kohta 3.1 "Ehdokkaat ... SQL, tilaliitos".
    /// Rust kirjoittaa palojen keskipisteet tauluun pala_keskipiste (pala on palan järjestysnumero o.pieces-listassa,
    /// vain palat, joiden pituus on yli 0). SQL tekee tilaliitoksen tauluun pala_linkki_ehdokas: linkit, joiden
    /// rajaava suorakulmio leikkaa keskipisteen ympäri TOL_M-suorakulmion, haettuna 100 metrin ruudukon kautta.
    /// SQL laskee ehdokkaille match_piece:n ehdot (tyyppi, palvelutien nimi, etäisyys, suuntaero projektiopisteiden
    /// jänteestä) ja kirjoittaa tauluun pala_linkki (pala, varma, i). Pala on varma, kun jokainen ehdot täyttävä
    /// ehdokas on marginaalin verran rajojen sisä- tai ulkopuolella, projektio on yksikäsitteinen ja lähin erottuu
    /// toisesta yli marginaalin. Varmoille Rust laskee Match-kentät vain valitulle linkille; epävarmoille Rust lukee
    /// ehdokkaat ja ajaa digiroad::match_piece:n.
    pub fn liitokset(&self, con: &duckdb::Connection, o: &crate::osm::Osm) -> Vec<Option<Match>> {
        let xy: Vec<Option<Vec<(f64, f64)>>> = o.pieces.iter().map(|(_, ids)| {
            let c = o.coords(ids);
            if crate::geom::length(&c) > 0.0 { Some(c.chunks(2).map(|p| (p[0], p[1])).collect()) } else { None }
        }).collect();
        con.execute_batch("CREATE OR REPLACE TABLE pala_keskipiste (pala BIGINT, x DOUBLE, y DOUBLE, ax DOUBLE, ay DOUBLE, bx DOUBLE, b_y DOUBLE, luokka BIGINT, palvelu BOOLEAN, nimi VARCHAR)").unwrap();
        {
            let mut ap = con.appender("pala_keskipiste").unwrap();
            for (i, g) in xy.iter().enumerate() {
                if let Some(g) = g {
                    let m = digiroad::midpoint(g);
                    let (a, b) = (g[0], *g.last().unwrap());
                    let t = &o.ways[o.pieces[i].0].tags;
                    let h = t.get("highway").map(String::as_str).unwrap_or("");
                    let luokka: i64 = if digiroad::is_vehicle(h) { 1 } else if digiroad::is_nonmotor(h) { 2 } else { 0 };
                    let nimi = t.get("name").map(String::as_str).unwrap_or("");
                    ap.append_row(duckdb::params![i as i64, m.0, m.1, a.0, a.1, b.0, b.1, luokka, h == "service", nimi]).unwrap();
                }
            }
        }
        con.execute_batch(&format!("
CREATE OR REPLACE TABLE pala_linkki_ehdokas AS
WITH l AS (SELECT row_number() OVER (ORDER BY ord) - 1 i, ST_XMin(geom) lminx, ST_YMin(geom) lminy, ST_XMax(geom) lmaxx, ST_YMax(geom) lmaxy FROM dr_valittu),
lx AS (SELECT *, unnest(range(floor(lminx / 100)::BIGINT, floor(lmaxx / 100)::BIGINT + 1)) gx FROM l),
lc AS (SELECT *, unnest(range(floor(lminy / 100)::BIGINT, floor(lmaxy / 100)::BIGINT + 1)) gy FROM lx),
p AS (SELECT pala, x - {t} pminx, y - {t} pminy, x + {t} pmaxx, y + {t} pmaxy FROM pala_keskipiste),
px AS (SELECT *, unnest(range(floor(pminx / 100)::BIGINT, floor(pmaxx / 100)::BIGINT + 1)) gx FROM p),
pc AS (SELECT *, unnest(range(floor(pminy / 100)::BIGINT, floor(pmaxy / 100)::BIGINT + 1)) gy FROM px)
SELECT DISTINCT pc.pala, lc.i FROM pc JOIN lc ON pc.gx = lc.gx AND pc.gy = lc.gy
WHERE NOT (lmaxx < pminx OR lminx > pmaxx OR lmaxy < pminy OR lminy > pmaxy) ORDER BY pc.pala, lc.i;", t = digiroad::TOL_M)).unwrap();
        let lista = |v: &[i64]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ");
        con.execute_batch(&format!("
CREATE OR REPLACE TABLE pala_linkki AS
WITH l AS (SELECT row_number() OVER (ORDER BY ord) - 1 i, linkkityyppi, tienimi, geom FROM dr_valittu),
e AS (SELECT c.pala, c.i, l.geom, p.x, p.y, p.ax, p.ay, p.bx, p.b_y,
             ST_GeometryType(l.geom)::VARCHAR = 'LINESTRING' AND ST_NPoints(l.geom) >= 2 ok_geom
      FROM pala_linkki_ehdokas c JOIN pala_keskipiste p USING (pala) JOIN l USING (i)
      WHERE ((p.luokka = 1 AND l.linkkityyppi IN ({veh})) OR (p.luokka = 2 AND l.linkkityyppi IN ({nm})))
        AND (NOT p.palvelu OR (p.nimi <> '' AND p.nimi = l.tienimi))),
li AS (SELECT DISTINCT i, geom FROM e WHERE ok_geom),
pt AS (SELECT i, k, ST_X(ST_PointN(geom, k::INTEGER)) px, ST_Y(ST_PointN(geom, k::INTEGER)) py
       FROM (SELECT i, geom, unnest(generate_series(1, ST_NPoints(geom))) k FROM li)),
sg AS (SELECT * FROM (SELECT i, k, lag(px) OVER w x0, lag(py) OVER w y0, px x1, py y1 FROM pt WINDOW w AS (PARTITION BY i ORDER BY k)) WHERE x0 IS NOT NULL),
s AS (SELECT *, x1 - x0 dx, y1 - y0 dy, (x1 - x0) * (x1 - x0) + (y1 - y0) * (y1 - y0) len2 FROM sg),
es AS (SELECT e.pala, e.i, s.k,
         CASE WHEN len2 = 0 THEN sqrt((e.x - x0) ^ 2 + (e.y - y0) ^ 2)
              WHEN ((e.x - x0) * dx + (e.y - y0) * dy) / len2 <= 0 THEN sqrt((e.x - x0) ^ 2 + (e.y - y0) ^ 2)
              WHEN ((e.x - x0) * dx + (e.y - y0) * dy) / len2 >= 1 THEN sqrt((e.x - x1) ^ 2 + (e.y - y1) ^ 2)
              ELSE abs(((y0 - e.y) * dx - (x0 - e.x) * dy) / len2) * sqrt(len2) END dm,
         CASE WHEN len2 = 0 THEN 0 ELSE greatest(0, least(1, ((e.ax - x0) * dx + (e.ay - y0) * dy) / len2)) END fa,
         CASE WHEN len2 = 0 THEN 0 ELSE greatest(0, least(1, ((e.bx - x0) * dx + (e.b_y - y0) * dy) / len2)) END fb,
         x0, y0, dx, dy, e.ax, e.ay, e.bx, e.b_y
       FROM e JOIN s USING (i)),
eq AS (SELECT pala, i, k, dm, x0 + fa * dx qax, y0 + fa * dy qay, x0 + fb * dx qbx, y0 + fb * dy qby, ax, ay, bx, b_y FROM es),
eqd AS (SELECT *, sqrt((qax - ax) ^ 2 + (qay - ay) ^ 2) da, sqrt((qbx - bx) ^ 2 + (qby - b_y) ^ 2) db FROM eq),
a1 AS (SELECT pala, i, min(dm) dd, min(da) da0, min(db) db0, arg_min({{'x': qax, 'y': qay}}, {{'d': da, 'x': qax, 'y': qay}}) qa, arg_min({{'x': qbx, 'y': qby}}, {{'d': db, 'x': qbx, 'y': qby}}) qb,
              any_value(ax) ax, any_value(ay) ay, any_value(bx) bx, any_value(b_y) b_y FROM eqd GROUP BY pala, i),
a2 AS (SELECT a1.pala, a1.i, any_value(a1.dd) dd, any_value(a1.qa) qa, any_value(a1.qb) qb,
              any_value(a1.ax) ax, any_value(a1.ay) ay, any_value(a1.bx) bx, any_value(a1.b_y) b_y,
              bool_or((eqd.da <= a1.da0 + {ed} AND (abs(eqd.qax - a1.qa.x) > {ed} OR abs(eqd.qay - a1.qa.y) > {ed}))
                   OR (eqd.db <= a1.db0 + {ed} AND (abs(eqd.qbx - a1.qb.x) > {ed} OR abs(eqd.qby - a1.qb.y) > {ed}))) amb
       FROM a1 JOIN eqd USING (pala, i) GROUP BY a1.pala, a1.i),
b AS (SELECT pala, i, dd, amb, sqrt((qb.x - qa.x) ^ 2 + (qb.y - qa.y) ^ 2) chord,
             degrees(atan2(bx - ax, b_y - ay)) sb, degrees(atan2(qb.x - qa.x, qb.y - qa.y)) lb FROM a2),
u AS (SELECT pala, i, dd, amb, chord, abs(((sb - lb + 180) % 360 + 360) % 360 - 180) diff FROM b),
v AS (SELECT pala, i, dd, NOT amb AND chord >= {jm} ok, least(diff, 180 - diff) und FROM u),
lk AS (SELECT e.pala, e.i, v.dd,
              e.ok_geom AND v.ok AND v.dd <= {tol} - {ed} AND v.und <= {deg} - {ea} hyv,
              v.dd > {tol} + {ed} OR (e.ok_geom AND v.ok AND v.und > {deg} + {ea}) hyl
       FROM e LEFT JOIN v USING (pala, i)),
pk AS (SELECT pala, bool_and(coalesce(hyv OR hyl, false)) kaikki_varmat,
              min(dd) FILTER (hyv) d1, arg_min(i, [dd, i]) FILTER (hyv) i1, count(*) FILTER (hyv) n
       FROM lk GROUP BY pala),
pk2 AS (SELECT pk.pala, any_value(pk.kaikki_varmat) kaikki_varmat, any_value(pk.i1) i1, any_value(pk.n) n,
               min(lk.dd) FILTER (lk.hyv AND lk.i <> pk.i1) d2, any_value(pk.d1) d1
        FROM pk LEFT JOIN lk USING (pala) GROUP BY pk.pala)
SELECT p.pala, coalesce(pk2.kaikki_varmat AND (pk2.n <= 1 OR pk2.d2 - pk2.d1 > {ed}), true) varma, pk2.i1 i
FROM pala_keskipiste p LEFT JOIN pk2 USING (pala) ORDER BY p.pala;",
            veh = lista(&digiroad::VEH_TYPES), nm = lista(&digiroad::NONMOTOR_TYPES), tol = digiroad::TOL_M, deg = digiroad::BEARING_DEG,
            ed = MARG_M, ea = MARG_DEG, jm = MIN_JANNE_M)).unwrap();
        // Muistiin luetaan vain varmojen palojen valitut linkit ja epävarmojen palojen ehdokkaat.
        let tarve: HashMap<usize, Link> = lue_linkit(con, "i IN (SELECT i FROM pala_linkki WHERE varma AND i IS NOT NULL
  UNION SELECT c.i FROM pala_linkki_ehdokas c JOIN pala_linkki p USING (pala) WHERE NOT p.varma)").into_iter().collect();
        let mut res: Vec<Option<Match>> = vec![None; xy.len()];
        let mut epavarma = vec![false; xy.len()];
        let mut st = con.prepare("SELECT pala, varma, i FROM pala_linkki ORDER BY pala").unwrap();
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, bool>(1)?, r.get::<_, Option<i64>>(2)?))).unwrap() {
            let (p, varma, i) = r.unwrap();
            let p = p as usize;
            if !varma { epavarma[p] = true; continue; }
            if let Some(i) = i {
                let g = xy[p].as_ref().unwrap();
                // Kentät dist, m ja agree lasketaan valitulle linkille samalla Rust-logiikalla.
                res[p] = Some(digiroad::match_piece(std::iter::once(&tarve[&(i as usize)]), g, &o.ways[o.pieces[p].0].tags)
                    .expect("SQL:n varma liitos täyttää ehdot myös Rustissa"));
            }
        }
        let mut cands: Vec<Vec<usize>> = vec![vec![]; xy.len()];
        let mut st = con.prepare("SELECT c.pala, c.i FROM pala_linkki_ehdokas c JOIN pala_linkki p USING (pala) WHERE NOT p.varma ORDER BY c.pala, c.i").unwrap();
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))).unwrap() {
            let (p, i) = r.unwrap(); cands[p as usize].push(i as usize);
        }
        for (p, c) in cands.into_iter().enumerate() {
            if epavarma[p] {
                res[p] = digiroad::match_piece(c.iter().map(|i| &tarve[i]), xy[p].as_ref().unwrap(), &o.ways[o.pieces[p].0].tags);
            }
        }
        // Digiroadin nopeusarvot liitoskohdassa molempiin suuntiin; node_areas antaa alueen solmuille vain niistä.
        for m in res.iter_mut().flatten() {
            let rows = self.nop.get(&m.link_id).map(|v| v.as_slice()).unwrap_or(&[]);
            m.arvot = digiroad::at(rows, m.m).into_iter().filter_map(|r| r.arvo).collect();
        }
        let ne = epavarma.iter().filter(|&&e| e).count();
        let n = xy.iter().filter(|g| g.is_some()).count();
        eprintln!("liitos: SQL valitsi varmasti {} palaa, Rust luki {ne} epävarmaa, palat {n}, linkkejä muistissa {}", n - ne, tarve.len());
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Linkit x-akselilla, nopeusrivi 30 jokaiselle, merkit (link_id, tyyppi) arvolla 30 ja LIIKSUUNTA 4.
    fn kanta(linkit: &[(&str, f64, f64)], merkit: &[(&str, &str)]) -> duckdb::Connection {
        let con = duckdb::Connection::open_in_memory().unwrap();
        con.execute_batch("INSTALL spatial; LOAD spatial;
CREATE TABLE dr_valittu (link_id VARCHAR, geom GEOMETRY);
CREATE TABLE dr_valittu_nopeus (link_id VARCHAR, arvo BIGINT);
CREATE TABLE dr_valittu_merkki (ord BIGINT, link_id VARCHAR, tyyppi VARCHAR, arvo VARCHAR, liiksuunta BIGINT);").unwrap();
        for (id, a, b) in linkit {
            con.execute(&format!("INSERT INTO dr_valittu VALUES (?, ST_GeomFromText('LINESTRING({a} 0, {b} 0)'))"), [id]).unwrap();
            con.execute("INSERT INTO dr_valittu_nopeus VALUES (?, 30)", [id]).unwrap();
        }
        for (i, (id, t)) in merkit.iter().enumerate() {
            con.execute("INSERT INTO dr_valittu_merkki VALUES (?, ?, ?, '30', 4)", duckdb::params![i as i64 + 1, id, t]).unwrap();
        }
        con
    }

    #[test]
    fn alue_etenee_merkin_takana_ja_pysahtyy_c35() {
        let con = kanta(&[("a", 0.0, 100.0), ("b", 100.0, 200.0), ("c", 200.0, 300.0), ("d", 300.0, 400.0), ("z", -100.0, 0.0)],
                        &[("a", "C34"), ("c", "C35")]);
        let a = nopeusalue(&con);
        let mut k: Vec<_> = a.keys().cloned().collect();
        k.sort();
        // Alue ei etene C35-linkille c, tietomalli.md Nopeusrajoitusalue; z on merkin edessä.
        assert_eq!(k, vec!["a", "b"]);
    }

    #[test]
    fn alueen_lahde_on_myohempi_merkki() {
        let con = kanta(&[("a", 0.0, 100.0), ("b", 100.0, 200.0)], &[("a", "C34"), ("b", "C34")]);
        assert_eq!(nopeusalue(&con)["b"], 30);
        let m: Vec<(String, i64)> = con.prepare("SELECT link_id, merkki FROM nopeusalue_sql ORDER BY link_id").unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|x| x.unwrap()).collect();
        assert_eq!(m, vec![("a".into(), 1), ("b".into(), 2)]);
    }
}
