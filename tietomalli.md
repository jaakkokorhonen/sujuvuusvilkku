---
title: "Tietomalli"
tags:
  - general
category: sujuvuusvilkku
type: guide
status: draft
version: "1.8"
review_owner: jaakkokorhonen
review_interval_days: 90
last_reviewed: "2026-12-07"
next_review: "2027-03-07"
changelog:
  - date: "2026-12-13"
    change: Lähteiden yhteensopivuus mitattuna ja avoimet lähdekysymykset ehdotuksina
  - date: "2026-12-13"
    change: Reunapolygonin tasapelin lähdejärjestys
  - date: "2026-12-07"
    change: Frontmatter lisätty
  - date: "2026-12-09"
    change: Rakennuksen kutsu- ja taulumalli DOT-suunnitelmana
  - date: "2026-12-12"
    change: Kutsu- ja taulumallista poistettu kolme kaarta päätösten a338e97 ja 7899464 mukaan
  - date: "2026-12-13"
    change: Päätökset 12.12.2026, reunapolygonin äänestys ja oletusleveys, viivan tasoitus, pintakerros, pistoke, liikenneympyrä ja dismount, testit elementeittäin
  - date: "2026-12-13"
    change: Kutsu- ja taulumallin suunnitelma vain speksissä, generoi-dot lukee sen tietomalli.md:stä
  - date: "2026-12-13"
    change: Kutsu- ja taulumallin riviviitteet ja järjestysnumerot nykyisestä koodista
  - date: "2026-12-13"
    change: Kutsu- ja taulumallin suunnitelma piirrettynä kuvana DOT-lohkon yläpuolella
  - date: "2026-12-13"
    change: Kutsu- ja taulumallin kuvan alle ryhmävärien selite
classification: public
---

# Tietomalli

Tämä dokumentti kuvaa Sujuvuusvilkun kaikki tietomallit käsite kerrallaan. Jokainen käsite määritellään vain tässä, ja muut dokumentit linkittävät tänne. Nimet otetaan sellaisinaan OSM:stä, kulku.js:stä tai vanhasta toteutuksesta. Nimi, jota mikään lähde ei anna, on merkitty avoimeksi.

Mallin päätökset ovat tiedostossa [kayttotapaukset.md](kayttotapaukset.md), osiossa "Osuuksien muodostus segmenteistä".

