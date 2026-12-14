---
title: "Julkaisu GitHubista"
tags:
  - general
category: sujuvuusvilkku
type: guide
status: draft
version: "1.1"
review_owner: jaakkokorhonen
review_interval_days: 90
last_reviewed: "2026-12-07"
next_review: "2027-03-07"
changelog:
  - date: "2026-12-13"
    change: "Releasen jälkeen generoi-dot ja mallit kansioon docs/mallit"
  - date: "2026-12-09"
    change: "UTC-kellonajoille lisätty Suomen aika"
  - date: "2026-12-08"
    change: "Epistemic review A1 ja A2: allekirjoituksen pois jättäminen Ehdotukseksi, ehdotus 15 ja vastaus sanatarkasti"
  - date: "2026-12-07"
    change: Frontmatter lisätty
classification: public
---

# Julkaisu GitHubista

Suunnitelma sille, miten Sujuvuusvilkku käännetään ja julkaistaan GitHub-reposta https://github.com/jaakkokorhonen/sujuvuusvilkku. Käyttäjän päättämät valinnat on merkitty päätöksiksi, ja muut kohdat ovat katselmoitavia ehdotuksia.

Aluetiedostojen rakennus ja julkaisu vaihe vaiheelta on ohjeessa [docs/aluetiedostojen-julkaisu.md](docs/aluetiedostojen-julkaisu.md).

Työnkulut on kirjoitettu: [.github/workflows/ci.yml](.github/workflows/ci.yml) ja [.github/workflows/release.yml](.github/workflows/release.yml). Molempia on ajettu GitHubissa, ja testiversiot v0.0.1-testi.1–37 on julkaistu niillä.

## Periaate

Julkaisu käynnistyy versiotagista. Tieverkko ja pohjakartta ovat valmiita tiedostoja omissa GitHub Releaseissaan, ja julkaisutyönkulku kääntää vain sovelluksen GitHub Actionsissa. Kehityskoneella ei tarvita Xcodea, Android Studiota eikä allekirjoitusavaimia.

## Vaiheet

### 1. Jatkuva tarkistus jokaiselle pull requestille

Työnkulku `.github/workflows/ci.yml`:

1. `npm ci`
2. `npm run typecheck`
3. `npm test`
4. `npm run build`

Tämä on kevyt ja nopea, eikä se tarvitse salaisuuksia.

### 2. Julkaisu tagista

Kun `main`-haaraan lisätään tagi muotoa `v0.1.0`, työnkulku `.github/workflows/release.yml` ajaa kaksi työtä:

| Työ | Ajoympäristö | Tuotos |
| --- | --- | --- |
| Android | ubuntu | APK ja AAB, testiversiot debug-avaimella ja muut julkaisuavaimella. `npx cap sync android` ja Gradlen `assembleRelease` ja `bundleRelease`. |
| iOS | macos | Allekirjoitettu IPA. `npx cap sync ios`, `xcodebuild archive` ja `exportArchive`. |

Pohjakartta ja tieverkko eivät ole sovelluksessa, eikä työnkulku rakenna niitä. Puhelin lataa ne postinumeroalueittain, issue 29.

