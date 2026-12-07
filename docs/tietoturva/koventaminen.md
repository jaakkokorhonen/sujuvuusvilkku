---
title: Sovelluksen koventaminen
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
    change: Sovelluksen koventaminen
classification: public
---

# Sovelluksen koventaminen

Laadittu 7.12.2026. Pohjana on GitHubin raakadata-haaran commit 0bf5381. Rivinumerot on päivitetty 7.12.2026 commitin 5336373 mukaan.

Havainnot on järjestetty käyttäjälle näkyvän vaikutuksen ja toistuvuuden mukaan. Mittaamaton tieto on merkitty sanalla Oletus.

## 1. Kojelautakamera kuumentaa puhelimen

- **Havainto 6.12.2026.** Kojelautakamera koodaa 1080p-videota häviöttömästi x264-koodekilla, `x264jni.c:18` ja `:29`. Testipuhelin ylikuumeni, ja lataus pysähtyi.
- **Päätös 7.12.2026.** Ylikuumeneminen on ratkaistu julkaisemalla akku- ja lämpötiedot Tietovirta- ja Viimeiset-näkymiin. Lisätoimia tehdään vasta, jos lämpötila nousee uudelleen ongelmaksi. **Peruste.** Käyttäjä näkee lämpötilan itse.
- **Toimenpiteet.** Ei toimenpiteitä.

## 2. Levytila

- **Havainto.** Häviötön video vie paljon levytilaa. Raakadatan säilytys on oletuksena 30 päivää ja videon 72 tuntia, enintään 730 tuntia, `Kojelautakamera.java:29–31`.
- **Päätös 7.12.2026.** Levyn täyttyminen on ratkaistu antamalla käyttäjälle keinot säätää datan vanhenemista. **Peruste.** Säätämällä säilytysaikoja käyttäjä voi optimoida levyn käyttöä tehokkaasti, ja sovelluksessa on tarkoitus olla vapaan tilan tarkistus ja tilanhallinta.
- **Toimenpiteet.** Vapaan tilan tarkistus, ilmoitus vähäisestä levytilasta ja ohjaus säilytysaikoihin ovat issuessa https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/48. Tarkistusta ei löydy koodista, haettu commitista ec77d66.

## 3. Tietokannan eheys

- **Havainto 6.12.2026.** Sovelluksen ulkopuolinen lukija näki tietokannassa virheitä, kun sovellus kirjoitti samaan tiedostoon samanaikaisesti. Analyysin mukaan virheet syntyivät lukijassa, ja tiedosto oli ehjä. Sovelluksen rajattu lukureitti on Raakadata.query, `RaakadataPlugin.java:593–652`.
- **Päätös 7.12.2026.** Tietokannan eheydelle ei tehdä toimenpiteitä. **Peruste.** Eheysongelmia ei ole koskaan ollut, ja SQLite on hyvin vakaa tuote.
- **Toimenpiteet.** Ei toimenpiteitä.

## 4. Rajaamaton kysely

- **Havainto.** Rajaamaton kysely suureen tauluun voi varata niin paljon muistia, että prosessi kaatuu. Sovelluksen omat kyselyt ovat rajattuja. Ilman aikaväliä tehtävä Raakadata.query käyttää kutsujan limit-arvoa, `RaakadataPlugin.java:620–621`.
- **Päätös 7.12.2026.** Rajaamaton kysely sallitaan. **Peruste.** Aivan uuden tietokannan voi haluta hakea rajaamattomalla kyselyllä. Työkalun käyttäjältä oletetaan perustaitoja.
- **Toimenpiteet.** Ei toimenpiteitä.

## 5. Kaatuminen toisessa puhelimessa

- **Vaikutus ja toistuvuus.** Toisessa puhelimessa havaittiin kaatuminen, jonka syy jäi auki. Kaatumisen pino tallentuu `RaakadataCollector.java:268–272`, mutta R8-optimoinnin jälkeisen pinon purku vaatii mapping-tiedoston, katso kohta 9.
- **Päätös 7.12.2026.** Ei toimenpiteitä. **Peruste.** Kaatuminen ei toistunut.

## 6. Aluetiedostojen lataus

- **Havainto.** Lataus kirjoitetaan väliaikaiseen .osa-nimeen ja nimetään valmiiksi vasta onnistuneen latauksen jälkeen, joten keskeytys jättää vanhan version käyttöön, `app/alueet.ts:81–89`. Tiivistettä ei tarkisteta.
- **Mitä eheys vaarantaisi.** Aluetiedostot ovat pohjakarttaa ja tieverkkoa, eli passiivista avointa dataa. Virheellinen tiedosto vaarantaisi vain alueen kartan ja segmenttien tunnistuksen. Tahallinen muutos vaatisi julkaisuosoitteen hallintaa, eli saman kaappauksen kuin hyökkäyspolku 1.
- **Päätös 7.12.2026.** Erillistä tiivistettä ei lisätä. **Peruste.** Aluetiedostot ovat passiivista avointa dataa, eikä niihin kohdistuvaa hyökkäystä tunneta. Tiiviste ei suojaisi mitään, mitä julkaisuketjun suojaus ei jo kata.
- **Toimenpiteet.** Ei toimenpiteitä.

## 7. Itsepäivitys ja julkinen allekirjoitusavain

- **Tilanne.** Testiversiot allekirjoitetaan repossa olevalla julkisella debug-avaimella, päätös 4.12.2026. Itsepäivitys hakee päivitykset vain omistajan hallitsemasta julkaisuosoitteesta, `Paivitys.java:50`, ja tarkistaa Android-asennuspaketin SHA-256-tiivisteen, `:200–224` ja `:324–325`. Tuotantotagi keskeytyy ilman julkaisuavainta, `release.yml:84–87`.
- **Päätös 7.12.2026.** Julkinen debug-avain ei vaadi toimenpiteitä. **Peruste.** Kuka tahansa ei voi asentaa versiota sovelluksen päälle, koska omistaja hallitsee julkaisuosoitetta. Kaikki sovelluksen data on lyhytikäistä. Tietoturvan, suojaamisen ja juridiikan kannalta sovellus on digitaalinen kojelautakamera.
- **Johtopäätös.** Julkinen avain ei avaa hyökkäyspolkua, koska vieras asennuspaketti ei tule itsepäivityksen kautta. Avaimen vaihto ei myöskään hävitä säilytettävää dataa, koska data on lyhytikäistä. Jäljelle jää julkaisuketjun kaappaus, joka on hyökkäyspolku 1 ja jota toimitusketjun osio käsittelee. Tuotantoversion avain tallennetaan GitHubin salaisuutena, katso soveltuvuuslausunnon kohta 8.24.
- **Toimenpiteet.** Ei toimenpiteitä tähän kohtaan.

