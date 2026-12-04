# Sujuvuusvilkku

Käyttäjän määrittämä scope 4.12.2026: "Pyöräilyn, kävelyn ja autoilun sujuvuus omista matkoista suoraan puhelimessa paikallisesti. Nopeudet OSM-tieosuuksittain." ja "ei vain pyöräily."

Sovellus toimii kokonaan puhelimessa ilman omaa palvelinta. Sujuvuus lasketaan vain käyttäjän omista matkoista, kullekin kulkutavalle erikseen. Lähtökohta on okffi:n sujuvuusnavigaattori ja sen katselmointi: https://claude.ai/artifact/RZFPPcBw56uXAEUqp5AnTp

## Vahvistetut käyttötapaukset

Käyttäjä vahvisti listan 4.12.2026 sanalla "Vahvistan". Samana päivänä käyttäjä poisti reittiehdotuksen sanoin "reititystä ei tarvita.", joten sovellus ei hae eikä ehdota reittejä.

1. **Matkan tallennus.** Käyttäjä valitsee kulkutavan, joka on kävely, pyöräily tai autoilu, ja käynnistää tallennuksen. Puhelin seuraa sijaintia myös näytön ollessa lukittuna, ja tunnistetut tieosuudet tallentuvat. GPS-pisteitä tai kuljettua reittiä ei tallenneta. Käyttäjä päätti 4.12.2026: "me tunnistetaan ne pätkät mitä tallennetaan ja se on se tuote mikä on speksattu. miksi tallentaisit matkaa?" Esimerkki: työmatka Kalliosta Otaniemeen, 35 minuuttia, puhelin taskussa.
2. **Matkan päättyminen.** Tallennus päättyy itsestään, kun pyöräilijä on pysähtynyt riittävän pitkäksi aikaa. Lähtökohta on kulku.js:n `createJourneyWatcher` oletusarvoilla 100 metriä ja 5 minuuttia.
3. **Omat matkat.** Käyttäjä selaa tallennettuja matkojaan ja näkee kartalta, millä osuuksilla nopeus oli hidas ja millä sujuva.
4. **Oma sujuvuuskartta.** Kaikkien omien matkojen keskinopeudet tieosuuksittain samalla kartalla kaikilta kulkutavoilta. Käyttäjä päätti 4.12.2026: "ei vaan näytetään itsellä oleva data kaikista liikkumistavoista". Kulkutavat erottuvat viivatyylistä, ja kunkin kulkutavan nopeudet lasketaan erikseen. Muiden ihmisten dataa ei näytetä. Esimerkki: Mannerheimintien osuus, jolla on ajettu 40 kertaa ja keskinopeus on 14 km/h.
5. **Datan hallinta.** Käyttäjä poistaa yksittäisen matkan tai kaiken datan. Dataa ei viedä sovelluksesta. Käyttäjä päätti 4.12.2026: "joo ei mitään vientiä. dataa kerätään puhelimen gps sensorilla."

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
4. **Aloitustieosuutta ei tallenneta.** Matkan alusta ensimmäiseen tunnistettuun päätepisteeseen ei ole edellistä risteystä, josta ehdokkaat määräytyisivät. Tämän matkan pisteet hylätään, jotta lähtijän kotia tai muuta yksityistä paikkaa ei kerätä turhaan. Seuranta alkaa ensimmäisestä tunnistetusta päätepisteestä.
5. **Lopputieosuutta ei tallenneta.** Pisteet viimeisestä tunnistetusta päätepisteestä matkan loppuun hylätään samasta syystä kuin aloituksessa: määränpäätä ei kerätä.
6. **Polut ovat tieosuuksia.** OSM sisältää yleensä myös puistojen ja viheralueiden polut, joten ne seurataan kuten muutkin tieosuudet.
7. **Jalkakäytävä on oma tieosuutensa.** Jalkakäytävälle kertyy eri nopeus kuin viereiselle ajoradalle tai pyörätielle, joten sen sujuvuus pidetään erillään.
8. **Lyhyet tieosuudet eivät kerry sujuvuuskarttaan.** GPS:n kohina tekee lyhyen tieosuuden ohitusajoista liian epätarkkoja. Kohinakokeessa ±8 metrin kohinalla 15 metrin tieosuudet saivat nopeuksia 4,9–54 km/h, kun 800 metrin tieosuus sai 19,3–20,1 km/h. Raja on oletuksena 50 metriä, eikä sitä ole mitattu. Lyhyet tieosuudet tallentuvat edelleen matkalle.

