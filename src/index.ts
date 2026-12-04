import { startRecorder } from './session';
import type { Fix, Graph, Mode, Store } from './types';

export type { Fix, FluencyEntry, Graph, Mode, Store, Traversal, Way } from './types';
export { createWayTracker } from './tracker';
export { computeFluency, createFluencyMap, MIN_FLUENCY_LENGTH_M } from './fluency';
export { createStore } from './store';
export { startRecorder, type Recorder } from './session';

/** Syöttää valmiin pistesarjan tallennukseen samalla tavalla kuin puhelin pisteittäin. */
export async function recordFixes(store: Store, graph: Graph, fixes: Fix[], mode: Mode): Promise<void> {
  const recorder = startRecorder(store, graph, mode);
  for (const f of fixes) await recorder.push(f);
  recorder.stop();
}
