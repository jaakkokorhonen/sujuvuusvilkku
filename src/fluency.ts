// Käyttötapaus 4. Sujuvuus tieosuuksittain yhdelle kulkutavalle.
import type { FluencyEntry, Mode, Traversal } from './types';

/**
 * Tätä lyhyemmät tieosuudet jätetään sujuvuuskartasta pois, koska GPS:n
 * kohina tekee niiden ohitusajoista liian epätarkkoja. Käyttäjä päätti
 * 4.12.2026: "jätä lyhyet tieosuudet pois sujuvuuskartasta". Raja on oletus:
 * kohinakokeessa 15 m tieosuudet saivat 4,9–54 km/h ja 800 m 19,3–20,1 km/h.
 */
export const MIN_FLUENCY_LENGTH_M = 50;

export function createFluencyMap(mode: Mode) {
  const sums = new Map<string, { sum: number; count: number }>();
  return {
    add(traversals: Traversal[]) {
      for (const t of traversals) {
        if (t.mode !== mode || !Number.isFinite(t.speedMps) || t.lengthM < MIN_FLUENCY_LENGTH_M) continue;
        const s = sums.get(t.wayId) ?? { sum: 0, count: 0 };
        s.sum += t.speedMps;
        s.count += 1;
        sums.set(t.wayId, s);
      }
    },
    get(wayId: string): FluencyEntry | undefined {
      const s = sums.get(wayId);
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
