# Sujuvuusvilkku

Käyttäjän määrittämä scope 4.12.2026: "Pyöräilyn, kävelyn ja autoilun sujuvuus omista matkoista suoraan puhelimessa paikallisesti. Nopeudet OSM-tieosuuksittain." ja "ei vain pyöräily."

Sovellus toimii kokonaan puhelimessa ilman omaa palvelinta. Sujuvuus lasketaan vain käyttäjän omista matkoista, kullekin kulkutavalle erikseen. Lähtökohta on okffi:n sujuvuusnavigaattori ja sen katselmointi: https://claude.ai/artifact/RZFPPcBw56uXAEUqp5AnTp

## Vahvistetut käyttötapaukset

Käyttäjä vahvisti alkuperäisen listan 4.12.2026 sanalla "Vahvistan". Samana päivänä käyttäjä poisti reittiehdotuksen sanoin "reititystä ei tarvita.", joten sovellus ei hae eikä ehdota reittejä.

Käyttäjä päätti 4.12.2026, ettei matkoja tallenneta: "ei tallenneta matkoja. tallennetaan vain niitä tunnistettuja pätkiä. tallennus voi olla koko ajan päällä vaikka useita kuukausia sitten kun käyttäjä on sen kerran painanut päälle". Siksi aiempi käyttötapaus omien matkojen selaamisesta on poistettu.

1. **Tallennus.** Käyttäjä valitsee kulkutavan, joka on kävely, pyöräily tai autoilu, ja kytkee tallennuksen kerran päälle. Tallennus pysyy päällä, myös sovelluksen uudelleenkäynnistyksen yli, kunnes käyttäjä kytkee sen pois. Puhelin seuraa sijaintia myös näytön ollessa lukittuna, ja tunnistetut segmentit tallentuvat. Reittiä tai matkoja ei tallenneta. GPS-pisteiden raakadatan tallennus päätettiin 5.12.2026, katso Päätetyt valinnat. Käyttäjä päätti 4.12.2026: "me tunnistetaan ne pätkät mitä tallennetaan ja se on se tuote mikä on speksattu. miksi tallentaisit matkaa?"
2. **Nopeusraja.** Tallennetaan vain segmentit, joiden nopeus on vähintään 3 km/h. Hitaammin kuljettua segmenttiä ei tallenneta. Käyttäjä päätti 4.12.2026: "ei kotipiha tallennu kun siinä ei ole osm tietä. kaksi tuntia kotona on alle 3km/h."
3. **Oma sujuvuuskartta.** Kaikkien tallennettujen segmenttien keskinopeudet segmenteittäin samalla kartalla kaikilta kulkutavoilta. Nopeudet ryhmitellään ja piirretään segmentin eli kahden risteyksen välisen tien osan mukaan, kuten maas-server ryhmitteli nopeudet tallennetun osuuden geometrian mukaan, eikä koko OSM-tien mukaan. Käyttäjä: "korjaa sujuvuus tieosuuksittain vanhan toteutuksen mukaan". Käyttäjä päätti 4.12.2026: "ei vaan näytetään itsellä oleva data kaikista liikkumistavoista". Kulkutavat erottuvat viivatyylistä, ja kunkin kulkutavan nopeudet lasketaan erikseen. Muiden ihmisten dataa ei näytetä. Esimerkki: Mannerheimintien osuus, jolla on ajettu 40 kertaa ja keskinopeus on 14 km/h.
4. **Datan poisto.** Käyttäjä poistaa kaiken tallennetun datan. Dataa ei viedä sovelluksesta. Käyttäjä päätti 4.12.2026: "joo ei mitään vientiä. dataa kerätään puhelimen gps sensorilla."

## Osuuksien muodostus segmenteistä

Käyttäjä päätti 4.12.2026, että sovellus ei käytä reititystä. Alkuperäisessä sovelluksessa kulku.js laski osuudet suunnitellun reitin solmujen väleinä. Reitin tilalle tulevat OSM-segmentit. Malli syntyi keskustelussa käyttäjän ehdotuksista:

- Käyttäjä: "voidaan tunnistaa minkä osm objektin päällä ollaan siinä missä voitiin tunnistaa että ollaan reitillä"
- Käyttäjä: "voidaan odottaa, minkä osm objektin päälle käyttäjä seuraavaksi menee"
- Käyttäjä: "tarvitseeko tieosuutta päättää ennen kuin sen päätepiste on ohitettu"
- Käyttäjä: "aloitustieosuus on hyödyllistäkin että ei nauhoitu, niin lähtijän koti tai muuta yksityistä paikkaa ei turhaan kerätä"
- Käyttäjä: "myös loppu jätetään tallentamatta"
- Käyttäjä: "kyllä osm sisältää yleensä myös puistojen polut"
- Käyttäjä: "jalkakäytävä myös. sille kertyy eri nopeus"
- Käyttäjä: "jätä lyhyet tieosuudet pois sujuvuuskartasta"

