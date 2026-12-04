# Testimäärittely käyttötapauksittain

Jokainen testi vartioi yhtä vahvistettua käyttötapausta tiedostosta [kayttotapaukset.md](kayttotapaukset.md). Regressiotestit vartioivat okffi:n koodista katselmoinnissa löytyneitä oikeita bugeja. Testit jakautuvat kahteen tasoon:

- **Yksikkötesti** ajetaan koneella ilman puhelinta. Syötteenä on tallennettu GPS-jälki tai keinotekoinen pisteistö.
- **Laitetesti** ajetaan puhelimessa tai simulaattorissa, koska se tarvitsee taustasijainnin, tiedostojärjestelmän tai kartan.

Testiaineistoksi tarvitaan muutama oikea pyöräilyjälki. Niitä ei vielä ole, joten ensimmäiset testit käyttävät keinotekoisia jälkiä.

## 1. Matkan tallennus

| Taso | Testi | Odotettu tulos |
| --- | --- | --- |
| Laite | Tallennus käynnistetään ja näyttö lukitaan 10 minuutiksi simulaattorin liikkuessa reittiä pitkin. | Pisteitä tallentuu koko ajalta, eikä yli 30 sekunnin aukkoja ole. |
| Laite | Sovellus suljetaan kesken tallennuksen ja avataan uudelleen. | Ennen sulkemista tallennetut pisteet ovat tallessa, ja tallennus jatkuu samaan matkaan. |
| Yksikkö | Sama piste tulee kahdesti samalla aikaleimalla. | Piste tallentuu kerran. Regressiotesti navigaattorin kaksinkertaiselle `start_recording`-rekisteröinnille. |

## 2. Matkan päättyminen

| Taso | Testi | Odotettu tulos |
| --- | --- | --- |
| Yksikkö | Pyöräilijä pysähtyy 6 minuutiksi 50 metrin säteelle. | Matka päättyy. |
| Yksikkö | Pyöräilijä pysähtyy 4 minuutiksi liikennevaloihin ja jatkaa. | Matka jatkuu. |
| Yksikkö | Pyöräilijä liikkuu hitaasti 6 minuuttia 150 metrin matkan. | Matka jatkuu, koska säde ylittyy. |
| Yksikkö | Jälki ajetaan tieosuuden päätepisteen ohi umpikujaan, josta ei jatku muita tieosuuksia, ja pysähdytään. | Käsittely ei kaadu, ja matka päättyy normaalisti. Regressiotesti kulku.js:n kaatumiselle viimeisen solmun jälkeen. |

## 3. Omat matkat

| Taso | Testi | Odotettu tulos |
| --- | --- | --- |
| Yksikkö | Suora jälki, jossa nopeus on 20 km/h ensimmäisen kilometrin ja 8 km/h toisen. | Osuuksien nopeudet ovat 20 ja 8 km/h ±1 km/h. |
| Yksikkö | Jälki kulkee kolmen peräkkäisen tieosuuden läpi tasaisella nopeudella. | Jokaiselle päätepisteelle lasketaan ohitusaika, joka on ±5 sekuntia todellisesta. Regressiotesti kulku.js:n pisteiden unohdukselle: myöhempien päätepisteiden aika ei saa vääristyä aiempien tieosuuksien pisteiden vuoksi. |
| Yksikkö | Kaksi peräkkäistä pistettä samalla aikaleimalla. | Nopeus ei ole Infinity eikä NaN, ja osuus jätetään pois tai yhdistetään. |
| Laite | Matkalistasta avataan yksi matka. | Kartalla näkyvät matkan tieosuudet väritettyinä nopeuden mukaan. |

## Osuuksien muodostus tieosuuksista

Nämä testit vartioivat käyttötapausten 3 ja 4 pohjana olevaa mallia, joka on kuvattu tiedostossa [kayttotapaukset.md](kayttotapaukset.md).

