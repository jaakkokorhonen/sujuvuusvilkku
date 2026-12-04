// Polku: oman sujuvuuden katselu. Testit on johdettu tiedostosta kayttajapolut.md.
import { describe, expect, it } from 'vitest';
import { computeFluency, createFluencyMap, createStore, createWayTracker, recordFixes } from '../src/index';
import { graph, kmh, runAll, track, traversal } from './helpers';

const ids = (rs: { wayId: string }[]) => rs.map((r) => r.wayId);

describe('Oman sujuvuuden katselu', () => {
  it('saman tien keskinopeus ja kertojen määrä lasketaan usealta matkalta', () => {
    const map = createFluencyMap('bicycle');
    map.add([traversal('mannerheimintie', 12), traversal('mannerheimintie', 14), traversal('mannerheimintie', 16)]);
    const e = map.get('mannerheimintie')!;
    expect(kmh(e.meanSpeedMps)).toBeCloseTo(14, 6);
    expect(e.count).toBe(3);
  });

  it('kävely, pyöräily ja autoilu samalla tiellä kertyvät eri karttoihin', () => {
    const list = [traversal('a', 5, 'foot'), traversal('a', 18, 'bicycle'), traversal('a', 40, 'car')];
    expect(kmh(computeFluency(list, 'foot').get('a')!.meanSpeedMps)).toBeCloseTo(5, 6);
    expect(kmh(computeFluency(list, 'bicycle').get('a')!.meanSpeedMps)).toBeCloseTo(18, 6);
    expect(kmh(computeFluency(list, 'car').get('a')!.meanSpeedMps)).toBeCloseTo(40, 6);
  });

  it('alle 6 sekunnissa kuljettu tieosuus jää sujuvuuskartasta pois', () => {
    const map = createFluencyMap('bicycle');
    map.add([{ ...traversal('lyhyt', 18), endT: 5_000 }, traversal('pitka', 18)]);
    expect(map.get('lyhyt')).toBeUndefined();
    expect(map.get('pitka')!.count).toBe(1);
  });

  it('jalkakäytävälle ja ajoradalle kertyvät eri nopeudet', () => {
    const g = graph(
      {
        home: [0, -80], j0: [0, 0], w0: [0, 8], s0: [0, 200],
        j1: [600, 0], w1: [600, 8], s1: [600, 200], end: [600, -80],
      },
      [
        { id: 'kotipiha', nodes: ['home', 'j0'], tags: { highway: 'service' } },
        { id: 's0', nodes: ['j0', 'w0', 's0'] },
        { id: 'ajorata', nodes: ['j0', 'j1'], tags: { highway: 'residential' } },
        { id: 'jalkakaytava', nodes: ['w0', 'w1'], tags: { highway: 'footway', footway: 'sidewalk' } },
        { id: 's1', nodes: ['j1', 'w1', 's1'] },
        { id: 'perille', nodes: ['j1', 'end'], tags: { highway: 'service' } },
      ],
    );
    const walk = track([0, -80]).to([0, 0], 5).to([0, 8], 5).to([600, 8], 6).to([600, 0], 5).to([600, -80], 5).fixes(2, 3);
    const ride = track([0, -80]).to([0, 0], 12).to([600, 0], 20).to([600, -80], 10).fixes(2, 4);
    const onFoot = runAll(createWayTracker(g, { mode: 'foot' }), walk);
    const onRoad = runAll(createWayTracker(g, { mode: 'bicycle' }), ride);
    const sidewalk = onFoot.find((r) => r.wayId === 'jalkakaytava');
    const road = onRoad.find((r) => r.wayId === 'ajorata');
    expect(Math.abs(kmh(sidewalk!.speedMps) - 6)).toBeLessThanOrEqual(1);
    expect(Math.abs(kmh(road!.speedMps) - 20)).toBeLessThanOrEqual(1);
    expect(ids(onFoot)).not.toContain('ajorata');
    expect(ids(onRoad)).not.toContain('jalkakaytava');
  });

  it('saman OSM-tien kaksi tieosuutta saavat omat nopeutensa (regressio: sujuvuus laskettiin koko tien mukaan)', async () => {
    // Katu on yksi OSM-tie j0–j1–j2, ja sivukatu jakaa sen risteyksessä j1 kahteen tieosuuteen.
    const g = graph(
      { home: [0, -80], j0: [0, 0], s0: [0, 200], j1: [1000, 0], s1: [1000, 200], j2: [2000, 0], s2: [2000, 200], end: [2000, -80] },
      [
        { id: 'kotipiha', nodes: ['home', 'j0'], tags: { highway: 'service' } },
        { id: 's0', nodes: ['j0', 's0'] },
        { id: 'katu', nodes: ['j0', 'j1', 'j2'] },
        { id: 's1', nodes: ['j1', 's1'] },
        { id: 's2', nodes: ['j2', 's2'] },
        { id: 'perille', nodes: ['j2', 'end'], tags: { highway: 'service' } },
      ],
    );
    const fixes = track([0, -80]).to([0, 0], 12).to([1000, 0], 10).to([2000, 0], 25).to([2000, -80], 10).fixes();
    const store = createStore();
    await recordFixes(store, g, fixes, 'bicycle');
    const fluency = computeFluency(await store.traversals(), 'bicycle');
    expect([...fluency.keys()].sort()).toEqual(['katu:0-1', 'katu:1-2']);
    expect(kmh(fluency.get('katu:0-1')!.meanSpeedMps)).toBeLessThan(kmh(fluency.get('katu:1-2')!.meanSpeedMps));
  });
});
