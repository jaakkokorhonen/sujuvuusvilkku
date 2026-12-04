// Jatkuva tallennus. Käyttäjä kytkee sen kerran päälle, ja se voi olla päällä
// kuukausia. GPS-pisteet käsitellään vain muistissa, ja vain tunnistetut
// tieosuudet tallennetaan heti valmistuessaan. Tieosuudet tunnistaa kulku.js:n
// createWayTraverser.
import { createWayTraverser, type KulkuFix, type WaySegment } from './kulku';
import type { CompactNetwork } from './network';
import type { Fix, Mode, Store, Traversal } from './types';

/**
 * Hitain tallennettava nopeus, km/h. Tätä hitaammin kuljettua tieosuutta ei
 * tallenneta. Käyttäjän päätös 4.12.2026: "ei kotipiha tallennu kun siinä ei ole
 * osm tietä. kaksi tuntia kotona on alle 3km/h."
 */
export const MIN_SPEED_KMH = 3;

/** Sovelluksen GPS-piste kulku.js:n fix-muotoon. */
export const toKulkuFix = (fix: Fix): KulkuFix => ({
  type: 'Feature',
  geometry: { type: 'Point', coordinates: [fix.lon, fix.lat] },
  properties: { timestamp: new Date(fix.t) },
});

/** Kirjaston tulos sovelluksen Traversal-tyypiksi. */
export const toTraversal = (s: WaySegment, mode: Mode): Traversal => ({
  wayId: s.wayId,
  segment: s.segment,
  startT: s.start.timestamp.getTime(),
  endT: s.end.timestamp.getTime(),
  lengthM: s.lengthInMeters,
  speedMps: s.averageSpeed,
  mode,
});

/** Tieosuuksien tunnistus sovelluksen tyypeillä. */
export function createWayTracker(network: CompactNetwork, mode: Mode) {
  const traverseWays = createWayTraverser(network);
  return (fix: Fix): Traversal[] => traverseWays(toKulkuFix(fix)).map((s) => toTraversal(s, mode));
}

export interface Recorder {
  push(fix: Fix): Promise<void>;
  stop(): void;
}

export function startRecorder(store: Store, network: CompactNetwork, mode: Mode): Recorder {
  const track = createWayTracker(network, mode);
  let stopped = false;
  return {
    async push(fix) {
      if (stopped) return;
      const done = track(fix).filter((t) => t.speedMps * 3.6 >= MIN_SPEED_KMH);
      if (done.length) await store.addTraversals(done);
    },
    // Kesken oleva lopputieosuus hylätään, koska tunnistusta ei enää jatketa.
    stop() {
      stopped = true;
    },
  };
}