## 8. WebView-debuggaus testitageissa

- **Vaikutus ja toistuvuus.** Jokainen testitagin versio. Kun puhelin on USB-kaapelilla tietokoneessa ja kehittäjäasetukset ovat päällä, tietokone voi lukea ja muuttaa koko sovelluksen tilaa, raakadata mukaan lukien. Tämä on päätetty tarkoituksella, koska puhelimen tutkiminen tarvitsee sitä. Riski koskee vain testaajia.
- **Koodi.** `capacitor.config.ts:9` ja `release.yml:75`.
- **Ehdotus.** Ei muutosta testitageihin. Tuotantotagissa debuggaus pysyy pois päältä, mikä on jo nykyinen käytös. Tarkistus lisätään julkaisuun vasta, kun tuotantojulkaisu tehdään.

## 9. R8:n mapping-tiedosto julkaisuun

- **Vaikutus ja toistuvuus.** Jokainen julkaisuversion kaatuminen. R8 on Androidin koodin pienentäjä, joka muuttaa luokkien nimet. Tallennettua pinoa ei voi purkaa ilman mapping-tiedostoa, joten syy jää arvailuksi.
- **Koodi.** `android/app/build.gradle:92`, minifyEnabled. Ennen korjausta julkaisu latasi vain asennuspaketin, nyt `release.yml:110` liittää mapping-tiedoston.
- **Ehdotus.** `android/app/build/outputs/mapping/release/mapping.txt` liitetään julkaisutyönkulun artefaktiksi ja GitHub-julkaisuun. Tiedosto ei sisällä raakadataa.
- **Tila.** Toteutettu raakadata-haaraan 7.12.2026, commit 88eb5a3, ja todennettu testitagilla v0.0.1-testi.37. Julkaisuun liitetään `sujuvuusvilkku-<versio>-mapping.txt`.

## 10. Riippuvuuksien lukitus

- **Vaikutus ja toistuvuus.** Ei käyttäjälle näkyvää vaikutusta tähän mennessä. Väite, että versioita ei ole lukittu, pitää vain osittain. package.json käyttää 23 kertaa ^-merkintää, mutta julkaisu ajaa `npm ci` package-lock.jsonista `release.yml:66`, joten npm-versiot ovat lukittuja. Gradle-riippuvuudet ovat kiinteitä versioita, ja Androidin natiivikehityspaketti on kiinnitetty `build.gradle:46`. GitHub Actions oli viitattu tageilla kuten `actions/checkout@v4`, ja tagi voi siirtyä. Commitista 88eb5a3 alkaen Actionit on kiinnitetty commit-tiivisteisiin, esimerkiksi `release.yml:54`.
- **Ehdotus.** Actions-viittaukset kiinnitetään commit-tiivisteisiin. Muu lukitus riittää nykyisellään.
- **Tila.** Toteutettu raakadata-haaraan 7.12.2026, commit 88eb5a3, ja todennettu testitagilla v0.0.1-testi.37. Kaikki Actionit on kiinnitetty, ja `.github/dependabot.yml` päivittää tiivisteet viikoittain.

## 11. Yksityisyys, luvat, varmuuskopiointi ja verkko

- **Varmuuskopiointi.** `AndroidManifest.xml:5` allowBackup on false, joten liikkumisdata ei siirry Googlen varmuuskopioon. Ei muutosta.
- **Komponentit.** Vain pääaktiviteetti on exported `AndroidManifest.xml:19`. Muut palvelut ja vastaanottimet ovat exported false. Ei muutosta.
- **FileProvider.** `res/xml/file_paths.xml` sallii external-path- ja cache-path-juuret. **Päätös 7.12.2026.** Ei toimenpiteitä. **Peruste.** External-pathia on käytetty ajoittain tietokantadumppeihin, eikä siinä näy erityistä hyökkäysvektoria.
- **Luvat.** Luvat vastaavat kerättävää dataa. UPDATE_PACKAGES_WITHOUT_USER_ACTION ja REQUEST_INSTALL_PACKAGES `AndroidManifest.xml:99–100` liittyvät itsepäivitykseen, katso kohta 7.
- **Verkkoliikenne.** Kaikki havaitut osoitteet ovat https-osoitteita. Julkaisuversion manifesti ei salli selkokielistä liikennettä. Debug-käännöksen `android/app/src/debug/res/xml/network_security_config.xml` sallii selkokielisen liikenteen osoitteeseen localhost aluetiedostojen lataukseen koneen palvelimelta adb reverse -yhteyden yli. Raakadataa ei lähetetä verkkoon eikä viedä sovelluksen ulkopuolelle.
- **Vienti.** Käyttäjä voi viedä visualisoinnin, `app/vienti.ts`. Sovellus kirjoittaa GeoJSON-tiedoston jaettuun Lataukset-kansioon, josta mikä tahansa tallennustilan lukuluvan saanut sovellus voi lukea sen, ja avaa selaimessa sujuvuuskartta-repon lataussivun. Käyttäjä lähettää tiedoston itse, ja pull requestin hyväksymisen jälkeen tiedosto on julkinen. Tiedostossa ovat segmenttien viivat, kulkutapa, keskinopeus ja aikaikkuna eli kuukausi, viikonpäivä ja tunti, mutta ei päivämäärää, vuotta eikä raakadataa. Android 9 ja 10 kysyvät tallennukseen luvan `WRITE_EXTERNAL_STORAGE`, `AndroidManifest.xml:110–111`.
- **Tietokannan salaus.** Raakadata on salaamaton tiedosto sovelluksen omassa kansiossa. Android suojaa kansion muilta sovelluksilta. Tämän lisäksi ei ehdoteta mitään ilman käyttäjän päätöstä.

## Hyökkäyspolut

Lista perustuu koodiin. Todennäköisyydet ovat Oletus, koska hyökkäyksiä ei ole havaittu. Polut on järjestetty merkittävyyden mukaan.

