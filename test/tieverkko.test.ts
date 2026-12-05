// Polku: oman sujuvuuden katselu, rivi "Tieverkon rakennuksen jälkeen jokainen
// segmentti yksilöityy alku- ja loppusolmullaan, paitsi samojen solmujen
// väliset suorat." Suunnatussa tieverkossa yksilöivä on (alkusolmu, loppusolmu,
// liikkumismuoto), tietomalli.md Segmentti tieverkossa. Segmentit ovat suunnattuja, joten yksilöivä pari on
// järjestetty (alkusolmu, loppusolmu): kaksisuuntaisen tien vastasuunnan rivi
// on eri pari eikä kaksoiskappale. Testi lukee sovelluksen mukana tulevan tieverkkotiedoston.
import { readFileSync } from 'node:fs';
import initSqlJs from 'sql.js';
import { describe, expect, it } from 'vitest';
import { modeBits } from '../src/index';

describe('Tieverkko', () => {
  it('jokainen segmentti yksilöityy alku- ja loppusolmullaan, paitsi samojen solmujen väliset suorat', async () => {
    const SQL = await initSqlJs();
    const db = new SQL.Database(readFileSync('public/assets/databases/tieverkkoSQLite.db'));
    // Renkaat ja silmukat on pilkottu, joten yksikään segmentti ei ala ja pääty samaan solmuun.
    expect(db.exec('SELECT COUNT(*) FROM segment WHERE start_node = end_node')[0].values[0][0]).toBe(0);
    // Kuljettu segmentti on (alkusolmu, loppusolmu, liikkumismuoto). Saman
    // suunnatun solmuparin rivit, esimerkiksi ajorata ja pyöräkaista, eroavat
    // liikkumismuodoltaan, paitsi suorat kahden pisteen segmentit, jotka ovat
    // sama viiva. Geometria on kaksi Int32-paria pistettä kohden, joten suora on 16 tavua.
    const seen = new Map<string, number>();
    let clashes = 0;
    for (const [a, b, len, tags] of db.exec('SELECT start_node, end_node, LENGTH(geometry), tags FROM segment')[0].values) {
      if ((len as number) <= 16) continue;
      // sidewalk=both-kadun molemmat jalkakäytävät ovat samalla solmuparilla.
      // Päällekkäisyys ei haittaa. Päätös 5.12.2026, tietomalli.md, osio Segmentti tieverkossa.
      if (String(tags).split(',')[0] === 'footway') continue;
      const bits = modeBits(String(tags));
      const key = `${a} ${b}`;
      if ((seen.get(key) ?? 0) & bits) clashes++;
      seen.set(key, (seen.get(key) ?? 0) | bits);
    }
    expect(clashes).toBe(0);
    expect(db.exec("SELECT value FROM meta WHERE key = 'directed'")[0].values[0][0]).toMatch(/^true/);
    db.close();
  });
});
