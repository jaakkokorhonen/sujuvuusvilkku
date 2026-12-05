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
- `public/assets/databases/tieverkkoSQLite.db`: sovelluksen mukana tuleva tieverkko.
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

Tieverkko on valmis tiedosto `public/assets/databases/tieverkkoSQLite.db` repossa. Se rakennetaan skripteillä `scripts/hae-lahteet.py` ja `scripts/build-network.py` OpenStreetMapin, Digiroadin ja Helsingin avoimen datan lähteistä, eikä sitä rakenneta käännöksen tai julkaisun yhteydessä. Suunnatut segmentit neljän kunnan alueelta ovat 1 307 365 riviä ja 116 Mt, joka ylittää GitHubin 100 Mt:n tiedostorajan, joten repossa on kehitysalueeseen `scripts/kehitys-alue.geojson` rajattu tiedosto, 77 802 riviä ja 6,1 Mt, issue 29. Tieverkon kehitysalueeseen lisättiin 5.12.2026 postinumeroalueet 00630 Maunula, 00660 Länsi-Pakila, 00670 Paloheinä, 00680 Itä-Pakila ja 00690 Torpparinmäki, koska päivän ajot olivat niillä. Käyttäjä 5.12.2026: "joo lisätään ne kehitysalueeseen". Pohjakartta rajattiin samaan laajennettuun alueeseen, 4,9 Mt. Rakennus: `npm run network`, kun lähteet ovat kansiossa `lahteet`. Alueittainen rakennus: `scripts/rakenna-alueet.sh LAHDEKANSIO RAJAKANSIO ULOSKANSIO [ALUE ...]` lataa Geofabrikin Suomen pbf:n ja tarkistaa md5:n, suodattaa tiet, rajaa kunnat kuuden erissä, koska 53 kuntaa kerralla loppui muistiin, ja rakentaa jokaiselle postinumeroalueelle tiedostot `ALUE.db` ja `ALUE.pmtiles`. Rajakansio on Paavo-postinumerorajat, ja kunnan raja on sen alueiden yhdiste. Rajan ylittävä tie tulee kokonaan mukaan (osmium complete_ways). Muunnos `scripts/osm2json.py` antaa kuntaotteen `scripts/build-network.py`:lle. Pohjakartta on Protomapsin koosteen ote `pmtiles extract --region=ALUE.geojson --maxzoom=12`. Pohjakartta `public/kartta.pmtiles` on myös valmis tiedosto repossa: Protomapsin kooste 20261203 rajattuna kehitysversiota varten postinumeroalueisiin 00430, 00100, 25900, 00630, 00660, 00670, 00680 ja 00690 ja tasoille 0–12, 4,9 Mt. Tiedosto `scripts/kehitys-alue.geojson` dokumentoi rajauksen, issue 29. Käyttäjä 5.12.2026: "nyt tässä kehitysapp tapauksessa, me voidaan rajata karttatiilet ja tieverkosto näihin kolmeen postinumeroalueeseen". Aiempi neljän kunnan rajaus on tiedostossa `scripts/pohjakartta-alue.geojson`. Julkaisutyönkulku ei rakenna sitä, katso [julkaisu.md](julkaisu.md).

iOS vaatii Xcoden ja Android Android Studion. iOS-projektin voi avata komennoilla `npm run sync` ja `npx cap open ios`.

## Dokumentit

- Käyttötapaukset ja osuuksien muodostus segmenteistä: [kayttotapaukset.md](kayttotapaukset.md)
- Tietomalli: [tietomalli.md](tietomalli.md)
- Käyttäjän polut ja testit: [kayttajapolut.md](kayttajapolut.md)
- Laitekerros: [laitekerros.md](laitekerros.md)
- Julkaisu: [julkaisu.md](julkaisu.md)
