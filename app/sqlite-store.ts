// Store-rajapinta SQLitellä. Tallentaa vain tunnistetut tieosuudet, ei matkoja
// eikä GPS-pisteitä. Käyttäytyy kuten src/store.ts:n muistitoteutus, jota
// yksikkötestit vartioivat.
import { CapacitorSQLite, SQLiteConnection, type SQLiteDBConnection } from '@capacitor-community/sqlite';
import type { Mode, Store, Traversal } from '../src/index';

const SCHEMA = `
CREATE TABLE IF NOT EXISTS traversal (
  way_id TEXT NOT NULL, segment TEXT NOT NULL DEFAULT '', start_t INTEGER NOT NULL, end_t INTEGER NOT NULL,
  length_m REAL NOT NULL, speed_mps REAL NOT NULL, mode TEXT NOT NULL
);
`;

export async function createSqliteStore(name = 'sujuvuusvilkku'): Promise<Store> {
  const sqlite = new SQLiteConnection(CapacitorSQLite);
  const db: SQLiteDBConnection = await sqlite.createConnection(name, false, 'no-encryption', 1, false);
  await db.open();
  await db.execute(SCHEMA);
  // Aiemmat versiot loivat taulun ilman segment-saraketta.
  const cols = (await db.query('PRAGMA table_info(traversal)')).values ?? [];
  if (!cols.some((c) => c.name === 'segment')) await db.execute("ALTER TABLE traversal ADD COLUMN segment TEXT NOT NULL DEFAULT '';");
  return {
    async addTraversals(list) {
      for (const t of list) {
        await db.run(
          'INSERT INTO traversal (way_id, segment, start_t, end_t, length_m, speed_mps, mode) VALUES (?, ?, ?, ?, ?, ?, ?)',
          [t.wayId, t.segment, t.startT, t.endT, t.lengthM, t.speedMps, t.mode],
        );
      }
    },
    async traversals() {
      const rows = (await db.query('SELECT * FROM traversal')).values ?? [];
      return rows.map((r): Traversal => ({
        wayId: String(r.way_id),
        // Vanhoilla riveillä ei ole tieosuutta, joten ne ryhmitellään tien mukaan.
        segment: String(r.segment || r.way_id),
        startT: Number(r.start_t),
        endT: Number(r.end_t),
        lengthM: Number(r.length_m),
        speedMps: Number(r.speed_mps),
        mode: r.mode as Mode,
      }));
    },
    async deleteAll() {
      await db.execute('DELETE FROM traversal;');
    },
  };
}