Käyttäjä tarkensi mallin 5.12.2026:

- Käyttäjä: "se valitsisi risteyksestä gps dataa lähinnä olevan tienpätkän, ja jos niitä on useampi, valitsisi sen mitä lähellä on enemmän pisteitä, ja sitten kun tienpätkä loppuu mihin siihen mennessä nauhoitetut pisteet sopii parhaiten, odotetaan vielä kolme pistettä ja sitten tallennetaan tienpätkä nopeuksineen tietokantaan"
- Käyttäjä: "kun seurataan yhtä tienpätkää, voidaan verrata sitä toiseen ja päättää kumpaa ollaan seuraamassa"
- Käyttäjä: "onhan ne pisteet risteyksen kohdalla muistissa"
- Käyttäjä: "vertailtavalle tienpätkälle ei tarvitse syöttää pisteitä. logiikka voi olla että pisteet syötetään kun joku yksi kuvio on valikoitunut seurattavaksi ja sen pää on ylitetty. sitten sille syötetään pisteet"

Malli:

1. **Aloitus.** Ensimmäisen pisteen kohdalla otetaan sitä lähin risteys. Erillistä aloitushakua tai etäisyysrajaa ei ole. Kotiovi ei ole risteys, koska sitä käyttää vain yksi tie, joten kotipihasta ei tallennu mitään.
2. **Seurattava segmentti.** Segmentti on tieverkon osa risteyssolmusta seuraavaan, katso kohta 5 ja [tietomalli.md](tietomalli.md). Kustakin pisteestä katsotaan, mikä risteyksestä lähtevä segmentti on sitä lähinnä. Seurattavana on segmentti, jota lähimpänä on eniten risteyksen jälkeisiä pisteitä, joten seurattava voi vaihtua.
3. **Pään ylitys.** Vain seurattavan segmentin päätesolmulle on kulku.js:n tasoitin ja ohitusarvio. Kun seurattava vaihtuu, uuden päätesolmun tasoittimelle syötetään muistissa olevat pisteet. Muisti on kulku.js:n: pisteet 25 sekunnin ajalta ennen risteyksen ohitusaikaa ja kaikki sen jälkeiset.
4. **Ohitusajat kulku.js:llä.** Kun seurattavan segmentin pää on ylitetty, segmentti annetaan kulku.js:n segment analystille reitiksi ja sille syötetään muistissa olevat pisteet. Vertailtaville segmenteille ei syötetä pisteitä kulku.js:lle.
5. **Tallennus.** Kun seurattavan segmentin pää on ylitetty, odotetaan vielä kolme pistettä ja lisätään segmentti nopeuksineen jaksoon. Sen päätepiste on seuraava risteys. Nopeus lasketaan kulku.js:n tapaan: segment analyst antaa segmentille keskinopeuden, ja se tallennetaan sellaisenaan. Käyttäjä 5.12.2026: "käytetään kulku.js tapaa". Jakson rivi on yksi kulku.js:n segmentti eli tieverkon osa risteyssolmusta seuraavaan. Segmentti ei perustu OSM-wayhin, koska way voi jatkua risteyksen yli, vaan se määräytyy alku- ja loppusolmustaan. Puhelimen tietokannan taulu on `segment` ja sen sarakkeet `start_node`, `end_node`, `end_timestamp`, `average_speed` ja `mode`. Käyttäjä 5.12.2026: "meidän pitää tehdä tienpätkämalli joka ei perustu way elementtiin vaan pilkottuun jossa on tienpätkä joka määrittyy start.node ja end.node väliin", "noniin, segment" ja "joo tehdään vain näin segment (start_node, end_node, end_timestamp, average_speed, mode)". Kulkutavan arvot ovat OpenTripPlannerin nimet pienillä kirjaimilla: `walk`, `bicycle` ja `car`. Käyttäjä: "käytetään otp nimiä mutta pienillä kirjaimilla".
6. **Loppu.** Viimeistä risteystä seuraava segmentti ei valmistu, joten siitä ei tallennu mitään. Keskeneräisen jakson valmistuneet segmentit tallennetaan, kun tallennus lopetetaan tai kulkutapa vaihdetaan, jos jakso kesti vähintään 6 sekuntia. Käyttäjä 5.12.2026: "hylkäystilanteessa voisi ajaa edellisen jakson tallentamisen toiminnallisuuden" ja "hyvä. tehdään näin". Kun Android sulkee sovelluksen taustalla, keskeneräinen jakso häviää, koska sulkemisen yhteydessä koodia ei ajeta.
7. **Polut ja jalkakäytävät.** OSM:n polut ja omana viivanaan merkityt jalkakäytävät ovat segmenttejä muiden joukossa, joten jalkakäytävälle kertyy oma nopeus.
8. **Jakso.** Peräkkäin kuljetut segmentit kerätään yhteen tallennettavaan sarjaan, jota kutsutaan jaksoksi. Jakso tallennetaan, kun nopeus muuttuu. Käyttäjä 5.12.2026: "nyt kun päätettiin kerätä way-elementtejä useampi samaan tallennukseen, 6 sek sääntö koskee koko tallennettavaa sarjaa way elementtejä." Nopeus on muuttunut, kun segmentin nopeus on eri nopeusluokassa kuin jakso. Nopeusluokat ovat väriasteikon askelten välit: 3–6, 6–8, 8–12, 12–15, 15–18, 18–25, 25–30, 30–40, 40–50, 50–60, 60–70, 70–80, 80–100, 100–120, 120–140 ja yli 140 km/h. Käyttäjä: "käytetään noita jakson nopeusluokkina".
9. **Kuuden sekunnin sääntö.** Jakso jätetään tallentamatta, jos se kuljettiin alle 6 sekunnissa, koska lyhyen keston ohitusaikojen epävarmuus vääristää nopeuden. Raja validoidaan oikealla datalla. Käyttäjä: "lyhyt tieosuus jätetään pois vain silloin kun se on niin lyhyt että sillä ei ole arvoa tai se on helposti virheellinen" ja "no me voidaan joka tapauksessa mennä kuudella sekunnilla".
10. **Kartta.** Sujuvuuskartalla nopeus piirretään segmentin alku- ja loppusolmun väliin tieverkkotiedoston solmuista. Nopeudet ryhmitellään sarakkeiden `start_node`, `end_node` ja `mode` mukaan. Segmentin kaksi kulkusuuntaa piirretään samalle viivalle, ja viimeksi kuljettu suunta eli ryhmän viimeisin `end_timestamp` piirretään päälle. Käyttäjä 5.12.2026: "oletuksena kartalle piirretään viimeisin reitti päälle" ja "kirjoita, toteuta".

