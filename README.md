# Sujuvuusvilkku

Pyöräilyn, kävelyn ja autoilun sujuvuus omista matkoista suoraan puhelimessa paikallisesti. Nopeudet OSM-tieosuuksittain. Ei palvelinta, eikä matkan alkua tai loppua tallenneta.

- Käyttötapaukset ja tieosuusmalli: [kayttotapaukset.md](kayttotapaukset.md)
- Testimäärittely: [testit.md](testit.md)
- Laitekerros: [laitekerros.md](laitekerros.md)
- Julkaisu: [julkaisu.md](julkaisu.md)

## Rakenne

- `src`: ydin ilman laiteriippuvuuksia. Tieosuusmalli, matkan päättyminen, sujuvuuskartta, matkasessio, vienti ja muistissa toimiva tietokanta.
- `test`: yksikkötestit käyttötapauksittain.
- `app`: laitekerros. SQLite, taustasijainti, kartta, jakovalikko ja käyttöliittymä.
- `scripts/build-network.mjs`: rakentaa sovelluksen mukana tulevan tieverkon.
- `ios`, `android`: Capacitorin luomat natiiviprojektit.

## Kehitys

```sh
npm install
npm test
```

Sovellus tarvitsee Helsingin, Espoon, Vantaan ja Kemiönsaaren tieverkon SQLite-tiedostona. Tiedosto on liian suuri versionhallintaan, joten se rakennetaan ennen käännöstä:

```sh
curl -L -o finland-latest.osm.pbf https://download.geofabrik.de/europe/finland-latest.osm.pbf
npm run network
```

Skripti rajaa Geofabrikin Suomi-otteesta Helsingin, Espoon, Vantaan ja Kemiönsaaren tiet [osmium](https://osmcode.org/osmium-tool/)-työkalulla ja kirjoittaa tiedoston `public/assets/databases/tieverkkoSQLite.db`. Osmium asennetaan macOS:llä komennolla `brew install osmium-tool` ja Ubuntulla `apt install osmium-tool`. Overpass-rajapinta ei jaksanut palauttaa suurta aluetta, mutta pienille alueille skripti toimii myös valitsimella `--bbox`. Pohjakartta `public/kartta.pmtiles` on toistaiseksi lisättävä käsin, katso [julkaisu.md](julkaisu.md).

Käännös puhelimeen:

```sh
npm run sync
npx cap open ios
npx cap open android
```

iOS vaatii Xcoden ja Android Android Studion.
