import { startSession } from './session';
import type { Fix, Graph, Mode, Store } from './types';

export type { Fix, FluencyEntry, Graph, Mode, Store, Traversal, Way } from './types';
export { createJourneyWatcher } from './journey';
export { createWayTracker, usableBy } from './tracker';
export { computeFluency, createFluencyMap, MIN_FLUENCY_LENGTH_M } from './fluency';
export { createStore } from './store';
export { recoverUnfinished, startSession, type Session } from './session';
export { toGeoJson, toGpx } from './export';

/**
 * Tallentaa valmiin pistesarjan matkana samalla tavalla kuin puhelin tekee
 * pisteittäin: aloitus- ja lopputieosuuden pisteet poistetaan.
 */
export async function recordJourney(store: Store, graph: Graph, fixes: Fix[], mode: Mode): Promise<string> {
  const session = await startSession(store, graph, mode, fixes[0]?.t ?? 0);
  for (const f of fixes) await session.push(f);
  await session.finish();
  return session.journeyId;
}
