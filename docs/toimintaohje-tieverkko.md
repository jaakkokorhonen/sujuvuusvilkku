---
title: "Toimintaohje: Rust- ja DuckDB-tieverkon kehitys"
tags:
  - general
category: sujuvuusvilkku
type: guide
status: published
classification: public
version: "3.7"
review_owner: jaakkokorhonen
review_interval_days: 90
last_reviewed: "2026-12-08"
next_review: "2027-03-08"
changelog:
  - date: "2026-12-13"
    change: "Sääntö 40, koeajojen data ulkoisella levyllä"
  - date: "2026-12-13"
    change: "Säännöt 37–41: kunnan karttapalvelut, hakutahti, sivutus, karttakuvat ja karttatyylit"
  - date: "2026-12-13"
    change: "Säännöt 35 ja 36, yhteiset ohjeet samana päivänä ja lähteen CRS lukiessa"
  - date: "2026-12-13"
    change: "Sääntö 34, nimet sanoin ja koodit vain ohjelmalle"
  - date: "2026-12-13"
    change: "Sääntö 32 ja pohjakartan päätökset 6–10"
  - date: "2026-12-13"
    change: "Säännöt 27–31, päätökset 12.12.2026"
  - date: "2026-12-09"
    change: "Säännöt 15–22"
  - date: "2026-12-09"
    change: "Tila: CodeQL:n Python-analyysi poistettu"
  - date: "2026-12-09"
    change: "Tila: CodeQL-rivi rajapinnan todellisen tilan mukaan"
  - date: "2026-12-08"
    change: "Viiden bugin korjaus ja luonnosten poisto siirretty ratkaistavista päätöksiin"
  - date: "2026-12-08"
    change: "Tila: CodeQL:n Python-analyysin poisto"
  - date: "2026-12-08"
    change: "Säännöille 10–14 idea, motiivi, periaatteet ja kirjallisuus, muistinvaraisuus vain Käsitteissä, käsitteet Ehdotuksiksi lähteineen, testien tila CI-ajosta"
  - date: "2026-12-08"
    change: "Konsolidoitu rakenne: ohjeen luonne, säännöt 1–9, uudet säännöt 10–14, käsitteet, päivittyvät osiot ja vaiheet"
  - date: "2026-12-08"
    change: "Ensimmäinen versio sessiorepossa"
  - date: "2026-12-08"
    change: "Laajennettu: jokaiselle säännölle idea, motiivi, kytkös suunnitteluperiaatteisiin ja kirjallisuus. Käyttäjän päätökset lisätty"
  - date: "2026-12-08"
    change: "Sääntö 3: muistinvaraisuuden motiivi lisätty"
---

# Toimintaohje: Rust- ja DuckDB-tieverkon kehitys

## 1. Ohjeen luonne

Ohjeen toteutustapa on säännössä 7.

Tämä ohje koskee sessioita ja agentteja, jotka kehittävät tieverkko-pakettia. Säännöt ovat operatiivista tekstiä, ja ne toteutetaan sanamuodon mukaan. Agentti ei muokkaa sääntöjä eikä tehtävää. Jos agentilla on huoli, se kirjataan raportin erilliseen huolet-osioon, ja käyttäjä päättää siitä. Jos ohje ja käyttäjä ovat ristiriidassa, käyttäjä ratkaisee.

## 2. Säännöt 1-9

### 1. Datan laajuuden ja tehtävän rajauksen päättää käyttäjä

Käyttäjä antaa jokaiselle tehtävälle sen datan laajuuden ja rajauksen. Ensimmäisessä tehtävässä rakennetaan vain alue 00430, ja lähteinä käytetään vain sen rajaan leikattua aineistoa. Koko lähdekansiolla ei ajeta, eikä koko maata ladata. Rajaus koskee vain sitä tehtävää, jolle se annettiin. Seuraava tehtävä saa oman rajauksensa käyttäjältä. Kielimalli ei laajenna rajausta eikä siirrä edellisen tehtävän rajausta seuraavaan. Jos briefissä ei ole rajausta, siitä kysytään ennen ajoa.

Idea. Koodi kehitetään ja hyväksytään pienellä alueella, ja isompi setti ajetaan vasta hyväksynnän jälkeen.

Motiivi. Yhden alueen rakentaa sekunneissa, ja tuloksen voi katsoa läpi katu kerrallaan. Koko maan ajo kestää minuutteja, vie gigatavuja muistia, ja tuloksessa on niin paljon segmenttejä, ettei niitä voi tarkistaa. Pienellä alueella virhe näkyy heti ja on helppo paikantaa. Ajoaika ja muisti vaihtelevat ajosta toiseen, joten datan määrän käytön arvioi käyttäjä.

Suunnitteluperiaatteet. Aluetiedostojen ketju kuljetaan vaihe kerrallaan. Käsittely aloitetaan yksinkertaisimmasta. Hyväksyntä tehdään käyttäjän hyväksyntätestissä.

Kirjallisuus. Donald Reinertsen, The Principles of Product Development Flow, 2009, pienet eräkoot lyhentävät palautesykliä. Eric Ries, The Lean Startup, 2011, build–measure–learn-sykli.

### 2. Leikkaus tarkasti rajaan

Testiaineisto leikataan tarkasti alueen rajaan. Reunusta, puskuria tai liitosetäisyyttä ei käytetä. Jokainen raja, reunus tai etäisyys kysytään käyttäjältä yhdellä kysymyksellä ennen käyttöä.

Idea. Testin syöte on yksiselitteinen: alue ja vain alue.

Motiivi. Jokainen reunus on luku, joka muuttaa tulosta. 5,5 kilometrin reunus toi alueelle 00430 teitä sen ulkopuolelta, ja segmenttien määrä nousi 9188:sta 9394:ään. Arvattu reunus tekee tuloksesta selittämättömän, koska ei tiedetä, johtuuko ero koodista vai reunuksesta.

Suunnitteluperiaatteet. Jokaisella luvulla on lähde. Oletetut ongelmat korjataan vasta, kun ne näkyvät datassa. Käsittely aloitetaan yksinkertaisimmasta.

Kirjallisuus. Steve McConnell, Code Complete, 2. painos, 2004, maagiset luvut. Wilkinson ym., The FAIR Guiding Principles, Scientific Data, 2016, datan alkuperän kuvaaminen.

### 3. Kaikki on Rustia ja DuckDB:tä

Jokainen työkalu on tieverkko-paketin alikomento. Komentoskriptejä, Pythonia ja osmiumia ei lisätä.

Idea. Haku, postinumeroalueiden siivous, rakennus, tarkistukset ja tarvittaessa leikkaus ovat saman ohjelman alikomentoja. Data on DuckDB:n muistikannassa, ja Rust rikastaa siitä pieniä deltoja.

