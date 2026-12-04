# Laitekerroksen suunnitelma

Laitekerros yhdistää puhelimen ominaisuudet ytimeen, joka on jo toteutettu ja testattu kansiossa `src`. Käyttäjä hyväksyi 4.12.2026 kaikki ehdotukset sanoin "hyväksyn ehdotukset". Ehdotukset ovat siis nyt päätöksiä. Kirjastojen versiot ja lisenssit on tarkistettu npm:stä 4.12.2026.

## Mitä laitekerros tekee käyttötapauksittain

| Käyttötapaus | Laitekerroksen tehtävä |
| --- | --- |
| Matkan tallennus | Sijainti myös lukitulla näytöllä, pisteiden tallennus heti tietokantaan |
| Matkan päättyminen | Ei omaa tehtävää. Ydin tunnistaa päättymisen pisteistä. |
| Omat matkat | Matkalista ja kartta, jolla tieosuudet on väritetty nopeuden mukaan |
| Oma sujuvuuskartta | Kartta sujuvuudesta |
| Datan hallinta | Matkan tai kaiken datan poisto |
| Tieosuusmalli | OSM-tieverkko puhelimessa |

## Osat

### 1. Sovelluskehys

Päätös: Capacitor 9 (`@capacitor/core` 9.0.0, MIT), TypeScript ja Vite. Ydin on jo TypeScriptiä, joten se toimii sellaisenaan web-näkymässä.

### 2. Taustasijainti

Päätös: `@capacitor-community/background-geolocation` 1.3.2, MIT. Se ilmoittaa vastaanottavansa sijaintipäivityksiä myös sovelluksen ollessa taustalla. Virallinen `@capacitor/geolocation` ei toimi taustalla.

Vaihtoehto: `@transistorsoft/capacitor-background-geolocation` 9.8.1. Se on laajempi, mutta lisenssi on merkitty `CUSTOM`, eli se ei ole avoin. Ehtoja en tarkistanut.

Alustakohtaiset asetukset:

- **iOS:** `NSLocationWhenInUseUsageDescription` ja `NSLocationAlwaysAndWhenInUseUsageDescription` täytetään selkeällä perustelulla. Wrapperin katselmoinnissa juuri tämä teksti oli tyhjä. `UIBackgroundModes` sisältää arvon `location`.
- **Android:** `ACCESS_FINE_LOCATION`, `ACCESS_BACKGROUND_LOCATION` sekä etualapalvelu, jonka ilmoitus näkyy tallennuksen ajan. Ilmoitus kertoo käyttäjälle, että tallennus on käynnissä.

Pistetiheys: ytimen testit olettavat pisteen sekunnin välein. Liitännäisen etäisyyssuodatin ehdotetaan 5 metriin, mikä on oletus. Tiheyden vaikutus akkuun ja ohitusaikojen tarkkuuteen pitää mitata.

### 3. Tallennus

Päätös: `@capacitor-community/sqlite` 8.1.1, MIT, vaatii `@capacitor/core` 8.0.0 tai uudemman. Yhteensopivuutta Capacitor 9:n kanssa en ole kokeillut.

Taulut: `journey` (tunniste, kulkutapa, alkuaika) ja `traversal` (matka, tieosuus, ajat, pituus, nopeus, kulkutapa). GPS-pisteitä ei tallenneta: ne käsitellään vain muistissa, ja tieosuus tallennetaan heti, kun se valmistuu. Jos sovellus sulkeutuu kesken matkan, valmistuneet tieosuudet ovat tallessa ja keskeneräinen jää pois.

### 4. OSM-tieverkko puhelimessa

Tieosuusmalli tarvitsee tieverkon. Vaihtoehdot ovat:

- **Sovelluksen mukana tuleva alue.** Esimerkiksi pääkaupunkiseudun tiet ja polut esikäsitellään Geofabrikin Suomen OSM-otteesta rakennusvaiheessa ja pakataan sovellukseen. Mitään ei haeta käytön aikana, joten sijainti ei vuoda minnekään. Koko on mittaamatta.
- **Haku Overpass-rajapinnasta käyttäjän ympäriltä.** Sovellus pysyy pienenä ja toimii missä tahansa. Hinta on, että haettava alue paljastaa ulkopuoliselle palvelulle karkeasti, missä käyttäjä liikkuu.

Päätös: sovelluksen mukana tuleva alue, koska se on ainoa vaihtoehto, joka pitää lupauksen siitä, että mikään ei lähde laitteesta.

Koko tieverkko ladataan kerran sovelluksen käynnistyessä. Tieosuusmalli hakee risteykset ruutuindeksillä, joten se käy läpi vain lähellä olevat.

### 5. Kartta

Päätös: `maplibre-gl` 6.21.0, BSD-3-Clause. Matkat ja sujuvuus piirretään GeoJSON-tasoina.

Karttatiilet: päätös on sovelluksen mukana tuleva `pmtiles`-paketti. Aiempi ehdotus oli verkosta haettavat OSM-tiilet. OpenStreetMap Foundationin oman tiilipalvelimen käyttöehdot rajoittavat sovelluskäyttöä, joten tiilet tarvitsevat joko kaupallisen tarjoajan tai sovelluksen mukana tulevan `pmtiles`-paketin (`pmtiles` 4.5.0, BSD-3-Clause). Mukana tuleva paketti on johdonmukainen tieverkkoehdotuksen kanssa, koska kartan katselu ei silloin paljasta aluetta tiilitarjoajalle.

## Laitetestit

Testimäärittelyn neljä laitetestiä ajetaan näin:

| Testi | Miten |
| --- | --- |
| Tallennus lukitulla näytöllä | iOS-simulaattorin ja Android-emulaattorin reittisimulaatio sekä kerran oikealla puhelimella pyöräillen |
| Matka kartalla | Simulaattorissa valmiiksi tallennettu matka avataan |

Lukitun näytön testi pitää ajaa oikealla puhelimella, koska simulaattori ei toista käyttöjärjestelmän virransäästöä luotettavasti.

## Avoimet kohdat

- Mukana tulevan tieverkon ja karttatiilten alue.
- Mitattavat oletusarvot: ohituksen tunnistuksen raja-arvot, sujuvuuskartan 50 metrin raja, 5 metrin etäisyyssuodatin sekä tieverkon ja tiilipaketin koko.
- SQLite-liitännäisen yhteensopivuus Capacitor 9:n kanssa.
