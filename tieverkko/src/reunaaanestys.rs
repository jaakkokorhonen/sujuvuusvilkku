//! Tien reunan äänestyskoe, käyttäjä 13.12.2026: "kokeillaan minkälainen äänestystulos tien reunoista saadaan kun
//! yhdistetään ne kaikki rustilla ja duckdb:llä". Äänestäjät käyttäjän valinnan mukaan: väreistä saatu asfalttialueen
//! leveys (rasteri-laser-pintaluokat), reunakivi korkeudesta (rasteri-laser-kaltevuus), Helsingin ajorata-alue, Digiroadin
//! leveys ja OSM width. Reuna on konfidenssilla painotettu mediaani, ja konfidenssi mitataan datasta (käyttäjä 13.12.2026).
//!
//! Konfidenssi tien ja puolen mukaan: kattavuus / (1 + MAD), jossa kattavuus on lähteen äänten osuus tien poikkileikkauksista
//! ja MAD on mediaani lähteen äänen poikkeamasta muiden lähteiden mediaaniin samassa poikkileikkauksessa.
//!
//! Oletukset ilman lähdettä, kirjattu huoliksi: poikkileikkausväli VALI_M, säde SADE_M ja reunakiven kaltevuusraja, joka on
//! koko rasterin kaltevuuden 98 %:n persentiili.
//!
//! Komento: tieverkko reunaaanestys KERROKSET RASTERIT ETULIITE ULOS.geojson. ULOS on ulkoreuna, ULOS-tiet.geojson tiekohtaiset viivat. KERROKSET sisältää EPSG:3067-tiedostot
//! viiva-osm-tie.geojson, polygoni-hki-ajorata-alue.geojson ja viiva-digiroad-leveys.geojson. RASTERIT sisältää
//! ETULIITE-luokat.bin/.hdr (uint8) ja ETULIITE-korkeus.bin/.hdr (float32, nodata -9999), samassa 0,25 m:n hilassa.

use std::path::Path;

const VALI_M: f64 = 2.0;
const SADE_M: f64 = 30.0;

struct Rasteri<T> { w: usize, h: usize, x0: f64, y0: f64, p: f64, d: Vec<T> }

fn otsake(p: &Path) -> (usize, usize, f64, f64, f64) {
    let s = std::fs::read_to_string(p).unwrap();
    let luku = |k: &str| s.lines().find(|l| l.trim_start().starts_with(k)).and_then(|l| l.split('=').nth(1)).unwrap().trim().parse::<usize>().unwrap();
    let mi: Vec<f64> = s[s.find("map info").unwrap()..].split('{').nth(1).unwrap().split('}').next().unwrap()
        .split(',').skip(3).take(3).map(|x| x.trim().parse().unwrap()).collect();
    (luku("samples"), luku("lines"), mi[0], mi[1], mi[2])
}

impl<T: Copy> Rasteri<T> {
    fn kohta(&self, x: f64, y: f64) -> Option<(usize, usize)> {
        let c = ((x - self.x0) / self.p).floor(); let r = ((self.y0 - y) / self.p).floor();
        if c < 0.0 || r < 0.0 || c as usize >= self.w || r as usize >= self.h { None } else { Some((r as usize, c as usize)) }
    }
    fn arvo(&self, x: f64, y: f64) -> Option<T> { self.kohta(x, y).map(|(r, c)| self.d[r * self.w + c]) }
}

fn lue_u8(bin: &Path, hdr: &Path) -> Rasteri<u8> {
    let (w, h, x0, y0, p) = otsake(hdr);
    Rasteri { w, h, x0, y0, p, d: std::fs::read(bin).unwrap() }
}

fn lue_f32(bin: &Path, hdr: &Path) -> Rasteri<f32> {
    let (w, h, x0, y0, p) = otsake(hdr);
    let b = std::fs::read(bin).unwrap();
    Rasteri { w, h, x0, y0, p, d: b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect() }
}

/// Kaltevuus (m/m) keskeisdifferenssillä; None, kun jokin naapuri puuttuu.
fn kaltevuus(z: &Rasteri<f32>, r: usize, c: usize) -> Option<f32> {
    if r == 0 || c == 0 || r + 1 >= z.h || c + 1 >= z.w { return None; }
    let g = |rr: usize, cc: usize| { let v = z.d[rr * z.w + cc]; if v <= -9998.0 { None } else { Some(v) } };
    let (a, b, cc_, d) = (g(r, c - 1)?, g(r, c + 1)?, g(r - 1, c)?, g(r + 1, c)?);
    let p = z.p as f32;
    Some((((b - a) / (2.0 * p)).powi(2) + ((d - cc_) / (2.0 * p)).powi(2)).sqrt())
}

