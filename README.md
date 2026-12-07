# Sujuvuusvilkku

Sovellus näyttää kävelyn, juoksun, pyöräilyn ja autoilun sujuvuuden tieverkon segmenteittäin omilta matkoilta. Kaikki data pysyy vain puhelimessa.

## Mitä tallennetaan

- Segmentit, eli tieverkon osan keskinopeus ja kulkutapa risteyksestä seuraavaan.
- Raakadata 12 taulussa tiedostossa `raakadataSQLite.db`. Oletuksena sitä säilytetään 30 päivää, ja säilytysajan voi muuttaa.
- Mikään ei lähde puhelimesta. Androidin varmuuskopio on pois päältä.

## Näkymät

- Kartta näyttää omat nopeudet segmenteittäin väreillä ja viivatyyleillä.
- Virta näyttää raakadatan rivit sitä mukaa kuin ne kerätään.
- Viimeisimmät näyttää jokaisen lähteen uusimman rivin.
- Raakadata-ikkuna rajaa kerättävät lähteet ja säilytysajan sekä poistaa raakadatan.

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
- `scripts/hae-lahteet.py`: tieverkon lähteiden haku, ympäristömuuttujalla `MML_BBOX` myös Maanmittauslaitoksen polut ja ajopolut. Tieverkon rakentaa Rust-ohjelma `tieverkko/`, säännöt tietomalli.md:ssä. `npm run network` rakentaa testien tieverkon `test/tieverkkoSQLite.db` rajauksella `scripts/kehitys-alue.geojson` lähdetietokannasta `lahteet.duckdb`, jonka tekee `scripts/lahteet-duckdb.py`.
- `scripts/rakenna-alueet.sh`: postinumeroalueittaiset pohjakartat, jotka puhelin lataa, issue 29.
- `scripts/rakenna-tieverkot.sh` ja `tieverkko/`: postinumeroalueittaiset tieverkot DuckDB-lähdetietokannasta Rust-ohjelmalla, issuet 40 ja 42, katso osio Aluetiedostojen uusinta.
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

Pohjakartta ja tieverkko eivät tule sovelluksen mukana. Puhelin lataa ne postinumeroalueittain, GitHub Releaseista `pohjakartat-v<versio>` ja `tieverkot-v<versio>`, joissa versio on sama kuin sovelluksen versio, issue 29. Lataus ja päivitys on kuvattu tiedostossa [julkaisu.md](julkaisu.md). Alueittainen rakennus: `scripts/rakenna-alueet.sh LAHDEKANSIO RAJAKANSIO ULOSKANSIO [ALUE ...]` lataa Geofabrikin Suomen pbf:n ja tarkistaa md5:n, suodattaa tiet, rajaa kunnat kuuden erissä, koska 53 kuntaa kerralla loppui muistiin, ja rakentaa jokaiselle postinumeroalueelle tiedostot `ALUE.db` ja `ALUE.pmtiles`. Rajakansio on Paavo-postinumerorajat, ja kunnan raja on sen alueiden yhdiste. Rajan ylittävä tie tulee kokonaan mukaan, osmium complete_ways. Muunnos `scripts/osm2json.py` antaa kuntaotteen `scripts/build-network.py`:lle. Pohjakartta on Protomapsin koosteen 20261203 ote `pmtiles extract --region=ALUE.geojson --maxzoom=12`. Uudenmaan ja Varsinais-Suomen 580 aluetta rakennettiin 6.12.2026 Geofabrikin otteesta 2026-12-04T21:21:30Z: pohjakartat 1,0 Gt ja tieverkot 278 Mt, alueen tieverkossa 16–32 431 segmenttiä, mediaani 3 325. Valmiit tiedostot ovat Gitean sessiorepossa `lahteet/alueet`. Testien tieverkko `test/tieverkkoSQLite.db` on kehitysalue `scripts/kehitys-alue.geojson`, 77 802 riviä ja 6,1 Mt, ja sen rakentaa `npm run network`, kun lähteet ovat kansiossa `lahteet`. Julkaisutyönkulku ei rakenna aluetiedostoja, katso [julkaisu.md](julkaisu.md).

iOS vaatii Xcoden ja Android Android Studion. iOS-projektin voi avata komennoilla `npm run sync` ja `npx cap open ios`.

## Aluetiedostojen uusinta

Tieverkot rakennetaan uudelleen, kun Geofabrikin ote tai tieverkon säännöt muuttuvat. Pohjakartat vain, kun Protomapsin kooste vaihtuu.

