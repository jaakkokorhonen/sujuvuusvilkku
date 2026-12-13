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
  - date: "2026-12-08"
    change: Vaiheen 8 siivous periaatteen mukaiseksi, uudelleen ladattavat lähteet poistetaan
  - date: "2026-12-07"
    change: Aluetiedostojen julkaisuohje
classification: public
---

# Aluetiedostojen julkaisuohje

Tämä ohje kuvaa, miten postinumeroalueittaiset tieverkot ja pohjakartat rakennetaan, tarkistetaan, tallennetaan ja julkaistaan sovellusversiota varten. Päätökset ja niiden perusteet ovat tiedostoissa [julkaisu.md](../julkaisu.md) ja [tietomalli.md](../tietomalli.md). Tämä ohje ei muuta niitä. Jokaisen sovellusversion julkaisuun kaikki aluetiedostot käännetään ja ladataan kerran, ja alueen versio on sovelluksen versio, päätös 7.12.2026.

Vaiheet tehdään tässä järjestyksessä. Jokaisesta vaiheesta kerrotaan, mitä tehdään, miksi, mihin standardeihin vaihe nojaa ja miksi nimistä ja rajapinnoista pidetään kiinni. Sana Oletus merkitsee kohtaa, jota ei ole pystytty tarkistamaan.

## 1. Lähdeaineistojen haku ja versiot

**Mitä tehdään.** Lähdekansio on sessiorepon `lahteet`, ja rajakansio on `lahteet/rajat`. Geofabrikin Suomen ote haetaan, kun vanha `geofabrik/finland-latest.osm.pbf` on poistettu. Rakennus lataa sen ja sen tarkistussummatiedoston ja keskeyttää, jos summa ei täsmää.

```sh
rm ../sujuvuusvilkku-sessio/lahteet/geofabrik/finland-latest.osm.pbf
df -h /System/Volumes/Data
```

Muut lähteet ovat valmiina kansiossa `lahteet/tieverkko-lahteet`. Digiroad on julkaisu 2/2026, R-irrotus, maakuntapaketit `UUSIMAA.zip`, `VARSINAIS-SUOMI.zip` ja Rovaniemelle `LAPPI.zip`. Taajama-alueet ovat Digiroadin WFS-tasolta `digiroad:dr_taajama_alueet` tiedostossa `taajama.json`. Helsingin kevyen liikenteen väylien leveydet ovat tiedostossa `helsinki-kevytliikenne.json`. Maanmittauslaitoksen maastotietokannan polut ja ajopolut haetaan alikomennolla `hae`, `tieverkko/src/hae.rs`, ympäristömuuttujalla `MML_BBOX` kansioon `mml`. Postinumerorajat ovat Tilastokeskuksen Paavo-aineistoa kansiossa `rajat/postinumerot`, ja kuntarajat kansiossa `rajat/kunnat`. Pohjakartan lähde on Protomapsin kooste 20261203.

**Päätetty 7.12.2026, toteutus kesken.** Lataus, tarkistussumma ja lähteiden haku siirtyvät Rust-ohjelmaan, ja Python-skriptit on poistettu: lähteiden luvun vastine on `tieverkko/src/lahteet.rs` ja haun alikomento `hae`, `tieverkko/src/hae.rs`. **Peruste.** Käyttäjä: "miksi siellä on lukeva python jäljellä?", "okei onko tuossa jotain järkeä vai onko se vain tavallinen tapa?" ja hae-lahteet.py:stä "siirrä". Maastotietokanta otetaan käyttöön myös Uudellamaalla ja Varsinais-Suomessa, käyttäjä "niin", kun puute oli mitattu vain Rovaniemellä. Keskeneräinen työ on Gitean haarassa rust-lahteet, commit 09c6f27. Avoimet kohdat: onko Digiroadin paketeilla suora latausosoite, ja nimetäänkö OSM-ote päivämäärällä, jota ehdotin 7.12.2026.

**Miksi.** Tieverkko on yhtä hyvä kuin sen lähteet. Jos ote on vanha, uusi katu puuttuu, eikä puhelin tunnista sillä kuljettua matkaa segmentiksi. Jos tarkistussumma jätetään katsomatta, katkennut lataus voi tuottaa tieverkon, josta puuttuu kokonaisia alueita, ja käyttäjä näkee tyhjää karttaa. Versioiden kirjaaminen kertoo jälkikäteen, minkä päivän datalla julkaisu tehtiin.

Käyttäjälle virhe näkyy viiveellä. Jos esimerkiksi Kuninkaantammeen alueelle 00430 on avattu uusi katu, jota otteessa ei vielä ole, puhelin liittää sillä kävellyn matkan lähimpään vanhaan katuun. Kartalla nopeus näkyy silloin kadulla, jota käyttäjä ei kulkenut, ja oikea katu jää harmaaksi koko sovellusversion ajan.