Motiivi. Yksi versioitu ohjelma tekee saman työn samalla tavalla joka kerta, ja sen voi kääntää, testata ja toistaa kokonaisuutena. Erillisillä skripteillä on omat riippuvuutensa ja ajojärjestyksensä. Osmiumilla, zsh:lla ja Pythonilla tehty leikkaus tuotti testiaineiston, jonka laajuutta ei voinut todentaa koodista. Muistinvaraisuus on määritelty osiossa Käsitteet. Sillä on ratkaiseva vaikutus laskemisnopeuteen, koska jokainen vaihe lukee ja kirjoittaa saman kannan tauluja ilman levykäsittelyä, ja Rust rikastaa vain pienen deltan kerrallaan.

Suunnitteluperiaatteet. Rakennus on yksi Rust-ohjelma. Sama ohjelma tuottaa samoista lähteistä samat tiedostot. Tietokantafunktiot ja Rust vuorottelevat saman muistikannan päällä.

Kirjallisuus. Reproducible Builds -hanke, reproducible-builds.org. Jez Humble ja David Farley, Continuous Delivery, 2010.

### 4. GitHubin mainiin yksi PR kerrallaan ja vain merge-sanalla

GitHubin mainiin ei yhdistetä mitään ennen kuin käyttäjä sanoo "merge". Auki on yksi PR kerrallaan. Gitean mainiin yhdistetään suoraan, ja Giteassa sessioilla voi olla rinnakkain omat haaransa, PR:nsä tai repot.

Idea. Rinnakkainen työ tehdään Giteassa. GitHubin mainiin integroidaan sarjassa käyttäjän hyväksymänä.

Motiivi. GitHubin main on julkinen tuote, ja julkaisut tehdään sieltä CI:n tageilla puhelimiin. Jokainen PR testataan CI:ssä nykyistä mainia vasten. Kun auki on monta PR:ää, ensimmäisen yhdistäminen vanhentaa muiden testit, ja konfliktit kasaantuvat. Gitean main on sessioiden muisti, ja sen tarkoitus on, ettei mitään katoa.

Suunnitteluperiaatteet. Hyväksyntä tehdään käyttäjän hyväksyntätestissä. GitHubiin menee vain avoin tuote, muu Giteaan. Sovellus testataan todellisessa maailmassa.

Kirjallisuus. Reinertsen, 2009, ja kanban: keskeneräisen työn raja. Humble ja Farley, 2010: main on aina julkaisukelpoinen.

### 5. Commitit remoteen

Koodi pushataan heti Giteaan ja GitHubiin. Raakadata ja siitä johdetut tiedostot menevät vain Giteaan, eli sessiorepoon. Diff tarkistetaan ennen GitHub-pushia.

Idea. Mikään työ ei jää yhden koneen kansioon, eikä ihmisen liikkumisdata päädy julkiseen repoon.

Motiivi. Worktree tai scratchpad katoaa siivouksessa, levyn täyttyessä tai session päättyessä. Toiset sessiot ja käyttäjä näkevät vain etärepon. Raakadata on oikean ihmisen GPS-jälkeä, josta näkee, missä hän asuu ja liikkuu. Julkisesta reposta julkaistua ei voi luotettavasti perua, joten diffin tarkistus on viimeinen este.

Suunnitteluperiaatteet. GitHubiin menee vain avoin tuote, muu Giteaan. Henkilötietoa ei tuoteta. Liikkumisdata pysyy puhelimessa, ja vienti on käyttäjän valinta. Aineisto säilytetään tai poistetaan sen mukaan, saako sen uudelleen.

Kirjallisuus. EU:n tietosuoja-asetus 2016/679, 5 artiklan tietojen minimointi ja 25 artiklan sisäänrakennettu tietosuoja.

### 6. Ei rebasea

Haarat yhdistetään merge-commiteilla, eikä historiaa kirjoiteta uudelleen. Hylätty push ratkaistaan yhdistämällä etähaara tai kysymällä käyttäjältä.

Idea. Testattu historia säilyy sellaisenaan.

Motiivi. Rebase luo commiteille uudet tunnisteet ja vaatii force-pushin. Samoja haaroja käyttää usea sessio ja agentti, ja kloonit lainaavat objekteja pääreposta. Uudelleenkirjoitus voi hukata toisen session commitit ja rikkoa raporttien ja päätösten commit-viittaukset.

Suunnitteluperiaatteet. Jokaisella luvulla on lähde. Sama ohjelma tuottaa samoista lähteistä samat tiedostot.

Kirjallisuus. Scott Chacon ja Ben Straub, Pro Git, 2. painos, 2014, luku 3.6.

### 7. Vastaa ensimmäisellä lauseella

Vastauksen ensimmäinen lause vastaa kysymykseen. Kun käyttäjä tekee päätöksen, se toteutetaan sellaisenaan ilman varaumia.

Idea. Ehdot toteutetaan kirjaimellisesti, eikä operatiivista tekstiä muokata. Huolet kirjataan erilliseen osioon.

Motiivi. Kun agentti pitää ohjetta lähtökohtana eikä koko vaatimuksena, se muuttaa ehtoja kertomatta siitä, ja muutos paljastuu vasta, kun käyttäjä vertaa tulosta ohjeeseen. Käyttäjän aika on kriittisen polun pullonkaula, koska jokainen vaihe odottaa hänen arviotaan. Erillinen huolet-osio säilyttää sekä ohjeen että huolen.

Suunnitteluperiaatteet. Hyväksyntä tehdään käyttäjän hyväksyntätestissä. Oletetut ongelmat korjataan vasta, kun ne näkyvät datassa. Uusi toteutus kirjoitetaan säännöistä, ei vanhaa koodia kopioimalla.

Kirjallisuus. Waseem AlShikh, Covert Paternalism, IntentBench, Writer Inc., ja i-know-better-than-you.com. Barbara Minto, The Pyramid Principle, 1987. H. P. Grice, Logic and Conversation, 1975. Scrum Guide, 2020.

### 8. Toista agentin luvut ennen kirjaamista

Agentin luvut toistetaan ennen kirjaamista. Myös agentin väite leikatun aineiston laajuudesta tarkistetaan koosta ja kohdemääristä.

Idea. Agentin raportoima luku on väite. Se kirjataan vasta, kun versioitu Rust-alikomento tai committoitu DuckDB-kysely on tuottanut sen uudelleen, ja tulosteen vieressä ovat commit ja syöte. Agentit ohjaavat ajoja ja kantaa, mutta laskenta on koodia, joten se pysyy toistettavana ja idempotenttina. Segmenttien määrä, meta-rivit, aineiston koko ja kohdemäärät ovat deterministisiä. Ajoaika ja muisti vaihtelevat, joten niiden mittaus antaa vaihteluvälin eikä ole hyväksymisehto.

Motiivi. Agentin raportoimaa 9439 segmentin lukua ei tuota yksikään säilynyt ajo, ja 5,5 kilometrin reunuksella leikattu aineisto raportoitiin tarkkana leikkauksena. Toistettu, koodista tuleva luku estää tällaisia väitteitä päätymästä dokumentteihin ja päätöksiin.

Suunnitteluperiaatteet. Jokaisella luvulla on lähde. Sama ohjelma tuottaa samoista lähteistä samat tiedostot.

