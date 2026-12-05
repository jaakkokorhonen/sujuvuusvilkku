# Julkaisu GitHubista

Suunnitelma sille, miten Sujuvuusvilkku käännetään ja julkaistaan GitHub-reposta https://github.com/jaakkokorhonen/sujuvuusvilkku. Suunnitelma on katselmoitavaksi tarkoitettu ehdotus. Mitään sen valinnoista käyttäjä ei ole päättänyt.

Työnkulut on kirjoitettu: [.github/workflows/ci.yml](.github/workflows/ci.yml) ja [.github/workflows/release.yml](.github/workflows/release.yml). Molempia on ajettu GitHubissa, ja testiversiot v0.0.1-testi.1–11 on julkaistu niillä.

## Periaate

Julkaisu käynnistyy versiotagista. Tieverkko ja pohjakartta ovat valmiita tiedostoja repossa, ja julkaisutyönkulku kääntää vain sovelluksen GitHub Actionsissa. Kehityskoneella ei tarvita Xcodea, Android Studiota eikä allekirjoitusavaimia.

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

Tieverkko `public/assets/databases/tieverkkoSQLite.db` ja pohjakartta `public/kartta.pmtiles` ovat valmiita tiedostoja repossa, eikä työnkulku rakenna kumpaakaan. Käyttäjä päätti 4.12.2026: "tieverkko on nyt se mikä on, ei sille tule mitään työnkulkua". Pohjakartta on Protomapsin koosteen 20261203 ote, joka rajattiin ensin Helsingin, Espoon, Vantaan ja Kemiönsaaren kuntarajoihin tiedostolla `scripts/pohjakartta-alue.geojson` ja 5.12.2026 kehitysversiota varten postinumeroalueisiin 00430, 00100 ja 25900 tiedostolla `scripts/kehitys-alue.geojson`, tasoille 0–12, ja vietiin repoon valmiina. Komento: `pmtiles extract https://build.protomaps.com/20261203.pmtiles public/kartta.pmtiles --region=scripts/kehitys-alue.geojson --maxzoom=12`. Alueittain pohjakartan ja tieverkon rakentaa `scripts/rakenna-alueet.sh`, joka tekee jokaiselle postinumeroalueelle tiedostot `ALUE.pmtiles` ja `ALUE.db` Geofabrikin pbf:stä ja Protomapsin koosteesta, kunnat kuuden erissä muistin takia. Käyttäjä päätti 5.12.2026: "rajaa pohjakartta tasolle 12". Protomapsin [Roads.java](https://github.com/protomaps/basemaps/blob/main/tiles/src/main/java/com/protomaps/basemap/layers/Roads.java) antaa asuinkaduille ja luokittelemattomille teille alimmaksi tasoksi 12. Ylemmät tasot lisäisivät vain huoltoteitä, polkuja, jalkakäytäviä ja yksityisteitä, jotka sovellus näyttää omina nopeusviivoinaan siellä, missä on kuljettu. Kartta suurentuu tason 12 yli, koska MapLibre venyttää tason 12 tiiliä. Käyttäjä hyväksyi 4.12.2026 pohjakartan viennin repoon ja pohjakarttatyön poistamisen julkaisutyönkulusta. Android- ja iOS-työt saavat pohjakartan checkoutista. Tieverkko rakennetaan skripteillä `scripts/hae-lahteet.py` ja `scripts/build-network.py`, ja repossa oleva tiedosto on rajattu samaan kehitysalueeseen `scripts/kehitys-alue.geojson` parametrilla `--polygon`, koska neljän kunnan tieverkko on 116 Mt ja ylittää GitHubin 100 Mt:n tiedostorajan, issue 29.

Lopuksi työnkulku luo GitHub Releasen, johon liitetään:

- APK suoraan asennettavaksi Android-puhelimeen
- AAB Google Playta varten
- IPA TestFlightia tai App Storea varten
- tieverkko ja pohjakartta erillisinä liitteinä repon tiedostoista, jotta ne voi tarkistaa. Julkaisun kuvauksessa pohjakartan päiväys 20261203 on kiinteä teksti.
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

Ilman julkaisuavainta APK ja AAB allekirjoitetaan repossa olevalla kiinteällä debug-avaimella `android/app/debug.keystore`, jotta testiversiot asentuvat toistensa päälle. Käyttäjä päätti 4.12.2026: "debug" ja "Kiinteä debug-avain repossa on ok".

### 4. Jakelu

- **Android:** APK GitHub Releasesta asennetaan suoraan. Google Playhin AAB voidaan viedä myöhemmin käsin tai työnkulun avulla.
- **iOS:** IPA:ta ei voi asentaa GitHubista tavalliseen iPhoneen. Testaajille jakelu tapahtuu TestFlightin kautta, mikä vaatii Apple Developer -jäsenyyden.

### 5. Manifesti ja luvat raakadatalle

Raakadatan keruu lisää Androidin manifestiin luvat `ACTIVITY_RECOGNITION`, `BLUETOOTH_SCAN` ilman merkintää `neverForLocation` ja `HIGH_SAMPLING_RATE_SENSORS` sekä asetuksen `android:allowBackup="false"`. Keruun toteuttaa oma natiivi Capacitor-liitännäinen, ja asetukset tallennetaan liitännäisellä `@capacitor/preferences`. Nämä on toteutettu. Raakadataa ei liitetä julkaisuun, koska se syntyy vain käyttäjän omassa puhelimessa.

## Versiointi

Ehdotus: semanttinen versiointi tageilla `vMAJOR.MINOR.PATCH`. Tagista johdetaan Androidin `versionName` ja iOS:n `CFBundleShortVersionString`. Androidin `versionCode` ja iOS:n `CFBundleVersion` ovat työnkulun ajonumero, koska kauppojen pitää nähdä kasvava numero.

Tieverkon OSM-aikaleima tallentuu tiedoston `meta`-tauluun ja näkyy julkaisun kuvauksessa. Silloin jokaisesta julkaisusta tiedetään, minkä päivän OSM-datalla se tehtiin.

## Avoimet kohdat

1. **Jakelukanavat.** Pelkkä GitHub Release, vai myös Google Play ja TestFlight tai App Store.
2. **Tilit.** Kauppajakelu vaatii Apple Developer -jäsenyyden ja Google Play Console -tilin. Sovelluksen tunniste on `fi.sujuvuusvilkku.app`. Käyttäjä päätti 4.12.2026: "fi.sujuvuusvilkku.app on ihan hyvä."
3. **Lisenssi ja App Store.** Repon lisenssi on AGPL-3.0. Free Software Foundation katsoi vuonna 2010, että App Storen käyttöehtojen rajoitukset eivät sovi yhteen GPL:n kanssa, ja VLC poistettiin App Storesta GPL-valituksen jälkeen vuonna 2011 ([VideoLAN-kehittäjien lista, FSF:n kanta](https://mailman.videolan.org/pipermail/vlc-devel/2010-November/077044.html), [Computerworld](https://www.computerworld.com/article/1347653/gplv2-blocks-vlc-from-apple-s-app-store.html)). AGPL:stä ja App Storen nykyisistä ehdoista ei löytynyt lähdettä. Tämä on juridinen kysymys, joka pitää selvittää ennen App Store -jakelua.
4. **OSM-datan lisenssi.** Tieverkko ja pohjakartta ovat ODbL-lisensoitua OSM-dataa. Sovelluksessa ja julkaisussa pitää näkyä lähdemaininta, ja jos tieverkkotiedostoa jaetaan erikseen, ODbL:n jakoehdot koskevat sitä.
5. **Tiedostojen koko.** Kehitysalueen pohjakartta on 4,9 Mt, 4 869 497 tavua, ja tieverkko 6,1 Mt, 6 066 176 tavua, mitattu 5.12.2026. Tieverkon kehitysalue laajennettiin 5.12.2026 postinumeroalueilla 00630, 00660, 00670, 00680 ja 00690. Käyttäjä 5.12.2026: "joo lisätään ne kehitysalueeseen". Alue muodostetaan Paavo-alueiden yhdisteenä, shapelyn unary_union.
6. **Avoin: iOS-julkaisu.** Työnkulku ajaa iOS-käännöksen vain, jos muuttuja `IOS_RELEASE` on `true`. Tätä ei ole sovittu käyttäjän kanssa.