1. **Julkaisuketju.** Tämä on ainoa etänä toimiva polku, joka koodista löytyi. Jos GitHub-tili, repon kirjoitusoikeus tai julkaisutyönkulku kaapataan, hyökkääjä voi julkaista oman asennuspaketin. Itsepäivitys asentaa sen ilman käyttäjän toimia, koska sovelluksella on lupa UPDATE_PACKAGES_WITHOUT_USER_ACTION `AndroidManifest.xml:99`. Tiiviste tulee samasta julkaisusta kuin asennuspaketti, joten se ei suojaa tältä. Sama polku aukeaisi epäsuorasti, jos julkaisutyönkulun GitHub Actionin tagi siirrettäisiin. Actionit on sittemmin kiinnitetty commit-tiivisteisiin. npm-paketit asennetaan lukitustiedostosta, joten niiden riski on pienempi. Suojana ovat GitHub-tilin kaksivaiheinen tunnistautuminen ja Actions-viittausten kiinnitys commit-tiivisteisiin.
2. **Fyysinen pääsy avattuun puhelimeen.** Kun kehittäjäasetukset ja USB-debuggaus ovat päällä, testitagin WebView-debuggaus antaa tietokoneelle pääsyn sovelluksen tilaan ja raakadataan. Polku vaatii puhelimen hallussapidon. Varmuuskopiointi on pois päältä, joten adb backup ei toimi. **Päätös 7.12.2026.** USB-debuggaus on päällä vain tutkimuksen ajan.
3. **Tietokantadumpit jaetussa tallennustilassa.** Puhelimen jaetussa tallennustilassa olevan dumpin voi lukea mikä tahansa sovellus, jolla on tallennustilan lukulupa. Polku on olemassa vain silloin, kun dumppeja tehdään.
4. **Muut sovellukset samassa puhelimessa.** Muille sovelluksille näkyy vain pääaktiviteetti. Tarkistettu koodista 7.12.2026: vain MAIN- ja LAUNCHER-suodatin, ei syvälinkkejä, eikä sovelluksen koodi lue saapuvaa intenttiä. Laitetesti on penetraatiotestauksen suunnitelmassa. Palvelut, vastaanottimet ja FileProvider eivät näy muille sovelluksille.
5. **Verkko.** Liikenne kulkee https-yhteydellä GitHubiin. Aluetiedostojen eheys nojaa https-yhteyteen ja GitHubiin, koska tiivistettä ei ole. Debug-käännös sallii selkokielisen liikenteen osoitteeseen localhost. Muuta verkkoliikennettä ei havaittu.
6. **Rootattu puhelin tai haittaohjelma pääkäyttäjän oikeuksin.** Se voi lukea salaamattoman tietokannan. Sovelluksen sisäinen keino ei suojaa tältä ilman salausta.
7. **Viety visualisointi.** Viety tiedosto on jaetussa Lataukset-kansiossa muiden sovellusten luettavissa, ja lähetyksen jälkeen se on julkisena sujuvuuskartta-repossa. Tiedosto paljastaa, millä segmenteillä lähettäjä on kulkenut ja minä kuukautena, viikonpäivänä ja tuntina. Suojana ovat käyttäjän aluevalinta, viennin avaushetken alueen jättäminen oletuksena pois ja se, että päivämäärää ja vuotta ei viedä.

## Penetraatiotestauksen suunnitelma

Suunnitelma kattaa hyökkäyspolut 4, muut sovellukset, ja 2, fyysinen pääsy. Laitetta vaativat kohdat ajetaan vain käyttäjän luvalla.

### Muut sovellukset samassa puhelimessa

- Asennuspaketin staattinen analyysi esimerkiksi työkalulla MobSF tai jadx. Selvitetään ulospäin näkyvät komponentit, pääaktiviteetin intent-suodattimet ja syvälinkit.
- Androidin debug-sillalla eli adb:llä lähetetään pääaktiviteettiin intentejä, joissa on odottamattomia parametreja. Tarkistetaan, käynnistyykö keruu tai muuttuuko asetus.
- Tarkistetaan, voiko FileProvider-URI:n saada ilman sovelluksen antamaa lupaa.

### Fyysinen pääsy

- Tuotantotagin asennuspaketti. Tarkistetaan, että WebView-debuggaus on pois päältä eli sovellus ei näy chrome://inspect-sivulla.
- adb backup ja run-as tuotantoversiolla. Kumpikaan ei saa antaa tietokantaa.
- Tarkistetaan, mitä lukitusnäytöllä ja ilmoituksissa näkyy, esimerkiksi sijainti tai tallennuksen tila.

### Tulos

Jokaisesta kohdasta kirjataan, toteutuiko polku, mitä sen kautta sai ja millä toimilla. Staattinen analyysi onnistuu ilman puhelinta. Muut kohdat tarvitsevat laitteen.

## Sertifiointi ja sääntely, jos sovellus olisi osa liiketoimintaa

Sovellus on yksityiskäytössä. **Päätös 7.12.2026.** Sovellusta käsitellään tietoturvan, suojaamisen ja juridiikan kannalta digitaalisena kojelautakamerana. Tämä osio kuvaa, mitä auditointidokumentteihin kirjattaisiin, jos sovellus olisi osa ISO 27001 -sertifioitua tai kyberturvallisuuslain alaista toimintaa.

Lähtötiedot:
- Sertifioida voi vain ISO 27001:n mukaan.
- ISO 27002 on ohje, joka selittää ISO 27001:n liitteen A hallintakeinot.
- NIS2 ei ole sertifikaatti. Se on EU:n toinen verkko- ja tietoturvadirektiivi, jonka Suomi on pannut täytäntöön kyberturvallisuuslailla 124/2025. Laki tuli voimaan 8.4.2025.

### ISO 27001

**Soveltamisala.** Hallintajärjestelmään kuuluvat sovelluksen lähdekoodi GitHubissa ja kehityskoneella, julkaisutyönkulku GitHub Actionsissa, julkaisut GitHub Releasesissa, puhelimet, joihin sovellus asennetaan, sekä niillä kerättävä liikkumisdata.

**Riskiarvio ja käsittelysuunnitelma.** Riskit ovat tämän tiedoston hyökkäyspolut ja koventamiskohdat. Käsittelyt:

