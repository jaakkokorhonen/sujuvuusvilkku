---
title: "Reititys ja navigointi"
tags:
  - general
category: sujuvuusvilkku
type: guide
status: draft
version: "1.0"
classification: public
review_owner: jaakkokorhonen
review_interval_days: 90
last_reviewed: "2026-12-08"
next_review: "2027-03-08"
changelog:
  - date: "2026-12-08"
    change: "Ehdotus katselmointiin ja peruste 3 merkitty vanhentuneiksi"
  - date: "2026-12-08"
    change: "itinerary_watcher.ts merkitty poistetuksi commitissa ba75fe2"
  - date: "2026-12-08"
    change: "Frontmatter lisätty, linkki puuttuvaan tiedostoon muutettu tekstiksi"
---

# Reititys ja navigointi

Tämä dokumentti suunnittelee reitityksen ja navigoinnin Sujuvuusvilkkuun. Käyttötapaukset ovat ehdotuksia, kunnes käyttäjä vahvistaa ne. Koodia ei kirjoiteta ennen vahvistusta. Avoimet kysymykset ovat käyttäjän tehtävinä issuessa [41](https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/41).

## Päätökset

- **Päätös 6.12.2026.** Alkuperäinen pyyntö: "avaa alithreadi forkata hsl navigaattorin navigointitoiminnallisuus tähän sovellukseen."
- **Päätös 6.12.2026.** "no jos tämä on uusi idea niin sitten reititys tarvitaan. sitä voi ainakin suunnitella, sikö?"
- **Päätös 6.12.2026.** "joo avaa sessiothreadi suunnittelemaan reititys"
- **Päätös 6.12.2026.** "ni tämä olisi uusi nappula kartta virta viimeisimmät läheisyys navigointi"
- **Päätös 6.12.2026.** "no kyllähän reitit pitäisi sitten alkaa tallentaa sqliteen." Tämä korvaa käyttötapauksen Tallennus lauseen "Reittiä tai matkoja ei tallenneta." reittien osalta. Matkojen tallentamatta jättäminen pysyy, koska uusi päätös koskee vain reittejä.
- **Päätös 6.12.2026.** "Kotiosoitteen suojaa ei tarvita kun tämä on yksityistä dataa."
- **Päätös 6.12.2026.** "bussikin on ajoneuvo, ei siinä ole ristiriitaa."
- **Päätös 6.12.2026.** "postinumeroalueiden lataamiseen on uusi toiminto tulossa."
- **Päätös 6.12.2026.** "tallennetut reitit näkyvät vain sovelluksessa"
- **Päätös 6.12.2026.** "Suunniteltu ja toteutunut aika: reitin ja samalla matkalla kuljettujen segmenttien vertailu, koska ne ovat samassa tietokannassa on hyvä käyttökokemus. se voi tulla näin että uutta reittiä suunniteltaessa käytetään aikaisempia sujuvuustietoja hyväksi parhaan reitin valinnassa. viikonpäivä ja kellonaika relevantteja. voi joutua tekemään viikko- kuukausi- ja vuorokaudenaikakalentereja."
- **Päätös 6.12.2026.** "Omat nopeudet relevantteja omilla toistuvilla navigaatiosuunnitelmilla, että suunnitellaan matkat omalle vauhdille, ei jonkun muun"

**Korvattu päätös.** Päätös 4.12.2026 "reititystä ei tarvita." ja siitä johdettu "sovellus ei käytä reititystä" [käyttötapauksissa](kayttotapaukset.md) on korvattu 6.12.2026 yllä olevilla päätöksillä. Korvaus koskee reittien hakemista ja seuraamista. Segmenttien tunnistus OSM-tieverkosta ilman reittiä pysyy ennallaan, koska mikään uusi päätös ei koske sitä.

## Mitä HSL:n navigointi tekee käyttäjälle

