// TypeScript-siirron tulokset verrattuna alkuperäiseen kulku.js:ään samoilla
// syötteillä. Odotetut arvot tuotti generoi-vertailu.mjs alkuperäisellä
// koodilla; node passing ajettiin ilman 100 metrin ehtoa.
import { describe, expect, it } from 'vitest';
import type { PassedNode } from '../../src/kulku/average_speed';
import type { KulkuFix } from '../../src/kulku/fix';
import { createNodePassingEstimator } from '../../src/kulku/node_passing';
import {
  calculateDistanceInMeters,
  calculateTimeSinceReferenceInSeconds,
  findFirstIndexAfterWindow,
  findFirstIndexWithinWindow,
} from '../../src/kulku/util';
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

  it('node passing', () => {
    // Ohitusarvio saa alkuperäisen kulku.js:n tasoittimen tuottamat arvot vertailudatasta. Tasoitin on
    // poistettu sovelluksesta, mutta ohitusarvion pitää yhä vastata alkuperäistä samalla syötteellä.
    for (const k of ['node0', 'node10', 'node10w20', 'appJ0', 'appJ1'] as const) {
      const estimate = createNodePassingEstimator();
      const got = R.smoother[k].map((r: { smoothed: [number, number][] }) => {
        const p = estimate(r.smoothed.map(([distance, t]) => ({ distance, timestamp: new Date(t) })));
        return p ? p.getTime() : p;
      });
      expect(got).toEqual(R.smoother[k].map((r: { passing: number | null }) => r.passing));
    }
  });

  it('turf-bezier ja turf-point-on-line', () => {
    expect([line(), appLine()].map((l) => bezier(l).geometry.coordinates)).toEqual(R.bezier);
    const l = line();
    expect(fixes().map((f) => pointOnLine(l, f).geometry.coordinates)).toEqual(R.pointOnLine);
  });
});
