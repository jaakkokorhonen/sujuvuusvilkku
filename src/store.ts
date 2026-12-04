// Muistissa toimiva tietokanta testejä ja selainversiota varten.
// Puhelimessa sama rajapinta on toteutettu SQLitellä tiedostossa app/sqlite-store.ts.
import type { Mode, Store, Traversal } from './types';

interface JourneyRow {
  mode: Mode;
  startedAt: number;
  traversals: Traversal[];
}

export function createStore(): Store {
  let rows = new Map<string, JourneyRow>();
  let seq = 0;
  return {
    async startJourney(mode, startedAt) {
      let id: string;
      do id = `matka-${++seq}`; while (rows.has(id));
      rows.set(id, { mode, startedAt, traversals: [] });
      return id;
    },
    async addTraversals(id, list) {
      const r = rows.get(id);
      if (!r) throw new Error(`Matkaa ${id} ei ole`);
      r.traversals.push(...list.map((t) => ({ ...t })));
    },
    async journeyInfo(id) {
      const r = rows.get(id);
      return r && { mode: r.mode, startedAt: r.startedAt };
    },
    async traversals(id) {
      const list = id === undefined ? [...rows.values()] : rows.has(id) ? [rows.get(id)!] : [];
      return list.flatMap((r) => r.traversals.map((t) => ({ ...t })));
    },
    async journeys() {
      return [...rows.keys()];
    },
    async deleteJourney(id) {
      rows.delete(id);
    },
    async deleteAll() {
      rows = new Map();
    },
  };
}