| Riski | Käsittely | Peruste |
|---|---|---|
| Julkaisuketjun kaappaus, polku 1 | Pienennetty | Kaksivaiheinen tunnistautuminen GitHubiin ja Actions-viittausten kiinnitys commit-tiivisteisiin. Itsepäivitys asentaa ilman käyttäjän toimia, joten seuraus koskisi kaikkia asennuksia. Toteutettu 7.12.2026: kaksivaiheinen tunnistautuminen, rulesetit, kiinnitetyt Actionit ja allekirjoitettu alkuperätodistus. |
| Fyysinen pääsy ja WebView-debuggaus, polku 2 | Hyväksytään testiversioissa | Debuggaus tarvitaan puhelimen tutkimiseen, ja se on päällä vain testitageissa. Polku vaatii puhelimen hallussapidon. |
| Tietokantadumpit jaetussa tallennustilassa, polku 3 | Pienennetään | Dumpit poistetaan jaetusta tallennustilasta tutkimuksen jälkeen. Kopiot säilytetään salatulla kehityskoneella, katso 7.10. |
| Saapuvat intentit ja syvälinkit, polku 4 | Hyväksytään | Tarkistettu koodista 7.12.2026. Pääaktiviteetilla on vain MAIN- ja LAUNCHER-suodatin, `AndroidManifest.xml:21–24`, eikä syvälinkkejä. MainActivity.java ei lue saapuvaa intenttiä, eikä sovelluksessa ole @capacitor/app-liitännäistä eikä appUrlOpen-kuuntelijaa. Oletus: Capacitorin BridgeActivity ei käsittele eksplisiittisen intentin dataa ilman tätä liitännäistä. Penetraatiotestaus todentaa sen laitteella. |
| Salaamaton tietokanta rootatussa puhelimessa, polku 6 | Hyväksytään | Data on lyhytikäistä, ja Android eristää sovelluksen kansion. |
| Ylikuumeneminen ja levyn täyttyminen, kohdat 1 ja 2 | Ratkaistu | Päätös 7.12.2026. Akku- ja lämpödata näkyy Tietovirta- ja Viimeiset-näkymissä, ja säilytysaikoja voi säätää. |
| Pinon purku ilman mapping-tiedostoa, kohta 9 | Pienennetty | mapping.txt liitetään julkaisuun, commit 88eb5a3, todennettu testitagilla v0.0.1-testi.37. |

**Soveltuvuuslausunto eli Statement of Applicability.** Sovellukseen liittyvät liitteen A hallintakeinot. Otsikot on tarkistettu toissijaisista lähteistä, ei standardin tekstistä.

| Hallintakeino | Käytössä | Toteutus ja peruste |
|---|---|---|
| 5.12 Tiedon luokittelu | Osittain | Raakadata on liikkumisdataa: sijainti, Bluetooth, ääni ja video. Luokittelutunnistetta ei ole repossa, tarkistettu 7.12.2026. |
| 5.15 Pääsynhallinta | Kyllä | GitHub-repolla ei ole muita kirjoittajia kuin omistaja, tarkistettu 7.12.2026. Lähdekoodin toinen kopio on vain omistajan kehityskoneella. |
| 5.17 Todennustiedot | Kyllä | GitHub-tilillä kaksivaiheinen tunnistautuminen todennussovelluksella, joka on useammassa laitteessa, päätös 7.12.2026. Yhden laitteen menetys ei siis estä tilin käyttöä. Kehityskoneen gh-työkalun tunnus on macOS:n avainnipussa salatulla levyllä. |
| 5.19 Toimittajasuhteiden tietoturva | Kyllä | GitHub on lähdekoodin, julkaisutyönkulun ja julkaisujen toimittaja. Google toimittaa kirjastot play-services-location ja MediaPipe tasks-audio, `android/app/build.gradle:105` ja `:109`. Karttadata on OpenStreetMapista. |
| 5.21 Tieto- ja viestintäteknisen toimitusketjun tietoturva | Kyllä | npm-paketit lukitustiedostosta `npm ci`, Gradle-riippuvuudet kiinteinä versioina, natiivikehityspaketti kiinnitetty. Actions-viittaukset kiinnitetty commit-tiivisteisiin ja Dependabot päivittää ne, commit 88eb5a3. Julkaisuun liitetään ohjelmistoluettelo. |
| 5.23 Pilvipalvelujen tietoturva | Kyllä | GitHub ja GitHub Actions. Raakadata ei kulje pilvipalveluihin. |
| 5.34 Yksityisyys ja henkilötietojen suoja | Kyllä | Sijainti, Bluetooth, ääni ja video jäävät puhelimeen. Raakadataa ei viedä GitHubiin. |
| 8.1 Käyttäjien päätelaitteet | Kyllä | **Päätös 7.12.2026.** debuggaus on päällä vain tutkiessa. Näytönlukitus PIN-koodilla, kehittäjäasetukset ja USB-debuggaus päällä vain tutkimuksen ajan, Play Protect päällä. Kehityskoneella levynsalaus päällä, tarkistettu 7.12.2026. |
| 8.8 Teknisten haavoittuvuuksien hallinta | Kyllä | **Päätös 7.12.2026.** Dependabot ja CodeQL otetaan käyttöön, ja löydökset katselmoidaan julkaisun yhteydessä. Dependabotin hälytykset ja tietoturvapäivitykset sekä CodeQL:n oletusasetus kielille actions, javascript-typescript ja java-kotlin kytketty 7.12.2026. Swift jätettiin pois, koska iOS nostetaan tasolle vasta Androidin jälkeen. |
| 8.10 Tiedon poistaminen | Osittain | Raakadatan säilytys oletuksena 30 päivää, README.md osio Mitä tallennetaan. Videon säilytys oletuksena 72 tuntia ja enintään 730 tuntia, `Kojelautakamera.java:29–31`. Kehityskoneella olevat kopiot säilytetään toistaiseksi, katso 7.10. |
| 8.13 Varmuuskopiointi | Ei sovelleta | Data on lyhytikäistä. allowBackup on false, `AndroidManifest.xml:5`. Lähdekoodi on kahdessa paikassa, GitHubissa ja kehityskoneella. |
| 8.24 Kryptografian käyttö | Osittain | Asennuspaketin SHA-256-tarkistus itsepäivityksessä. Testiversiot allekirjoitetaan julkisella debug-avaimella, päätös 4.12.2026. Julkaisuavainta ei ole: repossa ei ole yhtään Actions-salaisuutta, tarkistettu 7.12.2026. Tuotantotagi keskeytyy ilman avainta, `release.yml:84–87`. **Päätös 7.12.2026.** iOS nostetaan samalle tasolle, kun Android on saavuttanut tason 2. Päätös 7.12.2026: tuotantoversion julkaisuavain on GitHub Actionsin salaisuus, varmuuskopio on salasanahallinnassa, ja jatkuva integraatio allekirjoittaa tuotantotagin. Toteutus: avain luodaan keytoolilla vasta ennen ensimmäistä tuotantotagia ja tallennetaan base64-muotoisena salaisuuteen ANDROID_KEYSTORE_BASE64 salasanoineen. Työnkulku käyttää salaisuutta jo, `release.yml:76–94`. |
| 8.25 Turvallinen kehityksen elinkaari | Kyllä | Käyttötapaukset ennen koodia, katselmointi ja tarkistukset ennen pushia. |
| 8.29 Tietoturvatestaus kehityksessä ja hyväksynnässä | Suunniteltu | Penetraatiotestauksen suunnitelma tässä tiedostossa. |
| 8.32 Muutostenhallinta | Kyllä | Julkaisut vain jatkuvan integraation kautta tageista. Rulesetit 7.12.2026: raakadata-haara, jossa poisto ja force-push estetty, sekä julkaisutagit v*, joissa poisto, siirto ja force-push estetty. Repon ylläpitäjä voi ohittaa, jotta poikkeamaohjeen tagin poisto onnistuu. Päätös issuessa https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/47, vaihtoehto 1. |

