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
- `scripts/hae-lahteet.py` ja `scripts/build-network.py`: tieverkon lähteiden haku ja tieverkkotiedoston rakennus, säännöt tietomalli.md:ssä.
- `scripts/rakenna-alueet.sh`: postinumeroalueittaiset pohjakartat ja tieverkot, jotka puhelin lataa, issue 29.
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

Pohjakartta ja tieverkko eivät tule sovelluksen mukana. Puhelin lataa ne postinumeroalueittain, kun käyttäjä tallentaa valinnan, GitHub Releaseista `pohjakartat-20261206` ja `tieverkot-20261206`, issue 29. Alueittainen rakennus: `scripts/rakenna-alueet.sh LAHDEKANSIO RAJAKANSIO ULOSKANSIO [ALUE ...]` lataa Geofabrikin Suomen pbf:n ja tarkistaa md5:n, suodattaa tiet, rajaa kunnat kuuden erissä, koska 53 kuntaa kerralla loppui muistiin, ja rakentaa jokaiselle postinumeroalueelle tiedostot `ALUE.db` ja `ALUE.pmtiles`. Rajakansio on Paavo-postinumerorajat, ja kunnan raja on sen alueiden yhdiste. Rajan ylittävä tie tulee kokonaan mukaan, osmium complete_ways. Muunnos `scripts/osm2json.py` antaa kuntaotteen `scripts/build-network.py`:lle. Pohjakartta on Protomapsin koosteen 20261203 ote `pmtiles extract --region=ALUE.geojson --maxzoom=12`. Uudenmaan ja Varsinais-Suomen 580 aluetta rakennettiin 6.12.2026 Geofabrikin otteesta 2026-12-04T21:21:30Z: pohjakartat 1,0 Gt ja tieverkot 278 Mt, alueen tieverkossa 16–32 431 segmenttiä, mediaani 3 325. Valmiit tiedostot ovat Gitean sessiorepossa `lahteet/alueet`. Testien tieverkko `test/tieverkkoSQLite.db` on kehitysalue `scripts/kehitys-alue.geojson`, 77 802 riviä ja 6,1 Mt, ja sen rakentaa `npm run network`, kun lähteet ovat kansiossa `lahteet`. Julkaisutyönkulku ei rakenna aluetiedostoja, katso [julkaisu.md](julkaisu.md).

iOS vaatii Xcoden ja Android Android Studion. iOS-projektin voi avata komennoilla `npm run sync` ja `npx cap open ios`.

## Dokumentit

- Käyttötapaukset ja osuuksien muodostus segmenteistä: [kayttotapaukset.md](kayttotapaukset.md)
- Tietomalli: [tietomalli.md](tietomalli.md)
- Käyttäjän polut ja testit: [kayttajapolut.md](kayttajapolut.md)
- Laitekerros: [laitekerros.md](laitekerros.md)
- Julkaisu: [julkaisu.md](julkaisu.md)