Kirjallisuus. National Academies of Sciences, Engineering, and Medicine, Reproducibility and Replicability in Science, 2019. Ji ym., Survey of Hallucination in Natural Language Generation, ACM Computing Surveys, 2023.

### 9. Pysäytä vain oma prosessi

Pysäytys tehdään prosessin tunnisteella, ei `pkill`-hakusanalla.

Idea. Oman ajon tunniste otetaan talteen käynnistettäessä, ja vain se pysäytetään.

Motiivi. Samalla koneella ajaa yhtä aikaa usea sessio samannimisiä ohjelmia. Nimihaku osuu kaikkiin, jolloin se voi katkaista toisen session rakennuksen tai jättää puolikkaan tiedoston, josta raportoidaan myöhemmin vääriä lukuja.

Suunnitteluperiaatteet. Sama ohjelma tuottaa samoista lähteistä samat tiedostot. Data luetaan SQL-yhteydellä eikä kantatiedostoa kopioida.

Kirjallisuus. POSIX- ja procps-dokumentaatio, `pkill` ja `kill`. Jerome Saltzer ja Michael Schroeder, The Protection of Information in Computer Systems, 1975, vähimmän oikeuden periaate.

## 3. Uudet säännöt

### 10. Ei uusia mekanismeja ilman tarvetta

Uutta mekanismia, kysymystä tai päätöstä ei lisätä ilman käyttäjän tarvetta. Ehdotus kirjataan huoleksi.

Idea. Työ rajataan käyttäjän tarpeeseen. Mallin oma idea on ehdotus, ei toteutus eikä kysymys käyttäjälle.

Motiivi. Käyttäjälle esitettiin päätettäviksi edellisen session keksimät kysymykset leikatun lähteen muodosta ja verkkohauista, vaikka kumpikaan ei ollut käyttäjän tarve, ja verkkohakujen muutos olisi muuttanut speksiä ilman syytä. Tieverkko-koodisessio aikoi lisätä ympäristömuuttujan TIEVERKKO_KANTA, vaikka tehtävä oli muistinvarainen kanta. Lähde: sessiorepon lessons-learned.md, Päätösten läpikäynti 8.12.2026 illalla ja Opit 8.12.2026, epistemic review -löydösten korjaus.

Suunnitteluperiaatteet. Kenttä tarvitsee käyttötapauksen. Käsittely aloitetaan yksinkertaisimmasta. Oletetut ongelmat korjataan vasta, kun ne näkyvät datassa.

Kirjallisuus. Martin Fowler, Yagni, 2015, https://martinfowler.com/bliki/Yagni.html. Ennakoivan ominaisuuden kustannukset ovat rakentaminen, viivästys, kantokustannus ja korjaus. Fowlerin mukaan todennäköisyys, että ominaisuus on turha, on "at least ⅔".

### 11. Briefin polku ja commit tarkistetaan

Briefissä on koodin polku ja commit, ja ne tarkistetaan komennolla `git -C <polku> log -1` ennen lähettämistä.

Idea. Vastaanottaja työskentelee samalla koodilla, jota lähettäjä tarkoittaa.

Motiivi. Mallinnuskielisessio sai koodin polun pääkansiosta, joka oli commitissa e0764c9 ennen DuckDB-muistikantaa ja delta-tauluja, vaikka nykyinen koodi oli PR #67:n worktreessä. Sessio päätteli vanhasta koodista, että DuckDB on vain luku -tilassa eikä deltoja ole. Lähde: sessiorepon lessons-learned.md, Opit 8.12.2026, epistemic review -löydösten korjaus.

Suunnitteluperiaatteet. Jokaisella luvulla on lähde. Sama ohjelma tuottaa samoista lähteistä samat tiedostot.

Kirjallisuus. Reproducible Builds, Definitions, https://reproducible-builds.org/docs/definition/. Tuki on vain osittainen, koska määritelmä koskee bitilleen samaa käännöstulosta samasta lähdekoodista, ympäristöstä ja ohjeista, eikä briefin tarkistusta.

### 12. Yksi muuttaja tiedostoa kohden

Samoja tiedostoja muuttaa vain yksi sessio tai aliagentti kerrallaan. Koordinaattorin oma muutos tehdään erillisessä työpuussa, ja omistajalle kerrotaan commit, joka sen pitää yhdistää.

Idea. Jokaisella tiedostolla on kerrallaan yksi muuttaja, eikä kahden session muutoksia sekoiteta.

Motiivi. Jaetussa kansiossa tehty `--amend` osui toisen session commitiin, ja se peruttiin ennen pushia. Toimintaohjeen päivitys tehtiin erillisessä työpuussa haaran kärjestä, ja koodisessiolle kerrottiin yhdistettävä commit, eikä konfliktia syntynyt. Lähde: sessiorepon lessons-learned.md, Keruun pysäytysloki, 8.12.2026 ja Opit 8.12.2026, epistemic review -löydösten korjaus.

Suunnitteluperiaatteet. Suoraa suunnitteluperiaatetta ei ole.

Kirjallisuus. Ei luettua lähdettä. Fowlerin CodeOwnership ei tue sääntöä, eikä muita lähteitä luettu.

### 13. Tekemättä jätetylle määrittelyn kohta ja syy

Jos jokin jätetään tekemättä, siihen liitetään määrittelyn kohta ja syy.

Idea. Tekemättä jättäminen on päätös, jonka peruste näkyy.

Motiivi. Alisessio pidätti kaksi skriptiä käyttäjän päätettäväksi kertomatta syytä. Lähde: sessiorepon lessons-learned.md, Opit 8.12.2026, epistemic review -löydösten korjaus.

Suunnitteluperiaatteet. Jokaisella luvulla on lähde. Nimen ja tietoelementin lähde kirjataan.

Kirjallisuus. Michael Nygard, Documenting Architecture Decisions, 2011, https://www.cognitect.com/blog/2011/11/15/documenting-architecture-decisions. Consequences-osioon listataan kaikki seuraukset, ei vain myönteisiä.

### 14. Ennen arkistointia

Ennen arkistointia sessio kirjaa lessons learned -kohdan, pushaa kaikki tiedostot, pysäyttää taustatehtävänsä ja raportoi koordinaattorille.

Idea. Session työ ja opit jäävät etärepoon ennen kuin sessio suljetaan.

Motiivi. Arkistoinnin esti valmistuneen agentin taustakomento, joka oli jäänyt tehtävälistalle. Alisessioiden loppuraportit väittivät pushaamatta olevia committeja, jotka olivat jo Giteassa. Lähde: sessiorepon lessons-learned.md, Keruun pysäytysloki, 8.12.2026.

Suunnitteluperiaatteet. GitHubiin menee vain avoin tuote, muu Giteaan.

Kirjallisuus. Ei luettua lähdettä. Kerthin ja Gawanden alkuperäislähteet eivät olleet luettavissa.

### 15. Oma lähde ensin, ulkoinen lataus vain käyttäjän luvalla

