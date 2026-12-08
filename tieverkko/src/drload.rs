//! Digiroad-aineistojen luku lähdetietokannasta digiroad-moduulin tyyppeihin: linkit kuntien
//! rajaavien suorakulmioiden sisältä, leveys, nopeusrajoitus ja merkit C34 ja C35.
use crate::digiroad::{self, LevRow, Link, Links, Match, NopRow, Sign};
use geos::{Geom, Geometry};
use std::collections::HashMap;

pub struct Dr {
    pub links: Links,
    pub lev: HashMap<String, Vec<LevRow>>,
    pub nop: HashMap<String, Vec<NopRow>>,
    pub area: HashMap<String, i64>,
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

impl Dr {
    /// Toteutussuunnitelma vaihe 6: joukko-operaatiot ovat SQL:ää muistikannassa ja tulos tauluissa.
    /// Taulu dr_valittu: linkit, jotka leikkaavat jonkin kunnan rajaavaa suorakulmiota ja 100 m reunusta,
    /// saman LINK_ID:n ensimmäinen leikkaava rivi syötejärjestyksessä (OGC_FID, rowid), sarake ord säilyttää järjestyksen.
    /// Taulut dr_valittu_leveys, dr_valittu_nopeus ja dr_valittu_merkki: lineaariset rivit ja merkit C34 ja C35
    /// valituille linkeille syötejärjestyksessä. Rust lukee tulokset; nopeusrajoitusalueen läpikäynti jää Rustiin.
    pub fn load(con: &duckdb::Connection) -> Dr {
        con.execute_batch("
CREATE OR REPLACE TABLE dr_valittu AS
WITH alue AS (SELECT ST_XMin(e) - 100 minx, ST_YMin(e) - 100 miny, ST_XMax(e) + 100 maxx, ST_YMax(e) + 100 maxy
              FROM (SELECT ST_Transform(ST_Envelope(geom), 'EPSG:4326', 'EPSG:3067', always_xy := true) e FROM kunta)),
r AS (SELECT row_number() OVER (ORDER BY OGC_FID, rowid) ord, LINK_ID::VARCHAR link_id, COALESCE(AJOSUUNTA::BIGINT, 0) ajosuunta,
             COALESCE(LINKKITYYP::BIGINT, 0) linkkityyppi, TIENIMI_SU::VARCHAR tienimi, ST_Force2D(geom) geom FROM dr_linkki)
SELECT * FROM r WHERE EXISTS (SELECT 1 FROM alue a WHERE ST_Intersects(r.geom, ST_MakeEnvelope(a.minx, a.miny, a.maxx, a.maxy)))
QUALIFY row_number() OVER (PARTITION BY link_id ORDER BY ord) = 1 ORDER BY ord;
CREATE OR REPLACE TABLE dr_valittu_leveys AS SELECT LINK_ID::VARCHAR link_id, ALKU_M::DOUBLE alku_m, LOPPU_M::DOUBLE loppu_m, ARVO::BIGINT arvo
  FROM dr_leveys WHERE LINK_ID::VARCHAR IN (SELECT link_id FROM dr_valittu) ORDER BY OGC_FID, rowid;
CREATE OR REPLACE TABLE dr_valittu_nopeus AS SELECT LINK_ID::VARCHAR link_id, ALKU_M::DOUBLE alku_m, LOPPU_M::DOUBLE loppu_m, VAIK_SUUNT::BIGINT vaik_suunt, ARVO::BIGINT arvo
  FROM dr_nopeusrajoitus WHERE LINK_ID::VARCHAR IN (SELECT link_id FROM dr_valittu) ORDER BY OGC_FID, rowid;
CREATE OR REPLACE TABLE dr_valittu_merkki AS SELECT LINK_ID::VARCHAR link_id, TYYPPI::VARCHAR tyyppi, ARVO::VARCHAR arvo, LIIKSUUNTA::BIGINT liiksuunta
  FROM dr_liikennemerkit WHERE TYYPPI IN ('C34', 'C35') AND LINK_ID::VARCHAR IN (SELECT link_id FROM dr_valittu) ORDER BY OGC_FID, rowid;
").unwrap();
        let mut links = Links::default();
        let mut st = con.prepare("SELECT link_id, ajosuunta, linkkityyppi, tienimi, ST_AsWKB(geom) FROM dr_valittu ORDER BY ord").unwrap();
        for x in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, Vec<u8>>(4)?))).unwrap() {
            let (id, ajosuunta, linkkityyppi, tienimi, g) = x.unwrap();
            links.by_id.insert(id.clone(), links.list.len());
            links.list.push(Link { id, coords: coords(&Geometry::new_from_wkb(&g).unwrap()), ajosuunta, linkkityyppi, tienimi });
        }
        let mut lev: HashMap<String, Vec<LevRow>> = HashMap::new();
        let mut st = con.prepare("SELECT link_id, alku_m, loppu_m, arvo FROM dr_valittu_leveys").unwrap();
        for x in st.query_map([], |r| Ok((r.get::<_, String>(0)?, LevRow { alku_m: r.get(1)?, loppu_m: r.get(2)?, arvo: r.get(3)? }))).unwrap() {
            let (id, r) = x.unwrap(); lev.entry(id).or_default().push(r);
        }
        let mut nop: HashMap<String, Vec<NopRow>> = HashMap::new();
        let mut st = con.prepare("SELECT link_id, alku_m, loppu_m, vaik_suunt, arvo FROM dr_valittu_nopeus").unwrap();
        for x in st.query_map([], |r| Ok((r.get::<_, String>(0)?, NopRow { alku_m: r.get(1)?, loppu_m: r.get(2)?, vaik_suunt: r.get(3)?, arvo: r.get(4)? }))).unwrap() {
            let (id, r) = x.unwrap(); nop.entry(id).or_default().push(r);
        }
        let mut st = con.prepare("SELECT link_id, tyyppi, arvo, liiksuunta FROM dr_valittu_merkki").unwrap();
        let signs: Vec<Sign> = st.query_map([], |r| Ok(Sign { link_id: r.get(0)?, tyyppi: r.get(1)?, arvo: r.get(2)?, liiksuunta: r.get(3)? })).unwrap()
            .map(|x| x.unwrap()).collect();
        // Alueen läpikäynti riippuu linkkien käyntijärjestyksestä, joten se jää Rustiin.
        let area = digiroad::speed_areas(&links, &nop, &signs);
        Dr { links, lev, nop, area }
    }
    /// Palojen liitos linkkeihin, toteutussuunnitelma vaihe 6 ja kohta 3.1 "Ehdokkaat ... SQL, tilaliitos".
    /// Rust kirjoittaa palojen keskipisteet tauluun pala_keskipiste (pala on palan järjestysnumero o.pieces-listassa,
    /// vain palat, joiden pituus on yli 0). SQL tekee tilaliitoksen tauluun pala_linkki_ehdokas: linkit, joiden
    /// rajaava suorakulmio leikkaa keskipisteen ympäri TOL_M-suorakulmion, haettuna 100 metrin ruudukon kautta.
    /// Lähimmän ja suuntaeron valinta on geometrinen ja jää Rustiin, digiroad::match_piece.
    pub fn liitokset(&self, con: &duckdb::Connection, o: &crate::osm::Osm) -> Vec<Option<Match>> {
        let xy: Vec<Option<Vec<(f64, f64)>>> = o.pieces.iter().map(|(_, ids)| {
            let c = o.coords(ids);
            if crate::geom::length(&c) > 0.0 { Some(c.chunks(2).map(|p| (p[0], p[1])).collect()) } else { None }
        }).collect();
        con.execute_batch("CREATE OR REPLACE TABLE pala_keskipiste (pala BIGINT, x DOUBLE, y DOUBLE)").unwrap();
        {
            let mut ap = con.appender("pala_keskipiste").unwrap();
            for (i, g) in xy.iter().enumerate() {
                if let Some(g) = g { let m = digiroad::midpoint(g); ap.append_row(duckdb::params![i as i64, m.0, m.1]).unwrap(); }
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
        let mut cands: Vec<Vec<usize>> = vec![vec![]; xy.len()];
        let mut st = con.prepare("SELECT pala, i FROM pala_linkki_ehdokas ORDER BY pala, i").unwrap();
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))).unwrap() {
            let (p, i) = r.unwrap(); cands[p as usize].push(i as usize);
        }
        xy.iter().zip(&o.pieces).zip(cands).map(|((g, (wi, _)), c)| g.as_ref().and_then(|g| digiroad::match_piece(c, &self.links, g, &o.ways[*wi].tags))).collect()
    }
}
