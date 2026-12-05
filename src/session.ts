// Jatkuva tallennus. Käyttäjä kytkee sen kerran päälle, ja se voi olla päällä
// kuukausia. GPS-pisteet käsitellään vain muistissa. Kuljetut segmentit
// tunnistaa kulku.js:n osista koottu createWayTraverser, ja ne kerätään
// jaksoihin, jotka tallennetaan heti valmistuessaan.
import { createJakso } from './jakso';
import { createWayTraverser, type KulkuFix, type KulkuSegment } from './kulku';
import type { CompactNetwork } from './network';
import type { Fix, Mode, Store } from './types';

/** Sovelluksen GPS-piste kulku.js:n fix-muotoon. */
export const toKulkuFix = (fix: Fix): KulkuFix => ({
  type: 'Feature',
  geometry: { type: 'Point', coordinates: [fix.lon, fix.lat] },
  properties: { timestamp: new Date(fix.timestamp) },
});

export interface Recorder {
  push(fix: Fix): Promise<void>;
  stop(): void;
}

export function startRecorder(store: Store, network: CompactNetwork, mode: Mode): Recorder {
  const traverseWays = createWayTraverser(network);
  const jakso = createJakso<KulkuSegment>(
    (s) => s.averageSpeed,
    (s) => s.start.timestamp.getTime(),
    (s) => s.end.timestamp.getTime(),
  );
  let stopped = false;
  return {
    async push(fix) {
      if (stopped) return;
      const done = traverseWays(toKulkuFix(fix)).flatMap((s) => jakso.add(s));
      if (done.length) {
        await store.add(
          done.map((s) => ({
            start: { node: s.start.node },
            end: { node: s.end.node, timestamp: s.end.timestamp.getTime() },
            averageSpeed: s.averageSpeed,
            mode,
          })),
        );
      }
    },
    // Kesken oleva jakso hylätään pysäytettäessä, koska tunnistusta ei enää
    // jatketa. Käyttäjän päätös 5.12.2026: "jep. tarkoituksella".
    stop() {
      stopped = true;
    },
  };
}
