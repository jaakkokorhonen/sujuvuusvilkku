// Store-rajapinta SQLitellä. Tallentaa vain matkat ja niiden tunnistetut
// tieosuudet, ei GPS-pisteitä. Käyttäytyy kuten src/store.ts:n muistitoteutus,
// jota yksikkötestit vartioivat.
import { CapacitorSQLite, SQLiteConnection, type SQLiteDBConnection } from '@capacitor-community/sqlite';
import type { Mode, Store, Traversal } from '../src/index';

const SCHEMA = `
CREATE TABLE IF NOT EXISTS journey (
  id TEXT PRIMARY KEY, mode TEXT NOT NULL, started_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS traversal (
  journey_id TEXT NOT NULL REFERENCES journey(id) ON DELETE CASCADE,
  way_id TEXT NOT NULL, start_t INTEGER NOT NULL, end_t INTEGER NOT NULL,
  length_m REAL NOT NULL, speed_mps REAL NOT NULL, mode TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS traversal_journey ON traversal(journey_id);
`;

const toTraversal = (r: Record<string, unknown>): Traversal => ({
  wayId: String(r.way_id),
  startT: Number(r.start_t),
  endT: Number(r.end_t),
  lengthM: Number(r.length_m),
  speedMps: Number(r.speed_mps),
  mode: r.mode as Mode,
});

export async function createSqliteStore(name = 'sujuvuusvilkku'): Promise<Store> {
  const sqlite = new SQLiteConnection(CapacitorSQLite);
  const db: SQLiteDBConnection = await sqlite.createConnection(name, false, 'no-encryption', 1, false);
  await db.open();
  await db.execute('PRAGMA foreign_keys = ON;', false);
  await db.execute(SCHEMA);
  const rows = async (sql: string, values: unknown[] = []) => (await db.query(sql, values)).values ?? [];

  return {
    async startJourney(mode, startedAt) {
      const id = `matka-${startedAt}-${Math.random().toString(36).slice(2, 8)}`;
      await db.run('INSERT INTO journey (id, mode, started_at) VALUES (?, ?, ?)', [id, mode, startedAt]);
      return id;
    },
    async addTraversals(id, list) {
      for (const t of list) {
        await db.run(
          'INSERT INTO traversal (journey_id, way_id, start_t, end_t, length_m, speed_mps, mode) VALUES (?, ?, ?, ?, ?, ?, ?)',
          [id, t.wayId, t.startT, t.endT, t.lengthM, t.speedMps, t.mode],
        );
      }
    },
    async journeyInfo(id) {
      const [r] = await rows('SELECT mode, started_at FROM journey WHERE id = ?', [id]);
      return r && { mode: r.mode as Mode, startedAt: Number(r.started_at) };
    },
    async traversals(id) {
      const list = id === undefined
        ? await rows('SELECT * FROM traversal ORDER BY start_t')
        : await rows('SELECT * FROM traversal WHERE journey_id = ? ORDER BY start_t', [id]);
      return list.map(toTraversal);
    },
    async journeys() {
      return (await rows('SELECT id FROM journey ORDER BY started_at DESC')).map((r) => String(r.id));
    },
    async deleteJourney(id) {
      await db.run('DELETE FROM journey WHERE id = ?', [id]);
    },
    async deleteAll() {
      await db.execute('DELETE FROM traversal; DELETE FROM journey;');
    },
  };
}