Ensin tarkistetaan oma lähde: lahteet-kansio, Gitea ja GCS. Jos tiedostoa ei ole, käyttäjälle kerrotaan ennen yhteyttä ulkoiseen palveluun, mitä ladataan, arvioitu kesto ja minne tieto tallennetaan, ja lataus tehdään vasta hänen luvallaan. Ladattu tiedosto tallennetaan kerran `.lahde`-tiedoston kanssa (url, haettu, sha256), ja kaikki käyttävät sitä kopiota.

Idea. Sama data ladataan kerran, eikä työ odota verkkoa.

Motiivi. overpass-api.de esti kyselymme pysyvästi 9.12.2026 vähintään 92 pyynnön jälkeen 4.–9.12., vaikka sama data oli levyllä Geofabrikin tiedostona. Agentti haki Helsingin ajorata-aineiston kahdesti. Rakennus hakee Digiroadin julkaisulistan jokaisella ajolla, `hae.rs:157`. Lähde: lessons-learned.md 9.12., issuet 74 ja 75. Käyttäjän sanamuoto: sessiorepon toimintaohje-saannot-15-22.md.

Suunnitteluperiaatteet. Jokaisella luvulla on lähde. Sama ohjelma tuottaa samoista lähteistä samat tiedostot.

Kirjallisuus. Ei luettua lähdettä.

### 16. Spesifikaatio luetaan sanatarkasti

Spesifikaatiota ei tulkita. Vastauksessa lainataan sanatarkka kohta rivinumeroineen. Jos kaksi kohtaa ovat ristiriidassa, molemmat näytetään käyttäjälle, eikä malli ratkaise ristiriitaa itse. Vertailukohta on spesifikaation teksti, ei eilinen tila.

Idea. Malli ei ole asiantuntija, joka päättelee spesifikaation ohi.

Motiivi. Malli väitti rivin `residential,car,bicycle,walk,running` olevan spesifikaation mukainen, vaikka rivi 448 sanoo "Kävely tehdään kumpaankin suuntaan omana segmenttinään". Lähde: lessons-learned.md 9.12. Käyttäjän sanamuoto: sessiorepon toimintaohje-saannot-15-22.md.

Suunnitteluperiaatteet. Jokaisella luvulla on lähde.

Kirjallisuus. Ei luettua lähdettä.

### 17. "Ei ole" vasta haun jälkeen

Ennen kuin sanotaan, ettei jotain ole, haetaan sessiorepo, omat worktreet ja niiden gitignoretut kansiot, scratchpad sekä päätös- ja keskusteluhistoria.

Idea. Puuttuminen on väite, jolla on lähde.

Motiivi. Malli väitti, ettei nauhoitettuja matkoja ole tallessa, vaikka ne olivat worktreen gitignoretussa kansiossa `public/kehitys-alueet/`. Malli väitti myös, ettei kävelijän sijoittamisen ohjetta ole, vaikka se oli sessiorepon tiedostossa kayttotapaukset.md. Lähde: lessons-learned.md 9.12. Käyttäjän sanamuoto: sessiorepon toimintaohje-saannot-15-22.md.

Suunnitteluperiaatteet. Jokaisella luvulla on lähde.

Kirjallisuus. Ei luettua lähdettä.

### 18. Visualisointi samoilla komponenteilla kuin klientissa

Kehityskatselin ja visualisointidatan tuotanto käyttävät sovelluksen omia funktioita, esimerkiksi `app/map.ts` ja `src/`, tuomalla ne. Niitä ei kopioida. Jos funktiota ei voi tuoda, se muutetaan vietäväksi niin, että sovellus toimii kuten ennen.

Idea. Yksi koodipohja: kun klientti kehittyy, visualisoinnit kehittyvät mukana.

Motiivi. Katselimella oli omat tasonsa, eikä se käyttänyt `app/map.ts`:ää. Toteutus commit eded0ae. Käyttäjän sanamuoto: sessiorepon toimintaohje-saannot-15-22.md.

Suunnitteluperiaatteet. Suoraa suunnitteluperiaatetta ei ole.

Kirjallisuus. Ei luettua lähdettä.

### 19. Puhelimesta vain nimetyt tiedot sovittuna aikana

Työasemalla on kopio puhelimen SQLite-kannasta samalla skeemalla. Siihen ladataan vain käyttäjän nimeämät tiedot sovittuna aikana. Ennen latausta näytetään rivimäärä ja koko. Kantatiedostoa ei kopioida, ja visualisoinnit ajetaan työaseman kopiosta.

Idea. Puhelimen dataa ei ladata kokonaan, eikä samaa dataa haeta kahdesti.

Motiivi. Käyttäjän sanamuoto: sessiorepon toimintaohje-saannot-15-22.md.

Suunnitteluperiaatteet. Suoraa suunnitteluperiaatetta ei ole.

Kirjallisuus. Ei luettua lähdettä.

### 20. Agentit Haikulla, koordinaattori ei tee työtä itse

Kaikki työ annetaan agenteille, ja oletusmalli on Haiku. Koordinaattori kirjoittaa ohjeet, tarkistaa agenttien diffit ja kertoo käyttäjälle, mutta ei aja raskaita komentoja itse.

Idea. Tokenit kuluvat halvimmalla mallilla, joka riittää.

Motiivi. Käyttäjän sanamuoto: sessiorepon toimintaohje-saannot-15-22.md.

Suunnitteluperiaatteet. Suoraa suunnitteluperiaatetta ei ole.

Kirjallisuus. Ei luettua lähdettä.

### 21. Agenttien huolet eivät mene käyttäjälle

Agentin avaamat päätökset ja huolet käsittelee koordinaattori. Käyttäjälle esitetään vain hänen tavoitteeseensa liittyvät asiat ilman sisäisiä koodeja, kuten R1 tai F11, eikä häneltä kysytä mitään, mitä hän ei ole pyytänyt.

Idea. Käyttäjän aika menee hänen omiin päätöksiinsä.

Motiivi. Käyttäjän sanamuoto: sessiorepon toimintaohje-saannot-15-22.md.

Suunnitteluperiaatteet. Suoraa suunnitteluperiaatetta ei ole.

Kirjallisuus. Ei luettua lähdettä.

### 22. Kokonaisuus kartalla ennen korjausehdotuksia

Muutos rakennetaan koko alueelle ja katsotaan kartalla kokonaisuutena ennen kuin yksittäisiä kohtia ehdotetaan korjattaviksi. Julkaisun ajankohdan päättää käyttäjä.

Idea. Ei mikromanagerointia ennen kuin on tehty mitään.

Motiivi. Malli ehdotti Heinäsuontien viivahypyn tasoitusta, vaikka kukaan ei ollut nähnyt hyppyä kartalla, sekä julkaisua ja värimuutosta, joita käyttäjä ei pyytänyt. Käyttäjän sanamuoto: sessiorepon toimintaohje-saannot-15-22.md.

Suunnitteluperiaatteet. Oletetut ongelmat korjataan vasta, kun ne näkyvät datassa.