**Lähde.** Jokaista sovellusversiota varten on 20 GitHub Releasea, `pohjakartat-v<versio>-<0–9>` ja `tieverkot-v<versio>-<0–9>`, joissa viimeinen numero on postinumeron ensimmäinen numero. Esimerkiksi alue 00430 on releasessa `tieverkot-v0.1.0-0`. **Päätös 8.12.2026.** Releaset jaetaan postinumeron ensimmäisen numeron mukaan. **Peruste.** Avustajan ehdotus 15 sanatarkasti 8.12.2026 klo 01.03 UTC, Suomen aikaa klo 3.03, istunnossa 5385f802: "releaset jaetaan postinumeron ensimmäisen numeron mukaan. Esimerkiksi alue 00430 on releasessa `tieverkot-v0.1.0-0`, ja sovellus päättelee releasen postinumerosta." Käyttäjän vastaus klo 01.11 UTC, Suomen aikaa klo 3.11: "Ja muut näistä ehdotuksista voi toteuttaa." Ehdotuksen tausta: kaikille 3018 postinumeroalueelle tulee yli 6000 tiedostoa, ja yhteen releaseen mahtuu 1000 liitettä. Suurin ryhmä on 9 eli 425 aluetta, laskettu 8.12.2026 sessiorepon kansiosta `lahteet/rajat/postinumerot`. Pitkällä tähtäimellä julkaisu siirtyy Google Cloud Storage -bucketiin, issue 65. Liitteen nimi on `<postinumero>-<sha256>-v<versio>.db` tai `.pmtiles`, jossa tiiviste on valmiin tiedoston SHA-256 heksana, 64 merkkiä, ja versio on sovellusversio, jonka kanssa tiedosto on yhteensopiva. **Päätös 8.12.2026.** Jokaisessa paketissa on uusi allekirjoitus, eli nimi, jossa on sisällön tiiviste ja sovellusversio. **Ehdotus**: erillistä kryptografista allekirjoitusta ei tehdä. **Peruste.** Käyttäjä: "nimi on postinumero ja hashi. Ja sitten se sovelluksen versio, minkä kanssa se on yhteensopiva." ja "jokaisessa paketissa on uusi allekirjoitus, että siinä on tämän hetken uusin tieto". GitHubin ohje ei mainitse liitenimelle pituusrajaa, [Release assets](https://docs.github.com/en/rest/releases/assets), joten tiiviste on koko pituudessaan. Versio on sovelluksen versio, joka muodostetaan tagista ilman v-kirjainta. Sovellus ei voi muodostaa nimeä itse, koska ei tiedä tiivistettä. Se hakee releasen liitelistan GitHubin julkisesta API:sta `https://api.github.com/repos/jaakkokorhonen/sujuvuusvilkku/releases/tags/<tag>`, jossa tag päätellään postinumerosta, eli vain alueen oman releasen, ja sen liiteosoitteesta 100 liitettä sivulta ja valitsee liitteen, jonka nimi alkaa `<postinumero>-` ja päättyy `-v<versio>.db` tai `.pmtiles`. Lista välimuistitetaan sovelluksen ajon ajaksi, koska kirjautumaton käyttäjä saa tehdä 60 pyyntöä tunnissa, [Rate limits for the REST API](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api). Yksi lista on enintään 1 + 5 pyyntöä 425 liitteellä. Kehityksessä ympäristömuuttuja `VITE_ALUEET_URL` korvaa releaset, ja tiedosto haetaan sieltä nimellä `<postinumero>.db` tai `.pmtiles`.

**Milloin lataus tapahtuu.** Kun käyttäjä tallentaa postinumerovalinnan, puhelin lataa valitut alueet, joilta puuttuu sovelluksen nykyisen version tiedosto. Tallennuksen aikana kulkutavan vaihto ja postinumeroalueen rajalle päättyvä segmentti käynnistävät tarkistuksen. Siinä puhelin lataa nykyisen alueen ja alle 1 km:n päässä olevat alueet, joilta puuttuu sovelluksen nykyisen version tiedosto. Sovelluksen avaus ei lataa mitään. Katso kayttotapaukset.md, kohdat Postinumeroalueittainen lataus, Lähialueen automaattinen lataus ja Alueiden päivitys.

**Minne tiedosto tallentuu.** Tiedosto tallentuu sovelluksen datakansion kansioon `alueet` release-nimellään, esimerkiksi `alueet/00430-<sha256>-v0.1.0.db`. Sovellus tunnistaa myös aiemmat nimet `00430-tieverkot-v0.1.0.db` ja `00430.db` ja korvaa ne. Lataus menee ensin nimeen, joka päättyy `.osa`, ja tiedosto saa lopullisen nimensä vasta onnistuneen latauksen jälkeen. Sen jälkeen alueen vanha versio poistetaan. Siihen asti sovellus käyttää vanhaa tiedostoa. Koodi on tiedostossa `app/alueet.ts`.

**Miten sovellus päättää, mitä ladataan.** Sovellus vertaa puhelimen tiedostonimen versiota omaan versioonsa. Valinnan tallennus lataa kaikki valitut alueet, joilta nykyinen versio puuttuu. Lähialueen tarkistus lataa vain nykyisen alueen ja alle 1 km:n päässä olevat alueet. Jos releasessa ei ole alueen tiedostoa, vanha tiedosto pysyy käytössä.

**Miten julkaisija päivittää verkot.** Pohjakartta rajataan komennolla `pmtiles extract --region=<alueen raja> --maxzoom=12`, joka ottaa mukaan jokaisen aluetta leikkaavan tiilen tasoilla 0–12. Tiilet ovat kokonaisia, joten pienen zoomaustason tiilet kattavat paljon laajemman alueen kuin postinumeroalue. Esimerkiksi alueen 00430 pohjakartassa on 19 tiiltä tasoilla 0–12, ja Helsingin leveysasteella tason 6 tiili on noin 311 km ja tason 12 tiili noin 4,9 km leveä, tarkistettu releasesta `pohjakartat-v0.0.1-testi.37` 7.12.2026. Julkaisija rakentaa tieverkot komennolla `cd tieverkko && APP_VERSION_NAME=<versio> cargo run --release -- tieverkot LAHDEKANSIO RAJAKANSIO ULOSKANSIO` ja pohjakartat komennolla `cd tieverkko && APP_VERSION_NAME=<versio> cargo run --release -- pohjakartat RAJAKANSIO ULOSKANSIO` ja julkaisee ne releaseihin `pohjakartat-v<versio>-<0–9>` ja `tieverkot-v<versio>-<0–9>` postinumeron ensimmäisen numeron mukaan ennen kuin julkaisee saman version sovelluksen tagista. Kun puhelin saa uuden sovellusversion, se lataa uudet tiedostot alueilla, joilla käyttäjä tallentaa.

Aluetiedostot ovat tuotetta, joten ne julkaistaan GitHubissa. **Päätös 6.12.2026.** Aluetiedostot julkaistaan GitHubissa. **Peruste.** Ne ovat tuotetta. Kahteen releaseen jaetaan, koska yhteen releaseen mahtuu enintään 1000 liitettä, [GitHubin ohje](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases), ja tiedostoja on 1 254 eli 627 alueelle pohjakartta ja tieverkko. Rakennusaineisto ja välitiedostot ovat Gitean sessiorepossa. Pohjakartat ja tieverkot rakentaa Rust-ohjelma `tieverkko/` alikomennoilla `pohjakartat` ja `tieverkot`, katso README. Pohjakartta on Protomapsin koosteen 20261203 ote tasoille 0–12. **Päätös 5.12.2026.** Pohjakartta rajataan tasolle 12. **Peruste.** Protomapsin [Roads.java](https://github.com/protomaps/basemaps/blob/main/tiles/src/main/java/com/protomaps/basemap/layers/Roads.java) antaa asuinkaduille ja luokittelemattomille teille alimmaksi tasoksi 12. Kartta suurentuu tason 12 yli, koska MapLibre venyttää tason 12 tiiliä. **Päätös 4.12.2026.** Tieverkolle ei tule työnkulkua.

**Releasen jälkeen.** Kun release on tehty, ajetaan työkalu `generoi-dot`, ja toteutus ja ero suunnitelmaan tallennetaan kansioon `docs/mallit/<release>/`. **Päätös 12.12.2026.** **Peruste.** Suunnitelman ja toteutuksen vertailu on päätetty 8.12.2026, katso [tietomalli.md](tietomalli.md#rakennuksen-kutsu--ja-taulumalli), ja jokaisesta releasesta tuotetaan toteutunut malli.

Lopuksi työnkulku luo GitHub Releasen, johon liitetään:

- APK suoraan asennettavaksi Android-puhelimeen
- AAB Google Playta varten
- alkuperätodistus `sujuvuusvilkku-<versio>.intoto.jsonl`, joka kertoo, mistä commitista, tagista ja työnkulusta APK ja AAB käännettiin. GitHub allekirjoittaa todistuksen, mikä täyttää SLSA Build -tasot 1 ja 2, issuet 45 ja 46. Allekirjoitetun todistuksen voi tarkistaa komennolla `gh attestation verify sujuvuusvilkku-<versio>.apk --repo jaakkokorhonen/sujuvuusvilkku`.
- ohjelmistoluettelot CycloneDX-muodossa, issue 46: `sujuvuusvilkku-<versio>-android.cdx.json` kattaa julkaisuversion ajonaikaiset Gradle-riippuvuudet CycloneDX:n Gradle-liitännäisellä, ja `sujuvuusvilkku-<versio>-web.cdx.json` kattaa npm-riippuvuudet ilman kehitystyökaluja komennolla `npm sbom`. Lähdekoodista käännetty x264 ei ole kummassakaan luettelossa.
- `versio.json`, josta automaattipäivitys lukee versiokoodin, versionimen, APK:n nimen ja sen SHA-256-tiivisteen
- `yhteensopivuus.html`, jonka puhelimen käyttäjä avaa Chromessa ja näkee ilman asennusta, sopiiko puhelin
- R8:n hakutaulukko `sujuvuusvilkku-<versio>-mapping.txt`, jolla julkaisuversion kaatumispinon voi purkaa
- IPA TestFlightia tai App Storea varten
- muutosloki edellisestä tagista

### 3. Allekirjoitus

Allekirjoitusavaimet ovat repon salaisuuksia, eivät versionhallinnassa. Ilman Android-julkaisuavainta testitagin paketit allekirjoitetaan repon debug-avaimella. Tagi ilman väliviivaa, esimerkiksi `v0.1.0`, keskeytyy ilman julkaisuavainta, koska julkisella debug-avaimella allekirjoitetun paketin voisi kuka tahansa rakentaa ja asentaa päivityksenä. Allekirjoitettu IPA vaatii Applen jakeluvarmenteen, provisioning profilen ja tiimitunnuksen, ja TestFlight-lataus App Store Connectin API-avaimen.

| Salaisuus tai muuttuja | Käyttö |
| --- | --- |
| `ANDROID_KEYSTORE_BASE64` | Androidin keystore base64-muodossa |
| `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD` | Keystoren salasana, avaimen nimi ja salasana |
| `IOS_CERTIFICATE_P12_BASE64`, `IOS_CERTIFICATE_PASSWORD` | Applen jakeluvarmenne |
| `IOS_PROVISIONING_PROFILE_BASE64`, `IOS_PROFILE_NAME`, `IOS_TEAM_ID` | Provisioning profile, sen nimi ja Applen tiimitunnus |
| `ASC_KEY_ID`, `ASC_ISSUER_ID`, `ASC_KEY_P8_BASE64` | App Store Connectin API-avain TestFlight-latausta varten |
| Muuttuja `IOS_RELEASE` | Katso avoin kohta iOS-julkaisu |

Keystore luodaan kerran ja säilytetään myös repon ulkopuolella. Jos se katoaa, Android-sovellusta ei voi enää päivittää samalla tunnisteella.

### Testiversioiden allekirjoitus

Ilman julkaisuavainta APK ja AAB allekirjoitetaan repossa olevalla kiinteällä debug-avaimella `android/app/debug.keystore`, jotta testiversiot asentuvat toistensa päälle. **Päätös 4.12.2026.** Kiinteä debug-avain repossa on hyväksytty. **Päätös 6.12.2026.** Testitageissa WebView-debuggaus on päällä, varsinaisissa julkaisuissa ei. **Peruste.** Puhelimen raakadataa luetaan ja tallennin ajetaan uudelleen CDP:llä, ja kaikki versiot tulevat julkaisutyönkulusta. Testiversiot on jo allekirjoitettu julkisella debug-avaimella.

### 4. Jakelu

- **Android:** APK GitHub Releasesta asennetaan suoraan. Google Playhin AAB voidaan viedä myöhemmin käsin tai työnkulun avulla.
- **iOS:** IPA:ta ei voi asentaa GitHubista tavalliseen iPhoneen. Testaajille jakelu tapahtuu TestFlightin kautta, mikä vaatii Apple Developer -jäsenyyden.

### 5. Manifesti ja luvat raakadatalle

Raakadatan keruu lisää Androidin manifestiin luvat `ACTIVITY_RECOGNITION`, `BLUETOOTH_SCAN` ilman merkintää `neverForLocation`, Android 11:een asti `BLUETOOTH` ja `BLUETOOTH_ADMIN` ja `HIGH_SAMPLING_RATE_SENSORS` sekä asetuksen `android:allowBackup="false"`. Manifestissa ovat lisäksi äänen luokittelun ja äänitallenteen `RECORD_AUDIO` ja `FOREGROUND_SERVICE_MICROPHONE`, kojelautakameran `CAMERA`, `FOREGROUND_SERVICE_CAMERA` ja `USE_FULL_SCREEN_INTENT`, automaattipäivityksen `UPDATE_PACKAGES_WITHOUT_USER_ACTION` ja `REQUEST_INSTALL_PACKAGES`, aluetiedostojen latauksen `INTERNET` sekä viennin tallennuksen `READ_EXTERNAL_STORAGE` ja `WRITE_EXTERNAL_STORAGE`, joiden `maxSdkVersion` on 29. Keruun toteuttaa oma natiivi Capacitor-liitännäinen, ja asetukset tallennetaan liitännäisellä `@capacitor/preferences`. Nämä on toteutettu. Raakadataa ei liitetä julkaisuun, koska se syntyy vain käyttäjän omassa puhelimessa.

## Versiointi

Semanttinen versiointi tageilla `vMAJOR.MINOR.PATCH`. Nykyinen versio on 0.1.0, ja sen testiversiot julkaistaan tageilla `v0.1.0-testi.N`. Testiversiot `v0.0.1-testi.N` edelsivät sitä. Versionimi tulee aina tagista ilman v-kirjainta. Julkaisutyönkulku antaa sen Androidin käännökselle ympäristömuuttujassa `APP_VERSION_NAME` ja web-käännökselle muuttujassa `VITE_APP_VERSION`, jonka `app/alueet.ts` lukee. Ilman niitä `android/app/build.gradle` ja `app/alueet.ts` käyttävät arvoa `0.1.0-dev`. `package.json` ja iOS-projektin `MARKETING_VERSION` ovat 0.1.0. Tagista johdetaan Androidin `versionName` ja iOS:n `CFBundleShortVersionString`. Androidin `versionCode` ja iOS:n `CFBundleVersion` ovat työnkulun ajonumero plus 2000, koska kauppojen pitää nähdä kasvava numero. **Päätös 6.12.2026.** Kaikki sovellusversiot julkaistaan GitHubin kautta CI:n ja julkaisutyönkulun läpi. **Peruste.** Käyttäjän pyyntö, että kaikki julkaistaan GitHubin, CI:n ja julkaisuprosessin kautta. Lisäys 2000 tarvitaan, koska puhelimeen käsin asennetut kehitysversiot ehtivät versiokoodiin 1382, eikä Android asenna eikä itsepäivitys hyväksy pienempää versiokoodia. Puhelimeen asennetaan vain julkaisutyönkulun tekemä APK, joko sovelluksen itsepäivityksellä tai `adb install -r`:llä julkaisun liitteestä.

Tieverkon OSM-aikaleima tallentuu tiedoston `meta`-tauluun ja näkyy julkaisun kuvauksessa. Silloin jokaisesta julkaisusta tiedetään, minkä päivän OSM-datalla se tehtiin.

## Lähdemaininnat

**Päätös 7.12.2026.** Lähdemaininnat ovat kunnossa sovelluksessa ja julkaisussa. **Peruste.** Käyttäjän päätös. Sovelluksen kartta, `app/map.ts`, ja julkaisun kuvaus, `release.yml`, mainitsevat OpenStreetMapin [ODbL](https://opendatacommons.org/licenses/odbl/1-0/), Fintrafficin Digiroadin [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), Helsingin kaupungin [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) ja Tilastokeskuksen postinumeroalueet [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Lista on kiinteä, koska tieverkkotiedoston meta-rivit mml ja helsinki ovat myös alueilla, joita aineisto ei koske, issue 53. Jos tieverkkotiedostoa jaetaan erikseen, [ODbL](https://opendatacommons.org/licenses/odbl/1-0/):n jakoehdot koskevat sitä.

**Päätös 7.12.2026.** Pelkkä aluetiedoston metatietovirhe ei käynnistä omaa käännöstä eikä latausta. Korjaus menee koodiin ja seuraavan sovellusversion tavalliseen käännökseen. Alueen versio on sovelluksen versio, ja jokaista sovellusversiota varten kaikki aluetiedostot käännetään ja ladataan kerran. Ennen version käännöstä tarkistetaan, että kaikki tiedostoihin vaikuttavat korjaukset ovat mukana. Sovelluksen ja julkaisun lähdemaininnat pysyvät kiinteinä. **Peruste.** Käyttäjän sanoin "Lukitse". Tieverkot käännettiin 7.12.2026 uudelleen kahden metatietovirheen takia, Uudenmaan tiedostot väittivät Rovaniemeä ja maastotietokanta mainittiin alueilla, joilla sitä ei ole. Molemmissa rivi kuvasi rakennuksen lähdekansiota eikä tiedoston sisältöä.

## Poikkeaman käsittely

**Päätös 7.12.2026.** Poikkeamille on lyhyt ohje, ja todisteita ei kerätä. **Peruste.** Käyttäjän valinta "Lyhyt ohje" koventamisen katselmoinnissa. Data on ephemeraalista, ja sovellus on yksityiskäytössä.

Poikkeama tarkoittaa, että julkaisuketjuun on päässyt jotain, mitä omistaja ei tehnyt. Esimerkkejä ovat tuntematon tagi, julkaisu tai Actions-ajo, GitHubin turvahälytys tai kirjautuminen tilille tuntemattomasta paikasta. Ilmoitukset tulevat GitHubin puhelinilmoituksina.

1. **Tunnukset.** Vaihda GitHubin salasana, kirjaudu ulos muista istunnoista ja poista tuntemattomat SSH-avaimet, henkilökohtaiset tunnukset ja OAuth-sovellukset. Jos repossa on Actions-salaisuuksia, kuten julkaisuavain, vaihda ne.
2. **Julkaisu ja tagi.** Poista haitallinen GitHub-julkaisu ja sen tagi. Silloin muut puhelimet eivät enää lataa sitä.
3. **Puhdas versio.** Julkaise puhdas versio uudella tagilla. Julkaisutyönkulku antaa sille suuremman versiokoodin, koska koodi on ajonumero plus 2000. Itsepäivitys asentaa vain suuremman versiokoodin, joten jo asentunutta haitallista versiota ei voi vetää takaisin. Puhdas versio korvaa sen seuraavassa tarkistuksessa, joka tehdään kerran tunnissa.
4. **Puhelin.** Jos haitallinen versio ehti asentua, palauta puhelin tehdasasetuksiin. Raakadata katoaa samalla, mikä hyväksytään, koska data on ephemeraalista.
5. **Opit.** Kirjaa tapahtuma ja syy sessiorepon tiedostoon lessons-learned.md.

## Avoimet kohdat

1. **Jakelukanavat.** Pelkkä GitHub Release, vai myös Google Play ja TestFlight tai App Store.
2. **Tilit.** Kauppajakelu vaatii Apple Developer -jäsenyyden ja Google Play Console -tilin. **Päätös 4.12.2026.** Sovelluksen tunniste on `fi.sujuvuusvilkku.app`.
3. **Lisenssi ja App Store.** Repon lisenssi on AGPL-3.0. Free Software Foundation katsoi vuonna 2010, että App Storen käyttöehtojen rajoitukset eivät sovi yhteen GPL:n kanssa, ja VLC poistettiin App Storesta GPL-valituksen jälkeen vuonna 2011 ([VideoLAN-kehittäjien lista, FSF:n kanta](https://mailman.videolan.org/pipermail/vlc-devel/2010-November/077044.html), [Computerworld](https://www.computerworld.com/article/1347653/gplv2-blocks-vlc-from-apple-s-app-store.html)). AGPL:stä ja App Storen nykyisistä ehdoista ei löytynyt lähdettä. Tämä on juridinen kysymys, joka pitää selvittää ennen App Store -jakelua.
4. **Tiedostojen koko.** Uudenmaan ja Varsinais-Suomen 580 alueen pohjakartat ovat yhteensä 1,0 Gt ja tieverkot 278 Mt, mitattu 6.12.2026. Alueen 00430 pohjakartta on 2,4 Mt ja tieverkko 1,0 Mt. Rovaniemen 47 alueen pohjakartat ovat 39 Mt ja tieverkot 33 Mt, mitattu 7.12.2026. Releaset `pohjakartat-v<versio>-<0–9>` ja `tieverkot-v<versio>-<0–9>` tehdään jokaista sovellusversiota varten.
5. **Rovaniemi ei ole tässä julkaisussa.** Tiedoksi: Rovaniemi jätettiin käyttäjän päätöksellä pois tästä julkaisusta. Sovelluksen aluelista `public/postinumerot.geojson` sisältää vain Uudenmaan ja Varsinais-Suomen 580 aluetta, joten Rovaniemen alueita ei voi valita eikä lähialueen lataus lataa niitä, vaikka niiden tiedostot on rakennettu.
6. **Avoin: iOS-julkaisu.** Työnkulku ajaa iOS-käännöksen vain, jos muuttuja `IOS_RELEASE` on `true`. Tätä ei ole sovittu käyttäjän kanssa.
