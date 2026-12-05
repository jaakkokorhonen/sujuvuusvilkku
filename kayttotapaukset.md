# Sujuvuusvilkku

**Päätös 4.12.2026.** Sovelluksen scope on pyöräilyn, kävelyn ja autoilun sujuvuus omista matkoista suoraan puhelimessa paikallisesti, ja nopeudet lasketaan OSM-tieosuuksittain. Scope ei ole vain pyöräily.

Sovellus toimii kokonaan puhelimessa ilman omaa palvelinta. Sujuvuus lasketaan vain käyttäjän omista matkoista, kullekin kulkutavalle erikseen. Lähtökohta on okffi:n sujuvuusnavigaattori ja sen katselmointi: https://claude.ai/artifact/RZFPPcBw56uXAEUqp5AnTp

## Vahvistetut käyttötapaukset

**Päätös 4.12.2026.** Alkuperäinen käyttötapausten lista on vahvistettu. **Päätös 4.12.2026.** Reittiehdotus poistetaan. **Peruste.** Reititystä ei tarvita, joten sovellus ei hae eikä ehdota reittejä.

**Päätös 4.12.2026.** Matkoja ei tallenneta, vaan tallennetaan vain tunnistetut pätkät. Tallennus voi olla koko ajan päällä vaikka useita kuukausia sen jälkeen, kun käyttäjä on sen kerran kytkenyt päälle. Siksi aiempi käyttötapaus omien matkojen selaamisesta on poistettu.

1. **Tallennus.** Käyttäjä valitsee kulkutavan, joka on kävely, pyöräily tai autoilu, ja kytkee tallennuksen kerran päälle. Tallennus pysyy päällä, myös sovelluksen uudelleenkäynnistyksen yli, kunnes käyttäjä kytkee sen pois. Puhelin seuraa sijaintia myös näytön ollessa lukittuna, ja tunnistetut segmentit tallentuvat. Reittiä tai matkoja ei tallenneta. GPS-pisteiden raakadatan tallennus päätettiin 5.12.2026, katso Päätetyt valinnat. **Päätös 4.12.2026.** Tallennetaan tunnistetut pätkät, ja se on speksattu tuote. Matkaa ei tallenneta.
2. **Nopeusraja.** Tallennetaan vain segmentit, joiden nopeus on vähintään 3 km/h. Hitaammin kuljettua segmenttiä ei tallenneta. **Päätös 4.12.2026.** Kotipiha ei tallennu. **Peruste.** Siinä ei ole OSM-tietä, ja kaksi tuntia kotona on alle 3 km/h.
3. **Oma sujuvuuskartta.** Kaikkien tallennettujen segmenttien keskinopeudet segmenteittäin samalla kartalla kaikilta kulkutavoilta. Nopeudet ryhmitellään ja piirretään segmentin eli kahden risteyksen välisen tien osan mukaan, kuten maas-server ryhmitteli nopeudet tallennetun osuuden geometrian mukaan, eikä koko OSM-tien mukaan. **Päätös 4.12.2026.** Näytetään itsellä oleva data kaikista liikkumistavoista. Kulkutavat erottuvat viivatyylistä, ja kunkin kulkutavan nopeudet lasketaan erikseen. Muiden ihmisten dataa ei näytetä. Esimerkki: Mannerheimintien osuus, jolla on ajettu 40 kertaa ja keskinopeus on 14 km/h.
4. **Datan poisto.** Käyttäjä poistaa kaiken tallennetun datan. Dataa ei viedä sovelluksesta. **Päätös 4.12.2026.** Dataa ei viedä sovelluksesta. **Peruste.** Data kerätään puhelimen GPS-sensorilla.

## Osuuksien muodostus segmenteistä

**Päätös 4.12.2026.** Sovellus ei käytä reititystä. Alkuperäisessä sovelluksessa kulku.js laski osuudet suunnitellun reitin solmujen väleinä. Reitin tilalle tulevat OSM-segmentit. Malli syntyi keskustelussa käyttäjän ehdotuksista:

- Voidaan tunnistaa, minkä OSM-objektin päällä ollaan, siinä missä voitiin tunnistaa, että ollaan reitillä.
- Voidaan odottaa, minkä OSM-objektin päälle käyttäjä seuraavaksi menee.
- Kysymys oli, tarvitseeko tieosuutta päättää ennen kuin sen päätepiste on ohitettu.
- Aloitustieosuuden jättäminen nauhoittamatta on hyödyllistä, koska silloin lähtijän kotia tai muuta yksityistä paikkaa ei kerätä turhaan.
- Myös loppu jätetään tallentamatta.
- OSM sisältää yleensä myös puistojen polut.
- Jalkakäytävä on myös tieosuus, ja sille kertyy eri nopeus.
- Lyhyet tieosuudet jätetään pois sujuvuuskartasta.

**Päätös 5.12.2026.** Mallia tarkennetaan seuraavasti.

- Risteyksestä valitaan GPS-dataa lähinnä oleva tienpätkä, ja jos niitä on useampi, valitaan se, jonka lähellä on enemmän pisteitä. Kun tienpätkä loppuu, johon siihen mennessä nauhoitetut pisteet sopivat parhaiten, odotetaan vielä kolme pistettä ja sitten tienpätkä tallennetaan nopeuksineen tietokantaan.
- Kun seurataan yhtä tienpätkää, sitä voidaan verrata toiseen ja päättää, kumpaa ollaan seuraamassa.
- Pisteet ovat risteyksen kohdalla muistissa.
- Vertailtavalle tienpätkälle ei tarvitse syöttää pisteitä. Pisteet syötetään, kun yksi kuvio on valikoitunut seurattavaksi ja sen pää on ylitetty.

Malli:

1. **Aloitus.** Ensimmäisen pisteen kohdalla otetaan sitä lähin risteys. Erillistä aloitushakua tai etäisyysrajaa ei ole. Kotiovi ei ole risteys, koska sitä käyttää vain yksi tie, joten kotipihasta ei tallennu mitään.
2. **Seurattava segmentti.** Segmentti on tieverkon osa risteyssolmusta seuraavaan, katso kohta 5 ja [tietomalli.md](tietomalli.md). Kustakin pisteestä katsotaan, mikä risteyksestä lähtevä segmentti on sitä lähinnä. Seurattavana on segmentti, jota lähimpänä on eniten risteyksen jälkeisiä pisteitä, joten seurattava voi vaihtua.
3. **Pään ylitys.** Vain seurattavan segmentin päätesolmulle on kulku.js:n tasoitin ja ohitusarvio. Kun seurattava vaihtuu, uuden päätesolmun tasoittimelle syötetään muistissa olevat pisteet. Muisti on kulku.js:n: pisteet 25 sekunnin ajalta ennen risteyksen ohitusaikaa ja kaikki sen jälkeiset.
4. **Ohitusajat kulku.js:llä.** Kun seurattavan segmentin pää on ylitetty, segmentti annetaan kulku.js:n segment analystille reitiksi ja sille syötetään muistissa olevat pisteet. Vertailtaville segmenteille ei syötetä pisteitä kulku.js:lle.
5. **Tallennus.** Kun seurattavan segmentin pää on ylitetty, odotetaan vielä kolme pistettä ja lisätään segmentti nopeuksineen jaksoon. Sen päätepiste on seuraava risteys. Nopeus lasketaan kulku.js:n tapaan: segment analyst antaa segmentille keskinopeuden, ja se tallennetaan sellaisenaan. **Päätös 5.12.2026.** Nopeus lasketaan kulku.js:n tapaan. Jakson rivi on yksi kulku.js:n segmentti eli tieverkon osa risteyssolmusta seuraavaan. Segmentti ei perustu OSM-wayhin, koska way voi jatkua risteyksen yli, vaan se määräytyy alku- ja loppusolmustaan. Puhelimen tietokannan taulu on `segment` ja sen sarakkeet `start_node`, `end_node`, `end_timestamp`, `average_speed` ja `mode`. **Päätös 5.12.2026.** Tienpätkämalli ei perustu way-elementtiin vaan pilkottuun tienpätkään, joka määräytyy alkusolmun ja loppusolmun välillä, ja sen nimi on segment. Taulu on segment (start_node, end_node, end_timestamp, average_speed, mode). Kulkutavan arvot ovat OpenTripPlannerin nimet pienillä kirjaimilla: `walk`, `bicycle` ja `car`.
6. **Loppu.** Viimeistä risteystä seuraava segmentti ei valmistu, joten siitä ei tallennu mitään. Keskeneräisen jakson valmistuneet segmentit tallennetaan, kun tallennus lopetetaan tai kulkutapa vaihdetaan, jos jakso kesti vähintään 6 sekuntia. **Päätös 5.12.2026.** Hylkäystilanteessa ajetaan edellisen jakson tallentamisen toiminnallisuus. Kun Android sulkee sovelluksen taustalla, keskeneräinen jakso häviää, koska sulkemisen yhteydessä koodia ei ajeta.
7. **Polut ja jalkakäytävät.** OSM:n polut ja omana viivanaan merkityt jalkakäytävät ovat segmenttejä muiden joukossa, joten jalkakäytävälle kertyy oma nopeus.
8. **Jakso.** Peräkkäin kuljetut segmentit kerätään yhteen tallennettavaan sarjaan, jota kutsutaan jaksoksi. Jakso tallennetaan, kun nopeus muuttuu. **Päätös 5.12.2026.** Kuuden sekunnin sääntö koskee koko tallennettavaa segmenttisarjaa. **Peruste.** Useampi segmentti kerätään samaan tallennukseen. Nopeus on muuttunut, kun segmentin nopeus on eri nopeusluokassa kuin jakso. Nopeusluokat ovat väriasteikon askelten välit: 3–6, 6–8, 8–12, 12–15, 15–18, 18–25, 25–30, 30–40, 40–50, 50–60, 60–70, 70–80, 80–100, 100–120, 120–140 ja yli 140 km/h.
9. **Kuuden sekunnin sääntö.** Jakso jätetään tallentamatta, jos se kuljettiin alle 6 sekunnissa, koska lyhyen keston ohitusaikojen epävarmuus vääristää nopeuden. Raja validoidaan oikealla datalla. **Päätös.** Lyhyt tieosuus jätetään pois vain silloin, kun se on niin lyhyt, ettei sillä ole arvoa tai se on helposti virheellinen. Raja on joka tapauksessa kuusi sekuntia.
10. **Kartta.** Sujuvuuskartalla nopeus piirretään segmentin alku- ja loppusolmun väliin tieverkkotiedoston solmuista. Nopeudet ryhmitellään sarakkeiden `start_node`, `end_node` ja `mode` mukaan. Segmentin kaksi kulkusuuntaa piirretään samalle viivalle, ja viimeksi kuljettu suunta eli ryhmän viimeisin `end_timestamp` piirretään päälle. **Päätös 5.12.2026.** Oletuksena kartalle piirretään viimeisin reitti päälle.

