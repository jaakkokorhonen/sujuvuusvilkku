// TypeScript-siirron tulokset verrattuna alkuperäiseen kulku.js:ään samoilla
// syötteillä. Odotetut arvot tuotti generoi-vertailu.mjs alkuperäisellä
// koodilla; node passing ajettiin ilman 100 metrin ehtoa.
import { describe, expect, it } from 'vitest';
import {
  calculateDistanceInMeters,
  calculateTimeSinceReferenceInSeconds,
  createNodePassingEstimator,
  createSmoother,
  findFirstIndexAfterWindow,
  findFirstIndexWithinWindow,
  isFix,
  isLineString,
  padToSymmetry,
  type KulkuFix,
  type PassedNode,
} from '../../src/kulku';
import { bezier, linestring, point, pointOnLine, type Position } from '../../src/kulku/turf';
import ref from './vertailu.json';

// Odotetut arvot on laskettu alkuperäisellä kulku.js:llä arm64-Macilla. V8:n
// matematiikkafunktiot voivat antaa x64-koneella, kuten GitHubin CI:ssä, viimeisen
// bitin verran eri tuloksen, joten liukuluvut verrataan suhteellisella 1e-12
// toleranssilla. Kokonaisluvut ja muut arvot verrataan tarkasti.
expect.addEqualityTesters([
  (a: unknown, b: unknown) =>
    typeof a === 'number' && typeof b === 'number' && !(Number.isInteger(a) && Number.isInteger(b))
      ? Math.abs(a - b) <= 1e-12 * Math.max(1, Math.abs(a), Math.abs(b))
      : undefined,
]);

// eslint-disable-next-line @typescript-eslint/no-explicit-any
const R = ref as unknown as Record<string, any>;

const fixOf = (c: Position, t: number): KulkuFix => ({ type: 'Feature', geometry: { type: 'Point', coordinates: c }, properties: { timestamp: new Date(t) } });
const fixes = (): KulkuFix[] => R.input.fixes.map(([c, t]: [Position, number]) => fixOf(c, t));
const appFixes = (): KulkuFix[] => R.input.appFixes.map(([c, t]: [Position, number]) => fixOf(c, t));
const line = () => linestring(R.input.line as Position[]);
const appLine = () => linestring(R.input.appLine as Position[]);
const passed = (r: PassedNode[]) => r.map((p) => ({ node: p.node.geometry.coordinates, timestamp: p.timestamp.getTime() }));

describe('kulku.js TypeScript-siirto vastaa alkuperäistä', () => {
  it('util', () => {
    const f = fixes();
    expect(f.slice(1).map((x, i) => calculateDistanceInMeters(f[i], x))).toEqual(R.distance);
    const ts = f.map((x) => x.properties.timestamp);
    expect([10, 50, 100].map((w) => ts.map((c) => [findFirstIndexWithinWindow(w, ts, c), findFirstIndexAfterWindow(w, ts, c)]))).toEqual(R.windows);
    expect(calculateTimeSinceReferenceInSeconds(ts, 7)).toEqual(R.timeSince);
  });

  it('padder', () => {
    for (const c of R.padder) {
      const td = c.timeDifferences.slice();
      expect(padToSymmetry(c.index, c.distances.slice(), td)).toEqual(c.result);
      // Alkuperäinen muutti syötetaulukkoa lodash-ketjun vuoksi; siirto tekee samoin.
      expect(td).toEqual(c.timeDifferencesAfter);
    }
  });

  it('smoother ja node passing', () => {
    const run = (node: Position, f: KulkuFix[], w = 50) => {
      const smooth = createSmoother(w);
      const estimate = createNodePassingEstimator();
      return f.map((fix) => {
        const s = smooth(calculateDistanceInMeters(point(node), fix), fix.properties.timestamp);
        const p = estimate(s);
        return { smoothed: s.map((x) => [x.distance, x.timestamp.getTime()]), passing: p ? p.getTime() : p };
      });
    };
    expect(run(R.input.line[0], fixes())).toEqual(R.smoother.node0);
    expect(run(R.input.line[10], fixes())).toEqual(R.smoother.node10);
    expect(run(R.input.line[10], fixes(), 20)).toEqual(R.smoother.node10w20);
    expect(run(R.input.appLine[0], appFixes())).toEqual(R.smoother.appJ0);
    expect(run(R.input.appLine[1], appFixes())).toEqual(R.smoother.appJ1);
  });

  it('turf-bezier ja turf-point-on-line', () => {
    expect([line(), appLine()].map((l) => bezier(l).geometry.coordinates)).toEqual(R.bezier);
    const l = line();
    expect(fixes().map((f) => pointOnLine(l, f).geometry.coordinates)).toEqual(R.pointOnLine);
  });

  it('isFix ja isLineString', () => {
    const f = fixes();
    expect([f[0], null, {}, point([0, 0]), fixOf([0, 0], 5)].map(isFix)).toEqual(R.validity.isFix);
    const l = line();
    expect([l, null, linestring([]), { ...l, properties: null }].map(isLineString)).toEqual(R.validity.isLineString);
  });
});
