---
title: "Testit"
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
    change: Frontmatter lisätty
classification: public
---

# Testit

Testit on johdettu käyttäjän poluista. Määrittely on tiedostossa [kayttajapolut.md](kayttajapolut.md), jossa jokaisen polun alla ovat sen yksikkö- ja laitetestit.

- **Yksikkötestit** ajetaan komennolla `npm test`.
- **Laitetestit** ajetaan puhelimessa käsin.

Testien toleranssit, ohitusaika ±5 s ja nopeus ±1 km/h, sekä segmenttien seurannan raja-arvot ovat oletuksia, jotka validoidaan oikealla datalla issuessa https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/6.

Keinotekoisia GPS-jälkiä ajavat testit on poistettu, katso [kayttajapolut.md](kayttajapolut.md) osio "Poistetut testit".
