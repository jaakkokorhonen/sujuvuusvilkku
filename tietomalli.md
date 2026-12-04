# Tietomalli

Tämä dokumentti kuvaa Sujuvuusvilkun kaikki tietomallit käsite kerrallaan. Jokainen käsite määritellään vain tässä, ja muut dokumentit linkittävät tänne. Nimet otetaan sellaisinaan OSM:stä, kulku.js:stä tai vanhasta toteutuksesta. Nimi, jota mikään lähde ei anna, on merkitty avoimeksi.

Mallin päätökset ja käyttäjän sanat ovat tiedostossa [kayttotapaukset.md](kayttotapaukset.md), osiossa "Osuuksien muodostus tieosuuksista".

```mermaid
classDiagram
  class node {
    id
    lon
    lat
  }
  class way {
    id
    tags
  }
  class way_node {
    way_id
    seq
    node_id
  }
  class segment {
    start_node
    end_node
    end_timestamp
    average_speed
    mode
  }
  way "1" --> "*" way_node
  node "1" --> "*" way_node
  segment --> node : start_node
  segment --> node : end_node
```

## Solmu

Lähde: OSM `node`.

| Kenttä | Tyyppi | Yksikkö | Lähde |
|---|---|---|---|
| `id` | kokonaisluku | | OSM |
| `lon` | luku | astetta | OSM |
| `lat` | luku | astetta | OSM |

Missä:

- Tieverkkotiedoston taulu `node`.
- Muistissa `CompactNetwork`-rakenteen taulukot `nodeIds`, `lon` ja `lat` tiedostossa [src/network.ts](src/network.ts).

Avoin: `CompactNetwork` sisältää myös solmujen metrikoordinaatit `x` ja `y` vanhaa tunnistusta varten. Koodi ei enää käytä niitä.

## Tie

Lähde: OSM `way`. Tie kulkee solmujensa kautta järjestyksessä.

| Kenttä | Tyyppi | Lähde |
|---|---|---|
| `id` | kokonaisluku | OSM |
| `tags` | JSON-olio | OSM, esimerkiksi `highway`, `name` ja `oneway` |
| solmut | järjestetty lista solmujen tunnisteita | OSM |

Missä:

- Tieverkkotiedoston taulut `way` ja `way_node` eli `way_id`, `seq` ja `node_id`. Taulu `way_cell` on ruutuhakemisto tien hakuun alueelta.
- Muistissa `CompactNetwork`-rakenteen taulukot `wayIds`, `wayOffsets` ja `wayNodes`.
- Testeissä tyypit `Graph` ja `Way` tiedostossa [src/types.ts](src/types.ts).

Tieverkkotiedostosta puuttuu OSM:n `maxspeed`, koska tieverkon rakennus ei ota sitä mukaan.

## Risteys

Lähde: johdettu OSM:stä. Risteys on solmu, joka esiintyy useamman tien solmulistassa. Risteyksellä ei ole omaa taulua eikä tyyppiä.

## Tienpätkä

Lähde: johdettu OSM:stä. Tienpätkä on sama kuin segmentti, joka kuvataan alempana. Se on tien solmulistan osa risteyksestä seuraavaan risteykseen tai tien päähän. Yksi OSM-tie voi muodostaa useita tienpätkiä, koska tietä ei ole pilkottu OSM:ssä risteysten kohdalta. Esimerkiksi Mechelininkadun 116 tietä muodostavat 202 tienpätkää.

Tienpätkällä ei ole tunnistetta, taulua eikä tyyppiä. Se muodostetaan muistissa tiedostossa [src/kulku/way_traverser.ts](src/kulku/way_traverser.ts).

## GPS-piste

Lähde: kulku.js `fix`.

| Kenttä | Tyyppi | Lähde |
|---|---|---|
| `geometry.coordinates` | `[lon, lat]` | GeoJSON |
| `properties.timestamp` | `Date` | kulku.js |

Missä:

- Kulku.js:n tyyppi `KulkuFix` tiedostossa [src/kulku/fix.ts](src/kulku/fix.ts).
- Sovelluksen tyyppi `Fix` tiedostossa [src/types.ts](src/types.ts) eli `lon`, `lat` ja `t` millisekunteina. Se muunnetaan kulku.js:n muotoon funktiolla `toKulkuFix`.

GPS-pisteitä ei tallenneta.

Avoin: sovelluksen tyypin nimi `Fix` ja kenttä `t` eivät tule kulku.js:stä.

## Kulku.js:n tulos

