// Käyttötapaus 3. Omat matkat: tieosuuksien nopeudet ja ohitusajat.
import { describe, expect, it } from 'vitest';
import { createWayTracker } from '../src/index';
import { graph, kmh, runAll, track } from './helpers';

// Kotoa pihatietä risteykseen j0, katua x-akselia pitkin risteyksiin j1, j2
// ja j3, ja pihatietä perille. Jokaisessa risteyksessä on sivukatu, jotta
// tieosuudet päättyvät risteyksiin kuten OSM:ssä.
const street = graph(
  {
    home: [0, -80], j0: [0, 0], j1: [1000, 0], j2: [2000, 0], j3: [3000, 0], dest: [3000, 80],
    s0: [0, 200], s1: [1000, 200], s2: [2000, 200], s3: [3200, 0],
  },
  [
    { id: 'kotipiha', nodes: ['home', 'j0'], tags: { highway: 'service' } },
    { id: 'a', nodes: ['j0', 'j1'] },
    { id: 'b', nodes: ['j1', 'j2'] },
    { id: 'c', nodes: ['j2', 'j3'] },
    { id: 'perille', nodes: ['j3', 'dest'], tags: { highway: 'service' } },
    { id: 's0', nodes: ['j0', 's0'] },
    { id: 's1', nodes: ['j1', 's1'] },
    { id: 's2', nodes: ['j2', 's2'] },
    { id: 's3', nodes: ['j3', 's3'] },
  ],
);

describe('3. Omat matkat', () => {
  it('20 km/h ensimmäinen ja 8 km/h toinen kilometri tuottavat nopeudet ±1 km/h', () => {
    const fixes = track([0, -80]).to([0, 0], 12).to([1000, 0], 20).to([2000, 0], 8).to([3000, 0], 15).to([3000, 80], 10).fixes();
    const result = runAll(createWayTracker(street, { mode: 'bicycle' }), fixes);
    const a = result.find((r) => r.wayId === 'a');
    const b = result.find((r) => r.wayId === 'b');
    expect(kmh(a!.speedMps)).toBeCloseTo(20, 0);
    expect(kmh(b!.speedMps)).toBeCloseTo(8, 0);
    expect(Math.abs(kmh(a!.speedMps) - 20)).toBeLessThanOrEqual(1);
    expect(Math.abs(kmh(b!.speedMps) - 8)).toBeLessThanOrEqual(1);
  });

  it('kolmen tieosuuden päätepisteiden ohitusajat ovat ±5 s (regressio: kulku.js pisteiden unohdus)', () => {
    // 18 km/h = 5 m/s. Kotipiha 80 m 16 s, sitten 1000 m 200 s per tieosuus.
    const fixes = track([0, -80]).to([0, 0], 18).to([3000, 0], 18).to([3000, 80], 18).fixes();
    const result = runAll(createWayTracker(street, { mode: 'bicycle' }), fixes);
    const byId = Object.fromEntries(result.map((r) => [r.wayId, r]));
    const expected = { a: [16, 216], b: [216, 416], c: [416, 616] } as const;
    for (const [id, [start, end]] of Object.entries(expected)) {
      expect(Math.abs(byId[id].startT / 1000 - start)).toBeLessThanOrEqual(5);
      expect(Math.abs(byId[id].endT / 1000 - end)).toBeLessThanOrEqual(5);
    }
  });

  it('peräkkäiset pisteet samalla aikaleimalla eivät tuota Infinity- tai NaN-nopeutta', () => {
    const fixes = track([0, -80]).to([0, 0], 12).to([3000, 0], 18).to([3000, 80], 10).fixes();
    const dup = fixes.flatMap((f, i) => (i % 50 === 0 ? [f, { ...f, lon: f.lon + 0.00001 }] : [f]));
    const result = runAll(createWayTracker(street, { mode: 'bicycle' }), dup);
    expect(result.length).toBeGreaterThan(0);
    for (const r of result) expect(Number.isFinite(r.speedMps)).toBe(true);
  });
});
