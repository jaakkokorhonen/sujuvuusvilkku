// Store-rajapinta SQLitellä. Tallentaa vain jaksojen solmuvälit, ei matkoja
// eikä GPS-pisteitä. Käyttäytyy kuten src/store.ts:n muistitoteutus, jota
// yksikkötestit vartioivat.
import { CapacitorSQLite, SQLiteConnection, type SQLiteDBConnection } from '@capacitor-community/sqlite';
import type { Interval, Mode, Store } from '../src/index';

const SCHEMA = `
CREATE TABLE IF NOT EXISTS interval (
  way TEXT NOT NULL, average_speed REAL NOT NULL, end_node TEXT NOT NULL, end_timestamp INTEGER NOT NULL, mode TEXT NOT NULL
);
`;

export async function createSqliteStore(name = 'sujuvuusvilkku'): Promise<Store> {
  const sqlite = new SQLiteConnection(CapacitorSQLite);
  const db: SQLiteDBConnection = await sqlite.createConnection(name, false, 'no-encryption', 1, false);
  await db.open();
  await db.execute(SCHEMA);
  return {
    async addIntervals(list) {
      for (const r of list) {
        await db.run('INSERT INTO interval (way, average_speed, end_node, end_timestamp, mode) VALUES (?, ?, ?, ?, ?)', [
          r.way,
          r.averageSpeed,
          r.end.node,
          r.end.timestamp,
          r.mode,
        ]);
      }
    },
    async intervals() {
      const rows = (await db.query('SELECT * FROM interval')).values ?? [];
      return rows.map(
        (r): Interval => ({
          way: String(r.way),
          averageSpeed: Number(r.average_speed),
          end: { node: String(r.end_node), timestamp: Number(r.end_timestamp) },
          mode: r.mode as Mode,
        }),
      );
    },
    async deleteAll() {
      await db.execute('DELETE FROM interval;');
    },
  };
}