Kulku.js:n 50 metrin raja ja kolmen pisteen sääntö eivät ole mallissa mukana, koska tieosuus valitaan koko sen matkalta eikä yksittäisten pisteiden etäisyydestä. 50 metriä oli kulku.js:n perustelematon oletusarvo.

Avoin: OSM:ssä jalkakäytävä on joko oma viivansa (`footway=sidewalk`) tai pelkkä ajoradan ominaisuus (`sidewalk=both`). Jälkimmäisessä tapauksessa jalkakäytävällä ei ole omaa geometriaa, jolle nopeus voisi kertyä. Lisäksi jalkakäytävän ja ajoradan väli on usein muutama metri, mikä on puhelimen GPS:n tarkkuuden luokkaa.

Aloitusristeys: ensimmäinen risteys, jota on lähestytty ja joka on sitten ohitettu, aloittaa seurannan. Kotiovesta vain lähdetään, joten se ei kelpaa. Käyttäjä hyväksyi 4.12.2026 kaikki ehdotukset sanoin "hyväksyn ehdotukset".

## Päätetyt valinnat

- **Väriasteikko:** yksi yhteinen jatkuva nopeusasteikko kaikille kulkutaville, turbo-paletti logaritmisena 3–140 km/h. Käyttäjän sanat 4.12.2026 järjestyksessä: "turbo", "eei mitään harmaata reunaa", "alle 3 ei tarvita. mutta yli 80 tarvitaan. saadaanko välisävyjä?", "jatketaan asteikko yli 140 asti. stepit on 3, 6, 8, 12, 15, 18, 25, 30, 40, 50, 60, 70, 80, 100, 120, 140" ja "vie tämä väriasteikko sovellukseen". Askeleet ovat selitteen merkkejä, ja väri liukuu niiden välillä. Viivoilla ei ole reunusta. Kulkutavat erottuvat viivatyylistä: kävely pisteinä, pyöräily katkoviivana ja autoilu yhtenäisenä viivana. Käyttäjä: "Pyöräilyn katkoviiva, autoilun yhtenäinen viiva ja Kävelyn pisteet on yhdessä suunniteltu ja katselmoitu." Viivoja ei siirretä sivuttain. Kävelyn pisteistä käyttäjä päätti: "kävelyssä voi olla niin että pisteitä on vain joka toinen, eli pisteiden väli on yhtä pitkä kuin pisteen halkaisija".

Käyttäjä hyväksyi 4.12.2026 kaikki ehdotukset sanoin "hyväksyn ehdotukset". Perustelut ja kirjastot ovat tiedostossa [laitekerros.md](laitekerros.md).

- **Sovelluskehys:** Capacitor, koska pelkkä PWA ei tallenna sijaintia lukitulla näytöllä ja käyttötapaus 1 vaatii sen.
- **Taustasijainti:** `@capacitor-community/background-geolocation`, koska lisenssi on MIT.
- **Tieverkko:** sovelluksen mukana, koska silloin mikään ei lähde laitteesta.
- **Karttatiilet:** sovelluksen mukana tuleva PMTiles-paketti samasta syystä.

- **Alue:** Helsinki, Espoo, Vantaa ja Kemiönsaari. Käyttäjä päätti ensin 4.12.2026: "alue on uusimaa. lataa se sqliteen valmiiksi". Uudenmaan tieverkko oli 83,4 Mt, ja käyttäjä rajasi: "tieverkko on liian iso. rajaa vain helsinki, espoo, vantaa, kemiönsaari". Neljän kunnan tieverkko on 32,3 Mt. Se tulee sovelluksen mukana SQLite-tiedostona, ja pohjakartta rajataan samoille alueille.
- **Kulkutapa ja tieosuudet:** kaikki kulkutavat käyttävät samaa tieverkkoa. Käyttäjä: "auton jälki ei voi kohdistua viereiselle jalkakäytävälle koska jalkakäytävä on eri paikassa kun missä auto meni." Tieosuuden valinta koko sen matkan sopivuudesta erottaa ajoradan ja jalkakäytävän.
- **Tieverkko ladataan kokonaan** sovelluksen käynnistyessä. Matkaa ei katkaista alueen reunalla.
