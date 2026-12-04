// Käyttötapaukset 1 ja 5. Muistissa toimiva tietokanta testejä varten.
// Puhelimessa sama rajapinta on toteutettu SQLitellä tiedostossa app/sqlite-store.ts.
import type { Fix, Mode, Store, Traversal } from './types';

interface JourneyRow {
  mode: Mode;
  startedAt: number;
  finished: boolean;
  fixes: Fix[];
  traversals: Traversal[];
}

export function createStore(): Store {
  let rows = new Map<string, JourneyRow>();
  let seq = 0;
  const row = (id: string) => {
    const r = rows.get(id);
    if (!r) throw new Error(`Matkaa ${id} ei ole`);
    return r;
  };
  return {
    async startJourney(mode, startedAt) {
      let id: string;
      do id = `matka-${++seq}`; while (rows.has(id));
      rows.set(id, { mode, startedAt, finished: false, fixes: [], traversals: [] });
      return id;
    },
    async addFix(id, fix) {
      const r = row(id);
      if (r.fixes.some((f) => f.t === fix.t)) return;
      r.fixes.push({ lon: fix.lon, lat: fix.lat, t: fix.t });
    },
    async addTraversals(id, list) {
      row(id).traversals.push(...list.map((t) => ({ ...t })));
    },
    async finishJourney(id, from, to) {
      const r = row(id);
      r.fixes = from === null || to === null ? [] : r.fixes.filter((f) => f.t >= from && f.t <= to);
      r.finished = true;
    },
    async unfinishedJourneys() {
      return [...rows].filter(([, r]) => !r.finished).map(([id]) => id);
    },
    async journeyInfo(id) {
      const r = rows.get(id);
      return r && { mode: r.mode, startedAt: r.startedAt, finished: r.finished };
    },
    async fixes(id) {
      return (rows.get(id)?.fixes ?? []).map((f) => ({ ...f }));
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
    async exportData() {
      return JSON.stringify({ version: 1, journeys: Object.fromEntries(rows) });
    },
    async importData(data) {
      const parsed = JSON.parse(data) as { version: number; journeys: Record<string, JourneyRow> };
      if (parsed.version !== 1) throw new Error(`Tuntematon varmuuskopioversio ${parsed.version}`);
      for (const [id, r] of Object.entries(parsed.journeys)) rows.set(id, r);
    },
  };
}
