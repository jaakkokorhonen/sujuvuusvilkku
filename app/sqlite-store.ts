// Store-rajapinta SQLitellä. Tallentaa vain jaksojen kuljetut segmentit, ei
// matkoja. GPS-pisteitä ei vielä tallenneta, raakadatan tallennus on suunniteltu
// tiedoston tietomalli.md osiossa Raakadata ja issuessa 13. Taulu segment on kuvattu tiedostossa
// tietomalli.md, "Kuljettu segmentti". Käyttäytyy kuten src/store.ts:n
// muistitoteutus, jota yksikkötestit vartioivat.
import { CapacitorSQLite, SQLiteConnection, type SQLiteDBConnection } from '@capacitor-community/sqlite';
import type { Mode, Segment, Store } from '../src/index';

const SCHEMA = `
CREATE TABLE IF NOT EXISTS segment (
  start_node TEXT NOT NULL, end_node TEXT NOT NULL, end_timestamp INTEGER NOT NULL, average_speed REAL NOT NULL, mode TEXT NOT NULL
);
`;

/** onChange kutsutaan aina, kun segmenttejä on lisätty tai poistettu; sillä päivitetään tallennuksen ilmoitus. */
export async function createSqliteStore(onChange: () => Promise<void> = async () => {}, name = 'sujuvuusvilkku'): Promise<Store> {
  const sqlite = new SQLiteConnection(CapacitorSQLite);
  // Natiiviyhteys säilyy WebView-sivun uudelleenlatauksen yli, mutta JS-puolen
  // yhteyskartta tyhjenee. Pluginin dokumentaation mukaan
  // (@capacitor-community/sqlite 8.1.1, dist/esm/definitions.d.ts,
  // ISQLiteConnection: checkConnectionsConsistency, isConnection,
  // retrieveConnection; SQLiteDBConnection: isDBOpen)
  // checkConnectionsConsistency poistaa epäjohdonmukaiset yhteydet, minkä
  // jälkeen olemassa oleva yhteys haetaan tai uusi luodaan.
  const consistent = (await sqlite.checkConnectionsConsistency()).result;
  const exists = (await sqlite.isConnection(name, false)).result;
  const db: SQLiteDBConnection =
    consistent && exists
      ? await sqlite.retrieveConnection(name, false)
      : await sqlite.createConnection(name, false, 'no-encryption', 1, false);
  if (!(await db.isDBOpen()).result) await db.open();
  await db.execute(SCHEMA);
  return {
    async add(list) {
      for (const r of list) {
        await db.run('INSERT INTO segment (start_node, end_node, end_timestamp, average_speed, mode) VALUES (?, ?, ?, ?, ?)', [
          r.start.node,
          r.end.node,
          r.end.timestamp,
          r.averageSpeed,
          r.mode,
        ]);
      }
      await onChange();
    },
    async getAll() {
      const rows = (await db.query('SELECT * FROM segment')).values ?? [];
      return rows.map(
        (r): Segment => ({
          start: { node: String(r.start_node) },
          end: { node: String(r.end_node), timestamp: Number(r.end_timestamp) },
          averageSpeed: Number(r.average_speed),
          mode: r.mode as Mode,
        }),
      );
    },
    async clear() {
      await db.execute('DELETE FROM segment;');
      await onChange();
    },
  };
}
