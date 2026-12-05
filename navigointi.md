# HSL-navigoinnin tuominen sovellukseen

Tämä dokumentti selvittää, mitä HSL Reittioppaan navigointi tekee ja miten sen voisi tuoda Sujuvuusvilkkuun. Kaikki käyttötapaukset ja vaihtoehdot ovat ehdotuksia, kunnes käyttäjä vahvistaa ne.

## Ristiriita aiemman päätöksen kanssa

Käyttäjä päätti 4.12.2026 [käyttötapauksissa](kayttotapaukset.md) sanoin "reititystä ei tarvita." ja kirjasi, että "sovellus ei käytä reititystä". HSL:n navigointi seuraa aina valmiiksi haettua reittiehdotusta, joten sen tuominen kumoaa tämän päätöksen. Ristiriita on käyttäjän ratkaistava, eikä tämä dokumentti ratkaise sitä.

## Mitä HSL:n navigointi tekee

Lähde on [digitransit-ui](https://github.com/HSLdevcom/digitransit-ui) commitissa 936b80e. Navigointi on joukkoliikennematkan seuraamista. Se ei ole autonavigaattorin kaltaista käännös käännökseltä -opastusta.

- [NaviContainer.jsx](https://github.com/HSLdevcom/digitransit-ui/blob/936b80efc062e719d44f45d45f3b20957ce96fd9/src/client/component/itinerary/navigator/NaviContainer.jsx) käynnistää seurannan valitulle reittiehdotukselle ja yhdistää käyttäjän sijainnin ja ajoneuvojen sijainnit.
- [useRealtimeLegs.js](https://github.com/HSLdevcom/digitransit-ui/blob/936b80efc062e719d44f45d45f3b20957ce96fd9/src/client/component/itinerary/navigator/hooks/useRealtimeLegs.js) kyselee reittiehdotuksen osuuksien reaaliaikatiedot säännöllisesti uudelleen Relayn kautta ja päättelee nykyisen ja seuraavan osuuden.
- [NaviUtils.jsx](https://github.com/HSLdevcom/digitransit-ui/blob/936b80efc062e719d44f45d45f3b20957ce96fd9/src/client/component/itinerary/navigator/NaviUtils.jsx) sisältää varsinaisen logiikan. Funktio pathProgress projisoi sijainnin osuuden viivalle ja laskee kuljetun osuuden ja etäisyyden viivasta. Funktio findTransferProblems tunnistaa vaihdot, jotka eivät enää ehdi. Vakio DESTINATION_RADIUS on 20 metriä.
- [NaviCardContainer.jsx](https://github.com/HSLdevcom/digitransit-ui/blob/936b80efc062e719d44f45d45f3b20957ce96fd9/src/client/component/itinerary/navigator/NaviCardContainer.jsx) ja [NaviInstructions.jsx](https://github.com/HSLdevcom/digitransit-ui/blob/936b80efc062e719d44f45d45f3b20957ce96fd9/src/client/component/itinerary/navigator/NaviInstructions.jsx) näyttävät ohjekortit, kuten kävele pysäkille, nouse kyytiin ja jää pois. Ne näyttävät myös hälytykset myöhästyvästä vaihdosta ja painikkeen uuteen reittihakuun.

Navigointikansiossa on noin 2400 riviä. Niistä noin 700 on logiikkaa NaviUtilsissa ja hookeissa, loput React-komponentteja ja tyylejä. Logiikkakin on kytketty Reactiin, Relayhin, react-intl-käännöksiin ja sovelluksen config-olioon.

## Riippuvuudet

- Reittiehdotukset ja reaaliaikatiedot tulevat Digitransit-rajapinnasta, joka on OpenTripPlannerin GraphQL-rajapinta. HSL:n [konfiguraatio](https://github.com/HSLdevcom/digitransit-ui/blob/936b80efc062e719d44f45d45f3b20957ce96fd9/src/server/configs/config.hsl.js) käyttää osoitetta https://dev-api.digitransit.fi/routing/v2/hsl/. Rajapinta vaatii rekisteröidyn API-avaimen [Digitransitin ohjeen](https://digitransit.fi/en/developers/api-registration/) mukaan.
- Käyttöliittymä on React 18, Relay ja Leaflet 1.6 react-leaflet 2.7:n kautta [package.json](https://github.com/HSLdevcom/digitransit-ui/blob/936b80efc062e719d44f45d45f3b20957ce96fd9/package.json) tiedoston mukaan. Sujuvuusvilkku on TypeScript-sovellus Capacitorissa ilman Reactia.

## Lisenssi

[COPYING](https://github.com/HSLdevcom/digitransit-ui/blob/936b80efc062e719d44f45d45f3b20957ce96fd9/COPYING) kertoo, että koodi on kaksoislisensoitu EUPL v1.2:n ja AGPLv3:n alaisuuteen. Molemmat ovat copyleft-lisenssejä.

- Koodin kopiointi tai muokkaaminen tekee Sujuvuusvilkusta johdannaisteoksen. Silloin sovellus on jaettava EUPL:llä, AGPL:llä tai EUPL:n liitteessä luetellulla yhteensopivalla lisenssillä, ja lähdekoodi on annettava sovelluksen saajille.
- Tekijänoikeusmerkintä on säilytettävä ja muutokset merkittävä.
- Pelkkä Digitransit-rajapinnan kutsuminen ei tuo copyleft-velvoitetta, koska koodia ei kopioida. Rajapinnan ja avaimen käyttöehdot pätevät silti.

## Ehdotetut käyttötapaukset

1. Ehdotus. Käyttäjä hakee joukkoliikenteen reittiehdotuksen nykyisestä sijainnista määränpäähän.
2. Ehdotus. Käyttäjä käynnistää navigoinnin valitulle reittiehdotukselle ja näkee kulloisenkin ohjeen, kuten kävele pysäkille tai nouse linjaan 550.
3. Ehdotus. Sovellus kertoo, kun vaihto ei reaaliaikatietojen mukaan enää ehdi, ja tarjoaa uuden reittihaun.
4. Ehdotus. Sovellus tunnistaa määränpään saavuttamisen 20 metrin säteellä ja lopettaa navigoinnin.

## Vaihtoehdot

- Koodin haarukointi. NaviUtils ja hookit kopioidaan ja muutetaan TypeScriptiksi ilman Reactia. Tämä tuo copyleftin koko sovellukseen ja vaatii Relayn ja käännösten purkamisen, joten kyse on uudelleenkirjoituksesta eikä tuotteen käytöstä sellaisenaan.
- Riippuvuus pakettiin. Digitransitin [packages](https://github.com/HSLdevcom/digitransit-ui/tree/936b80efc062e719d44f45d45f3b20957ce96fd9/packages)-hakemisto julkaisee npm-paketteja, mutta navigointi on sovelluksen sisällä eikä niissä. Tätä vaihtoehtoa ei siksi ole.
- Rajapinnan kutsuminen. Sovellus hakee reittiehdotukset ja reaaliaikatiedot suoraan Digitransitin GraphQL-rajapinnasta ja toteuttaa seurannan omana moduulinaan.

Suositus on rajapinnan kutsuminen. Se ei tuo copyleft-velvoitetta eikä vaadi Reactia tai Relayta, ja rajapinta on HSL:n ylläpitämä tuote. Sovelluksen nykyinen OSM-segmenttien tunnistus voi tehdä saman projisoinnin kuin pathProgress.

## Avoimet kysymykset

1. Kumotaanko päätös "reititystä ei tarvita."? Esimerkki. Käyttäjä on Pasilassa ja haluaa Otaniemeen, ja sovellus hakee reitin junalla ja bussilla 550.
2. Rajataanko navigointi joukkoliikenteeseen, vai halutaanko myös kävely ja pyöräily? Esimerkki. Pyöräilyreitti Pasilasta Otaniemeen ilman joukkoliikennettä.
3. Kenen nimiin Digitransitin API-avain rekisteröidään? Esimerkki. Avain tallennetaan sovelluksen build-asetuksiin, jolloin se näkyy APK:ssa.
4. Hyväksytäänkö EUPL tai AGPL Sujuvuusvilkun lisenssiksi, jos koodia halutaan kopioida? Esimerkki. pathProgress kopioidaan sellaisenaan, ja koko sovelluksen lähdekoodi julkaistaan EUPL:llä.
