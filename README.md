# Sujuvuusvilkku

Pyöräilyn, kävelyn ja autoilun sujuvuus omista matkoista suoraan puhelimessa paikallisesti. Nopeudet OSM-tieosuuksittain. Ei palvelinta, eikä matkan alkua tai loppua tallenneta.

- Käyttötapaukset ja tieosuusmalli: [kayttotapaukset.md](kayttotapaukset.md)
- Käyttäjän polut ja testit: [kayttajapolut.md](kayttajapolut.md)
- Laitekerros: [laitekerros.md](laitekerros.md)
- Julkaisu: [julkaisu.md](julkaisu.md)

## Rakenne

- `src`: ydin ilman laiteriippuvuuksia. Tieosuusmalli, matkan päättyminen, sujuvuuskartta, matkasessio ja muistissa toimiva tietokanta.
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

Tieverkko on valmis tiedosto `public/assets/databases/tieverkkoSQLite.db` repossa: Helsinki, Espoo, Vantaa ja Kemiönsaari, OpenStreetMap-data 3.12.2026, 32,3 Mt. Se rakennettiin kerran skriptillä `scripts/build-network.mjs` Geofabrikin Suomi-otteesta osmium-työkalulla, eikä sitä rakenneta käännöksen tai julkaisun yhteydessä. Pohjakartta `public/kartta.pmtiles` tehdään julkaisutyönkulussa, katso [julkaisu.md](julkaisu.md).

Käännös puhelimeen:

```sh
npm run sync
npx cap open ios
npx cap open android
```

iOS vaatii Xcoden ja Android Android Studion.