```mermaid
classDiagram
  class node["solmu, OSM"] {
    id
  }
  class tieverkon_segmentti["segmentti tieverkossa"] {
    start_node
    end_node
    geometry
    tags
    nopeusrajoitus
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

**Käyttäjän polku.** [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin
.
**Standardi.** OSM-tietomallin elementti node, [OSM Wiki, Node](https://wiki.openstreetmap.org/wiki/Node).

**Käyttötarkoitus.** Segmentin päätesolmu ja kuljetun segmentin avain.

**Historia.** Solmulle ei ole kirjattu omaa päätöspäivää. Geometrian muoto päätettiin 5.12.2026.

Lähde: OSM `node`.

| Kenttä | Tyyppi | Yksikkö | Lähde | Käyttäjän polku |
|---|---|---|---|---|
| `id` | kokonaisluku | | OSM | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin |
| `lon` | luku | astetta | OSM | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin; [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `lat` | luku | astetta | OSM | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin; [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |

Sovelluksen tieverkkotiedostossa ei ole solmutaulua. Solmun tunniste esiintyy vain segmentin päätesolmuna sarakkeissa `start_node` ja `end_node`, ja solmun koordinaatit ovat segmentin geometriassa. Päätesolmut pidetään OSM-tunnisteina, koska puhelimeen tallennetut kuljetut segmentit viittaavat niihin, tunniste pysyy samana tieverkon uudelleenrakennuksessa ja risteys tunnistetaan segmenttien yhteisestä tunnisteesta. Välisolmujen tunnisteita ei tallenneta, koska niitä tarvittiin vain piirtämiseen.

Missä:

- Tieverkon rakennus, Rust-ohjelma `tieverkko/`, lukee solmut OSM-datasta lähdetietokannasta, jonka `tieverkko/src/lahteet.rs` lukee muistiin.
- Muistissa `CompactNetwork`-rakenteen päätesolmujen taulukot `nodeIds`, `lon` ja `lat` tiedostossa [src/network.ts](src/network.ts). Koordinaatit otetaan segmentin ensimmäisestä tai viimeisestä pisteestä.

## Tie

**Käyttäjän polku.** [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus, välillisesti segmenttien kautta. Kenttä `id` on ei polkua.
.
**Standardi.** OSM-tietomallin elementti way, [OSM Wiki, Way](https://wiki.openstreetmap.org/wiki/Way).

**Käyttötarkoitus.** Segmenttien lähde tieverkon rakennuksessa.

**Historia.** Tien `highway`-arvo kenttään `tags` 5.12.2026.

Lähde: OSM `way`. Tie kulkee solmujensa kautta järjestyksessä.

| Kenttä | Tyyppi | Lähde | Käyttäjän polku |
|---|---|---|---|
| `id` | kokonaisluku | OSM | ei polkua |
| `tags` | JSON-olio | OSM, esimerkiksi `highway`, `name` ja `oneway` | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| solmut | järjestetty lista solmujen tunnisteita | OSM | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |

Missä:

- Tieverkon rakennus, Rust-ohjelma `tieverkko/`, lukee tiet OSM-datasta ja pilkkoo ne segmenteiksi. Sovelluksen tieverkkotiedostossa teitä ei ole.

Sovelluksen tieverkkotiedostoon tallennetaan tien `highway`-tagin arvo segmentin kenttään `tags`, katso Segmentti tieverkossa ja Tagit.

## Risteys

**Käyttäjän polku.** [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus; [Tallennus](kayttajapolut.md#tallennus), jakson keruu ja tallennus
.
**Standardi.** Ei tunnettua standardia. Risteys johdetaan OSM-tietomallista.

**Käyttötarkoitus.** Segmentin rajat ja jakson peräkkäisten segmenttien liitos.

**Historia.** Renkaiden ja silmukoiden katkaisu 5.12.2026.

Lähde: johdettu OSM:stä. Risteys on solmu, joka esiintyy useamman tien solmulistassa tai saman tien solmulistassa kahdesti. Suljetun tien viimeinen solmu on sama kuin ensimmäinen, eikä sitä lasketa toiseen kertaan. Toinen ehto koskee tietä, joka palaa omaan välisolmuunsa, esimerkiksi ajouran kääntölenkkiä, ja ilman sitä tieverkkoon tuli segmenttejä, joiden alku- ja loppusolmu ovat samat: 26 Uudenmaan ja Varsinais-Suomen alueilla ja 8 Rovaniemellä, esimerkkinä OSM-tie 32654393. Risteyksellä ei ole omaa taulua eikä tyyppiä.

**Katso myös.** Osio [Poikkileikkaus risteävällä ajoradalla](#poikkileikkaus-risteävällä-ajoradalla): päätös 13.12.2026, sillat ja rampit eivät ole risteyksiä, ja päätös 13.12.2026, liikenneympyrä on tavallinen tasoristeys.

## GPS-piste

**Käyttäjän polku.** [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus; [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana
.
**Standardi.** GeoJSON, kulku.js:n `fix`.

**Käyttötarkoitus.** Tunnistimen syöte, josta kuljetut segmentit lasketaan.

**Historia.** GPS-pisteet raakadatana 5.12.2026.

Lähde: kulku.js `fix`.

| Kenttä | Tyyppi | Lähde | Käyttäjän polku |
|---|---|---|---|
| `geometry.coordinates` | `[lon, lat]` | GeoJSON | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `properties.timestamp` | `Date` | kulku.js | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |

Missä:

- Kulku.js:n tyyppi `KulkuFix` tiedostossa [src/kulku/fix.ts](src/kulku/fix.ts).
- Sovelluksen tyyppi `Fix` tiedostossa [src/types.ts](src/types.ts) eli `lon`, `lat` ja `timestamp` millisekunteina. Se muunnetaan kulku.js:n muotoon funktiolla `toKulkuFix`.

GPS-pisteet tallennetaan raakadatana, katso osio Raakadata.

Avoin: sovelluksen tyypin nimi `Fix` ei tule kulku.js:stä.

## Segment

**Käyttäjän polku.** [Käyttöönotto](kayttajapolut.md#käyttöönotto), tieverkon lataus käynnistyksessä; [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin; [Datan poisto](kayttajapolut.md#datan-poisto), poisto
.
**Standardi.** Ei tunnettua standardia. Nimi on kulku.js:n `segment`.

**Käyttötarkoitus.** Sujuvuuden yksikkö risteyksestä seuraavaan.

**Historia.** Renkaat ja silmukat 5.12.2026, taajaman katkaisu ja postinumerorajan solmu 6.12.2026, rajakohta ennen pyöristystä 7.12.2026.

Lähde: kulku.js `segment`. Segmentti on tieverkon osa risteyssolmusta seuraavaan risteyssolmuun tai tien päähän. Se ei perustu OSM-tiehen, koska tie voi jatkua risteyksen yli, vaan se määräytyy alku- ja loppusolmustaan. Esimerkiksi Mechelininkadun 116 tietä muodostavat 202 segmenttiä. Speksissä segmentistä käytetään myös sanaa tienpätkä.

Segmentti esiintyy kahdessa osassa samalla nimellä ja samalla avaimella `start_node` ja `end_node`.

### Segmentti tieverkossa

**Käyttäjän polku.** [Käyttöönotto](kayttajapolut.md#käyttöönotto), tieverkon lataus käynnistyksessä; [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin
.
**Standardi.** Kenttä `geometry` noudattaa OSM:n koordinaattitarkkuutta 1e-7 astetta, kenttä `tags` OSM:n [Key:highway](https://wiki.openstreetmap.org/wiki/Key:highway)-arvoja ja kenttä `nopeusrajoitus` Digiroadin Tietolajien kuvauksen 2/2026 lukua 4.4.1.

**Käyttötarkoitus.** Kartan piirto, lähimmän segmentin valinta ja kuljetun rivin valinta liikkumismuodon mukaan.

**Historia.** Kenttä `tags` ja geometrian muoto 5.12.2026, taajama-tagi, yksityistie ja postinumerorajan katkaisu 6.12.2026, rajakohta 7.12.2026.

Tämä on tieverkon rakennuksen tulos.

| Kenttä | Sisältö | Käyttäjän polku |
|---|---|---|
| `start_node` | risteyssolmu, josta segmentti alkaa | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin |
| `end_node` | risteyssolmu tai tien pää, johon segmentti päättyy | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin |
| `geometry` | segmentin koordinaatit järjestyksessä alusta loppuun | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin |
| `tags` | pilkuin erotettu lista: ensin segmentin tagi osion Tagit taulukosta, esimerkiksi `tertiary`, `footway` tai `shoulder`, ja sen jälkeen segmentin liikkumismuodot `car`, `bicycle`, `walk` ja `running` osioiden Segmenttien rakennussäännöt ja Liikkumismuodot tageista mukaan, esimerkiksi `residential,car` ja `footway,walk,running`. Rivillä on yhden kulkutaparyhmän liikkumismuodot, katso osio Kulkutapojen sivuttainen sijainti. **Päätös 5.12.2026.** Kentän `tags` listaan lisätään segmentin liikkumismuodot `bicycle`, `walk` ja `running`. **Peruste.** Sama tagi voi sallia eri liikkumismuodot muiden OSM-tagien mukaan, esimerkiksi `cycleway` ilman `foot`-tagia ja `foot=yes`, ja tieverkkoa parannetaan palautteen perusteella rakennuksessa ilman sovelluksen muutosta. Tieverkon rakennus ottaa arvon OSM-tien `highway`-tagista, pientaresegmentti saa arvon `shoulder`. Arvon `private` funktio `tag_of` antaa, kun tiellä on `access=private`. `access=private` ei estä mitään liikkumismuotoa. **Päätös 6.12.2026.** Yksityinen tie on mukana kaikille liikkumismuodoille. **Peruste.** Suomessa yksityisellä tiellä saa kulkea jokamiehenoikeudella, ja omistajan laskutusoikeus ei estä kulkua. **Päätös 6.12.2026.** Aidattuja alueita, `barrier=fence`, ja teollisuusalueita ei käsitellä erikseen. **Peruste.** Käyttäjän sanoin "ei me ohjata käyttäjiä minnekään", joten pääsyrajoituksilla ei ole tieverkossa merkitystä. Katso osio Tieverkon sallitut tiet ja pääsysuodatin. **Päätös 5.12.2026.** Kenttä `tags` lisätään segmentti tieverkossa -rakenteen alle, ja tagi kirjoitetaan arvona `tertiary` ilman avainta `highway`. **Peruste.** Arvo `tertiary` sisältää saman tietoarvon. Jos segmentin keskipiste on Digiroadin taajama-alueella, listan loppuun lisätään `taajama`, esimerkiksi `residential,car,bicycle,walk,running,taajama`. **Päätös 6.12.2026.** Taajama-alueella olevalle segmentille lisätään kenttään `tags` sana `taajama`. **Peruste.** Käyttäjä pyysi tagia, josta selviää, että segmentti on taajamassa. Taajama-alue on sama kuin oletusnopeusrajoituksessa, katso Nopeusrajoitus. Kadun nimi lisätään listaan kunnan kielellä muodossa `name:<kieli>:<nimi>`, kaksikielisessä kunnassa molemmat nimet enemmistön kieli ensin, asetus 1385/2022, Ahvenanmaalla vain ruotsiksi; käyttäjä 9.12.2026. | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus, kuljettu rivi valitaan liikkumismuodon mukaan; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin |
| `nopeusrajoitus` | nopeusrajoitus km/h, Digiroadin `ARVO`. Tyhjä, jos Digiroadissa ei ole rajoitusta. | [Autoilun nopeusnäyttö](kayttajapolut.md#autoilun-nopeusnäyttö), nopeusrajoitusnäyttö |

Pilkkomissääntö: tie katkaistaan jokaisessa solmussa, joka esiintyy useammassa tiessä, eli risteyksessä, sekä tien päässä. Renkaat ja silmukat: segmentti, jolla on samat päätesolmut kuin toisella segmentillä, katkaistaan välisolmusta, joka on lähimpänä segmentin pituuden puoliväliä. Silmukka eli segmentti, joka alkaa ja päättyy samaan solmuun, katkaistaan kahdesta välisolmusta, jotka ovat lähimpänä pituuden kolmannesta ja kahta kolmannesta, kolmeksi osaksi. Suorat kahden solmun segmentit jäävät ennalleen, koska samojen solmujen välinen suora on sama viiva. Taajama-alueella oleva yli 200 metrin segmentti katkaistaan OSM-välisolmuista noin 200 metrin välein. Osien tavoitemäärä on pituus jaettuna 200:lla ylöspäin pyöristettynä, ja kukin katkaisukohta on välisolmu, joka on lähimpänä tasavälein jaettua kohtaa. Jos osa on tämän jälkeen yli 200 m, tai segmentillä ei ole välisolmuja, se jaetaan tasan: yli 200 m kahteen, yli 300 m kolmeen, yli 400 m neljään, yli 500 m viiteen, yli 800 m kuuteen ja yli 1000 m noin 200 metrin osiin. Tasajaon solmu on negatiivinen luku, joka lasketaan osan päätesolmuista ja kohdan järjestysnumerosta, joten molemmat ajosuunnat saavat saman solmun. **Päätös 6.12.2026.** Välisolmuista katkaisun jälkeen jäljelle jääneet taajaman yli 200 m segmentit jaetaan tasan. **Peruste.** Katkaisun jälkeen taajamaan jäi 3 141 yli 200 metrin segmenttiä, joista 1 677 ilman välisolmuja. Osat perivät segmentin tagit ja nopeusrajoituksen. **Päätös 6.12.2026.** Taajaman pitkät segmentit katkaistaan OSM-välisolmuista noin 200 metrin välein. **Peruste.** Käyttäjän mukaan sovellus ei pysty käsittelemään pitkiä segmenttejä. Välisolmut ovat parempia kuin keksityt solmut, koska katkaisukohdalla on oikea OSM-solmu. Taajaman ulkopuolella segmenttejä ei katkaista. Postinumeroalueen rajan ylittävä segmentti katkaistaan rajalla, ja kukin osa tallentuu vain sen alueen tiedostoon, jonka sisällä osan keskipiste on. Rajakohdan solmu on negatiivinen luku, joka lasketaan segmentin päätesolmuista ja rajapisteen tallennetusta koordinaatista, joten molemmat ajosuunnat ja molemmat alueet saavat saman solmun. Tutkittujen alueiden ulkopuolelle jäävä osa jätetään pois. **Päätös 6.12.2026.** Segmentit katkaistaan postinumeroalueen rajalla, ja rajalle tulee solmu. **Peruste.** Käyttäjän sanoin "siinä pitää olla node postinumeroalueen rajalla joka segmentissä tietenkin". Sama segmentti ei enää toistu kahdessa aluetiedostossa. Rajakohta lasketaan tarkasta viivasta, ja geometria pyöristetään 1e-7 asteeseen vasta tallennettaessa. **Päätös 7.12.2026.** Rajakohta lasketaan ennen pyöristystä. **Peruste.** Käyttäjä hyväksyi ehdotuksen sanoin "tee ehdotukset 1–4". Pyöristys tehdään vain kerran, ja ero aiempaan, pyöristetystä viivasta laskettuun rajakohtaan on alle metrin, esimerkiksi alueen 00430 pyörätiellä pituuspiirillä 24.9059512 eikä 24.9059506. **Päätös 5.12.2026.** Renkaat ja silmukat katkaistaan tieverkon rakennuksessa renkaan tai silmukan puoliväliä lähimpänä olevasta solmusta, ja silmukat katkaistaan kahdesta kohdasta.

`start_node` ja `end_node` ovat OSM-solmujen tunnisteita. `geometry` on BLOB, jossa jokainen piste on kaksi little-endian Int32-lukua järjestyksessä pituusaste ja leveysaste, kiintopisteenä 1e-7 astetta. Ensimmäinen piste on alkusolmu ja viimeinen loppusolmu. Tarkkuus on sama, jolla OSM tallentaa solmun koordinaatit, katso [OSM Wiki, Node, Structure](https://wiki.openstreetmap.org/wiki/Node#Structure). Lähde on OSM-otteen solmujen koordinaatit. **Päätös 5.12.2026.** Geometria tiivistetään tähän muotoon.

Kulku.js saa reitiksi vain alku- ja loppusolmun. Kenttää `geometry` tarvitaan kartan piirtämiseen ja lähimmän segmentin valintaan, koska OSM:n tie kulkee muotopisteidensä kautta ja 42 prosentissa segmenteistä on välisolmuja. Järjestys on geometriassa, joten erillistä järjestyssaraketta ei tarvita.

Missä: tieverkkotiedoston taulu `segment` ja muistissa `CompactNetwork`-rakenteen taulukot `segmentStart`, `segmentEnd`, `segmentOffsets` ja `coords` tiedostossa [src/network.ts](src/network.ts). Kuljettu segmentti valitaan solmuparin riveistä sen mukaan, onko kuljettu liikkumismuoto rivin `tags`-listassa. Kun kadulla on `sidewalk=both`, kadun molempien puolten jalkakäytävät ovat samalla solmuparilla, ja kartta piirtää tallennetun nopeuden ensimmäiselle niistä, joten nopeus voi näkyä kadun toisella puolella. Neljän kunnan tieverkossa tällaisia solmupareja on 316 yhdeksälläkymmenellä tiellä. **Päätös 5.12.2026.** Nopeuden näkyminen kadun toisella puolella hyväksytään, koska sillä ei ole väliä.

#### Tagit

**Käyttäjän polku.** Liikkumismuotojen tagit `car`, `bicycle`, `walk` ja `running`: [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus. Tien tyyppitagit, tagi `taajama` ja näyttömuodot ovat ei polkua, koska mikään polku ei näytä tagia käyttäjälle.
.
**Standardi.** OSM [Key:highway](https://wiki.openstreetmap.org/wiki/Key:highway) ja [Key:shoulder](https://wiki.openstreetmap.org/wiki/Key:shoulder), tieliikennelaki 729/2018 2 § ja Digiroadin toiminnallinen luokka. Savon sanoille ei tunnettua standardia.

**Käyttötarkoitus.** Kentän `tags` arvot ja niiden näyttömuoto käyttäjän kielellä.

**Historia.** Taulukko, kielet ja lisätagit 5.12.2026.

Lähde: käyttäjän päätökset 5.12.2026. **Päätös 5.12.2026.** Tagit sallitaan suomeksi, englanniksi ja ruotsiksi sekä savoksi ja espanjaksi. Merkkejä å, ä ja ö vältetään. Sanan yksityistie savonkielinen vastine on yksityenen. Tagin näyttömuoto kirjataan taulukkoon, ja taulukko lisätään tietomalliin.

Tagi sallitaan millä tahansa viidestä kielestä, ja kunkin rivin tagit tarkoittavat samaa. Tagissa ei ole merkkejä å, ä ja ö eikä aksentteja: ä → a, ö → o, å → a, í → i ja é → e, ja välilyönnin tilalla on alaviiva. Näyttömuoto on sama sana oikeinkirjoitettuna, ja sovellus näyttää sen käyttäjän kielellä. Taulukon solussa on ensin tagi ja sen jälkeen näyttömuoto. **Päätös 5.12.2026.** Tagit ja näyttömuodot ovat samassa taulukossa.

| englanniksi | suomeksi | ruotsiksi | espanjaksi | savoksi |
|---|---|---|---|---|
| `motorway` Motorway | `moottoritie` Moottoritie | `motorvag` Motorväg | `autopista` Autopista | `moottoritia` Moottoritiä |
| `trunk` Trunk road | `valtatie` Valtatie | `riksvag` Riksväg | `autovia` Autovía | `valtatia` Valtatiä |
| `primary` Primary road | `kantatie` Kantatie | `stamvag` Stamväg | `primaria` Primaria | `kantatia` Kantatiä |
| `secondary` Secondary road | `seututie` Seututie | `regional_vag` Regional väg | `secundaria` Secundaria | `seututia` Seututiä |
| `tertiary` Tertiary road | `yhdystie` Yhdystie | `forbindelsevag` Förbindelseväg | `terciaria` Terciaria | `yhdystia` Yhdystiä |
| `unclassified` Unclassified road | `muu_tie` Muu tie | `ovrig_vag` Övrig väg | `sin_clasificar` Sin clasificar | `muu_tia` Muu tiä |
| `residential` Residential road | `liityntakatu` Liityntäkatu | `anslutningsgata` Anslutningsgata | `residencial` Residencial | `liityntakatu` Liityntäkatu |
| `living_street` Living street | `pihakatu` Pihakatu | `gardsgata` Gårdsgata | `calle_de_convivencia` Calle de convivencia | `pihakatu` Pihakatu |
| `pedestrian` Pedestrian street | `kavelykatu` Kävelykatu | `gagata` Gågata | `via_peatonal` Vía peatonal | `kavelykatu` Kävelykatu |
| `footway` Footway | `jalkakaytava` Jalkakäytävä | `gangbana` Gångbana | `senda_a_pie` Senda a pie | `jalakakaytava` Jalakakäytävä |
| `cycleway` Cycleway | `pyoratie` Pyörätie | `cykelbana` Cykelbana | `ciclovia` Ciclovía | `pyoratia` Pyörätiä |
| `road` Road | `tie` Tie | `vag` Väg | `carretera` Carretera | `tia` Tiä |
| `path` Path | `polku` Polku | `stig` Stig | `sendero` Sendero | `poloku` Poloku |
| `shoulder` Shoulder | `piennar` Piennar | `vagren` Vägren | `arcen` Arcén | `piennar` Piennar |
| `private` Private road | `yksityistie` Yksityistie | `enskild_vag` Enskild väg | `privado` Privado | `yksityenen` Yksityenen |
| `service` Service road | `pihatie` Pihatie | `servicevag` Serviceväg | `servicio` Servicio | `pihatia` Pihatiä |
| `track` Track | `ajopolku` Ajopolku | `korstig` Körstig | `pista` Pista | `ajopoloku` Ajopoloku |
| `steps` Steps | `portaat` Portaat | `trappa` Trappa | `escalera` Escalera | `portaat` Portaat |
| `bridleway` Bridleway | `ratsastustie` Ratsastustie | `ridvag` Ridväg | `via_ecuestre` Vía ecuestre | `ratsastustia` Ratsastustiä |
| `busway` Busway | `bussitie` Bussitie | `bussvag` Bussväg | `via_de_autobus` Vía de autobús | `bussitia` Bussitiä |
| `via_ferrata` Via ferrata | `via_ferrata` Via ferrata | `via_ferrata` Via ferrata | `via_ferrata` Vía ferrata | `via_ferrata` Via ferrata |
| `motorway_link` Motorway link | `moottoritien_ramppi` Moottoritien ramppi | `motorvagsramp` Motorvägsramp | `enlace_autopista` Enlace autopista | `moottoritian_ramppi` Moottoritiän ramppi |
| `trunk_link` Trunk link | `valtatien_ramppi` Valtatien ramppi | `riksvagsramp` Riksvägsramp | `enlace_autovia` Enlace autovía | `valtatian_ramppi` Valtatiän ramppi |
| `primary_link` Primary link | `kantatien_ramppi` Kantatien ramppi | `stamvagsramp` Stamvägsramp | `enlace_primaria` Enlace primaria | `kantatian_ramppi` Kantatiän ramppi |
| `secondary_link` Secondary link | `seututien_ramppi` Seututien ramppi | `regionalvagsramp` Regionalvägsramp | `enlace_secundaria` Enlace secundaria | `seututian_ramppi` Seututiän ramppi |
| `tertiary_link` Tertiary link | `yhdystien_ramppi` Yhdystien ramppi | `forbindelsevagsramp` Förbindelsevägsramp | `enlace_terciaria` Enlace terciaria | `yhdystian_ramppi` Yhdystiän ramppi |
| `cycle_lane` Cycle lane | `pyorakaista` Pyöräkaista | `cykelfalt` Cykelfält | `carril_bici` Carril bici | `pyorakaesta` Pyöräkaesta |
| `crossing` Crossing | `suojatie` Suojatie | `overgangsstalle` Övergångsställe | `paso_de_peatones` Paso de peatones | `suojatia` Suojatiä |
| `car` Car | `autoilu` Autoilu | `bilkorning` Bilkörning | `coche` Coche | `autoelu` Autoelu |
| `bicycle` Cycling | `pyoraily` Pyöräily | `cykling` Cykling | `bicicleta` Bicicleta | `pyoraely` Pyöräely |
| `walk` Walking | `kavely` Kävely | `gang` Gång | `a_pie` A pie | `kavely` Kävely |
| `running` Running | `juoksu` Juoksu | `lopning` Löpning | `carrera` Carrera | `juoksu` Juoksu |

Lähteet:

- Englanti: OSM:n `highway`-arvot, https://wiki.openstreetmap.org/wiki/Key:highway, ja avain `shoulder`, https://wiki.openstreetmap.org/wiki/Key:shoulder. `private` on OSM:ssä `access=private`, ja `tag_of` antaa sen jokaiselle sellaiselle tielle.
- Suomi ja ruotsi: tieliikennelaki 729/2018 2 § suomeksi ja ruotsiksi: moottoritie, pihakatu, kävelykatu, jalkakäytävä, pyörätie, piennar, tie ja yksityinen tie. Laki 503/2005 4 § ruotsiksi: "riksvägar, stamvägar, regionala vägar eller förbindelsevägar". OSM Fi:Key:highway: valtatie, kantatie, seututie, yhdystie ja "muu tieverkkoon kuuluva tie". Digiroadin toiminnallinen luokka 5 Liityntäkatu, Anslutningsgata, Tietolajien kuvaus 2/2026 s. 16–17 ja Beskrivning av dataslag 2/2026. Polku-tagin peruste on, että OSM sisältää yleensä myös puistojen polut.
- Espanja: OSM ES:Key:highway, taulukko Viales, ja ES:Key:shoulder.
- Savo: `yksityenen` on käyttäjän sana. Muut savon sanat ovat avustajan ehdotuksia ilman lähdettä, ja taulukko on hyväksytty. **Päätös 5.12.2026.** Savon taulukko on hyväksytty.
- Lisätagit. **Päätös 5.12.2026.** Kaikki lisätagit lisätään. Lähteet: OSM Fi:Key:highway: "portaat", "liikennemerkillä osoitettu ratsastustie", "yksinomaan linja-autoliikenteelle osoitettu tie", "liikennemerkillä osoitetun moottoritien ramppi", "valtatien ramppi", "kantatien ramppi", "seututien ramppi", "yhdystien ramppi" ja `service` "autoiluun tarkoitettu pihaan, liikkeeseen tai pysäköinti- tai teollisuusalueelle" johtava tie. Digiroadin toiminnallinen luokka 7 Ajopolku, Körstig, vastineena arvolle `track`. Tieliikennelaki 2 § 10 kohta pyöräkaista, cykelfält, ja 8 kohta suojatie, övergångsställe. OSM ES:Key:highway, Viales: servicio, pista, escalera, vía ecuestre, enlace autopista, enlace autovía, enlace primaria ja enlace secundaria. Avustajan ehdotuksia ilman lähdettä: tagit `cycle_lane` ja `crossing`, joille OSM:ssä ei ole `highway`-arvoa viivana, pihatie, bussitie, ruotsin serviceväg, trappa, ridväg, bussväg ja ramppien nimet, espanjan vía de autobús, vía ferrata, enlace terciaria, carril bici ja paso de peatones, savon sanat sekä englanninkieliset näyttömuodot.
- Liikkumismuotojen tagit `car`, `bicycle`, `walk` ja `running` ovat kentän `tags` listassa segmentin tagin jälkeen. **Päätös 5.12.2026.** Uudet liikkumismuotojen tagit lisätään taulukkoon, ja taulukkoon liitetään kommentti, että tageja sopii keksiä lisää. Englanninkieliset tagit ovat tieverkon rakennuksen nimet. Muiden kielten sanat ja näyttömuodot ovat avustajan ehdotuksia ilman lähdettä.
- Tageja sopii keksiä lisää. **Päätös 5.12.2026.**
- Avustajan ehdotuksia, jotka käyttäjä hyväksyi samalla: `muu_tie`, `ovrig_vag`, `liityntakatu` vastineena arvolle `residential`, `stig`, `privado` ja englanninkieliset näyttömuodot.

#### Nopeusrajoitus

**Käyttäjän polku.** [Autoilun nopeusnäyttö](kayttajapolut.md#autoilun-nopeusnäyttö), nopeusrajoitusnäyttö.
.
**Standardi.** Digiroad, Tietolajien kuvaus 2/2026 luku 4.4.1, ja tieliikennelaki 729/2018 9 § ja 43 §.

**Käyttötarkoitus.** Nopeusrajoituksen näyttö autoilussa.

**Historia.** Digiroad masterina, oletusrajoitus, pihakatu ja nopeusrajoitusalue 5.12.2026.

Lähde: käyttäjän päätökset 5.12.2026, issue 25. **Päätös 5.12.2026.** Nopeusrajoitus on segmentin parametri segmentti tieverkossa -rakenteessa, eikä Digiroadille tehdä omaa taulua. **Peruste.** Segmentit vastaavat Digiroadiin kirjattuja nopeusrajoituksia, ja ajoteillä on suunta. Nopeusrajoitus on segmentin kenttä `nopeusrajoitus`, ja se liitetään segmenttiin tieverkon rakennuksessa Digiroadin kentästä `ARVO`. Puhelimeen ei tuoda Digiroadin linkkejä.

Oletusrajoitus: jos Digiroadissa ei ole segmentille rajoitusta, ajoneuvotien segmentti saa arvon 50 taajama-alueella ja 80 sen ulkopuolella. Lähde: tieliikennelaki 729/2018 9 §, "Taajamassa ajoneuvon ja raitiovaunun suurin sallittu nopeus on 50 kilometriä tunnissa, jos liikennemerkillä ei ole osoitettu noudatettavaksi muuta nopeusrajoitusta", ja taajaman ulkopuolella 80 km/h. Taajaman ulkopuolella oletusrajoitus on aina 80. **Päätös 5.12.2026.** Taajaman ulkopuolella oletusrajoitus on aina 80. Lähde tieliikennelaki 729/2018 9 § 1 momentti ja 2 § 19 kohta, jonka mukaan taajama on "liikennemerkein osoitettua taajaan rakennettua aluetta". Taajama-alue on Digiroadin taso Taajama-alueet, WFS `digiroad:dr_taajama_alueet` osoitteessa https://avoinapi.vaylapilvi.fi/vaylatiedot/digiroad/ows. Rajapinnan kuvauksen mukaan rajaus perustuu pääsääntöisesti Digiroadin taajamaliikennemerkkeihin ja tiekuviin, ja puutteellisissa kohdissa apuna on SYKEn taajamarajaus ja asemakaavoitettu alue. Väyläviraston päivitykset päättyivät 18.9.2026, ja ylläpito on siirtynyt Fintrafficille. **Päätös 5.12.2026.** Oma polygoni korvataan Digiroadin taajama-alueilla. Mechelininkadun vedoksessa oman polygonin 140 segmentistä, jotka saivat 80, Digiroadin taajama-alueen sisällä on 122; 18 on alueen aukoissa, esimerkiksi Hietaniemen hautausmaan tiet OSM 196090421 ja 636462758. Aiempi oma alue `scripts/taajama-alue.geojson` muodostettiin teistä, joiden `ARVO` on enintään 50, 50 m puskurilla.

Pihakatu `highway=living_street` saa nopeusrajoituksen 20, jos Digiroadissa ei ole arvoa; Digiroadin arvo voittaa. Lähde tieliikennelaki 729/2018 43 §: "Ajonopeus on sovitettava jalankulun mukaiseksi, eikä se saa ylittää 20 kilometriä tunnissa." **Päätös 5.12.2026.** Pihakadun nopeusrajoitus lisätään tieverkon generointikoodiin.

Pihakatu on liikennemerkillä E24 osoitettu katu. Pihatie `highway=service` ja ajopistoke eivät ole pihakatuja, eikä niillä ole omaa lakisääteistä nopeusrajoitusta: pihatie ja ajopistoke eivät saa nopeusrajoitusta, ellei Digiroadissa ole arvoa, eivätkä ne saa nopeusrajoitusalueen arvoa eivätkä oletusrajoitusta (käyttäjä 9.12.2026, esimerkki OSM 10508733), koska tontin piha ei ole yleiselle liikenteelle tarkoitettu tai yleisesti liikenteeseen käytetty alue eikä siten tie; tieliikennelaki 729/2018 1 § ja 2 § 1 kohta. Pihakatu pitää 20 myös nopeusrajoitusalueen sisällä, kun Digiroadissa ei ole arvoa; lähde [Liikenneturva, pihakatu nopeusrajoitusalueen sisällä](https://www.liikenneturva.fi/kysymykset-ja-vastaukset/pihakatu-nopeusrajoitusalueen-sisalla/). **Päätös 9.12.2026.**

Nopeusrajoituksen arvo tulee vain Digiroadista tai lain oletuksesta, ei OSM:n `maxspeed`-tagista. OSM auttaa vain päättämään, mihin segmenttiin Digiroadin arvo liitetään. **Päätös 5.12.2026.** Digiroad on nopeusrajoituksen luvun master. OSM voi auttaa tulkitsemaan, mille kadulle sitä sovelletaan. Mikä tahansa OSM:n ajoneuvotie, jota ei ole liitetty Digiroadiin, saa nopeusrajoitusalueen arvon, jos se alkaa tai päättyy alueen kadulle liittyvän palan solmuun, koska nopeusrajoitusalue koskee kaikkia sen sisällä olevia teitä. Muuten se saa oletusrajoituksen.

Nopeusrajoitusalue: Digiroadin liikennemerkit C34 Nopeusrajoitusalue, koodi 363, ja C35 Nopeusrajoitusalue päättyy, koodi 364, tietolaji Liikennemerkki, Tietolajien kuvaus 2/2026 s. 35. Alue alkaa merkistä C34 ja etenee vain merkin takana olevaan suuntaan linkeille, joiden Digiroadin nopeusrajoitus on merkin arvo. Alue ei etene linkille, jolla on päättymismerkki C35 tai eri arvon C34. **Päätös 5.12.2026.** Skenaario 2 viedään tieverkon rakennukseen. Merkin vaikutussuunnan koodit 4 kohti linkin loppua ja 3 kohti alkua ovat tulkinta Tietolajien kuvauksen ajosuuntataulukosta, koska liikennemerkkitaulukossa niitä ei ole selitetty.

Digiroadin lähde: Digitraffic Road Network, julkaisu 2/2026, [Tietolajien kuvaus 2/2026](https://tie.digitraffic.fi/roadnetwork/digiroad/2026_02/Julkaisudokumentit/FI_Tietolajien_kuvaus_2_2026.pdf), luku 4.4.1 Nopeusrajoitus ja liite 1. Lisenssi [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), lähdemerkintä "Source: Fintraffic, digitraffic.fi, license [CC 4.0 BY](https://creativecommons.org/licenses/by/4.0/)". Digiroadin nopeusrajoituksen kentät:

| Kenttä | Tyyppi | Sisältö | Käyttäjän polku |
|---|---|---|---|
| `LINK_ID` | text | tielinkin tunniste, muodostettu Maastotietokannan tunnisteesta ja versionumerosta | ei polkua |
| `ALKU_M`, `LOPPU_M` | double | alku- ja loppuetäisyys linkin alusta metreinä | ei polkua |
| `VAIK_SUUNT` | integer | 1 molempiin suuntiin, 2 digitointisuuntaan, 3 digitointisuuntaa vastaan | ei polkua |
| `ARVO` | integer | 20, 30, 40, 50, 60, 70, 80, 90 Ahvenanmaalla, 100 tai 120 km/h | ei polkua |
| `MUOKKAUSPV` | text | muokkausaika | ei polkua |
| `KUNTAKOODI` | integer | kuntanumero | ei polkua |

Viivamaiset tietolajit ovat R-toimitusmuodossa "pääsääntöisesti risteysvälin mittaisia kohteita" (s. 13), joten ne vastaavat segmenttiä, joka on myös risteysväli. Koordinaatisto on ETRS-TM35FIN eli EPSG:3067. Alue on sama kuin tieverkolla, ja näyttöä käytetään vain autoilussa.

### Kuljettu segmentti

**Käyttäjän polku.** [Tallennus](kayttajapolut.md#tallennus), kulkutavan valinta; [Tallennus](kayttajapolut.md#tallennus), jakson keruu ja tallennus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin; [Datan poisto](kayttajapolut.md#datan-poisto), poisto
.
**Standardi.** Kulku.js:n `analyse` ja `calculateAverageSpeed`. Kentän `mode` arvot ovat OpenTripPlannerin kulkutavat ja Activity Recognitionin `RUNNING`.

**Käyttötarkoitus.** Puhelimeen tallennettu nopeus segmentin kulkukerralta.

**Historia.** Juoksu neljäntenä kulkutapana 5.12.2026.

Tunnistimen funktio `analyse` tiedostossa `src/kulku/way_traverser.ts` antaa kuljetusta segmentistä muistissa seuraavat tiedot, kun seurattavan segmentin loppusolmun ohitusaika on tunnistettu. Keskinopeuden laskee kulku.js:n funktio `calculateAverageSpeed`:

| Kenttä | Tyyppi | Yksikkö | Käyttäjän polku |
|---|---|---|---|
| `start.node` | tieverkkotiedoston solmu | | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `start.timestamp` | `Date` | | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `end.node` | tieverkkotiedoston solmu | | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `end.timestamp` | `Date` | | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `averageSpeed` | luku | m/s | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |

Puhelimen tietokantaan tallennetaan taulu `segment`, jossa yksi rivi on yksi kuljettu segmentti. Rivi viittaa tieverkon segmenttiin sarakkeiden `start_node` ja `end_node` kautta, ja kulkusuunta näkyy siitä, kumpi päätesolmu on alussa.

| Sarake | Tyyppi | Yksikkö | Lähde | Käyttäjän polku |
|---|---|---|---|---|
| `start_node` | tunniste | | `analyse` `start.node` | [Tallennus](kayttajapolut.md#tallennus), jakson keruu ja tallennus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin; [Datan poisto](kayttajapolut.md#datan-poisto), poisto |
| `end_node` | tunniste | | `analyse` `end.node` | [Tallennus](kayttajapolut.md#tallennus), jakson keruu ja tallennus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin; [Datan poisto](kayttajapolut.md#datan-poisto), poisto |
| `end_timestamp` | aikaleima | | `analyse` `end.timestamp` | [Tallennus](kayttajapolut.md#tallennus), jakson keruu ja tallennus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen |
| `average_speed` | luku | m/s | `analyse` `averageSpeed`, kulku.js:n `calculateAverageSpeed` | [Tallennus](kayttajapolut.md#tallennus), jakson keruu ja tallennus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin |
| `mode` | `walk`, `bicycle`, `car` tai `running` | | OpenTripPlannerin kulkutavat pienillä kirjaimilla. Juoksu on neljäs kulkutapa, päätös 5.12.2026. OpenTripPlannerissa ei ole juoksua, joten `running` on Activity Recognitionin tyypin `RUNNING` nimi pienillä kirjaimilla, päätös 5.12.2026. | [Tallennus](kayttajapolut.md#tallennus), kulkutavan valinta; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), viivatyyli kulkutavan mukaan |

## Rakennuksen lähdetietokanta

**Käyttäjän polku.** Välillisesti [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus ja [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen. Nopeusrajoitus kuuluu polkuun [Autoilun nopeusnäyttö](kayttajapolut.md#autoilun-nopeusnäyttö), nopeusrajoitusnäyttö. Kaistojen määrä, päällystetty tie ja Helsingin Liikenneväylät ovat ei polkua.
.
**Standardi.** Digiroad, Tietolajien kuvaus 2/2026, OSM-wikin avaimet, Maanmittauslaitoksen OGC API Features ja Helsingin WFS.

**Käyttötarkoitus.** Tieverkon rakennuksen lähteet segmenttien kenttiin `tags`, `geometry` ja `nopeusrajoitus`.

**Historia.** Tietokanta ja liitos 5.12.2026, meta-taulu 7.12.2026.

Lähde: käyttäjän päätös 5.12.2026, issue 26. **Päätös 5.12.2026.** Tarvitaan tietokanta, jossa on teiden leveydet, missä saa mennä pyörällä, suuntaisuus, jalkakäytävät ja pientareet. Tietokanta kirjataan tietomalliin ja issueen 26. Tieverkon rakennus lukee lähteet yhteen rakennusaikaiseen tietokantaan ja päättelee siitä jokaiselle segmentille tieverkossa kentät `tags`, `geometry` ja `nopeusrajoitus`. Tietokanta on vain rakennuksessa, eikä se kulje puhelimeen. Puhelimeen menee vain tieverkkotiedosto.

| Tieto | Lähde | Kenttä lähteessä | Käyttäjän polku |
|---|---|---|---|
| ajoradan leveys | Digiroad, Leveys, Tietolajien kuvaus 2/2026 s. 47 ja 85 | `LINK_ID`, `ALKU_M`, `LOPPU_M`, `ARVO` cm | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen |
| kaistojen määrä suunnittain | Digiroad, Kaistojen lukumäärä, sivut 52 ja 92 | `LINK_ID`, `ALKU_M`, `LOPPU_M`, `VAIK_SUUNT`, `ARVO`. Ei käytössä rakennuksessa | ei polkua |
| liikennevirran suunta | Digiroad, tielinkki, sivut 17 ja 59, sekä OSM | `AJOSUUNTA`, OSM `oneway` | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| päällystetty tie, eli onko piennarta | Digiroad, Päällystetty tie, sivu 47 | `LINK_ID`, `ALKU_M`, `LOPPU_M`, päällysteen luokka. Ei käytössä rakennuksessa | ei polkua |
| nopeusrajoitus | Digiroad, Nopeusrajoitus, sivut 45 ja 77, sekä Digiroadin WFS-taso Taajama-alueet, päätös 5.12.2026 | `ARVO`, `VAIK_SUUNT`, WFS-taso `digiroad:dr_taajama_alueet` | [Autoilun nopeusnäyttö](kayttajapolut.md#autoilun-nopeusnäyttö), nopeusrajoitusnäyttö |
| tielinkin geometria liitosta varten | Digiroad, tielinkki, sivu 59 | `LINK_ID`, geometria ETRS-TM35FIN | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen |
| jalkakäytävät ja pyörätiet omina viivoinaan | OSM | `highway=footway`, `highway=cycleway` | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin |
| jalkakäytävä tien ominaisuutena | OSM | `sidewalk` | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin |
| missä saa pyöräillä | OSM | `bicycle`, `cycleway=lane`, `oneway:bicycle` | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| yhdistetty jalkakäytävä ja pyörätie | OSM | `foot=designated` pyörätiellä | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| kadunvarsien jalkakäytävät Helsingissä | Helsingin avoin WFS, taso `avoindata:Liikennevaylat`, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | väylän tyyppi. Ei käytössä rakennuksessa | ei polkua |
| kävelyn ja pyöräilyn väylän leveys Helsingissä | Helsingin avoin WFS https://kartta.hel.fi/ws/geoserver/avoindata/wfs, taso `avoindata:YLRE_Katu_ja_viherosat_kevytliikenne_alue`, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | `osan_leveys` m, alue. Rovaniemellä vastaavaa aineistoa ei ole | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen |
| polut ja ajopolut, joita OSM:ssä ei ole | Maanmittauslaitoksen maastotietokanta, kokoelma `tieviiva`, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | `kohdeluokka` 12313 ja 12316, `mtk_id`, katso Maastotietokannan polut ja ajopolut | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |

Kadunvarsien jalkakäytävät, selvitys 5.12.2026. Digiroadin tielinkin geometria tulee Maanmittauslaitokselta, [Tietolajien kuvaus 3/2025](https://mirrors.nic.funet.fi/index/geodata/vayla/digiroad/2025/FI_Tietolajien_kuvaus_3_2025.pdf) luku 4.1 ja liite 3. Maastotietokannan keruusäännön mukaan kävely- ja pyöräteistä tallennetaan vain muusta liikenneverkosta erillään olevat väylät ja ne, jotka oja, viheralue tai vastaava erottaa autotiestä, ja tieviiva tallennetaan tien keskiviivana, [Maastotietokohteet](https://www.maanmittauslaitos.fi/media/31472/download) luku 4.1.1. Siksi kadunvarsien jalkakäytävät puuttuvat Digiroadista. Helsingin WFS-tasolla `avoindata:Liikennevaylat` oli rajauksella 60.160–60.185 N, 24.900–24.945 E 10 391 viivaa, joista jalkakäytäviä 2 374, samassa tasossa olevia jalkakäytäviä ja pyöräteitä 456, pyöräkaistoja 200, pyöräteitä 168, yhdistettyjä jalkakäytäviä ja pyöräteitä 137 ja suojateitä 2 250. Tämä on selvitys, ei päätös.

Digiroad: julkaisu 2/2026, R-irrotus, maakuntapaketit `UUSIMAA.zip` ja `VARSINAIS-SUOMI.zip` sekä Rovaniemelle `LAPPI.zip`, https://tie.digitraffic.fi/roadnetwork/#/digiroad/2026_02/. Lisenssi [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), lähdemerkintä "Source: Fintraffic, digitraffic.fi, license [CC 4.0 BY](https://creativecommons.org/licenses/by/4.0/)". OSM: © OpenStreetMapin tekijät, [ODbL](https://opendatacommons.org/licenses/odbl/1-0/). Maanmittauslaitos: maastotietokanta, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Lähdetietokannan taulu `lahde_meta` kertoo rakennuksen OSM-aikaleiman, OSM-otteen rajauksen, Digiroadin paketit ja maastotietokannan, ja tieverkkotiedoston meta-rivit `area`, `digiroad`, `mml` ja `attribution` tulevat siitä.

**Päätös 7.12.2026.** Tieverkkotiedoston meta-taulu kertoo vain tiedoston omasta sisällöstä: alueen raja, OSM-aineiston päivä, geometrian muoto, rakennussäännöt ja lähteet, joiden kohteita tiedostossa on. Lähdemaininta lasketaan rakennuksessa tiedoston kohteista, issue 53. **Peruste.** Käyttäjän sanoin "Lukitse". Tieverkot käännettiin 7.12.2026 uudelleen kahden metatietovirheen takia, Uudenmaan tiedostot väittivät Rovaniemeä ja maastotietokanta mainittiin alueilla, joilla sitä ei ole. Molemmissa rivi kuvasi rakennuksen lähdekansiota eikä tiedoston sisältöä.

Liitos: Digiroadin tielinkit ovat Maastotietokannan geometriaa ja segmentit OSM:n, joten Digiroadin tieto liitetään segmenttiin geometrian perusteella. **Päätös 5.12.2026.** Liitos tehdään näillä arvoilla, ja oletukset kirjataan niin, että niitä kalibroidaan myöhemmin. **Peruste.** Mechelininkadun vedoksen jakaumat, joissa ajoneuvoteistä 96–100 % on 8 metrin sisällä samantyyppisestä linkistä.

| Sääntö | Arvo | Peruste | Käyttäjän polku | Käyttäjän polku |
|---|---|---|---|---|
| liitos vain samantyyppiseen linkkiin | ajoneuvotiet Digiroadin linkkityyppeihin 1–7 ja 10–12, kevyen liikenteen väylät tyyppeihin 8 ja 9 | ilman tätä jalkakäytävät liittyivät autoteihin ja perivät niiden leveyden; Digiroadissa ei ole kadunvarsien jalkakäytäviä, Tietolajien kuvaus 2/2026, Tielinkin tyyppi | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| etäisyys palan keskipisteestä linkkiin | enintään 8 m | oletus, jakaumasta | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| suuntaero palan ja linkin välillä | enintään 30°, suunta laskettuna koko palasta | oletus, jakaumasta | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `highway=service` | liitetään vain, kun OSM:n `name` on sama kuin Digiroadin tien nimi | oletus; ilman tätä 131 nimetöntä palvelutietä peri naapurikadun nopeusrajoituksen | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |

### Maastotietokannan polut ja ajopolut

**Käyttäjän polku.** [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus
.
**Standardi.** Maanmittauslaitoksen maastotietokanta, OGC API Features.

**Käyttötarkoitus.** Puuttuvat polut ja ajopolut Rovaniemen tieverkkoon.

**Historia.** Käyttöönotto ja tunnisteet 7.12.2026.

Lähde: Maanmittauslaitoksen maastotietokanta, OGC API Features, kokoelma `tieviiva`, kohdeluokat 12313 polku ja 12316 ajopolku, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Haku alikomennolla `hae`, `tieverkko/src/hae.rs`, ympäristömuuttujalla `MML_BBOX`, API-avain avainnipussa nimellä `mml-api-key`. **Päätös 7.12.2026.** Polut ja ajopolut otetaan käyttöön Rovaniemellä näillä säännöillä. **Peruste.** Rovaniemellä 1 890 km polkuja ja 1 898 km ajopolkuja oli ilman OSM-tietä 8 metrin sisällä keskipisteestä, ja segmentit ovat OSM:n, joten maastotietokanta täydentää vain puuttuvan osan samalla tavalla kuin Digiroadin liitos.

| Sääntö | Arvo |
|---|---|
| OSM ensin | kohde jää pois, kun OSM-tie on enintään 8 m kohteen keskipisteestä ja suuntaero on enintään 30°; arvot ovat samat kuin Digiroadin liitoksessa ja kalibroidaan samoin |
| liikkumismuodot | polku kuten `highway=path` ja ajopolku kuten `highway=track`, osio Liikkumismuodot tageista; ajopolulle ei autoilua, koska maastotietokanta ei kerro ajo-oikeutta |
| liittyminen verkkoon | päätepiste liitetään lähimpään OSM-solmuun 8 m:n sisältä, muuten piste on kohteen oma solmu; samassa koordinaatissa olevat pisteet ovat sama solmu |
| tunniste | tie tunnistetaan maastotietokannan kentällä `mtk_id`, tagi `mml:mtk_id`; tie- ja solmutunnisteet johdetaan kentästä `mtk_id`, katso alla |

Toteutus: `tieverkko/src/lahteet.rs` lisää kohteet tauluihin `osm_way` ja `osm_node`, joten harmonisointi, taajaman katkaisu ja rajakatkaisu koskevat niitä sellaisinaan. Päätepiste, joka liittyy OSM-solmuun, käyttää OSM:n tunnistetta.

**Päätös 7.12.2026.** Maastotietokannasta tuotujen teiden ja solmujen tunniste johdetaan maastotietokannan pysyvästä kentästä `mtk_id`, jotta se pysyy samana rakennuksesta toiseen. Tien tunniste on 10^15 + `mtk_id`. Uuden solmun tunniste on 2 · 10^15 + `mtk_id` · 10^4 + pisteen järjestysnumero tien geometriassa alkaen ykkösestä. Kun usean tien pisteet ovat samassa koordinaatissa, solmu saa niistä pienimmän luvun. **Peruste.** Puhelimen segment-taulu tallentaa kuljetut segmentit solmutunnisteina, joten tunnisteen pitää pysyä samana uusissa rakennuksissa. Rovaniemen aineistossa `mtk_id` on kokonaisluku välillä 28 839 045–3 000 899 328, ja jokaisella 28 421 kohteella on oma arvonsa. Tiellä on enintään 2 308 pistettä. Siksi tiet ovat välillä 10^15–2 · 10^15 ja solmut välillä 2 · 10^15–3 · 10^15. Ne pysyvät positiivisina, ovat suurempia kuin OSM:n tunnisteet ja erillään rajasolmujen negatiivisista tunnisteista. Ne mahtuvat myös JavaScriptin tarkkoihin kokonaislukuihin, joiden raja on noin 9 · 10^15. Koordinaatista johdettu solmutunniste ei kelvannut: desimetrin ruudussa 1 704 050 eri pistettä antoi 76 törmäystä, eikä senttimetrin tai 10^-7 asteen tarkkuus mahdu JavaScriptin rajaan. Rakennus pysähtyy, jos `mtk_id` on vähintään 10^11, jos sama `mtk_id` toistuu tai jos tiellä on vähintään 10^4 pistettä. Solmun tunniste muuttuu, jos maastotietokanta muuttaa tien pisteiden järjestystä tai poistaa tien, jonka luku solmulla oli.

### Rakennuksen kutsu- ja taulumalli

Tieverkon rakennuksen Rust-funktioiden ja DuckDB-taulujen suunnitelma kirjoitetaan tähän Graphviz DOT -mallina ennen toteutusta. Kaarissa on suunniteltu suoritusjärjestys ja riviviite. Kutsu on yhtenäinen viiva, kirjoitus katkoviiva ja luku pisteviiva. Jokaisesta releasesta tuotetaan toteutunut malli työkalulla `generoi-dot`, ja releasen jälkeen suunnitelmaa verrataan toteutukseen. Ero ei ole virhe vaan suunnitelman ja toteutuksen vertailu. **Päätös 8.12.2026.** Käyttäjä päätti, että malleja pidetään kaksi: käsin tehty suunnitelma speksissä ja releasesta generoitu toteutus.

Kohde on solmun paikan äänestys. Kun koodin rakenne muuttuu, suunnitelma-DOT päivitetään speksiin ennen koodia. **Päätös 12.12.2026.** **Peruste.** Suunnitelma on vertailun lähtökohta, joten sen pitää olla kirjoitettu ennen toteutusta. Suunnitelma on vain tässä osiossa: `generoi-dot` lukee sen alla olevasta DOT-lohkosta, kun suunnitelmaksi annetaan tietomalli.md. Kohde rajataan tiedostossa [docs/mallit/kohde-solmun-paikka.json](docs/mallit/kohde-solmun-paikka.json), ja sen kenttä `suunnitelma_osio` nimeää tämän osion. **Peruste.** Periaate Tietomalli kirjataan yhteen tiedostoon ennen koodia; erillinen DOT-tiedosto oli kopio, joka olisi voinut erkaantua speksistä.

![Solmun paikan äänestyksen kutsu- ja taulumalli](docs/mallit/suunnitelma-solmun-paikka.svg)

Ryhmävärit: $\color{#009E73}{\textsf{Äänestys}}$ taulut ehdokas ja aanestys_saanto, $\color{#0072B2}{\textsf{OSM}}$ taulut osm_node ja osm_node_delta, $\color{#CC79A7}{\textsf{Metatiedot}}$ taulu lahde_meta. Taulun nimi ja siihen liittyvien kaarten selitteet ovat ryhmän värillä, ja kutsujen selitteet ovat harmaita. Värit ovat tiedostosta [docs/mallit/kohde-solmun-paikka.json](docs/mallit/kohde-solmun-paikka.json).

GitHub ei piirrä DOT-lohkoa, joten yllä on lohkosta piirretty kuva. Suunnitelma on alla oleva DOT-lohko, ja kuva piirretään siitä komennolla `generoi-dot kuva docs/mallit/kohde-solmun-paikka.json tietomalli.md` aina, kun lohko muuttuu. Vertailu pysähtyy, jos kuva ei vastaa lohkoa. **Päätös 13.12.2026.**

```dot
// Kohde: solmun paikan äänestys. Kirjoitettu ensin commitin 7cedb6a koodista, päivitetty alla kuvatuin muutoksin.
// Numerot kaarissa ovat suunniteltu suoritusjärjestys.
// Tyyli Sujuvuusvilkun mukaan: tumma pohja ja harmaasävyt. Laji näkyy viivatyylistä:
// kutsu yhtenäinen, kirjoitus katkoviiva, luku pisteviiva. Punainen on varattu toteutuksen erolle.
// Taulun nimi ja siihen liittyvien kaarten selitteet ovat samalla ryhmän värillä; viivat ja kuvakkeet harmaita (Okabe–Ito), ryhmät kohde-solmun-paikka.json.
// OSM #0072B2, Äänestys #009E73, Metatiedot #CC79A7. Kutsut ovat harmaita. Selite on HTML:nä kuvan yhteydessä.
// Päivitetty 12.12.2026 päätösten mukaan: avaintuplien tarkistus osm_node -> sovella_delta peruttiin commitissa a338e97
// käyttäjän päätöksellä 8.12.2026, ja lahde_meta-rivi sekä sen sääntöjen string_agg-luku poistettiin commitissa 7899464,
// koska säännöt kirjataan speksiin eikä kantaan, toteutussuunnitelma-duckdb-rust.md.
// Riviviitteet ja kaarten järjestysnumerot 13.12.2026 commitin 6eb33c4 koodista. Numero on kaaren järjestys 1, 2, 3 ...,
// kuten generoi-dot numeroi toteutuksen, joten samat numerot tarkoittavat samaa järjestystä.
digraph solmun_paikka {
  rankdir=LR; bgcolor="#0a0a0a"; fontname="Helvetica"; fontcolor="#a0a0a0"; pad=0.3;
  node [fontname="Helvetica", fontsize=11, color="#a0a0a0", fontcolor="#f2f2f2"];
  edge [fontname="Helvetica", fontsize=9, color="#a0a0a0", fontcolor="#a0a0a0", arrowsize=0.7];
  subgraph cluster_rust { label="Rust-funktiot"; style=rounded; color="#3a3a3a"; node [shape=box, style=rounded];
    lue [label="lahteet::lue"]; luo_taulut [label="aanestys::luo_taulut"];
    solmun_paikka [label="aanestys::solmun_paikka"]; luo_delta [label="aanestys::luo_delta"];
    sovella_delta [label="aanestys::sovella_delta"]; }
  subgraph cluster_db { label="DuckDB-taulut"; style=rounded; color="#3a3a3a"; node [shape=cylinder];
    osm_node [fontcolor="#0072B2"];
    osm_node_delta [fontcolor="#0072B2"];
    ehdokas [fontcolor="#009E73"];
    aanestys_saanto [fontcolor="#009E73"];
    lahde_meta [fontcolor="#CC79A7"]; }
  edge [style=solid];
  lue -> luo_taulut [label="1 kutsuu lahteet.rs:172"];
  lue -> solmun_paikka [label="7 kutsuu lahteet.rs:178"];
  solmun_paikka -> luo_delta [label="8 kutsuu aanestys.rs:69"];
  solmun_paikka -> sovella_delta [label="13 kutsuu aanestys.rs:74"];
  edge [style=dashed];
  luo_taulut -> ehdokas [label="2 CREATE aanestys.rs:36", fontcolor="#009E73"];
  luo_taulut -> aanestys_saanto [label="3 CREATE, DELETE, INSERT aanestys.rs:37, 38, 39", fontcolor="#009E73"];
  lue -> ehdokas [label="4 INSERT lahteet.rs:173", fontcolor="#009E73"];
  luo_delta -> osm_node_delta [label="9 CREATE aanestys.rs:14", fontcolor="#0072B2"];
  solmun_paikka -> osm_node_delta [label="11 INSERT aanestys.rs:70", fontcolor="#0072B2"];
  sovella_delta -> osm_node [label="15 DELETE, INSERT aanestys.rs:26, 27", fontcolor="#0072B2"];
  sovella_delta -> osm_node_delta [label="16 DROP aanestys.rs:28", fontcolor="#0072B2"];
  edge [style=dotted];
  osm_node -> lue [label="5 SELECT lahteet.rs:175", fontcolor="#0072B2"];
  aanestys_saanto -> lue [label="6 SELECT lahteet.rs:176", fontcolor="#009E73"];
  ehdokas -> solmun_paikka [label="12 SELECT aanestys.rs:72", fontcolor="#009E73"];
  osm_node -> luo_delta [label="10 SELECT aanestys.rs:14", fontcolor="#0072B2"];
  osm_node_delta -> sovella_delta [label="14 SELECT aanestys.rs:21, 22, 26, 27", fontcolor="#0072B2"];
}
```

### Lähdeaineistojen sijainti, nimet ja avaimet

**Päätös 13.12.2026.** Koko maan lähdeaineistot ovat ulkoisella levyllä, jonka polku on sessiorepossa, kansioittain: `osm`, `digiroad`, `maastokartat`, `rajat`, `karttatiilet`, `tiilipohja`, `eurooppa` ja `vaylavirasto` (alikansiot `tiet` ja `radat`), ja kaupunkien katualueet ovat kansiossa `rajat/katualueet`. Jokaisesta latauksesta kirjataan lähde, päivä ja koko raporttitiedostoon samaan hakemistoon. Ladattu data säilytetään lähteen muodossa, ja purku tai yhdistäminen tehdään vasta, kun ajo sitä tarvitsee. **Peruste.** Käyttäjän sana "Kirjaa nämä spekseihin" 13.12.2026 ja periaate yhdestä maanlaajuisesta kannasta.

**Päätös 13.12.2026, säilytys.** Lähdedata ja ajojen tulokset ovat vain USB-levyllä polussa `/Volumes/TUF ESD-T1A/Sujuvuusvilkku`, ja Giteaan menevät vain skriptit ja raportit. **Peruste.** Käyttäjän sanoin "lähdedata ja ajojen tulokset ovat vain USB-levyllä ja Giteaan menevät vain skriptit ja raportit" ja "lähdedatat pidetään usb levyn sujuvuusvilkku kansiossa, eikä lähdetä hamstraamaan mihinkään omiin paikkoihin". Yllä olevan kappaleen "ulkoisella levyllä, jonka polku on sessiorepossa" ei ole muutettu.

**Päätös 13.12.2026, laserkeilauksen naapurilehdet.** Laserkeilauksen naapurilehdet ladataan, ja ne rajataan heti latauksen jälkeen. Vanha eli alkuperäinen tiedosto poistetaan, kun sitä ei tarvita. **Peruste.** Käyttäjän sanoin, järjestyksessä: "kyllä, ladataan myös naapurilehdet. nehän voi clipata sen jälkeen", "Saa leikata heti kun tulee." ja "Saa poistaa vanha tiedosto, kun sitä ei tarvita." **Koordinaattorin tarkennus 13.12.2026.** Alkuperäisen saa poistaa, kun kaikki seuraavat ehdot täyttyvät:
- rajatun version pistemäärä on sama kuin alkuperäisen pisteiden määrä rajan sisällä
- rajatun version bbox on rajapolygonin sisällä
- koordinaatisto on EPSG:3067
- alkuperäisen url, sha256, koko ja pistemäärä on kirjattu luetteloon
- mikään ajo ei enää lue alkuperäistä

**Päätös 13.12.2026.** Tiedosto- ja kansionimissä ei käytetä ä-, ö- eikä å-kirjaimia. Ne korvataan a:lla ja o:lla, esimerkiksi `00220-Jatkasaari.geojson`. **Peruste.** Ulkoisella levyllä ääkkösellisiä nimiä ei löytynyt tavallisella poistolla, ja käyttäjä kielsi ääkköset 13.12.2026.

**Päätös 13.12.2026.** Pohjakartta otetaan Protomapsin koosteesta komennolla `pmtiles extract` suoraan verkosta Suomen tai alueen rajauksella. Koko maailman tiedostoa ei ladata. **Peruste.** Hyväksytyn tavan 8.12.2026 jatke. Koko maailman tiedoston lataus olisi kestänyt päiviä, ja käyttäjä pyysi Suomea.

**Päätös 13.12.2026.** Kaupunkien omat katualuepolygonit ovat ajoradan reunojen ehdokkaita samalla perusteella kuin Helsingin ajorata-alue: Espoon `GIS:InfStreet`, Tampereen `Katualueen_osa_*_RpaStreetPart_Polygon_gsview` ja Turun `GIS:Katualueet`. Ehdokkaat ladataan kansioon `rajat/katualueet`. Rivin "Reunapolygoni ja äänestys" sanamuoto ei muutu. **Peruste.** Käyttäjän sana 13.12.2026. Koko maan kattavaa avointa ajoratapolygonia ei löytynyt: Overture, MML, Digiroad ja EuroGeographics ovat viivoja. Selvitys on tiedostossa `reu1-raportti.md` ja issuessa 79.

**Päätös 13.12.2026.** MML:n API-avain luetaan macOS:n avainnipusta nimellä `mml-api-key`. Arvoa ei tulosteta, ei kirjoiteta tiedostoon eikä raporttiin. **Peruste.** Sama tapa on jo käytössä tiedostossa `tieverkko/src/hae.rs`.

**Päätös 13.12.2026.** EuroGeographicsin (mapsforeurope.org) token luetaan macOS:n avainnipusta nimellä `mapsforeurope-token` samalla tavalla kuin MML-avain. **Peruste.** Käyttäjän sana "päivitä dokumentit" 13.12.2026 ja MML-avaimen käytäntö.

**Päätös 13.12.2026.** Rautatieverkko, eli Väyläviraston sijaintiraiteet, liikennepaikat ja laiturit, on lähde, jolla junassa kulkeminen tunnistetaan. **Peruste.** Käyttäjän sanoin "rautatieverkko halutaan niin voidaan tunnistaa kun ollaan junassa".

**Päätös 13.12.2026.** Lauttareitit ovat lähde, jolla tunnistetaan, että kulkija on lautalla. Lähteet ovat EuroRegionalMapin lauttareitit (`FerryL`, rajattu Suomen suorakulmioon), OSM:n `route=ferry` ja Digiroadin lauttayhteydet. **Peruste.** Käyttäjän sanoin "lauttareitit tarvitaan että voidaan tunnistaa kun ollaan lautassa". Lauttareitit ovat tieverkon segmenttejä, ja lautalla olo tunnistetaan samalla tavalla kuin muukin kulku, ilman omia sääntöjä. Käyttäjän sanoin "ei. Vesialueella tulee olemaan pidemmät segmentit, joten ne on helpompi tunnistaa. Ei tarvitse mitään eri sääntöjä siihen muuten. Pitempi segmentti helpottaa tunnistamista."

**Päätös 13.12.2026.** Kaikkien lähteiden tiedot oletetaan oikeiksi, koska ne tulevat viranomaisilta. Lähteet eivät karsi toisiaan, vaan äänestys ratkaisee eri aineistojen perusteella riittävän tarkan paikan. **Peruste.** Käyttäjän sanoin "kyllä me oletetaan että kaikki annetut tiedot on oikeita. nämä tulee viranomaisilta. sitten äänestetään meille tarpeeksi tarkka paikka eri aineistojen perusteella".

**Päätös 13.12.2026.** Maanteillä ajoradan reunojen ehdokkaita ovat Väyläviraston poikkileikkauksen leveystiedot, kaistat, pientareet, reunatuet ja tiemerkinnät. Ne täydentävät reunapolygonin ehdokkaita samalla tavalla kuin kaupunkien katualueet, eikä rivin "Reunapolygoni ja äänestys" sanamuoto muutu. **Peruste.** Käyttäjän sana 13.12.2026.

**Päätös 13.12.2026.** Ehtojen hyväksyntää, tiliä tai tunnuksia vaativat aineistot kirjataan issueen, ja hankinnan tekee käyttäjä. Esimerkkejä ovat Copernicus Urban Atlas ja CORINE sekä tunnuksen takana olevat kuntien katualueet (Lahti, Lappeenranta, Kokkola, Nurmijärvi, Kouvola, Vihti, Salo, Kauniainen ja Pietarsaari). **Peruste.** Käyttäjän sana 13.12.2026 ja issue 79.

### Lähteiden yhteensopivuus

Todettu datan arvioinnissa 13.12.2026 mittaamalla:

- Digiroadin kenttä `LINK_MMLID` vastaa maastotietokannan kenttää `mtk_id` 98,6–99,7 prosentissa linkeistä, ja geometria on sama 96–99,9 prosentissa.
- Digiroadin maanteiden leveys on tasan Väyläviraston kaistojen leveyksien summa 91–96 prosentissa pisteistä.
- Väyläviraston GeoJSON-tiedostoissa ei ole koordinaattijärjestelmän tietoa, ja koordinaatit ovat ETRS-TM35FIN eli EPSG:3067.
- Digiroad-paketin lisenssitiedosto nimeää tekijäksi Väyläviraston. Tämä dokumentti antaa Digiroadin lähdemerkinnäksi Fintrafficin, katso Rakennuksen lähdetietokanta ja Nopeusrajoitus.

### Avoimet lähdekysymykset

- Digiroadin lähdemerkintä on ristiriidassa paketin lisenssitiedoston kanssa. Lisenssitiedosto nimeää tekijäksi Väyläviraston, ja tämä dokumentti nimeää Fintrafficin. Oikeaa lähdemerkintää ei ole päätetty.
- **Ehdotus.** Johdettu lähde saa saman äänen kuin lähde, josta se on johdettu. Riippumattomuus mitataan ennen kuin lähde saa oman äänen. Esimerkiksi Digiroadin maanteiden leveys on 91–96 prosentissa pisteistä Väyläviraston kaistojen summa, joten ne äänestäisivät yhdellä äänellä.
- **Ehdotus.** Tampereen ja Turun ajorata-alueet tulevat reunapolygonin tasapelijärjestykseen Helsingin ajorata-alueen rinnalle.
- **Ehdotus.** Liikennevalot ja suojatiet äänestetään OSM:stä ja Digiroadista.
- **Ehdotus.** Nopeusrajoitus äänestetään Digiroadista, Väylävirastosta ja OSM:stä. Nykyinen päätös 5.12.2026 on, että Digiroad on nopeusrajoituksen luvun master.
- **Ehdotus.** Lautta ja juna lisätään kulkutavoiksi.
- **Ehdotus.** Espoon katualueita ei käytetä ennen kuin niiden lisenssi on vahvistettu.

**Huomio 13.12.2026, katselmointi.** Ehdotus "Johdettu lähde saa saman äänen kuin lähde, josta se on johdettu" on ristiriidassa päätöksen 13.12.2026 kanssa, jonka mukaan kaikki lähteet oletetaan oikeiksi eivätkä lähteet karsi toisiaan. Ehdotus "Espoon katualueita ei käytetä ennen kuin niiden lisenssi on vahvistettu" on ristiriidassa päätöksen 13.12.2026 kanssa, joka listaa Espoon `GIS:InfStreet`-aineiston ehdokkaaksi. Kumpaakaan ei ole poistettu. Käyttäjä päättää.

## Segmenttien rakennussäännöt

**Käyttäjän polku.** [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen
.
**Standardi.** OSM-wikin avaimet, tieliikennelaki 729/2018, OSMnx `consolidate_intersections` ja OpenTripPlannerin `areaVisibility`.

**Käyttötarkoitus.** Mitä segmenttejä kustakin OSM-tiestä rakennetaan.

**Historia.** Taulukko 5.12.2026, harmonisointi ja eroteltu pyörätie 6.12.2026, pientareen kävely 8.12.2026, reunapolygoni, oletusleveys, pistoke ja liikenneympyrä 12.12.2026.

Lähde: käyttäjän päätökset 5.12.2026, issue 26. **Päätös 5.12.2026.** Yhtä sääntöä ei ole, vaan tehdään taulukko, josta päätellään eri teiden olosuhteita. Jos tiellä on `shoulder`, tehdään ainakin yksisuuntainen piennar. Jos on `sidewalk=both`, tehdään molemmille puolille jalkakäytävät molempiin suuntiin.

Tieverkon rakennus päättelee jokaisen OSM-tien tageista ja rakennuksen lähdetietokannasta, mitä segmenttejä tiestä tehdään. Jokainen rivi on yksi ehto ja sen tulos.

| Ehto OSM-tiellä | Rakennettavat segmentit | Lähde | Käyttäjän polku |
|---|---|---|---|
| `shoulder=yes`, `both`, `left` tai `right` | piennar `shoulder` kulkusuunnan oikealle puolelle, yksisuuntainen. Pientareen kävely kulkee vastakkaiseen suuntaan, katso pientareen segmentin rivi | käyttäjä 5.12.2026, tieliikennelaki 2 § 6 kohta ja 18 § | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `sidewalk=both` | jalkakäytävä `footway` kummallekin puolelle, molempiin suuntiin | käyttäjä 5.12.2026 | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin |
| `sidewalk=yes` ilman `sidewalk:<puoli>`-tageja | yksi jalkakäytävä `footway` molempiin suuntiin tien viivalle ilman sivusiirtoa, koska puoli ei ole tiedossa. Muiden kaistojen sijoitus reunapolygonin ja keskilinjan väliin, katso Ajoradan reunat | OSM wiki [Key:sidewalk](https://wiki.openstreetmap.org/wiki/Key:sidewalk): "Either both sides or one side of this street have sidewalks"; päätös 5.12.2026, viivoja ei siirretä sattumanvaraisesti. Sääntö on johdettu tästä päätöksestä | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin |
| `sidewalk=left` tai `right` | jalkakäytävä `footway` sille puolelle, molempiin suuntiin | päätös 5.12.2026 | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin |
| `sidewalk=separate` tai `sidewalk:<puoli>=separate` | ei rakenneta, erikseen piirretty jalkakäytävä on jo segmentteinä | päätös 5.12.2026 | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `sidewalk=no` | ei jalkakäytävää | päätös 5.12.2026 | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| ei `sidewalk`-tagia ja rinnalla piirretty jalkakäytävä | ei rakenneta jalkakäytävää eikä piennarta | päätös 5.12.2026 | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `foot=no` tai `foot=use_sidepath` | ei kävelysegmenttiä tielle | päätös 5.12.2026, OSM Key:foot | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `highway=motorway` | vain autoilu | päätös 5.12.2026, tieliikennelaki 58 § | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `highway=cycleway` | molempiin suuntiin, liikkumismuodot osion Liikkumismuodot tageista mukaan | päätös 5.12.2026 | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `oneway=yes` | ajoradan segmentti vain sallittuun suuntaan | päätös 5.12.2026 | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `junction=roundabout`, ei `oneway=no` | ajoradan segmentti vain sallittuun suuntaan, koska liikenneympyrä on yksisuuntainen | **Päätös 12.12.2026.** OSM wiki [Tag:junction=roundabout](https://wiki.openstreetmap.org/wiki/Tag:junction%3Droundabout), liikenneympyrän yksisuuntaisuus on oletus | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| kävelyn segmentti, kaksisuuntainen väylä | kumpikin suunta kulkusuunnan oikealle puolelle väylän keskiviivasta, kun väylän leveys tunnetaan datasta; muuten samalle viivalle | päätös 5.12.2026, jalankulkijat väistävät toisiaan oikealta. Kävely tehdään kumpaankin suuntaan omana segmenttinään, käyttäjä 8.12.2026: "koska mäet ja mutkat on eri nopeuksisia jalankilkijoille eri suuntiin" | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen |
| ajoneuvotie ilman jalkakäytävää ja ilman rinnakkaista erikseen piirrettyä kävelyväylää | ajoradalle tehdään kävelyn ja juoksun oma segmentti, katso osio Kulkutapojen sivuttainen sijainti | tieliikennelaki 729/2018 13 § 1 momentti: "Jos jalkakäytävää tai piennarta ei ole tai jos sillä kulkeminen ei käy haitatta päinsä, jalankulkijan on käytettävä pyörätien tai ajoradan reunaa." Päätös 5.12.2026. | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `highway=living_street`, pihakatu | ajoradan segmentti saa autoilun, pyöräilyn, kävelyn ja juoksun; nopeusrajoitus 20, ellei Digiroadissa ole arvoa | tieliikennelaki 729/2018 43 §: "Ajonopeus on sovitettava jalankulun mukaiseksi, eikä se saa ylittää 20 kilometriä tunnissa." ja 14 §: "pihakadulla ja kävelykadulla jalankulkija saa kulkea kadun kaikilla osilla". päätös 5.12.2026. | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| ajopistoke | pistossa ei käännytä. Ajopistokkeelle ei tehdä U-käännöstä, ja käännös tehdään vain OSM-kääntöpaikalla `highway=turning_circle` | **Päätös 12.12.2026.** Käyttäjän päätös 9.12.2026, sanamuoto sessiorepossa. **Peruste.** Tietomalli kirjataan ennen koodia. OSM wiki [Tag:highway=turning_circle](https://wiki.openstreetmap.org/wiki/Tag:highway%3Dturning_circle) | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| viivan sivusiirto | kaistat sijoitetaan reunapolygonin ja keskilinjan väliin, katso Ajoradan reunat. Kun reunapolygonia eikä Digiroadin leveyttä ole, leveys on oletus 6 m, ja viivaa siirretään silti | päätös 5.12.2026, viivoja siirretään vain, kun ne voi renderöidä siirtämällä viivoja, eikä viivoja siirretä sattumanvaraisesti. **Päätös 12.12.2026.** Ehto tunnetusta leveydestä korvataan reunapolygonilla ja oletusleveydellä 6 m. | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen |
| pyöräilyn segmentti, kaksisuuntainen pyörätie | kumpikin suunta kulkusuunnan oikealle puolelle keskiviivasta | päätös 5.12.2026, pyörätiellä pidetään oikea, jos on kaksisuuntainen pyörätie, ja Mechelininkadulta pitäisi löytyä yksisuuntaiset pyörätiet | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen |
| kulkutieverkon harmonisointi | rakennuksen lopuksi ennen taajaman 200 metrin katkaisua segmentit yhdistetään kulkutaparyhmittäin: auto vähintään 30 m, pyöräily 25 m, kävely ja juoksu yhdessä samalle kulkuverkolle 22 m; solmu, jossa on tasan kaksi ryhmälle sallittua naapuria, poistetaan ryhmän riveiltä. Eri nopeusrajoituksella rivejä ei yhdistetä, ja yhdistetyn rivin tagi ei tule toisen ryhmän tiestä; ryhmän risteykset eli vähintään kolmen naapurin solmut, joiden välinen segmentti on alle rajan, yhdistetään yhdeksi solmuksi, jonka tunniste on ryhmän eniten naapureita omaava OSM-solmu, ja ryhmän sisäiset rivit poistuvat; muiden ryhmien rivit pitävät solmunsa, joten yhdistetty rivi on vain ryhmän kulkutavoille; umpipäät jäävät omiksi segmenteikseen, eikä umpipään haaran risteystä yhdistetä risteysryhmään; ryhmään liittyvän segmentin viiva jatketaan tunnistesolmuun lyhintä yhteyttä ryhmän sisäisiä rivejä pitkin, eikä viivassa ole peräkkäisiä samoja pisteitä, ja viivan päät ovat segmentin alku- ja loppusolmussa; suojatien ylitys eli tie, jolla on `footway=crossing`, `cycleway=crossing` tai kevyen liikenteen tiellä `crossing`-tagi, jää omaksi segmentikseen pyörällä ja jalan, eikä sen solmuja poisteta | päätös 6.12.2026, autotiet yhdistetään vähintään 30 metrin pätkiin, koska ohitusarvion viiden pisteen interpolointi-ikkuna vastaa noin 33 metriä ajoa 31 km/h nopeudella; muiden kulkutapojen raja on interpolointi-ikkunan matka oletusnopeuksilla pyöräily 15 km/h ja juoksu 10 km/h; kävely ja juoksu yhdessä ja samalla kulkuverkolla; suojatien ylityksen pitää olla oma segmenttinsä niin pyörällä kuin jalan; umpipäät voi jättää, koska niitä ajetaan hitaammin, ja umpipään pitää ainakin olla oma segmenttinsä, eikä osa tietä; viuhkat korjataan lyhimmällä yhteydellä ryhmän sisällä; risteysryhmän sisäinen ajo korjataan myöhemmin segmentin pituudella, issue 10; OSMnx consolidate_intersections. **Päätös 12.12.2026.** Nopeusrajoituksen vaihtuminen on segmentin raja kuten risteys, ja yhdistetyn rivin tagi pysyy ryhmän sisällä. Segmentin alku- ja loppusolmu ovat sen päät, joten viivassa ei ole peräkkäisiä samoja pisteitä | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus; [Tallennus](kayttajapolut.md#tallennus), jakson keruu ja tallennus |
| `highway=cycleway`, `segregated=yes` ja `foot=designated` tai `foot=yes` | pyöräily kadun puoleiselle puolikkaalle ja kävely omalle viivalle kadusta poispäin, kumpikin kahteen suuntaan oman puolikkaansa oikealle; puolikkaan keskiviiva on neljänneksen leveydestä pyörätien keskiviivasta ja kulkusuunnan viiva kahdeksasosan puolikkaan keskiviivasta; kadun puoli on lähimmän rinnakkaisen ajoneuvotien puoli samoilla rajoilla kuin rinnakkaisen jalkakäytävän tunnistuksessa, enintään 12 m ajoradan reunasta, joka on reunapolygonin reuna silloin, kun polygoni on, ja suuntaero enintään 20°; ilman tunnettua leveyttä tai rinnakkaista katua yhteinen viiva kuten ennen | päätös 6.12.2026, eroteltu pyörätie saa kävelylle oman viivan, ja pyörätie on aina kadun puolella, OSM Key:segregated | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin |
| `highway=cycleway` ja `oneway=yes` | pyöräilyn segmentti vain sallittuun suuntaan | päätös 5.12.2026, pyörätiellä pidetään oikea, jos on kaksisuuntainen pyörätie, ja Mechelininkadulta pitäisi löytyä yksisuuntaiset pyörätiet, OSM Key:oneway | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `cycleway:right=lane` tai `cycleway:left=lane` tiellä | pyöräkaista `cycle_lane` sille puolelle, yksisuuntainen, ajoradan kulkusuuntaan | päätös 5.12.2026, pyörätiellä pidetään oikea, jos on kaksisuuntainen pyörätie, ja Mechelininkadulta pitäisi löytyä yksisuuntaiset pyörätiet, tieliikennelaki 2 § 10 kohta, OSM Key:cycleway | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| ajoradan segmentti, jonka kulkusuunnan puolella on pyöräkaista `cycle_lane` | ajoradan segmentti ilman pyöräilyä, pyöräily kulkee pyöräkaistalla | päätös 5.12.2026, pyöräily poistetaan autosegmentiltä, kun vieressä on pyöräkaista | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| pientareen segmentti `shoulder` ja sen kulkusuunnan ajoradan segmentti | pientareen segmentti saa pyöräilyn ajoradan kulkusuuntaan. Samalle pientareelle tehdään kävelyn ja juoksun segmentti vastakkaiseen suuntaan, eli kävelijä kulkee vastaantulevan liikenteen puolella, paitsi jos `foot=no` tai `foot=use_sidepath`. Kävely ei ole pientareella kaksisuuntainen. Ajoradan segmentti menettää pyöräilyn pientareen pyöräilyn suunnassa ja kävelyn ja juoksun pientareen kävelyn suunnassa | tieliikennelaki 729/2018 13 §: "Jalankulkijan on käytettävä jalkakäytävää tai piennarta." ja "Ajoradalla jalankulkijan on käytettävä sen vasenta reunaa". 18 §: "polkupyörää tai muuta moottoritonta ajoneuvoa on kuitenkin ajettava oikeanpuoleisella pientareella." **Päätös 8.12.2026.** "ei me tehdä jalankulkijoille kaksisuuntaisia pientareita." **Peruste.** Käyttäjä: "Ajoradan pientareella kävelijän on kuljettava vasenta reunaa." Oikean reunan poikkeusta ei tehdä, koska datassa ei ole tietoa siitä, milloin se on turvallisempi | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `cycleway:right=track` tai `cycleway:left=track` tiellä | pyörätie `cycleway` sille puolelle, yksisuuntainen, ajoradan kulkusuuntaan. Ajoradan segmentti menettää pyöräilyn kulkusuunnassa, jossa pyörätie on | sama periaate kuin päätöksessä 5.12.2026, jonka mukaan pyöräily poistetaan autosegmentiltä, kun vieressä on pyöräkaista, tieliikennelaki 2 § 11 kohta pyörätie, OSM Key:cycleway | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| kaksisuuntaisen ajoradan segmentti | viiva siirretään oikealle kaistan keskelle, eli 0,25 kertaa leveys W, katso Ajoradan reunat. W tulee reunapolygonista tai Digiroadin leveydestä, ja muuten se on oletus 6 m | johdettu: oikean ajokaistan keskikohta on neljäsosa leveydestä keskiviivasta. Leveysehto käyttäjän päätös 5.12.2026, korvattu päätöksellä 12.12.2026, katso rivi viivan sivusiirto | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen |
| OSM-tiellä ei `oneway`-tagia ja Digiroadin `AJOSUUNTA` on 3 tai 4 | ajoradan segmentti vain Digiroadin ajosuuntaan | Digiroad, tielinkki, Tietolajien kuvaus 2/2026 sivut 17 ja 59. Koodien 3 ja 4 suunta on tulkinta ajosuuntataulukosta | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| rinnakkaisen jalkakäytävän testi | tehdään vain, kun reunapolygoni tai Digiroadin leveys on tiedossa. Ajoradan reuna on reunapolygonin reuna, ja ilman polygonia leveys jaettuna kahdella. Ilman kumpaakaan jalkakäytävää ei tunnisteta rinnakkaiseksi | katso Rinnakkaisen jalkakäytävän tunnistus, päätös 5.12.2026 | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |

Rinnakkaisen jalkakäytävän tunnistus: jalkakäytävä enintään 8 m ajoradan reunasta teillä `residential` ja `unclassified` ja enintään 12 m muilla ajoneuvoteillä, suuntaero enintään 20° ja vähintään 60 % pituudesta. Ajoradan reuna on reunapolygonin reuna, ja ilman polygonia Digiroadin leveyden puolikas keskiviivasta. Testi tehdään vain tunnetulla reunalla. **Päätös 5.12.2026.** Tunnistus tehdään näillä arvoilla. 8 m ja 12 m on luettu Mechelininkadun vedoksen jakaumasta, 20° ja 60 % ovat oletuksia ilman lähdettä. **Päätös 6.12.2026.** Sama tunnistus tehdään myös tielle, jolla on tagi `sidewalk=left`, `right`, `both` tai `yes` puolitageineen: jos sillä puolella on jo erikseen piirretty rinnakkainen jalkakäytävä, jalkakäytävää ei generoida. Tagatulla tiellä testi tehdään myös ilman tunnettua leveyttä keskiviivasta. **Peruste.** OSM:ssä erikseen piirretty jalkakäytävä pitäisi merkitä tagilla `sidewalk:<puoli>=separate`, mutta usein tie on tagattu `sidewalk=<puoli>`, ja kävelyverkkoon syntyi kaksi rinnakkaista jalkakäytävää. Testialueella generointi ohitettiin 115 kertaa.

Kävelyn ja pyöräilyn segmentin siirto oikealle on väylän leveys jaettuna neljällä. Leveys on ehdokkaiden äänestyksen tulos. Ehdokkaita ovat OSM:n `width` ja Helsingin kevyen liikenteen alueen `osan_leveys` siltä alueelta, jonka sisällä on yli puolet väylän viivasta. Jos kumpaakaan ei ole, viivaa ei siirretä. **Päätös 5.12.2026.** Viivoja siirretään vain, kun tien leveys ja jalkakäytävä ovat tiedossa, jolloin ne voi renderöidä siirtämällä viivoja. Viivoja ei siirretä sattumanvaraisesti. **Päätös 5.12.2026.** Jalkakäytävien leveydet haetaan Helsingin Liikenneväylät-aineistosta ja viedään neljän kunnan rakennukseen. Puolet viivasta on oletus ilman lähdettä. **Päätös 12.12.2026.** Kun väylällä on sekä OSM:n että Helsingin leveys, molemmat ovat ehdokkaita ja äänestävät muiden ehdokkaiden kanssa, katso Ajoradan reunat. OSM:n arvon aiempi ensisijaisuus poistuu. **Peruste.** Äänestys tehdään useasta lähteestä, ja painoilla ei ole lähdettä. Ratkaisee issuen [Leveys: OSM width vai Helsingin osan_leveys, kun molemmat löytyvät](https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/38).

Poistettu virheellinen data: OSM-tie 8034120 Minervankatu, `sidewalk=both`, on kahden lyhyen palan katu risteyksen keskellä, ja sen rakennetut jalkakäytävät kulkivat risteävän ajoradan yli ja saivat pareittain saman avaimen. **Päätös 5.12.2026.** Data pudotetaan aineistosta. **Peruste.** Kyseessä on kirjoitusvirhe, eikä neljällä viivalla ole vaikutusta. Tieltä ei rakenneta jalkakäytäviä.

Alueet, `area=yes`: aukio tai muu alue rakennetaan kuten OpenTripPlanner asetuksella `areaVisibility`. Alueen reuna on segmentteinä, ja lisäksi segmentit rakennetaan kumpaankin suuntaan kaikkien niiden reunasolmujen välille, jotka ovat yhteisiä muiden teiden kanssa, kun suora viiva niiden välillä pysyy alueen sisällä. Lähde: [OTP Build Configuration, areaVisibility](https://github.com/opentripplanner/OpenTripPlanner/blob/dev-2.x/doc/user/BuildConfiguration.md): "OTP attempts to calculate a path straight through an OSM area using the shortest way rather than around the edge of it". **Päätös 5.12.2026.** Noudatetaan tätä parasta käytäntöä, ja se kirjataan speksiin. Esimerkki: Lepakonaukio OSM 24693404, 34 reunasolmua, joista 11 on yhteisiä, eli enintään 55 yhteyttä. Alue, jolla on yli 200 solmua, jää ilman poikittaisia segmenttejä; 200 on OTP:n `maxAreaNodes`-oletusarvo ja tässä oletus, jota kalibroidaan myöhemmin.

### Kulkutapojen sivuttainen sijainti

**Standardi.** Tieliikennelaki 729/2018 13, 14, 18, 19 ja 58 §.

**Käyttötarkoitus.** Mihin kohtaan poikkileikkausta kunkin kulkutavan segmentin viiva piirretään.

**Historia.** Kaavio ja taulukko 9.12.2026, reunapolygonin äänestys ja oletusleveys 12.12.2026.

Kullakin kulkutavalla on oma segmenttinsä ja oma viivansa. Etäisyys mitataan keskiviivasta kulkusuunnan oikealle, W on Digiroadin ajoradan leveys. Auto on lähimpänä keskiviivaa, pyörä sen ja reunan välissä ja kävely uloimpana.

**Ajoradan reunat.** Etäisyydet mitataan ajoradan reunoista. Ensisijainen lähde on Helsingin ajorata-alue `avoindata:YLRE_Katu_ja_viherosat_ajorata_alue`: jokaisessa tien viivan pisteessä mitataan kohtisuoraan etäisyys yhdistetyn ajorata-alueen reunaan oikealle d_O ja vasemmalle d_V. Kunkin ajosuunnan viivat sijoitetaan oman puolen leveydestä d: auto 0,5 d, pyörä 0,75 d ja kävely d. Jos ajorata-aluetta ei ole, d on puolet Digiroadin leveydestä W, jolloin taulukon arvot 0,25 W, 0,375 W ja 0,5 W ovat sama asia. Jos kumpaakaan ei ole, W on oletus 6 m eli vähintään kaksi 3 m kaistaa, ja d on 3 m. Kun poikkileikkaus osuu risteävään ajorataan, käytetään lähimmän risteyksen ulkopuolisen pisteen etäisyyksiä. Lähteiden äänestys tehdään DuckDB:ssä leveyden äänestystaulussa, ja siirretyt viivat rakennetaan Rustissa. **Päätös 12.12.2026.** Kaistat sijoitetaan reunapolygonin ja keskilinjan väliin. **Peruste.** Käyttäjän päätös 12.12.2026, sanamuoto sessiorepossa. Päätös korvaa päätöksen 9.12.2026 kaistojen jaosta ajorata-alueen polygonille.

**Päätös 12.12.2026.** Reunapolygonin äänestyksessä on yksi ääni lähdettä kohden, ja painoja ei ole. Kaikki ehdokkaat äänestävät, myös kevyen liikenteen OSM:n `width` ja Helsingin `osan_leveys`. Tasapelin ratkaisee kiinteä lähdejärjestys, jossa tarkimmin mitattu lähde voittaa: Helsingin ajorata-alue, Helsingin `osan_leveys`, OSM:n `width`, Digiroadin leveys, tieluokan mediaanileveys ja oletusleveys. Esimerkiksi kun OSM:n `width` on 3 m ja `osan_leveys` 4 m, valitaan 4 m. Järjestys on käyttäjän päätös 13.12.2026. **Peruste.** Äänestys tehdään useasta lähteestä, ja painoilla ei ole lähdettä, joten ne lisätään vasta, kun data näyttää tarpeen. Lähdejärjestystä ei ole vielä kirjattu tähän.

**Päätös 13.12.2026, konfidenssi.** Tien reunan äänestyksessä reuna on konfidenssilla painotettu mediaani, ja kunkin äänestäjän konfidenssi mitataan datasta. Käyttäjän sanat: "paras olisi jos äänstäjiltä saataisiin konfidenssitasoja minkä perusteella etsitään konfidenssitasoilla kerrottu mediaan" ja konfidenssin lähteeksi valinta "Datasta mitattuna". **Tulkinta, koordinaattori 13.12.2026.** Tämä ei ole ristiriidassa yllä olevan päätöksen 12.12.2026 kanssa. Siinä kiellettiin painot, joille ei ole lähdettä, eli kiinteät painot ja lähteiden etusijajärjestys. Datasta mitattu konfidenssi on paino, jolla on lähde. Lähteitä ei karsita, ja kaikki lähteet oletetaan oikeiksi (käyttäjä 13.12.2026: "kyllä me oletetaan että kaikki annetut tiedot on oikeita. nämä tulee viranomaisilta."). Laserkeilaus on viranomaislähde ja siten tasavertainen äänestäjä. Kokeen toteutus on tieverkko reunaaanestys (reunaaanestys.rs). Konfidenssin kaavan muoto, kattavuus / (1 + MAD), on Oletus.

**Huomio 13.12.2026, katselmointi.** Yllä olevan päätöksen 12.12.2026 kappaleessa on kaksi ristiriitaa. Se luettelee lähdejärjestyksen ja sanoo järjestyksen olevan käyttäjän päätös 13.12.2026, mutta päättyy lauseeseen "Lähdejärjestystä ei ole vielä kirjattu tähän". Lisäksi kiinteä lähdejärjestys tasapelin ratkaisijana on etusija, jota konfidenssipäätös 13.12.2026 ei käytä. Kappaletta ei ole muutettu, koska se on operatiivista tekstiä. Käyttäjä päättää, poistetaanko lähdejärjestys tasapelin ratkaisijana vai kirjataanko se erikseen.

**Päätös 12.12.2026.** Oletusleveys 6 m säilyy, ja väylällä on aina vähintään kaksi kaistaa. **Peruste.** Käyttäjän päätös 12.12.2026, sanamuoto sessiorepossa. Kaksi kulkutapaa ei koskaan ole samalla viivalla, joten viivojen jättäminen keskiviivalle ei kelpaa. Oletusleveys on kaksi 3 m kaistaa.

**Johdettu 14.12.2026, harmonisoinnin suunta.** Harmonisoinnissa risteysryhmän rivi kiinnitetään edustajaan vain olemassa olevaa sallittua polkua pitkin. Jos polkua ei ole, ryhmää ei yhdistetä ja tilanne kirjataan varoituksena. Johdettu tietomalli.md:529 (koordinaattori, ei käyttäjän päätös). Commit 3d16d90.

**Johdettu 14.12.2026, leveysryhmä katkeaa risteykseen.** Saman levyisen osuuden leveysryhmä katkeaa haarautumissolmuun, eli solmuun, jossa on vähintään kolme suuntaa (läpikulkeva tie 2, päättyvä tie 1), joten haarautumisen eri puolilla olevat osuudet eivät jaa leveyttä. Kahden tien liitos (1 + 1) ei katkaise ryhmää, koska tie jatkuu samana osuutena, vaikka liitos on rivin 125 mukaan risteys suun luokittelussa. Tarkoitus: erottaa liikenneympyrän kehä ja siihen liittyvä haara. Johdettu tietomalli.md:125 (koordinaattori, ei käyttäjän päätös). Commitit 42799b1 ja b72ef40. Korjattu 14.12.2026: liitos ei katkaise ryhmää.

**Johdettu 14.12.2026, pelkkien suupisteiden ryhmä.** Jos leveysryhmässä on vain suupisteitä, ryhmä saa leveyden saman tien ja puolen lähimmästä ei-suupisteestä. Jos sellaista ei ole, käytetään Digiroadin leveyden puolikasta ja muuten 3 m eli oletusleveyden 6 m puolikasta. Tämä seuraa päätöksestä Päätös 13.12.2026, risteyksen suu (käyttäjän sanoin "vain tien leveys pätee, ja risteys on siihen aina levennys"). Johdettu tietomalli.md:573 (koordinaattori, ei käyttäjän päätös). Commit e45718c.

**Johdettu 14.12.2026, risteyssolmu asteesta.** Risteyssolmu on solmu, joka esiintyy useamman tien solmulistassa tai saman tien solmulistassa kahdesti, kuten osiossa Risteys. Kahden tien liitos on risteys, ja umpikuja, eli yhden tien pää ilman muita teitä, ei ole risteys. Astetta ei lasketa, eikä risteykseen vaadita astetta vähintään 3. Risteyssolmun kohdalla oleva poikkileikkaus on aina suu. Piste on risteyssolmussa, kun se on alle VALI_M/2 = 1 m päässä solmusta (johdettu: poikkileikkausväli 2 m). Johdettu tietomalli.md:125 (koordinaattori, ei käyttäjän päätös). Commitit 1b0b22f ja f756265. Korjattu 14.12.2026 katselmoinnissa: aiempi aste ≥ 3 poikkesi rivistä 125.

**Johdettu 14.12.2026, säteen osuma.** Poikkileikkauksen säteen osuma toiseen tiehen tekee pisteestä suun vain, jos osuttu tie kulkee pisteen palan jommankumman pään haarautumissolmun (vähintään kolme suuntaa) kautta. Peruste: säteen osuman tarkoitus on tunnistaa risteävä tie; 1+1-liitoksessa toinen tie on saman väylän jatke. Saman liikenneympyrän kehän palat eivät ole toistensa osumia. Johdettu tietomalli.md:125 (koordinaattori, ei käyttäjän päätös). Commit 889f3a7. Korjattu 14.12.2026: 1+1-liitos ei kelpaa säteen osumalle.

**Johdettu 14.12.2026, reiät.** Ulkoreunan reikä täytetään, ellei se ole kortteli tai liikenneympyrän keskisaareke. Kortteli on reikä, jonka sisällä on OSM-keskiviivoista muodostetun pinnan sisäpiste. Keskisaareke on reikä, jonka sisällä on liikenneympyrän kehän keskipiste. Johdettu käyttäjän sanoista 14.12.2026 "jos risteyksellä on reunat, sen sisään ei jätetä reunoja jos ei ole liikenneympyrä" ja tietomalli.md:565 (koordinaattori, ei käyttäjän päätös). Commitit 4ccfc5d ja caea384.

**Johdettu 14.12.2026, tien päätepiste.** Tien viimeinen piste on poikkileikkaus, joten reuna ulottuu tien loppuun. Johdettu tietomalli.md:565 (koordinaattori, ei käyttäjän päätös). Commit 54fa8b5.

**Johdettu 14.12.2026, Digiroad-linkin valinta.** Poikkileikkauksen Digiroad-linkki valitaan järjestyksessä taso, nimi, lähin. Sillan piste (OSM `bridge` tai `layer` > 0) valitsee ensin siltalinkin (`SILTA_ALIK` > 0). Maantason piste ohittaa siltalinkin, jos hakusäteellä on muu linkki. Seuraavaksi valitaan linkki, jonka `TIENIMI_SU` on sama kuin OSM-tien `name`, ja muuten lähin. `SILTA_ALIK`-koodit ovat Digitraffic Road Network, Tietolajien kuvaus 2/2026, luku 4.1.5: −11 tunneli, −3 ja −2 maan pinnan alla, −1 alikulku, 0 maan pinnalla ja 1–5 silta tasoilla 1–5. Johdettu tietomalli.md:336, taulukon rivi ajoradan leveys, ja tietomalli.md:544, taulukon rivi OSM-tiellä ei oneway-tagia ja Digiroadin AJOSUUNTA (koordinaattori, ei käyttäjän päätös). Commitit a9c5f35 ja 3189eba.

**Avoimet asiat 14.12.2026, reunaäänestys.**

- Rinnakkaiset ajoradat: säteen osuma lähes samansuuntaiseen yksisuuntaiseen ajorataan, 646 suupistettä 47 palassa alueella 00430. Samaan asiaan kuuluu rampin ja pääväylän limitys, esimerkiksi tiet 114 ja 179.
- 90 suppiloryhmää.
- Suppiloryhmiä 22, mitattu 14.12.2026 tilassa c2f01aa samalla määritelmällä kuin yllä oleva 90 (suppilopiste on ei-suupiste, jonka äänestetty leveys on yli 1,5 kertaa saman tien ja puolen ei-suupisteiden mediaani; suppiloryhmä koostuu vain suu- ja suppilopisteistä). Kuva sessiorepon ulkopuolella: kuvat-reunat/suppilo-5-pahinta.png.
- 24 yhden pisteen leveysryhmää, joissa lähin Digiroad-viiva poikkeaa vain suunnaltaan.
- Neljä maantason poikkileikkausta, joissa valittu Digiroad-linkki on risteävän tien, liittymän tai liikenneympyrän säteittäinen linkki, vaikka tien oma linkki on hakusäteellä 0,02–2,3 m kauempana: tie 132 i3, tie 220 i18, tie 251 i0 ja tie 308 i0 alueella 00430 (tila 3189eba). Sillan tapaukset 69 i20 ja 89 i15 korjasi tasosääntö. Lisätty 14.12.2026, koordinaattori.
- Kahden tien liitoksen (1 + 1) suupisteet: rivin 125 mukaan liitos on risteys, joten piste on suu ja sen reuna on suurempi tien leveydestä ja omasta äänestä. Viidessä suurimmassa piikissä (tiet 297 i0, 296 i6, 240 i113, 313 i0, 295 i0, alueella 00430) laserääni osuu 25–29 m päähän asfalttiin ajorata-alueen ulkopuolella, ja reuna levenee 2,0–4,0 m:stä 25,5–28,9 m:iin. Uusia liitossuupisteitä 653. Kuva kuvat-reunat/piikit-laser.png. Lisätty 14.12.2026, koordinaattori.

```text
keskiviiva 0                    0,25 W        0,375 W       reuna 0,5 W
|                               |             |             |
1 katu ilman jalkakäytävää      auto          pyörä         kävely
2 maantie pientareella          auto                        | piennar: pyörä ajosuuntaan, kävely vastasuuntaan
3 katu, jalkakäytävä tagina     auto          pyörä         jalkakäytävä
4 katu, jalkakäytävä erikseen   auto          pyörä         ... oma OSM-geometria
7 moottoritie                   auto
```

| Skenaario | Ehto | Auto | Pyörä | Kävely | Lähde |
|---|---|---|---|---|---|
| 1 katu ilman jalkakäytävää | `sidewalk=no`, ei piirrettyä kävelyväylää | 0,25 W | 0,375 W | 0,5 W, vastaantulevaa liikennettä kohti | 13 § 2 ja 3 mom, 19 § |
| 2 maantie pientareella | `shoulder=*` | 0,25 W | pientareella ajosuuntaan | pientareella vastasuuntaan | 13 §, 18 § 2 mom |
| 3 katu, jalkakäytävä tagina | `sidewalk=both/left/right/yes` | 0,25 W | 0,375 W, ellei pyöräkaistaa tai pyörätietä | jalkakäytävä 0,5 W | 13 § 1 mom |
| 4 katu, jalkakäytävä erikseen | `sidewalk=separate` tai rinnakkain tunnistettu | 0,25 W | 0,375 W, ellei pyöräkaistaa tai pyörätietä | oma OSM-geometria | 13 § 1 mom |
| 5 pyöräkaista tai pyörätie tagina | `cycleway:*=lane/track` | 0,25 W | oma segmentti sille puolelle | kuten 1, 3 tai 4 | 18 § |
| 6 eroteltu pyörä- ja kävelytie | `segregated=yes` | – | w/4 kadun puolelle | w/4 kadusta poispäin | rivi `segregated=yes` |
| 7 moottoritie | `highway=motorway` | 0,25 W | – | – | 58 § |
| 8 pihakatu | `highway=living_street` | keskiviiva | keskiviiva | keskiviiva | 14 § |
| 9 yksisuuntainen ajorata | `oneway=yes` tai `AJOSUUNTA` 3/4 | 0 | 0,375 W | 0,5 W | 19 § |
| leveys tuntematon | ei reunapolygonia eikä Digiroadin leveyttä, W on oletus 6 m | 0,25 W eli 1,5 m | 0,375 W eli 2,25 m | 0,5 W eli 3 m | päätös 12.12.2026, korvaa päätöksen 5.12.2026 |

**Päätös 9.12.2026.** Kävely, pyöräily ja autoilu tehdään ajoradalla omina segmentteinään omille viivoilleen, kävely uloimpana. **Peruste.** Käyttäjän päätös 9.12.2026, sanamuoto sessiorepossa; rivi kävelyn segmentti, kaksisuuntainen väylä: "Kävely tehdään kumpaankin suuntaan omana segmenttinään". **Peruste.** Pyöräilijä ja kävelijä eivät voi kulkea päällekkäin, sanamuoto sessiorepossa.

**Oletus.** Pyörän etäisyys 0,375 W on ajokaistan ulomman puolikkaan keskikohta. Laki sanoo vain "niin lähellä ajoradan oikeaa reunaa kuin turvallisuutta vaarantamatta on mahdollista", 19 §, eikä lukua ole muualla.

**Oletus.** Pientareen leveyttä ei ole Digiroadissa, joten piennar piirretään ajoradan reunaan 0,5 W.

### Poikkileikkaus risteävällä ajoradalla

**Käyttäjän polku.** [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen.

**Historia.** 13.12.2026.

**Päätös 13.12.2026, sillat ja rampit.** Sillat ja rampit ovat tavallisia ajoratoja. Eri tasolla kulkeva ajorata ei katkaise alla tai päällä kulkevan tien reunaviivaa, eikä sen kohtaa käytetä reunan mittaukseen. Jos reuna ei näy, esimerkiksi ilmakuvassa sillan alla, reunaviivalla on siinä kohdassa vähemmän ääniä, ja reuna määräytyy jäljellä olevasta datasta. **Peruste.** Käyttäjän sanat: "Niin, sillat ja rampit on kaistoja siinä missä muutkin." ja "No sitten reunaviivalle on vaan vähemmän äänestysdataa, jos ei näy ilmakuvassa. Mitä sitten?" Eritasoliittymässä ramppi tai silta ylittää ajoradan ilman yhteistä OSM-solmua. Siksi kohta ei ole risteys osion Risteys määritelmän mukaan, eikä osion Ajoradan reunat sääntö risteävästä ajoradasta koske sitä sanamuotonsa mukaan.

**Päätös 13.12.2026, liikenneympyrät.** Liikenneympyrä käsitellään kuten muut poikkeuksellisen muotoiset risteykset. Se on tavallinen tasoristeys, ja siihen sovelletaan samoja risteyssääntöjä kuin muihin risteyksiin, myös osion Ajoradan reunat sääntöä lähimmästä risteyksen ulkopuolisesta pisteestä. **Peruste.** Käyttäjän sanat: "liikenneympyrää käsitellään niin kuin muitakin poikkeuksellisen muotoisia risteyksiä. ei siinä ole mitään tasoristeystä mikä olisi piilossa".

**Päätös 13.12.2026, risteyksen suu.** Osion Ajoradan reunat sääntö "Kun poikkileikkaus osuu risteävään ajorataan, käytetään lähimmän risteyksen ulkopuolisen pisteen etäisyyksiä" tulkitaan näin: säde osuu risteävään ajorataan, kun se leikkaa sellaisen tien, joka jakaa solmun mitattavan tien kanssa (osio Risteys). Silloin sen puolen etäisyytenä käytetään saman palan lähimmän mitatun risteyksen ulkopuolisen pisteen etäisyyttä. Eri tasossa ylittävä tie ei ole risteys. **Peruste.** Koordinaattorin tulkinta 13.12.2026, johdettu osiosta Risteys ja yllä olevasta siltapäätöksestä, jossa käyttäjä sanoi: "Niin, sillat ja rampit on kaistoja siinä missä muutkin."

**Päätös 13.12.2026, mittaamaton piste.** Kun tien pisteen puoli on Helsingin ajorata-alueen ulkopuolella, siltä lähteeltä ei tule ääntä. Pisteelle ei kopioida lähimmän pisteen arvoa, vaan reuna määräytyy niistä lähteistä, joilla on mittaus. Jos yhdelläkään lähteellä ei ole mittausta, käytetään nykyistä varalähdettä: ensin Digiroadin leveyden puolikasta ja sen puuttuessa oletusta 3 m. **Peruste.** Käyttäjän sanat: "reunaviivalle on vaan vähemmän äänestysdataa, jos ei näy". Koordinaattorin tulkinta 13.12.2026.

**Päätös 13.12.2026, reuna ei näy säteen matkalla.** Kun säde ei löydä ajorata-alueen reunaa säteen enimmäispituuden matkalla, puoli on mittaamaton eikä mitattu. Siltä lähteeltä ei tule ääntä, eikä risteyksen suun piste saa siltä arvoa. Säteen enimmäispituus on Oletus, osio Oletukset, joita kalibroidaan myöhemmin. **Peruste.** Käyttäjän sanat: "reunaviivalle on vaan vähemmän äänestysdataa, jos ei näy". Koordinaattorin tulkinta 13.12.2026.

### Viivan tasoitus

**Käyttäjän polku.** [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen.

**Standardi.** Ei tunnettua standardia. Menetelmät ovat Chaikinin kulmanleikkaus ja liukuva mediaani.

**Käyttötarkoitus.** Sivuun siirretyn viivan tasoitus niin, ettei risteyksen suu levitä viivaa.

**Historia.** 12.12.2026.

Siirretty viiva tasoitetaan kahdella menetelmällä. Chaikinin kulmanleikkaus tehdään 4 kierrosta. Liukuva mediaani lasketaan 9 pisteen ikkunalla, eli kunkin pisteen ja sen 4 naapurin molemmin puolin. Viivan päissä ikkuna on yksipuolinen, koska viivan pää on risteyksessä, jonka suu levittäisi reunan. Risteyksen suu on enintään 4 pistettä, ja mediaani estää sitä levittämästä viivaa.

**Oletus.** Luvut 4 kierrosta ja 9 pisteen ikkuna ovat oletuksia, koska niille ei ole lähdettä.

**Päätös 12.12.2026.** Tasoitus siirtää viivaa vain sivusuunnassa, ja viivan pituus mitataan tasoittamattomasta viivasta. **Peruste.** Kulkutieverkon harmonisoinnin rajat 30 m, 25 m ja 22 m on johdettu pituudesta, katso rivi kulkutieverkon harmonisointi. Pituuden pitää siksi tulla viivasta, jota tasoitus ei ole muuttanut.

### Pintakerros

**Käyttäjän polku.** [Tieverkon kehityskartta](kayttajapolut.md#tieverkon-kehityskartta).

**Standardi.** OSM wiki [Key:surface](https://wiki.openstreetmap.org/wiki/Key:surface).

**Käyttötarkoitus.** Kävelyrivien pinnan väritys kehitysnäkymässä.

**Historia.** 12.12.2026.

Pintatieto ei kuulu tieverkon tuotantoformaattiin, vaan se on kehitysnäkymän sivutiedostossa. Rivi jaetaan osiin OSM-teiden kaarten mukaan, ja jokaisella osalla on pintaluokka.

**Päätös 12.12.2026.** Varapinta tulee vain, kun rivillä ei ole yhtäkään tunnistettua kaarta. Silloin koko rivi on yksi tuntematon osa. Osittainen varapinta on uusi päätös, jota ei ole tehty. **Peruste.** Tietomalli kirjataan ennen koodia, ja koodin nykyinen käytös kirjataan speksiin sellaisenaan.

### Liikkumismuodot tageista

**Käyttäjän polku.** [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus
.
**Standardi.** OSM-wiki [Access restrictions, Finland](https://wiki.openstreetmap.org/wiki/OSM_tags_for_routing/Access_restrictions#Finland) ja [Key:bicycle](https://wiki.openstreetmap.org/wiki/Key:bicycle), tieliikennelaki 729/2018.

**Käyttötarkoitus.** Segmentin liikkumismuodot kenttään `tags`.

**Historia.** 5.12.2026.

| Ehto OSM-tiellä | Liikkumismuodot | Lähde | Käyttäjän polku |
|---|---|---|---|
| `highway=cycleway` ilman `foot`-tagia tai `foot=no` | vain pyöräily | päätös 5.12.2026, jalankulkija ei saa kulkea pyörätiellä, jolla ei ole foot-tagia | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `highway=cycleway` ja `foot=yes` tai `foot=designated` | pyöräily ja kävely | sama, `foot=designated` päätös 5.12.2026 | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `highway=cycleway` ilman `foot`-tagia, vaikka tieliikennelain 13 § 2 momentti sallii jalankulkijan käyttää pyörätien reunaa | ei kävelyä | päätös 5.12.2026, pyörätiellä kävelemisestä ei varmaan saa sakkoa, mutta sitä ei tarvitse fasilitoida | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `highway=path`, ei `bicycle=no` | kävely, juoksu ja pyöräily | päätös 5.12.2026, pyöräily on mukana, koska poluilla saa yleensä pyöräillä, jos ei ole erikseen kielletty | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `highway=path` ja `bicycle=no` | kävely ja juoksu | sama | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `highway=path`, `highway=pedestrian` tai `highway=track` ja `bicycle=use_sidepath` | kävely ja juoksu, sama kuin `bicycle=no` | OSM wiki [Key:bicycle](https://wiki.openstreetmap.org/wiki/Key:bicycle) | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `surface=woodchips`, pururata | kävely ja juoksu | päätös 5.12.2026, pururata tunnistetaan vain tagilla surface=woodchips, ei pyöräilyyn; päätös 9.12.2026, pururadalla saa kävellä; hiihto ei määräydy pururadasta vaan ladun omasta datasta, issue 30, vaikka latu kulkee usein pururadalla talvella | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `highway=footway` ja `bicycle=yes` tai `bicycle=designated` | kävely, juoksu ja pyöräily | päätös 5.12.2026, pyöräily vain tagilla bicycle=yes tai designated, tieliikennelaki 729/2018 18 §: jalkakäytävällä saa ajaa polkupyörää vain alle 12-vuotias | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `highway=footway` ilman `bicycle=yes` tai `designated` | kävely ja juoksu | sama | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `highway=pedestrian`, ei `bicycle=no` | kävely, juoksu ja pyöräily | tieliikennelaki 729/2018 2 § 17 kohta: kävelykatu on "jalankulku- ja polkupyöräliikenteelle tarkoitettua", sama periaate kuin poluilla | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `highway=track`, ei `bicycle=no` | kävely, juoksu ja pyöräily | OSM-wiki [Access restrictions, Finland](https://wiki.openstreetmap.org/wiki/OSM_tags_for_routing/Access_restrictions#Finland), päätös 5.12.2026; Suomen oletus bicycle yes | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `highway=bridleway` ja `bicycle=yes` tai `bicycle=designated` | kävely, juoksu ja pyöräily | OSM-wiki [Access restrictions, Finland](https://wiki.openstreetmap.org/wiki/OSM_tags_for_routing/Access_restrictions#Finland), päätös 5.12.2026; Suomen oletus bicycle no | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `highway=bridleway` ilman `bicycle=yes` tai `designated` | kävely ja juoksu | sama | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| `bicycle=dismount` | ei pyöräilyä, koska pyörää taluttava kulkee jalan. Esimerkiksi OSM-tie 982934837, kävelykatu, jolla on `bicycle=dismount` ja `foot=designated`, saa kävelyn ja juoksun mutta ei pyöräilyä | **Päätös 12.12.2026.** Käyttäjän päätös 9.12.2026 dataa tarkastettaessa, OSM wiki [Key:bicycle](https://wiki.openstreetmap.org/wiki/Key:bicycle) | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |

### Tieverkon sallitut tiet ja pääsysuodatin

**Käyttäjän polku.** [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus
.
**Standardi.** OSRM-profiilit foot.lua, bicycle.lua ja car.lua.

**Käyttötarkoitus.** Mitkä tiet tulevat tieverkkoon millekin kulkutavalle.

**Historia.** Sallitut arvot ja yksi verkko 5.12.2026, `forestry` ja `agricultural` kävelylle 8.12.2026.

**Päätös 5.12.2026.** Hyväksytään kaikki kolme seuraavaa päätöstä, ja tehdään yksi verkko:

1. Tieverkkoon otetaan vain kulkutavan sallituissa `highway`-arvoissa olevat tiet. Lista korvaa aiemman poissulkuluettelon.
2. Pyöräilyssä sallitaan myös `footway`, `pedestrian` ja `steps`. Ristiriita osion Liikkumismuodot tageista kanssa ratkaistiin sen hyväksi: `footway`, `pedestrian` ja `steps` pyöräilylle osion Liikkumismuodot tageista mukaan, joka ei salli `steps`-tielle pyöräilyä. **Päätös 5.12.2026.** Noudatetaan liikkumismuotojen sääntöä.
3. Tehdään yksi verkko, jossa jokaiselle tielle merkitään sallitut kulkutavat.

Sallitut `highway`-arvot ja pääsysuodatin tulevat OSRM-profiileista [foot.lua](https://github.com/Project-OSRM/osrm-backend/blob/master/profiles/foot.lua), [bicycle.lua](https://github.com/Project-OSRM/osrm-backend/blob/master/profiles/bicycle.lua) ja [car.lua](https://github.com/Project-OSRM/osrm-backend/blob/master/profiles/car.lua).

| Kulkutapa | Sallitut `highway`-arvot | Käyttäjän polku |
|---|---|---|
| kävely | `primary`, `primary_link`, `secondary`, `secondary_link`, `tertiary`, `tertiary_link`, `unclassified`, `residential`, `living_street`, `service`, `track`, `path`, `steps`, `pedestrian`, `platform`, `footway` | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| pyöräily | `cycleway`, `primary`, `primary_link`, `secondary`, `secondary_link`, `tertiary`, `tertiary_link`, `residential`, `unclassified`, `living_street`, `service`, `track`, `path`, `footway` vain tageilla `bicycle=yes` tai `designated`, `pedestrian` ellei `bicycle=no` | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| autoilu | `motorway`, `motorway_link`, `trunk`, `trunk_link`, `primary`, `primary_link`, `secondary`, `secondary_link`, `tertiary`, `tertiary_link`, `unclassified`, `residential`, `living_street`, `service`, `winter_road`, `ice_road` | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |

| Kulkutapa | Luettava tagi, ensimmäinen osuma voittaa | Estävät arvot | Käyttäjän polku |
|---|---|---|---|
| kävely | `foot`, `access` | `no`, `delivery`, `use_sidepath`, viljelykaudella `agricultural` | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| pyöräily | `bicycle`, `vehicle`, `access` | `no`, `agricultural`, `forestry`, `delivery`, `use_sidepath`, `dismount` | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| autoilu | OSRM:n `access_tags`-hierarkia, [car.lua](https://github.com/Project-OSRM/osrm-backend/blob/master/profiles/car.lua) | `no`, `agricultural`, `forestry`, `emergency`, `psv`, `taxi`, `bus`, `foot`, `restricted`, `military`, `official`, `customers`, `delivery`, `destination`, `permit`, `residents` ja muut samassa tiedostossa | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |

**Päätös 8.12.2026.** Arvo `forestry` ei estä kävelyä, ja `agricultural` estää kävelyn vain viljelykaudella. **Peruste.** Käyttäjä: "ei forestry estä kävelemistä suomessa" ja "agricultural vain viljelykaudella". Pyöräilyn estävät arvot pysyvät ennallaan. Avoin kohta: miten viljelykausi toteutetaan, kun aluetiedosto on sama koko sovellusversion ajan. Vuodenaikaan sidottu talvikausi on issue 31.

Tämä on lähtökohta, jota tarkistetaan toteumadatalla, ks. [issue 36](https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/36). Säännöt ovat tieverkon rakennuksessa `tieverkko/src/osm.rs`, funktio `allowed_modes`: segmentin liikkumismuodot ovat osion Liikkumismuodot tageista muodot, joista poistetaan ne, joita tämän osion taulukot eivät salli. Tie, jolla ei ole yhtään sallittua kulkutapaa, jää pois. Ristiriidassa osio Liikkumismuodot tageista voittaa, kuten päätöksessä, jonka mukaan noudatetaan liikkumismuotojen sääntöä: osion Liikkumismuodot tageista pyörätien kävely ja `bridleway`-tien pyöräily sallitaan, vaikka OSRM:n listoissa niitä ei ole. Lähteiden luku `tieverkko/src/lahteet.rs` ottaa tiet, joiden `highway` on listassa `HW`, ilman pääsysuodatinta. **Päätös 5.12.2026.** Tämä toteutetaan ensin.

### Parantaminen käyttödatasta

**Käyttäjän polku.** ei polkua
.
**Standardi.** Ei tunnettua standardia.

**Käyttötarkoitus.** Tieverkon liikkumismuotojen korjaus toteutuneista reiteistä.

**Historia.** 5.12.2026.

Kun käyttödataa kertyy, tieverkkoa parannetaan käyttäjien toteutuneiden reittien perusteella. **Päätös 5.12.2026.** Kun saadaan käyttödataa, katuverkostoa voidaan parantaa toteutuneiden reittien perusteella. Parannukset tehdään tieverkon rakennukseen, jolloin kentän `tags` liikkumismuodot muuttuvat ilman sovelluksen muutosta. Issue [Tieverkon parantaminen käyttäjien toteutuneista reiteistä](https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/32).

### Oletukset, joita kalibroidaan myöhemmin

**Käyttäjän polku.** [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen
.
**Standardi.** Alueen solmuraja on OpenTripPlannerin `maxAreaNodes`. Muille ei tunnettua standardia.

**Käyttötarkoitus.** Rakennuksen raja-arvot, joita kalibroidaan.

**Historia.** 5.12.2026.

**Päätös 5.12.2026.** Oletukset kirjataan, ja mainitaan, että niitä kalibroidaan myöhemmin. Näille arvoille ei ole lähdettä. Osa on luettu yhden alueen jakaumasta. Kalibrointi: issue [Tieverkon rakennuksen oletusarvojen kalibrointi oikealla datalla](https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/34).

| Oletus | Arvo | Käyttäjän polku |
|---|---|---|
| Digiroad-liitoksen etäisyys | 8 m | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen |
| Digiroad-liitoksen suuntaero | 30° | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen |
| palvelutien liitos nimen perusteella | OSM `name` sama kuin Digiroadin nimi | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen |
| rinnakkaisen jalkakäytävän etäisyys | katso Rinnakkaisen jalkakäytävän tunnistus | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| rinnakkaisen jalkakäytävän suuntaero | 20° | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| rinnakkaisen jalkakäytävän osuus pituudesta | 60 % | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| alueen poikittaisten segmenttien solmuraja | 200, OTP `maxAreaNodes` | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| Helsingin leveyden liitos väylään | yli puolet väylän viivasta alueen sisällä | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen |
| suojatien läheisyys X | metrimäärä päättämättä. Lähde tieliikennelaki 729/2018 16 §, joka ei anna metrimäärää | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| reunan äänestyksen konfidenssi | kattavuus / (1 + MAD metreinä), tieverkko/src/reunaaanestys.rs | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen |
| ajoradan reunan säteen enimmäispituus `REUNA_JANA_M` | 40 m, tieverkko/src/aanestys.rs | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen |
| reunaäänestyksen säde `SADE_M` | 30 m, tieverkko/src/reunaaanestys.rs | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen |
| reunaäänestyksen poikkileikkausväli `VALI_M` | 2 m, tieverkko/src/reunaaanestys.rs | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen |
| reunakiven kaltevuusraja | alueen kaltevuuden 98 %:n persentiili, tieverkko/src/reunaaanestys.rs | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen |

## Jakso

**Käyttäjän polku.** [Tallennus](kayttajapolut.md#tallennus), jakson keruu ja tallennus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin
.
**Standardi.** Ei tunnettua standardia.

**Käyttötarkoitus.** Peräkkäisten segmenttien kokoaminen ja lyhyiden jaksojen hylkäys.

**Historia.** Kuuden sekunnin sääntö muutettiin kolmeksi sekunniksi 6.12.2026.

Lähde: speksin päätös. Jakso on joukko peräkkäisiä segmenttejä, jotka kerätään yhteen siihen asti, kunnes segmentin nopeus on eri nopeusluokassa kuin jakso. Jakso tallennetaan, jos se kuljettiin vähintään kolmessa sekunnissa, src/jakso.ts. **Päätös 6.12.2026.** Kuuden sekunnin sääntö muutetaan kolmeksi sekunniksi. **Peruste.** Kokeilu oikealla datalla, ja raja validoidaan oikealla datalla. Jaksoa ei tallenneta omana tietonaan, vaan sen segmentit tallennetaan yksitellen.

| Tieto | Arvo | Lähde | Käyttäjän polku |
|---|---|---|---|
| nopeusluokat | 3–6, 6–8, 8–12, 12–15, 15–18, 18–25, 25–30, 30–40, 40–50, 50–60, 60–70, 70–80, 80–100, 100–120, 120–140 ja yli 140 km/h | väriasteikon askeleet | [Tallennus](kayttajapolut.md#tallennus), jakson keruu ja tallennus; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin |
| pienin kesto | 3 s | käyttäjän päätös | [Tallennus](kayttajapolut.md#tallennus), jakson keruu ja tallennus |
| pienin nopeus | 3 km/h | käyttäjän päätös | [Tallennus](kayttajapolut.md#tallennus), jakson keruu ja tallennus |

Missä: tiedosto [src/jakso.ts](src/jakso.ts).

Kartan väriasteikko tiedostossa [app/map.ts](app/map.ts) käyttää samoja askeleita.

## Sujuvuus

**Käyttäjän polku.** [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin; [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), suunnat erikseen; [Datan poisto](kayttajapolut.md#datan-poisto), kartan päivitys
.
**Standardi.** Ei tunnettua standardia. Kenttien nimet tulevat maas-serveristä.

**Käyttötarkoitus.** Kartan väri segmentille ja kulkutavalle.

**Historia.** Viimeisin suunta päällimmäiseksi 5.12.2026.

Lähde: speksin päätös. Sujuvuus on saman segmentin ja kulkutavan `average_speed`-arvojen keskiarvo ja kulkukertojen määrä. Kartta piirtää sen segmentin alku- ja loppusolmun väliin. Segmentin kaksi kulkusuuntaa piirretään samalle viivalle, kun tieverkon rakennus ei ole siirtänyt niitä tunnetun leveyden perusteella eri viivoiksi, ja kartta piirtää ne siinä järjestyksessä, jossa niitä on viimeksi kuljettu, jolloin viimeksi kuljettu suunta on päällä. Järjestys tulee rivien aikajärjestyksestä, eikä sitä tallenneta kenttään. **Päätös 5.12.2026.** Oletuksena kartalle piirretään viimeisin reitti päälle.

| Kenttä | Tyyppi | Yksikkö | Käyttäjän polku |
|---|---|---|---|
| avain | `start_node`, `end_node` ja `mode` | | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin; [Datan poisto](kayttajapolut.md#datan-poisto), kartan päivitys |
| `speed` | luku | m/s | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin |
| `count` | kokonaisluku | | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin |

Missä: tyyppi `FluencyEntry` tiedostossa [src/types.ts](src/types.ts) ja laskenta tiedostossa [src/fluency.ts](src/fluency.ts).

Kenttien nimet `speed` ja `count` tulevat maas-serveristä, joka laski saman `AVG(speed)` ja `COUNT(*)` taulusta `route`. Avoin: tyypin nimi `FluencyEntry` ei tule mistään lähteestä.

## Raakadata

**Käyttäjän polku.** [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana; [Raakadata](kayttajapolut.md#raakadata), suodatin; [Raakadata](kayttajapolut.md#raakadata), Virta; [Raakadata](kayttajapolut.md#raakadata), Viimeisimmät; [Raakadata](kayttajapolut.md#raakadata), kulkutavan automaattinen vaihto. Poista segmentit ja Poista raakadata: [Datan poisto](kayttajapolut.md#datan-poisto).
.
**Standardi.** Androidin rajapinnat Location, GnssClock, GnssMeasurement, GnssAutomaticGainControl, SensorEvent, ScanResult, ScanRecord, BatteryManager ja PowerManager, Google Play -palveluiden Activity Recognition, MediaPipe Audio Classifier, aika Unix-millisekunteina kuten `Location.getTime()`, värit Okabe–Ito-paletista ja asetukset SharedPreferencesissä.

**Käyttötarkoitus.** Kaikki puhelimen keräämä data vain puhelimeen läpinäkyvyyden vuoksi.

**Historia.** Taulut, suodatin, näkymät, säilytys ja tyhjennys 5.12.2026.

Lähde: käyttäjän päätökset 5.12.2026, kirjattu tiedoston [kayttotapaukset.md](kayttotapaukset.md) osioon "Päätetyt valinnat": GPS-pisteet tallennetaan raakadatana läpinäkyvyyden vuoksi, ja liikkumistavan ja askelten tunnistukseen käytetään Activity Recognition -rajapintaa sekä askelmittaria ja askeltunnistinta. Kenttien nimet ovat lähderajapintojen omat. Taulut ovat puhelimen omassa raakadatatiedostossa, ja ne on toteutettu issuessa 13.

| Taulu | Lähde | Yksi rivi | Kentät | Käyttäjän polku |
|---|---|---|---|---|
| `fused` | taustasijaintiliitännäisen `Location`, Fused Location Provider | sijaintipiste | `time, latitude, longitude, accuracy, altitude, altitudeAccuracy, speed, bearing, simulated` | [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana |
| `location` | Androidin `LocationManager`, luokka `Location` | sijaintipiste lähteittäin | `provider, time, elapsedRealtimeNanos, elapsedRealtimeUncertaintyNanos, latitude, longitude, accuracy, altitude, verticalAccuracyMeters, mslAltitudeMeters, mslAltitudeAccuracyMeters, speed, speedAccuracyMetersPerSecond, bearing, bearingAccuracyDegrees, isMock` | [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana |
| `gnss_clock` | `GnssClock` | mittauskerta | `time, timeNanos, hardwareClockDiscontinuityCount, elapsedRealtimeNanos, elapsedRealtimeUncertaintyNanos, timeUncertaintyNanos, leapSecond, fullBiasNanos, biasNanos, biasUncertaintyNanos, driftNanosPerSecond, driftUncertaintyNanosPerSecond, referenceConstellationTypeForIsb, referenceCarrierFrequencyHzForIsb, referenceCodeTypeForIsb` | [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana |
| `gnss_measurement` | `GnssMeasurement` | satelliitti mittauskerralla | `time, timeNanos, svid, constellationType, state, timeOffsetNanos, receivedSvTimeNanos, receivedSvTimeUncertaintyNanos, cn0DbHz, basebandCn0DbHz, snrInDb, pseudorangeRateMetersPerSecond, pseudorangeRateUncertaintyMetersPerSecond, accumulatedDeltaRangeState, accumulatedDeltaRangeMeters, accumulatedDeltaRangeUncertaintyMeters, multipathIndicator, carrierFrequencyHz, codeType, fullInterSignalBiasNanos, fullInterSignalBiasUncertaintyNanos, satelliteInterSignalBiasNanos, satelliteInterSignalBiasUncertaintyNanos` | [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana |
| `gnss_agc` | `GnssAutomaticGainControl` | signaalikaista mittauskerralla | `time, timeNanos, constellationType, carrierFrequencyHz, levelDb` | [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana |
| `ble_scan` | Bluetooth LE `ScanResult` | vastaanotettu mainos | `time, timestampNanos, address, rssi, txPower, isLegacy, isConnectable, dataStatus, primaryPhy, secondaryPhy, advertisingSid, periodicAdvertisingInterval` | [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana |
| `ble_record` | Bluetooth LE `ScanRecord` | mainoksen sisältö | `time, timestampNanos, address, advertiseFlags, deviceName, txPowerLevel, serviceUuids, serviceSolicitationUuids, manufacturerSpecificData, serviceData, bytes` | [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana |
| `sensor_event` | `SensorEvent` | kiihtyvyys- tai gyroskooppimittaus | `time, timestamp, sensorType, x, y, z, accuracy, firstEventAfterDiscontinuity` | [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana |
| `step_detector` | askeltunnistin, `TYPE_STEP_DETECTOR` | askel | `time, timestamp` | [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana |
| `step_counter` | askelmittari, `TYPE_STEP_COUNTER` | askelmäärän muutos | `time, timestamp, steps` | [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana |
| `activity_transition` | Activity Recognition, `ActivityTransitionEvent` | liikkumistavan vaihdos | `time, elapsedRealTimeNanos, activityType, transitionType` | [Raakadata](kayttajapolut.md#raakadata), kulkutavan automaattinen vaihto |
| `activity_recognition` | Activity Recognition, `ActivityRecognitionResult` ja `DetectedActivity` | todennäköinen liikkumistapa | `time, elapsedRealtimeMillis, type, confidence` | [Raakadata](kayttajapolut.md#raakadata), kulkutavan automaattinen vaihto |
| `audio_classifier` | MediaPipe Audio Classifier, `AudioClassifierResult`, `ClassificationResult`, `Classifications` ja `Category`, issue [18](https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/18) | luokka yhdessä 0,975 sekunnin ikkunassa | `time, timestampMs, headIndex, headName, index, score, categoryName, displayName` | [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana |
| `audio_record` | Androidin `AudioRecord` ja `AudioTimestamp`, issue [19](https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/19) | kymmenen minuutin FLAC-tiedosto | `time, framePosition, nanoTime, audioSource, sampleRate, file` | [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana |
| `leg` | osamatka `activity_transition`-rivin ENTER-vaihdoksesta, issue [20](https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/20) | yhden kulkutavan aikaväli | `time, elapsedRealTimeNanos, activityType, start_timestamp, end_timestamp` | [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana |
| `mode_switch` | kulkutavan vaihto sovelluksessa, issue [20](https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/20) | vaihto | `time, mode, source` | [Raakadata](kayttajapolut.md#raakadata), kulkutavan automaattinen vaihto; [Tallennus](kayttajapolut.md#tallennus), kulkutavan valinta |
| `battery_changed` | Androidin `ACTION_BATTERY_CHANGED`-ilmoituksen `BatteryManager.EXTRA_*`-kentät. `voltage` on millivoltteina ja `temperature` celsiuksen kymmenyksinä. `cycle_count` on API 34:stä alkaen. `charging_status` on ilmoituksen `android.os.extra.CHARGING_STATUS`. `current_event` ja `hv_charger` ovat Samsungin lisäkenttiä | ilmoitus | `time, level, scale, status, health, plugged, present, voltage, temperature, technology, cycle_count, charging_status, current_event, hv_charger` | [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana |
| `battery_property` | `BatteryManager.getIntProperty` ja `getLongProperty`. Virrat ovat mikroampeereina, ja positiivinen arvo on latausta. `voltage` on viimeisimmän `ACTION_BATTERY_CHANGED`-ilmoituksen millivoltit. `power` on teho watteina, `current_now` kertaa `voltage`. `power_save_mode` on `PowerManager.isPowerSaveMode` | mittaus kerran sekunnissa | `time, current_now, current_average, charge_counter, energy_counter, capacity, voltage, power, power_save_mode` | [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana |
| `thermal_status` | `PowerManager.getCurrentThermalStatus` ja `getThermalHeadroom(0)`, Android 10:stä alkaen | lämpökuristuksen tila | `time, status, headroom` | [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana |

Liitokset ja arvot:

- `time` on kaikissa tauluissa tapahtuman oikea aika Unix-millisekunteina, sama nimi ja yksikkö kuin Androidin `Location.getTime()`. Tauluissa `fused`, `location` ja `activity_recognition` sen antaa rajapinta. Tauluissa `battery_changed`, `battery_property` ja `thermal_status` se on kirjoitushetken `System.currentTimeMillis()`. Muissa kolmessatoista taulussa liitännäinen laskee sen tapahtuman käynnistyksestä mitatusta ajasta: `time = System.currentTimeMillis() − (SystemClock.elapsedRealtimeNanos() − tapahtuman nanosekunnit) / 1 000 000`. GNSS-tauluissa tapahtuman nanosekunnit ovat saman mittauskerran `GnssClock.getElapsedRealtimeNanos()`, ja jos se puuttuu, `time` on mittauskerran vastaanottohetki. Muut sarakkeet tallennetaan sellaisinaan. **Päätös 5.12.2026.** Kaikkiin tauluihin lisätään oikea aika sarakkeeseen `time`.
- `timeNanos` yhdistää GNSS-mittaukset ja vahvistuksensäädön saman mittauskerran kellotietoihin. Kentät `timeNanos` taulussa `gnss_agc` ja `address` taulussa `ble_record` ovat liitoksia, eivät lähdeluokan kenttiä.
- `gnss_measurement`-taulusta on jätetty pois vanhentuneet kentät `carrierCycles`, `carrierPhase`, `carrierPhaseUncertainty` ja `automaticGainControlLevelDb` sekä vain järjestelmäsovelluksille tarkoitetut `satellitePvt` ja `correlationVectors`.
- `step_detector`-anturin arvo on aina 1.0, joten sitä ei tallenneta. `steps` on askelmäärä puhelimen käynnistyksestä, ja se nollautuu vain uudelleenkäynnistyksessä.
- `transitionType` on 0 (`ENTER`) tai 1 (`EXIT`). Vaihdoksina tunnistetaan `IN_VEHICLE` (0), `ON_BICYCLE` (1), `STILL` (3), `WALKING` (7) ja `RUNNING` (8). Arvioissa ovat lisäksi `ON_FOOT` (2), `UNKNOWN` (4) ja `TILTING` (5). `confidence` on 0–100.
- Satelliittijärjestelmien koodit `constellationType`: 1 GPS, 3 GLONASS, 4 QZSS, 5 BeiDou, 6 Galileo. Koodien vastaavuus on tarkistamatta lähteestä.

Puhelimesta luettu, Samsung SM-S938B, Android 17:

- GNSS-piiri on Qualcommin, ja se tukee raakamittauksia (`MEASUREMENTS`) kaksitaajuisina (L1 ja L5) järjestelmistä GPS, Galileo, BeiDou ja QZSS sekä L1:llä järjestelmästä GLONASS.
- Liikeanturit: kiihtyvyysanturi ja gyroskooppi STMicro LSM6DSV, 1–480 Hz. Askeltunnistin, askelmittari ja merkittävän liikkeen tunnistin Samsungilta.
- Askelanturit vaativat luvan `android.permission.ACTIVITY_RECOGNITION`. Bluetooth LE -skannaus vaatii luvan `BLUETOOTH_SCAN`, eikä merkintää `neverForLocation` voi käyttää, koska skannauksesta päätellään sijaintia. Kiihtyvyysanturin ja gyroskoopin keruu nopeimmalla taajuudella, `SENSOR_DELAY_FASTEST`, vaatii luvan `HIGH_SAMPLING_RATE_SENSORS` Android 12:sta alkaen, kun taajuus ylittää 200 Hz.

Lähteet: Androidin lähdekoodi [GnssMeasurement.java](https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/location/java/android/location/GnssMeasurement.java), [GnssAutomaticGainControl.java](https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/location/java/android/location/GnssAutomaticGainControl.java), [SensorEvent.java](https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/java/android/hardware/SensorEvent.java), [ScanResult.java](https://android.googlesource.com/platform/packages/modules/Bluetooth/+/refs/heads/main/framework/java/android/bluetooth/le/ScanResult.java) ja [ScanRecord.java](https://android.googlesource.com/platform/packages/modules/Bluetooth/+/refs/heads/main/framework/java/android/bluetooth/le/ScanRecord.java) sekä dokumentaatio [Location](https://developer.android.com/reference/android/location/Location), [GnssClock](https://developer.android.com/reference/android/location/GnssClock), [Sensor](https://developer.android.com/reference/android/hardware/Sensor), [Bluetooth permissions](https://developer.android.com/develop/connectivity/bluetooth/bt-permissions), [ActivityTransitionEvent](https://developers.google.com/android/reference/com/google/android/gms/location/ActivityTransitionEvent), [DetectedActivity](https://developers.google.com/android/reference/com/google/android/gms/location/DetectedActivity), [ActivityRecognitionResult](https://developers.google.com/android/reference/com/google/android/gms/location/ActivityRecognitionResult) ja [Activity transitions](https://developer.android.com/develop/sensors-and-location/location/transitions).

Suodatin: sama suodatin päättää, mitä raakadataa kerätään ja mitä lokinäkymä näyttää. **Päätös 5.12.2026.** Suodatin kontrolloi samalla, mitä dataa kerätään. Jokaisella raakadatataululla on oma valintaruutunsa, mutta `sensor_event` jakautuu anturityypin mukaan kahdeksi ruuduksi, kiihtyvyysanturiksi ja gyroskoopiksi, joten ruutuja on 20. Merkittyä lähdettä kerätään ja se näkyy lokissa. Merkitsemätöntä ei kerätä, ja sen jo kerätyt rivit jäävät, kunnes säilytysaika poistaa ne. **Päätös 5.12.2026.** Ruudun poisto ei poista lähteen jo kerättyjä rivejä. Oletuksena kaikki ovat päällä. **Päätös 5.12.2026.** Raakadatana tallennetaan aluksi kaikki, mitä lähteistä tulee, sellaisenaan. Suodatin ohjaa vain raakadatan tallennusta. Segmenttien muodostus ja kulkutavan tunnistus toimivat valinnoista riippumatta. Ryhmät:

| Ryhmä | Lähteet |
|---|---|
| Sijainti | `fused`, `location` |
| GNSS | `gnss_clock`, `gnss_measurement`, `gnss_agc` |
| Bluetooth | `ble_scan`, `ble_record` |
| Anturit | `sensor_event` kiihtyvyysanturi, `sensor_event` gyroskooppi, `step_detector`, `step_counter` |
| Liikkumisen tunnistus | `activity_transition`, `activity_recognition`, `leg`, `mode_switch` |
| Ääni | `audio_classifier`, `audio_record` |
| Laite | `battery_changed`, `battery_property`, `thermal_status` |

Käyttöliittymä: ⋮-valikossa on kohta "Raakadata" kohtien "Sijaintiasetukset" ja "Poista segmentit" välissä. Se avaa koko näytön `<dialog>`-ikkunan, jossa on numerokenttä säilytysajalle, 1–730 päivää, jokaiselle ryhmälle `<fieldset>`, jonka otsikon valintaruutu kytkee koko ryhmän, lähteiden valintaruudut suomenkielisellä nimellä ja taulun nimellä, huomautus "Segmenttien muodostus ja kulkutavan tunnistus toimivat valinnoista riippumatta." ja painike "Valmis". Muutokset tulevat voimaan heti. Lokinäkymän yläreunan rivi "Näytetään: N/20 lähdettä · Muuta" avaa saman ikkunan. **Päätös 5.12.2026.** Suodatin ja käyttöliittymä kirjataan issueen ja tietomalliin. Ruutujen nimet, päätös 5.12.2026:

| Ryhmä | Ruudut |
|---|---|
| Sijainti | Yhdistetty sijainti `fused`, Sijainnit lähteittäin `location` |
| GNSS | Kellotiedot `gnss_clock`, Satelliittimittaukset `gnss_measurement`, Vahvistuksensäätö `gnss_agc` |
| Bluetooth | Vastaanotetut mainokset `ble_scan`, Mainosten sisältö `ble_record` |
| Anturit | Kiihtyvyysanturi, Gyroskooppi, Askeltunnistin, Askelmittari |
| Liikkumisen tunnistus | Vaihdokset `activity_transition`, Arviot `activity_recognition`, Osamatkat `leg`, Kulkutavan vaihdot `mode_switch` |
| Ääni | Äänen luokittelu `audio_classifier`, Äänitallenne `audio_record` |
| Laite | Akku `battery_changed`, Akun mittarit `battery_property`, Lämpökuristus `thermal_status` |

Asetusten avaimet ovat taulujen nimet, anturiruuduissa taulun nimi ja Androidin anturityyppi, esimerkiksi `sensor_event TYPE_ACCELEROMETER`, ja säilytysajan avain on `sailytysaika`. Sarakkeiden SQL-tyypit tulevat rajapinnan getterin Java-tyypistä: `long`, `int` ja `boolean` ovat `INTEGER`, `double` ja `float` `REAL`, `String` `TEXT` ja `byte[]` `BLOB`.

Lokinäkymä: suodattimen mukaiset rivit virtaavat näkymään sitä mukaa kuin niitä kerätään, ja uusin rivi tulee yläreunaan. Näkymässä pidetään viimeiset 1 000 riviä, jotta lokia voi vierittää ja pysäyttää. **Päätös 5.12.2026.** Lokia pitää voida vierittää ja pysäyttää. **Peruste.** Rivejä pitää olla enemmän kuin näytölle mahtuu. Luettavuus, päätös 5.12.2026:

1. Loki virtaa vain, kun se on vieritetty ylälaitaan. Alaspäin vierittäminen pysäyttää virtauksen, ja yläreunan painike "↑ N uutta riviä" palauttaa siihen. Erillistä Pysäytä- tai Jatka-painiketta ei ole. **Päätös 5.12.2026.** Jatka- ja Pysäytä-painikkeita ei tehdä. **Peruste.** Ne ovat turhat.
2. Pysäytettynä uudet rivit lisätään listan alkuun näkymättömiin, ja vierityskohta korjataan niin, ettei luettava rivi liiku.
3. Uudet rivit lisätään kerran sekunnissa yhtenä eränä.
4. Jokainen rivi on yhden tekstirivin korkuinen, ja pitkä rivi katkeaa kolmeen pisteeseen. Napautus avaa rivin kokonaan. Desimaaliluvut näytetään kolmella desimaalilla, ja avatussa rivissä näkyy koko arvo.
5. Puskurissa on 1 000 riviä. Luku on oma ehdotus ilman muuta lähdettä.
6. Lokinäkymässä ei näytetä kartan nopeusselitettä, kulkutapojen viivaselitettä eikä kartan ohjaimia. **Päätös 5.12.2026.** Kartan visualisoinnin symboleita ei näytetä lokinäkymässä. BLOB-arvot siirtyvät sillan yli base64-muodossa ja näytetään heksoina. Poistojen jälkeen tilarivillä lukee "Segmentit poistettu." tai "Raakadata poistettu.". **Päätös 5.12.2026.** Lokinäkymässä virtaavat suodatetut lokit niin, että uusi data tulee yläreunaan, ja testataan, montako riviä tälle puhelimelle mahtuu.

Näkymät: otsikkorivin alla on kolmiosainen valitsin "Kartta | Virta | Viimeisimmät", samaa tyyliä kuin kulkutapapainikkeet mutta matalampi. ⋮-valikossa ei ole kohtaa "Loki". Valittu näkymä säilyy sovelluksen uudelleenkäynnistyksen yli, ja kulkutapapainikkeet näkyvät kaikissa näkymissä. Virta on yllä kuvattu loki. **Päätös 5.12.2026.** Näkymää vaihdetaan valitsimella Kartta | Virta | Viimeisimmät.

Viimeisimmät: jokaisella 20 suodatinlähteellä on yksi kiinteä, kahden tekstirivin korkuinen rivi Raakadata-ikkunan järjestyksessä. Ensimmäisellä rivillä on lähteen nimi ryhmän värillä ja oikealla ikä ja nopeus, esimerkiksi "0,4 s sitten · 18,0/s". Toisella rivillä ovat viimeisimmän rivin kentät lokin väreillä kolmella desimaalilla, katkaistuna kolmeen pisteeseen. Tilat: "ei kerätä", kun ruutu on pois, himmeänä; "ei rivejä", kun keruu on päällä mutta rivejä ei ole tullut; ikä oranssina, kun se on yli 10 sekuntia. Raja 10 sekuntia on oma ehdotus. Askeltunnistin, askelmittari, vaihdokset ja arviot tuottavat rivejä vain tapahtumista, joten niiden ikää ei näytetä oranssina. Yli minuutin ikä näytetään tunteina ja minuutteina, esimerkiksi "6 h 33 min sitten". **Päätös 5.12.2026.** Löydökset korjataan. Arvot ja ikä päivittyvät paikallaan kerran sekunnissa. Nopeus on viimeisen 10 sekunnin rivimäärä jaettuna kymmenellä liitännäisen rivilaskurista, joka lisätään rivitapahtumaan. Avattaessa näkymä hakee jokaisesta taulusta uusimman rivin. Napautus avaa rivin kaikki kentät täysinä arvoina. **Päätös 5.12.2026.** Viimeisimmät toteutetaan edellä kuvatulla tavalla.

Lokinäkymän värit tummalla taustalla, Okabe–Ito-paletin ryhmävärit, päätös 5.12.2026:

| Osa | Väri |
|---|---|
| Taulun nimi lihavoituna ryhmän värillä | Sijainti `#56B4E9`, GNSS `#E69F00`, Bluetooth `#CC79A7`, Anturit `#009E73`, Liikkumisen tunnistus `#F0E442`, Ääni `#D55E00` |
| Kentän nimi | `#8A8A8A` |
| Arvo | `#E8E8E8` |
| Aika `time` kellonaikana rivin alussa, tasalevyinen | `#B0B0B0` |
| Puuttuva arvo `null` | `#5A5A5A` |
| BLOB heksoina kahden tavun ryhmissä | arvon väri |

