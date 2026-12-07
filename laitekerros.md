---
title: "Laitekerroksen suunnitelma"
tags:
  - general
category: sujuvuusvilkku
type: guide
status: draft
version: "1.0"
review_owner: jaakkokorhonen
review_interval_days: 90
last_reviewed: "2026-12-07"
next_review: "2027-03-07"
changelog:
  - date: "2026-12-07"
    change: Frontmatter lisätty
classification: public
---

# Laitekerroksen suunnitelma

Laitekerros yhdistää puhelimen ominaisuudet ytimeen, joka on jo toteutettu ja testattu kansiossa `src`. **Päätös 4.12.2026.** Kaikki ehdotukset on hyväksytty, joten ne ovat päätöksiä. Kirjastojen versiot ja lisenssit on tarkistettu npm:stä 4.12.2026.

## Mitä laitekerros tekee käyttötapauksittain

| Käyttötapaus | Laitekerroksen tehtävä |
| --- | --- |
| Tallennus | Sijainti myös lukitulla näytöllä, tallennuksen tila säilyy sovelluksen uudelleenkäynnistyksen yli, segmentit tallennetaan heti |
| Nopeusraja | Ei omaa tehtävää. Ydin tallentaa vain segmentit, joiden nopeus on vähintään 3 km/h. |
| Oma sujuvuuskartta | Kartta sujuvuudesta |
| Datan poisto | Segmenttien poisto, Poista segmentit. Raakadatan poisto on oma toimintonsa, Poista raakadata. |
| Raakadata | Oma natiivi liitännäinen kerää, tallentaa ja poistaa raakadatan omaan tiedostoonsa. Raakadata-ikkuna sekä näkymät Virta ja Viimeisimmät. Toteutettu issuessa 13. |
| Osuuksien muodostus segmenteistä | OSM-tieverkko puhelimessa |

## Osat

### 1. Sovelluskehys

Päätös: Capacitor 9 (`@capacitor/core` 9.0.0, MIT), TypeScript ja Vite. Ydin on jo TypeScriptiä, joten se toimii sellaisenaan web-näkymässä.

### 2. Taustasijainti

Päätös: `@capacitor-community/background-geolocation` 1.3.2, MIT. Se ilmoittaa vastaanottavansa sijaintipäivityksiä myös sovelluksen ollessa taustalla. Virallinen `@capacitor/geolocation` ei toimi taustalla.

Vaihtoehto: `@transistorsoft/capacitor-background-geolocation` 9.8.1. Se on laajempi, mutta lisenssi on merkitty `CUSTOM`, eli se ei ole avoin. Ehtoja en tarkistanut.

Alustakohtaiset asetukset:

- **iOS:** `NSLocationWhenInUseUsageDescription` ja `NSLocationAlwaysAndWhenInUseUsageDescription` täytetään selkeällä perustelulla. Wrapperin katselmoinnissa juuri tämä teksti oli tyhjä. `UIBackgroundModes` sisältää arvon `location`.
- **Android:** `ACCESS_FINE_LOCATION`, `ACCESS_BACKGROUND_LOCATION` sekä etualapalvelu, jonka ilmoitus näkyy tallennuksen ajan. Ilmoitus kertoo käyttäjälle, että tallennus on käynnissä. Raakadatan keruuta varten manifestissa ovat lisäksi `ACTIVITY_RECOGNITION`, `BLUETOOTH_SCAN` ilman merkintää `neverForLocation` ja `HIGH_SAMPLING_RATE_SENSORS`, sekä `android:allowBackup="false"`. Ne ovat manifestissa.

Sijainnin asetukset ovat sujuvuusnavigaattorin mukaiset: tarkka sijainti eikä etäisyyssuodatinta. Sujuvuusnavigaattori käytti asetuksia `watch: true` ja `enableHighAccuracy: true` ilman etäisyyssuodatinta. Sijainnin asetukset palautetaan kulku.js:n mukaisiksi.

### 3. Tallennus

Päätös: `@capacitor-community/sqlite` 8.1.1, MIT, vaatii `@capacitor/core` 8.0.0 tai uudemman. Yhteensopivuutta Capacitor 9:n kanssa en ole kokeillut.

Taulu on `segment(start_node, end_node, end_timestamp, average_speed, mode)`, katso [tietomalli.md](tietomalli.md). Matkoja ei tallenneta. GPS-pisteet tallennetaan raakadatana omaan tiedostoonsa, katso [tietomalli.md](tietomalli.md) osio Raakadata. Segmenttien muodostuksessa pisteet käsitellään muistissa, ja segmentti tallennetaan, kun se valmistuu. Jos sovellus sulkeutuu, valmistuneet segmentit ovat tallessa ja keskeneräinen jää pois.