Kirjallisuus. Ei luettua lähdettä.

### 23. Lataus on vain lataus

Latauspyyntö toteutetaan suoraan curlilla, `pmtiles extract` -komennolla tai DuckDB-kyselyllä täsmälleen pyydetylle alueelle. Ohjelmaa ei käännetä eikä ajeta, ellei käyttäjä pyydä. Latausagentin briefissä on alue, työkalu, käyttäjän lupa päivämäärineen ja kielto käyttää ääkkösiä tiedostonimissä.

Idea. Käyttäjä saa pyytämänsä tiedostot pyytämältään alueelta.

Motiivi. 13.12.2026 brief käski käyttää Rust-alikomentoja, ja agentti alkoi kääntää tieverkkoa, mitä ei pyydetty. Toisessa briefissä luki "uusin Protomaps-build", ja agentti latasi koko maailman 140 Gt:n tiedostoa, vaikka käyttäjä pyysi Suomea. Kolmas agentti kieltäytyi lataamasta, koska briefissä ei mainittu käyttäjän lupaa.

Suunnitteluperiaatteet. Valmiista aineistosta rajataan vain tarvittava alue verkosta luettavalla otteella, eikä koko tiedostoa ladata. Valmiista koko maailman tai Euroopan aineistosta tehdään heti Suomen rajaus tai Suomen suorakulmio, eikä laajempaa tiedostoa säilytetä.

Kirjallisuus. Ei luettua lähdettä.

### 24. Lataukset rinnakkain, yksi lähde agenttia kohden

Lataukset ajetaan rinnakkain, ja jokainen lähde saa oman agenttinsa ja oman kansionsa.

Idea. Hidas lähde ei viivästytä muita.

Motiivi. 13.12.2026 käyttäjä kysyi, miksi agentteja oli vain yksi, ja pyysi neljä rinnakkaista latausta.

Suunnitteluperiaatteet. Suoraa suunnitteluperiaatetta ei ole.

Kirjallisuus. Ei luettua lähdettä.

### 25. Jäänteet poistetaan heti

Kun keskeneräinen tai tarpeeton tiedosto on todettu, se poistetaan heti, ja poistosta raportoidaan. Poistoa ei jätetä ehdotukseksi.

Idea. Käyttäjän ei tarvitse pyytää siivousta erikseen.

Motiivi. 13.12.2026 kahdesta jäänteestä kerrottiin, että ne voi poistaa, ja käyttäjä joutui kahdesti pyytämään poistoa.

Suunnitteluperiaatteet. Suoraa suunnitteluperiaatetta ei ole.

Kirjallisuus. Ei luettua lähdettä.

### 26. Käyttäjä päättää scopen

Kysymykseen siitä, mitä jokin vaatii, vastataan luettelolla. Vastaukseen ei liitetä arviota siitä, kannattaako tarve.

Idea. Scope on käyttäjän päätös.

Motiivi. 13.12.2026 kysymykseen karttatiilien rakentamiseen tarvittavasta aineistosta vastattiin aluksi kertomalla, ettei projekti rakenna tiiliä. Käyttäjä vastasi päättävänsä projektin scopen.

Suunnitteluperiaatteet. Sääntö 10, Ei uusia mekanismeja ilman tarvetta. Tarpeen määrittelee käyttäjä.

Kirjallisuus. Ei luettua lähdettä.

### 27. Briefit kirjoitetaan worktreen ulkopuolelle

Briefit kirjoitetaan scratchpadiin tai muualle worktreen ulkopuolelle, ei worktreen kansioon `notes/`. **Päätös 12.12.2026.**

Idea. Worktreessä on vain se, mikä viedään.

Motiivi. orch kirjoitti briefit worktreen kansioon `notes/` ilman YAML-otsaketta, ja pre-push-tarkistus kaatui siihen joka kerta. Kansio siirrettiin pois ennen jokaista vientiä. Lähde: sessiorepon lessons-learned.md, Jatkokohdat ja puhelintesti 9.12.2026 sekä Koordinaattori teki itse, vienti ja hypoteesit 9.12.2026. Sääntö 11 koskee briefin sisältöä.

Suunnitteluperiaatteet. Suoraa suunnitteluperiaatetta ei ole.

Kirjallisuus. Ei luettua lähdettä.

### 28. Karttatarkistukset headless-selaimella, enintään 9 kuvakaappausta

Karttatarkistukset tehdään headless-selaimella, ei selainpaneelissa, jota käyttäjä katsoo. Kartalta otetaan enintään 9 kuvakaappausta. **Päätös 12.12.2026.**

Idea. Käyttäjän katsoma kartta pysyy paikallaan.

Motiivi. Koordinaattori siirteli karttaa selainpaneelissa, jota käyttäjä katsoi. Kuvakaappausten rajan syytä ei ole kirjattu. Lähde: lessons-learned.md, Katselimen regressio ja tarkistus ennen yhdistämistä 9.12.2026. Käyttäjän sanamuoto 9.12.2026 on sessiorepossa.

Suunnitteluperiaatteet. Suoraa suunnitteluperiaatetta ei ole.

Kirjallisuus. Ei luettua lähdettä.

### 29. Malli ei päätä, onko tehtävä valmis

Käyttäjä päättää, onko tehtävä valmis. Tulos verrataan pyynnön jokaiseen sanaan, ja kartan tulos katsotaan kartalta eikä tekniseltä välittäjältä. **Päätös 12.12.2026.**

Idea. Valmius on käyttäjän arvio, ei mallin.

Motiivi. Matkojen visualisointi julistettiin valmiiksi kolme kertaa agentin raportin perusteella, vaikka matkat eivät erottuneet kartalla. Valmiuden peruste oli tasojärjestys eikä se, mitä kartalla näkyi. Lähde: lessons-learned.md, Katselimen regressio ja tarkistus ennen yhdistämistä 9.12.2026, Visualisointi 9.12.2026 ilta. Käyttäjän sanamuoto 9.12.2026 on sessiorepossa.

Suunnitteluperiaatteet. Hyväksyntä tehdään käyttäjän hyväksyntätestissä.

Kirjallisuus. Ei luettua lähdettä.

### 30. Priorisointi liiketoiminta-arvon mukaan, yksi tehtävä kerrallaan

Tehtävät priorisoidaan liiketoiminta-arvon mukaan, ja työ tehdään yksi tehtävä kerrallaan. **Päätös 12.12.2026.**

Idea. Tärkein tehtävä valmistuu ensin.

Motiivi. Käyttäjä odotti kolme tuntia ensimmäistä korjattua karttaa, koska koordinaattori käynnisti rinnalle raportteja, dashboardin ja sprintin. Lähde: lessons-learned.md, Ilta 9.12.2026. Käyttäjän sanamuoto 9.12.2026 on sessiorepossa.

Suunnitteluperiaatteet. Suoraa suunnitteluperiaatetta ei ole.

Kirjallisuus. Ei luettua lähdettä.

### 31. Suunnitelman ja koodin ero tarkistetaan päätöksistä

