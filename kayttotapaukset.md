# Sujuvuusvilkku

Käyttäjän määrittämä scope 4.12.2026: "Pyöräilyn, kävelyn ja autoilun sujuvuus omista matkoista suoraan puhelimessa paikallisesti. Nopeudet OSM-tieosuuksittain." ja "ei vain pyöräily."

Sovellus toimii kokonaan puhelimessa ilman omaa palvelinta. Sujuvuus lasketaan vain käyttäjän omista matkoista, kullekin kulkutavalle erikseen. Lähtökohta on okffi:n sujuvuusnavigaattori ja sen katselmointi: https://claude.ai/artifact/RZFPPcBw56uXAEUqp5AnTp

## Vahvistetut käyttötapaukset

Käyttäjä vahvisti alkuperäisen listan 4.12.2026 sanalla "Vahvistan". Samana päivänä käyttäjä poisti reittiehdotuksen sanoin "reititystä ei tarvita.", joten sovellus ei hae eikä ehdota reittejä.

Käyttäjä päätti 4.12.2026, ettei matkoja tallenneta: "ei tallenneta matkoja. tallennetaan vain niitä tunnistettuja pätkiä. tallennus voi olla koko ajan päällä vaikka useita kuukausia sitten kun käyttäjä on sen kerran painanut päälle". Siksi aiempi käyttötapaus omien matkojen selaamisesta on poistettu.

1. **Tallennus.** Käyttäjä valitsee kulkutavan, joka on kävely, pyöräily tai autoilu, ja kytkee tallennuksen kerran päälle. Tallennus pysyy päällä, myös sovelluksen uudelleenkäynnistyksen yli, kunnes käyttäjä kytkee sen pois. Puhelin seuraa sijaintia myös näytön ollessa lukittuna, ja tunnistetut tieosuudet tallentuvat. GPS-pisteitä, reittiä tai matkoja ei tallenneta. Käyttäjä päätti 4.12.2026: "me tunnistetaan ne pätkät mitä tallennetaan ja se on se tuote mikä on speksattu. miksi tallentaisit matkaa?"
2. **Nopeusraja.** Tallennetaan vain tieosuudet, joiden nopeus on vähintään 3 km/h. Hitaammin kuljettua tieosuutta ei tallenneta. Käyttäjä päätti 4.12.2026: "ei kotipiha tallennu kun siinä ei ole osm tietä. kaksi tuntia kotona on alle 3km/h."
3. **Oma sujuvuuskartta.** Kaikkien tallennettujen tieosuuksien keskinopeudet tieosuuksittain samalla kartalla kaikilta kulkutavoilta. Nopeudet ryhmitellään ja piirretään tieosuuden eli kahden risteyksen välisen tien osan mukaan, kuten maas-server ryhmitteli nopeudet tallennetun osuuden geometrian mukaan, eikä koko OSM-tien mukaan. Käyttäjä: "korjaa sujuvuus tieosuuksittain vanhan toteutuksen mukaan". Käyttäjä päätti 4.12.2026: "ei vaan näytetään itsellä oleva data kaikista liikkumistavoista". Kulkutavat erottuvat viivatyylistä, ja kunkin kulkutavan nopeudet lasketaan erikseen. Muiden ihmisten dataa ei näytetä. Esimerkki: Mannerheimintien osuus, jolla on ajettu 40 kertaa ja keskinopeus on 14 km/h.
4. **Datan poisto.** Käyttäjä poistaa kaiken tallennetun datan. Dataa ei viedä sovelluksesta. Käyttäjä päätti 4.12.2026: "joo ei mitään vientiä. dataa kerätään puhelimen gps sensorilla."

## Osuuksien muodostus tieosuuksista

Käyttäjä päätti 4.12.2026, että sovellus ei käytä reititystä. Alkuperäisessä sovelluksessa kulku.js laski osuudet suunnitellun reitin solmujen väleinä. Reitin tilalle tulevat OSM-tieosuudet. Malli syntyi keskustelussa käyttäjän ehdotuksista:

- Käyttäjä: "voidaan tunnistaa minkä osm objektin päällä ollaan siinä missä voitiin tunnistaa että ollaan reitillä"
- Käyttäjä: "voidaan odottaa, minkä osm objektin päälle käyttäjä seuraavaksi menee"
- Käyttäjä: "tarvitseeko tieosuutta päättää ennen kuin sen päätepiste on ohitettu"
- Käyttäjä: "aloitustieosuus on hyödyllistäkin että ei nauhoitu, niin lähtijän koti tai muuta yksityistä paikkaa ei turhaan kerätä"
- Käyttäjä: "myös loppu jätetään tallentamatta"
- Käyttäjä: "kyllä osm sisältää yleensä myös puistojen polut"
- Käyttäjä: "jalkakäytävä myös. sille kertyy eri nopeus"
- Käyttäjä: "jätä lyhyet tieosuudet pois sujuvuuskartasta"

Malli:

1. **Ehdokkaat.** Kun tieosuuden päätepiste on ohitettu, ehdokkaiksi otetaan kaikki tieosuudet, jotka jatkuvat siitä risteyksestä.
2. **Rinnakkainen seuranta.** Jokaista ehdokasta seurataan samoilla pisteillä kulku.js:n ohitustunnistuksella, jossa ehdokkaan geometria on reittiviivan paikalla.
3. **Päätös päätepisteessä.** Tieosuutta ei päätetä ennen kuin jonkin ehdokkaan päätepisteen ohitus tunnistetaan. Silloin valitaan ehdokas, jonka geometria sopii pisteisiin parhaiten koko matkalta, esimerkiksi pienimmän keskimääräisen etäisyyden perusteella. Valitun tieosuuden osuudet ja ohitusajat tallennetaan, ja muut ehdokkaat hylätään.
4. **Aloitustieosuutta ei tallenneta.** Tallennuksen alusta ensimmäiseen tunnistettuun päätepisteeseen ei ole edellistä risteystä, josta ehdokkaat määräytyisivät. Nämä pisteet hylätään, jotta lähtijän kotia tai muuta yksityistä paikkaa ei kerätä turhaan. Seuranta alkaa ensimmäisestä tunnistetusta päätepisteestä.
5. **Lopputieosuutta ei tallenneta.** Pisteet viimeisestä tunnistetusta päätepisteestä tallennuksen loppuun hylätään samasta syystä kuin aloituksessa: määränpäätä ei kerätä.
6. **Polut ovat tieosuuksia.** OSM sisältää yleensä myös puistojen ja viheralueiden polut, joten ne seurataan kuten muutkin tieosuudet.
7. **Jalkakäytävä on oma tieosuutensa.** Jalkakäytävälle kertyy eri nopeus kuin viereiselle ajoradalle tai pyörätielle, joten sen sujuvuus pidetään erillään.
8. **Lyhyet tieosuudet eivät kerry sujuvuuskarttaan.** Tieosuus jätetään pois, jos se kuljettiin alle 6 sekunnissa, koska lyhyen keston ohitusaikojen epävarmuus vääristää nopeuden. Raja on laskettu keinotekoisilla jäljillä, joihin lisättiin itse keksitty ±8 m tasainen satunnaiskohina. Kohinaa ei ole mitattu, eikä se vastaa oikeaa GPS-dataa. Raja validoidaan oikealla datalla. Käyttäjä: "lyhyt tieosuus jätetään pois vain silloin kun se on niin lyhyt että sillä ei ole arvoa tai se on helposti virheellinen" ja "no me voidaan joka tapauksessa mennä kuudella sekunnilla". Tieosuudet tallentuvat silti tietokantaan.

**Ohituksen ja tieosuudella pysymisen tunnistus** tehdään kulku.js-kirjastolla sellaisenaan. Kirjasto siirretään TypeScriptiin täsmälleen samalla logiikalla ja samoilla arvoilla, ja siihen korjataan vain nimetyt bugit. Käyttäjä: "voit toteuttaa kulku.js typescriptillä mutta täsmälleen sillä samalla speksillä ja koodilogiikalla niin kuin se on ja korjata ne bugit. mutta silti sitä käytetään niin kuin se on kehitetty ja testattu ja käyttäjä pyytänyt." ja "vain nimetyt bugit oli lupa korjata eikä mitään muuta."

Avoin: OSM:ssä jalkakäytävä on joko oma viivansa (`footway=sidewalk`) tai pelkkä ajoradan ominaisuus (`sidewalk=both`). Jälkimmäisessä tapauksessa jalkakäytävällä ei ole omaa geometriaa, jolle nopeus voisi kertyä. Lisäksi jalkakäytävän ja ajoradan väli on usein muutama metri, mikä on puhelimen GPS:n tarkkuuden luokkaa.

