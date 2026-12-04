// Matka puhelimessa. GPS-pisteet käsitellään vain muistissa: tieosuusmalli ja
// matkan päättymisen tunnistus ajetaan pisteittäin, ja vain tunnistetut
// tieosuudet tallennetaan heti. Aloitus- ja lopputieosuus eivät koskaan valmistu,
// joten niistä ei tallennu mitään.
import { createJourneyWatcher } from './journey';
import { createWayTracker } from './tracker';
import type { Fix, Graph, Mode, Store } from './types';

export interface Session {
  readonly journeyId: string;
  /** Palauttaa true, kun matka tunnistettiin päättyneeksi ja päätettiin. */
  push(fix: Fix): Promise<boolean>;
  finish(): Promise<void>;
}

export async function startSession(store: Store, graph: Graph, mode: Mode, startedAt: number): Promise<Session> {
  const journeyId = await store.startJourney(mode, startedAt);
  const tracker = createWayTracker(graph, { mode });
  const isOver = createJourneyWatcher();
  let finished = false;
  const session: Session = {
    journeyId,
    async push(fix) {
      if (finished) return true;
      const done = tracker.push(fix);
      if (done.length) await store.addTraversals(journeyId, done);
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
    },
  };
  return session;
}