**Muut liitteen A hallintakeinot.** Käyty läpi kaikki 93 kohtaa 7.12.2026. Otsikot ovat ilman standardin tekstiä, joten epävarmat on merkitty sanalla Oletus.

Ei sovellu yhden hengen yksityiskäyttöön, koska organisaatiota, henkilöstöä, toimitiloja ja sopimuskumppaneita ei ole:
- 5.3 tehtävien eriyttäminen Oletus, 5.4 johdon vastuut, 5.5 yhteydenpito viranomaisiin, 5.6 yhteydenpito eturyhmiin, 5.10 hyväksyttävä käyttö, 5.11 omaisuuden palautus, 5.33 tallenteiden suojaus ja 5.35 riippumaton katselmointi
- luku 6 kokonaan eli henkilöstöturvallisuus 6.1–6.8
- 7.1–7.8 ja 7.11–7.13 eli fyysinen turvallisuus ja toimitilat
- 8.14 redundanssi, koska data on lyhytikäistä, 8.17 kellojen synkronointi Oletus, 8.18 etuoikeutetut apuohjelmat Oletus, 8.22 verkkojen eriyttäminen, 8.23 verkkosuodatus ja 8.30 ulkoistettu kehitys

Johdettu koodista ja dokumenteista:

| Hallintakeino | Käytössä | Toteutus ja peruste |
|---|---|---|
| 5.1 Tietoturvapolitiikat | Kyllä | Tämä tiedosto, katselmointiväli 90 päivää frontmatterissa. |
| 5.2 Roolit ja vastuut | Kyllä | Kaikki roolit omistajalla. |
| 5.7 Uhkatiedustelu | Osittain | Uhka-analyysi on hyökkäyspolkujen osio. Ulkoista seurantaa ei ole. |
| 5.8 Tietoturva projektinhallinnassa | Kyllä | Käyttötapaukset ennen koodia, puutteet issueihin 45 ja 46. |
| 5.9 Omaisuuden luettelo | Kyllä | Suojattavat kohteet toimitusketjun osiossa. |
| 5.14 Tiedonsiirto | Kyllä | Raakadata ei lähde puhelimesta. Ulospäin kulkevat versiotarkistus GitHubin rajapintaan, `Paivitys.java:50`, aluetiedostojen lataus, joka kertoo GitHubille valitun alueen, ja käyttäjän itse lähettämä visualisoinnin vienti, `app/vienti.ts`, joka julkaistaan avoimesti sujuvuuskartta-repossa. |
| 5.16 Identiteetinhallinta | Kyllä | Yksi GitHub-tili kirjoittajana. Sovelluksessa ei ole käyttäjätilejä. |
| 5.18 Pääsyoikeudet | Kyllä | Julkaisutyönkulun oletusoikeus contents read, `release.yml:25–26`. Kirjoitusoikeus vain julkaisutyölle, `:222–223`. |
| 5.20 Toimittajasopimusten tietoturva | Ei sovelleta | Toimittajien vakioehdot, ei neuvoteltuja sopimuksia. |
| 5.22 Toimittajapalvelujen seuranta | Ei käytössä | GitHubin häiriö estää päivitykset ja aluelataukset, mutta ei keruuta eikä kameraa. |
| 5.27 Poikkeamista oppiminen | Kyllä | Opit kirjataan, ja ne käydään läpi katselmoinnissa. |
| 5.29 ja 5.30 Jatkuvuus häiriötilanteessa | Ei sovelleta | Ei palvelua eikä saatavuusvaatimusta. Lähdekoodi GitHubissa ja kehityskoneella. |
| 5.31 Lakisääteiset vaatimukset | Kyllä | Tietosuojan ja kyberturvallisuuslain arvio tässä tiedostossa. |
| 5.32 Immateriaalioikeudet | Kyllä | Lähdekoodi AGPL-3.0-lisenssillä, LICENSE. Karttadata OpenStreetMap. |
| 5.36 Politiikkojen noudattaminen | Kyllä | Katselmointi 90 päivän välein ja tarkistukset ennen pushia. |
| 5.37 Dokumentoidut toimintatavat | Kyllä | julkaisu.md, README.md ja kayttotapaukset.md. |
| 8.2 Etuoikeutetut oikeudet | Kyllä | Ylläpitäjä vain omistaja. |
| 8.3 Tiedon käytön rajoitus | Kyllä | Vain pääaktiviteetti exported, allowBackup false, FileProvider ei exported, `AndroidManifest.xml:5`, `:19` ja `:79`. |
| 8.4 Pääsy lähdekoodiin | Kyllä | Julkinen koodi, kirjoittaja vain omistaja. |
| 8.5 Turvallinen todennus | Kyllä | GitHubissa kaksivaiheinen tunnistautuminen. Sovelluksessa ei ole todennusta, koska data on paikallista. |
| 8.6 Kapasiteetinhallinta | Osittain | Säilytysajat ovat säädettävissä. Vapaan tilan tarkistusta ei löydy koodista, haettu commitista ec77d66. **Päätös 7.12.2026.** vapaan tilan tarkistus kirjataan issueksi. Tarkistus ja ilmoitus ovat issuessa https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/48. |
| 8.9 Konfiguraationhallinta | Kyllä | Asetukset versionhallinnassa, WebView-debuggaus tagin nimestä, `capacitor.config.ts:9`. |
| 8.11 Tiedon maskaus | Ei käytössä | Data pysyy puhelimessa. Bluetooth-tunnisteita ei tiivistetä, katso tietosuojan vaikutustenarvion kohta 4. |
| 8.12 Tietovuodon esto Oletus | Kyllä | Raakadatan vientipolkua ei löytynyt koodista. Visualisoinnin vienti ottaa mukaan vain käyttäjän valitsemat alueet, jättää viennin avaushetken alueen oletuksena pois eikä vie päivämäärää, vuotta eikä raakadataa. |
| 8.19 Ohjelmien asennus | Kyllä | Vain julkaisutyönkulun asennuspaketti. Itsepäivitys tarkistaa SHA-256-tiivisteen ja hylkää pienemmän versiokoodin, `Paivitys.java:303`. |
| 8.20 ja 8.21 Verkkojen ja verkkopalvelujen turvallisuus | Kyllä | Kaikki osoitteet https. Julkaisuversion manifesti ei salli selkokielistä liikennettä, ja debug-käännös sallii sen vain osoitteeseen localhost. |
| 8.26 Sovellusten tietoturvavaatimukset | Kyllä | Luvat vastaavat kerättävää dataa, `AndroidManifest.xml:88–111`. |
| 8.27 Turvallinen arkkitehtuuri | Kyllä | Data vain puhelimessa, komponentit sisäisiä. |
| 8.28 Turvallinen koodaus | Kyllä | Katselmointi ja testit. Staattinen analyysi CodeQL:llä kytketty 7.12.2026. Rajaamaton kysely on koventamisen kohta 4. |
| 8.31 Ympäristöjen eriyttäminen | Osittain | Testitagit ja tuotantotagi eroavat debuggauksen ja allekirjoituksen osalta, `release.yml:75` ja `:84–87`. Kehitys ja käyttö samassa puhelimessa. |
| 8.33 Testitiedot | Kyllä | Ei keinotekoisia GPS-jälkiä. Todellinen data pysyy julkisen repon ulkopuolella. |
| 5.24–5.26 Poikkeamien käsittely | Kyllä | **Päätös 7.12.2026.** lyhyt ohje. Ohje on sovellusrepon julkaisu.md:ssä osiossa Poikkeaman käsittely, raakadata-haaran commit 8a86859. |
| 5.28 Todisteiden kerääminen | Ei käytössä | Todisteita ei kerätä, käyttäjän valinta 7.12.2026. |
| 7.9 Laitteet toimitilojen ulkopuolella | Kyllä | Puhelin kulkee mukana. Suojaus kohdan 8.1 mukaan. |
| 7.10 Tallennusvälineet | Kyllä | **Päätös 7.12.2026.** todellisia GPS-jälkiä ja tietokantadumppeja säilytetään toistotesteihin toistaiseksi salatulla kehityskoneella, ei GitHubissa. |
| 7.14 Laitteiden turvallinen hävitys | Kyllä | Kehityskoneen levy on salattu. Puhelin palautetaan tehdasasetuksiin Oletus. |
| 8.7 Haittaohjelmilta suojautuminen | Kyllä | Play Protect päällä, käyttäjän valinta 7.12.2026. Sovellus asentaa vain oman asennuspakettinsa, `Paivitys.java:50`. |
| 8.15 ja 8.16 Lokit ja valvonta | Kyllä | **Päätös 7.12.2026.** GitHub ilmoittaa puhelimeen Actions-ajoista, julkaisuista ja turvahälytyksistä, ja turvaloki tarkistetaan 90 päivän katselmoinnissa. |
| 8.34 Suojaus auditointitestauksessa Oletus | Kyllä | Laitetta vaativat testit vain käyttäjän luvalla. |