Ennen kuin suunnitelman ja koodin ero sanotaan poikkeamaksi, päätökset haetaan commit-viesteistä ja dokumenteista. **Päätös 12.12.2026.**

Idea. Ero voi olla päätös, joka on kirjattu muualle kuin suunnitelmaan.

Motiivi. generoi-dot löysi kolme suunniteltua kaarta, joita koodissa ei enää ollut. Ne poistettiin käyttäjän päätöksillä commiteissa a338e97 ja 7899464, joten ne olivat päätöksiä eivätkä poikkeamia. Lähde: lessons-learned.md, Koordinaattori teki itse, vienti ja hypoteesit 9.12.2026.

Suunnitteluperiaatteet. Jokaisella luvulla on lähde.

Kirjallisuus. Ei luettua lähdettä.

### 32. Yhteisen datatiedoston korvaaja ilmoittaa ensin

Kun sessio korvaa tai poistaa yhteisen datakansion tiedoston, se kirjoittaa siitä rivin sessioiden yhteiseen muistiinpanokansioon ennen korvaamista. Rivillä on tiedosto, uusi tiedosto ja syy. **Päätös 13.12.2026.**

Idea. Toinen sessio voi käyttää samaa tiedostoa kesken ajon.

Motiivi. Planetiler-rakennuksen aikana toinen sessio korvasi vesi- ja maapolygonien zip-tiedostot Suomen gpkg-otteilla ilmoittamatta, ja rakennus kaatui. Lähde: sessiorepon lessons-learned.md, Lähdetiedosto vaihtui kesken rakennuksen.

Suunnitteluperiaatteet. Suoraa suunnitteluperiaatetta ei ole.

### 33. Jatko uudelleenkäynnistyksen jälkeen

Uudelleenkäynnistyksen jälkeen tarkistetaan ensin, onko ulkoinen levy kiinni, ja katsotaan levyltä keskeneräiset tiedostot. Agentit käynnistetään samoilla briefeillä, ja niitä ohjeistetaan tekemään keskeneräiset tulokset uudelleen. Koordinaattorille raportoidaan, kun ajot ovat käynnissä.

Idea. Katkennut työ jatkuu ilman, että mitään tehdään kahdesti tai jätetään puolivalmiiksi.

Motiivi. 13.12.2026 kone käynnistettiin uudelleen kesken latausten. Ulkoinen levy ei kiinnittynyt itsestään, ja Overturen rajauksen tulokset jäivät keskeneräisiksi.

Suunnitteluperiaatteet. Sääntö 23, Lataus on vain lataus.

Kirjallisuus. Ei luettua lähdettä.

### 34. Nimet sanoin, koodit vain ohjelmalle

Suunnitelmissa, dokumenteissa ja käyttäjälle kirjoitetuissa viesteissä tehtävät, agentit, säikeet ja luokat nimetään sanoin, esimerkiksi lauttatunnistus. Koodia käytetään vain siellä, missä ohjelma sen lukee, kuten haaran nimessä, tunnisteessa ja CSV-avaimessa. Silloinkin koodi on luettava tunnus, joka koostuu substantiivista ja verbistä, esimerkiksi `lautta-tunnistus`. Tunnus voi alkaa teknologian nimellä, esimerkiksi `python-lautta-tunnistus`. Kirjainnumeroyhdistelmiä, kuten y2, rp2 ja al1, ei käytetä. **Päätös 13.12.2026.**

Idea. Lukija ymmärtää nimen ilman hakua, eivätkä eri sarjojen koodit törmää toisiinsa.

Motiivi. Alisessiot kirjoittivat käyttäjälle tehtäväkoodeja kuten y2, rp2, al1 ja PK1–PK3, ja käyttäjä joutui kysymään, mitä niistä on sovittu. Sama ohje oli annettu jo 18.10.2026, mutta se oli kirjattu vain koordinaattorin muistiin eikä tähän ohjeeseen.

Suunnitteluperiaatteet. Suoraa suunnitteluperiaatetta ei ole.

Kirjallisuus. Ei luettua lähdettä.

### 35. Yhteiset ohjeet kirjataan toimintaohjeeseen samana päivänä

Ohje, joka koskee useampaa sessiota tai agenttia, kirjataan tähän toimintaohjeeseen samana päivänä, kun se annetaan. Pelkkä muistiinpano yhden session muistissa ei riitä. **Päätös 13.12.2026.**

Idea. Jokainen sessio ja agentti lukee saman ohjeen, joten ohjetta ei tarvitse antaa uudelleen.

Motiivi. Lessons learned 13.12.2026. Nimiä koskeva ohje oli annettu jo aiemmin, mutta se oli vain koordinaattorin muistissa, ja alisessiot toistivat saman virheen, katso sääntö 34.

Suunnitteluperiaatteet. Suoraa suunnitteluperiaatetta ei ole.

Kirjallisuus. Ei luettua lähdettä.

### 36. Lähteen CRS asetetaan lukiessa, jos tiedosto ei kerro sitä

Kun lähdetiedosto ei kerro koordinaattijärjestelmäänsä, koordinaattijärjestelmä asetetaan lukuvaiheessa nimenomaisesti, eikä ohjelman oletukseen luoteta. Esimerkiksi Väyläviraston GeoJSON-tiedostoissa ei ole CRS-tietoa, ja koordinaatit ovat ETRS-TM35FIN eli EPSG:3067, vaikka GeoJSONin oletus on WGS 84. **Päätös 13.12.2026.**

Idea. Väärä koordinaattijärjestelmä siirtää koko lähteen väärään paikkaan ilman virheilmoitusta.

Motiivi. Datan arvioinnissa 13.12.2026 todettiin, että Väyläviraston GeoJSON-tiedostoista puuttuu CRS ja koordinaatit ovat EPSG:3067.

Suunnitteluperiaatteet. Fail fast: oletus, joka ei pidä, korvataan nimenomaisella asetuksella lukuvaiheessa.

Kirjallisuus. RFC 7946, The GeoJSON Format, luku 4, jonka mukaan GeoJSONin koordinaattijärjestelmä on WGS 84.

### 37. Kunnan karttapalvelu on toissijainen lähde

Kunnan karttapalvelusta, kuten Sitowise Louhi -palvelusta, haetaan vain kunnan omat tasot, esimerkiksi kaavat, asemakaavatiet, tienimet ja kunnan maaomaisuus. Valtakunnalliset tasot, kuten Lipas, SYKE, Museovirasto, Maanmittauslaitoksen kiinteistöt ja DVV:n rakennukset, haetaan aina alkuperäislähteestä. Johdettu periaatteesta 3 käyttäjän korjauspyynnöstä 13.12.2026.

Idea. Kopio voi olla vanha, rajattu tai katkaistu, eikä sen lisenssi ole tiedossa.

Motiivi. 13.12.2026 kuntien palveluiden valtakunnalliset tasot palauttivat tasan 10 000 kohdetta, virheen 500 tai 504 tai koko Suomen 15,7 miljoonaa rajamerkkiä. Lipaksen kopiossa oli muiden kuntien reittejä ja 242 kaksoiskappaletta. Käyttäjän sanamuoto: sessiorepon loydokset/kuntien-karttapalvelut/README.md.

