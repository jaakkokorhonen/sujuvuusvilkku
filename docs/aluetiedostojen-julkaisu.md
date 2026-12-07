---
title: "Aluetiedostojen julkaisuohje"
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
    change: Aluetiedostojen julkaisuohje
classification: public
---

# Aluetiedostojen julkaisuohje

Tämä ohje kuvaa, miten postinumeroalueittaiset tieverkot ja pohjakartat rakennetaan, tarkistetaan, tallennetaan ja julkaistaan sovellusversiota varten. Päätökset ja niiden perusteet ovat tiedostoissa [julkaisu.md](../julkaisu.md) ja [tietomalli.md](../tietomalli.md). Tämä ohje ei muuta niitä. Jokaisen sovellusversion julkaisuun kaikki aluetiedostot käännetään ja ladataan kerran, ja alueen versio on sovelluksen versio, päätös 7.12.2026.

Vaiheet tehdään tässä järjestyksessä. Jokaisesta vaiheesta kerrotaan, mitä tehdään, miksi, mihin standardeihin vaihe nojaa ja miksi nimistä ja rajapinnoista pidetään kiinni. Sana Oletus merkitsee kohtaa, jota ei ole pystytty tarkistamaan.

## 1. Lähdeaineistojen haku ja versiot

**Mitä tehdään.** Lähdekansio on sessiorepon `lahteet`, ja rajakansio on `lahteet/rajat`. Geofabrikin Suomen ote haetaan, kun vanha `geofabrik/finland-latest.osm.pbf` on poistettu. Skripti `scripts/rakenna-tieverkot.sh` lataa sen ja sen tarkistussummatiedoston ja keskeyttää, jos summa ei täsmää.

```sh
rm ../sujuvuusvilkku-sessio/lahteet/geofabrik/finland-latest.osm.pbf
df -h /System/Volumes/Data
```

Muut lähteet ovat valmiina kansiossa `lahteet/tieverkko-lahteet`. Digiroad on julkaisu 2/2026, R-irrotus, maakuntapaketit `UUSIMAA.zip`, `VARSINAIS-SUOMI.zip` ja Rovaniemelle `LAPPI.zip`. Taajama-alueet ovat Digiroadin WFS-tasolta `digiroad:dr_taajama_alueet` tiedostossa `taajama.json`. Helsingin kevyen liikenteen väylien leveydet ovat tiedostossa `helsinki-kevytliikenne.json`. Maanmittauslaitoksen maastotietokannan polut ja ajopolut haetaan skriptillä `scripts/hae-lahteet.py` ympäristömuuttujalla `MML_BBOX` kansioon `mml`. Postinumerorajat ovat Tilastokeskuksen Paavo-aineistoa kansiossa `rajat/postinumerot`, ja kuntarajat kansiossa `rajat/kunnat`. Pohjakartan lähde on Protomapsin kooste 20261203.

**Miksi.** Tieverkko on yhtä hyvä kuin sen lähteet. Jos ote on vanha, uusi katu puuttuu, eikä puhelin tunnista sillä kuljettua matkaa segmentiksi. Jos tarkistussumma jätetään katsomatta, katkennut lataus voi tuottaa tieverkon, josta puuttuu kokonaisia alueita, ja käyttäjä näkee tyhjää karttaa. Versioiden kirjaaminen kertoo jälkikäteen, minkä päivän datalla julkaisu tehtiin.