**Ohituksen ja segmentillä pysymisen tunnistus** tehdään kulku.js-kirjastolla sellaisenaan. Kirjasto siirretään TypeScriptiin täsmälleen samalla logiikalla ja samoilla arvoilla, ja siihen korjataan vain nimetyt bugit. **Peruste.** Kirjastoa käytetään sellaisena kuin se on kehitetty ja testattu ja kuin sitä on pyydetty. Vain nimetyt bugit oli lupa korjata, eikä mitään muuta.

Kulku.js:n 50 metrin raja ja kolmen pisteen sääntö eivät ole mallissa.

Avoin: OSM:ssä jalkakäytävä on joko oma viivansa, `footway=sidewalk`, tai pelkkä ajoradan ominaisuus, `sidewalk=both`. Jälkimmäisessä tapauksessa jalkakäytävällä ei ole omaa geometriaa, jolle nopeus voisi kertyä.

## Päätetyt valinnat

- **Liikkumistavan ja askelten tunnistus:** käytetään Google Play -palveluiden Activity Recognition -rajapintaa sekä Androidin askelmittaria ja askeltunnistinta. **Päätös 5.12.2026.** Käytetään Activity Recognition -rajapintaa sekä step_counter- ja step_detector-antureita. Tietomalli ja tallennuksen tapa ovat avoinna.

- **GPS-pisteet tallennetaan raakadatana:** puhelimen tietokantaan tallennetaan jokainen sijaintipiste läpinäkyvyyden vuoksi, ja sovelluksessa on lokinäkymä, joka korvaa kartan ⋮-valikosta valittaessa. **Päätös 5.12.2026.** Lokidata laitetaan SQLiteen. **Peruste.** Se on pidemmän päälle paremmassa suojassa, ja läpinäkyvyyden vuoksi pisteet tallennetaan tietokantaan raakadatana. Tämä korvaa käyttötapauksen Tallennus lauseen "GPS-pisteitä, reittiä tai matkoja ei tallenneta" GPS-pisteiden osalta. Avoinna: säilytysaika ja taulun kentät.

