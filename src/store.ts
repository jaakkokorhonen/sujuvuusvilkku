// Muistissa toimiva tietokanta testejä ja selainversiota varten.
// Puhelimessa sama rajapinta on toteutettu SQLitellä tiedostossa app/sqlite-store.ts.
import type { Store, Traversal } from './types';

export function createStore(): Store {
  let rows: Traversal[] = [];
  return {
    async addTraversals(list) {
      rows.push(...list.map((t) => ({ ...t })));
    },
    async traversals() {
      return rows.map((t) => ({ ...t }));
    },
    async deleteAll() {
      rows = [];
    },
  };
}
