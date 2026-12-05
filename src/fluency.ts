// Sujuvuus segmenteittäin yhdelle kulkutavalle. Tietomalli: tietomalli.md,
// "Sujuvuus". Avain on segmentin start_node, end_node ja kulkutapa, ja arvo on
// average_speed-arvojen keskiarvo ja kulkukertojen määrä.
import type { FluencyEntry, Mode, Segment } from './types';

/** Sujuvuuden avain segmentin alku- ja loppusolmusta. */
export const segmentKey = (startNode: string, endNode: string) => `${startNode} ${endNode}`;

export function createFluencyMap(mode: Mode) {
  const sums = new Map<string, { startNode: string; endNode: string; sum: number; count: number }>();
  const entry = (s: { sum: number; count: number }): FluencyEntry => ({
    speed: s.sum / s.count,
    count: s.count,
  });
  return {
    add(segments: Segment[]) {
      for (const r of segments) {
        if (r.mode !== mode || !Number.isFinite(r.averageSpeed)) continue;
        const key = segmentKey(r.start.node, r.end.node);
        const s = sums.get(key) ?? { startNode: r.start.node, endNode: r.end.node, sum: 0, count: 0 };
        s.sum += r.averageSpeed;
        s.count += 1;
        // Rivit tulevat aikajärjestyksessä. Avain poistetaan ja lisätään
        // uudelleen, jolloin Mapin järjestys on vanhimmasta viimeksi nähtyyn.
        sums.delete(key);
        sums.set(key, s);
      }
    },
    get(startNode: string, endNode: string): FluencyEntry | undefined {
      const s = sums.get(segmentKey(startNode, endNode));
      return s && entry(s);
    },
    /**
     * Järjestetty vanhimmasta viimeksi kuljettuun, jotta kartta
     * piirtää viimeksi kuljetun suunnan päälle. Käyttäjä 5.12.2026: "oletuksena
     * kartalle piirretään viimeisin reitti päälle".
     */
    entries(): { startNode: string; endNode: string; entry: FluencyEntry }[] {
      return [...sums.values()].map((s) => ({ startNode: s.startNode, endNode: s.endNode, entry: entry(s) }));
    },
  };
}

export function computeFluency(segments: Segment[], mode: Mode) {
  const map = createFluencyMap(mode);
  map.add(segments);
  return map.entries();
}
