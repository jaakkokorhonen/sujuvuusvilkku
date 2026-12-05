// TypeScript-siirron tulokset verrattuna alkuperäiseen kulku.js:ään samoilla
// syötteillä. Odotetut arvot tuotti generoi-vertailu.mjs alkuperäisellä
// koodilla; linestring traverser ja segment analyst ajettiin siinä versiossa,
// jossa on vain kaksi nimettyä bugikorjausta.
import { describe, expect, it } from 'vitest';
import {
  calculateDistanceInMeters,
  calculateTimeSinceReferenceInSeconds,
  createItineraryWatcher,
  createJourneyWatcher,
  createLineStringTraverser,
  createNodePassingEstimator,
  createSegmentAnalyst,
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

  it('linestring traverser', () => {
    const t = createLineStringTraverser(line());
    expect(fixes().map((f) => passed(t(f)))).toEqual(R.traverser);
    const a = createLineStringTraverser(appLine());
    expect(appFixes().map((f) => passed(a(f)))).toEqual(R.appTraverser);
  });

  it('segment analyst', () => {
    const run = (l: ReturnType<typeof line>, f: KulkuFix[]) => {
      const a = createSegmentAnalyst(l);
      return f.map((fix) => a(fix).map((s) => ({ start: passed([s.start])[0], end: passed([s.end])[0], averageSpeed: s.averageSpeed })));
    };
    expect(run(line(), fixes())).toEqual(R.analyst);
    expect(run(appLine(), appFixes())).toEqual(R.appAnalyst);
  });

  it('journey watcher', () => {
    expect(fixes().map(createJourneyWatcher(10, 100))).toEqual(R.journey.r10d100);
    expect(fixes().map(createJourneyWatcher())).toEqual(R.journey.defaults);
    expect(appFixes().map(createJourneyWatcher())).toEqual(R.journey.app);
  });

  it('itinerary watcher', () => {
    const partial = linestring((R.input.line as Position[]).slice(0, 5));
    // Korjattu bugi: alkuperäinen tulkitsi rajan kilometreiksi. Alkuperäisen 0.05 km ja
    // 0.01 km ovat korjatussa 50 m ja 10 m, joten tulosten pitää olla samat.
    expect(fixes().map(createItineraryWatcher(partial, 50, 2))).toEqual(R.itinerary.small);
    expect(appFixes().map(createItineraryWatcher(appLine(), 10))).toEqual(R.itinerary.app);
  });

  it('itinerary watcher käyttää metrejä (korjattu bugi)', () => {
    const l = linestring([[24.9, 60.17], [24.92, 60.17]]);
    // Leveysasteen 0.00054 astetta on noin 60 m, 0.00018 noin 20 m.
    const far = [0, 1, 2, 3].map((i) => fixOf([24.905 + i * 0.001, 60.17054], i * 1000));
    const near = [0, 1, 2, 3].map((i) => fixOf([24.905 + i * 0.001, 60.17018], i * 1000));
    expect(far.map(createItineraryWatcher(l))).toEqual([true, true, true, false]);
    expect(near.map(createItineraryWatcher(l))).toEqual([true, true, true, true]);
  });

  it('isFix ja isLineString', () => {
    const f = fixes();
    expect([f[0], null, {}, point([0, 0]), fixOf([0, 0], 5)].map(isFix)).toEqual(R.validity.isFix);
    const l = line();
    expect([l, null, linestring([]), { ...l, properties: null }].map(isLineString)).toEqual(R.validity.isLineString);
  });
});

describe('kulku.js:n alkuperäiset testit siirrettyinä', () => {
  it('linestring traverser palauttaa ohitetut solmut syöttöjärjestyksessä ja ajat kronologisesti lenkin ajalta', () => {
    const l = line();
    const t = createLineStringTraverser(l);
    const nodes = fixes().flatMap((f) => t(f));
    nodes.forEach((n, i) => expect(n.node.geometry.coordinates).toEqual(l.geometry.coordinates[i]));
    const times = nodes.map((n) => n.timestamp.getTime());
    expect([...times].sort((a, b) => a - b)).toEqual(times);
    const f = fixes();
    const start = f[0].properties.timestamp.getTime() - 30e3;
    const end = f[f.length - 1].properties.timestamp.getTime() + 30e3;
    expect(times.every((x) => x >= start && x <= end)).toBe(true);
  });

  it('segment analyst palauttaa ei-negatiiviset nopeudet', () => {
    const a = createSegmentAnalyst(line());
    for (const s of fixes().flatMap((f) => a(f))) expect(s.averageSpeed as number).toBeGreaterThanOrEqual(0);
  });

  it('journey watcher: lenkki ei pääty, paikallaan olo päättää', () => {
    expect(fixes().map(createJourneyWatcher(10, 100)).some(Boolean)).toBe(false);
    const w = createJourneyWatcher(10, 100);
    const t0 = R.input.fixes[0][1] as number;
    const still = Array.from({ length: 12 }, (_, i) => fixOf([0, 0], t0 + i * 10e3));
    expect(still.map(w).some(Boolean)).toBe(true);
  });

  it('korjattu bugi: viimeisen solmun jälkeen traverser palauttaa tyhjän eikä kaadu', () => {
    const t = createLineStringTraverser(linestring((R.input.line as Position[]).slice(0, 3)));
    const out = fixes().map((f) => t(f));
    expect(out.flat().length).toBe(3);
    expect(out[out.length - 1]).toEqual([]);
  });
});