Lähde: kulku.js `createSegmentAnalyst` ja `analyseSegments`. Tulos on yksi kulku.js:lle annetun viivan peräkkäisten pisteiden väli.

| Kenttä | Tyyppi | Yksikkö | Lähde |
|---|---|---|---|
| `start.node` | GeoJSON-piste | | kulku.js `PassedNode` |
| `start.timestamp` | `Date` | | kulku.js |
| `end.node` | GeoJSON-piste | | kulku.js |
| `end.timestamp` | `Date` | | kulku.js |
| `averageSpeed` | luku | m/s | kulku.js `calculateAverageSpeed` |

Missä: kulku.js:n tyypit `SegmentAnalysis` ja `PassedNode` tiedostoissa [src/kulku/segment_analyst.ts](src/kulku/segment_analyst.ts) ja [src/kulku/linestring_traverser.ts](src/kulku/linestring_traverser.ts).

Avoin: tienpätkien tunnistus muuntaa tuloksen omaan tyyppiinsä `WaySegment`, jossa on lisäksi `way` ja jossa solmu on tieverkkotiedoston tunniste. Tyyppien nimet `WaySegment` ja `PassedWayNode` eivät tule kulku.js:stä.

## Segment

Lähde: kulku.js `segment`. Segmentti on tieverkon osa risteyssolmusta seuraavaan risteyssolmuun. Se ei perustu OSM-wayhin, koska way voi jatkua risteyksen yli, vaan se määräytyy alku- ja loppusolmustaan. Yksi tallennettu rivi on yksi segmentti.

| Sarake | Tyyppi | Yksikkö | Lähde |
|---|---|---|---|
| `start_node` | tunniste | | kulku.js `start.node`, tieverkkotiedoston solmu |
| `end_node` | tunniste | | kulku.js `end.node`, tieverkkotiedoston solmu |
| `end_timestamp` | aikaleima | | kulku.js `end.timestamp` |
| `average_speed` | luku | m/s | kulku.js `averageSpeed` |
| `mode` | `walk`, `bicycle` tai `car` | | OpenTripPlannerin kulkutavat pienillä kirjaimilla |

Missä: puhelimen tietokannan taulu `segment`. Koodi käyttää vielä vanhaa mallia, eli tyyppiä `Interval` ja taulua `interval` kentällä `way`.

Avoin: jos samojen kahden risteyksen välillä kulkee kaksi eri tietä, alku- ja loppusolmu eivät erota niitä.

## Jakso

Lähde: speksin päätös. Jakso on joukko peräkkäisiä segmenttejä, jotka kerätään yhteen siihen asti, kunnes segmentin nopeus on eri nopeusluokassa kuin jakso. Jakso tallennetaan, jos se kuljettiin vähintään kuudessa sekunnissa. Jaksoa ei tallenneta omana tietonaan, vaan sen segmentit tallennetaan yksitellen.

| Tieto | Arvo | Lähde |
|---|---|---|
| nopeusluokat | 3–6, 6–8, 8–12, 12–15, 15–18, 18–25, 25–30, 30–40, 40–50, 50–60, 60–70, 70–80, 80–100, 100–120, 120–140 ja yli 140 km/h | väriasteikon askeleet |
| pienin kesto | 6 s | käyttäjän päätös |
| pienin nopeus | 3 km/h | käyttäjän päätös |

Missä: tiedosto [src/jakso.ts](src/jakso.ts).

Avoin: nopeusluokkien rajat ovat kahdessa paikassa, tiedostossa src/jakso.ts ja kartan väriasteikossa tiedostossa [app/map.ts](app/map.ts).

## Sujuvuus

Lähde: speksin päätös. Sujuvuus on saman segmentin ja kulkutavan rivien `average_speed`-arvojen keskiarvo ja rivien määrä. Kartta piirtää sen segmentin alku- ja loppusolmun väliin.

| Kenttä | Tyyppi | Yksikkö |
|---|---|---|
| avain | `start_node`, `end_node` ja `mode` | |
| `meanSpeedMps` | luku | m/s |
| `count` | kokonaisluku | |

Missä: tyyppi `FluencyEntry` tiedostossa [src/types.ts](src/types.ts) ja laskenta tiedostossa [src/fluency.ts](src/fluency.ts).

Avoin: nimet `FluencyEntry`, `meanSpeedMps` ja `count` eivät tule mistään lähteestä. maas-server laski saman `AVG(speed)` ja `COUNT(*)` taulusta `route`.
