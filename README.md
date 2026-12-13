# Sujuvuusvilkku

Sovellus näyttää kävelyn, juoksun, pyöräilyn ja autoilun sujuvuuden tieverkon segmenteittäin omilta matkoilta. Data pysyy puhelimessa, paitsi visualisoinnit, jotka käyttäjä itse vie.

## Mitä tallennetaan

- Segmentit, eli tieverkon osan keskinopeus ja kulkutapa risteyksestä seuraavaan.
- Raakadata 19 taulussa tiedostossa `raakadataSQLite.db`. Oletuksena sitä säilytetään 30 päivää, ja säilytysajan voi muuttaa.
- Androidin varmuuskopio on pois päältä. Raakadata ei lähde puhelimesta.

## Vienti

⋮-valikon kohta "Vie visualisointi" yhdistää edellisen viennin jälkeen kuljetut segmentit avaimella alkusolmu, loppusolmu, kulkutapa ja aikaikkuna. Aikaikkuna on kuukausi, viikonpäivä ja tunti Suomen aikaa, esimerkiksi `12723`. Kartalla käyttäjä valitsee postinumeroalueet, jotka tulevat mukaan. Alue, jolla puhelin on viennin avaushetkellä, on aina aluksi valitsematta. Jos sijaintia ei saada, vienti avautuu silti, eikä mitään aluetta jätetä automaattisesti pois. Sovellus tallentaa GeoJSON-tiedoston `sujuvuus-<8 merkkiä>.geojson` Lataukset-kansioon ja avaa selaimessa sujuvuuskartta-repon lataussivun, jolla käyttäjä ehdottaa tiedostoa pull requestina. Koodi on tiedostoissa `src/vienti.ts` ja `app/vienti.ts`, ja suunnitelma on sessiorepon tiedostossa `loydokset/reitti-pr/vienti-kayttajapolut.md`.

## Näkymät

- Kartta näyttää omat nopeudet segmenteittäin väreillä ja viivatyyleillä.
- Virta näyttää raakadatan rivit sitä mukaa kuin ne kerätään.
- Viimeisimmät näyttää jokaisen lähteen uusimman rivin.
- Raakadata-ikkuna rajaa kerättävät lähteet ja säilytysajan sekä poistaa raakadatan.
- ⋮-valikon Vie visualisointi näyttää kartalla viennin sisällön, katso osio Vienti.

## Testiversioiden asennus