Lähde on [digitransit-ui](https://github.com/HSLdevcom/digitransit-ui) commitissa 936b80e, kansio `src/client/component/itinerary/navigator`. Navigointi seuraa yhtä valittua joukkoliikenteen reittiehdotusta. Se ei ole autonavigaattorin kaltaista käännös käännökseltä -opastusta.

1. Käyttäjä valitsee Reittioppaassa reittiehdotuksen ja käynnistää navigoinnin. [NaviContainer.jsx](https://github.com/HSLdevcom/digitransit-ui/blob/936b80efc062e719d44f45d45f3b20957ce96fd9/src/client/component/itinerary/navigator/NaviContainer.jsx) yhdistää käyttäjän sijainnin ja ajoneuvojen sijainnit.
2. Näytöllä on kortti kulloisestakin vaiheesta, kuten kävele pysäkille, nouse linjaan ja jää pois. Lähde [NaviCardContainer.jsx](https://github.com/HSLdevcom/digitransit-ui/blob/936b80efc062e719d44f45d45f3b20957ce96fd9/src/client/component/itinerary/navigator/NaviCardContainer.jsx) ja [NaviInstructions.jsx](https://github.com/HSLdevcom/digitransit-ui/blob/936b80efc062e719d44f45d45f3b20957ce96fd9/src/client/component/itinerary/navigator/NaviInstructions.jsx).
3. Reaaliaikatiedot haetaan säännöllisesti uudelleen, ja nykyinen ja seuraava osuus päätellään niistä. Lähde [useRealtimeLegs.js](https://github.com/HSLdevcom/digitransit-ui/blob/936b80efc062e719d44f45d45f3b20957ce96fd9/src/client/component/itinerary/navigator/hooks/useRealtimeLegs.js).
4. Sijainti projisoidaan osuuden viivalle, josta lasketaan kuljettu matka ja etäisyys viivasta. Funktio `pathProgress` tiedostossa [NaviUtils.jsx](https://github.com/HSLdevcom/digitransit-ui/blob/936b80efc062e719d44f45d45f3b20957ce96fd9/src/client/component/itinerary/navigator/NaviUtils.jsx).
5. Kun vaihto ei reaaliaikatietojen mukaan enää ehdi, käyttäjä saa hälytyksen ja painikkeen uuteen reittihakuun. Funktio `findTransferProblems` samassa tiedostossa.
6. Navigointi päättyy, kun käyttäjä on 20 metrin päässä määränpäästä. Vakio `DESTINATION_RADIUS` samassa tiedostossa.

Kansiossa on noin 2400 riviä, joista noin 700 on logiikkaa ja loput React-komponentteja ja tyylejä. Logiikkakin on kytketty Reactiin, Relayhin, react-intl-käännöksiin ja sovelluksen config-olioon. Sujuvuusvilkku on TypeScript-sovellus ilman Reactia.

Sovelluksessa oli reitin seuraaja. kulku.js:stä siirretty `src/kulku/itinerary_watcher.ts` kertoi, onko sijainti reitillä, säteellä 50 metriä ja kolmen peräkkäisen poikkeaman rajalla. Se poistettiin commitissa ba75fe2 käyttäjän päätöksellä 6.12.2026: "poista itinerary watcher kokonaan". Tiedosto on git-historiassa commitissa ba75fe2^. Se oli AGPL-3.0-lisensoitu kuten sovellus.

## Ehdotetut käyttötapaukset

Jokainen käyttötapaus on ehdotus vahvistettavaksi.

1. **Reittihaku.**
   - Rooli: sovelluksen käyttäjä.
   - Tavoite: saada reittiehdotus nykyisestä sijainnista määränpäähän.
   - Laukaisu: käyttäjä valitsee määränpään kartalta tai hakee sen nimellä.
   - Onnistumisen ehto: kartalla näkyy vähintään yksi reittiehdotus, jossa on lähtö- ja saapumisaika ja osuudet kulkutapoineen. Esimerkki: Pasila–Otaniemi junalla ja bussilla 550.
2. **Navigoinnin käynnistys ja vaiheohje.**
   - Rooli: sovelluksen käyttäjä.
   - Tavoite: tietää koko matkan ajan, mitä tehdä seuraavaksi.
   - Laukaisu: käyttäjä käynnistää navigoinnin valitulle reittiehdotukselle.
   - Onnistumisen ehto: näytöllä on aina nykyisen vaiheen ohje, kuten kävele pysäkille Pasila tai nouse linjaan 550, ja ohje vaihtuu, kun vaihe vaihtuu.
3. **Reitiltä poikkeaminen.**
   - Rooli: sovelluksen käyttäjä.
   - Tavoite: huomata, että on lähtenyt reitiltä.
   - Laukaisu: sijainti on reitin viivasta kauempana kuin poikkeamaraja.
   - Onnistumisen ehto: sovellus ilmoittaa poikkeamasta ja tarjoaa uuden reittihaun nykyisestä sijainnista.
4. **Myöhästyvä vaihto.**
   - Rooli: joukkoliikenteen käyttäjä.
   - Tavoite: tietää ajoissa, ettei vaihto ehdi.
   - Laukaisu: reaaliaikatiedon mukaan saapuminen vaihtopysäkille on myöhemmin kuin jatkoyhteyden lähtö.
   - Onnistumisen ehto: sovellus näyttää hälytyksen ja painikkeen uuteen reittihakuun ennen vaihtopysäkkiä.
5. **Perille saapuminen.**
   - Rooli: sovelluksen käyttäjä.
   - Tavoite: navigointi päättyy itsestään.
   - Laukaisu: sijainti on määränpään säteen sisällä.
   - Onnistumisen ehto: navigointi päättyy, ja kartta palaa sujuvuusnäkymään.
6. **Reitti omalla vauhdilla ja omista sujuvuustiedoista.** Ehdotus päätösten 6.12.2026 pohjalta.
   - Rooli: käyttäjä, jolla on toistuvia matkoja ja tallennettuja segmenttejä.
   - Tavoite: reitti ja sen kesto lasketaan omalla vauhdilla ja aiemmista omista sujuvuustiedoista kyseisenä viikonpäivänä ja kellonaikana, ei jonkun muun vauhdilla.
   - Laukaisu: käyttäjä hakee reittiä, ja reitin varrella on omia tallennettuja segmenttejä.
   - Onnistumisen ehto: ehdotukset on järjestetty omien nopeuksien mukaan, ja kesto vastaa omia aiempia matkoja samaan aikaan. Esimerkki: maanantaina kello 8 pyöräilyreitti valitaan rinnakkaiskadulle, koska omat maanantaiaamun nopeudet Mannerheimintiellä ovat 9 km/h ja rinnakkaiskadulla 16 km/h.
7. **Suunniteltu ja toteutunut.** Ehdotus päätösten 6.12.2026 pohjalta.
   - Rooli: sovelluksen käyttäjä.
   - Tavoite: nähdä, miten matka toteutui suunnitelmaan verrattuna.
   - Laukaisu: navigointi on päättynyt perillä.
   - Onnistumisen ehto: tallennettu reitti näyttää osuuksittain suunnitellun ja toteutuneen ajan samalla matkalla kuljetuista segmenteistä. Esimerkki: kävely pysäkille oli suunniteltu 4 minuutiksi ja kesti 6.

## Vaihtoehdot

| | Fork | Rajapinta | Oma reititys tieverkolla |
|---|---|---|---|
| Mitä tehdään | digitransit-ui:n navigointilogiikka siirretään TypeScriptiksi ilman Reactia | Reittiehdotukset ja reaaliaika haetaan Digitransitin GraphQL-rajapinnasta, seuranta tehdään sovelluksessa | Reitti lasketaan puhelimessa sovelluksen ladatusta tieverkosta |
| Joukkoliikenne | Vain rajapinnan kanssa, koska fork on pelkkä käyttöliittymä | Kyllä | Ei |
| Kävely, pyöräily, auto | Rajapinnan kautta | Kyllä | Kyllä ladatuilla postinumeroalueilla |
| Toimii ilman verkkoa | Ei | Ei | Kyllä |
| Lisenssi | EUPL 1.2 tai AGPLv3, sopii sovelluksen AGPL-3.0:aan | Ei koodin copyleftiä, data CC BY 4.0 ja OSM-osa ODbL | Kirjastosta riippuen MIT tai Apache-2.0 |
| Kustannus | Ei maksua, työmäärä oletus | Ei maksua, avain vaaditaan | Ei maksua |

### Fork

- Lähde: [COPYING](https://github.com/HSLdevcom/digitransit-ui/blob/936b80efc062e719d44f45d45f3b20957ce96fd9/COPYING) kertoo kaksoislisenssin EUPL v1.2 ja AGPLv3.
- Lisenssi: forkkaus on mahdollista. Koska koodi on tarjolla myös AGPLv3:lla, sen voi ottaa suoraan sovelluksen AGPL-3.0-lisenssin alle. Lisäksi [EUPL 1.2:n liite](https://eur-lex.europa.eu/legal-content/EN/TXT/?uri=CELEX:32017D0863) listaa AGPL v3:n yhteensopivaksi lisenssiksi, ja [Interoperable Europen matriisi](https://interoperable-europe.ec.europa.eu/collection/eupl/matrix-eupl-compatible-open-source-licences) sanoo, että EUPL-osia sisältävän kokonaisuuden voi jakaa AGPL:llä. Velvoitteet ovat samat kuin nyt kulku.js:n takia: lähdekoodi saajille, tekijänoikeusmerkinnät säilyvät ja muutokset merkitään. Luonnoksen aiempi väite, että fork pakottaisi lisenssin vaihtoon, oli väärä.
- Rajaus: fork ei tuo reittejä eikä reaaliaikaa, vaan tarvitsee Digitransit-rajapinnan. Navigointi ei ole digitransit-ui:n npm-paketeissa ([packages](https://github.com/HSLdevcom/digitransit-ui/tree/936b80efc062e719d44f45d45f3b20957ce96fd9/packages)), joten käytännössä kyse on uudelleenkirjoituksesta.
- Kustannus: ei maksua. Siirron työmäärä noin 700 rivistä on oletus, koska sille ei ole lähdettä.

### Rajapinta

- Lähteet: [rekisteröinti](https://digitransit.fi/en/developers/api-registration/), [Routing API](https://digitransit.fi/en/developers/apis/1-routing-api/), [käyttöehdot](https://digitransit.fi/en/developers/apis/7-terms-of-use/), [pyörät, skuutit ja autot](https://digitransit.fi/en/developers/apis/1-routing-api/bicycles-scooters-cars/).
- Avain: tuotantorajapinta vaatii rekisteröinnin ja avaimen. Avain lähetetään otsakkeena tai parametrina `digitransit-subscription-key`. Rekisteröinti tehdään portaalissa https://portal-api.digitransit.fi/, ja se vaatii nimen, sähköpostin ja kaksivaiheisen tunnistautumisen.
- Ehdot: ei maksua. Käyttörajoja on valvottu 31.1.2024 alkaen, mutta lukuja ei julkaista, ja rajojen kerrotaan estävän vain väärinkäyttöä. Digitransit voi sulkea tilin ilman ilmoitusta ja muuttaa rajapintaa ilman ennakkoilmoitusta. Ehdot eivät kiellä eivätkä salli avaimen sijoittamista mobiilisovellukseen, eli asia on auki.
- Data: CC BY 4.0, jolloin Digitransit mainitaan tekijänä ja datan hakuaika kerrotaan. OSM-pohjainen paikka- ja osoitedata on ODbL.
- Alueet: hsl, waltti, finland eli Suomi ja Viro, sekä varely. Kulkutavat: kävely, pyöräily, auto, kaupunkipyörät ja joukkoliikenne.
- Lisenssi: rajapinnan kutsuminen ei kopioi koodia, joten koodin copyleft ei koske sitä.
- Ristiriita periaatteen kanssa: sovellus toimii [käyttötapausten](kayttotapaukset.md) mukaan "kokonaan puhelimessa ilman omaa palvelinta". Rajapinta on ulkoinen palvelin eikä oma, mutta reittihaku lähettää lähtö- ja määränpään Digitransitille.

### Oma reititys sovelluksen tieverkolla

- Lähde: sovelluksen tieverkon segmenteillä on päätesolmut `start_node` ja `end_node`, geometria ja tagit, katso [tietomalli.md](tietomalli.md#segmentti-tieverkossa). Ne muodostavat verkon, jossa reitin voi laskea.
- Kirjastot: [ngraph.path](https://github.com/anvaka/ngraph.path) on MIT-lisensoitu JavaScript-reitinhakukirjasto ilman karttadataa. [BRouter](https://github.com/abrensch/brouter) on MIT-lisensoitu ja toimii Androidilla ilman verkkoa omana sovelluksenaan. [GraphHopper](https://github.com/graphhopper/graphhopper) on Apache-2.0, mutta sen Android-käyttöä ei enää tueta virallisesti. [Valhalla](https://github.com/valhalla/valhalla) on MIT, ja Androidille on vain kolmannen osapuolen kääre.
- Rajaus: ei joukkoliikennettä eikä reaaliaikaa, joten HSL:n navigoinnin käyttötapaus myöhästyvästä vaihdosta jää pois. Reitti toimii vain ladatuilla postinumeroalueilla.
- Kustannus: ei maksua, ei avainta, ei verkkoliikennettä reittihaussa.

## Ehdotus katselmointiin

Ehdotus on rajapinta reittihakuun ja oma seuranta, joka käyttää kulku.js:n reitin seuraajaa. Seuraaja on poistettu sovelluksesta commitissa ba75fe2, joten ehdotuksen seurantaosa on vanhentunut.

- Peruste 1. Pyyntö oli HSL-navigaattorin navigointi, ja se on joukkoliikennematkan seuraamista. Joukkoliikennereitit ja reaaliaika tulevat vain rajapinnasta, joten oma reititys ei täytä käyttötapausta myöhästyvästä vaihdosta.
- Peruste 2. Rajapinta on HSL:n ja Digitransitin ylläpitämä tuote, ja se on maksuton.
- Peruste 3, vanhentunut, koska itinerary_watcher on poistettu. Reitiltä poikkeaminen ratkaistiin testatulla itinerary_watcherilla, joka on poistettu commitissa ba75fe2, joten forkista tarvittaisiin enintään `pathProgress` ja `findTransferProblems`. Niiden siirto on lisenssin puolesta sallittua, joten forkin ja rajapinnan välillä ei tarvitse valita. Fork on täydennys rajapinnalle eikä vaihtoehto sille.
- Peruste 4. Oma reititys tieverkolla on ainoa vaihtoehto, joka pysyy kokonaan puhelimessa.
- Peruste 5, päätösten 6.12.2026 jälkeen. Digitransit laskee reitit omilla oletusnopeuksillaan eikä voi käyttää sovelluksen omia segmenttinopeuksia painoina. Käyttötapaus 6 vaatii siksi oman reitityksen tieverkolla kävelylle, pyöräilylle ja autoilulle, jolloin tieverkon segmenttien painona on oma keskinopeus kyseiselle viikonpäivälle ja kellonajalle. Joukkoliikenne tulee edelleen rajapinnasta, ja sen kävelyosuuksien kesto voidaan laskea uudelleen omalla kävelyvauhdilla. Tarkistettu ehdotus on siis molemmat: oma reititys omilla nopeuksilla ja rajapinta joukkoliikenteelle.

## Avoimet kysymykset

Näihin ei ole valittu oletusta.

1. Rajataanko navigointi joukkoliikenteeseen, vai kuuluvatko myös kävely, pyöräily ja autoilu? Esimerkki joukkoliikenteestä: Pasila–Otaniemi junalla ja bussilla 550. Esimerkki ilman: pyöräilyreitti Pasilasta Otaniemeen.
2. Hyväksytäänkö, että reittihaku lähettää lähtö- ja määränpään Digitransitille, vaikka sovellus muuten toimii vain puhelimessa? Esimerkki: haku Pasilasta Otaniemeen lähettää molemmat koordinaatit osoitteeseen api.digitransit.fi.
3. Kenen nimiin Digitransitin avain rekisteröidään, ja saako sen sijoittaa APK:hon? Esimerkki: avain build-asetuksissa näkyy jokaiselle APK:n purkajalle.
4. Ratkaistu 6.12.2026: omia nopeuksia ja aiempia sujuvuustietoja käytetään, katso Päätökset ja käyttötapaus 6.

## Luonnos ehdotetusta ratkaisusta

Tämä luonnos kuvaa katselmointiin ehdotetun ratkaisun eli rajapinnan ja oman seurannan. Polku, käyttöliittymät, koodit ja tietomallit ovat ehdotuksia, eikä koodia kirjoiteta ennen kuin käyttäjä on vahvistanut käyttötapaukset. Jos käyttäjä valitsee oman reitityksen tieverkolla, reittihaku vaihtuu ja myöhästyvä vaihto poistuu, mutta seuranta pysyy samana.

### Käyttäjän polku

- **Rooli:** liikkuja, jolla on Android-puhelin ja Sujuvuusvilkku.
- **Tavoite:** päästä määränpäähän valitulla reitillä ja tietää koko ajan, mitä tehdä seuraavaksi.
- **Laukaisija:** käyttäjä painaa näkymävalitsimen painiketta Navigointi.
- **Vaiheet:**
  1. Käyttäjä hakee määränpään nimellä tai painaa pitkään kartalla. Lähtöpaikka on nykyinen sijainti.
  2. Sovellus hakee Digitransitista reittiehdotukset ja näyttää ne listana ja kartalla.
  3. Käyttäjä valitsee ehdotuksen ja painaa Aloita navigointi.
  4. Näytön yläreunassa on vaihekortti, kuten "Kävele pysäkille Pasila, 300 m". Kartta näyttää reitin ja sijainnin. Tallennus jatkuu ennallaan, jos se on päällä.
  5. Sovellus hakee nykyisen ja seuraavan osuuden reaaliaikatiedot kymmenen sekunnin välein, kuten HSL:n navigointi tekee.
  6. Kun sijainti poikkeaa reitiltä tai vaihto ei ehdi, kortin tilalle tulee hälytys ja painike Hae uusi reitti.
  7. Kun sijainti on 20 metrin päässä määränpäästä, navigointi päättyy ja kartta palaa sujuvuusnäkymään.
- **Ongelmat:** verkkoyhteys puuttuu reittihaussa, avain on suljettu tai rajoitettu ja rajapinta palauttaa 403, GPS-sijainti on epätarkka asemalla, ja käyttäjä sulkee sovelluksen kesken navigoinnin.
- **Onnistuminen:** käyttäjä on perillä, ja jokainen vaihe näkyi kortissa oikeaan aikaan.
- **Todiste:** oikea matka puhelimella ja näyttökuvat kortista kussakin vaiheessa. Synteettisiä GPS-jälkiä ei käytetä.

Testit:

| Taso | Testi |
| --- | --- |
| Yksikkö | Reittiehdotuksen jäsennys tallennetusta oikeasta Digitransit-vastauksesta tuottaa osuudet oikeassa järjestyksessä. |
| Yksikkö | Vaihe vaihtuu, kun sijainti ohittaa osuuden päätepisteen. |
| Yksikkö | Myöhästyvä vaihto tunnistetaan, kun saapumisen arvioitu aika on myöhemmin kuin jatko-osuuden lähtö. |
| Laite | Oikea matka Pasilasta Otaniemeen, kortti vaihtuu vaiheittain ja navigointi päättyy perillä. |

### Käyttöliittymät

![Käyttöliittymäluonnos](navigointi-kayttoliittyma.svg)

Kuvan kellonajat ja linjat ovat havainnollistuksia eivätkä oikeita aikatauluja.

1. **Reittihaku.** Hakukenttä määränpäälle ja lista reittiehdotuksista. Jokaisella rivillä ovat lähtö- ja saapumisaika, kesto ja osuudet kulkutapoineen. Valittu ehdotus piirretään kartalle.
2. **Navigointi.** Vaihekortti yläreunassa, reitti ja sijainti kartalla, alareunassa seuraava vaihe ja painike Lopeta.
3. **Hälytys.** Kortti vaihtuu hälytykseksi, kun vaihto ei ehdi tai käyttäjä on poistunut reitiltä. Painike Hae uusi reitti tekee haun nykyisestä sijainnista.

**Päätös 6.12.2026.** "ni tämä olisi uusi nappula kartta virta viimeisimmät läheisyys navigointi" Navigointi on siis viides painike näkymävalitsimessa `nakymavalitsin` painikkeiden Kartta, Virta, Viimeisimmät ja Läheisyys jälkeen, eikä valikkoon tule uutta riviä. Kuvan kolme näkymää ovat Navigointi-näkymän tiloja. Tilarivi, tallennuspainikkeet ja muut näkymät pysyvät ennallaan.

### Koodit

Uudet moduulit tulevat kansioon `src/navigointi`. Alla on rajapintaluonnos ilman toteutusta.

| Tiedosto | Tehtävä | Lähde |
| --- | --- | --- |
| `digitransit.ts` | Reittihaku `planConnection` ja osuuden päivitys `leg(id)` | Kyselyt [PlanConnection.js](https://github.com/HSLdevcom/digitransit-ui/blob/936b80efc062e719d44f45d45f3b20957ce96fd9/src/client/component/itinerary/queries/PlanConnection.js) ja [LegQuery.js](https://github.com/HSLdevcom/digitransit-ui/blob/936b80efc062e719d44f45d45f3b20957ce96fd9/src/client/component/itinerary/queries/LegQuery.js) |
| `seuranta.ts` | Nykyinen osuus, kuljettu matka, poikkeama ja perillä olo | `pathProgress` ja `DESTINATION_RADIUS` NaviUtilsista, poikkeama poistetusta `src/kulku/itinerary_watcher.ts`:stä, git-historia ba75fe2^ |
| `vaihdot.ts` | Myöhästyvän vaihdon tunnistus | `findTransferProblems` NaviUtilsista |
| `ohje.ts` | Vaihekortin teksti osuudesta | NaviInstructions.jsx:n ohjetyypit |
| `nakyma.ts` | Navigointi-näkymä näkymävalitsimeen: haku, kortti ja hälytys | Sovelluksen nykyinen käyttöliittymä |

```ts
// digitransit.ts
export function haeReitit(lahto: Paikka, kohde: Paikka, kulkutavat: Kulkutavat): Promise<Reittiehdotus[]>;
export function paivitaOsuus(osuus: Osuus): Promise<Osuus>;

// seuranta.ts
export function luoSeuranta(reitti: Reittiehdotus): {
  sijainti(fix: PointFeature<unknown>): Seurantatila;
  paivitaOsuudet(osuudet: Osuus[]): void;
};

// vaihdot.ts
export function myohastyvatVaihdot(osuudet: Osuus[], nyt: number): Vaihto[];

// ohje.ts
export function vaiheohje(tila: Seurantatila): string;
```

Nimet `haeReitit`, `luoSeuranta` ja muut ovat ehdotuksia. Digitransitin kenttien nimet tulevat sellaisinaan rajapinnasta, katso [tietomalli.md](tietomalli.md#reitti).

## Seuraukset ja ehdotukset katselmointiin

Nämä seuraavat käyttötapauksista ja päätöksestä tallentaa reitit SQLiteen. Jokainen kohta on ehdotus tai avoin kysymys, ei päätös.

### Suoraan seuraavat muutokset

1. **Reittitaulut SQLiteen.** Ehdotus: taulut reittiehdotukselle ja osuuksille sovelluksen tiedostoon `sujuvuusvilkkuSQLite.db` taulun `segment` rinnalle, kentät Digitransitin nimin, katso [tietomalli.md](tietomalli.md#reitti). Peruste: reitti on käyttäjän omaa dataa kuten segmentit, ja käyttötapaus 7 vertaa niitä samassa tietokannassa. Esimerkki: rivi Pasila–Otaniemi 8.12–8.47 ja sen neljä osuutta.
2. **Nimiristiriita `leg`.** Raakadatassa on jo taulu `leg`, joka tarkoittaa osamatkaa eli yhden kulkutavan aikaväliä. Digitransitin `leg` on reitin osuus. Avoin: mikä nimi reitin osuuden taululle annetaan. Esimerkki: `itinerary_leg` tai Digitransitin nimi sellaisenaan.
3. **Poisto.** Ehdotus: oma toiminto Poista reitit Poista segmentit- ja Poista raakadata -toimintojen mallilla. Esimerkki: vahvistus "Poistetaanko kaikki tallennetut reitit? Segmentit ja raakadata säilyvät. Poistoa ei voi perua."
4. **Säilytysaika.** Avoin: säilytetäänkö reitit pysyvästi kuten segmentit vai säilytysajan mukaan kuten raakadata. Käyttötapaus 6 hyötyy pitkästä historiasta. Esimerkki: 30 päivän säilytyksellä marraskuun reitit katoavat joulukuussa.
5. **Mitä tallennetaan.** Avoin: kaikki haetut ehdotukset, vain valittu reitti vai vain loppuun navigoitu reitti. Esimerkki: haku palauttaa viisi ehdotusta, käyttäjä valitsee yhden ja keskeyttää matkalla.
6. **Reaaliaikamuutokset.** Avoin: tallennetaanko arvioidut ajat jokaisesta päivityksestä vai vain viimeinen. Esimerkki: kymmenen sekunnin päivityksistä syntyisi noin 200 riviä 35 minuutin matkalla.
7. **Sujuvuuskalenterit.** Käyttötapaus 6 tarvitsee omat nopeudet viikonpäivän ja kellonajan mukaan. Taulussa `segment` on jo `end_timestamp`, `average_speed` ja `mode`, joten viikonpäivä ja tunti saadaan tallennetusta datasta ilman uusia kenttiä. Nykyinen sujuvuuskartta laskee keskinopeuden ilman aikaa. Avoin: mitkä kalenterit tehdään ja millä tarkkuudella. Esimerkki: vuorokaudenaikakalenteri tunneittain, viikkokalenteri viikonpäivittäin ja kuukausikalenteri kuukausittain, jolloin Mannerheimintien osuudelle saadaan maanantaiaamun 8–9 keskinopeus.
8. **Vähäinen data.** Avoin: mitä käytetään, kun segmentillä ei ole omia ajoja kyseisenä aikana. Esimerkki: osuudella on 40 ajoa arkiaamuisin mutta ei yhtään sunnuntai-iltana.

### Muut seuraukset

9. **Postinumeroalueet.** Oma reititys toimii vain ladatuilla alueilla. Alueiden lataukseen on tulossa uusi toiminto, joten navigointi käyttää sitä eikä lataa alueita itse.
10. **Tallennetut reitit näkyvät vain sovelluksessa** päätöksen 6.12.2026 mukaan. Reittihaku lähettää silti lähtö- ja määränpään Digitransitille, katso avoin kysymys 2.
11. **Kotiosoite ja bussi.** Kotiosoitteen suojaa ei lisätä, ja bussi tallentuu ajoneuvona kuten nyt, päätökset 6.12.2026.
