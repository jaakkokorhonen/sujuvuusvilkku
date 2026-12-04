// Muistissa toimiva tietokanta testejä ja selainversiota varten.
// Puhelimessa sama rajapinta on toteutettu SQLitellä tiedostossa app/sqlite-store.ts.
import type { Interval, Store } from './types';

const copy = (r: Interval): Interval => ({ ...r, end: { ...r.end } });

export function createStore(): Store {
  let rows: Interval[] = [];
  return {
    async addIntervals(list) {
      rows.push(...list.map(copy));
    },
    async intervals() {
      return rows.map(copy);
    },
    async deleteAll() {
      rows = [];
    },
  };
}
