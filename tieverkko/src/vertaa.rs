//! Alikomento vertaa: kahden rakennuksen aluetiedostot ALUE.db toisiinsa. Korvaa skriptit scripts/vertaa-alueet.py ja piirra-erot.py.
//! Erot haetaan DuckDB:n sqlite-laajennuksella alku- ja loppusolmun parin mukaan. Tulos on taulukko, ei karttaa.
//! Ajo: tieverkko vertaa VANHA_KANSIO UUSI_KANSIO [TULOS.csv]
//! Tulostaa yhteenvedon, vain vanhassa ja vain uudessa olevien segmenttien määrät, kulkutapojen segmenttimäärät ja kymmenen suurinta eroa.
//! CSV:ssä on rivi alueittain: alue, vanha, uusi, solmuparit vain vanhassa ja vain uudessa,
//! segmentit kulkutavoittain car, bicycle, walk vanhassa ja uudessa sekä vain vanhassa ja vain uudessa olevien parien segmentit.
//! Solmupari on start_node end_node; sama pari voi esiintyä usean alueen tiedostossa.
use std::collections::{BTreeSet, HashSet};
use std::path::Path;

const MODES: [&str; 3] = ["car", "bicycle", "walk"];

fn dbs(d: &str) -> BTreeSet<String> {
    std::fs::read_dir(d).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.ends_with(".db")).map(|n| n[..n.len() - 3].to_string()).collect()
}

/// Alueen luvut DuckDB:n sqlite-laajennuksella: segmentit vanhassa ja uudessa, solmuparit vain vanhassa ja vain
/// uudessa, segmentit kulkutavoittain ja vain vanhassa ja vain uudessa olevien parien segmentit.
fn luvut(con: &duckdb::Connection, o: &Path, n: &Path) -> [i64; 12] {
    let q = |t: &str, x: &str| format!("(SELECT count(*) FROM {t} WHERE list_contains(string_split(tags, ','), '{x}'))");
    let sql = format!("WITH o AS (SELECT start_node s, end_node e, tags FROM sqlite_scan(?, 'segment')),
      n AS (SELECT start_node s, end_node e, tags FROM sqlite_scan(?, 'segment')),
      vo AS (SELECT s, e FROM o EXCEPT SELECT s, e FROM n), vn AS (SELECT s, e FROM n EXCEPT SELECT s, e FROM o)
      SELECT (SELECT count(*) FROM o), (SELECT count(*) FROM n), (SELECT count(*) FROM vo), (SELECT count(*) FROM vn), {}, {},
        (SELECT count(*) FROM o SEMI JOIN vo USING (s, e)), (SELECT count(*) FROM n SEMI JOIN vn USING (s, e))",
        MODES.map(|x| q("o", x)).join(", "), MODES.map(|x| q("n", x)).join(", "));
    let (o, n) = (o.to_string_lossy().to_string(), n.to_string_lossy().to_string());
    con.query_row(&sql, [&o, &n], |r| { let mut v = [0i64; 12]; for (i, x) in v.iter_mut().enumerate() { *x = r.get(i)?; } Ok(v) }).unwrap()
}

pub fn vertaa(a: &[String]) {
    let (old, new) = (&a[0], &a[1]);
    let con = duckdb::Connection::open_in_memory().unwrap();
    con.execute_batch("INSTALL sqlite; LOAD sqlite").unwrap();
    let uudet_kaikki = dbs(new);
    let mut rows: Vec<(String, [i64; 12])> = vec![];
    let mut puuttuu = vec![];
    for alue in dbs(old) {
        if !uudet_kaikki.contains(&alue) { puuttuu.push(alue); continue; }
        let v = luvut(&con, &Path::new(old).join(format!("{alue}.db")), &Path::new(new).join(format!("{alue}.db")));
        rows.push((alue, v));
    }
    let verratut: HashSet<&String> = rows.iter().map(|r| &r.0).collect();
    let uudet: Vec<&String> = uudet_kaikki.iter().filter(|u| !verratut.contains(u) && !puuttuu.contains(u)).collect();
    let join = |v: Vec<&String>| v.iter().take(20).map(|s| s.as_str()).collect::<Vec<_>>().join(" ");
    println!("alueita verrattu {} puuttuu uudesta {} vain uudessa {}", rows.len(), puuttuu.len(), uudet.len());
    if !puuttuu.is_empty() { println!("  puuttuu uudesta: {}", join(puuttuu.iter().collect())); }
    if !uudet.is_empty() { println!("  vain uudessa: {}", join(uudet.clone())); }
    println!("täsmälleen samat {}", rows.iter().filter(|(_, r)| r[0] == r[1] && r[2] == 0 && r[3] == 0).count());
    let sum = |i: usize| rows.iter().map(|r| r.1[i]).sum::<i64>();
    println!("segmenttejä vanha {} uusi {}", sum(0), sum(1));
    println!("segmenttejä vain vanhassa {} vain uudessa {}", sum(10), sum(11));
    for (i, m) in MODES.iter().enumerate() { println!("  {m} vanha {} uusi {}", sum(4 + i), sum(7 + i)); }
    println!("suurimmat erot: alue vanha uusi vain_vanhassa vain_uudessa");
    let mut s: Vec<&(String, [i64; 12])> = rows.iter().collect();
    s.sort_by_key(|r| -(r.1[1] - r.1[0]).abs());
    for r in s.iter().take(10) { println!("  {} {} {} {} {}", r.0, r.1[0], r.1[1], r.1[2], r.1[3]); }
    if let Some(csv) = a.get(2) {
        let mut out = format!("alue,vanha,uusi,vain_vanhassa,vain_uudessa,{},{},segmentit_vain_vanhassa,segmentit_vain_uudessa\n",
            MODES.map(|m| format!("{m}_vanha")).join(","), MODES.map(|m| format!("{m}_uusi")).join(","));
        for r in &rows { out += &format!("{},{}\n", r.0, r.1.map(|x| x.to_string()).join(",")); }
        std::fs::write(csv, out).unwrap();
    }
    std::process::exit(if puuttuu.is_empty() { 0 } else { 1 });
}
