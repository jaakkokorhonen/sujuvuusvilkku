// Sujuvuus teittäin yhdelle kulkutavalle. Käyttäjä: "way kertoo mikä viiva
// piirretään." Tien nopeus on sen solmuvälien keskinopeuksien keskiarvo.
import type { FluencyEntry, Interval, Mode } from './types';

export function createFluencyMap(mode: Mode) {
  const sums = new Map<string, { sum: number; count: number }>();
  return {
    add(intervals: Interval[]) {
      for (const r of intervals) {
        if (r.mode !== mode || !Number.isFinite(r.averageSpeed)) continue;
        const s = sums.get(r.way) ?? { sum: 0, count: 0 };
        s.sum += r.averageSpeed;
        s.count += 1;
        sums.set(r.way, s);
      }
    },
    get(way: string): FluencyEntry | undefined {
      const s = sums.get(way);
      return s && { meanSpeedMps: s.sum / s.count, count: s.count };
    },
    entries(): Map<string, FluencyEntry> {
      return new Map([...sums].map(([id, s]) => [id, { meanSpeedMps: s.sum / s.count, count: s.count }]));
    },
  };
}

export function computeFluency(intervals: Interval[], mode: Mode): Map<string, FluencyEntry> {
  const map = createFluencyMap(mode);
  map.add(intervals);
  return map.entries();
}
