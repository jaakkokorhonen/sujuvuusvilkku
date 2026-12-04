// Jatkuva tallennus. Käyttäjä kytkee sen kerran päälle, ja se voi olla päällä
// kuukausia. GPS-pisteet käsitellään vain muistissa, ja vain tunnistetut
// tieosuudet tallennetaan heti valmistuessaan.
import { createWayTracker } from './tracker';
import type { CompactNetwork } from './network';
import type { Fix, Mode, Store } from './types';

/**
 * Hitain tallennettava nopeus, km/h. Tätä hitaammin kuljettua tieosuutta ei
 * tallenneta. Käyttäjän päätös 4.12.2026: "ei kotipiha tallennu kun siinä ei ole
 * osm tietä. kaksi tuntia kotona on alle 3km/h."
 */
export const MIN_SPEED_KMH = 3;

export interface Recorder {
  push(fix: Fix): Promise<void>;
  stop(): void;
}

export function startRecorder(store: Store, network: CompactNetwork, mode: Mode): Recorder {
  const tracker = createWayTracker(network, { mode });
  let stopped = false;
  return {
    async push(fix) {
      if (stopped) return;
      const done = tracker.push(fix).filter((t) => t.speedMps * 3.6 >= MIN_SPEED_KMH);
      if (done.length) await store.addTraversals(done);
    },
    stop() {
      stopped = true;
      tracker.finish();
    },
  };
}
