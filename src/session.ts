// Matka puhelimessa: jokainen piste tallennetaan heti, tieosuusmalli ja matkan
// päättymisen tunnistus ajetaan pisteittäin, ja matkan päättyessä aloitus- ja
// lopputieosuuden pisteet poistetaan.
import { createJourneyWatcher } from './journey';
import { createWayTracker } from './tracker';
import type { Fix, Graph, Mode, Store } from './types';

export interface Session {
  readonly journeyId: string;
  /** Palauttaa true, kun matka tunnistettiin päättyneeksi ja päätettiin. */
  push(fix: Fix): Promise<boolean>;
  finish(): Promise<void>;
}

async function attach(store: Store, graph: Graph, journeyId: string, mode: Mode): Promise<Session> {
  const tracker = createWayTracker(graph, { mode });
  const isOver = createJourneyWatcher();
  let from: number | null = null;
  let to: number | null = null;
  let finished = false;
  const remember = (list: { startT: number; endT: number }[]) => {
    for (const t of list) {
      from = from === null ? t.startT : Math.min(from, t.startT);
      to = to === null ? t.endT : Math.max(to, t.endT);
    }
  };
  const session: Session = {
    journeyId,
    async push(fix) {
      if (finished) return true;
      await store.addFix(journeyId, fix);
      const done = tracker.push(fix);
      if (done.length) {
        remember(done);
        await store.addTraversals(journeyId, done);
      }
      if (isOver(fix)) {
        await session.finish();
        return true;
      }
      return false;
    },
    async finish() {
      if (finished) return;
      finished = true;
      tracker.finish();
      await store.finishJourney(journeyId, from, to);
    },
  };
  return session;
}

export async function startSession(store: Store, graph: Graph, mode: Mode, startedAt: number): Promise<Session> {
  return attach(store, graph, await store.startJourney(mode, startedAt), mode);
}

/**
 * Sovelluksen käynnistyessä: keskeneräiset matkat ajetaan uudelleen
 * tieosuusmallin läpi ja päätetään, jotta aloitus- ja lopputieosuuden pisteet
 * poistuvat myös silloin, kun sovellus suljettiin kesken matkan.
 */
export async function recoverUnfinished(store: Store, graph: Graph): Promise<string[]> {
  const ids = await store.unfinishedJourneys();
  for (const id of ids) {
    const info = await store.journeyInfo(id);
    if (!info) continue;
    const fixes = await store.fixes(id);
    const stored = await store.traversals(id);
    const tracker = createWayTracker(graph, { mode: info.mode });
    const all = fixes.sort((a, b) => a.t - b.t).flatMap((f) => tracker.push(f));
    const known = new Set(stored.map((t) => `${t.wayId}:${t.startT}`));
    const missing = all.filter((t) => !known.has(`${t.wayId}:${t.startT}`));
    if (missing.length) await store.addTraversals(id, missing);
    const every = [...stored, ...missing];
    const from = every.length ? Math.min(...every.map((t) => t.startT)) : null;
    const to = every.length ? Math.max(...every.map((t) => t.endT)) : null;
    await store.finishJourney(id, from, to);
  }
  return ids;
}
