# Tietomalli

Tämä dokumentti kuvaa Sujuvuusvilkun kaikki tietomallit käsite kerrallaan. Jokainen käsite määritellään vain tässä, ja muut dokumentit linkittävät tänne. Nimet otetaan sellaisinaan OSM:stä, kulku.js:stä tai vanhasta toteutuksesta. Nimi, jota mikään lähde ei anna, on merkitty avoimeksi.

Mallin päätökset ja käyttäjän sanat ovat tiedostossa [kayttotapaukset.md](kayttotapaukset.md), osiossa "Osuuksien muodostus segmenteistä".

```mermaid
classDiagram
  class node["solmu, OSM"] {
    id
  }
  class tieverkon_segmentti["segmentti tieverkossa"] {
    start_node
    end_node
    geometry
  }
  class segment["kuljettu segmentti, taulu segment"] {
    start_node
    end_node
    end_timestamp
    average_speed
    mode
  }
  tieverkon_segmentti --> node : start_node, end_node
  segment --> tieverkon_segmentti : start_node, end_node
```

## Solmu

Lähde: OSM `node`.

| Kenttä | Tyyppi | Yksikkö | Lähde |
|---|---|---|---|
| `id` | kokonaisluku | | OSM |
| `lon` | luku | astetta | OSM |
| `lat` | luku | astetta | OSM |

Sovelluksen tieverkkotiedostossa ei ole solmutaulua. Solmun tunniste esiintyy vain segmentin päätesolmuna sarakkeissa `start_node` ja `end_node`, ja solmun koordinaatit ovat segmentin geometriassa. Päätesolmut pidetään OSM-tunnisteina, koska puhelimeen tallennetut kuljetut segmentit viittaavat niihin, tunniste pysyy samana tieverkon uudelleenrakennuksessa ja risteys tunnistetaan segmenttien yhteisestä tunnisteesta. Välisolmujen tunnisteita ei tallenneta, koska niitä tarvittiin vain piirtämiseen.

Missä:

- Tieverkon rakennus `scripts/build-network.mjs` lukee solmut OSM-otteesta.
- Muistissa `CompactNetwork`-rakenteen päätesolmujen taulukot `nodeIds`, `lon` ja `lat` tiedostossa [src/network.ts](src/network.ts). Koordinaatit otetaan segmentin ensimmäisestä tai viimeisestä pisteestä.

## Tie

Lähde: OSM `way`. Tie kulkee solmujensa kautta järjestyksessä.

| Kenttä | Tyyppi | Lähde |
|---|---|---|
| `id` | kokonaisluku | OSM |
| `tags` | JSON-olio | OSM, esimerkiksi `highway`, `name` ja `oneway` |
| solmut | järjestetty lista solmujen tunnisteita | OSM |

Missä:

- Tieverkon rakennus `scripts/build-network.mjs` lukee tiet OSM-otteesta ja pilkkoo ne segmenteiksi. Sovelluksen tieverkkotiedostossa teitä ei ole.
- Testeissä tyypit `Graph` ja `Way` tiedostossa [src/types.ts](src/types.ts).

Sovelluksen tieverkkotiedostoon ei tallenneta OSM:n tageja.

## Risteys

Lähde: johdettu OSM:stä. Risteys on solmu, joka esiintyy useamman tien solmulistassa. Risteyksellä ei ole omaa taulua eikä tyyppiä.

## GPS-piste

Lähde: kulku.js `fix`.

| Kenttä | Tyyppi | Lähde |
|---|---|---|
| `geometry.coordinates` | `[lon, lat]` | GeoJSON |
| `properties.timestamp` | `Date` | kulku.js |

Missä:

- Kulku.js:n tyyppi `KulkuFix` tiedostossa [src/kulku/fix.ts](src/kulku/fix.ts).
- Sovelluksen tyyppi `Fix` tiedostossa [src/types.ts](src/types.ts) eli `lon`, `lat` ja `timestamp` millisekunteina. Se muunnetaan kulku.js:n muotoon funktiolla `toKulkuFix`.

GPS-pisteitä ei tallenneta.

Avoin: sovelluksen tyypin nimi `Fix` ei tule kulku.js:stä.

## Segment