| Taso | Testi | Odotettu tulos |
| --- | --- | --- |
| Yksikkö | Risteyksestä jatkaa kolme tieosuutta, ja jälki kääntyy oikealle. | Oikealle kääntyvä tieosuus valitaan, kun sen päätepiste ohitetaan. Muille tieosuuksille ei tallennu osuuksia. |
| Yksikkö | Pyörätie kulkee 15 metrin päässä ajoradasta, ja jälki seuraa pyörätietä ±8 metrin kohinalla. | Pyörätie valitaan, koska sen keskimääräinen etäisyys pisteistä on pienempi. |
| Yksikkö | Jälki pysähtyy risteykseen 3 minuutiksi ja jatkaa sitten. | Tieosuus valitaan liikkeen jatkuttua, eikä pysähdys tuota omaa osuutta. |
| Yksikkö | Matka alkaa kotiovelta, kulkee pihatietä ja tulee ensimmäiseen risteykseen. | Pisteitä ennen ensimmäistä tunnistettua päätepistettä ei ole tallessa tietokannassa eikä viennissä. Ensimmäinen tallentunut osuus alkaa risteyksestä. |
| Yksikkö | Jalkakäytävä on oma OSM-viivansa ajoradan vieressä, ja sama katu kuljetaan kerran jalkakäytävää 6 km/h ja kerran ajorataa 20 km/h. | Jalkakäytävälle ja ajoradalle kertyvät eri nopeudet, 6 ja 20 km/h, eivätkä ne sekoitu toisiinsa. |
| Yksikkö | Jälki kulkee puiston polkua pitkin risteyksestä toiseen. | Polku valitaan tieosuudeksi, ja sille tallentuu osuus kuten kadulle. |
| Yksikkö | Matka ohittaa viimeisen risteyksen, jatkaa pihatietä ja päättyy kotiovelle. | Pisteitä viimeisen tunnistetun päätepisteen jälkeen ei ole tallessa tietokannassa eikä viennissä. Viimeinen tallentunut osuus päättyy siihen risteykseen. |

## 4. Oma sujuvuuskartta

| Taso | Testi | Odotettu tulos |
| --- | --- | --- |
| Yksikkö | Samalla tieosuudella kolme matkaa nopeuksilla 12, 14 ja 16 km/h. | Osuuden keskinopeus on 14 km/h ja matkojen määrä 3. |
| Yksikkö | Uusi matka lisätään olemassa olevaan karttaan. | Vain uuden matkan osuudet päivittyvät, ja tulos on sama kuin jos koko kartta laskettaisiin alusta. |
| Yksikkö | Kävelymatka ja pyörämatka samalla osuudella. | Pyöräilyn sujuvuuteen lasketaan vain pyörämatka. Regressiotesti SIRI-haaran kulkutapojen sekoittumiselle. |
| Yksikkö | Matkalla on 15 metrin ja 800 metrin tieosuus. | Vain 800 metrin tieosuus kertyy sujuvuuskarttaan. |

## 5. Datan hallinta

| Taso | Testi | Odotettu tulos |
| --- | --- | --- |
| Yksikkö | Yksi matka poistetaan. | Matkan pisteet ja osuudet poistuvat, ja sujuvuuskartta on sama kuin jos matkaa ei olisi koskaan tallennettu. |
| Yksikkö | Kaikki data poistetaan. | Kaikki taulut ovat tyhjiä. |
| Yksikkö | Data viedään ja tuodaan takaisin tyhjään sovellukseen. | Matkat, pisteet ja sujuvuuskartta ovat samat kuin ennen vientiä. |
| Laite | Vienti käynnistetään. | Puhelimen jakovalikko avautuu tiedoston kanssa. |

## Avoimet kysymykset testeissä

- Ohitusajan ±5 sekunnin ja nopeuden ±1 km/h toleranssit ovat oletuksia. Ne pitää tarkistaa oikeilla jäljillä.
- Jalkakäytävätesti olettaa, että jalkakäytävä on oma viivansa. Jos se on vain ajoradan ominaisuus, testin odotettu tulos on avoin.
- Pyörätietestin 15 metrin väli ja ±8 metrin kohina ovat oletuksia puhelimen GPS:n tarkkuudesta.