**Standardit.** OpenStreetMapin data on lisensoitu [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/) -lisenssillä, ja Geofabrik julkaisee otteen samalla lisenssillä ja tarkistussummatiedostolla, [Geofabrikin Suomen sivu](https://download.geofabrik.de/europe/finland/index.html). Tarkistussumma on MD5, [RFC 1321](https://www.rfc-editor.org/rfc/rfc1321). Digiroad, Helsingin aineisto, maastotietokanta ja Tilastokeskuksen rajat ovat [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) -lisenssillä. Rajat ovat GeoJSON-muodossa, [RFC 7946](https://www.rfc-editor.org/rfc/rfc7946). Otteen aikaleima luetaan pbf-tiedoston otsakkeen kentästä `osmosis_replication_timestamp` komennolla `osmium fileinfo`.

**Nimet ja rajapinnat.** Rust-ohjelma lukee lähteet kiinteistä poluista, kuten `geofabrik/finland-latest.osm.pbf` ja `tieverkko-lahteet/digiroad/*/*/DR_LINKKI.shp`. Jos kansio nimetään toisin, `tieverkko/src/lahteet.rs` ei löydä tiedostoja, ja Digiroadin taulu jää tyhjäksi. Silloin nopeusrajoitukset puuttuvat kaikilta segmenteiltä hiljaa, eikä virhettä näy ennen kuin kartta näyttää väärät värit. Rajatiedoston nimi alkaa postinumerolla ja väliviivalla, ja Rust-ohjelma etsii alueen rajan juuri tällä etuliitteellä. Rajatiedoston ominaisuudet `posti_alue` ja `kunta` ovat Paavo-aineiston kenttiä. Jos niitä muutetaan, pohjakarttojen rakennus ei löydä alueita, ja meta-taulun OSM-aikaleima saa väärän kunnan nimen. Maastotietokannan kenttä `mtk_id` on pysyvä tunniste, josta tie- ja solmutunnisteet johdetaan vaiheessa 2, joten aineisto haetaan aina samasta kokoelmasta `tieviiva`.

Esimerkiksi alueen 00430 rajatiedosto on `rajat/postinumerot/00430-Maununneva-Kuninkaantammi.geojson`, ja Rust-ohjelma löytää sen etuliitteellä `00430-`. Jos tiedosto nimettäisiin muotoon `Kuninkaantammi-00430.geojson`, ohjelma pysähtyisi virheeseen aluetta ei löytynyt, ja koko ajo keskeytyisi kaikkien alueiden osalta.

Sama koskee Digiroadia. Jos paketti `UUSIMAA.zip` puuttuisi kansiosta, alueen 00430 segmenteiltä puuttuisi nopeusrajoitus, ja rakennus menisi silti läpi ilman virhettä.

## 2. Tieverkon rakennus Rustilla

**Mitä tehdään.** Uudenmaan ja Varsinais-Suomen tieverkot rakennetaan yhdellä ajolla.

```sh
cd tieverkko
APP_VERSION_NAME=<versio> cargo run --release -- tieverkot ../../sujuvuusvilkku-sessio/lahteet ../../sujuvuusvilkku-sessio/lahteet/rajat ../alueet
```

Rakennus ei lataa lähteitä, vaan pysähtyy virheeseen ja listaa puuttuvat tiedostot, jos odotettua lähdedataa ei löydy. Puuttuvat lähteet haetaan ensin komennolla `cd tieverkko && DIGIROAD_PAKETIT=UUSIMAA cargo run --release -- hae LAHDEKANSIO --salli-lataus`. LAHDEKANSIO on lähteiden juuri, jossa ovat `geofabrik/` ja `tieverkko-lahteet/`.

Vaihe 1 on `tieverkko/src/lahteet.rs`. Se lukee lähteet muistissa olevaan DuckDB-kantaan, lisää maastotietokannan polut ja ajopolut OSM-teiksi ja kirjoittaa tauluun `lahde_meta` rivit `osm_base`, `area`, `digiroad` ja `mml`. Vaihe 2 on Rust-ohjelma kansiossa `tieverkko`. Se rakentaa koko alueen segmentit tietomallin säännöillä, harmonisoi kulkutieverkon kulkutaparyhmittäin, katkaisee taajaman yli 200 metrin segmentit noin 200 metrin välein ja katkaisee postinumeroalueen rajan ylittävän segmentin rajalla. Kukin osa tallentuu alueeseen, jonka sisällä sen keskipiste on. Ohjelma kirjoittaa jokaiselle alueelle tiedoston `<postinumero>-<sha256>-v<versio>.db`, versio ympäristömuuttujasta `APP_VERSION_NAME`, jossa on taulut `segment` ja `meta`. Kesto on noin 2,5 minuuttia ja muistia kuluu 4,8 gigatavua, mitattu 7.12.2026.

**Päätetty 7.12.2026, toteutus kesken.** Rust-ohjelma pitää DuckDB-kannan muistissa ilman tiedostoa `lahteet.duckdb`, ja rakennus käynnistyy yhdellä komennolla `cargo run --release`. Pientareen kävely vastaantulevan liikenteen puolella, tietomalli.md päätös 8.12.2026, ei ole vielä Rust-ohjelmassa. Liitoksen 8 metriä ja 30 astetta ovat tietomallin oletuksia, joita ei ole kalibroitu, issue 34.

**Miksi.** Puhelin tunnistaa kuljetun matkan segmenteiksi tämän tiedoston avulla. Ilman harmonisointia lyhyet palat pilkkoisivat matkan niin pieniksi, ettei keskinopeudesta tule luotettavaa. Ilman taajaman katkaisua pitkä katu näkyisi yhtenä värinä, vaikka ruuhka olisi vain sen toisessa päässä. Ilman rajakatkaisua sama segmentti olisi kahden alueen tiedostossa, ja nopeus näkyisi kahdesti. Kaikki alueet rakennetaan aina samalla ohjelmalla yhdellä ajolla, koska rajasolmut ja risteykset lasketaan koko verkosta. Meta-taulun lähdemaininta lasketaan tiedoston omista kohteista, päätös 7.12.2026, joten tiedosto ei väitä sisältävänsä aineistoa, jota siinä ei ole.

Esimerkiksi alueen 00430 tiedostossa on 9 394 segmenttiä, joista 435:llä on rajasolmu, mitattu sessiorepon tiedostosta 7.12.2026.

**Standardit.** Tiedosto on SQLite-tietokanta, [SQLite Database File Format](https://www.sqlite.org/fileformat.html). Geometria on little-endian Int32-lukuja kiintopisteenä 1e-7 astetta, sama tarkkuus kuin OSM:n solmuilla, [OSM Wiki, Node](https://wiki.openstreetmap.org/wiki/Node#Structure). Segmentin tagi tulee OSM:n `highway`-avaimesta, [OSM Wiki, Key:highway](https://wiki.openstreetmap.org/wiki/Key:highway). Rajasolmun ja taajaman välisolmun tunniste on BLAKE2b-tiiviste, [RFC 7693](https://www.rfc-editor.org/rfc/rfc7693). Lähdemaininnat noudattavat lisenssejä [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/) ja [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

**Nimet ja rajapinnat.** Puhelimen segment-taulu tallentaa kuljetut segmentit alku- ja loppusolmun tunnisteina. Jos tunnisteiden johtamistapa muuttuu, vanhat matkat eivät enää osu uuteen verkkoon, ja käyttäjän kertynyt sujuvuushistoria katoaa kartalta. Siksi OSM-solmut säilyttävät OSM-tunnisteensa. Rajasolmut ja taajaman välisolmut ovat negatiivisia, alle 2^48, ja ne johdetaan päätesolmuista ja koordinaatista, joten sama raja antaa saman tunnisteen joka rakennuksessa. Maastotietokannan tie on 10^15 + `mtk_id` ja uusi solmu 2 · 10^15 + `mtk_id` · 10^4 + pisteen järjestysnumero. Jos väli menisi päällekkäin OSM-tunnisteiden kanssa, kaksi eri paikkaa saisi saman solmun, ja reitti hyppäisi. Sarakkeet `start_node`, `end_node`, `geometry`, `tags` ja `nopeusrajoitus` ovat sovelluksen lukema rajapinta, ja nimen muutos kaataa tieverkon latauksen puhelimessa.

Alueen 00430 meta-taulun rivi `osm_base` on `{"Helsinki": "2026-12-04T21:21:30Z"}` ja rivi `polygon` on `00430.geojson`. Jos rivin avain muuttuisi, julkaisun kuvaus ja vianetsintä eivät enää löytäisi otteen päivää.

## 3. Pohjakarttojen rakennus

**Mitä tehdään.** Pohjakartat rakennetaan vain, kun Protomapsin kooste vaihtuu tai alueita tulee lisää. Alikomento ei käytä lähdekansiota.

```sh
cd tieverkko
APP_VERSION_NAME=<versio> cargo run --release -- pohjakartat ../../sujuvuusvilkku-sessio/lahteet/rajat ../alueet
```

Ohjelma kirjoittaa jokaisen alueen rajan omaksi GeoJSON-tiedostokseen ja ajaa jokaiselle alueelle komennon `pmtiles extract`, joka ottaa Protomapsin koosteesta jokaisen aluetta leikkaavan tiilen tasoilla 0–12. Valmis ote nimetään `<postinumero>-<sha256>-v<versio>.pmtiles`.

```sh
pmtiles extract https://build.protomaps.com/20261203.pmtiles alueet/00430.pmtiles --region=alueet/tyo/rajat/00430.geojson --maxzoom=12
```

Koosteen voi vaihtaa ympäristömuuttujalla `PROTOMAPS_URL` ja tason muuttujalla `MAXZOOM`. Uudenmaan ja Varsinais-Suomen 580 alueen pohjakartat ovat yhteensä 1,0 gigatavua, ja alueen 00430 pohjakartta on 2,4 megatavua.

**Päätetty 7.12.2026.** Pohjakartat tehdään Rust-ohjelmassa. **Peruste.** Käyttäjä: "toteuta 1-5", kohta 1.

**Miksi.** Pohjakartta on se kartta, jonka päälle sovellus piirtää segmenttien värit. Ilman sitä käyttäjä näkee värillisiä viivoja tyhjällä taustalla eikä tunnista katuja. Pohjakartta ei tule sovelluksen mukana, koska koko Suomen kartta olisi liian suuri puhelimeen, ja siksi se rajataan postinumeroalueittain. Taso 12 riittää, koska Protomapsin säännöt antavat asuinkaduille ja luokittelemattomille teille alimmaksi tasoksi 12, ja kartta suurentuu sen yli venyttämällä tason 12 tiiliä, päätös 5.12.2026. Jos tasoa nostettaisiin, tiedostot kasvaisivat moninkertaisiksi ilman, että käyttäjä näkisi lisää katuja.

Käyttäjälle puuttuva tai väärin rajattu pohjakartta näkyy niin, että alueen reunalla kartta loppuu kesken ja kadut katkeavat, vaikka segmenttien värit jatkuvat. Tämä hämää, koska käyttäjä ei tiedä, puuttuuko katu vai kartta. Koska tiilet ovat kokonaisia, alueen 00430 pohjakartassa on 19 tiiltä, ja tason 6 tiili kattaa Helsingin leveysasteella noin 311 kilometriä. Siksi pienellä zoomaustasolla naapurialueet näkyvät, vaikka niitä ei olisi ladattu.

**Standardit.** Tiedosto on PMTiles-arkisto, [PMTiles-määrittely versio 3](https://github.com/protomaps/PMTiles/blob/main/spec/v3/spec.md). Rajaus luetaan GeoJSON-tiedostosta, [RFC 7946](https://www.rfc-editor.org/rfc/rfc7946). Tasojen säännön lähde on Protomapsin [Roads.java](https://github.com/protomaps/basemaps/blob/main/tiles/src/main/java/com/protomaps/basemap/layers/Roads.java). Protomapsin kooste on OpenStreetMapin dataa, joten siihen pätee [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/).

**Nimet ja rajapinnat.** Rakennuksen tulos on `<postinumero>-<sha256>-v<versio>.pmtiles`, ja sama nimi on julkaisun liitteen nimi, päätös 8.12.2026 julkaisu.md:ssä. Sovellus valitsee liitteen releasen liitelistasta etuliitteen `<postinumero>-` ja loppuosan `-v<versio>.pmtiles` perusteella, joten jos nimestä puuttuisi versio tai postinumero, puhelin ei löytäisi tiedostoa, eikä kartta näkyisi alueella lainkaan. Pohjakartan ja tieverkon postinumeron pitää olla sama, koska sovellus lataa alueelle molemmat ja pitää alueen puuttuvana, jos toinen puuttuu. Koosteen päivä kirjataan, koska kaksi eri koosteesta rakennettua naapurialuetta voisivat näyttää rajalla eri katuja.

Esimerkiksi alueen 00430 pohjakartta on julkaisussa ja puhelimessa `00430-<sha256>-v0.1.0.pmtiles`, puhelimessa kansiossa `alueet`. Kaikki kolme nimeä sisältävät saman viisinumeroisen postinumeron, ja juuri se yhdistää rajan, pohjakartan ja tieverkon toisiinsa. Jos jokin vaihe pudottaisi etunollan ja kirjoittaisi `430.pmtiles`, sovelluksen nimisääntö hylkäisi tiedoston, ja alue näkyisi aina puuttuvana.

Pohjakartan tasoraja koskee myös tiedostokokoa, jonka käyttäjä lataa mobiiliverkossa. Alueen 00430 pohjakartta on 2,4 megatavua, ja kaikki valitut alueet ladataan kerralla, kun valinta tallennetaan.

## 4. Tarkistukset ennen julkaisua

**Mitä tehdään.** Ensin tarkistetaan, että kaikki tiedostoihin vaikuttavat korjaukset ovat rakennukseen käytetyssä commitissa, päätös 7.12.2026. Avoimet haarat, joissa on muutoksia kansioon `tieverkko`, katsotaan ennen rakennusta.

```sh
git branch -a --no-merged HEAD
git log --oneline HEAD..origin/<haara> -- tieverkko scripts
```

Sitten jokaisesta tieverkosta lasketaan päällekkäiset segmentit, samaan solmuun palaavat segmentit eli silmukat, taajaman yli 200 metrin segmentit ja rajasolmullisten segmenttien määrä. Edellisen julkaisun tulokset ovat sessiorepon tiedostoissa `lahteet/alueet/uusimaa-vs-tarkistus.txt` ja `lahteet/alueet/rovaniemi-tarkistus.txt`. Oletus: näiden lukujen laskentaskripti ei ole sovellusrepossa, joten tarkistuksen komento kirjataan, kun skripti lisätään. Lopuksi ajetaan yksikkötestit uudella tieverkolla.

```sh
cd tieverkko && cargo run --release -- tarkista ../alueet
npm run network
npm test
```

**Päätetty 7.12.2026, toteutus kesken.** Tarkistukset ja vertailu tulevat Rust-ohjelman alikomennoiksi, käyttäjä "toteuta 1-5", kohdat 2 ja 3. Vertailun tulos on pelkkä taulukko. **Peruste.** Käyttäjä: "niin se on käyttäjää varten, mutta ei näillä sovelluksilla ole käyttäjää". `scripts/vertaa-gps.mts` poistuu. **Peruste.** Käyttäjä: "ei se toimi. koska meidän tieverkot ei ole toimineet clientillä. sen voi poistaa". Alikomento vertaa poistettiin 8.12.2026, koska hyväksyntä tehdään käyttäjän hyväksyntätestissä eikä regressiovertailulla, käyttäjä "toteuta muut ehdotukset". Avoin kohta: millä tieverkko hyväksytään, katso sessiorepon loydokset/tieverkon-muodostus/kayttotapaukset.md.

**Miksi.** Tieverkot käännettiin 7.12.2026 uudelleen kahden metatietovirheen takia, koska korjaus ei ollut mukana. Korjausten tarkistus estää saman. Päällekkäinen segmentti näyttäisi saman kadun kahdesti ja jakaisi matkan kahdelle riville. Silmukka saa saman alku- ja loppusolmun, jolloin solmupari ei yksilöi segmenttiä ja nopeus piirtyy väärään paikkaan. Taajaman yli 200 metrin segmentti piilottaa ruuhkan. Vertailu näyttää, muuttuiko segmenttimäärä selittämättä. Yksikkötestit löysivät 7.12.2026 virheen, jota vertailu vanhaan ei löytänyt, koska molemmissa oli sama virhe.

Sessiorepon tarkistustiedostoissa jokaisesta alueesta on yksi rivi, esimerkiksi `00430.db 9394 päällekkäisiä 0 silmukoita 0 taajama>200m 0 rajasolmullisia 435 pisin taajama 199.6`. Ehdot ovat seuraavat. Päällekkäisiä on nolla, eli kahdella saman kulkutavan rivillä ei ole samaa alku- ja loppusolmua. Silmukoita on nolla, eli yksikään segmentti ei ala ja pääty samaan solmuun. Taajaman yli 200 metrin segmenttejä on nolla, ja pisin taajamasegmentti on alle 200 metriä. Rajasolmullisten segmenttien määrä raportoidaan, ja Uudenmaan ja Varsinais-Suomen yhteenvedossa niitä oli 164 437 ja segmenttejä 2 895 561. Rovaniemellä vastakkaisten suuntien taajamaketjuissa eri välisolmuja on nolla. Korjausten tarkistukselle on konkreettinen esimerkki. Alueen 00430 nykyisessä tiedostossa on meta-rivi `mml`, vaikka alueella ei ole maastotietokannan kohteita, koska haaran issue53 korjaus ei ollut mukana.

**Standardit.** Raportit noudattavat epistemic-answer-protocolia. Väite merkitään mitatuksi, lähteestä otetuksi tai oletukseksi, ja jokaisesta segmenttierosta nimetään segmentti, syy ja koodirivi. Tarkistukset nojaavat tietomallin sääntöihin, eivät ulkoiseen standardiin.

**Nimet ja rajapinnat.** Vertailu yhdistää tiedostot postinumerosta. Jos postinumero puuttuisi nimestä, vertailu näyttäisi jokaisen alueen kadonneen tai ilmestyneen, ja todellinen ero hukkuisi. Rajasolmujen määrä on hyvä tarkistusluku juuri siksi, että tunnisteet ovat negatiivisia ja pysyviä. Jos negatiivinen tunnistetila muuttuisi, rajasolmullisten määrä muuttuisi, ja naapurialueiden segmentit eivät enää liittyisi toisiinsa puhelimessa.

Jos tarkistusrivin muoto muuttuisi, rivejä ei voisi enää verrata edelliseen julkaisuun. Muoto pidetään samana, jotta esimerkiksi alueen 00430 rajasolmullisten määrää 435 voi verrata suoraan seuraavaan rakennukseen.

## 5. Nimeäminen ja tallennus sessiorepoon ja Giteaan

**Mitä tehdään.** Valmiit tiedostot kopioidaan Gitean sessiorepoon kansioihin `lahteet/alueet/tieverkot` ja `lahteet/alueet/pohjakartat`, ja kansion `README.md` päivitetään. Siinä kerrotaan sovellusrepon commit, OSM-otteen aikaleima, Digiroadin julkaisu, Protomapsin kooste, segmenttimäärät, koot ja tarkistusten tulokset. Tarkistusten tulostiedostot tallennetaan samaan kansioon.

```sh
cp alueet/*.db ../sujuvuusvilkku-sessio/lahteet/alueet/tieverkot/
cd ../sujuvuusvilkku-sessio
git status --short lahteet/alueet
git add lahteet/alueet && git commit -m "Tieverkot sovellusversiolle <versio>" && git push origin
```

Sessiorepossa tiedoston nimi on sama kuin julkaisussa, pelkkä postinumero, esimerkiksi `00100.db`. Alueen nimi on rajatiedoston nimessä ja tiedoston meta-taulun rivillä `polygon`. Ennen commitia tarkistetaan jokainen poistorivi komennon `git status` tulosteesta, ja vaiheistus ja commit tehdään aina samassa komennossa, koska kansiossa voi työskennellä useampi sessio.

**Miksi.** Gitea säilyttää rakennuksen tuotteet, joten julkaisua voi verrata seuraavaan. Ilman tallennusta seuraava vertailu vaiheessa 4 jäisi ilman vanhaa kansiota, ja selittämätön segmenttiero jäisi huomaamatta. Gitea on samalla levyllä kuin työkopio, joten se ei ole varmuuskopio.

Käyttäjälle puuttuva tallennus näkyy vasta seuraavassa versiossa. Jos uusi rakennus kadottaa esimerkiksi Kuninkaantien kävelysegmentit, vertailu vanhaan kansioon näyttäisi alueen 00430 kävelyrivien määrän laskeneen. Ilman vanhaa kansiota ero jäisi huomaamatta, ja käyttäjän kävelyt kadulla lakkaisivat näkymästä kartalla ilman, että kukaan tietäisi syytä tai korjaisi sitä. Gitea on myös ainoa tallennuspaikka, josta julkaistun version tiedostot saa takaisin, jos julkaisu pitää tehdä uudelleen samasta rakennuksesta.

**Standardit.** Isot tiedostot tallentuvat Git LFS:n kautta. Oletus: tarkka LFS-sääntö on sessiorepon asetuksissa, eikä sitä ole tarkistettu tätä ohjetta varten. Sessiorepon push-tarkistus vaatii frontmatterin jokaiseen Markdown-tiedostoon.

**Nimet ja rajapinnat.** Sessiorepon nimi ja julkaisun nimi ovat sama `<postinumero>-<sha256>-v<versio>.db`, joten rakennuksen tuloksen voi ladata julkaisuun sellaisenaan. Käsin nimeäminen rikkoisi tiivisteen ja tiedoston vastaavuuden. README:n aikaleima ja commit ovat ainoa paikka, josta jälkikäteen näkee, millä koodilla julkaisu tehtiin, koska meta-taulu kertoo datan päivän mutta ei commitia.

Esimerkiksi alueen 00430 tieverkko on 1 044 480 tavua. Kun se ladataan julkaisuun sellaisenaan, koon pitää pysyä samana, ja sama koko näkyy julkaisun liitteen tiedoissa vaiheessa 8. Kansion README kertoo esimerkiksi, että kaikki 627 aluetta rakennettiin 7.12.2026 haaran rovaniemi commitista 5be0789. Jos commit puuttuisi, seuraava rakentaja ei tietäisi, oliko rajasolmukorjaus mukana, ja joutuisi rakentamaan ja vertaamaan kaiken uudelleen. Nimen pitää aina alkaa viisinumeroisella postinumerolla ja päättyä versioon ja päätteeseen, koska sovellus valitsee liitteen niiden perusteella.

Sessiorepon kansioiden nimet ovat myös rajapinta. Vertailuskriptit, siivousohje ja koordinaattorin lataus olettavat polut `lahteet/alueet/tieverkot` ja `lahteet/alueet/pohjakartat`. Jos kansio nimettäisiin esimerkiksi päivämäärän mukaan muotoon `lahteet/alueet-20261207`, siivousohje ei enää tunnistaisi sitä säilytettäväksi syötteeksi, ja edellinen julkaisu voisi kadota juuri ennen kuin sitä tarvitaan vertailuun.

## 6. Lataus GitHub Releaseen

**Mitä tehdään.** Koordinaattori tekee jokaista sovellusversiota varten 20 julkaisua, `tieverkot-v<versio>-<0–9>` ja `pohjakartat-v<versio>-<0–9>`, joissa viimeinen numero on postinumeron ensimmäinen numero, ehdotus 15 hyväksytty 8.12.2026. Versio on sovelluksen versio ilman v-kirjainta, esimerkiksi `0.1.0` tai `0.1.0-testi.5`. Liitteet ovat rakennuksen nimillä `<postinumero>-<sha256>-v<versio>.db` ja `.pmtiles`, päätös 8.12.2026 julkaisu.md:ssä. Lataus tehdään yksi tiedosto kerrallaan skriptillä, joka luo julkaisun luonnoksena, ohittaa jo ladatut liitteet, yrittää epäonnistunutta latausta uudelleen 90 sekunnin välein ja julkaisee luonnoksen vasta, kun liitteitä on yhtä monta kuin paikallisia tiedostoja.

```sh
gh auth switch -u jaakkokorhonen
for n in 0 1 2 3 4 5 6 7 8 9; do
  NOTES="Aluetiedostot sovellusversiolle <versio>. ..." lataa_release.sh tieverkot-v<versio>-$n ../sujuvuusvilkku-sessio/lahteet/alueet/tieverkot "$n*.db"
  NOTES="Aluetiedostot sovellusversiolle <versio>. ..." lataa_release.sh pohjakartat-v<versio>-$n ../sujuvuusvilkku-sessio/lahteet/alueet/pohjakartat "$n*.pmtiles"
done
```

Julkaisun kuvaukseen kirjoitetaan lähdemaininnat ja OSM-otteen aikaleima. OpenStreetMap ODbL, Digiroad CC BY 4.0 muodossa "Source: Fintraffic, digitraffic.fi, license CC 4.0 BY", Helsingin kaupunki CC BY 4.0, Tilastokeskus CC BY 4.0 ja tieverkoissa Maanmittauslaitoksen maastotietokanta CC BY 4.0. Lopuksi jokaisen liitteen koko verrataan paikalliseen tiedostoon.

**Miksi.** Puhelin lataa alueet juuri näistä julkaisuista. Jos julkaisu puuttuu, kun sovellusversio jaetaan, puhelin ei saa uuden version tiedostoja ja jää vanhoihin. Uusi käyttäjä ei saa karttaa lainkaan. Lataus tehdään yksi kerrallaan, koska GitHubin latausraja on kaikille sessioille yhteinen. Kahdeksan rinnakkaista latausta kaatoi 7.12.2026 noin 140 latausta, ja tahti asettuu noin 18 tiedostoon minuutissa. Ennen latausta varmistetaan koordinaattorilta, ettei kukaan muu lataa samaan julkaisuun. Luonnos estää puhelinta näkemästä puolivalmista julkaisua.

Käyttäjälle keskeneräinen julkaisu näkyy satunnaisina aukkoina. Jos 580 tiedostosta 440 ehti perille, osa käyttäjistä saa uuden version tiedostot ja osa jää vanhoihin, ja naapurialueiden rajalla segmentit voivat liittyä eri versioihin. Siksi luonnos julkaistaan vasta, kun liitteitä on yhtä monta kuin paikallisia tiedostoja.

**Standardit.** Yhteen julkaisuun mahtuu enintään 1000 liitettä, ja jokaisen tiedoston pitää olla alle 2 gibitavua, [GitHubin ohje](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases). Kaikille 3018 postinumeroalueelle tulee yli 6000 tiedostoa, joten tieverkot ja pohjakartat ovat eri julkaisuissa ja jaettu postinumeron ensimmäisen numeron mukaan. Suurin ryhmä on 9 eli 425 aluetta, laskettu 8.12.2026 sessiorepon kansiosta `lahteet/rajat/postinumerot`. Sisältöä luovia pyyntöjä rajoitetaan minuutti- ja tuntikohtaisesti, [GitHubin rajat](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api). Oletus: liitteiden lataus lasketaan näihin rajoihin. Versio noudattaa [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html) -määrittelyä, ja testiversiot ovat sen esiversioita. Lähdemaininnat noudattavat lisenssejä [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/) ja [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

**Nimet ja rajapinnat.** Sovellus hakee liitelistan osoitteesta `https://api.github.com/repos/jaakkokorhonen/sujuvuusvilkku/releases/tags/tieverkot-v0.1.0-0` alueelle, jonka postinumero alkaa nollalla. Sovellus päättelee releasen postinumerosta ja hakee vain sen liitelistan. Jos julkaisun nimi olisi esimerkiksi `tieverkot-20261206`, kuten kerran vahingossa ehdotettiin, haku palauttaisi virheen, ja puhelin jäisi vanhoihin tiedostoihin. Jos versioon jäisi v-kirjain kahdesti, sama virhe toistuisi jokaisella alueella. Julkaisun nimi otetaan speksistä, ei vanhasta koodista.

Esimerkiksi alueen 00430 tieverkko versiolle 0.1.0 on releasen `tieverkot-v0.1.0-0` liite, jonka nimi alkaa `00430-` ja päättyy `-v0.1.0.db`, ja pohjakartta on vastaava releasessa `pohjakartat-v0.1.0-0` päätteellä `.pmtiles`.

Lähdemaininta kuvauksessa on lisenssiehto, ei koriste. Jos Digiroadin maininta puuttuisi, tiedostojen jakaminen rikkoisi CC BY 4.0 -lisenssin nimeämisehtoa, ja jos OpenStreetMapin maininta puuttuisi, ODbL:n ehtoa. Maininnat ovat kiinteitä ja samat kaikissa julkaisuissa, päätös 7.12.2026.

## 7. Sovelluksen tagi, julkaisuajo ja alueiden lataus puhelimeen

**Mitä tehdään.** Kun kaikki 20 aluejulkaisua ovat valmiita, koordinaattori tekee sovelluksen versiotagin `main`-haaraan, esimerkiksi `v0.1.0` tai testiversiolle `v0.1.0-testi.N`. Jatkuva tarkistus on ajettu jo pull requestissa. Tagi käynnistää työnkulun `.github/workflows/release.yml`, joka johtaa versionimen tagista ilman v-kirjainta ja antaa sen web-käännökselle muuttujassa `VITE_APP_VERSION`. Työnkulku kääntää Android-paketit ja kirjoittaa julkaisun kuvaukseen, mistä aluejulkaisuista alueet ladataan, ja kiinteät lähdemaininnat.

```sh
git tag v0.1.0-testi.N <commit>
git push https://github.com/jaakkokorhonen/sujuvuusvilkku.git v0.1.0-testi.N
gh run watch --repo jaakkokorhonen/sujuvuusvilkku
```

Puhelimessa `app/alueet.ts` lukee version käännöksestä. Kun käyttäjä tallentaa postinumerovalinnan, puhelin lataa valitut alueet, joilta puuttuu nykyisen version tiedosto. Tallennuksen aikana kulkutavan vaihto ja alueen rajalle päättyvä segmentti lataavat nykyisen alueen ja alle kilometrin päässä olevat alueet. Lataus menee ensin nimeen, joka päättyy `.osa`, ja saa lopullisen nimen vasta onnistuneen latauksen jälkeen. Sen jälkeen alueen vanha versio poistetaan.

**Avoin kohta.** Sovelluksen käyttötapaus Alueiden päivitys sanoo, että alueen versio on sama kuin sen sovelluksen versio, jonka mukana ne on julkaistu ja testattu. Tässä ohjeessa ei ole vaihetta, jossa aluetiedostot testataan sovellusversion kanssa ennen tagia.

**Miksi.** Aluetiedostot julkaistaan ennen tagia, koska julkaistu sovellus alkaa heti ladata oman versionsa tiedostoja. Jos tagi tehtäisiin ensin, puhelimet saisivat latausvirheen ja jäisivät vanhoihin tiedostoihin, ja uusi asennus jäisi ilman karttaa. Väliaikainen nimi estää keskeytynyttä latausta näyttämästä valmiilta. Vanha tiedosto pysyy käytössä, kunnes uusi on ehjänä perillä, joten kartta ei katoa huonon yhteyden takia.

Esimerkiksi käyttäjä, jonka sovellus päivittyy versioon 0.1.0 Kuninkaantammessa, saa alueen 00430 uudet tiedostot vasta, kun tallennus on käynnissä ja hän vaihtaa kulkutapaa tai ylittää alueen rajan, tai kun hän tallentaa postinumerovalinnan. Sovelluksen avaus ei lataa mitään. Jos tiedostoa ei ole julkaisussa, vanha tiedosto pysyy käytössä, ja käyttäjä näkee edellisen version tieverkon ilman virheilmoitusta.

**Standardit.** Versio noudattaa [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html) -määrittelyä. Tagi ilman väliviivaa on varsinainen julkaisu, ja se vaatii julkaisuavaimen. Julkaisun liitteiden rajat ovat [GitHubin ohjeessa](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases).

**Nimet ja rajapinnat.** Puhelin tallentaa tiedoston release-nimellään kansioon `alueet`, esimerkiksi `alueet/<postinumero>-<sha256>-v<versio>.db`. Sovellus tunnistaa tiedostot säännöllisellä lausekkeella, joka vaatii viisinumeroisen postinumeron, tiivisteen, v-kirjaimen ja päätteen, ja tunnistaa myös aiemman muodon `<postinumero>-tieverkot-v<versio>.db`. Jos muoto muuttuisi, sovellus ei tunnistaisi jo ladattuja tiedostoja, latasi kaikki alueet uudelleen ja jätti vanhat tiedostot viemään tilaa. Sovellus vertaa tiedostonimen versiota omaan versioonsa merkkijonona. Jos tagin ja aluejulkaisun versiot eroaisivat yhdenkin merkin verran, puhelin pitäisi kaikkia alueita vanhoina ja yrittäisi ladata ne joka kerta turhaan.

Esimerkiksi tagi `v0.1.0` antaa versionimen `0.1.0`, ja puhelimen tiedosto on `alueet/00430-<sha256>-v0.1.0.db`. Kesken latauksen nimen perään tulee `.osa`. Ennen versiointia ladattu tiedosto `alueet/00430.db` tunnistetaan versiottomaksi ja korvataan. Testitagi `v0.1.0-testi.3` antaa nimen `00430-<sha256>-v0.1.0-testi.3.db`, joten testiversion ja varsinaisen version tiedostot eivät sekoitu.

Versionimi kulkee tagista käännökseen yhtä reittiä. Jos joku kääntäisi sovelluksen ilman muuttujaa `VITE_APP_VERSION`, versio olisi `0.1.0-dev`, ja puhelin yrittäisi ladata julkaisusta `tieverkot-v0.1.0-dev-0`, jota ei ole. Siksi puhelimeen asennetaan vain julkaisutyönkulun tekemä paketti.

## 8. Jälkitarkistus ja siivous

**Mitä tehdään.** Julkaisuajon tulos luetaan, ja aluejulkaisuista tarkistetaan liitteiden määrä ja että jokainen liite latautuu oikealla nimellä. Jokaisen liitteen koko verrataan paikalliseen tiedostoon.

```sh
gh run list --repo jaakkokorhonen/sujuvuusvilkku --limit 1
for laji in tieverkot pohjakartat; do for n in 0 1 2 3 4 5 6 7 8 9; do
  gh release view $laji-v<versio>-$n -R jaakkokorhonen/sujuvuusvilkku --json assets -q '.assets[]|"\(.name) \(.size)"' >> koot.txt
done; done
wc -l koot.txt
curl -fIL https://github.com/jaakkokorhonen/sujuvuusvilkku/releases/download/tieverkot-v<versio>-0/00430-<sha256>-v<versio>.db
```

Puhelimessa tarkistetaan, että uuden version tiedosto ilmestyy kansioon `alueet` ja vanha poistuu, kun käyttäjä tallentaa. Puhelimeen asennetaan vain julkaisutyönkulun tekemä paketti. Lopuksi siivotaan levy sessiorepon ohjeen `loydokset/siivous/ohje.md` mukaan. Työkansio `alueet/tyo`, kansio `julkaisu` ja `lahteet.duckdb` ovat uudelleen tuotettavissa, joten ne poistetaan. Uudelleen ladattavat lähteet, kuten Digiroadin purut ja Geofabrikin pbf, poistetaan levyltä ja Giteasta, koska seuraava julkaisu tuotetaan uusimmasta lähteestä. Harvoin muuttuvan lähteen, kuten Digiroadin julkaisun tai postinumeroalueiden, voi säilyttää Giteassa, mutta se on taktinen valinta. Ennen poistoa jokaisen lähteen lähdeviittaus ja käytetyn tiedoston tiiviste kirjataan, jotta tiedetään, millä tiedostoilla julkaisu käännettiin. Opit kirjataan sessiorepon tiedostoon `lessons-learned.md`.

```sh
df -h /System/Volumes/Data
rm -rf alueet/tyo julkaisu
```

**Miksi.** Yksi puuttuva tai katkennut liite tarkoittaa, että sen alueen käyttäjät jäävät vanhaan tiedostoon tai kokonaan ilman karttaa, eikä virhe näy muualla kuin heidän puhelimessaan. Kokovertailu löytää katkenneen latauksen ilman uutta latausta. Siivous on tarpeen, koska yksi rakennus vie noin 4 gigatavua, ja täysi levy kaataa seuraavan rakennuksen kesken. Lähdeviittaus ja tiiviste kertovat, mistä tiedostoista julkaisu käännettiin, vaikka tiedostoa ei säilytetä.

Esimerkiksi jos alueen 00430 liite olisi katkennut ja sen koko olisi 600 000 tavua 1 044 480 tavun sijaan, puhelin lataisi sen onnistuneesti, nimeäisi sen lopulliseksi ja poistaisi vanhan ehjän tiedoston. Sen jälkeen tieverkko ei avautuisi, ja Kuninkaantammen käyttäjän matkat jäisivät tunnistamatta siihen asti, kunnes seuraava sovellusversio tuo uuden tiedoston. Lataus ei tarkista sisältöä, joten kokovertailu on ainoa este tälle. Siivouksen virhe näkyy toisin. Jos lähde poistetaan ennen kuin sen lähdeviittaus ja tiiviste on kirjattu, jälkikäteen ei tiedetä, millä tiedostolla julkaisu käännettiin.

**Standardit.** Liitteiden määrä ja koko tarkistetaan [GitHubin julkaisujen](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases) tiedoista. Muuta ulkoista standardia tämä vaihe ei käytä.

**Nimet ja rajapinnat.** Jälkitarkistus käyttää samaa osoitetta kuin puhelin, joten se todentaa juuri sen rajapinnan, josta sovellus riippuu. Jos tarkistuksessa käytettäisiin eri nimeä kuin sovelluksessa, tarkistus voisi mennä läpi, vaikka jokainen puhelin saisi virheen. Siivouksessa kansioiden nimet luetaan ohjeesta eikä muistista, koska Gitean työkopion tai sen haarojen poisto voisi kadottaa aineiston, jota ei saa uudelleen.

Esimerkiksi tarkistuksen tulosteessa rivi `00430-<sha256>-v<versio>.db 1044480` vastaa sessiorepon tiedoston kokoa. Jos liitteen nimestä puuttuisi versio, tarkistus löytäisi tiedoston, mutta puhelin ei, koska puhelin vaatii loppuosan `-v<versio>.db`.

Siivousohjeen mukaan kloonin jokaisen paikallisen haaran commit tarkistetaan Gitean repositoriosta komennolla `git branch --contains` ennen kloonin poistoa, koska haarojen nimet voivat erota. Tiedostokopio todennetaan tarkistussummalla ennen alkuperäisen poistoa. Muuten esimerkiksi rakennuksessa käytetty commit voisi kadota, eikä julkaisua voisi enää toistaa samasta koodista. Vapaa tila luetaan sekä ennen siivousta että sen jälkeen, jotta tiedetään, riittääkö levy seuraavaan rakennukseen.