Kaikki käyttäjän vastausta vaatineet kohdat on kysytty 7.12.2026.

**Näyttö.** Auditoija pyytäisi todisteita siitä, että kuvattu toiminta tapahtuu. Näyttönä toimisivat:
- jatkuvan integraation ajojen lokit ja julkaisujen tagit
- tarkistusten tulokset ennen pushia
- katselmoinnit, kuten tämä tiedosto
- penetraatiotestauksen raportti
- säilytysaikojen toteutuminen puhelimen tietokannasta

### Kyberturvallisuuslaki eli NIS2

**Soveltuuko laki.** Laki koskee toimijaa, joka harjoittaa lain liitteessä I tai II tarkoitettua toimintaa ja on vähintään keskisuuri yritys. Lisäksi laki koskee eräitä toimijoita koosta riippumatta, 3 §. Yksityiskäytössä oleva kojelautakamera ei kuulu lain piiriin. Laki tulisi sovellettavaksi vain, jos sovellusta käyttäisi liitteiden toimialalla toimiva keskisuuri tai suurempi yritys.

**Lain alaisena tarvittaisiin.**

1. **Riskienhallinnan toimintamalli, 7 § ja 8 §.** Siinä tunnistetaan riskit kaikki vaaratekijät huomioiden ja kuvataan tavoitteet, menettelyt, vastuut ja hallintatoimenpiteet. Sisältö vastaa edellä olevaa riskiarviota.
2. **Hallintatoimenpiteet, 9 §.** Toimintamallissa on käsiteltävä ainakin 12 osa-aluetta. Sovelluksen kannalta olennaisia ovat:
   - kehittämisen ja ylläpidon turvallisuus sekä haavoittuvuuksien käsittely, kohta 3
   - toimitusketju eli GitHub ja riippuvuudet, kohta 4
   - pääsynhallinta, kohta 7
   - salaus eli allekirjoitusavaimet, kohta 8
   - poikkeamien havainnointi, kohta 9
   - varmuuskopiointi ja jatkuvuus, kohta 10
3. **Johdon hyväksyntä, 10 §.** Johto hyväksyy toimintamallin ja valvoo sen toteuttamista. Johdolla on oltava riittävä perehtyneisyys kyberturvallisuuden riskienhallintaan.
4. **Poikkeamien ilmoitusmenettely, 11–13 §.** Valvovalle viranomaiselle tehdään merkittävästä poikkeamasta ensi-ilmoitus 24 tunnin ja jatkoilmoitus 72 tunnin kuluessa havaitsemisesta. Loppuraportti annetaan kuukauden kuluessa jatkoilmoituksesta. Pitkäkestoisesta poikkeamasta annetaan väliraportti viimeistään kuukauden kuluttua jatkoilmoituksesta.
5. **Ilmoittaminen palvelujen vastaanottajille, 14 §.** Merkittävästä poikkeamasta ja kyberuhkasta ilmoitetaan viipymättä niille, joihin se vaikuttaa.
6. **Ilmoittautuminen toimijaluetteloon, 41 §.** Valvovalle viranomaiselle ilmoitetaan nimi, yhteystiedot, IP-osoitealueet, toimiala liitteen I tai II mukaan, onko toimija keskeinen, jäsenvaltiot, joissa palveluja tarjotaan, ja osallistuminen vapaaehtoiseen tietojen jakamiseen 23 §:n mukaan. Muutoksista ilmoitetaan kahden viikon kuluessa.

**Seuraamusmaksut, 38 §.** Keskeiselle toimijalle enintään 10 000 000 euroa tai 2 prosenttia maailmanlaajuisesta liikevaihdosta, muulle toimijalle enintään 7 000 000 euroa tai 1,4 prosenttia, sen mukaan kumpi on suurempi. Pykälät 38 ja 41 luettu Finlexistä 7.12.2026.

### Tietosuojan vaikutustenarviointi eli DPIA