Asetukset tallennetaan Capacitor-tiimin liitännäisellä `@capacitor/preferences`, joka käyttää Androidissa SharedPreferencesiä. Perustelu: natiivi keruuliitännäinen lukee suodattimen ja säilytysajan taustapalvelussa silloinkin, kun WebView ei ole käynnissä, eikä `localStorage` näy natiiville koodille. Asetukset eivät ole SQLitessä, joten Poista segmentit ei koske niitä. **Päätös 5.12.2026.** Preferences kirjataan tietomalliin.

Tiedosto ja keruu: raakadata on omassa SQLite-tiedostossaan, jonka omistaa oma natiivi Capacitor-liitännäinen. Liitännäinen kirjoittaa, lukee ja poistaa raakadatan, ja lokinäkymä hakee rivit sen kyselymetodilla. Taulu `segment` pysyy SQLite-liitännäisen tiedostossa `sujuvuusvilkkuSQLite.db`. Perustelu: jokaista tiedostoa käyttää yksi kirjasto ja yksi yhteys, kun SQLite-liitännäinen avaa oman tiedostonsa SQLCipher-kirjastolla. Keruu ajetaan sovelluksen prosessissa taustasijaintiliitännäisen etualapalvelun varassa, ja se on päällä, kun tallennus on päällä. **Päätös 5.12.2026.** Raakadatalle on erillinen raakadatatiedosto, jonka omistaa oma liitännäinen, ja kokeillaan, että keruu ajetaan sovelluksen prosessissa taustasijainnin palvelun varassa. Raakadatatiedosto on `raakadataSQLite.db` sovelluksen tietokantakansiossa, `getDatabasePath`, samassa muodossa kuin `tieverkkoSQLite.db` ja `sujuvuusvilkkuSQLite.db`. **Päätös 5.12.2026.** Nimet ja tyhjennystoiminnot kirjataan.