Testiversiot ovat APK-tiedostoina [GitHub Releasesissa](https://github.com/jaakkokorhonen/sujuvuusvilkku/releases). APK on allekirjoitettu repon debug-avaimella, joten uusi versio asentuu edellisen päälle.

## Testiversion automaattipäivitys

Testiversio päivittää itsensä GitHub Releasesista. Tallennuksen aikana uusi versio tarkistetaan kerran tunnissa, ja se asennetaan, kun puhelin on paikallaan ja näyttö on sammuksissa. Kun tallennus ei ole päällä, uusi versio tarkistetaan ja asennetaan, kun sovellus avataan, ja tilarivillä lukee silloin "Päivitetään versioon N…". Päivityksen jälkeen ilmoitus kertoo, että sovellus on päivitetty, ja sen napautus jatkaa tallennusta. Tuotantoversio ei päivitä itseään eikä kerää raakadataa.

## Rakenne

- `src`: ydin ilman laiteriippuvuuksia. Segmenttien seuranta, jaksot, nopeusraja, sujuvuuskartta, jatkuva tallennus ja muistissa toimiva tietokanta.
- `test`: yksikkötestit käyttäjän poluittain.
- `app`: laitekerros. SQLite, taustasijainti, kartta ja käyttöliittymä.
- `android/app/src/main/java/fi/sujuvuusvilkku/app/RaakadataPlugin.java`: natiivi Capacitor-liitännäinen, joka kirjoittaa, lukee ja poistaa raakadatan.
- `android/app/src/main/java/fi/sujuvuusvilkku/app/RaakadataCollector.java`: raakadatan keruu.
- Alikomento `hae LAHDEKANSIO`, `tieverkko/src/hae.rs`: tieverkon lähteiden haku, ympäristömuuttujalla `MML_BBOX` myös Maanmittauslaitoksen polut ja ajopolut. Tieverkon rakentaa Rust-ohjelma `tieverkko/`, säännöt tietomalli.md:ssä. `npm run network` rakentaa testien tieverkon `test/tieverkkoSQLite.db` rajauksella `scripts/kehitys-alue.geojson`. Lähteet lukee muistissa olevaan DuckDB-kantaan `tieverkko/src/lahteet.rs`.
- `tieverkko/`: postinumeroalueittaiset tieverkot ja pohjakartat Rust-ohjelmalla, alikomennot `tieverkot` ja `pohjakartat`, issuet 29, 40 ja 42, katso osio Aluetiedostojen uusinta.
- `ios`, `android`: Capacitorin luomat natiiviprojektit.

## Kehitys

```sh
npm install
npm test
```

Android-debug-versio rakennetaan tässä järjestyksessä:

```sh
npm run build:debug
npx cap copy android
cd android && ./gradlew assembleDebug
```

Asennuksen `adb install -r` jälkeen sovellus on käynnistettävä uudelleen, koska asennus pysäyttää tallennuksen.

Pohjakartta ja tieverkko eivät tule sovelluksen mukana. Puhelin lataa ne postinumeroalueittain, GitHub Releaseista `pohjakartat-v<versio>` ja `tieverkot-v<versio>`, joissa versio on sama kuin sovelluksen versio, issue 29. Lataus ja päivitys on kuvattu tiedostossa [julkaisu.md](julkaisu.md). Pohjakartat tekee `cd tieverkko && APP_VERSION_NAME=<versio> cargo run --release -- pohjakartat RAJAKANSIO ULOSKANSIO [ALUE ...]`. Se rakentaa jokaiselle postinumeroalueelle tiedoston `<postinumero>-<sha256>-v<versio>.pmtiles` Protomapsin uusimman koosteen otteena `pmtiles extract --region=ALUE.geojson --maxzoom=12`. Koosteen osoite, päivä ja `pmtiles version` kirjataan tulostekansion tiedostoon `lahde.txt`. Uudenmaan ja Varsinais-Suomen alueet 6.12.2026 tehtiin koosteesta 20261203. Rajakansio on Paavo-postinumerorajat. Tieverkot `<postinumero>-<sha256>-v<versio>.db` tekee alikomento `tieverkot`, katso osio Aluetiedostojen uusinta. Uudenmaan ja Varsinais-Suomen 580 aluetta rakennettiin 6.12.2026 Geofabrikin otteesta 2026-12-04T21:21:30Z: pohjakartat 1,0 Gt ja tieverkot 278 Mt, alueen tieverkossa 16–32 431 segmenttiä, mediaani 3 325. Rovaniemen 47 aluetta rakennettiin 7.12.2026, joten alueita on yhteensä 627. Valmiit tiedostot ovat Gitean sessiorepossa `lahteet/alueet`. Tiedostojen nimi on sama rakennuksessa, julkaisussa ja puhelimessa, `<postinumero>-<sha256>-v<versio>.db` ja `.pmtiles`, päätös 8.12.2026 julkaisu.md:ssä, joten ne ladataan julkaisuun sellaisenaan. Alueen nimi on rajatiedoston nimessä. Testien tieverkko `test/tieverkkoSQLite.db` on kehitysalue `scripts/kehitys-alue.geojson`, 77 802 riviä ja 6,1 Mt, ja sen rakentaa `npm run network`, kun lähteet ovat kansiossa `lahteet`. Julkaisutyönkulku ei rakenna aluetiedostoja, katso [julkaisu.md](julkaisu.md).

iOS vaatii Xcoden ja Android Android Studion. iOS-projektin voi avata komennoilla `npm run sync` ja `npx cap open ios`.

## Aluetiedostojen uusinta

Tieverkot rakennetaan uudelleen, kun Geofabrikin ote tai tieverkon säännöt muuttuvat. Pohjakartat vain, kun Protomapsin kooste vaihtuu.

1. Poista vanha `geofabrik/finland-latest.osm.pbf`, jotta skripti lataa uuden. Tarkista, että levyä on vapaana vähintään 4 Gt ja muistia 6 Gt.
2. Aja `cd tieverkko && APP_VERSION_NAME=<versio> cargo run --release -- tieverkot ../../sujuvuusvilkku-sessio/lahteet ../../sujuvuusvilkku-sessio/lahteet/rajat ../alueet`. Kesto on noin 2,5 minuuttia, mitattu 7.12.2026. Vaihe 1 `tieverkko/src/lahteet.rs` lukee lähteet muistissa olevaan DuckDB-kantaan SQL-lauseilla `ST_ReadOSM` ja `ST_Read`. Vaihe 2 on Rust-ohjelma kansiossa `tieverkko/`, issue 42. Se rakentaa koko alueen segmentit ja kirjoittaa ne alueittain tiedostoiksi `<postinumero>-<sha256>-v<versio>.db`. Käännös tarvitsee Rustin ja DuckDB-kirjaston, macOS:llä `brew install rust duckdb`. Sama ohjelma tekee valitsimella `--polygon` testien tieverkon, katso `npm run network`. Rajan ylittävä segmentti katkaistaan alueen rajalla, ja kukin osa tallentuu vain omaan alueeseensa. Naapurialueen segmentit tulevat puhelimeen lähialueen automaattisesta latauksesta. Rakennus ei lataa lähteitä, vaan pysähtyy virheeseen ja listaa puuttuvat tiedostot, jos odotettua lähdedataa ei löydy. Puuttuvat lähteet haetaan ensin komennolla `cd tieverkko && DIGIROAD_PAKETIT=UUSIMAA cargo run --release -- hae LAHDEKANSIO --salli-lataus`. LAHDEKANSIO on lähteiden juuri, jossa ovat `geofabrik/` ja `tieverkko-lahteet/`.
3. Pohjakartat tarvittaessa: `cd tieverkko && APP_VERSION_NAME=<versio> cargo run --release -- pohjakartat ../../sujuvuusvilkku-sessio/lahteet/rajat ../alueet`.
4. Tarkista: `cd tieverkko && cargo run --release -- tarkista ../alueet`. Tarkistukset ovat julkaisuohjeen vaiheessa [docs/aluetiedostojen-julkaisu.md](docs/aluetiedostojen-julkaisu.md). `scripts/vertaa-gps.mts` poistuu päätöksellä 7.12.2026, ja alikomento vertaa on poistettu 8.12.2026: hyväksyntä tehdään käyttäjän hyväksyntätestissä eikä regressiovertailulla.
   Silmämääräinen tarkistus ilman julkaisua: kopioi alueen tieverkko ja pohjakartta kansioon `public/kehitys-alueet` nimillä `<alue>.db` ja `<alue>.pmtiles`, ja käynnistä `VITE_ALUEET_URL=/kehitys-alueet/ npx vite`. Testityökalu `kehitys-verkko.html?alue=<alue>` piirtää tieverkon pohjakartan päälle nopeusrajoituksen väreillä, ja siinä voi suodattaa kulkutavan ja klikata segmentin tiedot näkyviin. Kulkutaparyhmän umpipäät ja rajasolmut näkyvät magentana. Valinnainen tiedosto `<alue>-merkit.geojson` samassa kansiossa näyttää Digiroadin nopeusrajoitusmerkit C32–C35 arvon väreillä; sen tekee DuckDB: `duckdb -c "LOAD spatial; COPY (SELECT TYYPPI tyyppi, ARVO arvo, LIIKSUUNTA suunta, LINK_ID linkki, ST_Transform(geom,'EPSG:3067','EPSG:4326',true) geom FROM ST_Read('<liikennemerkit>/DR_LIIKENNEMERKIT.shp') WHERE TYYPPI IN ('C32','C33','C34','C35')) TO 'public/kehitys-alueet/<alue>-merkit.geojson' WITH (FORMAT GDAL, DRIVER 'GeoJSON')"`. Valinnainen `<alue>-nopeusalueet.geojson` piirtää Digiroadin nopeusrajoitusviivat leveänä alustana, jotta segmentin arvoa voi verrata Digiroadiin: sama komento tiedostolle `DR_NOPEUSRAJOITUS.shp` sarakkeilla `ARVO arvo, VAIK_SUUNT suunta, LINK_ID linkki` ja geometrialla `ST_Force2D(geom)`. Sovellus itse, `/`, lataa samat tiedostot kehitystilassa releasejen sijaan. Kansio `public/kehitys-alueet` ei ole versionhallinnassa.
5. Kopioi tiedostot Gitean sessiorepoon `lahteet/alueet/tieverkot` ja pushaa. Koordinaattori tekee GitHub Releaset `tieverkot-v<versio>` ja `pohjakartat-v<versio>`. Versio on sovelluksen versio, jonka `app/alueet.ts` lukee käännöksessä ympäristömuuttujasta `VITE_APP_VERSION`.

Uusinnan tehtävät ja riippuvuudet ovat tiedostossa `scripts/uusinta-tehtavat.json`, jonka multi-repo-orchestration-go lukee komennolla `orch plan load scripts/uusinta-tehtavat.json`. Jokainen tehtävä on yksi commit. Kaikki vaiheet ovat skriptejä, eikä mikään niistä käytä kielimallia. Kielimallia tarvitaan vain, jos vertailu näyttää eron, joka pitää selittää.

Jokainen raportti noudattaa epistemic-answer-protocolia. Väite merkitään mitatuksi, lähteestä otetuksi tai oletukseksi. Jokaisesta segmenttierosta nimetään segmentti, syy ja koodirivi. Selittämätön ero raportoidaan aukkona. Tieverkon säännön lähde on käyttäjän sanatarkka lainaus tiedostossa `tietomalli.md`, ja ilman lainausta kohta jää avoimeksi.

Läpimenoaika. Tieverkot noin 2,5 minuuttia, mitattu 7.12.2026 Rust-ohjelmalla: vaihe 1 noin 30 s ja vaihe 2 102 s. Pohjakarttojen, Geofabrikin latauksen, vertailujen ja koordinaattorin julkaisun kestoa ei ole mitattu erikseen.

## Dokumentit

- Käyttötapaukset ja osuuksien muodostus segmenteistä: [kayttotapaukset.md](kayttotapaukset.md)
- Tietomalli: [tietomalli.md](tietomalli.md)
- Käyttäjän polut ja testit: [kayttajapolut.md](kayttajapolut.md)
- Laitekerros: [laitekerros.md](laitekerros.md)
- Julkaisu: [julkaisu.md](julkaisu.md)
- Aluetiedostojen julkaisuohje: [docs/aluetiedostojen-julkaisu.md](docs/aluetiedostojen-julkaisu.md)
