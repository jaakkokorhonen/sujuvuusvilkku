// Jatkuva tallennus. Käyttäjä kytkee sen kerran päälle, ja se voi olla päällä
// kuukausia. GPS-pisteet käsitellään vain muistissa. Tienpätkien solmuvälit
// tunnistaa kulku.js:n osista koottu createWayTraverser, ja ne kerätään
// jaksoihin, jotka tallennetaan heti valmistuessaan.
import { createJakso } from './jakso';
import { createWayTraverser, type KulkuFix, type WaySegment } from './kulku';
import type { CompactNetwork } from './network';
import type { Fix, Interval, Mode, Store } from './types';

/** Sovelluksen GPS-piste kulku.js:n fix-muotoon. */
export const toKulkuFix = (fix: Fix): KulkuFix => ({
  type: 'Feature',
  geometry: { type: 'Point', coordinates: [fix.lon, fix.lat] },
  properties: { timestamp: new Date(fix.t) },
});

/** Solmuväli jakson riviksi. */
export const toInterval = (s: WaySegment, mode: Mode): Interval => ({
  way: s.way,
  averageSpeed: s.averageSpeed,
  end: { node: s.end.node, timestamp: s.end.timestamp.getTime() },
  mode,
});

export interface Recorder {
  push(fix: Fix): Promise<void>;
  stop(): void;
}

export function startRecorder(store: Store, network: CompactNetwork, mode: Mode): Recorder {
  const traverseWays = createWayTraverser(network);
  const jakso = createJakso<WaySegment>(
    (s) => s.averageSpeed,
    (s) => s.start.timestamp.getTime(),
    (s) => s.end.timestamp.getTime(),
  );
  let stopped = false;
  return {
    async push(fix) {
      if (stopped) return;
      const done = traverseWays(toKulkuFix(fix)).flatMap((s) => jakso.add(s));
      if (done.length) await store.addIntervals(done.map((s) => toInterval(s, mode)));
    },
    // AVOIN: speksi ei kerro kesken olevasta jaksosta. Kohdan 6 hengessä se
    // hylätään, koska tunnistusta ei enää jatketa.
    stop() {
      stopped = true;
    },
  };
}
