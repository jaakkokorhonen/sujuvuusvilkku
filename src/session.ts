// Jatkuva tallennus. Käyttäjä kytkee sen kerran päälle, ja se voi olla päällä
// kuukausia. GPS-pisteet käsitellään vain muistissa. Kuljetut segmentit
// tunnistaa kulku.js:n osista koottu createWayTraverser, ja ne kerätään
// jaksoihin, jotka tallennetaan heti valmistuessaan.
import { createJakso } from './jakso';
import { createWayTraverser, type KulkuFix, type KulkuSegment } from './kulku';
import type { CompactNetwork } from './network';
import type { Fix, Mode, Store } from './types';

/** Sovelluksen GPS-piste kulku.js:n fix-muotoon. */
const toKulkuFix = (fix: Fix): KulkuFix => ({
  type: 'Feature',
  geometry: { type: 'Point', coordinates: [fix.lon, fix.lat] },
  properties: { timestamp: new Date(fix.timestamp) },
});

export interface Recorder {
  push(fix: Fix): Promise<void>;
  /** Lopettaa tallennuksen ja tallentaa keskeneräisen jakson valmistuneet segmentit. */
  stop(): Promise<void>;
  /** Vanhimman tallentamattoman segmentin loppuaika millisekunteina, tai undefined. Vienti rajaa sillä. */
  oldestUnsaved(): number | undefined;
}

/**
 * onSegment saa jokaisen kuljetun segmentin heti sen päätyttyä, ennen jakson valmistumista.
 * Nopeusrajoitusnäyttö käyttää sitä, issue 25.
 */
export function startRecorder(
  store: Store,
  network: CompactNetwork,
  mode: Mode,
  onSegment?: (segment: KulkuSegment) => void,
): Recorder {
  const traverseWays = createWayTraverser(network, mode);
  const jakso = createJakso<KulkuSegment>(
    (s) => s.averageSpeed,
    (s) => s.start.timestamp.getTime(),
    (s) => s.end.timestamp.getTime(),
  );
  let stopped = false;
  // Segmentti kulkee kolmen vaiheen läpi: se valmistuu, odottaa jaksossa muistissa ja kirjoitetaan
  // tietokantaan erässä. Erän kirjoitus kestää, joten sen vanhin loppuaika pidetään tallessa, kunnes
  // kirjoitus on valmis. Vienti rajaa sillä, Codexin katselmointi 7.12.2026.
  const writing = new Set<number>();
  const save = async (done: KulkuSegment[]) => {
    if (done.length) {
      const oldest = done[0].end.timestamp.getTime();
      writing.add(oldest);
      try {
        await store.add(
        done.map((s) => ({
          start: { node: s.start.node },
          end: { node: s.end.node, timestamp: s.end.timestamp.getTime() },
          averageSpeed: s.averageSpeed,
          mode,
        })),
      );
      } finally {
        writing.delete(oldest);
      }
    }
  };
  return {
    async push(fix) {
      if (stopped) return;
      const done = traverseWays(toKulkuFix(fix));
      if (onSegment) done.forEach(onSegment);
      await save(done.flatMap((s) => jakso.add(s)));
    },
    // Keskeneräisen jakson valmistuneet segmentit tallennetaan jakson tavallisilla säännöillä,
    // kun tallennus lopetetaan tai kulkutapa vaihdetaan. Kesken oleva segmentti ei tallennu.
    // Päätös 5.12.2026, kayttotapaukset.md, osio Osuuksien muodostus segmenteistä, kohta Loppu.
    async stop() {
      if (stopped) return;
      stopped = true;
      await save(jakso.finish());
    },
    oldestUnsaved() {
      const kaikki = [...writing];
      const first = jakso.first();
      if (first) kaikki.push(first.end.timestamp.getTime());
      return kaikki.length ? Math.min(...kaikki) : undefined;
    },
  };
}
