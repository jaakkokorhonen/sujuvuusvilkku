// Muistissa toimiva tietokanta testejä ja selainversiota varten.
// Puhelimessa sama rajapinta on toteutettu SQLitellä tiedostossa app/sqlite-store.ts.
import type { Segment, Store } from './types';

const copy = (r: Segment): Segment => ({ ...r, start: { ...r.start }, end: { ...r.end } });

export function createStore(): Store {
  let rows: Segment[] = [];
  return {
    async add(list) {
      rows.push(...list.map(copy));
    },
    async getAll() {
      return rows.map(copy);
    },
    async clear() {
      rows = [];
    },
  };
}
