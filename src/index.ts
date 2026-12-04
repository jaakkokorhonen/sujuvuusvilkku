import { startRecorder } from './session';
import type { CompactNetwork } from './network';
import type { Fix, Mode, Store } from './types';

export type { Fix, FluencyEntry, Graph, Mode, Store, Traversal, Way } from './types';
export { createWayTraverser, type KulkuFix, type WaySegment } from './kulku';
export { fromGraph, fromSqlite, wayCoordinates, segmentCoordinates, type CompactNetwork, type SqlDatabase } from './network';
export { computeFluency, createFluencyMap, MIN_FLUENCY_DURATION_S } from './fluency';
export { createStore } from './store';
export { startRecorder, createWayTracker, toKulkuFix, toTraversal, MIN_SPEED_KMH, type Recorder } from './session';

/** Syöttää valmiin pistesarjan tallennukseen samalla tavalla kuin puhelin pisteittäin. */
export async function recordFixes(store: Store, network: CompactNetwork, fixes: Fix[], mode: Mode): Promise<void> {
  const recorder = startRecorder(store, network, mode);
  for (const f of fixes) await recorder.push(f);
  recorder.stop();
}
