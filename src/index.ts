import { startRecorder } from './session';
import type { CompactNetwork } from './network';
import type { Fix, Mode, Store } from './types';

export type { Fix, FluencyEntry, Graph, Mode, Segment, Store, Way } from './types';
export { createWayTraverser, type KulkuFix, type KulkuSegment } from './kulku';
export { allowsMode, decodeGeometry, fromGraph, modeBits, fromSqlite, nodeIdOf, segmentCoordinates, segmentPoints, type CompactNetwork, type SqlDatabase } from './network';
export { computeFluency, createFluencyMap } from './fluency';
export { createJakso, speedClass, SPEED_STEPS_KMH, MIN_SPEED_KMH, MIN_FLUENCY_DURATION_S } from './jakso';
export { createStore } from './store';
export { startRecorder, toKulkuFix, type Recorder } from './session';

/** Syöttää valmiin pistesarjan tallennukseen samalla tavalla kuin puhelin pisteittäin. */
export async function recordFixes(store: Store, network: CompactNetwork, fixes: Fix[], mode: Mode): Promise<void> {
  const recorder = startRecorder(store, network, mode);
  for (const f of fixes) await recorder.push(f);
  recorder.stop();
}