**Ohituksen ja segmentillä pysymisen tunnistus** tehdään kulku.js-kirjastolla sellaisenaan. Kirjasto siirretään TypeScriptiin täsmälleen samalla logiikalla ja samoilla arvoilla, ja siihen korjataan vain nimetyt bugit. Käyttäjä: "voit toteuttaa kulku.js typescriptillä mutta täsmälleen sillä samalla speksillä ja koodilogiikalla niin kuin se on ja korjata ne bugit. mutta silti sitä käytetään niin kuin se on kehitetty ja testattu ja käyttäjä pyytänyt." ja "vain nimetyt bugit oli lupa korjata eikä mitään muuta."

Kulku.js:n 50 metrin raja ja kolmen pisteen sääntö eivät ole mallissa.

Avoin: OSM:ssä jalkakäytävä on joko oma viivansa, `footway=sidewalk`, tai pelkkä ajoradan ominaisuus, `sidewalk=both`. Jälkimmäisessä tapauksessa jalkakäytävällä ei ole omaa geometriaa, jolle nopeus voisi kertyä.

## Päätetyt valinnat

- **Liikkumistavan ja askelten tunnistus:** käytetään Google Play -palveluiden Activity Recognition -rajapintaa sekä Androidin askelmittaria ja askeltunnistinta. Käyttäjä 5.12.2026: "käytetään Activity Recognition -rajapintaa ja step_counter ja step_detector". Tietomalli ja tallennuksen tapa ovat avoinna.

- **GPS-pisteet tallennetaan raakadatana:** puhelimen tietokantaan tallennetaan jokainen sijaintipiste läpinäkyvyyden vuoksi, ja sovelluksessa on lokinäkymä, joka korvaa kartan ⋮-valikosta valittaessa. Käyttäjä 5.12.2026: "eiköhän sen login datan voi laittaa sinne sqliteen niin on pidemmän päälle paremmassa suojassa" ja "no nyt muutettiin mielemme, että läpinäkyvyysmielessä tallennetaankin pisteet tietokantaan raakadatana". Tämä korvaa käyttötapauksen Tallennus lauseen "GPS-pisteitä, reittiä tai matkoja ei tallenneta" GPS-pisteiden osalta. Avoinna: säilytysaika ja taulun kentät.