/// Koko rasterin kaltevuuden 98 %:n persentiili joka 4. rivistä ja sarakkeesta, kuten kuvissa.
fn kaltevuus98(z: &Rasteri<f32>) -> f32 {
    let mut v: Vec<f32> = vec![];
    for r in (1..z.h.saturating_sub(1)).step_by(4) { for c in (1..z.w.saturating_sub(1)).step_by(4) { if let Some(s) = kaltevuus(z, r, c) { v.push(s); } } }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v.get(v.len() * 98 / 100).copied().unwrap_or(f32::INFINITY)
}

/// Asfaltin raja: matka keskeltä ensimmäiseen ei-asfalttipikseliin, kun se on luokkaa 0 (muu) tai 2 (sora tai hiekka).
fn asfaltti(l: &Rasteri<u8>, x: f64, y: f64, nx: f64, ny: f64) -> Option<f64> {
    if l.arvo(x, y)? != 1 { return None; }
    let askel = l.p / 2.0; let mut s = 0.0;
    while s < SADE_M {
        s += askel;
        match l.arvo(x + nx * s, y + ny * s)? { 1 => continue, 0 | 2 => return Some(s), _ => return None }
    }
    None
}

/// Reunakivi: matka keskeltä ensimmäiseen kohtaan, jossa kaltevuus on vähintään raja.
fn reunakivi(z: &Rasteri<f32>, raja: f32, x: f64, y: f64, nx: f64, ny: f64) -> Option<f64> {
    let askel = z.p / 2.0; let mut s = askel;
    while s < SADE_M {
        if let Some((r, c)) = z.kohta(x + nx * s, y + ny * s) { if kaltevuus(z, r, c).is_some_and(|k| k >= raja) { return Some(s); } }
        s += askel;
    }
    None
}

/// Poikkileikkaukset viivan c pisteistä VALI_M:n välein: (järjestys, x, y, oikea normaali nx, ny).
fn poikkileikkaukset(c: &[(f64, f64)]) -> Vec<(usize, f64, f64, f64, f64)> {
    let mut out = vec![]; let mut seur = 0.0; let mut kuljettu = 0.0;
    for w in c.windows(2) {
        let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1); let l = (dx * dx + dy * dy).sqrt();
        if l <= 0.0 { continue; }
        while seur <= kuljettu + l {
            let t = (seur - kuljettu) / l;
            out.push((out.len(), w[0].0 + dx * t, w[0].1 + dy * t, dy / l, -dx / l));
            seur += VALI_M;
        }
        kuljettu += l;
    }
    out
}