Lähtökohta on, että tietosuoja-asetuksen kotitalouspoikkeus pätee, 2 artiklan 2 kohdan c alakohta. Silloin asetusta ei sovelleta, eikä vaikutustenarviointia tarvita. Kojelautakamerassa poikkeuksen pätevyys on kuitenkin juuri se kohta, jonka vaikutustenarviointi kyseenalaistaisi. EU-tuomioistuin linjasi Ryneš-tuomiossa C-212/13, että julkista tilaa edes osittain kuvaava kamera ei ole pelkästään henkilökohtaista toimintaa. Wilson Sonsinin tulkinnan mukaan vain sisäänpäin kuvaava kojelautakamera voi kuulua poikkeukseen. Se on asianajotoimiston näkemys, ei tuomioistuimen ratkaisu.

Vapaaehtoinen vaikutustenarviointi sanoisi Oletus suunnilleen näin:

1. **Poikkeuksen arvio datalajeittain.**
   - Oma sijainti, satelliittipaikannuksen mittaukset ja sensorit koskevat vain käyttäjää. Poikkeus pätee.
   - Kojelautakameran video kuvaa julkista tietä, muita ihmisiä ja rekisterikilpiä. Ryneš-linjan mukaan poikkeus ei todennäköisesti päde.
   - Bluetooth-skannaus tallentaa ohikulkijoiden laitteiden tunnisteita, jotka voivat olla henkilötietoja. Poikkeus on epävarma.
   - Mikrofoni tallentaa matkustajien ja ulkona sivullisten puhetta. Omassa autossa omien matkustajien kanssa poikkeus voi päteä, ulkona epävarmemmin.
2. **Johtopäätös.** Poikkeus kattaa sovelluksen oman liikkumisdatan, mutta ei välttämättä videota, Bluetooth-tunnisteita eikä ulkona tallennettua ääntä.
3. **Riskiä pienentävät tekijät, jotka sovelluksessa jo on.** Data jää puhelimeen. Säilytys on lyhyt, video oletuksena 72 tuntia. Varmuuskopiointi on pois päältä, eikä dataa jaeta.
4. **Suojaus.** **Päätös 7.12.2026.** Bluetooth-tunnisteita ei tiivistetä. Henkilötieto suojataan pitämällä se puhelimessa ja tuhoamalla se säilytysajan kierrolla. **Peruste.** Kryptografinen tiiviste ei muuta Bluetooth-tunnisteen juridista asemaa. Sovelluksessa on paljon muutakin henkilötietoa, ja kaikki se pitää suojata niin, että se pysyy yksityisenä kojelautakamerassa ja tuhotaan tehokkaalla kierrolla.

Jos sovellus otetaan liiketoiminnan käyttöön, kotitalouspoikkeus ei päde lainkaan, ja vaikutustenarviointi vaadittaisiin Oletus todennäköisesti koko keruusta.

**Euroopan tietosuojaneuvoston videolaiteohje 3/2019.** Luettu 7.12.2026 ohjeen versiosta 2.1, jonka muutoshistoria mainitsee 26.2.2020 tehdyn virheenkorjauksen.

- **Osio 2.3, kohta 11.** Luonnollisen henkilön puhtaasti henkilökohtainen tai kotitalouteen liittyvä käsittely on tietosuoja-asetuksen ulkopuolella, 2 artiklan 2 kohdan c alakohta ja johdantokappale 18.
- **Kohta 12.** Kotitalouspoikkeus tulkitaan videovalvonnassa suppeasti. Ohje viittaa Ryneš-tuomion kohtaan 33. Jatkuvasti tallentava järjestelmä, joka kattaa edes osittain julkisen tilan ja on siten suunnattu ulospäin yksityisestä piiristä, ei ole puhtaasti henkilökohtaista toimintaa. Ohje viittaa myös Lindqvist-tuomioon C-101/01. Julkaisu internetissä rajattomalle joukolle ei ole kotitalouden piirissä.
- **Kohta 13.** Kodin sisällä käytettävä laite voi kuulua poikkeukseen. Arvioon vaikuttavat henkilökohtainen suhde kuvattavaan, valvonnan laajuus tai toistuvuus, joka viittaa ammattimaisuuteen, sekä haitallinen vaikutus kuvattaviin. Yksikään tekijä ei yksin ratkaise, vaan tarvitaan kokonaisarvio.
- **Kohdan 13 esimerkit.**
  - Turisti kuvaa lomaansa ja näyttää videot ystäville ja perheelle. Poikkeus pätee.
  - Maastopyöräilijä kuvaa laskunsa syrjäisellä alueella omaan käyttöönsä. Poikkeus pätee, vaikka henkilötietoja käsitellään jossain määrin.
  - Aidatun oman puutarhan valvonta pätee vain, jos kuva ei ulotu edes osittain julkiseen tilaan tai naapurin tontille.

Kojelautakameraa ohje käsittelee kahdessa muussa kohdassa:
- **Kohdan 9 esimerkki.** Auton pysäköintiavustimen kamera on asetuksen ulkopuolella vain, jos se ei kerää luonnolliseen henkilöön liittyvää tietoa, kuten rekisterikilpiä tai ohikulkijoita tunnistavaa tietoa.
- **Kohdan 34 esimerkki.** Kun kojelautakamera asennetaan esimerkiksi todisteiden keräämiseksi onnettomuuden varalta, on varmistettava, ettei se tallenna jatkuvasti liikennettä ja tien lähellä olevia ihmisiä. Muuten kiinnostus videotallenteisiin teoreettisen onnettomuuden varalta ei oikeuta vakavaa puuttumista rekisteröityjen oikeuksiin. Esimerkki on oikeutetun edun arvioinnin osiossa, eli tilanteessa, jossa asetusta sovelletaan.

**Mitä tämä tarkoittaa sovellukselle.** Kojelautakamera tallentaa jatkuvasti 1080p-videota julkiselta tieltä. Ohjeen kohdan 12 ja Ryneš-tuomion mukaan tämä ei ole puhtaasti henkilökohtaista toimintaa, joten kotitalouspoikkeus ei kata videota. Kohdan 34 esimerkki kuvaa juuri jatkuvan tallennuksen ongelmaksi. Ohjeen esimerkit kattavat poikkeuksen piiriin oman käytön tallenteet, joita ei julkaista, mutta niissä ei ole jatkuvaa tallennusta julkisessa tilassa. Bluetoothia ja ääntä ohje ei käsittele, koska se koskee videolaitteita.

Lähteet: kyberturvallisuuslaki 124/2025 Finlexissä https://www.finlex.fi/fi/lainsaadanto/2025/124, Traficomin poikkeamailmoitusohje https://kyberturvallisuuskeskus.fi/sites/default/files/media/file/NISLO_060625_FI.pdf, liitteen A otsikot https://www.isms.online/iso-27001/annex-a ja https://advisera.com/iso27001/annex-a-controls/, Ryneš C-212/13 https://fra.europa.eu/fi/caselaw-reference/cjeu-c-21213-judgment, Wilson Sonsini https://www.wsgr.com/PDFSearch/dashboard-cameras.pdf, Euroopan tietosuojaneuvoston ohje 3/2019 https://www.edpb.europa.eu/sites/default/files/files/file1/edpb_guidelines_201903_video_devices_en_0.pdf.

