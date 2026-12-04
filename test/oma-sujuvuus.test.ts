// Polku: oman sujuvuuden katselu. Testit on johdettu tiedostosta kayttajapolut.md.
import { describe, expect, it } from 'vitest';
import { computeFluency, createFluencyMap, createJakso, createWayTraverser } from '../src/index';
import { graph, interval, kmh, runAll, track, ways } from './helpers';

describe('Oman sujuvuuden katselu', () => {
  it('saman tien keskinopeus ja kertojen määrä lasketaan usealta matkalta', () => {
    const map = createFluencyMap('bicycle');
    map.add([interval('mannerheimintie', 12), interval('mannerheimintie', 14), interval('mannerheimintie', 16)]);
    const e = map.get('mannerheimintie')!;
    expect(kmh(e.meanSpeedMps)).toBeCloseTo(14, 6);
    expect(e.count).toBe(3);
  });

  it('kävely, pyöräily ja autoilu samalla tiellä kertyvät eri karttoihin', () => {
    const list = [interval('a', 5, 'walk'), interval('a', 18, 'bicycle'), interval('a', 40, 'car')];
    expect(kmh(computeFluency(list, 'walk').get('a')!.meanSpeedMps)).toBeCloseTo(5, 6);
    expect(kmh(computeFluency(list, 'bicycle').get('a')!.meanSpeedMps)).toBeCloseTo(18, 6);
    expect(kmh(computeFluency(list, 'car').get('a')!.meanSpeedMps)).toBeCloseTo(40, 6);
  });

  it('alle 6 sekunnissa kuljettu jakso jää tallentamatta', () => {
    // Solmuväli: nopeus km/h, alku ja loppu sekunteina.
    const jakso = createJakso<[number, number, number]>((r) => r[0] / 3.6, (r) => r[1] * 1000, (r) => r[2] * 1000);
    expect(jakso.add([20, 0, 3])).toEqual([]);
    expect(jakso.add([20, 3, 5])).toEqual([]);
    // Nopeusluokka vaihtuu: 5 sekunnin jakso hylätään.
    expect(jakso.add([10, 5, 9])).toEqual([]);
    expect(jakso.add([10, 9, 12])).toEqual([]);
    // Nopeusluokka vaihtuu: 7 sekunnin jakso tallentuu kokonaan.
    expect(jakso.add([20, 12, 20])).toEqual([[10, 5, 9], [10, 9, 12]]);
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
    const walk = track([0, -80]).to([0, 0], 5).to([0, 8], 5).to([600, 8], 6).to([600, 0], 5).to([600, -80], 5).fixes();
    const ride = track([0, -80]).to([0, 0], 12).to([600, 0], 20).to([600, -80], 10).fixes();
    const onFoot = runAll(createWayTraverser(g), walk);
    const onRoad = runAll(createWayTraverser(g), ride);
    const sidewalk = onFoot.find((r) => r.way === 'jalkakaytava');
    const road = onRoad.find((r) => r.way === 'ajorata');
    expect(Math.abs(kmh(sidewalk!.averageSpeed) - 6)).toBeLessThanOrEqual(1);
    expect(Math.abs(kmh(road!.averageSpeed) - 20)).toBeLessThanOrEqual(1);
    expect(ways(onFoot)).not.toContain('ajorata');
    expect(ways(onRoad)).not.toContain('jalkakaytava');
  });
});
