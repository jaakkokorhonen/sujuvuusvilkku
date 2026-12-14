//! Pohjakartat postinumeroalueittain, julkaisunimellä ALUE-SHA256-vVERSIO.pmtiles, alueet::julkaisunimi.
//! Alueen raja kirjoitetaan tiedostoon ULOSKANSIO/tyo/rajat/ALUE.geojson, ja ote tehdään ulkoisella komennolla
//! pmtiles extract Protomapsin päivittäisestä koko maailman tiedostosta.
//! Kooste on uusin build-metadata.protomaps.dev/builds.json-listauksen avain, käyttäjän hyväksymä ehdotus 8.12.2026.
//! Koosteen osoite, päivä ja `pmtiles version` kirjataan lokiin ja tiedostoon ULOSKANSIO/lahde.txt.
//! Ympäristö: PROTOMAPS_URL ohittaa listauksen, ja MAXZOOM, oletus 12.
use std::path::Path;

pub fn pohjakartat(rajat: &Path, out: &Path, alueet: &[String]) {
    let url = std::env::var("PROTOMAPS_URL").unwrap_or_else(|_| uusin_kooste());
    let paiva = url.rsplit('/').next().unwrap_or("").trim_end_matches(".pmtiles").to_string();
    let versio = std::process::Command::new("pmtiles").arg("version").output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_else(|e| { eprintln!("pmtiles ei käynnisty: {e}"); std::process::exit(1) });
    let lahde = format!("protomaps {url}\npäivä {paiva}\npmtiles version {versio}\n");
    eprint!("{lahde}");
    std::fs::create_dir_all(out).unwrap();
    std::fs::write(out.join("lahde.txt"), &lahde).unwrap();
    let maxzoom = std::env::var("MAXZOOM").unwrap_or("12".into());
    // Versio tarkistetaan ennen pitkää ajoa, ettei ote valmistu ilman nimeä.
    crate::alueet::versio();
    let tyo = out.join("tyo").join("rajat");
    std::fs::create_dir_all(&tyo).unwrap();
    for alue in alueet {
        let f = std::fs::read_dir(rajat.join("postinumerot")).unwrap().filter_map(|e| e.ok()).map(|e| e.path())
            .find(|p| p.file_name().unwrap().to_string_lossy().starts_with(&format!("{alue}-"))).unwrap_or_else(|| { eprintln!("aluetta ei löytynyt: {alue}"); std::process::exit(1) });
        let gj: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        let ft = if gj["type"] == "FeatureCollection" { &gj["features"][0] } else { &gj };
        let raja = tyo.join(format!("{alue}.geojson"));
        std::fs::write(&raja, serde_json::json!({"type": "Feature", "properties": ft["properties"], "geometry": ft["geometry"]}).to_string()).unwrap();
        let log = out.join("tyo").join(format!("{alue}.pmtiles.log"));
        let ok = std::process::Command::new("pmtiles").arg("extract").arg(&url).arg(out.join(format!("{alue}.pmtiles")))
            .arg(format!("--region={}", raja.display())).arg(format!("--maxzoom={maxzoom}"))
            .stdout(std::fs::File::create(&log).unwrap()).stderr(std::fs::File::create(log.with_extension("err")).unwrap())
            .status().map(|s| s.success()).unwrap_or(false);
        if !ok { eprintln!("virhe {alue}.pmtiles, katso {}", log.display()); std::process::exit(1); }
        eprintln!("valmis {}", crate::alueet::julkaisunimi(&out.join(format!("{alue}.pmtiles")), alue, ".pmtiles").display());
    }
}

/// Protomapsin koosteiden listaus, jonka build.protomaps.com-sivu lukee. Avaimet ovat muotoa VVVVKKPP.pmtiles, joten suurin on uusin.
const BUILDS: &str = "https://build-metadata.protomaps.dev/builds.json";

fn uusin_kooste() -> String {
    let mut v = vec![];
    use std::io::Read;
    ureq::get(BUILDS).header("User-Agent", "sujuvuusvilkku-tieverkko").call().unwrap_or_else(|e| { eprintln!("haku epäonnistui {BUILDS}: {e}"); std::process::exit(1) })
        .into_body().into_reader().read_to_end(&mut v).unwrap();
    let d: serde_json::Value = serde_json::from_slice(&v).unwrap_or_else(|e| { eprintln!("{BUILDS} ei ole JSON: {e}"); std::process::exit(1) });
    let avain = d.as_array().into_iter().flatten().filter_map(|b| b["key"].as_str()).filter(|k| k.ends_with(".pmtiles")).max()
        .unwrap_or_else(|| { eprintln!("koosteita ei löytynyt: {BUILDS}"); std::process::exit(1) });
    format!("https://build.protomaps.com/{avain}")
}