Aloitusristeys: ensimmäinen risteys, jota on lähestytty ja joka on sitten ohitettu, aloittaa seurannan. Kotiovesta vain lähdetään, joten se ei kelpaa. Käyttäjä hyväksyi 4.12.2026 kaikki ehdotukset sanoin "hyväksyn ehdotukset".

## Päätetyt valinnat

- **Taustatallennus Androidilla:** natiivi taustapalvelu kerää GPS-pisteet puskuriin myös silloin, kun sovellus ei ole käynnissä, ja käynnistyy itse puhelimen uudelleenkäynnistyksen ja järjestelmän sammutuksen jälkeen. Sovellus käsittelee puskurin pisteet tieosuuksiksi, kun se on käynnissä, ja poistaa käsitellyt pisteet. Pisteitä on puhelimessa vain siihen asti, kunnes ne on käsitelty. Käyttäjä valitsi 4.12.2026 tämän vaihtoehdon sanoin: "2. on hyvä ja ihan linjassa sen kanssa miten softa toimii. on myös hyvä että ei tarvitse lisätä toiminnallisuuksia." Toteutusta ei ole vielä tehty.

- **Väriasteikko:** yksi yhteinen jatkuva nopeusasteikko kaikille kulkutaville, turbo-paletti logaritmisena 3–140 km/h. Käyttäjän sanat 4.12.2026 järjestyksessä: "turbo", "eei mitään harmaata reunaa", "alle 3 ei tarvita. mutta yli 80 tarvitaan. saadaanko välisävyjä?", "jatketaan asteikko yli 140 asti. stepit on 3, 6, 8, 12, 15, 18, 25, 30, 40, 50, 60, 70, 80, 100, 120, 140" ja "vie tämä väriasteikko sovellukseen". Askeleet ovat selitteen merkkejä, ja väri liukuu niiden välillä. Viivoilla ei ole reunusta. Kulkutavat erottuvat viivatyylistä: kävely pisteinä, pyöräily katkoviivana ja autoilu yhtenäisenä viivana. Käyttäjä: "Pyöräilyn katkoviiva, autoilun yhtenäinen viiva ja Kävelyn pisteet on yhdessä suunniteltu ja katselmoitu." Viivoja ei siirretä sivuttain. Kävelyn pisteistä käyttäjä päätti: "kävelyssä voi olla niin että pisteitä on vain joka toinen, eli pisteiden väli on yhtä pitkä kuin pisteen halkaisija".

Käyttäjä hyväksyi 4.12.2026 kaikki ehdotukset sanoin "hyväksyn ehdotukset". Perustelut ja kirjastot ovat tiedostossa [laitekerros.md](laitekerros.md).

- **Sovelluskehys:** Capacitor, koska pelkkä PWA ei tallenna sijaintia lukitulla näytöllä ja Tallennus vaatii sen.
- **Taustasijainti:** `@capacitor-community/background-geolocation`, koska lisenssi on MIT.
- **Tieverkko:** sovelluksen mukana, koska silloin mikään ei lähde laitteesta.
- **Karttatiilet:** sovelluksen mukana tuleva PMTiles-paketti samasta syystä.

- **Alue:** Helsinki, Espoo, Vantaa ja Kemiönsaari. Käyttäjä päätti ensin 4.12.2026: "alue on uusimaa. lataa se sqliteen valmiiksi". Uudenmaan tieverkko oli 83,4 Mt, ja käyttäjä rajasi: "tieverkko on liian iso. rajaa vain helsinki, espoo, vantaa, kemiönsaari". Neljän kunnan tieverkko on 32,3 Mt. Se tulee sovelluksen mukana SQLite-tiedostona, ja pohjakartta rajataan samoille alueille.
- **Kulkutapa ja tieosuudet:** kaikki kulkutavat käyttävät samaa tieverkkoa. Käyttäjä: "auton jälki ei voi kohdistua viereiselle jalkakäytävälle koska jalkakäytävä on eri paikassa kun missä auto meni." Tieosuuden valinta koko sen matkan sopivuudesta erottaa ajoradan ja jalkakäytävän.
- **Tieverkko ladataan kokonaan** sovelluksen käynnistyessä. Tallennusta ei katkaista alueen reunalla.
