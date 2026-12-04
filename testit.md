# Testit

Testit on johdettu käyttäjän poluista. Määrittely on tiedostossa [kayttajapolut.md](kayttajapolut.md), jossa jokaisen polun alla ovat sen yksikkö- ja laitetestit.

- **Yksikkötestit** ajetaan komennolla `npm test`.
- **Laitetestit** ajetaan puhelimessa käsin.

Testien toleranssit, ohitusaika ±5 s ja nopeus ±1 km/h, sekä tieosuusmallin raja-arvot ovat oletuksia, jotka validoidaan oikealla datalla issuessa https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/6.
