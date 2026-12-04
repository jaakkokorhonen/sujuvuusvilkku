// Store-rajapinta SQLitellä. Sama käyttäytyminen kuin src/store.ts:n muistitoteutuksella,
// jota yksikkötestit vartioivat.
import { CapacitorSQLite, SQLiteConnection, type SQLiteDBConnection } from '@capacitor-community/sqlite';
import type { Fix, Mode, Store, Traversal } from '../src/index';

const SCHEMA = `
CREATE TABLE IF NOT EXISTS journey (
  id TEXT PRIMARY KEY, mode TEXT NOT NULL, started_at INTEGER NOT NULL, finished INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS fix (
  journey_id TEXT NOT NULL REFERENCES journey(id) ON DELETE CASCADE,
  t INTEGER NOT NULL, lon REAL NOT NULL, lat REAL NOT NULL,
  PRIMARY KEY (journey_id, t)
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

  const store: Store = {
    async startJourney(mode, startedAt) {
      const id = `matka-${startedAt}-${Math.random().toString(36).slice(2, 8)}`;
      await db.run('INSERT INTO journey (id, mode, started_at) VALUES (?, ?, ?)', [id, mode, startedAt]);
      return id;
    },
    async addFix(id, f) {
      await db.run('INSERT OR IGNORE INTO fix (journey_id, t, lon, lat) VALUES (?, ?, ?, ?)', [id, f.t, f.lon, f.lat]);
    },
    async addTraversals(id, list) {
      for (const t of list) {
        await db.run(
          'INSERT INTO traversal (journey_id, way_id, start_t, end_t, length_m, speed_mps, mode) VALUES (?, ?, ?, ?, ?, ?, ?)',
          [id, t.wayId, t.startT, t.endT, t.lengthM, t.speedMps, t.mode],
        );
      }
    },
    async finishJourney(id, from, to) {
      if (from === null || to === null) await db.run('DELETE FROM fix WHERE journey_id = ?', [id]);
      else await db.run('DELETE FROM fix WHERE journey_id = ? AND (t < ? OR t > ?)', [id, from, to]);
      await db.run('UPDATE journey SET finished = 1 WHERE id = ?', [id]);
    },
    async unfinishedJourneys() {
      return (await rows('SELECT id FROM journey WHERE finished = 0')).map((r) => String(r.id));
    },
    async journeyInfo(id) {
      const [r] = await rows('SELECT mode, started_at, finished FROM journey WHERE id = ?', [id]);
      return r && { mode: r.mode as Mode, startedAt: Number(r.started_at), finished: Number(r.finished) === 1 };
    },
    async fixes(id) {
      return (await rows('SELECT t, lon, lat FROM fix WHERE journey_id = ? ORDER BY t', [id])).map(
        (r): Fix => ({ t: Number(r.t), lon: Number(r.lon), lat: Number(r.lat) }),
      );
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
      await db.execute('DELETE FROM traversal; DELETE FROM fix; DELETE FROM journey;');
    },
    async exportData() {
      const journeys: Record<string, unknown> = {};
      for (const id of await store.journeys()) {
        const info = await store.journeyInfo(id);
        journeys[id] = { ...info, fixes: await store.fixes(id), traversals: await store.traversals(id) };
      }
      return JSON.stringify({ version: 1, journeys });
    },
    async importData(data) {
      const parsed = JSON.parse(data) as {
        version: number;
        journeys: Record<string, { mode: Mode; startedAt: number; finished: boolean; fixes: Fix[]; traversals: Traversal[] }>;
      };
      if (parsed.version !== 1) throw new Error(`Tuntematon varmuuskopioversio ${parsed.version}`);
      for (const [id, j] of Object.entries(parsed.journeys)) {
        await db.run('INSERT OR REPLACE INTO journey (id, mode, started_at, finished) VALUES (?, ?, ?, ?)', [id, j.mode, j.startedAt, j.finished ? 1 : 0]);
        for (const f of j.fixes) await store.addFix(id, f);
        await store.addTraversals(id, j.traversals);
      }
    },
  };
  return store;
}