- **Tietokannan nimi ja oletuskulkutapa:** puhelimen tietokannan nimi on `sujuvuusvilkku`, ja sovellus avautuu kulkutavalla `walk`. **Päätös 5.12.2026.** Puhelimen tietokannan nimi on sujuvuusvilkku, ja oletuskulkutapa on kävely.

- **Taustatallennus Androidilla:** natiivi taustapalvelu kerää GPS-pisteet puskuriin myös silloin, kun sovellus ei ole käynnissä, ja käynnistyy itse puhelimen uudelleenkäynnistyksen ja järjestelmän sammutuksen jälkeen. Sovellus käsittelee puskurin pisteet segmenteiksi, kun se on käynnissä, ja poistaa käsitellyt pisteet. Pisteitä on puhelimessa vain siihen asti, kunnes ne on käsitelty. **Päätös 4.12.2026.** Natiivi taustapalvelu valitaan. **Peruste.** Se on linjassa sen kanssa, miten ohjelmisto toimii, eikä siihen tarvitse lisätä toiminnallisuuksia. Toteutusta ei ole vielä tehty.

- **Väriasteikko:** yksi yhteinen jatkuva nopeusasteikko kaikille kulkutaville, turbo-paletti logaritmisena 3–140 km/h. **Päätös 4.12.2026.** Väriasteikko on turbo ilman harmaata reunaa. Alle 3 km/h ei tarvita, mutta yli 80 km/h tarvitaan, ja asteikkoon tulee välisävyjä. Asteikko jatkuu yli 140 km/h, ja askeleet ovat 3, 6, 8, 12, 15, 18, 25, 30, 40, 50, 60, 70, 80, 100, 120 ja 140. Väriasteikko viedään sovellukseen. Askeleet ovat selitteen merkkejä, ja väri liukuu niiden välillä. Viivoilla ei ole reunusta. Kulkutavat erottuvat viivatyylistä: kävely pisteinä, pyöräily katkoviivana ja autoilu yhtenäisenä viivana. Pyöräilyn katkoviiva, autoilun yhtenäinen viiva ja kävelyn pisteet on suunniteltu ja katselmoitu yhdessä. Viivoja ei siirretä sivuttain. **Päätös.** Kävelyssä pisteitä voi olla vain joka toinen, eli pisteiden väli on yhtä pitkä kuin pisteen halkaisija.

**Päätös 4.12.2026.** Kaikki ehdotukset on hyväksytty. Perustelut ja kirjastot ovat tiedostossa [laitekerros.md](laitekerros.md).

- **Sovelluskehys:** Capacitor, koska pelkkä PWA ei tallenna sijaintia lukitulla näytöllä ja Tallennus vaatii sen.
- **Taustasijainti:** `@capacitor-community/background-geolocation`, koska lisenssi on MIT.
- **Tieverkko:** sovelluksen mukana, koska silloin mikään ei lähde laitteesta.
- **Karttatiilet:** sovelluksen mukana tuleva PMTiles-paketti samasta syystä.

- **Alue:** Helsinki, Espoo, Vantaa ja Kemiönsaari. **Päätös 4.12.2026.** Alue on Uusimaa, ja se ladataan SQLiteen valmiiksi. Uudenmaan tieverkko oli 83,4 Mt. **Päätös.** Alue rajataan Helsinkiin, Espooseen, Vantaaseen ja Kemiönsaareen. **Peruste.** Tieverkko oli liian iso. Neljän kunnan tieverkko oli 26,0 Mt ja geometrian tiivistyksen jälkeen 10,2 Mt. Se tulee sovelluksen mukana SQLite-tiedostona, ja pohjakartta rajataan samoille alueille.
- **Kulkutapa ja segmentit:** kaikki kulkutavat käyttävät samaa tieverkkoa. **Peruste.** Auton jälki ei voi kohdistua viereiselle jalkakäytävälle, koska jalkakäytävä on eri paikassa kuin missä auto meni. Segmentin valinta koko sen matkan sopivuudesta erottaa ajoradan ja jalkakäytävän.
- **Tieverkko ladataan kokonaan** sovelluksen käynnistyessä. Tallennusta ei katkaista alueen reunalla.
