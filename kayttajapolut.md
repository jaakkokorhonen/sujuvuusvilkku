# Käyttäjän polut ja niiden testit

Polut on johdettu vahvistetuista käyttötapauksista ja päätöksistä tiedostossa [kayttotapaukset.md](kayttotapaukset.md). Jokaisesta polusta kerrotaan rooli, tavoite, laukaisija, vaiheet, mahdolliset ongelmat, onnistumisen ehto ja todiste, joka osoittaa onnistumisen. Polun jälkeen on lueteltu testit, joita se tarvitsee. Tämä on testien ainoa määrittely. Polut vastaavat käyttötapauksia Tallennus, Nopeusraja, Oma sujuvuuskartta ja Datan poisto. Jokainen testi tiedostoissa `test/matkan-tallennus.test.ts`, `test/oma-sujuvuus.test.ts` ja `test/datan-poisto.test.ts` vastaa yhtä alla olevaa riviä.

Testejä on kahdenlaisia:

- **Yksikkötesti** ajetaan koneella keinotekoisilla jäljillä ja tieverkoilla. Se vartioi ytimen laskentaa.
- **Laitetesti** ajetaan puhelimessa. Se on ainoa tapa todentaa sijainti, tallennus ja kartta.

## Käyttöönotto

- **Rooli:** liikkuja, jolla on Android-puhelin.
- **Tavoite:** saada sovellus tallentamaan omia tieosuuksia.
- **Laukaisija:** käyttäjä lataa APK:n GitHub Releasesta.
- **Vaiheet:** APK:n asennus, sovelluksen avaus, tieverkon lataus käynnistyksessä, sijainti- ja ilmoitusluvan anto ensimmäisellä tallennuksella.
- **Ongelmat:** asennus estyy tuntemattomasta lähteestä, sijaintilupa evätään, tieverkon kopiointi epäonnistuu tai on hidas.
- **Onnistuminen:** sovellus näyttää tilan "Valmis", ja tallennuksen voi aloittaa.
- **Todiste:** näyttökuva puhelimesta.

Testit:

| Taso | Testi |
| --- | --- |
| Laite | APK asentuu, sovellus käynnistyy ja näyttää tilan "Valmis". |
| Laite | Kun sijaintilupa on evätty, Sijaintiasetukset-painike avaa sovelluksen asetussivun. |

Yksikkötestiä tämä polku ei tarvitse, koska kaikki sen vaiheet ovat laitteen toimintaa.

## Tallennus

- **Rooli:** liikkuja kävellen, pyörällä tai autolla.
- **Tavoite:** kuljettujen tieosuuksien nopeudet tallentuvat ilman, että puhelinta tarvitsee käsitellä liikkuessa.
- **Laukaisija:** käyttäjä valitsee kulkutavan ja kytkee tallennuksen kerran päälle.
- **Vaiheet:** puhelin lukitaan ja laitetaan taskuun. Sovellus tunnistaa tieosuudet ja tallentaa ne sitä mukaa kuin ne valmistuvat. Tallennus pysyy päällä sovelluksen uudelleenkäynnistyksen yli, kunnes käyttäjä kytkee sen pois. Tieosuuksista ei muodosteta matkoja, eikä käyttäjä näe luetteloa matkoista.
- **Ongelmat:** taustasijainti pysähtyy, väärä tieosuus valitaan risteyksessä tai rinnakkaisella väylällä, kotiovi tai määränpää tallentuu, kotipiha tallentuu kotona vietetyn ajan pituisena tieosuutena, liikennevalopysähdys estää tieosuuden tallentumisen, sovellus sulkeutuu kesken tieosuuden.
- **Onnistuminen:** tallennetut tieosuudet vastaavat kuljettua reittiä ilman alku- ja loppupäätä. Alle 3 km/h kuljettuja tieosuuksia ei ole, ja nopeudet ovat uskottavia.
- **Todiste:** oikealla reitillä kerätyt tieosuudet verrattuna kuljettuun reittiin.

Testit:

| Taso | Testi | Vartioi |
| --- | --- | --- |
| Yksikkö | Risteyksessä valitaan tieosuus, jota pitkin jatkettiin. | Oikea tieosuus |
| Yksikkö | Ajoradan vieressä kulkeva pyörätie valitaan, kun jälki seuraa pyörätietä. | Rinnakkaiset väylät |
| Yksikkö | Auto kirjautuu ajoradalle eikä viereiselle jalkakäytävälle. | Rinnakkaiset väylät |
| Yksikkö | Aloitus- ja lopputieosuudesta ei tallennu mitään. | Kotiovi ja määränpää |
| Yksikkö | Kotona käynti ei tallenna kotipihaa, vaikka koti on umpikujassa ja sieltä lähdetään samaa tietä. | Kotipiha ja nopeusraja |
| Yksikkö | Neljän minuutin liikennevalopysähdys ei katkaise tieosuutta. | Liikennevalopysähdys |
| Yksikkö | Tunnetun nopeuden jäljestä lasketut nopeudet ovat ±1 km/h ja ohitusajat ±5 s. | Uskottavat nopeudet |
| Yksikkö | Tieosuus tallentuu heti valmistuessaan, joten se säilyy, vaikka sovellus sulkeutuu kesken tallennuksen. | Sulkeutuminen |
| Yksikkö | Alle 3 km/h kuljettu tieosuus ei tallennu, ja yli 3 km/h kuljettu tallentuu. | Nopeusraja |
| Laite | Tallennus jatkuu lukitulla näytöllä 10 minuuttia ilman aukkoja. | Taustasijainti |

## Oman sujuvuuden katselu

- **Rooli:** liikkuja, jolla on tallennettuja tieosuuksia.
- **Tavoite:** nähdä, missä oma liikkuminen on sujuvaa ja missä hidasta, kaikilla kulkutavoilla.
- **Laukaisija:** käyttäjä avaa sovelluksen tai painaa Näytä oma sujuvuus.
- **Vaiheet:** kartta näyttää kaikkien kulkutapojen keskinopeudet tieosuuksittain yhteisellä väriasteikolla, ja viivatyyli kertoo kulkutavan.
- **Ongelmat:** kulkutapojen nopeudet sekoittuvat, lyhyiden tieosuuksien epätarkat nopeudet vääristävät karttaa, kulkutavat eivät erotu.
- **Onnistuminen:** saman tien kävely-, pyöräily- ja autoilunopeus näkyvät erikseen oikeilla väreillä.
- **Todiste:** näyttökuva kartasta, jolla on tunnettuja matkoja.

Testit:

| Taso | Testi | Vartioi |
| --- | --- | --- |
| Yksikkö | Saman tien keskinopeus ja kertojen määrä lasketaan usealta matkalta. | Keskinopeus |
| Yksikkö | Kävely, pyöräily ja autoilu samalla tiellä kertyvät eri karttoihin. | Kulkutavat eivät sekoitu |
| Yksikkö | Alle 6 sekunnissa kuljettu tieosuus jää sujuvuuskartasta pois. | Lyhyet tieosuudet |
| Yksikkö | Saman OSM-tien kaksi tieosuutta saavat omat nopeutensa. | Sujuvuus tieosuuksittain |
| Yksikkö | Jalkakäytävälle ja ajoradalle kertyvät eri nopeudet. | Jalkakäytävä omana tieosuutenaan |
| Laite | Kartta näyttää kaikki kulkutavat oikeilla väreillä ja viivatyyleillä. | Väriasteikko ja viivatyylit |

## Datan poisto

- **Rooli:** liikkuja, joka haluaa poistaa kaiken tallennetun datan.
- **Tavoite:** poistettu data ei vaikuta enää mihinkään.
- **Laukaisija:** käyttäjä painaa Poista kaikki.
- **Vaiheet:** vahvistusikkuna, poisto, kartan päivitys.
- **Ongelmat:** poistettujen tieosuuksien nopeudet jäävät sujuvuuskarttaan.
- **Onnistuminen:** sujuvuuskartta on tyhjä, kuin mitään ei olisi koskaan tallennettu.
- **Todiste:** yksikkötesti ja näyttökuva.

Testit:

| Taso | Testi |
| --- | --- |
| Yksikkö | Kaiken datan poisto tyhjentää tieosuudet ja sujuvuuskartan. |

## Poistetut testit

Käyttäjä päätti 4.12.2026 poistaa nämä yhdeksän testiä sanoilla "Poista ne". Taulukon kaksi viimeistä testiä poistui samana päivänä, kun pysähdyksen tunnistus ja matkojen tallennus poistuivat. Yksikkötestejä on nyt 14.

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