1. Poista vanha `geofabrik/finland-latest.osm.pbf`, jotta skripti lataa uuden. Tarkista, että levyä on vapaana vähintään 4 Gt ja muistia 6 Gt.
2. Aja `scripts/rakenna-tieverkot.sh ../sujuvuusvilkku-sessio/lahteet ../sujuvuusvilkku-sessio/lahteet/rajat alueet`. Kesto on noin 2,5 minuuttia, mitattu 7.12.2026. Vaihe 1 `scripts/lahteet-duckdb.py` lukee lähteet tiedostoon `alueet/tyo/lahteet.duckdb` SQL-lauseilla `ST_ReadOSM` ja `ST_Read`. Vaihe 2 on Rust-ohjelma kansiossa `tieverkko/`, issue 42. Se rakentaa koko alueen segmentit ja kirjoittaa ne alueittain tiedostoiksi `ALUE.db`. Käännös tarvitsee Rustin ja DuckDB-kirjaston, macOS:llä `brew install rust duckdb`. Sama ohjelma tekee valitsimella `--polygon` testien tieverkon, katso `npm run network`. Rajan ylittävä segmentti katkaistaan alueen rajalla, ja kukin osa tallentuu vain omaan alueeseensa. Naapurialueen segmentit tulevat puhelimeen lähialueen automaattisesta latauksesta.
3. Pohjakartat tarvittaessa: `scripts/rakenna-alueet.sh` samoilla kansioilla. Muu alue kuin Uusimaa ja Varsinais-Suomi tarvitsee oman lähdekansion, rajakansion ja solmujen rajaussuorakulmion ympäristömuuttujassa `LAHDE_BBOX`. Rovaniemen 47 aluetta rakennettiin 7.12.2026 Digiroadin paketista LAPPI.zip arvolla `LAHDE_BBOX=24.2,27.9,65.9,67.5`, ja pohjakarttojen rajakansio oli suoraan postinumerokansio.
4. Vertaa edelliseen rakennukseen: `python3 -I scripts/vertaa-alueet.py VANHA_KANSIO alueet` tulostaa segmenttimäärät alueittain ja kulkutavoittain, ja `node scripts/vertaa-gps.mts JALKI.json VANHA_KANSIO alueet` ajaa puhelimen GPS-jäljen kummankin tieverkon läpi ja tulostaa erot. Jälki on Gitean sessiorepossa, ei tässä repossa.
5. Kopioi tiedostot Gitean sessiorepoon `lahteet/alueet/tieverkot` ja pushaa. Koordinaattori tekee uudet GitHub Releaset `tieverkot-PÄIVÄYS` ja vaihtaa päiväyksen tiedostoon `app/alueet.ts`.

Uusinnan tehtävät ja riippuvuudet ovat tiedostossa `scripts/uusinta-tehtavat.json`, jonka multi-repo-orchestration-go lukee komennolla `orch plan load scripts/uusinta-tehtavat.json`. Jokainen tehtävä on yksi commit. Kaikki vaiheet ovat skriptejä, eikä mikään niistä käytä kielimallia. Kielimallia tarvitaan vain, jos vertailu näyttää eron, joka pitää selittää.

Jokainen raportti noudattaa epistemic-answer-protocolia. Väite merkitään mitatuksi, lähteestä otetuksi tai oletukseksi. Jokaisesta segmenttierosta nimetään segmentti, syy ja koodirivi. Selittämätön ero raportoidaan aukkona. Tieverkon säännön lähde on käyttäjän sanatarkka lainaus tiedostossa `tietomalli.md`, ja ilman lainausta kohta jää avoimeksi.

Läpimenoaika. Tieverkot noin 13 minuuttia, mitattu 6.12.2026. Lähdetietokanta 33 s, koko alueen rakennus noin 10 min ja jako 81 s. Pohjakarttojen, Geofabrikin latauksen, vertailujen ja koordinaattorin julkaisun kestoa ei ole mitattu erikseen.

## Dokumentit

- Käyttötapaukset ja osuuksien muodostus segmenteistä: [kayttotapaukset.md](kayttotapaukset.md)
- Tietomalli: [tietomalli.md](tietomalli.md)
- Käyttäjän polut ja testit: [kayttajapolut.md](kayttajapolut.md)
- Laitekerros: [laitekerros.md](laitekerros.md)
- Julkaisu: [julkaisu.md](julkaisu.md)
