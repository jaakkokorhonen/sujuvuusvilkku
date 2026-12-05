// Polku: oman sujuvuuden katselu. Testit on johdettu tiedostosta kayttajapolut.md.
import { describe, expect, it } from 'vitest';
import { computeFluency, createFluencyMap, createJakso, createWayTraverser } from '../src/index';
import { graph, kmh, runAll, segment, segments, track } from './helpers';

describe('Oman sujuvuuden katselu', () => {
  it('saman segmentin keskinopeus ja kertojen määrä lasketaan usealta matkalta', () => {
    const map = createFluencyMap('bicycle');
    map.add([segment('1', '2', 12), segment('1', '2', 14), segment('1', '2', 16)]);
    const e = map.get('1', '2')!;
    expect(kmh(e.speed)).toBeCloseTo(14, 6);
    expect(e.count).toBe(3);
  });

  it('segmentin kulkusuunnat kertyvät erikseen', () => {
    const map = createFluencyMap('bicycle');
    map.add([segment('1', '2', 12), segment('2', '1', 20)]);
    expect(kmh(map.get('1', '2')!.speed)).toBeCloseTo(12, 6);
    expect(kmh(map.get('2', '1')!.speed)).toBeCloseTo(20, 6);
  });

  it('viimeksi kuljettu suunta on listassa viimeisenä, jolloin kartta piirtää sen päälle', () => {
    const list = [segment('2', '1', 20, 'bicycle', 300_000), segment('1', '2', 12, 'bicycle', 100_000), segment('1', '2', 12, 'bicycle', 500_000)];
    const out = computeFluency(list, 'bicycle');
    expect(out.map((f) => [f.startNode, f.endNode])).toEqual([['2', '1'], ['1', '2']]);
    expect(out[1].entry.endTimestamp).toBe(500_000);
  });

  it('kävely, pyöräily ja autoilu samalla tiellä kertyvät eri karttoihin', () => {
    const list = [segment('1', '2', 5, 'walk'), segment('1', '2', 18, 'bicycle'), segment('1', '2', 40, 'car')];
    expect(computeFluency(list, 'walk').map((f) => kmh(f.entry.speed))).toEqual([expect.closeTo(5, 6)]);
    expect(computeFluency(list, 'bicycle').map((f) => kmh(f.entry.speed))).toEqual([expect.closeTo(18, 6)]);
    expect(computeFluency(list, 'car').map((f) => kmh(f.entry.speed))).toEqual([expect.closeTo(40, 6)]);
  });

  it('alle 6 sekunnissa kuljettu jakso jää tallentamatta', () => {
    // Segmentti: nopeus km/h, alku ja loppu sekunteina.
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
    const sidewalk = onFoot.find((r) => r.start.node === 'w0' && r.end.node === 'w1');
    const road = onRoad.find((r) => r.start.node === 'j0' && r.end.node === 'j1');
    expect(Math.abs(kmh(sidewalk!.averageSpeed) - 6)).toBeLessThanOrEqual(1);
    expect(Math.abs(kmh(road!.averageSpeed) - 20)).toBeLessThanOrEqual(1);
    expect(segments(onFoot)).not.toContain('j0-j1');
    expect(segments(onRoad)).not.toContain('w0-w1');
  });
});
