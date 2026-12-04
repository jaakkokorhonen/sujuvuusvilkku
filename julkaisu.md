# Julkaisu GitHubista

Suunnitelma sille, miten Sujuvuusvilkku käännetään ja julkaistaan GitHub-reposta https://github.com/jaakkokorhonen/sujuvuusvilkku. Suunnitelma on katselmoitavaksi tarkoitettu ehdotus. Mitään sen valinnoista käyttäjä ei ole päättänyt.

## Periaate

Julkaisu käynnistyy versiotagista, ja kaikki sen osat rakennetaan GitHub Actionsissa. Kehityskoneella ei tarvita Xcodea, Android Studiota eikä allekirjoitusavaimia. Sama tagi tuottaa aina saman sovelluksen, tieverkon ja pohjakartan, joten julkaisu on toistettavissa.

## Vaiheet

### 1. Jatkuva tarkistus jokaiselle pull requestille

Työnkulku `.github/workflows/ci.yml`:

1. `npm ci`
2. `npm run typecheck`
3. `npm test`
4. `npm run build`

Tämä on kevyt ja nopea, eikä se tarvitse salaisuuksia.

### 2. Julkaisu tagista

Kun `main`-haaraan lisätään tagi muotoa `v0.1.0`, työnkulku `.github/workflows/release.yml` ajaa neljä työtä:

| Työ | Ajoympäristö | Tuotos |
| --- | --- | --- |
| Tieverkko | ubuntu | `tieverkkoSQLite.db` Uudeltamaalta. `npm run network` hakee tiet Overpassista ruutu kerrallaan. |
| Pohjakartta | ubuntu | `kartta.pmtiles` Uudeltamaalta. `pmtiles extract` rajaa sen Protomapsin koosteesta. |
| Android | ubuntu | Allekirjoitettu APK ja AAB. `npx cap sync android` ja Gradlen `assembleRelease` ja `bundleRelease`. |
| iOS | macos | Allekirjoitettu IPA. `npx cap sync ios`, `xcodebuild archive` ja `exportArchive`. |

Tieverkko ja pohjakartta tehdään ensin. Android- ja iOS-työt lataavat ne työnkulun artefakteina hakemistoon `public` ennen käännöstä.

Lopuksi työnkulku luo GitHub Releasen, johon liitetään:

- APK suoraan asennettavaksi Android-puhelimeen
- AAB Google Playta varten
- IPA TestFlightia tai App Storea varten
- tieverkko ja pohjakartta erikseen, jotta ne voi tarkistaa
- muutosloki edellisestä tagista

### 3. Allekirjoitus

Allekirjoitusavaimet ovat repon salaisuuksia, eivät versionhallinnassa.

- **Android:** keystore base64-muodossa, keystoren salasana, avaimen alias ja avaimen salasana.
- **iOS:** jakeluvarmenne `.p12`-muodossa salasanoineen, provisioning profile ja App Store Connectin API-avain TestFlight-latausta varten.

Keystore luodaan kerran ja säilytetään myös repon ulkopuolella. Jos se katoaa, Android-sovellusta ei voi enää päivittää samalla tunnisteella.

### 4. Jakelu

- **Android:** APK GitHub Releasesta asennetaan suoraan. Google Playhin AAB voidaan viedä myöhemmin käsin tai työnkulun avulla.
- **iOS:** IPA:ta ei voi asentaa GitHubista tavalliseen iPhoneen. Testaajille jakelu tapahtuu TestFlightin kautta, mikä vaatii Apple Developer -jäsenyyden.

## Versiointi

Ehdotus: semanttinen versiointi tageilla `vMAJOR.MINOR.PATCH`. Tagista johdetaan Androidin `versionName` ja iOS:n `CFBundleShortVersionString`. Androidin `versionCode` ja iOS:n `CFBundleVersion` ovat työnkulun ajonumero, koska kauppojen pitää nähdä kasvava numero.

Tieverkon OSM-aikaleima tallentuu tiedoston `meta`-tauluun ja näkyy julkaisun kuvauksessa. Silloin jokaisesta julkaisusta tiedetään, minkä päivän OSM-datalla se tehtiin.

## Avoimet kohdat

1. **Jakelukanavat.** Pelkkä GitHub Release, vai myös Google Play ja TestFlight tai App Store.
2. **Tilit.** Kauppajakelu vaatii Apple Developer -jäsenyyden ja Google Play Console -tilin, ja sovelluksen tunniste `fi.sujuvuusvilkku.app` on paikkamerkki, joka pitää vaihtaa tilin haltijan mukaiseksi.
3. **Lisenssi ja App Store.** Repon lisenssi on AGPL-3.0. GPL-perheen lisenssien yhteensopivuus App Storen käyttöehtojen kanssa on kiistanalainen. Tämä on juridinen kysymys, joka pitää selvittää ennen App Store -jakelua.
4. **OSM-datan lisenssi.** Tieverkko ja pohjakartta ovat ODbL-lisensoitua OSM-dataa. Sovelluksessa ja julkaisussa pitää näkyä lähdemaininta, ja jos tieverkkotiedostoa jaetaan erikseen, ODbL:n jakoehdot koskevat sitä.
5. **Pohjakartan lähde.** `pmtiles extract` -komennon muoto ja Protomapsin koosteen osoite pitää tarkistaa ennen julkaisutyönkulun kirjoittamista.
6. **Tiedostojen koko.** Uudenmaan tieverkon ja pohjakartan koko vaikuttaa sovelluksen latauskokoon. Se pitää mitata ensimmäisestä rakennuksesta.
