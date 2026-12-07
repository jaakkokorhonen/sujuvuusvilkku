//! Digiroad-aineistojen luku lähdetietokannasta digiroad-moduulin tyyppeihin: linkit kuntien
//! rajaavien suorakulmioiden sisältä, leveys, nopeusrajoitus ja merkit C34 ja C35.
use crate::digiroad::{self, Bbox, LevRow, Link, Links, LinkIndex, Match, NopRow, Sign};
use geos::{Geom, Geometry};
use std::collections::HashMap;

pub struct Dr {
    pub links: Links,
    pub index: LinkIndex,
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
    pub fn load(con: &duckdb::Connection) -> Dr {
        let mut st = con.prepare("SELECT ST_XMin(e), ST_YMin(e), ST_XMax(e), ST_YMax(e) FROM (SELECT ST_Transform(ST_Envelope(geom), 'EPSG:4326', 'EPSG:3067', always_xy := true) e FROM kunta)").unwrap();
        let areas: Vec<Bbox> = st.query_map([], |r| Ok(Bbox { minx: r.get(0)?, miny: r.get(1)?, maxx: r.get(2)?, maxy: r.get(3)? })).unwrap()
            .map(|b| digiroad::area_box(b.unwrap())).collect();
        let mut st = con.prepare("SELECT LINK_ID::VARCHAR, AJOSUUNTA::BIGINT, LINKKITYYP::BIGINT, TIENIMI_SU::VARCHAR, ST_AsWKB(ST_Force2D(geom)) FROM dr_linkki ORDER BY OGC_FID, rowid").unwrap();
        let raw: Vec<Link> = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?, r.get::<_, Option<i64>>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, Vec<u8>>(4)?))).unwrap()
            .map(|x| { let (id, aj, ty, nm, g) = x.unwrap(); Link { id, coords: coords(&Geometry::new_from_wkb(&g).unwrap()), ajosuunta: aj.unwrap_or(0), linkkityyppi: ty.unwrap_or(0), tienimi: nm } }).collect();
        let links = digiroad::select_links(raw, &areas);
        let mut st = con.prepare("SELECT LINK_ID::VARCHAR, ALKU_M::DOUBLE, LOPPU_M::DOUBLE, ARVO::BIGINT FROM dr_leveys ORDER BY OGC_FID, rowid").unwrap();
        let lev = digiroad::linear(st.query_map([], |r| Ok((r.get::<_, String>(0)?, LevRow { alku_m: r.get(1)?, loppu_m: r.get(2)?, arvo: r.get(3)? }))).unwrap().map(|x| x.unwrap()), &links);
        let mut st = con.prepare("SELECT LINK_ID::VARCHAR, ALKU_M::DOUBLE, LOPPU_M::DOUBLE, VAIK_SUUNT::BIGINT, ARVO::BIGINT FROM dr_nopeusrajoitus ORDER BY OGC_FID, rowid").unwrap();
        let nop = digiroad::linear(st.query_map([], |r| Ok((r.get::<_, String>(0)?, NopRow { alku_m: r.get(1)?, loppu_m: r.get(2)?, vaik_suunt: r.get(3)?, arvo: r.get(4)? }))).unwrap().map(|x| x.unwrap()), &links);
        let mut st = con.prepare("SELECT LINK_ID::VARCHAR, TYYPPI::VARCHAR, ARVO::VARCHAR, LIIKSUUNTA::BIGINT FROM dr_liikennemerkit WHERE TYYPPI IN ('C34', 'C35') ORDER BY OGC_FID, rowid").unwrap();
        let signs: Vec<Sign> = st.query_map([], |r| Ok(Sign { link_id: r.get(0)?, tyyppi: r.get(1)?, arvo: r.get(2)?, liiksuunta: r.get(3)? })).unwrap()
            .map(|x| x.unwrap()).filter(|s| links.contains(&s.link_id)).collect();
        let area = digiroad::speed_areas(&links, &nop, &signs);
        let index = LinkIndex::new(&links);
        Dr { links, index, lev, nop, area }
    }
    pub fn match_piece(&self, c: &[f64], t: &crate::osm::Tags) -> Option<Match> {
        let xy: Vec<(f64, f64)> = c.chunks(2).map(|p| (p[0], p[1])).collect();
        digiroad::match_piece(&self.index, &self.links, &xy, t)
    }
}
