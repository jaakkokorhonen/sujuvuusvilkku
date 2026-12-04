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
  class tieverkon_segmentti["segmentti tieverkossa"] {
    start_node
    end_node
    nodes
  }
  class segment["kuljettu segmentti, taulu segment"] {
    start_node
    end_node
    end_timestamp
    average_speed
    mode
  }
  tieverkon_segmentti --> node : start_node, end_node, nodes
  segment --> tieverkon_segmentti : start_node, end_node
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

## Segment

Lähde: kulku.js `segment`. Segmentti on tieverkon osa risteyssolmusta seuraavaan risteyssolmuun tai tien päähän. Se ei perustu OSM-tiehen, koska tie voi jatkua risteyksen yli, vaan se määräytyy alku- ja loppusolmustaan. Esimerkiksi Mechelininkadun 116 tietä muodostavat 202 segmenttiä. Speksissä segmentistä käytetään myös sanaa tienpätkä.

Segmentti esiintyy kahdessa osassa samalla nimellä ja samalla avaimella `start_node` ja `end_node`.

### Segmentti tieverkossa

Tämä on tieverkon rakennuksen tulos.

| Kenttä | Sisältö |
|---|---|
| `start_node` | risteyssolmu, josta segmentti alkaa |
| `end_node` | risteyssolmu tai tien pää, johon segmentti päättyy |
| `nodes` | segmentin solmut järjestyksessä alusta loppuun yhtenä listana, esimerkiksi `[25542890, 25542891, 25542895]` |

Pilkkomissääntö: tie katkaistaan jokaisessa solmussa, joka esiintyy useammassa tiessä, eli risteyksessä, sekä tien päässä.

Kulku.js saa reitiksi vain alku- ja loppusolmun. Kenttää `nodes` tarvitaan kartan piirtämiseen, koska OSM:n tie kulkee muotopisteidensä kautta ja 42 prosentissa segmenteistä on välisolmuja. Järjestys on listassa, joten erillistä järjestyssaraketta ei tarvita.

### Kuljettu segmentti

Kulku.js:n segment analyst antaa kuljetusta segmentistä muistissa seuraavat tiedot, kun sille annetaan reitiksi segmentin solmut:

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

Avoin: nopeusluokkien rajat ovat kahdessa paikassa, tiedostossa src/jakso.ts ja kartan väriasteikossa tiedostossa [app/map.ts](app/map.ts).

## Sujuvuus

Lähde: speksin päätös. Sujuvuus on saman segmentin ja kulkutavan `average_speed`-arvojen keskiarvo ja kulkukertojen määrä. Kartta piirtää sen segmentin alku- ja loppusolmun väliin.

| Kenttä | Tyyppi | Yksikkö |
|---|---|---|
| avain | `start_node`, `end_node` ja `mode` | |
| `meanSpeedMps` | luku | m/s |
| `count` | kokonaisluku | |

Missä: tyyppi `FluencyEntry` tiedostossa [src/types.ts](src/types.ts) ja laskenta tiedostossa [src/fluency.ts](src/fluency.ts).

Avoin: nimet `FluencyEntry`, `meanSpeedMps` ja `count` eivät tule mistään lähteestä. maas-server laski saman `AVG(speed)` ja `COUNT(*)` taulusta `route`.