pub fn reunaaanestys(kerrokset: &Path, rasterit: &Path, etu: &str, ulos: &Path) {
    let t0 = std::time::Instant::now();
    let log = |m: &str| eprintln!("[{:7.1}s] {m}", t0.elapsed().as_secs_f64());
    let l = lue_u8(&rasterit.join(format!("{etu}-luokat.bin")), &rasterit.join(format!("{etu}-luokat.hdr")));
    let z = lue_f32(&rasterit.join(format!("{etu}-korkeus.bin")), &rasterit.join(format!("{etu}-korkeus.hdr")));
    let raja = kaltevuus98(&z);
    log(&format!("rasterit luettu, reunakiven kaltevuusraja {raja:.3} m/m"));
    let con = duckdb::Connection::open_in_memory().unwrap();
    con.execute_batch("LOAD spatial").unwrap();
    let q = |n: &str| format!("'{}'", kerrokset.join(n).to_string_lossy().replace('\'', "''"));
    let ajoneuvo: Vec<String> = crate::digiroad::VEHICLE.iter().filter(|h| **h != "service").map(|h| format!("'{h}'")).collect();
    con.execute_batch(&format!("
CREATE TABLE tie AS SELECT row_number() OVER () tie, osm_id, highway,
  TRY_CAST(regexp_extract(other_tags, '\"width\"=>\"([0-9.]+)\"', 1) AS DOUBLE) width, geom
FROM ST_Read({}) WHERE highway IN ({});
CREATE TABLE hki AS SELECT ST_Union_Agg(ST_MakeValid(geom)) g FROM ST_Read({});
CREATE TABLE hki_raja AS SELECT ST_Boundary(g) b, g FROM hki;
CREATE TABLE dr AS SELECT ARVO arvo, geom FROM ST_Read({}) WHERE ARVO IS NOT NULL;
CREATE TABLE poikki (pid BIGINT, tie BIGINT, i BIGINT, puoli VARCHAR, x DOUBLE, y DOUBLE, nx DOUBLE, ny DOUBLE);
CREATE TABLE aani (pid BIGINT, lahde VARCHAR, d DOUBLE);",
        q("viiva-osm-tie.geojson"), ajoneuvo.join(","), q("polygoni-hki-ajorata-alue.geojson"), q("viiva-digiroad-leveys.geojson"))).unwrap();
    // Poikkileikkaukset ja laseräänet Rustissa.
    let mut st = con.prepare("SELECT tie, width, ST_AsGeoJSON(geom) FROM tie ORDER BY tie").unwrap();
    let tiet: Vec<(i64, Option<f64>, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(|x| x.unwrap()).collect();
    let mut pid = 0i64;
    {
        let mut ap = con.appender("poikki").unwrap();
        let mut aa = con.appender("aani").unwrap();
        for (tie, width, gj) in &tiet {
            let g: serde_json::Value = serde_json::from_str(gj).unwrap();
            let c: Vec<(f64, f64)> = g["coordinates"].as_array().unwrap().iter().map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())).collect();
            for (i, x, y, nx, ny) in poikkileikkaukset(&c) {
                for (puoli, sx) in [("oikea", 1.0), ("vasen", -1.0)] {
                    let (ux, uy) = (nx * sx, ny * sx);
                    ap.append_row(duckdb::params![pid, tie, i as i64, puoli, x, y, ux, uy]).unwrap();
                    if let Some(d) = asfaltti(&l, x, y, ux, uy) { aa.append_row(duckdb::params![pid, "laser_asfaltti", d]).unwrap(); }
                    if let Some(d) = reunakivi(&z, raja, x, y, ux, uy) { aa.append_row(duckdb::params![pid, "laser_reunakivi", d]).unwrap(); }
                    if let Some(w) = width { aa.append_row(duckdb::params![pid, "osm_width", w / 2.0]).unwrap(); }
                    pid += 1;
                }
            }
        }
    }
    drop(l); drop(z);
    log(&format!("teitä {}, poikkileikkauksia {pid}", tiet.len()));
    // Helsingin ajorata-alue: lähin ajorata-alueen raja säteellä, kun piste on alueen sisällä.
    con.execute_batch(&format!("
INSERT INTO aani SELECT p.pid, 'hki_ajorata', ST_Distance(ST_Point(p.x, p.y), ST_Intersection(ST_MakeLine(ST_Point(p.x, p.y), ST_Point(p.x + p.nx * {SADE_M}, p.y + p.ny * {SADE_M})), h.b))
FROM poikki p, hki_raja h
WHERE ST_Contains(h.g, ST_Point(p.x, p.y)) AND ST_Intersects(ST_MakeLine(ST_Point(p.x, p.y), ST_Point(p.x + p.nx * {SADE_M}, p.y + p.ny * {SADE_M})), h.b);")).unwrap();
    log("Helsingin äänet");
    // Digiroad: lähimmän leveysviivan ARVO (cm) puolikkaana, lähin enintään säteen päässä.
    con.execute_batch(&format!("
INSERT INTO aani SELECT pid, 'digiroad', arg_min(arvo, e) / 200.0 FROM (
  SELECT p.pid, d.arvo, ST_Distance(ST_Point(p.x, p.y), d.geom) e FROM poikki p JOIN dr d ON ST_DWithin(ST_Point(p.x, p.y), d.geom, {SADE_M})) GROUP BY pid;")).unwrap();
    log("Digiroadin äänet");
    // Konfidenssi ja painotettu mediaani.
    con.execute_batch("
CREATE TABLE a AS SELECT a.*, p.tie, p.puoli FROM aani a JOIN poikki p USING (pid) WHERE a.d IS NOT NULL;
CREATE TABLE muut AS SELECT x.pid, x.lahde, abs(x.d - median(y.d)) poik FROM a x JOIN a y ON y.pid = x.pid AND y.lahde <> x.lahde GROUP BY x.pid, x.lahde, x.d;
CREATE TABLE luotto AS
WITH n AS (SELECT tie, puoli, count(*) n FROM poikki GROUP BY ALL),
     k AS (SELECT tie, puoli, lahde, count(*) k FROM a GROUP BY ALL),
     m AS (SELECT a.tie, a.puoli, a.lahde, median(muut.poik) mad FROM a JOIN muut USING (pid, lahde) GROUP BY ALL)
SELECT k.tie, k.puoli, k.lahde, k.k / n.n kattavuus, m.mad, (k.k / n.n) / (1 + coalesce(m.mad, 0)) c
FROM k JOIN n USING (tie, puoli) LEFT JOIN m USING (tie, puoli, lahde);
CREATE TABLE reuna AS
WITH w AS (SELECT a.pid, a.d, l.c, sum(l.c) OVER (PARTITION BY a.pid ORDER BY a.d, a.lahde) kum, sum(l.c) OVER (PARTITION BY a.pid) yht, count(*) OVER (PARTITION BY a.pid) aania
           FROM a JOIN luotto l USING (tie, puoli, lahde) WHERE l.c > 0)
SELECT p.pid, p.tie, p.i, p.puoli, min(w.d) FILTER (WHERE w.kum >= w.yht / 2) d, any_value(w.aania) aania,
  p.x + p.nx * min(w.d) FILTER (WHERE w.kum >= w.yht / 2) rx, p.y + p.ny * min(w.d) FILTER (WHERE w.kum >= w.yht / 2) ry
FROM w JOIN poikki p USING (pid) GROUP BY p.pid, p.tie, p.i, p.puoli, p.x, p.y, p.nx, p.ny;").unwrap();
    let mut st = con.prepare("SELECT lahde, count(*), round(avg(c), 3), round(median(mad), 2) FROM luotto GROUP BY lahde ORDER BY lahde").unwrap();
    for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, Option<f64>>(2)?, r.get::<_, Option<f64>>(3)?))).unwrap() {
        let (lahde, n, c, mad) = r.unwrap();
        log(&format!("konfidenssi {lahde}: tie-puolia {n}, keskimäärin {c:?}, MAD-mediaani {mad:?} m"));
    }
    // Ulkoreuna, käyttäjä 13.12.2026: "no siihen varmaan saa jonkun algoritmin että ulkoreuna on reunimmainen ulkona eikä muualla".
    // Tien peräkkäisistä poikkileikkauksista, joissa molemmat puolet on äänestetty, tehdään nelikulmio. Nelikulmiot yhdistetään,
    // ja reuna on yhdistetyn alueen raja. Risteyksessä toisen tien reuna jää toisen tien alueen sisään eikä ole rajalla.
    con.execute_batch("
CREATE TABLE ulkoreuna AS
WITH r AS (SELECT tie, i, max(rx) FILTER (WHERE puoli = 'oikea') ox, max(ry) FILTER (WHERE puoli = 'oikea') oy,
                  max(rx) FILTER (WHERE puoli = 'vasen') vx, max(ry) FILTER (WHERE puoli = 'vasen') vy
           FROM reuna WHERE d IS NOT NULL GROUP BY tie, i HAVING count(*) = 2),
q AS (SELECT *, lead(i) OVER w i2, lead(ox) OVER w ox2, lead(oy) OVER w oy2, lead(vx) OVER w vx2, lead(vy) OVER w vy2 FROM r WINDOW w AS (PARTITION BY tie ORDER BY i)),
p AS (SELECT ST_MakeValid(ST_MakePolygon(ST_MakeLine([ST_Point(ox, oy), ST_Point(ox2, oy2), ST_Point(vx2, vy2), ST_Point(vx, vy), ST_Point(ox, oy)]))) g
      FROM q WHERE i2 = i + 1)
SELECT unnest(ST_Dump(ST_LineMerge(ST_Boundary(ST_Union_Agg(g))))).geom g FROM p;").unwrap();
    {
        let mut st = con.prepare("SELECT ST_AsGeoJSON(g) FROM ulkoreuna WHERE ST_GeometryType(g) = 'LINESTRING'").unwrap();
        let viivat: Vec<String> = st.query_map([], |r| r.get::<_, String>(0)).unwrap().map(|x| x.unwrap()).collect();
        use std::io::Write;
        let mut f = std::io::BufWriter::new(std::fs::File::create(ulos).unwrap());
        write!(f, "{{\"type\":\"FeatureCollection\",\"crs\":{{\"type\":\"name\",\"properties\":{{\"name\":\"EPSG:3067\"}}}},\"features\":[").unwrap();
        for (n, g) in viivat.iter().enumerate() {
            if n > 0 { write!(f, ",").unwrap(); }
            write!(f, "\n{{\"type\":\"Feature\",\"properties\":{{}},\"geometry\":{g}}}").unwrap();
        }
        writeln!(f, "\n]}}").unwrap();
        log(&format!("ulkoreunan viivoja {}", viivat.len()));
    }
    let ulos_tiet = ulos.with_file_name(format!("{}-tiet.geojson", ulos.file_stem().unwrap().to_string_lossy()));
    let ulos = ulos_tiet.as_path();
    // Tiekohtaiset reunaviivat: peräkkäiset poikkileikkaukset samalla tiellä ja puolella, katko puuttuvan kohdalla.
    let mut st = con.prepare("SELECT tie, puoli, i, rx, ry, aania FROM reuna WHERE d IS NOT NULL ORDER BY tie, puoli, i").unwrap();
    let rivit: Vec<(i64, String, i64, f64, f64, i64)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))).unwrap().map(|x| x.unwrap()).collect();
    let mut viivat: Vec<(i64, String, Vec<(f64, f64)>, i64)> = vec![];
    let mut edell: Option<(i64, String, i64)> = None;
    for (tie, puoli, i, x, y, n) in rivit {
        let jatkuu = edell.as_ref().is_some_and(|(t, p, ii)| *t == tie && *p == puoli && *ii + 1 == i);
        if !jatkuu { viivat.push((tie, puoli.clone(), vec![], 0)); }
        let v = viivat.last_mut().unwrap(); v.2.push((x, y)); v.3 = v.3.max(n);
        edell = Some((tie, puoli, i));
    }
    use std::io::Write;
    let mut f = std::io::BufWriter::new(std::fs::File::create(ulos).unwrap());
    write!(f, "{{\"type\":\"FeatureCollection\",\"crs\":{{\"type\":\"name\",\"properties\":{{\"name\":\"EPSG:3067\"}}}},\"features\":[").unwrap();
    let mut n = 0;
    for (tie, puoli, c, aania) in viivat.iter().filter(|v| v.2.len() >= 2) {
        let k: Vec<String> = c.iter().map(|p| format!("[{:.2},{:.2}]", p.0, p.1)).collect();
        if n > 0 { write!(f, ",").unwrap(); }
        write!(f, "\n{{\"type\":\"Feature\",\"properties\":{{\"tie\":{tie},\"puoli\":\"{puoli}\",\"aania_enintaan\":{aania}}},\"geometry\":{{\"type\":\"LineString\",\"coordinates\":[{}]}}}}", k.join(",")).unwrap();
        n += 1;
    }
    writeln!(f, "\n]}}").unwrap();
    log(&format!("äänestetyn reunan viivoja {n}"));
}

#[cfg(test)]
mod testit {
    use super::*;

    #[test]
    fn poikkileikkaus_oikea_normaali_on_kulkusuunnan_oikealla() {
        let p = poikkileikkaukset(&[(0.0, 0.0), (10.0, 0.0)]);
        assert_eq!(p.len(), 6);
        assert!((p[0].3 - 0.0).abs() < 1e-12 && (p[0].4 + 1.0).abs() < 1e-12, "itään kulkiessa oikea on etelä");
    }

    #[test]
    fn asfaltin_raja_vain_naekyvaan_luokkaan() {
        // 1 x 8 rivi, 1 m pikselit: asfalttia 0..4, sitten muu (0) tai varjo (3).
        let mk = |loppu: u8| Rasteri { w: 8, h: 1, x0: 0.0, y0: 1.0, p: 1.0, d: vec![1, 1, 1, 1, loppu, loppu, loppu, loppu] };
        assert!((asfaltti(&mk(0), 0.5, 0.5, 1.0, 0.0).unwrap() - 3.5).abs() < 1e-9);
        assert_eq!(asfaltti(&mk(3), 0.5, 0.5, 1.0, 0.0), None);
    }
}