Suunnitteluperiaatteet. Haku tehdään alkuperäisestä lähteestä. Jokaisella luvulla on lähde.

Kirjallisuus. Ei luettua lähdettä.

### 38. Julkisen palvelun hakutahti

Julkisesta palvelusta haetaan yksi pyyntö kerrallaan, ja pyyntöjen välissä on 1,5 sekuntia ja 0–1 sekunnin satunnaisvaihtelu. Saman palvelun hakuja ei ajeta rinnakkain, vaikka osoite olisi eri kunnan. Verkkokatkon jälkeen odotetaan minuutteja, ja haku pysähtyy kolmen peräkkäisen virheen jälkeen. Haku tunnistautuu omalla User-Agent-nimellään, eikä rajoituksia kierretä.

Idea. Palvelu ei esty eikä kuormitu, ja haku jatkuu katkon jälkeen.

Motiivi. 13.12.2026 kaksi rinnakkaista hakua, noin kuusi pyyntöä sekunnissa, toivat aikakatkoja kunnan palvelusta. Käyttäjän sanamuoto: sessiorepon loydokset/kuntien-karttapalvelut/README.md. Overpass esti kyselymme pysyvästi 9.12.2026, ks. sääntö 15.

Suunnitteluperiaatteet. Suoraa suunnitteluperiaatetta ei ole.

Kirjallisuus. Ei luettua lähdettä.

### 39. Sivutus järjestetään ja kohdemäärä tarkistetaan

Sivutettu haku järjestetään aina pysyvän tunnisteen mukaan. Haun jälkeen haettujen uniikkien kohteiden määrää verrataan palvelun ilmoittamaan määrään. Tasaluku, kuten 10 000, käsitellään palvelimen ylärajana, kunnes toisin todetaan.

Idea. Haettu tiedosto sisältää jokaisen kohteen kerran.

Motiivi. 13.12.2026 Kemiönsaaren liikuntareittien järjestämätön sivutus tuotti 1 242 kohdetta, joista uniikkeja oli 1 000. Sotkamon kahdessa tasossa palvelu ilmoitti tasan 10 000 kohdetta.

Suunnitteluperiaatteet. Jokaisella luvulla on lähde.

Kirjallisuus. OGC Web Feature Service 2.0, sortBy ja numberMatched, https://www.ogc.org/standard/wfs/.

### 40. Karttakuva otetaan vasta, kun tiilet ovat latautuneet

Karttatarkistuksen kuvakaappaus otetaan vasta, kun karttatiilet ovat latautuneet. Headless-Chromessa käytetään todellista odotusta (`--timeout`), ei virtuaaliaikaa, koska virtuaaliaika pysäyttää karttakirjaston työsäikeet. Piilossa olevan sovelluksen selainpaneelin kuvaa ei käytetä todisteena, koska tausta-ajossa kartta ei piirry.

Idea. Tyhjä tai harmaa kuva ei ole todiste viasta.

Motiivi. 13.12.2026 Oskarin taustakartta tulkittiin rikkinäiseksi, koska kuva otettiin ennen hitaiden WMS-tiilten latautumista. Staattisen kartan kolme ensimmäistä headless-kuvaa olivat harmaita virtuaaliajan vuoksi.

Suunnitteluperiaatteet. Suoraa suunnitteluperiaatetta ei ole.

Kirjallisuus. Ei luettua lähdettä.

### 41. Karttatyylit

Luokkavärit otetaan ColorBrewerin värisokeille sopivista paleteista, ja symbolin kontrasti taustaan on vähintään 3:1. Merkitys ei perustu pelkkään väriin, vaan luokilla on lisäksi eri muoto tai viivatyyppi. Tiheille pistetasoille annetaan mittakaavaraja, esimerkiksi zoom 14, ja aluetäytöt ovat läpinäkyviä ohuella reunaviivalla. Oskarissa tyylit tallennetaan tauluun `oskari_maplayer_style`, ja omat ikonit ovat 32 × 32 pikselin SVG-kuvia. **Ehdotus.**

Idea. Kartta on luettava myös värisokealle, eikä tiheä taso peitä muuta karttaa.

Motiivi. 13.12.2026 Kemiönsaaren 18 368 kiinteistötunnusta peittivät staattisen kartan koko kunnan näkymässä.

Suunnitteluperiaatteet. Suoraa suunnitteluperiaatetta ei ole.

Kirjallisuus. WCAG 2.2, 1.4.11 Non-text Contrast, https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html. ColorBrewer, https://colorbrewer2.org/. Oskari style JSON, https://github.com/oskariorg/oskari-docs/blob/master/md/documentation/examples/oskari-style.md.

### 40. Koeajojen data ulkoisella levyllä

Koeajojen syötteet, välitiedostot, tulokset, DuckDB-kannat ja käännöshakemistot ovat ulkoisella levyllä, eivät työaseman levyllä. Ulkoinen levy on exFAT, joten syötekansioista poistetaan `._`-tiedostot ennen ajoa. Jos työkalu ei toimi exFAT:lla, ajo tehdään ulkoisen levyn APFS-levykuvassa. Git-repot pysyvät työaseman levyllä. **Päätös 13.12.2026.**

Idea. Työaseman levy ei täyty koeajoista.

Motiivi. 13.12.2026 työaseman levyllä oli vapaata enää 1,3 Gt, koska rakennusten tulokset, käännöshakemistot ja koeajojen välitiedostot olivat siellä. Karttapullautin kaatui, kun se luki exFAT-levyn `._`-tiedostoja, ja PostgreSQL ei toimi exFAT-levyllä. Lähde: sessiorepon lessons-learned.md.

Suunnitteluperiaatteet. Suoraa suunnitteluperiaatetta ei ole.

Kirjallisuus. Ei luettua lähdettä.

## 4. Käsitteet

Jokainen käsite on **Ehdotus**, kunnes käyttäjä hyväksyy sen.