**Standardit.** OpenStreetMapin data on lisensoitu [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/) -lisenssillä, ja Geofabrik julkaisee otteen samalla lisenssillä ja tarkistussummatiedostolla, [Geofabrikin Suomen sivu](https://download.geofabrik.de/europe/finland/index.html). Tarkistussumma on MD5, [RFC 1321](https://www.rfc-editor.org/rfc/rfc1321). Digiroad, Helsingin aineisto, maastotietokanta ja Tilastokeskuksen rajat ovat [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) -lisenssillä. Rajat ovat GeoJSON-muodossa, [RFC 7946](https://www.rfc-editor.org/rfc/rfc7946). Otteen aikaleima luetaan pbf-tiedoston otsakkeen kentästä `osmosis_replication_timestamp` komennolla `osmium fileinfo`.

**Nimet ja rajapinnat.** Skriptit lukevat lähteet kiinteistä poluista, kuten `geofabrik/finland-latest.osm.pbf` ja `tieverkko-lahteet/digiroad/*/*/DR_LINKKI.shp`. Jos kansio nimetään toisin, `scripts/lahteet-duckdb.py` ei löydä tiedostoja, ja Digiroadin taulu jää tyhjäksi. Silloin nopeusrajoitukset puuttuvat kaikilta segmenteiltä hiljaa, eikä virhettä näy ennen kuin kartta näyttää väärät värit. Rajatiedoston nimi alkaa postinumerolla ja väliviivalla, ja Rust-ohjelma etsii alueen rajan juuri tällä etuliitteellä. Rajatiedoston ominaisuudet `posti_alue` ja `kunta` ovat Paavo-aineiston kenttiä. Jos niitä muutetaan, pohjakarttojen rakennus ei löydä alueita, ja meta-taulun OSM-aikaleima saa väärän kunnan nimen. Maastotietokannan kenttä `mtk_id` on pysyvä tunniste, josta tie- ja solmutunnisteet johdetaan vaiheessa 2, joten aineisto haetaan aina samasta kokoelmasta `tieviiva`.

## 2. Tieverkon rakennus Rustilla

**Mitä tehdään.** Uudenmaan ja Varsinais-Suomen tieverkot rakennetaan yhdellä ajolla.

```sh
scripts/rakenna-tieverkot.sh ../sujuvuusvilkku-sessio/lahteet ../sujuvuusvilkku-sessio/lahteet/rajat alueet
```

Muu alue tarvitsee oman lähdekansion, rajakansion ja rajaussuorakulmion, esimerkiksi Rovaniemi.

```sh
LAHDE_BBOX=24.2,27.9,65.9,67.5 scripts/rakenna-tieverkot.sh LAHDEKANSIO RAJAKANSIO ULOSKANSIO
```

Vaihe 1 on `scripts/lahteet-duckdb.py`. Se lukee lähteet tiedostoon `alueet/tyo/lahteet.duckdb`, lisää maastotietokannan polut ja ajopolut OSM-teiksi ja kirjoittaa tauluun `lahde_meta` rivit `osm_base`, `area`, `digiroad` ja `mml`. Vaihe 2 on Rust-ohjelma kansiossa `tieverkko`. Se rakentaa koko alueen segmentit tietomallin säännöillä, harmonisoi kulkutieverkon kulkutaparyhmittäin, katkaisee taajaman yli 200 metrin segmentit noin 200 metrin välein ja katkaisee postinumeroalueen rajan ylittävän segmentin rajalla. Kukin osa tallentuu alueeseen, jonka sisällä sen keskipiste on. Ohjelma kirjoittaa jokaiselle alueelle tiedoston `ALUE.db`, jossa on taulut `segment` ja `meta`. Kesto on noin 2,5 minuuttia ja muistia kuluu 4,8 gigatavua, mitattu 7.12.2026.

**Miksi.** Puhelin tunnistaa kuljetun matkan segmenteiksi tämän tiedoston avulla. Ilman harmonisointia lyhyet palat pilkkoisivat matkan niin pieniksi, ettei keskinopeudesta tule luotettavaa. Ilman taajaman katkaisua pitkä katu näkyisi yhtenä värinä, vaikka ruuhka olisi vain sen toisessa päässä. Ilman rajakatkaisua sama segmentti olisi kahden alueen tiedostossa, ja nopeus näkyisi kahdesti. Kaikki alueet rakennetaan aina samalla skriptillä yhdellä ajolla, koska rajasolmut ja risteykset lasketaan koko verkosta. Meta-taulun lähdemaininta lasketaan tiedoston omista kohteista, päätös 7.12.2026, joten tiedosto ei väitä sisältävänsä aineistoa, jota siinä ei ole.

**Standardit.** Tiedosto on SQLite-tietokanta, [SQLite Database File Format](https://www.sqlite.org/fileformat.html). Geometria on little-endian Int32-lukuja kiintopisteenä 1e-7 astetta, sama tarkkuus kuin OSM:n solmuilla, [OSM Wiki, Node](https://wiki.openstreetmap.org/wiki/Node#Structure). Segmentin tagi tulee OSM:n `highway`-avaimesta, [OSM Wiki, Key:highway](https://wiki.openstreetmap.org/wiki/Key:highway). Rajasolmun ja taajaman välisolmun tunniste on BLAKE2b-tiiviste, [RFC 7693](https://www.rfc-editor.org/rfc/rfc7693). Lähdemaininnat noudattavat lisenssejä [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/) ja [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

**Nimet ja rajapinnat.** Puhelimen segment-taulu tallentaa kuljetut segmentit alku- ja loppusolmun tunnisteina. Jos tunnisteiden johtamistapa muuttuu, vanhat matkat eivät enää osu uuteen verkkoon, ja käyttäjän kertynyt sujuvuushistoria katoaa kartalta. Siksi OSM-solmut säilyttävät OSM-tunnisteensa. Rajasolmut ja taajaman välisolmut ovat negatiivisia, alle 2^48, ja ne johdetaan päätesolmuista ja koordinaatista, joten sama raja antaa saman tunnisteen joka rakennuksessa. Maastotietokannan tie on 10^15 + `mtk_id` ja uusi solmu 2 · 10^15 + `mtk_id` · 10^4 + pisteen järjestysnumero. Jos väli menisi päällekkäin OSM-tunnisteiden kanssa, kaksi eri paikkaa saisi saman solmun, ja reitti hyppäisi. Sarakkeet `start_node`, `end_node`, `geometry`, `tags` ja `nopeusrajoitus` ovat sovelluksen lukema rajapinta, ja nimen muutos kaataa tieverkon latauksen puhelimessa.

## 3. Pohjakarttojen rakennus

**Mitä tehdään.** Pohjakartat rakennetaan vain, kun Protomapsin kooste vaihtuu tai alueita tulee lisää. Skriptin argumentit ovat samat kuin tieverkoissa, vaikka lähdekansiota se ei käytä.

```sh
scripts/rakenna-alueet.sh ../sujuvuusvilkku-sessio/lahteet ../sujuvuusvilkku-sessio/lahteet/rajat alueet
```

Skripti kirjoittaa jokaisen alueen rajan omaksi GeoJSON-tiedostokseen ja ajaa jokaiselle alueelle komennon `pmtiles extract`, joka ottaa Protomapsin koosteesta jokaisen aluetta leikkaavan tiilen tasoilla 0–12.

```sh
pmtiles extract https://build.protomaps.com/20261203.pmtiles alueet/00430.pmtiles --region=alueet/tyo/rajat/00430.geojson --maxzoom=12
```

Koosteen voi vaihtaa ympäristömuuttujalla `PROTOMAPS_URL` ja tason muuttujalla `MAXZOOM`. Uudenmaan ja Varsinais-Suomen 580 alueen pohjakartat ovat yhteensä 1,0 gigatavua, ja alueen 00430 pohjakartta on 2,4 megatavua.

**Miksi.** Pohjakartta on se kartta, jonka päälle sovellus piirtää segmenttien värit. Ilman sitä käyttäjä näkee värillisiä viivoja tyhjällä taustalla eikä tunnista katuja. Pohjakartta ei tule sovelluksen mukana, koska koko Suomen kartta olisi liian suuri puhelimeen, ja siksi se rajataan postinumeroalueittain. Taso 12 riittää, koska Protomapsin säännöt antavat asuinkaduille ja luokittelemattomille teille alimmaksi tasoksi 12, ja kartta suurentuu sen yli venyttämällä tason 12 tiiliä, päätös 5.12.2026. Jos tasoa nostettaisiin, tiedostot kasvaisivat moninkertaisiksi ilman, että käyttäjä näkisi lisää katuja.

**Standardit.** Tiedosto on PMTiles-arkisto, [PMTiles-määrittely versio 3](https://github.com/protomaps/PMTiles/blob/main/spec/v3/spec.md). Rajaus luetaan GeoJSON-tiedostosta, [RFC 7946](https://www.rfc-editor.org/rfc/rfc7946). Tasojen säännön lähde on Protomapsin [Roads.java](https://github.com/protomaps/basemaps/blob/main/tiles/src/main/java/com/protomaps/basemap/layers/Roads.java). Protomapsin kooste on OpenStreetMapin dataa, joten siihen pätee [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/).

**Nimet ja rajapinnat.** Rakennuksen tulos on `<postinumero>.pmtiles`, ja sama nimi on julkaisun liitteen nimi. Sovellus muodostaa latausosoitteen postinumerosta ja päätteestä, joten jos tiedosto olisi nimeltään esimerkiksi `00430-Lauttasaari.pmtiles`, puhelin saisi latauksesta virheen, eikä kartta näkyisi alueella lainkaan. Pohjakartan ja tieverkon postinumeron pitää olla sama, koska sovellus lataa alueelle molemmat ja pitää alueen puuttuvana, jos toinen puuttuu. Koosteen päivä kirjataan, koska kaksi eri koosteesta rakennettua naapurialuetta voisivat näyttää rajalla eri katuja.

## 4. Tarkistukset ennen julkaisua

**Mitä tehdään.** Ensin tarkistetaan, että kaikki tiedostoihin vaikuttavat korjaukset ovat rakennukseen käytetyssä commitissa, päätös 7.12.2026. Avoimet haarat, joissa on muutoksia kansioon `tieverkko`, tiedostoon `scripts/lahteet-duckdb.py` tai rakennusskripteihin, katsotaan ennen rakennusta.

```sh
git branch -a --no-merged HEAD
git log --oneline HEAD..origin/<haara> -- tieverkko scripts
```

Sitten jokaisesta tieverkosta lasketaan päällekkäiset segmentit, samaan solmuun palaavat segmentit eli silmukat, taajaman yli 200 metrin segmentit ja rajasolmullisten segmenttien määrä. Edellisen julkaisun tulokset ovat sessiorepon tiedostoissa `lahteet/alueet/uusimaa-vs-tarkistus.txt` ja `lahteet/alueet/rovaniemi-tarkistus.txt`. Oletus: näiden lukujen laskentaskripti ei ole sovellusrepossa, joten tarkistuksen komento kirjataan, kun skripti lisätään. Lopuksi uutta rakennusta verrataan edelliseen ja ajetaan yksikkötestit uudella tieverkolla.

```sh
python3 -I scripts/vertaa-alueet.py VANHA_KANSIO alueet
node scripts/vertaa-gps.mts JALKI.json VANHA_KANSIO alueet
npm run network
npm test
```

**Miksi.** Tieverkot käännettiin 7.12.2026 uudelleen kahden metatietovirheen takia, koska korjaus ei ollut mukana. Korjausten tarkistus estää saman. Päällekkäinen segmentti näyttäisi saman kadun kahdesti ja jakaisi matkan kahdelle riville. Silmukka saa saman alku- ja loppusolmun, jolloin solmupari ei yksilöi segmenttiä ja nopeus piirtyy väärään paikkaan. Taajaman yli 200 metrin segmentti piilottaa ruuhkan. Vertailu näyttää, muuttuiko segmenttimäärä selittämättä, ja GPS-jälki näyttää, tunnistaako uusi verkko saman matkan. Yksikkötestit löysivät 7.12.2026 virheen, jota vertailu vanhaan ei löytänyt, koska molemmissa oli sama virhe.

**Standardit.** Raportit noudattavat epistemic-answer-protocolia. Väite merkitään mitatuksi, lähteestä otetuksi tai oletukseksi, ja jokaisesta segmenttierosta nimetään segmentti, syy ja koodirivi. Tarkistukset nojaavat tietomallin sääntöihin, eivät ulkoiseen standardiin.

**Nimet ja rajapinnat.** Vertailuskriptit lukevat kansioista tiedostot nimellä `<postinumero>.db` ja vertaavat samannimisiä tiedostoja keskenään. Jos uudessa kansiossa olisi eri nimet, vertailu näyttäisi jokaisen alueen kadonneen tai ilmestyneen, ja todellinen ero hukkuisi. Rajasolmujen määrä on hyvä tarkistusluku juuri siksi, että tunnisteet ovat negatiivisia ja pysyviä. Jos negatiivinen tunnistetila muuttuisi, rajasolmullisten määrä muuttuisi, ja naapurialueiden segmentit eivät enää liittyisi toisiinsa puhelimessa.

## 5. Nimeäminen ja tallennus sessiorepoon ja Giteaan

**Mitä tehdään.** Valmiit tiedostot kopioidaan Gitean sessiorepoon kansioihin `lahteet/alueet/tieverkot` ja `lahteet/alueet/pohjakartat`, ja kansion `README.md` päivitetään. Siinä kerrotaan sovellusrepon commit, OSM-otteen aikaleima, Digiroadin julkaisu, Protomapsin kooste, segmenttimäärät, koot ja tarkistusten tulokset. Tarkistusten tulostiedostot tallennetaan samaan kansioon.

```sh
cp alueet/*.db ../sujuvuusvilkku-sessio/lahteet/alueet/tieverkot/
cd ../sujuvuusvilkku-sessio
git status --short lahteet/alueet
git add lahteet/alueet && git commit -m "Tieverkot sovellusversiolle <versio>" && git push origin
```

Sessiorepossa tiedostonimeen kuuluu alueen nimi, esimerkiksi `00100-Helsinki-keskusta-Etu-Töölö.db`, sama kuin rajatiedostolla. Julkaisuun tiedosto nimetään pelkällä postinumerolla vaiheessa 6. Ennen commitia tarkistetaan jokainen poistorivi komennon `git status` tulosteesta, ja vaiheistus ja commit tehdään samassa komennossa, koska kansiossa voi työskennellä useampi sessio.

**Miksi.** Gitea säilyttää rakennuksen tuotteet ja syötteet, joten julkaisun voi toistaa ja verrata seuraavaan. Ilman tallennusta seuraava vertailu vaiheessa 4 jäisi ilman vanhaa kansiota, ja selittämätön segmenttiero jäisi huomaamatta. Gitea on samalla levyllä kuin työkopio, joten se ei ole varmuuskopio, ja rakennuksen syötteet säilytetään siivouksessa.

**Standardit.** Isot tiedostot tallentuvat Git LFS:n kautta. Oletus: tarkka LFS-sääntö on sessiorepon asetuksissa, eikä sitä ole tarkistettu tätä ohjetta varten. Sessiorepon push-tarkistus vaatii frontmatterin jokaiseen Markdown-tiedostoon.

**Nimet ja rajapinnat.** Sessiorepon nimi `<postinumero>-<nimi>.db` on ihmisille, ja julkaisun nimi `<postinumero>.db` on sovellukselle. Jos sessiorepon nimet vaihdettaisiin, vaihe 6 ei osaisi muodostaa postinumeroa tiedostonimen alusta, ja jokin alue voisi jäädä lataamatta. README:n aikaleima ja commit ovat ainoa paikka, josta jälkikäteen näkee, millä koodilla julkaisu tehtiin, koska meta-taulu kertoo datan päivän mutta ei commitia.

## 6. Lataus GitHub Releaseen

**Mitä tehdään.** Koordinaattori tekee jokaista sovellusversiota varten kaksi julkaisua, `tieverkot-v<versio>` ja `pohjakartat-v<versio>`. Versio on sovelluksen versio ilman v-kirjainta, esimerkiksi `0.1.0` tai `0.1.0-testi.5`. Liitteet nimetään postinumerolla, `<postinumero>.db` ja `<postinumero>.pmtiles`. Lataus tehdään yksi tiedosto kerrallaan skriptillä, joka luo julkaisun luonnoksena, ohittaa jo ladatut liitteet, yrittää epäonnistunutta latausta uudelleen 90 sekunnin välein ja julkaisee luonnoksen vasta, kun liitteitä on yhtä monta kuin paikallisia tiedostoja.

```sh
mkdir -p julkaisu/tieverkot
for f in ../sujuvuusvilkku-sessio/lahteet/alueet/tieverkot/*.db; do n=${f##*/}; cp "$f" "julkaisu/tieverkot/${n%%-*}.db"; done
gh auth switch -u jaakkokorhonen
NOTES="Aluetiedostot sovellusversiolle <versio>. ..." lataa_release.sh tieverkot-v<versio> julkaisu/tieverkot '*.db'
```

Julkaisun kuvaukseen kirjoitetaan lähdemaininnat ja OSM-otteen aikaleima. OpenStreetMap ODbL, Digiroad CC BY 4.0 muodossa "Source: Fintraffic, digitraffic.fi, license CC 4.0 BY", Helsingin kaupunki CC BY 4.0, Tilastokeskus CC BY 4.0 ja tieverkoissa Maanmittauslaitoksen maastotietokanta CC BY 4.0. Lopuksi jokaisen liitteen koko verrataan paikalliseen tiedostoon.

**Miksi.** Puhelin lataa alueet juuri näistä julkaisuista. Jos julkaisu puuttuu, kun sovellusversio jaetaan, puhelin ei saa uuden version tiedostoja ja jää vanhoihin. Uusi käyttäjä ei saa karttaa lainkaan. Lataus tehdään yksi kerrallaan, koska GitHubin latausraja on kaikille sessioille yhteinen. Kahdeksan rinnakkaista latausta kaatoi 7.12.2026 noin 140 latausta, ja tahti asettuu noin 18 tiedostoon minuutissa. Ennen latausta varmistetaan koordinaattorilta, ettei kukaan muu lataa samaan julkaisuun. Luonnos estää puhelinta näkemästä puolivalmista julkaisua.

**Standardit.** Yhteen julkaisuun mahtuu enintään 1000 liitettä, ja jokaisen tiedoston pitää olla alle 2 gibitavua, [GitHubin ohje](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases). Siksi tieverkot ja pohjakartat ovat eri julkaisuissa, kun tiedostoja on 1 254. Sisältöä luovia pyyntöjä rajoitetaan minuutti- ja tuntikohtaisesti, [GitHubin rajat](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api). Oletus: liitteiden lataus lasketaan näihin rajoihin. Versio noudattaa [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html) -määrittelyä, ja testiversiot ovat sen esiversioita. Lähdemaininnat noudattavat lisenssejä [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/) ja [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

**Nimet ja rajapinnat.** Sovellus muodostaa osoitteen muotoa `https://github.com/jaakkokorhonen/sujuvuusvilkku/releases/download/tieverkot-v0.1.0/00430.db`. Jos julkaisun nimi olisi esimerkiksi `tieverkot-20261206`, kuten kerran vahingossa ehdotettiin, jokainen lataus palauttaisi virheen, ja puhelin jäisi vanhoihin tiedostoihin. Jos versioon jäisi v-kirjain kahdesti tai liitteen nimeen alueen nimi, sama virhe toistuisi jokaisella alueella. Julkaisun nimi otetaan speksistä, ei vanhasta koodista.

## 7. Sovelluksen tagi, julkaisuajo ja alueiden lataus puhelimeen

**Mitä tehdään.** Kun molemmat aluejulkaisut ovat valmiita, koordinaattori tekee sovelluksen versiotagin `main`-haaraan, esimerkiksi `v0.1.0` tai testiversiolle `v0.1.0-testi.N`. Jatkuva tarkistus on ajettu jo pull requestissa. Tagi käynnistää työnkulun `.github/workflows/release.yml`, joka johtaa versionimen tagista ilman v-kirjainta ja antaa sen web-käännökselle muuttujassa `VITE_APP_VERSION`. Työnkulku kääntää Android-paketit ja kirjoittaa julkaisun kuvaukseen, mistä aluejulkaisuista alueet ladataan, ja kiinteät lähdemaininnat.

```sh
git tag v0.1.0-testi.N <commit>
git push https://github.com/jaakkokorhonen/sujuvuusvilkku.git v0.1.0-testi.N
gh run watch --repo jaakkokorhonen/sujuvuusvilkku
```

Puhelimessa `app/alueet.ts` lukee version käännöksestä. Kun käyttäjä tallentaa postinumerovalinnan, puhelin lataa valitut alueet, joilta puuttuu nykyisen version tiedosto. Tallennuksen aikana kulkutavan vaihto ja alueen rajalle päättyvä segmentti lataavat nykyisen alueen ja alle kilometrin päässä olevat alueet. Lataus menee ensin nimeen, joka päättyy `.osa`, ja saa lopullisen nimen vasta onnistuneen latauksen jälkeen. Sen jälkeen alueen vanha versio poistetaan.

**Miksi.** Aluetiedostot julkaistaan ennen tagia, koska julkaistu sovellus alkaa heti ladata oman versionsa tiedostoja. Jos tagi tehtäisiin ensin, puhelimet saisivat latausvirheen ja jäisivät vanhoihin tiedostoihin, ja uusi asennus jäisi ilman karttaa. Väliaikainen nimi estää keskeytynyttä latausta näyttämästä valmiilta. Vanha tiedosto pysyy käytössä, kunnes uusi on ehjänä perillä, joten kartta ei katoa huonon yhteyden takia.

**Standardit.** Versio noudattaa [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html) -määrittelyä. Tagi ilman väliviivaa on varsinainen julkaisu, ja se vaatii julkaisuavaimen. Julkaisun liitteiden rajat ovat [GitHubin ohjeessa](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases).

**Nimet ja rajapinnat.** Puhelin tallentaa tiedoston nimellä `alueet/<postinumero>-tieverkot-v<versio>.db` ja `alueet/<postinumero>-pohjakartat-v<versio>.pmtiles`. Sovellus tunnistaa tiedostot säännöllisellä lausekkeella, joka vaatii viisinumeroisen postinumeron, lajin, v-kirjaimen ja päätteen. Jos muoto muuttuisi, sovellus ei tunnistaisi jo ladattuja tiedostoja, latasi kaikki alueet uudelleen ja jätti vanhat tiedostot viemään tilaa. Sovellus vertaa tiedostonimen versiota omaan versioonsa merkkijonona. Jos tagin ja aluejulkaisun versiot eroaisivat yhdenkin merkin verran, puhelin pitäisi kaikkia alueita vanhoina ja yrittäisi ladata ne joka kerta turhaan.

## 8. Jälkitarkistus ja siivous

**Mitä tehdään.** Julkaisuajon tulos luetaan, ja aluejulkaisuista tarkistetaan liitteiden määrä ja että jokainen liite latautuu oikealla nimellä. Jokaisen liitteen koko verrataan paikalliseen tiedostoon.

```sh
gh run list --repo jaakkokorhonen/sujuvuusvilkku --limit 1
gh release view tieverkot-v<versio> -R jaakkokorhonen/sujuvuusvilkku --json assets -q '.assets|length'
gh release view tieverkot-v<versio> -R jaakkokorhonen/sujuvuusvilkku --json assets -q '.assets[]|"\(.name) \(.size)"' > koot.txt
curl -fIL https://github.com/jaakkokorhonen/sujuvuusvilkku/releases/download/tieverkot-v<versio>/00430.db
```

Puhelimessa tarkistetaan, että uuden version tiedosto ilmestyy kansioon `alueet` ja vanha poistuu, kun käyttäjä tallentaa. Puhelimeen asennetaan vain julkaisutyönkulun tekemä paketti. Lopuksi siivotaan levy sessiorepon ohjeen `loydokset/siivous/ohje.md` mukaan. Työkansio `alueet/tyo` ja kansio `julkaisu` ovat uudelleen tuotettavissa. Rakennuksen syötteet säilytetään, eli Digiroadin purut, `lahteet.duckdb`, Geofabrikin pbf ja sen tarkistussumma sekä sessiorepon `lahteet`-kansio. Opit kirjataan sessiorepon tiedostoon `lessons-learned.md`.

```sh
df -h /System/Volumes/Data
rm -rf alueet/tyo julkaisu
```

**Miksi.** Yksi puuttuva tai katkennut liite tarkoittaa, että sen alueen käyttäjät jäävät vanhaan tiedostoon tai kokonaan ilman karttaa, eikä virhe näy muualla kuin heidän puhelimessaan. Kokovertailu löytää katkenneen latauksen ilman uutta latausta. Siivous on tarpeen, koska yksi rakennus vie noin 4 gigatavua, ja täysi levy kaataa seuraavan rakennuksen kesken. Syötteet säilytetään, jotta julkaisun voi toistaa ja seuraava vertailu on mahdollinen.

**Standardit.** Liitteiden määrä ja koko tarkistetaan [GitHubin julkaisujen](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases) tiedoista. Muuta ulkoista standardia tämä vaihe ei käytä.

**Nimet ja rajapinnat.** Jälkitarkistus käyttää samaa osoitetta kuin puhelin, joten se todentaa juuri sen rajapinnan, josta sovellus riippuu. Jos tarkistuksessa käytettäisiin eri nimeä kuin sovelluksessa, tarkistus voisi mennä läpi, vaikka jokainen puhelin saisi virheen. Siivouksessa kansioiden nimet luetaan ohjeesta eikä muistista, koska `lahteet`-kansion tai pbf-tiedoston poisto pakottaisi lataamaan lähteet uudelleen, ja uusi ote olisi eri päivältä kuin julkaistu tieverkko.