## Toimitusketju ja DevSecOps

**Päätös 7.12.2026.** Toimitusketjun turvallisuudessa tavoitellaan SLSA-viitekehyksen eli Supply-chain Levels for Software Artifactsin Build-raidan tasoa 2.

**Tasot SLSA 1.0:n mukaan.**
- **Taso 1.** Alkuperätodistus on olemassa ja käännös on johdonmukainen. Todistus voi olla allekirjoittamaton.
- **Taso 2.** Käännös ajetaan isännöidyllä alustalla, ja käännösalusta allekirjoittaa alkuperätodistuksen.
- **Taso 3.** Eristetty ja muutoksilta suojattu käännös. Ei tavoitella.

**Tila 7.12.2026.** Tasot 1 ja 2 on toteutettu raakadata-haaran julkaisutyönkulkuun:
- **Taso 1, commit fa9a776.** Julkaisutyönkulku tuottaa tagista alkuperätodistuksen asennuspaketille ja Android App Bundle -paketille ja liittää sen julkaisuun tiedostona `sujuvuusvilkku-<versio>.intoto.jsonl`. Ohje on julkaisu.md:ssä.
- **Taso 2, sama commit.** Todistuksen allekirjoittaa GitHubin käännösalusta actions/attest-build-provenance-actionilla, ja sen voi tarkistaa komennolla `gh attestation verify`. Käännös ajetaan GitHub Actionsissa eli isännöidyllä alustalla.
- **Kovennukset, commit 88eb5a3.** Actionit kiinnitetty commit-tiivisteisiin, Dependabot päivittää ne, checkout ei jätä git-tunnusta levylle, ja julkaisuun liitetään ohjelmistoluettelo ja mapping.txt. Ohjelmistoluettelo oli testi.37:ssä SPDX-muotoinen, ja commitista 986a991 alkaen luettelot ovat CycloneDX-muotoisia, katso Ohjelmistoluettelon korjaus. Rulesetit, Dependabotin hälytykset ja CodeQL on kytketty GitHubiin.

**Todennus 7.12.2026, testi.37.** `gh attestation verify --repo jaakkokorhonen/sujuvuusvilkku` hyväksyi asennuspaketin ja App Bundle -paketin, myös julkaisun todistustiedostolla. Todistuksen työnkulku on release.yml ja ref refs/tags/v0.0.1-testi.37. Tasot 1 ja 2 täyttyvät. mapping.txt on julkaisussa.

**Ohjelmistoluettelon korjaus.** testi.37:n luettelo ei kattanut sovelluksen Gradle-riippuvuuksia, ja siinä oli repon työkalujen cargo- ja Go-paketit. Korjattu commitissa 986a991: julkaisuun tulee kaksi CycloneDX-luetteloa. Android-luettelo tehdään CycloneDX:n Gradle-liitännäisellä julkaisuversion ajonaikaisista riippuvuuksista, ja web-luettelo komennolla `npm sbom --omit dev`. Paikallisesti Android-luettelossa oli 115 komponenttia, mukana play-services-location, MediaPipe tasks-audio, AndroidX ja sqlcipher-android. Lähdekoodista käännetty x264 ei ole luettelossa. Todennetaan seuraavasta testitagista.

**Jäljellä.** Environment-suojaus julkaisuavaimen salaisuuksille tehdään, kun avain lisätään. **Päätös 7.12.2026.** iOS nostetaan samalle tasolle Androidin jälkeen.

**Suojattavat kohteet.**
1. Lähdekoodi raakadata-haarassa ja julkaisutagit
2. Julkaisutyönkulku `release.yml` ja sen Actionit
3. Julkaisutyönkulun salaisuudet: Android-julkaisuavain käyttöönoton jälkeen sekä Applen allekirjoitusvarmenne ja App Store Connect -avain
4. Riippuvuudet: npm-paketit, Gradle-kirjastot, natiivikehityspaketti ja x264
5. Julkaisun tuotokset: asennuspaketti, versio.json ja aluetiedostot GitHub Releasesissa
6. Itsepäivitys, joka asentaa tuotoksen ilman käyttäjän toimia

**Hyökkäyspolut.**
1. GitHub-tilin kaappaus. Kaksivaiheinen tunnistautuminen on päällä todennussovelluksella, päätös 7.12.2026. Repolla ei ole muita kirjoittajia kuin omistaja, tarkistettu 7.12.2026.
2. Suojaamaton haara. Suljettu 7.12.2026 rulesetillä raakadata-haaralle ja julkaisutageille.
3. Siirtyvä Action-tagi, kuten `actions/checkout@v4`. Haitallinen koodi ajettaisiin julkaisutyönkulussa salaisuuksien kanssa. Suljettu commitissa 88eb5a3: Actionit kiinnitetty commit-tiivisteisiin.
4. Haitallinen npm-paketti. Lukitustiedosto estää uuden version mukaantulon, mutta asennusskriptit ajetaan käännöksessä.
5. Tunnettu haavoittuvuus jää huomaamatta. Suljettu 7.12.2026: Dependabot ja CodeQL kytketty.
6. Tuotoksen vaihtaminen Releasesissa. Tiiviste on samassa julkaisussa kuin asennuspaketti. Pienennetty commitissa fa9a776: allekirjoitettu alkuperätodistus paljastaa vaihdon, kun asennuspaketti tarkistetaan komennolla `gh attestation verify`. Itsepäivityksen todistustarkistus on issuessa https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/49.
7. Salaisuuden vuoto jatkuvan integraation lokiin tai artefaktiin. Salaisuuksien skannaus ja push-esto ovat päällä, mutta ne suojaavat repoa, eivät lokeja. Checkout ei enää jätä git-tunnusta levylle, commit 88eb5a3.

**Toteutus issueina.**
- Taso 1: https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/45, todennettu testi.37:llä, suljettu
- Taso 2 ja toimitusketjun kovennukset: https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/46, taso 2 todennettu testi.37:llä, ohjelmistoluettelo korjattu commitissa 986a991, todennetaan seuraavasta testitagista
- Haara- ja tagisuojaus: https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/47, suljettu

Kovennukset eivät ole SLSA:n Build-raidan vaatimuksia, mutta ne sulkevat hyökkäyspolut 1–7.

Lähde: https://slsa.dev/spec/v1.0/levels ja https://slsa.dev/spec/v1.0/requirements.
