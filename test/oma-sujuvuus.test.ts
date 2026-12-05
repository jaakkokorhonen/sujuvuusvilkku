// Polku: oman sujuvuuden katselu. Testit on johdettu tiedostosta kayttajapolut.md.
import { describe, expect, it } from 'vitest';
import { computeFluency, createFluencyMap, createJakso } from '../src/index';
import { kmh, segment } from './helpers';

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
    expect(out[1].entry.count).toBe(2);
  });

  it('saman OSM-tien kaksi segmenttiä saavat omat nopeutensa', () => {
    // Tie kulkee solmujen 1, 2 ja 3 kautta, ja solmu 2 on risteys.
    const out = computeFluency([segment('1', '2', 10), segment('2', '3', 30)], 'bicycle');
    expect(out.map((f) => [f.startNode, f.endNode, kmh(f.entry.speed)])).toEqual([
      ['1', '2', expect.closeTo(10, 6)],
      ['2', '3', expect.closeTo(30, 6)],
    ]);
  });

  it('kävely, pyöräily ja autoilu samalla tiellä kertyvät eri karttoihin', () => {
    const list = [segment('1', '2', 5, 'walk'), segment('1', '2', 18, 'bicycle'), segment('1', '2', 40, 'car')];
    expect(computeFluency(list, 'walk').map((f) => kmh(f.entry.speed))).toEqual([expect.closeTo(5, 6)]);
    expect(computeFluency(list, 'bicycle').map((f) => kmh(f.entry.speed))).toEqual([expect.closeTo(18, 6)]);
    expect(computeFluency(list, 'car').map((f) => kmh(f.entry.speed))).toEqual([expect.closeTo(40, 6)]);
  });

  it('juoksu kertyy omaan karttaansa erillään kävelystä', () => {
    const list = [segment('1', '2', 5, 'walk'), segment('1', '2', 11, 'running')];
    expect(computeFluency(list, 'running').map((f) => kmh(f.entry.speed))).toEqual([expect.closeTo(11, 6)]);
    expect(computeFluency(list, 'walk').map((f) => kmh(f.entry.speed))).toEqual([expect.closeTo(5, 6)]);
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

  it('keskeneräinen jakso tallentuu, kun tallennus lopetetaan tai kulkutapa vaihdetaan', () => {
    const jakso = createJakso<[number, number, number]>((r) => r[0] / 3.6, (r) => r[1] * 1000, (r) => r[2] * 1000);
    jakso.add([5, 0, 20]);
    jakso.add([5, 20, 45]);
    expect(jakso.finish()).toEqual([[5, 0, 20], [5, 20, 45]]);
    expect(jakso.finish()).toEqual([]);
  });
});