Tyhjennys: raakadatalla ja sujuvuussegmenteillä on eri tyhjennystoiminnot. Poista segmentit, joka on entisen Poista kaikki -toiminnon nimi, tyhjentää vain taulun `segment`. Raakadatan tyhjennys on oma toimintonsa, Poista raakadata. Nimenmuutos ja Poista raakadata on toteutettu. **Päätös 5.12.2026.** Poistamisen pitää tyhjentää tietokannasta nimenomaan sujuvuussegmentit, ja raakadatalle on eri tyhjennystoiminto kuin sujuvuussegmenteille. Toiminnot, päätös 5.12.2026:

| Toiminto | Paikka | Vahvistus | Käyttäjän polku |
|---|---|---|---|
| Poista segmentit | ⋮-valikko, entisen "Poista kaikki" tilalla | "Poistetaanko kaikki tallennetut segmentit? Raakadata säilyy. Poistoa ei voi perua." | [Datan poisto](kayttajapolut.md#datan-poisto), vahvistusikkuna; [Datan poisto](kayttajapolut.md#datan-poisto), poisto |
| Poista raakadata | Raakadata-ikkunan alareuna, Valmis-painikkeen yläpuolella | "Poistetaanko kaikki raakadata? Segmentit ja asetukset säilyvät. Poistoa ei voi perua." | [Datan poisto](kayttajapolut.md#datan-poisto), laukaisija |

Säilytys: raakadataa säilytetään oletuksena 30 vuorokautta, ja säilytysaika on asetus sovelluksen asetuksissa. **Päätös 5.12.2026.** Login säilytysaika on asetus sovelluksen asetuksissa. Asetus on ⋮-valikossa. **Päätös 5.12.2026.** Asetukset ovat ⋮-valikossa, ja valitsimella voi valita luvun, kuinka monta päivää. Valitsimen pienin arvo on 1 päivä ja suurin 730 päivää. **Päätös 5.12.2026.** Pienin arvo on 1 päivä ja suurin 730 päivää. Kerran vuorokaudessa raakadatataulujen rivit poistetaan, jos niiden `time` on säilytysaikaa vanhempi. Käynnistyksestä mitattua aikaa ei käytetä poistoon, koska se alkaa puhelimen uudelleenkäynnistyksessä alusta. Taulu `segment` jää poiston ulkopuolelle. Poisto ajetaan sovelluksen käynnistyessä ja sen jälkeen 24 tunnin välein sovelluksen prosessissa, samassa paikassa kuin keruu. Jokaisen taulun sarakkeella `time` on indeksi. **Päätös 5.12.2026.** Dataa säilytetään 30 päivää, ja vanhin 31. päivä poistetaan kerran päivässä.

### Bluetooth-läheisyys ja Jaccard-luku

**Käyttäjän polku.** ei polkua
.
**Standardi.** Jaccard-luku joukkojen samankaltaisuusmittana, oikeusperuste GDPR 2 artiklan 2 kohdan c alakohta. Kultaisen kulman väreille ei tunnettua standardia.

**Käyttötarkoitus.** Omien mukana kulkevien laitteiden tunnistus.

**Historia.** Nimi, Jaccard ja oikeusperuste 5.12.2026, säilytysajan näkymä, eleet ja värit 6.12.2026, napautuksen päivämäärä 7.12.2026.

Toiminnallisuuden ja näkymävalitsimen neljännen kohdan nimi on Läheisyys, eli valitsin on "Kartta | Virta | Viimeisimmät | Läheisyys". **Päätös 5.12.2026.** Neljännen kohdan nimi Läheisyys kirjataan tietomalliin ja issueen. Läheisyysnäkymän suunnitelma on issuessa [Bluetooth-läheisyysnäkymä](https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/15). Laitteen havainnot kootaan 60 sekunnin ikkunoihin taulusta `ble_scan`. Laitteen joukko on niiden ikkunoiden joukko, joissa laite näkyi.

**Päätös 6.12.2026.** Läheisyysnäkymä näyttää koko raakadatan säilytysajan havainnot eikä vain 60 minuuttia. Aika-akselin mittakaava pysyy minuutissa yksikköä kohden, ruudukossa on viiva tunnin välein, ja kamera aloittaa uusimman hetken tulevaisuuden puolelta katse menneisyyteen. **Peruste.** Tunnin ikkunassa ei aina synny klustereita, jolloin näkymä jää harmaaksi, vaikka säilytetty data riittäisi klusterointiin.

**Päätös 6.12.2026.** Näkymän kosketuseleet ovat seuraavat. **Peruste.** Käyttäjä hyväksyi eleet puhelimessa testiversiossa 33.
- Yksi sormi siirtää näkymää vaakatasossa x- ja z-suunnassa.
- Kahden sormen veto kääntää kulmaa ylös, alas ja sivuille vedon suuntaan.
- Nipistys zoomaa.
- Kahden sormen kiertoele kääntää näkymää pystyakselin ympäri sormien suuntaan.
- Kaksoisnapautus palauttaa aloituskulman.
- Napautus pallon kohdalla näyttää laitteen tiedot ja havainnon päivän ja kellonajan.

**Päätös 7.12.2026.** Napautustiedossa näkyy havainnon päivämäärä kellonajan lisäksi. **Peruste.** Näkymä kattaa säilytysajan, joten pelkkä kellonaika ei kerro, minä päivänä havainto tehtiin.

Näkymässä X on aika minuutteina, Y RSSI:n mediaani ja Z laite klustereittain. Mukana kulkeneet laitteet ovat valkoisia, Jaccard-klusterit värillisiä ja klusterittomat harmaita. Puhelimen liike on vihreä viiva. Yläreunan rivi kertoo laitteiden määrän, mukana kulkeneiden ja klustereissa olevien määrän sekä näytetyn ajan päivinä.

**Päätös 6.12.2026.** Jaccard-klusterin väri lasketaan kultaisella kulmalla. Sävy kiertää 0,382 kierrosta klusteria kohden, kylläisyys on 0,75 ja kirkkaus vuorottelee parittomilla 0,55 ja parillisilla 0,68. **Peruste.** Seitsemän värin Okabe–Ito-paletti toisti värejä, kun 30 päivän datassa oli 71 klusteria, ja kultainen kulma antaa jokaiselle klusterille oman värin ja vierekkäisille selvästi eri sävyn. Kylläisyys ja kirkkaudet ovat avustajan oletuksia.

Kahden laitteen Jaccard-luku on yhteisten ikkunoiden määrä jaettuna niiden ikkunoiden määrällä, joissa jompikumpi näkyi: `|A∩B| / |A∪B|`. Arvo on 0, kun laitteet eivät näkyneet koskaan samaan aikaan, ja 1, kun ne näkyivät aina yhdessä. Esimerkki: kuulokkeet näkyvät minuutteina 1–10 ja kello minuutteina 3–12, jolloin yhteisiä ikkunoita on 8, kaikkia 12 ja Jaccard-luku on 0,67.

**Päätös 5.12.2026.** Omat laitteet opitaan Jaccard-luvun avulla.

Raja-arvot: laitepari kuuluu samaan klusteriin, kun Jaccard-luku on vähintään 0,6 ja yhteisiä ikkunoita on vähintään 5. Laite kulkee mukana, kun se näkyy peräkkäisissä ikkunoissa, joiden aikana puhelin on liikkunut taulun `fused` mukaan yhteensä yli 200 metriä. Arvot ovat avustajan ehdotuksia. Jaccard-raja on 0,6, yhteisiä ikkunoita on vähintään 5 ja mukana kulkemisen raja on 200 metriä. Esimerkki: puhelin ja kuulokkeet näkyvät yhdessä 48 ikkunassa 50:stä, jolloin Jaccard-luku on 0,96, eli ne ovat selvästi samaa klusteria.

Mukana kulkeneet laitteet ovat oma klusterinsa, eivätkä ne kuulu Jaccard-klustereihin. **Päätös 5.12.2026.** Mukana kulkeneet laitteet näytetään omana klusterinaan. Laitteen mukana kulkema matka on puhelimen liike yhteensä niiden ikkunoiden aikana, joissa laite näkyi.

Mallilaskenta puhelimen 5.12.2026 datasta, 191 osoitetta noin viiden tunnin ajalta: viiden ikkunan rajalla syntyi 15 klusteria ja 103 laitetta, ilman rajaa 31 klusteria ja 158 laitetta. Mukana kulkeneita oli 7, ja niiden matka oli 202–672 metriä.

Oikeusperuste on kotitalouspoikkeus, GDPR artikla 2 kohta 2 c. **Päätös 5.12.2026.** Oikeusperusteeksi kirjataan kotitalouspoikkeus. Poikkeus perustuu henkilökohtaisuuteen, ei kiinteistöön. **Peruste.** Kotitalouspoikkeus tarkoittaa, että tietosuojalainsäädäntöä ei sovelleta, kun kyse on ainoastaan henkilökohtaisesta toiminnasta. Se ei ole sidottu kiinteistöön vaan henkilökohtaisuuteen, kuten tässä data jää vain laitteeseen. Data käsitellään kotitalouksien palvelukehitykseen, ja se siirtyy puhelimesta vain kehittäjän omalle tietokoneelle. Palvelukehityksessä tieto ei lähde puhelimesta. Sitä otetaan myös tietokoneelle palvelukehitystarkoituksessa, mutta edelleen henkilökohtaisella laitteella henkilökohtaisuuteen perustuen. Valvontakameradatakin luetaan jollekin päätelaitteelle katsottavaksi, mutta henkilökohtaisuuteen perustuen. Osoitteet tallennetaan sellaisinaan, ilman pseudonymisointia. Lähteet: tietosuojavaltuutetun toimiston [Usein kysyttyä: kameravalvonta](https://tietosuoja.fi/-/usein-kysyttya-asuminen-vuokraustoiminta-ja-asuntonaytot-kaksoiskappale-1), kysymys "Saako asukas asentaa valvontakameran omalle kotipihalleen?", ja [Henkilötietojen käsittelyperusteet](https://tietosuoja.fi/kasittelyperusteet).

Laskenta tehdään natiivisti minuutin välein. Taulun `ble_scan` rivit kootaan ikkunoittain ja osoitteittain koostetauluun, jossa on havaintojen määrä ja RSSI:n mediaani, ja puhelimen liike ikkunassa lasketaan taulusta `fused`. Toteutussuunnitelma on issuessa 15.

### Äänen luokittelu

**Käyttäjän polku.** [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana
.
**Standardi.** MediaPipe Audio Classifier ja YAMNet-malli.

**Käyttötarkoitus.** Ympäristön äänen luokat raakadatana.

**Historia.** 5.12.2026.

Lähde: issue [Äänen luokittelu MediaPipe Audio Classifierilla](https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/18). **Päätös 5.12.2026.** Issuen viisi ehdotusta on hyväksytty. Taulu on `audio_classifier`, kaikki luokat tallennetaan, `maxResults` -1, mikä toteutetaan jättämällä `maxResults` asettamatta, koska kirjaston versio 1.3.0 hylkää arvon -1 ja ilman arvoa kaikki luokat palautetaan, puheluokkia ei rajata pois, riippuvuus on `com.google.mediapipe:tasks-audio:1.3.0` ja ikkunat eivät limity. **Päätös 5.12.2026.** Salakuuntelun lakitekstiä ei tarvitse tarkistaa. **Peruste.** Kotitalousperuste.

Mikrofonin näytteet luetaan `AudioRecord`ista 16 kHz:n 16-bittisinä näytteinä 15 600 näytteen ikkunoissa, luokitellaan YAMNet-mallilla `yamnet.tflite` tilassa `AUDIO_STREAM` ja hävitetään. Malli on sovelluksen assets-kansiossa, ladattu Googlen osoitteesta `storage.googleapis.com/mediapipe-models/audio_classifier/yamnet/float32/1/yamnet.tflite`, 4 126 810 tavua. Yksi ikkuna tuottaa 521 riviä, yhden jokaisesta YAMNetin luokasta. `classifyAsync`-kutsun aikaleima on ikkunan alku `SystemClock.elapsedRealtime()`-aikana, ja `time` lasketaan siitä samalla kaavalla kuin muissa tauluissa.

Etualapalvelu on `MicrophoneService`, tyyppiä `microphone`, yhteinen äänitallenteen kanssa, ja se vaatii luvat `RECORD_AUDIO` ja `FOREGROUND_SERVICE_MICROPHONE`. Androidin mukaan "you cannot create a `microphone` foreground service while your app is in the background", joten luokittelu ei käynnisty automaattipäivityksen tai puhelimen uudelleenkäynnistyksen jälkeen ennen kuin sovellus avataan. Epäonnistuminen näkyy tilarivillä.

Toteutuksessa tehdyt ehdotukset, ei käyttäjän päätöksiä:
- Ruutu on oletuksena pois päältä, ja vain arvo "true" kytkee sen päälle. Mikrofonin lupa kysytään tallennuksen alkaessa vain, kun ruutu on päällä.
- Ikkunan luokat lisätään tauluun käänteisessä järjestyksessä, jotta ikkunan viimeinen rivi, jonka Virta ja Viimeisimmät näyttävät, on todennäköisin luokka. Viimeisimmät näyttää siksi yhden luokan, ei kolmea.
- Sarake `index` on SQL:n varattu sana, joten se on taulussa lainausmerkeissä.
- Uudet taulut luodaan tietokantaa avattaessa ilman versionnostoa, koska versionnosto pudottaisi kerätyn raakadatan.
- MediaPipe vaatii Android 9:n eli API 28:n, joten sovelluksen alaraja on nostettu API 28:aan, ks. kayttotapaukset.md.
- MediaPipen natiivikirjastot kasvattavat APK:ta noin 56 Mt kahdelle arkkitehtuurille, myös tuotantoversiossa.

### Äänitallenne

**Käyttäjän polku.** [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana
.
**Standardi.** FLAC Androidin `MediaCodec`-kooderilla `audio/flac`.

**Käyttötarkoitus.** Mikrofonin raakaääni rajatuksi ajaksi.

**Historia.** 5.12.2026.

Lähde: issue [Mikrofonin äänen tallennus FLAC-muodossa](https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/19). **Päätös 5.12.2026.** Mikrofonille on tuntisääntö, joka määrää, montako tuntia mikrofonin raakadataa säästetään. Säilytys on 1–720 tuntia, ja käyttäjä asettaa sen. Tiedostot ovat 10 minuutin pätkissä, ja mekanismi poistaa vanhimman. Oletuksena käytetään 16 kHz:ää, jota MediaPipe Audio Classifier käyttää. Oletuskierto on 72 tuntia. Äänilähteeksi testataan MIC. **Peruste.** Kun se on kerran yhtä hyvä, montaa ei tarvitse tukea, ja raakadatassa on eniten analysointiarvoa.

Mikrofonipalvelu `MicrophoneService` lukee yhtä `AudioRecord`ia, äänilähde `MIC`, mono, 16-bittinen, 16 kHz, ja syöttää samaa dataa sekä äänen luokittelulle että äänitallenteelle. Äänitallenne koodataan häviöttömästi FLAC-muodossa Androidin `MediaCodec`-kooderilla `audio/flac`, pakkaustaso 5, joka on kooderin oletus. Jokaiselle kymmenen minuutin tiedostolle luodaan oma kooderi, jotta tiedosto saa oman FLAC-otsikon. Otsikko ja kehykset kirjoitetaan peräkkäin tiedostoon `files/aani/<time>.flac.part`, joka nimetään `.flac`-päätteiseksi valmiina, ja vasta silloin tauluun `audio_record` lisätään rivi. Pysäytys sulkee ja tallentaa keskeneräisen tiedoston.

Rivin `framePosition` on tiedoston ensimmäisen näytteen järjestysnumero mikrofonin luvussa, ja `nanoTime` on sen sieppausaika käynnistyksestä mitattuna. Se lasketaan `AudioRecord.getTimestamp(TIMEBASE_BOOTTIME)`-arvosta: `nanoTime = ts.nanoTime + (framePosition − ts.framePosition) × 10⁹ / sampleRate`. `time` lasketaan `nanoTime`sta samalla kaavalla kuin muissa tauluissa.

Säilytys: Raakadata-ikkunassa on kenttä "Äänitallenteen säilytys", 1–720 tuntia, oletus 72, avain `aanen_sailytysaika`. Kerran tunnissa poistetaan tiedostot ja rivit, joiden `time` on asetusta vanhempi, vanhimmasta alkaen. Päiväsäilytys ei koske taulua `audio_record`. Poista raakadata poistaa myös valmiit äänitiedostot. Kokoja pakkaamattomana 16 kHz:llä bittinopeudesta laskettuna: 19,2 Mt kymmenen minuutin tiedostoa kohden, 8,3 Gt 72 tunnissa ja 83 Gt 720 tunnissa. Mittaus puhelimella SM-S938B 5.12.2026 hiljaisessa huoneessa: kymmenen minuutin tiedosto 6 633 878 tavua, 34,6 % pakkaamattomasta, joka vastaa noin 40 Mt tunnissa, 2,9 Gt 72 tunnissa ja 29 Gt 720 tunnissa. Tiedosto purkautui `ffmpeg`illä täsmälleen 600,0 sekunniksi. Meluisampi ääni pakkautuu huonommin.

Toteutuksessa tehdyt ehdotukset, ei käyttäjän päätöksiä:
- Ruutu "Äänitallenne" on oletuksena pois päältä kuten äänen luokittelu.
- Keskeneräiset `.part`-tiedostot poistetaan liitännäisen latautuessa, kun mikrofoni ei tallenna.
- Suodattimen muutos käynnistää mikrofonipalvelun uudelleen, jolloin käynnissä oleva tiedosto suljetaan lyhyempänä ja uusi alkaa.
- Viimeisimmät ei näytä äänitallenteen ikää oranssina, kuten ei tapahtumalähteidenkään, koska rivi tulee vain kymmenen minuutin välein.
- Puhelimen FLAC-kooderi ei antanut loppumerkkiä, joten sen odotus tiedostoa suljettaessa on rajattu kahteen sekuntiin.
- Jos 16 kHz ei toimi puhelimessa, palvelu ilmoittaa tilarivillä "Mikrofoni", eikä 44,1 kHz:n varavaihtoehtoa ole vielä toteutettu.

### Osamatkat ja kulkutavan vaihdot

**Käyttäjän polku.** [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana; [Raakadata](kayttajapolut.md#raakadata), kulkutavan automaattinen vaihto
.
**Standardi.** Activity Recognitionin `ActivityTransitionEvent`.

**Käyttötarkoitus.** Kulkutavan tunnistuksen tarkistus raakadatasta.

**Historia.** 5.12.2026.

Lähde: issue [Osamatka: tunnin raakadata liikkumismuodon vaihtuessa](https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/20). **Päätös 5.12.2026.** Suunnitellaan tunnin raakadatan tallentaminen liikkumismuodon vaihtuessa. **Peruste.** Sillä voidaan testata, tunnistettiinko oikea liikkumismuoto. Tallennetaan 10 minuuttia ennen vaihtoa ja 60 minuuttia sen jälkeen. Data pitää jakaa osiin siltä varalta, että jotain tapahtuu, jotta data ei häviä. Aika 14.10–15.00 tallentuu vain ensimmäiseen jaksoon, koska muuten tietokanta täyttyy. Osamatka on merkintä jatkuvasti kerättyyn dataan. Kaikki vaihdot tallennetaan metadatana, sekä käyttäjän että puhelimen tunnistamat. Nimeksi tulee osamatka.

Osamatka on yhden kulkutavan aikaväli. Natiivi keruu lisää tauluun `leg` rivin jokaisesta Activity Recognitionin ENTER-vaihdoksesta: `time` on vaihdoksen aika, `start_timestamp` 10 minuuttia ennen ja `end_timestamp` 60 minuuttia jälkeen. Jos alku osuu edellisen osamatkan sisään, alku siirretään edellisen loppuun, jolloin päällekkäinen aika kuuluu vain ensimmäiseen. Esimerkki: ENTER IN_VEHICLE kello 14.00 antaa osamatkan 13.50–15.00, ja ENTER WALKING kello 14.20 antaa osamatkan 15.00–15.20. Dataa ei kopioida, ja osamatka säilyy raakadatan päiväsäilytyksen mukaan.

Taulu `mode_switch` tallentaa kaikki kulkutavan vaihdot sovelluksessa: `mode` on sovelluksen kulkutapa `walk`, `running`, `bicycle` tai `car`, ja `source` on `user` painikkeesta tai `activity_recognition` puhelimen tunnistuksesta. Sovellus vaihtaa painikkeen automaattisesti tunnistuksen mukaan, joten käyttäjän korjaukset erottuvat vain sarakkeesta `source`.

Toteutuksessa tehdyt ehdotukset, ei käyttäjän päätöksiä:
- Kaikki ENTER-vaihdokset, myös STILL, tuottavat osamatkan, ja taulun nimet `start_timestamp` ja `end_timestamp` ovat taulun `segment` kirjoitusasun mukaiset.
- Molemmilla tauluilla on suodatinruutu ryhmässä Liikkumisen tunnistus, oletuksena päällä.
- Vaihtoja tallennetaan vain sovelluksen ollessa käynnissä, koska kulkutavan vaihto tehdään sovelluksen koodissa.

### Katselmoinnin korjaukset 5.12.2026

**Käyttäjän polku.** [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana; [Raakadata](kayttajapolut.md#raakadata), suodatin
.
**Standardi.** Ei tunnettua standardia.

**Käyttötarkoitus.** Keruun ja poiston jatkuvuus.

**Historia.** 5.12.2026.

**Päätös 5.12.2026.** Katselmoinnin korjaukset kirjataan ja toteutetaan.

- Äänitiedostojen tuntipoisto ja raakadatan päivittäinen säilytyspoisto ajetaan keruun säikeessä, joten ne jatkuvat, vaikka sovellus suljetaan takaisin-painikkeella.
- Osamatkan toistetun vaihdoksen tunnistus perustuu taulun `leg` viimeisimpään riviin, ei tauluun `activity_transition`, joten tunnistus ei riipu suodattimesta.
- Mikrofonin lupa kysytään, kun äänen ruutu kytketään päälle Raakadata-ikkunassa. Kun lupa on annettu, mikrofonipalvelu käynnistyy heti, jos tallennus on päällä. Jos lupa evätään, ruutu palaa pois päältä ja tilarivillä lukee "Mikrofonin lupa evätty".

### Toteutuksessa tehdyt säännöt

**Käyttäjän polku.** [Raakadata](kayttajapolut.md#raakadata), keruu tallennuksen mukana. Automaattipäivityksen tarkistus on ei polkua.
.
**Standardi.** Ei tunnettua standardia.

**Käyttötarkoitus.** Toteutuksen omat säännöt.

**Historia.** Ei kirjattua päätöspäivää, omia ehdotuksia.

Nämä säännöt syntyivät koodia kirjoitettaessa. Jokainen on oma ehdotus toteutuksessa, ei käyttäjän päätös.

- Automaattipäivityksen tarkistus sovelluksen avauksessa tehdään enintään kerran 10 minuutissa, koska avaus toistuu jokaisella näytön avauksella ja GitHubin tunnistamattomien pyyntöjen raja on 60 tunnissa. Jo ladattu päivitys asennetaan välistä riippumatta. Oma ehdotus toteutuksessa, ei käyttäjän päätöstä.
- Sama askelmittarin tapahtuma eli sama aikaleima ei tallennu uudelleen, kun lähteet käynnistyvät uudelleen. Oma ehdotus toteutuksessa, ei käyttäjän päätöstä.
- Sama liikkumistavan vaihdos ei tallennu uudelleen, kun `elapsedRealTimeNanos` ei ole uudempi kuin jo tallennetun. Oma ehdotus toteutuksessa, ei käyttäjän päätöstä.
- Vain suodattimen avaimet käynnistävät keruun uudelleen. Muut asetukset, säilytysaika ja näkymä, eivät käynnistä. Oma ehdotus toteutuksessa, ei käyttäjän päätöstä.
- Natiivi rivitapahtuma lähetetään JavaScriptille enintään 100 millisekunnin välein lähdettä kohden, ja se sisältää kumulatiivisen rivimäärän. Oma ehdotus toteutuksessa, ei käyttäjän päätöstä.
- Bluetooth-haku käyttää tilaa `SCAN_MODE_LOW_LATENCY` ja asetusta `setLegacy(false)`, ja se käynnistyy uudelleen, kun Bluetooth kytketään päälle. Oma ehdotus toteutuksessa, ei käyttäjän päätöstä.
- Activity Recognition -rajapinnan tunnistuspäivitysten väli on 0 millisekuntia. Oma ehdotus toteutuksessa, ei käyttäjän päätöstä.
- Taulun `ble_record` kokoelmasarakkeet `serviceUuids`, `serviceSolicitationUuids`, `manufacturerSpecificData` ja `serviceData` tallennetaan JSON-tekstinä, ja tavut ovat base64-muodossa. Oma ehdotus toteutuksessa, ei käyttäjän päätöstä.
- Keruu elää sovelluksen prosessissa ja jatkuu, vaikka aktiviteetti tuhoutuu. Oma ehdotus toteutuksessa, ei käyttäjän päätöstä.
- Kulkutavan automaattinen vaihto toimii suodattimesta riippumatta. Suodatin ohjaa vain, tallennetaanko taulun `activity_transition` rivit. Oma ehdotus toteutuksessa, ei käyttäjän päätöstä.

## Reitti

**Käyttäjän polku.** ei polkua
.
**Standardi.** Digitransitin GraphQL-rajapinta.

**Käyttötarkoitus.** Navigoinnin suunnittelu.

**Historia.** Päätös 6.12.2026 korvasi päätöksen 4.12.2026.

**Päätös 6.12.2026.** "no jos tämä on uusi idea niin sitten reititys tarvitaan. sitä voi ainakin suunnitella, sikö?" **Päätös 6.12.2026.** "joo avaa sessiothreadi suunnittelemaan reititys" Alkuperäinen pyyntö oli "avaa alithreadi forkata hsl navigaattorin navigointitoiminnallisuus tähän sovellukseen."

**Korvattu päätös.** Päätös 4.12.2026 "reititystä ei tarvita." on korvattu yllä olevilla päätöksillä. Reitin tietomalli määritellään vasta, kun käyttötapaukset ja vaihtoehto on vahvistettu, katso [navigointi.md](navigointi.md). Segmenttien tunnistus ilman reittiä pysyy ennallaan.

Alla on ehdotus, joka ei ole vahvistettu. Kenttien nimet ovat Digitransitin GraphQL-rajapinnan nimiä sellaisinaan, lähteenä digitransit-ui:n kyselyt [PlanConnection.js](https://github.com/HSLdevcom/digitransit-ui/blob/936b80efc062e719d44f45d45f3b20957ce96fd9/src/client/component/itinerary/queries/PlanConnection.js), [ItineraryDetailsFragment.js](https://github.com/HSLdevcom/digitransit-ui/blob/936b80efc062e719d44f45d45f3b20957ce96fd9/src/client/component/itinerary/queries/ItineraryDetailsFragment.js) ja [LegQuery.js](https://github.com/HSLdevcom/digitransit-ui/blob/936b80efc062e719d44f45d45f3b20957ce96fd9/src/client/component/itinerary/queries/LegQuery.js). **Päätös 6.12.2026.** "no kyllähän reitit pitäisi sitten alkaa tallentaa sqliteen." Tämä korvaa käyttötapauksen Tallennus lauseen "Reittiä tai matkoja ei tallenneta." reittien osalta. Reittiehdotus ja osuudet tallennetaan SQLiteen, ja seurantatila on vain muistissa navigoinnin ajan. Omien nopeuksien kalenterit viikonpäivän ja kellonajan mukaan johdetaan taulun `segment` kentistä `end_timestamp`, `average_speed` ja `mode` ilman uusia kenttiä, päätös 6.12.2026 "viikonpäivä ja kellonaika relevantteja. voi joutua tekemään viikko- kuukausi- ja vuorokaudenaikakalentereja." Taulujen nimet, säilytys ja tallennettavat rivit ovat avoimia, katso [navigointi.md](navigointi.md#seuraukset-ja-ehdotukset-katselmointiin).

```mermaid
classDiagram
  class itinerary["reittiehdotus, Digitransit itinerary"] {
    start
    end
    duration
    legs
  }
  class leg["osuus, Digitransit leg"] {
    id
    mode
    distance
    start.scheduledTime
    start.estimated.time
    end.scheduledTime
    end.estimated.time
    legGeometry.points
    route.shortName
    trip.gtfsId
    realTime
  }
  class place["paikka, Digitransit from ja to"] {
    name
    lat
    lon
    stop.gtfsId
  }
  class seurantatila["seurantatila, vain muistissa"] {
    nykyinen osuus
    kuljettu matka
    etäisyys reitistä
    reitillä
    perillä
  }
  itinerary --> leg : legs
  leg --> place : from, to
  seurantatila --> itinerary
```

| Käsite | Kenttä | Tyyppi | Lähde | Käyttäjän polku |
|---|---|---|---|---|
| Reittiehdotus | `start`, `end` | aikaleima | Digitransit | ei polkua |
| Reittiehdotus | `duration` | sekuntia | Digitransit | ei polkua |
| Osuus | `id` | merkkijono, jolla `leg(id)` päivittää osuuden | Digitransit | ei polkua |
| Osuus | `mode` | esimerkiksi WALK, BUS, RAIL | Digitransit | ei polkua |
| Osuus | `legGeometry.points` | koodattu polyline | Digitransit | ei polkua |
| Osuus | `start.estimated.time` | reaaliaikainen arvio, puuttuu ilman reaaliaikaa | Digitransit | ei polkua |
| Osuus | `route.shortName` | linjatunnus, kuten 550 | Digitransit | ei polkua |
| Paikka | `name`, `lat`, `lon` | | Digitransit | ei polkua |
| Seurantatila | kaikki kentät | | Avoin nimi, mikään lähde ei anna nimiä | ei polkua |

## Testit elementeittäin

Jokaisen elementin testit ovat tiedostossa [kayttajapolut.md](kayttajapolut.md) niiden polkujen alla, joille elementti kuuluu. Testi vartioi käyttötapausta, joten elementille ei tehdä omaa testiä ilman polkua. Uudelle speksiriville tehdään testi vain, jos polun käyttötapaus sitä vaatii. **Päätös 12.12.2026.** **Peruste.** Testit johdetaan poluista, katso [testit.md](testit.md).

| Elementti | Polut, joiden testit vartioivat elementtiä |
|---|---|
| [Solmu](#solmu) | [Tallennus](kayttajapolut.md#tallennus), [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu) |
| [Tie](#tie) | [Tallennus](kayttajapolut.md#tallennus) |
| [Risteys](#risteys) | [Tallennus](kayttajapolut.md#tallennus) |
| [GPS-piste](#gps-piste) | [Tallennus](kayttajapolut.md#tallennus), [Raakadata](kayttajapolut.md#raakadata) |
| [Segment](#segment) | [Käyttöönotto](kayttajapolut.md#käyttöönotto), [Tallennus](kayttajapolut.md#tallennus), [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), [Datan poisto](kayttajapolut.md#datan-poisto) |
| [Segmentti tieverkossa](#segmentti-tieverkossa) | [Käyttöönotto](kayttajapolut.md#käyttöönotto), [Tallennus](kayttajapolut.md#tallennus), [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu) |
| [Tagit](#tagit) | [Tallennus](kayttajapolut.md#tallennus) |
| [Nopeusrajoitus](#nopeusrajoitus) | [Autoilun nopeusnäyttö](kayttajapolut.md#autoilun-nopeusnäyttö) |
| [Kuljettu segmentti](#kuljettu-segmentti) | [Tallennus](kayttajapolut.md#tallennus), [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), [Datan poisto](kayttajapolut.md#datan-poisto) |
| [Rakennuksen lähdetietokanta](#rakennuksen-lähdetietokanta) | [Tallennus](kayttajapolut.md#tallennus), [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), [Autoilun nopeusnäyttö](kayttajapolut.md#autoilun-nopeusnäyttö) |
| [Maastotietokannan polut ja ajopolut](#maastotietokannan-polut-ja-ajopolut) | [Tallennus](kayttajapolut.md#tallennus) |
| [Segmenttien rakennussäännöt](#segmenttien-rakennussäännöt) | [Tallennus](kayttajapolut.md#tallennus), [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu) |
| [Viivan tasoitus](#viivan-tasoitus) | [Tallennus](kayttajapolut.md#tallennus), [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu) |
| [Pintakerros](#pintakerros) | [Tieverkon kehityskartta](kayttajapolut.md#tieverkon-kehityskartta) |
| [Liikkumismuodot tageista](#liikkumismuodot-tageista) | [Tallennus](kayttajapolut.md#tallennus) |
| [Tieverkon sallitut tiet ja pääsysuodatin](#tieverkon-sallitut-tiet-ja-pääsysuodatin) | [Tallennus](kayttajapolut.md#tallennus) |
| [Oletukset, joita kalibroidaan myöhemmin](#oletukset-joita-kalibroidaan-myöhemmin) | [Tallennus](kayttajapolut.md#tallennus), [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu) |
| [Jakso](#jakso) | [Tallennus](kayttajapolut.md#tallennus), [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu) |
| [Sujuvuus](#sujuvuus) | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), [Datan poisto](kayttajapolut.md#datan-poisto) |
| [Raakadata](#raakadata) | [Raakadata](kayttajapolut.md#raakadata), [Datan poisto](kayttajapolut.md#datan-poisto) |
| [Äänen luokittelu](#äänen-luokittelu) | [Raakadata](kayttajapolut.md#raakadata) |
| [Äänitallenne](#äänitallenne) | [Raakadata](kayttajapolut.md#raakadata) |
| [Osamatkat ja kulkutavan vaihdot](#osamatkat-ja-kulkutavan-vaihdot) | [Raakadata](kayttajapolut.md#raakadata) |
| [Katselmoinnin korjaukset 5.12.2026](#katselmoinnin-korjaukset-5122026) | [Raakadata](kayttajapolut.md#raakadata) |
| [Toteutuksessa tehdyt säännöt](#toteutuksessa-tehdyt-säännöt) | [Raakadata](kayttajapolut.md#raakadata) |

## Elementit ilman käyttäjän polkua

Näitä elementtejä ei käytä mikään polku tiedostossa [kayttajapolut.md](kayttajapolut.md). Niitä ei ole poistettu, ja käyttäjä päättää niistä.

- [Tie](#tie), kenttä `id`.
- [Tagit](#tagit), tien tyyppitagit, tagi `taajama` ja näyttömuodot.
- [Rakennuksen lähdetietokanta](#rakennuksen-lähdetietokanta), kaistojen määrä, päällystetty tie ja Helsingin Liikenneväylät.
- [Parantaminen käyttödatasta](#parantaminen-käyttödatasta).
- [Bluetooth-läheisyys ja Jaccard-luku](#bluetooth-läheisyys-ja-jaccard-luku).
- [Toteutuksessa tehdyt säännöt](#toteutuksessa-tehdyt-säännöt), automaattipäivityksen tarkistus.
- [Reitti](#reitti).

## Avoimet nimet ja arvot

Näille nimille ja arvoille ei ole lähdettä eikä käyttäjän päätöstä. Ne ovat avustajan valintoja, joita ei ole katselmoitu.

| Nimi tai arvo | Missä | Käyttäjän polku |
|---|---|---|
| tyypin nimi `KulkuSegment` | [src/kulku/way_traverser.ts](src/kulku/way_traverser.ts) rivi 40 | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| tyypin nimi `Fix` | [src/types.ts](src/types.ts) rivi 2 | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| tyypin `Fix` kentän nimi `timestamp` millisekunteina | [src/types.ts](src/types.ts) rivi 5 | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| tyypin nimi `Store` | [src/types.ts](src/types.ts) rivi 61 | [Tallennus](kayttajapolut.md#tallennus), jakson keruu ja tallennus; [Datan poisto](kayttajapolut.md#datan-poisto), poisto |
| tyypin nimi `Recorder` | [src/session.ts](src/session.ts) rivi 17 | [Tallennus](kayttajapolut.md#tallennus), segmenttien tunnistus |
| tyypin nimi `FluencyEntry` | [src/types.ts](src/types.ts) rivi 48 | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin |
| kartan `maxZoom: 16` funktiossa `fitBounds` | [app/map.ts](app/map.ts) rivi 84 | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin |
| kartan alareunan tyhjä tila `bottom: 260` pikseliä funktiossa `fitBounds` | [app/map.ts](app/map.ts) rivi 84 | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin |
| `GeolocateControl`-painikkeen asetukset `enableHighAccuracy: true` ja `trackUserLocation: true` | [app/map.ts](app/map.ts) rivi 107 | [Oman sujuvuuden katselu](kayttajapolut.md#oman-sujuvuuden-katselu), keskinopeudet segmenteittäin |
