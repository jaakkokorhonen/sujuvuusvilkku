// Polku: oman sujuvuuden katselu, rivi "Tieverkon rakennuksen jälkeen jokainen
// segmentti yksilöityy alku- ja loppusolmullaan, paitsi samojen solmujen
// väliset suorat." Testi lukee sovelluksen mukana tulevan tieverkkotiedoston.
import { readFileSync } from 'node:fs';
import initSqlJs from 'sql.js';
import { describe, expect, it } from 'vitest';

describe('Tieverkko', () => {
  it('jokainen segmentti yksilöityy alku- ja loppusolmullaan, paitsi samojen solmujen väliset suorat', async () => {
    const SQL = await initSqlJs();
    const db = new SQL.Database(readFileSync('public/assets/databases/tieverkkoSQLite.db'));
    // Renkaat ja silmukat on pilkottu, joten yksikään segmentti ei ala ja pääty samaan solmuun.
    expect(db.exec('SELECT COUNT(*) FROM segment WHERE start_node = end_node')[0].values[0][0]).toBe(0);
    // Saman solmuparin segmentit ovat vain suoria kahden pisteen segmenttejä.
    // Geometria on kaksi Int32-paria pistettä kohden, joten suora on 16 tavua.
    const curved = db.exec(`
      SELECT COUNT(*) FROM segment s JOIN (
        SELECT MIN(start_node, end_node) a, MAX(start_node, end_node) b FROM segment
        GROUP BY a, b HAVING COUNT(*) > 1
      ) d ON MIN(s.start_node, s.end_node) = d.a AND MAX(s.start_node, s.end_node) = d.b
      WHERE LENGTH(s.geometry) > 16`)[0].values[0][0];
    expect(curved).toBe(0);
    db.close();
  });
});