- **Tietokannan nimi ja oletuskulkutapa:** puhelimen tietokannan nimi on `sujuvuusvilkku`, ja sovellus avautuu kulkutavalla `walk`. Käyttäjä 5.12.2026: "sujuvuusvilkku on hyvä nimi kannalle." ja "Oletuskulkutapa pitäisi olla kävely".

- **Taustatallennus Androidilla:** natiivi taustapalvelu kerää GPS-pisteet puskuriin myös silloin, kun sovellus ei ole käynnissä, ja käynnistyy itse puhelimen uudelleenkäynnistyksen ja järjestelmän sammutuksen jälkeen. Sovellus käsittelee puskurin pisteet segmenteiksi, kun se on käynnissä, ja poistaa käsitellyt pisteet. Pisteitä on puhelimessa vain siihen asti, kunnes ne on käsitelty. Käyttäjä valitsi 4.12.2026 tämän vaihtoehdon sanoin: "2. on hyvä ja ihan linjassa sen kanssa miten softa toimii. on myös hyvä että ei tarvitse lisätä toiminnallisuuksia." Toteutusta ei ole vielä tehty.

- **Väriasteikko:** yksi yhteinen jatkuva nopeusasteikko kaikille kulkutaville, turbo-paletti logaritmisena 3–140 km/h. Käyttäjän sanat 4.12.2026 järjestyksessä: "turbo", "eei mitään harmaata reunaa", "alle 3 ei tarvita. mutta yli 80 tarvitaan. saadaanko välisävyjä?", "jatketaan asteikko yli 140 asti. stepit on 3, 6, 8, 12, 15, 18, 25, 30, 40, 50, 60, 70, 80, 100, 120, 140" ja "vie tämä väriasteikko sovellukseen". Askeleet ovat selitteen merkkejä, ja väri liukuu niiden välillä. Viivoilla ei ole reunusta. Kulkutavat erottuvat viivatyylistä: kävely pisteinä, pyöräily katkoviivana ja autoilu yhtenäisenä viivana. Käyttäjä: "Pyöräilyn katkoviiva, autoilun yhtenäinen viiva ja Kävelyn pisteet on yhdessä suunniteltu ja katselmoitu." Viivoja ei siirretä sivuttain. Kävelyn pisteistä käyttäjä päätti: "kävelyssä voi olla niin että pisteitä on vain joka toinen, eli pisteiden väli on yhtä pitkä kuin pisteen halkaisija".

Käyttäjä hyväksyi 4.12.2026 kaikki ehdotukset sanoin "hyväksyn ehdotukset". Perustelut ja kirjastot ovat tiedostossa [laitekerros.md](laitekerros.md).

- **Sovelluskehys:** Capacitor, koska pelkkä PWA ei tallenna sijaintia lukitulla näytöllä ja Tallennus vaatii sen.
- **Taustasijainti:** `@capacitor-community/background-geolocation`, koska lisenssi on MIT.
- **Tieverkko:** sovelluksen mukana, koska silloin mikään ei lähde laitteesta.
- **Karttatiilet:** sovelluksen mukana tuleva PMTiles-paketti samasta syystä.

- **Alue:** Helsinki, Espoo, Vantaa ja Kemiönsaari. Käyttäjä päätti ensin 4.12.2026: "alue on uusimaa. lataa se sqliteen valmiiksi". Uudenmaan tieverkko oli 83,4 Mt, ja käyttäjä rajasi: "tieverkko on liian iso. rajaa vain helsinki, espoo, vantaa, kemiönsaari". Neljän kunnan tieverkko oli 26,0 Mt ja geometrian tiivistyksen jälkeen 10,2 Mt. Se tulee sovelluksen mukana SQLite-tiedostona, ja pohjakartta rajataan samoille alueille.
- **Kulkutapa ja segmentit:** kaikki kulkutavat käyttävät samaa tieverkkoa. Käyttäjä: "auton jälki ei voi kohdistua viereiselle jalkakäytävälle koska jalkakäytävä on eri paikassa kun missä auto meni." Segmentin valinta koko sen matkan sopivuudesta erottaa ajoradan ja jalkakäytävän.
- **Tieverkko ladataan kokonaan** sovelluksen käynnistyessä. Tallennusta ei katkaista alueen reunalla.
