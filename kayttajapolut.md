---
title: "Käyttäjän polut ja niiden testit"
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
  - date: "2026-12-09"
    change: "Uusi polku: Tieverkon kehityskartta"
  - date: "2026-12-08"
    change: "Epistemic review D1: polku Tiedon jalostaminen lisätty, sisältö puuttuu"
  - date: "2026-12-08"
    change: Nopeusrajoitusnäytölle oma polku koodin app/nopeusnaytto.ts mukaan
  - date: "2026-12-07"
    change: Frontmatter lisätty
classification: public
---

# Käyttäjän polut ja niiden testit

Polut on johdettu vahvistetuista käyttötapauksista ja päätöksistä tiedostossa [kayttotapaukset.md](kayttotapaukset.md). Jokaisesta polusta kerrotaan rooli, tavoite, laukaisija, vaiheet, mahdolliset ongelmat, onnistumisen ehto ja todiste, joka osoittaa onnistumisen. Polun jälkeen on lueteltu testit, joita se tarvitsee. Tämä on testien ainoa määrittely. Polut vastaavat käyttötapauksia Tallennus, Autoilun nopeusnäyttö, Nopeusraja, Oma sujuvuuskartta, Datan poisto ja Raakadata. Jokainen testi tiedostoissa `test/oma-sujuvuus.test.ts`, `test/tieverkko.test.ts`, `test/datan-poisto.test.ts` ja `test/raakadata-asetukset.test.ts` vastaa yhtä alla olevaa riviä.

Testit ovat ehdotus 5.12.2026 segmenttimallin mukaan, eikä käyttäjä ole vielä vahvistanut niitä.

Segmenttien tunnistus todennetaan oikealla datalla, issue #6, eikä keinotekoisilla GPS-jäljillä.

Testejä on kahdenlaisia:

- **Yksikkötesti** ajetaan koneella käsin tehdyillä segmenttiriveillä. Se vartioi ytimen laskentaa.
- **Laitetesti** ajetaan puhelimessa. Se on ainoa tapa todentaa sijainti, tallennus ja kartta.

## Käyttöönotto

- **Rooli:** liikkuja, jolla on Android-puhelin.
- **Tavoite:** saada sovellus tallentamaan omia segmenttejä.
- **Laukaisija:** käyttäjä lataa APK:n GitHub Releasesta.
- **Vaiheet:** APK:n asennus, sovelluksen avaus, tieverkon lataus käynnistyksessä, sijainti- ja ilmoitusluvan anto ensimmäisellä tallennuksella.
- **Ongelmat:** asennus estyy tuntemattomasta lähteestä, sijaintilupa evätään, tieverkon kopiointi epäonnistuu tai on hidas.
- **Onnistuminen:** sovellus näyttää tilan "Valmis", ja tallennuksen voi aloittaa.
- **Todiste:** näyttökuva puhelimesta.

Tietomallin elementit vaiheittain:

- APK:n asennus, sovelluksen avaus ja lupien anto: ei tietomallin elementtiä.
- tieverkon lataus käynnistyksessä: [Segment](tietomalli.md#segment), [Segmentti tieverkossa](tietomalli.md#segmentti-tieverkossa).

Testit:

| Taso | Testi |
| --- | --- |
| Laite | APK asentuu, sovellus käynnistyy ja näyttää tilan "Valmis". |
| Laite | Kun sijaintilupa on evätty, Sijaintiasetukset-painike avaa sovelluksen asetussivun. |

Yksikkötestiä tämä polku ei tarvitse, koska kaikki sen vaiheet ovat laitteen toimintaa.

## Tallennus

- **Rooli:** liikkuja kävellen, juosten, pyörällä tai autolla.
- **Tavoite:** kuljettujen segmenttien nopeudet tallentuvat ilman, että puhelinta tarvitsee käsitellä liikkuessa. Segmentti on tieverkon osa risteyksestä seuraavaan, katso [tietomalli.md](tietomalli.md).
- **Laukaisija:** käyttäjä valitsee kulkutavan ja kytkee tallennuksen kerran päälle. Puhelimen tunnistus vaihtaa kulkutavan automaattisesti, painikkeen valinta päivittyy mukana ja käyttäjä voi yhä valita itse.
- **Vaiheet:** puhelin lukitaan ja laitetaan taskuun. Sovellus tunnistaa kuljetut segmentit ja kerää peräkkäiset segmentit jaksoksi. Kun segmentin nopeus on eri nopeusluokassa kuin jakso, jakso tallennetaan, jos se kuljettiin vähintään kolmessa sekunnissa. Tallennus pysyy päällä sovelluksen uudelleenkäynnistyksen yli, kunnes käyttäjä kytkee sen pois. Segmenteistä ei muodosteta matkoja, eikä käyttäjä näe luetteloa matkoista.
- **Ongelmat:** taustasijainti pysähtyy, väärä segmentti valitaan risteyksessä tai rinnakkaisella väylällä, kotiovi tai määränpää tallentuu, kotipiha tallentuu kotona vietetyn ajan pituisena segmenttinä, liikennevalopysähdys estää segmentin tallentumisen, sovellus sulkeutuu kesken jakson, lyhyet segmentit kuten suojatien ylitys antavat epätarkan nopeuden.
- **Onnistuminen:** tallennetut segmentit vastaavat kuljettua reittiä ilman alku- ja loppupäätä. Alle 3 km/h kuljettuja segmenttejä ja alle kolmessa sekunnissa kuljettuja jaksoja ei ole, ja nopeudet ovat uskottavia.
- **Todiste:** oikealla reitillä kerätyt segmentit verrattuna kuljettuun reittiin.

Tietomallin elementit vaiheittain:

- kulkutavan valinta: [Kuljettu segmentti](tietomalli.md#kuljettu-segmentti) kenttä `mode`, [Raakadata](tietomalli.md#raakadata) taulu `mode_switch`.
- segmenttien tunnistus: [GPS-piste](tietomalli.md#gps-piste), [Solmu](tietomalli.md#solmu), [Tie](tietomalli.md#tie), [Risteys](tietomalli.md#risteys), [Segmentti tieverkossa](tietomalli.md#segmentti-tieverkossa), [Liikkumismuodot tageista](tietomalli.md#liikkumismuodot-tageista), [Segmenttien rakennussäännöt](tietomalli.md#segmenttien-rakennussäännöt), [Tieverkon sallitut tiet ja pääsysuodatin](tietomalli.md#tieverkon-sallitut-tiet-ja-pääsysuodatin), [Maastotietokannan polut ja ajopolut](tietomalli.md#maastotietokannan-polut-ja-ajopolut), [Rakennuksen lähdetietokanta](tietomalli.md#rakennuksen-lähdetietokanta).
- jakson keruu ja tallennus: [Jakso](tietomalli.md#jakso), [Kuljettu segmentti](tietomalli.md#kuljettu-segmentti).

Testit:

| Taso | Testi | Vartioi |
| --- | --- | --- |
| Yksikkö | Alle kolmessa sekunnissa kuljettu jakso ei tallennu, ja lyhyt segmentti tallentuu osana vähintään kolmen sekunnin jaksoa. | Lyhyet segmentit |
| Laite | Tallennus jatkuu lukitulla näytöllä 10 minuuttia ilman aukkoja. | Taustasijainti |
| Laite | Risteyksessä valitaan segmentti, jota pitkin jatkettiin. Todennetaan oikealla datalla. | Oikea segmentti |
| Laite | Ajoradan vieressä kulkeva pyörätie valitaan, kun jälki seuraa pyörätietä, ja auto kirjautuu ajoradalle eikä viereiselle jalkakäytävälle. Todennetaan oikealla datalla. | Rinnakkaiset väylät |
| Laite | Aloitusristeystä edeltävästä matkasta ja viimeistä risteystä seuraavasta segmentistä ei tallennu mitään, eikä kotona käynti tallenna kotipihaa. Todennetaan oikealla datalla. | Kotiovi, määränpää ja kotipiha |
| Laite | Liikennevalopysähdys ei estä segmentin tallentumista. Todennetaan oikealla datalla. | Liikennevalopysähdys |
| Laite | Nopeudet ja ohitusajat ovat uskottavia kuljettuun reittiin verrattuna. Todennetaan oikealla datalla. | Uskottavat nopeudet |
| Laite | Jakso säilyy, vaikka sovellus sulkeutuu kesken tallennuksen. Todennetaan oikealla datalla. | Sulkeutuminen |
| Laite | Alle 3 km/h kuljettu segmentti ei tallennu, ja yli 3 km/h kuljettu tallentuu. Todennetaan oikealla datalla. | Nopeusraja |

## Autoilun nopeusnäyttö

- **Rooli:** autoilija.
- **Tavoite:** nähdä autoillessa oma ajonopeus lukitusnäytön päällä ilman, että puhelinta tarvitsee avata.
- **Laukaisija:** kulkutapa on autoilu ja tallennus on päällä. Näyttö avautuu tallennuksen alkaessa autoilulla tai kulkutavan vaihtuessa autoiluksi ja sulkeutuu, kun kulkutapa vaihtuu tai tallennus päättyy. Vain puhelimessa, ei selaimessa.
- **Vaiheet:** jokainen sijaintipiste lähettää näytölle nopeuden km/h pyöristettynä. Näkymä on natiivi NopeusActivity, joka näkyy lukitusnäytön päällä, issue 25.
- **Ongelmat:** sijaintipisteessä ei ole nopeutta, jolloin näytetty nopeus jää ennalleen.
- **Onnistuminen:** autoilun aikana lukitusnäytöllä näkyy ajonopeus.
- **Todiste:** näyttökuva lukitusnäytöstä autoilun aikana.

Tietomallin elementit vaiheittain:

- nopeusnäyttö: [Kuljettu segmentti](tietomalli.md#kuljettu-segmentti) kenttä `mode` arvolla `car`, [GPS-piste](tietomalli.md#gps-piste).

## Autoilun nopeusrajoitusnäyttö

- **Rooli:** autoilija.
- **Tavoite:** nähdä autoillessa kuljetun tien nopeusrajoitus samalla lukitusnäytön näkymällä kuin ajonopeus.
- **Laukaisija:** sama kuin nopeusnäytöllä, eli autoilu tallennuksen ollessa päällä.
- **Vaiheet:** autoilun alkaessa sovellus lukee ladattujen alueiden tieverkkotiedostoista segmentit, joilla on nopeusrajoitus ja tagi `car`. Kun autoilun segmentti päättyy, näytölle lähetetään sen segmentin rajoitus, jonka alku- ja loppusolmu vastaavat päättynyttä segmenttiä. Jos alueiden tiedostot vaihtuvat kesken autoilun, rajoitukset luetaan heti uudelleen. Koodi on tiedostossa `app/nopeusnaytto.ts`. Näytetään juuri päättyneen segmentin rajoitus, päätös 5.12.2026, issue 25. Parhaillaan seurattavan segmentin rajoitus on issuessa 35.
- **Ongelmat:** segmentillä ei ole nopeusrajoitusta tai alueen tieverkkotiedostoa ei ole ladattu, jolloin edellinen rajoitus jää näkyviin. Näytetty rajoitus on aina edellisen, juuri päättyneen segmentin. Autoilun päättyessä rajoitus tyhjenee.
- **Onnistuminen:** autoilun aikana lukitusnäytöllä näkyy kuljetun tien nopeusrajoitus.
- **Todiste:** näyttökuva lukitusnäytöstä autoilun aikana.

Tietomallin elementit vaiheittain:

- nopeusrajoitusnäyttö: [Segmentti tieverkossa](tietomalli.md#segmentti-tieverkossa) kentät `start_node`, `end_node`, `tags` ja `nopeusrajoitus`, [Nopeusrajoitus](tietomalli.md#nopeusrajoitus).

## Oman sujuvuuden katselu

- **Rooli:** liikkuja, jolla on tallennettuja segmenttejä.
- **Tavoite:** nähdä, missä oma liikkuminen on sujuvaa ja missä hidasta, kaikilla kulkutavoilla.
- **Laukaisija:** käyttäjä avaa sovelluksen tai painaa Näytä oma sujuvuus.
- **Vaiheet:** kartta näyttää kaikkien kulkutapojen keskinopeudet segmenteittäin yhteisellä väriasteikolla, ja viivatyyli kertoo kulkutavan. Juoksu piirretään katkoviivana ja pyöräily viiva-pisteenä. Segmentin kaksi kulkusuuntaa saavat omat nopeutensa, ja viimeksi kuljettu suunta piirtyy päällimmäiseksi.
- **Ongelmat:** kulkutapojen nopeudet sekoittuvat, suuntien nopeudet sekoittuvat, renkaan tai silmukan puoliskot sekoittuvat, kulkutavat eivät erotu.
- **Onnistuminen:** saman tien kävely-, juoksu-, pyöräily- ja autoilunopeus näkyvät erikseen oikeilla väreillä.
- **Todiste:** näyttökuva kartasta, jolla on tunnettuja matkoja.

Tietomallin elementit vaiheittain:

- keskinopeudet segmenteittäin: [Sujuvuus](tietomalli.md#sujuvuus), [Kuljettu segmentti](tietomalli.md#kuljettu-segmentti) kenttä `average_speed`, [Segmentti tieverkossa](tietomalli.md#segmentti-tieverkossa), [Solmu](tietomalli.md#solmu), [Jakso](tietomalli.md#jakso) nopeusluokat.
- viivatyyli kulkutavan mukaan: [Kuljettu segmentti](tietomalli.md#kuljettu-segmentti) kenttä `mode`.
- suunnat erikseen: [Sujuvuus](tietomalli.md#sujuvuus), [Kuljettu segmentti](tietomalli.md#kuljettu-segmentti) kenttä `end_timestamp`, [Segmenttien rakennussäännöt](tietomalli.md#segmenttien-rakennussäännöt) sivusiirto, [Rakennuksen lähdetietokanta](tietomalli.md#rakennuksen-lähdetietokanta) leveydet.

Testit:

| Taso | Testi | Vartioi |
| --- | --- | --- |
| Yksikkö | Saman tien keskinopeus ja kertojen määrä lasketaan usealta matkalta. | Keskinopeus |
| Yksikkö | Kävely, pyöräily ja autoilu samalla tiellä kertyvät eri karttoihin. | Kulkutavat eivät sekoitu |
| Yksikkö | Saman OSM-tien kaksi segmenttiä saavat omat nopeutensa. | Sujuvuus segmenteittäin |
| Yksikkö | Segmentin kaksi kulkusuuntaa kertyvät erikseen, ja viimeksi kuljettu suunta piirtyy päällimmäiseksi. | Kaksi suuntaa |
| Yksikkö | Tieverkon rakennuksen jälkeen jokainen segmentti yksilöityy alku- ja loppusolmullaan, paitsi samojen solmujen väliset suorat. | Renkaat ja silmukat |
| Laite | Kartta näyttää kaikki kulkutavat oikeilla väreillä ja viivatyyleillä. | Väriasteikko ja viivatyylit |
| Laite | Jalkakäytävälle ja ajoradalle kertyvät eri nopeudet. Todennetaan oikealla datalla. | Jalkakäytävä omana segmenttinään |

## Datan poisto

- **Rooli:** liikkuja, joka haluaa poistaa tallennetut segmentit.
- **Tavoite:** poistettu data ei vaikuta enää mihinkään.
- **Laukaisija:** käyttäjä painaa Poista segmentit. Raakadatan poisto on oma toimintonsa Poista raakadata Raakadata-ikkunassa.
- **Vaiheet:** vahvistusikkuna, poisto, kartan päivitys.
- **Ongelmat:** poistettujen segmenttien nopeudet jäävät sujuvuuskarttaan.
- **Onnistuminen:** sujuvuuskartta on tyhjä, kuin mitään segmenttiä ei olisi koskaan tallennettu. Raakadata säilyy.
- **Todiste:** yksikkötesti ja näyttökuva.

Tietomallin elementit vaiheittain:

- laukaisija, vahvistusikkuna ja poisto: [Raakadata](tietomalli.md#raakadata) toiminnot Poista segmentit ja Poista raakadata, [Kuljettu segmentti](tietomalli.md#kuljettu-segmentti) taulu `segment`.
- kartan päivitys: [Sujuvuus](tietomalli.md#sujuvuus).

Testit:

| Taso | Testi |
| --- | --- |
| Yksikkö | Kaiken datan poisto tyhjentää segmentit ja sujuvuuskartan. |

## Raakadata

- **Rooli:** liikkuja, joka haluaa nähdä, mitä puhelin hänestä kerää.
- **Tavoite:** kaikki puhelimen anturit ja sijainti tallentuvat raakadatana vain puhelimeen, ja käyttäjä näkee ne ja voi rajata ne.
- **Laukaisija:** tallennus kytketään päälle, ja käyttäjä avaa Raakadata-ikkunan tai vaihtaa näkymää valitsimella Kartta, Virta ja Viimeisimmät.
- **Vaiheet:** keruu käynnistyy tallennuksen mukana ja jatkuu näytön sammuessa. Suodatin kytkee lähteitä pois ja päälle. Virta näyttää rivit sitä mukaa kuin ne tulevat, ja Viimeisimmät näyttää jokaisen lähteen uusimman rivin. Puhelimen tunnistama kulkutapa vaihtaa kulkutapapainikkeen valinnan, ja pieni piste painikkeessa näyttää tunnistetun tavan. Näyttö pysyy päällä, kun sovellus on auki.
- **Ongelmat:** keruu katkeaa näytön sammuessa, lähde ei tuota rivejä, suodatin ei pysäytä lähdettä, kulkutavan automaattinen vaihto ei toimi todellisessa liikkeessa, tietomäärä kasvaa liian suureksi.
- **Onnistuminen:** kaikki 19 taulua saavat rivejä, suodatin pysäyttää ja jatkaa lähdettä, ja näkymät toimivat.
- **Todiste:** rivimäärät puhelimen tiedostossa `raakadataSQLite.db` ja näyttökuvat näkymistä.

Tietomallin elementit vaiheittain:

- keruu tallennuksen mukana: [Raakadata](tietomalli.md#raakadata), [GPS-piste](tietomalli.md#gps-piste), [Äänen luokittelu](tietomalli.md#äänen-luokittelu), [Äänitallenne](tietomalli.md#äänitallenne), [Osamatkat ja kulkutavan vaihdot](tietomalli.md#osamatkat-ja-kulkutavan-vaihdot), [Katselmoinnin korjaukset 5.12.2026](tietomalli.md#katselmoinnin-korjaukset-5122026), [Toteutuksessa tehdyt säännöt](tietomalli.md#toteutuksessa-tehdyt-säännöt).
- suodatin ja säilytysaika: [Raakadata](tietomalli.md#raakadata) suodatin, säilytys ja asetukset.
- Virta ja Viimeisimmät: [Raakadata](tietomalli.md#raakadata) lokinäkymä, näkymät ja Viimeisimmät.
- kulkutavan automaattinen vaihto: [Raakadata](tietomalli.md#raakadata) taulut `activity_transition`, `activity_recognition` ja `mode_switch`, [Osamatkat ja kulkutavan vaihdot](tietomalli.md#osamatkat-ja-kulkutavan-vaihdot).

Testit:

| Taso | Testi | Vartioi |
| --- | --- | --- |
| Yksikkö | Suodattimessa on 20 lähdettä seitsemässä ryhmässä. | Suodatin |
| Yksikkö | Säilytysaika on oletuksena 30 päivää ja rajattu välille 1–730. | Säilytysaika |
| Yksikkö | Lähde on oletuksena päällä ja pois vain valinnalla. | Suodatin |
| Yksikkö | Ryhmän ruutu on merkitty vain, kun kaikki sen lähteet ovat päällä. | Suodatin |
| Yksikkö | Valittu näkymä palautuu tallennetusta arvosta, oletuksena Kartta. | Näkymän valitsin |
| Yksikkö | Virran rivit näytetään oikein: BLOB heksoina, aika paikallisena kellonaikana, desimaalit kolmella desimaalilla, taulun nimi ryhmän värillä ja sensor_event anturityypin mukaan. | Virta |
| Yksikkö | Ikä ja nopeus näkyvät muodossa "0,4 s sitten · 18,0/s", nopeus on viimeisen 10 sekunnin rivimäärä jaettuna kymmenellä, ja yli minuutin ikä näytetään minuutteina tai tunteina. | Viimeisimmät |
| Yksikkö | Tila on ei kerätä, ei rivejä, tuore tai yli 10 sekuntia vanha, eikä tapahtumista rivejä tuottavien lähteiden ikää näytetä oranssina. | Viimeisimmät |
| Laite | Kaikki 19 taulua saavat rivejä ja jokainen lähde kerää, kun se on suodattimessa päällä. | Keruu lähteittäin |
| Laite | Keruu jatkuu näytön ollessa sammutettuna, Bluetoothia lukuun ottamatta. | Taustakeruu |
| Laite | Suodattimesta pois otettu lähde lakkaa tallentamasta, ja takaisin kytketty jatkaa. | Suodatin |
| Laite | Valitsin vaihtaa näkymiä Kartta, Virta ja Viimeisimmät, ja valinta säilyy uudelleenkäynnistyksessä. | Näkymän valitsin |
| Laite | Virta pysähtyy, kun sitä vierittää alaspäin, ja jatkuu palautuspainikkeella. | Virran pysäytys |
| Laite | Puhelimen tunnistama kulkutapa vaihtaa kulkutapapainikkeen valinnan, ja painikkeen piste näyttää tunnistetun tavan. Todennetaan todellisella liikkeellä. | Automaattinen vaihto |
| Laite | Näyttö pysyy päällä, kun sovellus on auki. | Näyttö päällä |

## Tiedon jalostaminen

Käyttäjä 8.12.2026 istunnossa 5385f802: "Eli tarvitaan uusi käyttäjän polku, joka on tiedon jalostaminen. Ja tietomallielementit, joille ei ole käyttäjän polkua, niin niille etsitään tarkoitus sillä tiedon jalostamisen käyttäjän polulla. Tai sitten niitä siivotaan pois."

Polun vaiheet ja testit puuttuvat. Issue [64](https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/64).

## Tieverkon kehityskartta

- **Rooli:** tieverkon kehittäjä.
- **Tavoite:** nähdä yhden alueen rakennettu tieverkko kartalla kulkutavoittain ja tarkistaa, että segmentit, pinnat, ajorata-alueet ja nauhoitetut matkat ovat oikeissa paikoissa ennen julkaisua.
- **Laukaisija:** kehittäjä rakentaa alueen tieverkon ja avaa kehityskartan osoitteessa `kehitys-verkko.html?alue=<postinumero>`.
- **Vaiheet:** kartta lataa alueen kannan `<alue>.db`, pohjakartan `<alue>.pmtiles` ja valinnaiset tiedostot: pinnat, ajorata-alueet, lasketun nopeusrajoitusalueen kehän, nopeusmerkit ja matkojen viennit. Kehittäjä valitsee suodattimista näytettävät kulkutavat ja tasot. Segmenttiä napsauttamalla näkyvät solmupari, rivinumero, tagit ja nopeusrajoitus tai pinta. Nauhoitetut matkat piirretään sovelluksen omalla sujuvuustasolla kaikkien muiden tasojen päälle.
- **Ongelmat:** taso tai valintaruutu katoaa muutoksen jälkeen, kahden kulkutavan rivit peittävät toisensa, väri ei kerro lähteen tietoa, kartta näyttää vanhan kannan.
- **Onnistuminen:** jokainen kulkutapa näkyy omana viivanaan oikealla etäisyydellä keskiviivasta. Kaikki valintaruudut ovat suodattimissa ja kytkevät tasonsa. Matkat näkyvät samannäköisinä kuin sovelluksessa.
- **Todiste:** kuvakaappaus ja suodattimien valintaruutujen lista ennen ja jälkeen jokaisen kehityskartan muutoksen.

Tietomallin elementit vaiheittain:

- verkon lataus: [Segmentti tieverkossa](tietomalli.md#segmentti-tieverkossa), kenttä `tags`, osio Kulkutapojen sivuttainen sijainti.
- matkojen piirto: [Kuljettu segmentti](tietomalli.md#kuljettu-segmentti).

Testit:

| Taso | Testi | Vartioi |
| --- | --- | --- |
| Selain | Suodattimissa ovat car, bicycle, walk, umpipäät ja rajasolmut, laskettu nopeusrajoitusalue, nopeusmerkit ja ajorata-alueet, kun tiedostot ovat olemassa, latausjärjestyksestä riippumatta. | Kadonneet valintaruudut |
| Selain | Sujuvuustasot ovat kartan tasojärjestyksessä viimeisinä. | Matkat päällimmäisinä |
| Selain | Kävely-, pyörä- ja autorivit piirtyvät järjestyksessä kävely, pyörä, auto ylhäältä alas. | Peittyminen |

## Poistetut testit

**Päätös 4.12.2026.** Nämä yhdeksän testiä poistetaan. Taulukon kaksi viimeistä testiä poistui samana päivänä, kun pysähdyksen tunnistus ja matkojen tallennus poistuivat.

| Poistettu testi | Miksi ei tarvittu |
| --- | --- |
| Pysähdys 6 minuutiksi 50 metrin säteelle päättää matkan | Yhdistyy samaan testiin neljän minuutin pysähdyksen kanssa. |
| Hidas 150 metrin liike kuudessa minuutissa ei päätä matkaa | Ei vastaa mitään polun ongelmaa. |
| Umpikujaan ajo ja pysähdys ei kaada käsittelyä | Regressiotesti kulku.js:n bugille. Tässä koodissa bugia ei ole ollut. |
| 20 ja 8 km/h nopeudet ±1 km/h | Yhdistyy samaan testiin ohitusaikojen kanssa. |
| Peräkkäiset pisteet samalla aikaleimalla | kulku.js:n bugi, ei tämän koodin. |
| 3 minuutin pysähdys risteyksessä | Liikennevalopysähdys on jo matkan päättymisen testissä. |
| Puiston polku valitaan kuten katu | Polku on tieosuus siinä missä katukin. Ei erillistä polun ongelmaa. |
| Matka kerrallaan päivitetty kartta on sama kuin alusta laskettu | Toteutuksen yksityiskohta, ei käyttäjälle näkyvä asia. |
| Kävelymatka ei vaikuta pyöräilyn sujuvuuteen | Sama asia kuin testissä, jossa kolme kulkutapaa kertyy eri karttoihin. |
| Kuuden minuutin pysähdys päättää matkan, neljän minuutin pysähdys ei | Pysähdyksen tunnistus poistui. Nopeusraja 3 km/h korvasi sen, ja neljän minuutin liikennevalopysähdyksen testi jäi. |
| Yhden matkan poiston jälkeen sujuvuuskartta on sama kuin ilman matkaa | Matkoja ei tallenneta, joten yksittäistä matkaa ei voi poistaa. |

**Päätös 5.12.2026.** Keinotekoisia GPS-jälkiä ajavat testit poistetaan. **Peruste.** Algoritmi arvioidaan oikealla datalla, issue #6. Niiden vartioimat asiat ovat nyt Laite-tason testejä, jotka todennetaan oikealla datalla. Tiedostoissa `test/oma-sujuvuus.test.ts`, `test/tieverkko.test.ts`, `test/datan-poisto.test.ts` ja `test/raakadata-asetukset.test.ts` on nyt 27 yksikkötestiä. Lisäksi kansiossa `test/kulku` on 14 kulku.js-vertailutestiä, jotka eivät kuulu käyttäjän polkuihin. Yksikkötestejä on yhteensä 41.
