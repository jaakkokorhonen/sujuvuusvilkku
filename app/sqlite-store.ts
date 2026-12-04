// Store-rajapinta SQLitellä. Tallentaa vain jaksojen kuljetut segmentit, ei
// matkoja eikä GPS-pisteitä. Taulu segment on kuvattu tiedostossa
// tietomalli.md, "Kuljettu segmentti". Käyttäytyy kuten src/store.ts:n
// muistitoteutus, jota yksikkötestit vartioivat.
import { CapacitorSQLite, SQLiteConnection, type SQLiteDBConnection } from '@capacitor-community/sqlite';
import type { Mode, Segment, Store } from '../src/index';

const SCHEMA = `
CREATE TABLE IF NOT EXISTS segment (
  start_node TEXT NOT NULL, end_node TEXT NOT NULL, end_timestamp INTEGER NOT NULL, average_speed REAL NOT NULL, mode TEXT NOT NULL
);
`;

export async function createSqliteStore(name = 'sujuvuusvilkku'): Promise<Store> {
  const sqlite = new SQLiteConnection(CapacitorSQLite);
  const db: SQLiteDBConnection = await sqlite.createConnection(name, false, 'no-encryption', 1, false);
  await db.open();
  await db.execute(SCHEMA);
  return {
    async addSegments(list) {
      for (const r of list) {
        await db.run('INSERT INTO segment (start_node, end_node, end_timestamp, average_speed, mode) VALUES (?, ?, ?, ?, ?)', [
          r.start.node,
          r.end.node,
          r.end.timestamp,
          r.averageSpeed,
          r.mode,
        ]);
      }
    },
    async segments() {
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
    async deleteAll() {
      await db.execute('DELETE FROM segment;');
    },
  };
}