- **Muistinvaraisuus.** **Ehdotus.** Aktiivinen data on DuckDB:n muistikannassa koko käsittelyn ajan. Jokainen vaihe lukee ja kirjoittaa saman kannan tauluja ilman levykäsittelyä. Lähde: toimintaohjeen 2.1 sääntö 3 ja sessiorepon lessons-learned.md, Opit 8.12.2026, epistemic review -löydösten korjaus.
- **Aluetiedosto.** **Ehdotus.** Yhden postinumeroalueen julkaistava tiedosto, jonka nimessä ovat postinumero, sisällön tiiviste ja yhteensopiva sovellusversio, esimerkiksi `00430-<tiiviste>-v0.1.0.db`. Tiedosto ladataan sellaisenaan, ja sen skeema on tietomalli.md:n segmentti. Lähde: sessiorepon suunnitteluperiaatteet-data.md, periaatteet Alueen versio on sovelluksen versio, ja tiedosto uudistetaan jokaisessa versiossa ja Kannan skeema on lähteensä tietomalli.
- **Delta.** **Ehdotus.** Joukko rivejä, jotka ovat vain uudessa, vain vanhassa tai muuttuneet. Rust lukee kannasta pienen deltan, rikastaa sen ja kirjoittaa sen takaisin kantaan. Lähteen muutosdelta tunnistetaan vertaamalla uutta ja vanhaa lähdetiedostoa. Lähde: sessiorepon toteutussuunnitelma-duckdb-rust.md, osio 3.2 Delta-protokolla, ja suunnitteluperiaatteet-data.md, periaate Tietokantafunktiot ja Rust vuorottelevat saman muistikannan päällä.
- **Ehdokas.** **Ehdotus.** Yhden lähteen arvo kohteen ominaisuudelle, esimerkiksi solmun paikalle, leveydelle tai suojatielle. Ehdokkaat ovat taulussa `ehdokas` sarakkein kohde, ominaisuus, lähde, arvo ja paino, ja niistä äänestetään tulos taulun `aanestys_saanto` säännöillä. Lähde: sessiorepon toteutussuunnitelma-duckdb-rust.md, osio 3.3 Äänestys.

## 5. Päivittyvät osiot

Nämä osiot päivitetään, kun tilanne muuttuu. Viimeksi päivitetty 8.12.2026.

### Päätökset

1. Kahden naapurihypyn sääntö poistetaan koko rajauspolun mukana: rajaussuorakulmio, `LAHDE_BBOX` ja teiden joukot K, N1 ja N2 `lahteet.rs`:ssä. Koko Suomen ajo lukee kaikki tiet, joten solmujen käyttökerrat ovat oikein ilman hyppyjä, eikä tarkasti leikatussa testiaineistossa ole ulkopuolisia teitä. Toteutettu PR #67:ssä, commit b51937e.
2. Leikkausalikomentoa ei tehdä nyt. Tarkasti leikattu testiaineisto on sessiorepossa, ja alikomentoa tarvitaan, kun lähteet päivittyvät tai testialue vaihtuu.
3. Verkkohaut pysyvät speksin mukaisina, eli tieverkot-komento kutsuu hakua.
4. Gitean mainiin yhdistetään ilman merge-sanaa. Merge-sana koskee vain GitHubin mainia.
5. Viiden bugin korjauksista, commit c7e62f2, korjaukset 1 ja 5 pidetään, ja korjaukset 2–4 peruttiin commitissa a338e97. Leikkausluonnosten poisto sessiorepossa, commit 4dc06e1, jää voimaan. Lähde on käyttäjän sana "toteuta muut ehdotukset".
6. Pohjakartta rakennetaan omalla Planetiler-profiililla skriptillä `scripts/pohjakartta/rakenna.sh`. Profiili on Protomaps basemaps 4.15.2 ja patch `scripts/pohjakartta/basemaps-v4.15.2-sujuvuusvilkku.patch`. Alueen 00430 tiedosto sisältää zoomit 11–15, jotka vastaavat alueen leveysasteella mittakaavoja 1:100 000, zoom 11,4, 1:50 000, zoom 12,4, ja 1:10 000, zoom 14,8. Lähde on käyttäjän valinta 13.12.2026 "Yksi tiedosto, zoomit 11–15".
7. Pohjakartan omat kentät ovat OSM:n tageja sellaisenaan ilman omia luokituksia. Esimerkiksi tiekerroksen kenttä on `surface=gravel`. Tieluokka luetaan kentästä `kind_detail`, jossa on OSM:n highway-arvo. Lähde on käyttäjän hyväksyntä 13.12.2026.
8. Omia pohjakarttatiiliä ei vielä kytketä sovellukseen. Ennen sitä tehdään laatutyö. Lähde on käyttäjän sana 13.12.2026 "ei me vielä korvata käytössä olevia tiiliä näillä tiilillä. on vielä paljon laatutyötä ennen kuin nämä on käyttökelpoisia".
9. Kun tyyli värittää pinnan mukaan, OSM:n surface-arvot jaetaan kahteen luokkaan, päällystettyyn ja päällystämättömään. Esimerkiksi `asphalt` on päällystetty ja `gravel` päällystämätön. Värejä ei ole päätetty. Lähde on käyttäjän hyväksyntä 13.12.2026.
10. Ensimmäisen Planetiler-rakennuksen kaatumisen syytä, `MessageInsufficientBufferException`, ei selvitetä. Väliaikaiskansio pidetään sisäisellä levyllä, kuten skripti tekee. Lähde on käyttäjän hyväksyntä 13.12.2026.

### Tila

- PR #67, haara keruun-pysaytysloki, sisältää keruun pysäytyslokin, lupien uudelleentarkistuksen, BOOT_COMPLETED-vastaanottimen, taustasijaintiluvan ja tieverkon korjaukset. Haara on Giteassa ja GitHubissa. Testien tila: CI-ajo https://github.com/jaakkokorhonen/sujuvuusvilkku/actions/runs/48157305366, commit 7283fd3.
- CodeQL:n Python-analyysi poistettiin oletusasetuksesta 9.12.2026 klo 3.06 Suomen aikaa, koska repossa ei ole Python-tiedostoja ja analyysi kaatui PR #67:n CI:ssä. Oletusasetus analysoi kielet actions, c-cpp, java-kotlin, javascript, javascript-typescript, rust ja typescript. Tarkistettu rajapinnasta 9.12.2026.
- Alue 00430 tarkasti leikatulla aineistolla antaa 9188 segmenttiä. Tulostiedosto pysyi tavulleen samana rajauspolun poiston ja bugikorjausten jälkeen.
- Tarkasti leikattu testiaineisto on sessiorepossa polussa `lahteet/tieverkko-testi-2026-12-08/lahteet-00430-raja`. Se on tehty osmiumilla, mikä on vastoin sääntöä 3.
- 9439 segmentin luvun syytä ei voitu todentaa. Selvitys on sessiorepon tiedostossa `loydokset/tieverkon-muodostus/debug-9439.md`.

### Käyttäjän ratkaistavat

## 6. Vaiheet

1. Lue toteutussuunnitelma-duckdb-rust.md, suunnitteluperiaatteet-data.md, sessiorepon lessons-learned.md ja tämä ohje.
2. Tee vain käyttäjän antama tehtävä käyttäjän antamalla datan laajuudella.
3. Aja jokaisen muutoksen jälkeen cargo test ja yksi rakennus tehtävän aineistolla. Raportoi segmenttien määrä, meta-rivit ja ero edelliseen tulokseen koodin tuottamina, ja mittaa ajo komennolla `/usr/bin/time -l`.
4. Commit ja push sääntöjen 4 ja 5 mukaan.
5. Pysähdy jokaisen toteutussuunnitelman vaiheen jälkeen käyttäjän arviota varten.
6. Lopuksi kirjaa lessons learned sessiorepoon, pushaa kaikki tiedostot ja raportoi koordinaattorille.
