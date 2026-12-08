//! Pohjakartat postinumeroalueittain, julkaisunimellä ALUE-SHA256-vVERSIO.pmtiles, alueet::julkaisunimi.
//! Alueen raja kirjoitetaan tiedostoon ULOSKANSIO/tyo/rajat/ALUE.geojson, ja ote tehdään ulkoisella komennolla
//! pmtiles extract Protomapsin päivittäisestä koko maailman tiedostosta.
//! Ympäristö: PROTOMAPS_URL, oletus https://build.protomaps.com/20261203.pmtiles, ja MAXZOOM, oletus 12.
use std::path::Path;

pub fn pohjakartat(rajat: &Path, out: &Path, alueet: &[String]) {
    let url = std::env::var("PROTOMAPS_URL").unwrap_or("https://build.protomaps.com/20261203.pmtiles".into());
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
