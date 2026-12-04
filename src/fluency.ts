// Sujuvuus tieosuuksittain yhdelle kulkutavalle. Kuten maas-server, nopeudet
// ryhmitellään tieosuuden mukaan, ei koko OSM-tien mukaan.
import type { FluencyEntry, Mode, Traversal } from './types';

/**
 * Tieosuus jätetään sujuvuuskartasta pois, jos se kuljettiin tätä nopeammin.
 * Lyhyen keston ohitusaikojen epävarmuus vääristää nopeuden. Raja laskettiin
 * keinotekoisilla jäljillä itse keksityllä ±8 m kohinalla, jota ei ole mitattu;
 * se validoidaan oikealla datalla. Käyttäjän päätös
 * 4.12.2026: "no me voidaan joka tapauksessa mennä kuudella sekunnilla".
 */
export const MIN_FLUENCY_DURATION_S = 6;

export function createFluencyMap(mode: Mode) {
  const sums = new Map<string, { sum: number; count: number }>();
  return {
    add(traversals: Traversal[]) {
      for (const t of traversals) {
        if (t.mode !== mode || !Number.isFinite(t.speedMps) || (t.endT - t.startT) / 1000 < MIN_FLUENCY_DURATION_S) continue;
        const s = sums.get(t.segment) ?? { sum: 0, count: 0 };
        s.sum += t.speedMps;
        s.count += 1;
        sums.set(t.segment, s);
      }
    },
    get(segment: string): FluencyEntry | undefined {
      const s = sums.get(segment);
      return s && { meanSpeedMps: s.sum / s.count, count: s.count };
    },
    entries(): Map<string, FluencyEntry> {
      return new Map([...sums].map(([id, s]) => [id, { meanSpeedMps: s.sum / s.count, count: s.count }]));
    },
  };
}

export function computeFluency(traversals: Traversal[], mode: Mode): Map<string, FluencyEntry> {
  const map = createFluencyMap(mode);
  map.add(traversals);
  return map.entries();
}
