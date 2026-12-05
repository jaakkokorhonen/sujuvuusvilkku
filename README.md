# Sujuvuusvilkku

Pyöräilyn, kävelyn ja autoilun sujuvuus omista matkoista suoraan puhelimessa paikallisesti. Nopeudet OSM-segmenteittäin. Ei palvelinta, eikä matkan alkua tai loppua tallenneta.

- Käyttötapaukset ja osuuksien muodostus segmenteistä: [kayttotapaukset.md](kayttotapaukset.md)
- Tietomalli: [tietomalli.md](tietomalli.md)
- Käyttäjän polut ja testit: [kayttajapolut.md](kayttajapolut.md)
- Laitekerros: [laitekerros.md](laitekerros.md)
- Julkaisu: [julkaisu.md](julkaisu.md)

## Rakenne

- `src`: ydin ilman laiteriippuvuuksia. Segmenttien seuranta, jaksot, nopeusraja, sujuvuuskartta, jatkuva tallennus ja muistissa toimiva tietokanta.
- `test`: yksikkötestit käyttäjän poluittain.
- `app`: laitekerros. SQLite, taustasijainti, kartta ja käyttöliittymä.
- `scripts/build-network.mjs`: skripti, jolla tieverkkotiedosto rakennettiin.
- `public/assets/databases/tieverkkoSQLite.db`: sovelluksen mukana tuleva tieverkko.
- `ios`, `android`: Capacitorin luomat natiiviprojektit.

## Kehitys

```sh
npm install
npm test
```

Tieverkko on valmis tiedosto `public/assets/databases/tieverkkoSQLite.db` repossa: Helsinki, Espoo, Vantaa ja Kemiönsaari, OpenStreetMap-data 3.12.2026, 26,0 Mt. Se rakennettiin kerran skriptillä `scripts/build-network.mjs` Geofabrikin Suomi-otteesta osmium-työkalulla, eikä sitä rakenneta käännöksen tai julkaisun yhteydessä. Pohjakartta `public/kartta.pmtiles` on myös valmis tiedosto repossa: Protomapsin kooste 20261203 rajattuna samoille alueille ja tasoille 0–12, 12,3 Mt. Tiedosto `scripts/pohjakartta-alue.geojson` dokumentoi, miten kartta rajattiin. Julkaisutyönkulku ei rakenna sitä, katso [julkaisu.md](julkaisu.md).

Käännös puhelimeen:

```sh
npm run sync
npx cap open ios
npx cap open android
```

iOS vaatii Xcoden ja Android Android Studion.