Lähde: kulku.js `segment`. Segmentti on tieverkon osa risteyssolmusta seuraavaan risteyssolmuun tai tien päähän. Se ei perustu OSM-tiehen, koska tie voi jatkua risteyksen yli, vaan se määräytyy alku- ja loppusolmustaan. Esimerkiksi Mechelininkadun 116 tietä muodostavat 202 segmenttiä. Speksissä segmentistä käytetään myös sanaa tienpätkä.

Segmentti esiintyy kahdessa osassa samalla nimellä ja samalla avaimella `start_node` ja `end_node`.

### Segmentti tieverkossa

Tämä on tieverkon rakennuksen tulos.

| Kenttä | Sisältö |
|---|---|
| `start_node` | risteyssolmu, josta segmentti alkaa |
| `end_node` | risteyssolmu tai tien pää, johon segmentti päättyy |
| `geometry` | segmentin koordinaatit järjestyksessä alusta loppuun |

Pilkkomissääntö: tie katkaistaan jokaisessa solmussa, joka esiintyy useammassa tiessä, eli risteyksessä, sekä tien päässä. Renkaat ja silmukat: segmentti, jolla on samat päätesolmut kuin toisella segmentillä, katkaistaan välisolmusta, joka on lähimpänä segmentin pituuden puoliväliä. Silmukka eli segmentti, joka alkaa ja päättyy samaan solmuun, katkaistaan kahdesta välisolmusta, jotka ovat lähimpänä pituuden kolmannesta ja kahta kolmannesta, kolmeksi osaksi. Suorat kahden solmun segmentit jäävät ennalleen, koska samojen solmujen välinen suora on sama viiva. Käyttäjä 5.12.2026: "katkaise renkaat ja silmukat tieverkon rakennuksessa renkaan tai silmukan puoliväliä lähimpänä olevasta nodesta". Käyttäjä 5.12.2026: "Katkaistaanko silmukat kahdesta kohdasta?" "jep".