### 4. OSM-tieverkko puhelimessa

Segmenttien seuranta tarvitsee tieverkon. Vaihtoehdot ovat:

- **Sovelluksen mukana tuleva alue.** Esimerkiksi pääkaupunkiseudun tiet ja polut esikäsitellään Geofabrikin Suomen OSM-otteesta rakennusvaiheessa ja pakataan sovellukseen. Mitään ei haeta käytön aikana, joten sijainti ei vuoda minnekään. Neljän kunnan tieverkko on 30,7 Mt.
- **Haku Overpass-rajapinnasta käyttäjän ympäriltä.** Sovellus pysyy pienenä ja toimii missä tahansa. Hinta on, että haettava alue paljastaa ulkopuoliselle palvelulle karkeasti, missä käyttäjä liikkuu.

Päätös: sovelluksen mukana tuleva alue, koska se on ainoa vaihtoehto, joka pitää lupauksen siitä, että mikään ei lähde laitteesta.

Tieverkkotiedostossa ovat taulut `meta` ja `segment`. Koko tieverkko ladataan kerran sovelluksen käynnistyessä. Ruutuindeksiä ei ole. Seuranta etsii lähimmän risteyksen ja risteyksestä lähtevät segmentit, katso [kayttotapaukset.md](kayttotapaukset.md).

### 5. Kartta

Päätös: `maplibre-gl` 6.21.0, BSD-3-Clause. Sujuvuus piirretään GeoJSON-tasona.

Karttatiilet: päätös on sovelluksen mukana tuleva `pmtiles`-paketti. Aiempi ehdotus oli verkosta haettavat OSM-tiilet. OpenStreetMap Foundationin tiilipalvelimen käyttöehdot kieltävät tiilien lataamisen etukäteen offline-käyttöön ja edellyttävät, että paljon tiiliä käyttävät sovellukset käyttävät omaa tai kolmannen osapuolen palvelinta ([OSMF:n tiilien käyttöehdot](https://operations.osmfoundation.org/policies/tiles/)), joten tiilet tarvitsevat joko kaupallisen tarjoajan tai sovelluksen mukana tulevan `pmtiles`-paketin (`pmtiles` 4.5.0, BSD-3-Clause). Mukana tuleva paketti on johdonmukainen tieverkkoehdotuksen kanssa, koska kartan katselu ei silloin paljasta aluetta tiilitarjoajalle.

### 6. Raakadata

Päätös 5.12.2026: oma natiivi Capacitor-liitännäinen kerää raakadatan ja omistaa erillisen tiedoston `raakadataSQLite.db`. Keruu ajetaan sovelluksen prosessissa taustasijaintiliitännäisen etualapalvelun varassa. Jos keruu katkeaa näytön sammuessa, siirrytään omaan etualapalveluun. Asetukset tallennetaan liitännäisellä `@capacitor/preferences`, jonka SharedPreferences-tallennuksen natiivi liitännäinen voi lukea. ⋮-valikon kohta Raakadata avaa ikkunan, jossa säädetään suodatin ja säilytysaika. Otsikkorivin valitsin Kartta, Virta ja Viimeisimmät vaihtaa näkymää. Rakenne, kentät ja perustelut ovat tiedostossa [tietomalli.md](tietomalli.md) osio Raakadata. Tämä on toteutettu issuessa 13, ja toteutuksessa tehdyt säännöt ovat tiedostossa tietomalli.md.

## Laitetestit

Testimäärittelyn 12 laitetestiä on lueteltu tiedostossa [kayttajapolut.md](kayttajapolut.md), ja ne ajetaan puhelimessa käsin. Tallennus lukitulla näytöllä ajetaan näin:

| Testi | Miten |
| --- | --- |
| Tallennus lukitulla näytöllä | iOS-simulaattorin ja Android-emulaattorin reittisimulaatio sekä kerran oikealla puhelimella pyöräillen |

Lukitun näytön testi pitää ajaa oikealla puhelimella, koska simulaattori ei toista käyttöjärjestelmän virransäästöä luotettavasti.

## Avoimet kohdat

- Mukana tulevan tieverkon ja karttatiilten alue.
- Sujuvuuskartan 3 sekunnin raja ja akunkulutus todetaan oikeassa käytössä. Tieverkko on 30,7 Mt ja pohjakartta tasoilla 0–12 12,3 Mt.
- SQLite-liitännäisen yhteensopivuus Capacitor 9:n kanssa.