`start_node` ja `end_node` ovat OSM-solmujen tunnisteita. `geometry` on BLOB, jossa jokainen piste on kaksi little-endian Int32-lukua järjestyksessä pituusaste ja leveysaste, kiintopisteenä 1e-7 astetta. Ensimmäinen piste on alkusolmu ja viimeinen loppusolmu. Tarkkuus on sama, jolla OSM tallentaa solmun koordinaatit, katso [OSM Wiki, Node, Structure](https://wiki.openstreetmap.org/wiki/Node#Structure). Lähde on OSM-otteen solmujen koordinaatit. Käyttäjä 5.12.2026: "tee tiivistys ja päivitä tietomalli".

Kulku.js saa reitiksi vain alku- ja loppusolmun. Kenttää `geometry` tarvitaan kartan piirtämiseen ja lähimmän segmentin valintaan, koska OSM:n tie kulkee muotopisteidensä kautta ja 42 prosentissa segmenteistä on välisolmuja. Järjestys on geometriassa, joten erillistä järjestyssaraketta ei tarvita.

Missä: tieverkkotiedoston taulu `segment` ja muistissa `CompactNetwork`-rakenteen taulukot `segmentStart`, `segmentEnd`, `segmentOffsets` ja `coords` tiedostossa [src/network.ts](src/network.ts).

### Kuljettu segmentti

Kulku.js:n segment analyst antaa kuljetusta segmentistä muistissa seuraavat tiedot, kun sille annetaan reitiksi segmentin alku- ja loppusolmu:

| Kenttä | Tyyppi | Yksikkö |
|---|---|---|
| `start.node` | tieverkkotiedoston solmu | |
| `start.timestamp` | `Date` | |
| `end.node` | tieverkkotiedoston solmu | |
| `end.timestamp` | `Date` | |
| `averageSpeed` | luku | m/s |

Puhelimen tietokantaan tallennetaan taulu `segment`, jossa yksi rivi on yksi kuljettu segmentti. Rivi viittaa tieverkon segmenttiin sarakkeiden `start_node` ja `end_node` kautta, ja kulkusuunta näkyy siitä, kumpi päätesolmu on alussa.

| Sarake | Tyyppi | Yksikkö | Lähde |
|---|---|---|---|
| `start_node` | tunniste | | kulku.js `start.node` |
| `end_node` | tunniste | | kulku.js `end.node` |
| `end_timestamp` | aikaleima | | kulku.js `end.timestamp` |
| `average_speed` | luku | m/s | kulku.js `averageSpeed` |
| `mode` | `walk`, `bicycle` tai `car` | | OpenTripPlannerin kulkutavat pienillä kirjaimilla |

## Jakso

Lähde: speksin päätös. Jakso on joukko peräkkäisiä segmenttejä, jotka kerätään yhteen siihen asti, kunnes segmentin nopeus on eri nopeusluokassa kuin jakso. Jakso tallennetaan, jos se kuljettiin vähintään kuudessa sekunnissa. Jaksoa ei tallenneta omana tietonaan, vaan sen segmentit tallennetaan yksitellen.

| Tieto | Arvo | Lähde |
|---|---|---|
| nopeusluokat | 3–6, 6–8, 8–12, 12–15, 15–18, 18–25, 25–30, 30–40, 40–50, 50–60, 60–70, 70–80, 80–100, 100–120, 120–140 ja yli 140 km/h | väriasteikon askeleet |
| pienin kesto | 6 s | käyttäjän päätös |
| pienin nopeus | 3 km/h | käyttäjän päätös |

Missä: tiedosto [src/jakso.ts](src/jakso.ts).

Kartan väriasteikko tiedostossa [app/map.ts](app/map.ts) käyttää samoja askeleita.

## Sujuvuus

Lähde: speksin päätös. Sujuvuus on saman segmentin ja kulkutavan `average_speed`-arvojen keskiarvo ja kulkukertojen määrä. Kartta piirtää sen segmentin alku- ja loppusolmun väliin. Segmentin kaksi kulkusuuntaa piirretään samalle viivalle, ja kartta piirtää ne siinä järjestyksessä, jossa niitä on viimeksi kuljettu, jolloin viimeksi kuljettu suunta on päällä. Järjestys tulee rivien aikajärjestyksestä, eikä sitä tallenneta kenttään. Käyttäjä 5.12.2026: "oletuksena kartalle piirretään viimeisin reitti päälle" ja "kirjoita, toteuta".

| Kenttä | Tyyppi | Yksikkö |
|---|---|---|
| avain | `start_node`, `end_node` ja `mode` | |
| `speed` | luku | m/s |
| `count` | kokonaisluku | |

Missä: tyyppi `FluencyEntry` tiedostossa [src/types.ts](src/types.ts) ja laskenta tiedostossa [src/fluency.ts](src/fluency.ts).

Kenttien nimet `speed` ja `count` tulevat maas-serveristä, joka laski saman `AVG(speed)` ja `COUNT(*)` taulusta `route`. Avoin: tyypin nimi `FluencyEntry` ei tule mistään lähteestä.

## Avoimet nimet ja arvot

Näille nimille ja arvoille ei ole lähdettä eikä käyttäjän päätöstä. Ne ovat avustajan valintoja, joita ei ole katselmoitu.

| Nimi tai arvo | Missä |
|---|---|
| tyypin nimi `KulkuSegment` | [src/kulku/way_traverser.ts](src/kulku/way_traverser.ts) rivi 40 |
| tyypin nimi `Fix` | [src/types.ts](src/types.ts) rivi 2 |
| tyypin `Fix` kentän nimi `timestamp` millisekunteina | [src/types.ts](src/types.ts) rivi 5 |
| tyypin nimi `Store` | [src/types.ts](src/types.ts) rivi 60 |
| tyypin nimi `Recorder` | [src/session.ts](src/session.ts) rivi 17 |
| tyypin nimi `FluencyEntry` | [src/types.ts](src/types.ts) rivi 48 |
| kartan `maxZoom: 16` funktiossa `fitBounds` | [app/map.ts](app/map.ts) rivi 84 |
| kartan alareunan tyhjä tila `bottom: 260` pikseliä funktiossa `fitBounds` | [app/map.ts](app/map.ts) rivi 84 |
| `GeolocateControl`-painikkeen asetukset `enableHighAccuracy: true` ja `trackUserLocation: true` | [app/map.ts](app/map.ts) rivi 107 |
| tieverkosta pois jätetyt `highway`-arvot `construction\|proposed\|abandoned\|razed\|bus_guideway\|raceway\|elevator\|platform\|corridor\|escape\|emergency_bay\|rest_area\|services` | [scripts/build-network.mjs](scripts/build-network.mjs) rivi 45 |
| pääsysuodatin `["access"!~"^(private\|no)$"]` | [scripts/build-network.mjs](scripts/build-network.mjs) rivit 79 ja 127 |
