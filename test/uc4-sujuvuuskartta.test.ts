// Käyttötapaus 4. Oma sujuvuuskartta.
import { describe, expect, it } from 'vitest';
import { computeFluency, createFluencyMap } from '../src/index';
import { kmh, traversal } from './helpers';

describe('4. Oma sujuvuuskartta', () => {
  it('kolme matkaa 12, 14 ja 16 km/h antavat keskinopeuden 14 km/h ja määrän 3', () => {
    const map = createFluencyMap('bicycle');
    map.add([traversal('mannerheimintie', 12), traversal('mannerheimintie', 14), traversal('mannerheimintie', 16)]);
    const e = map.get('mannerheimintie')!;
    expect(kmh(e.meanSpeedMps)).toBeCloseTo(14, 6);
    expect(e.count).toBe(3);
  });

  it('matka kerrallaan päivitetty kartta on sama kuin alusta laskettu', () => {
    const trips = [
      [traversal('a', 12), traversal('b', 20)],
      [traversal('a', 18), traversal('c', 9)],
      [traversal('b', 16), traversal('c', 11), traversal('a', 15)],
    ];
    const map = createFluencyMap('bicycle');
    for (const t of trips) map.add(t);
    const full = computeFluency(trips.flat(), 'bicycle');
    expect(map.entries().size).toBe(full.size);
    for (const [id, e] of full) {
      expect(map.get(id)!.count).toBe(e.count);
      expect(map.get(id)!.meanSpeedMps).toBeCloseTo(e.meanSpeedMps, 9);
    }
  });

  it('kävelymatka ei vaikuta pyöräilyn sujuvuuteen (regressio: SIRI-haaran kulkutapojen sekoittuminen)', () => {
    const map = createFluencyMap('bicycle');
    map.add([traversal('a', 18, 'bicycle'), traversal('a', 5, 'foot')]);
    expect(map.get('a')!.count).toBe(1);
    expect(kmh(map.get('a')!.meanSpeedMps)).toBeCloseTo(18, 6);
  });

  it('alle 50 metrin tieosuus jää sujuvuuskartasta pois', () => {
    const map = createFluencyMap('bicycle');
    const short = { ...traversal('lyhyt', 50), lengthM: 15 };
    map.add([short, traversal('pitka', 18)]);
    expect(map.get('lyhyt')).toBeUndefined();
    expect(map.get('pitka')!.count).toBe(1);
  });
});

describe('4. Oma sujuvuuskartta kulkutavoittain', () => {
  it('kävely, pyöräily ja autoilu samalla tiellä kertyvät eri karttoihin', () => {
    const list = [traversal('a', 5, 'foot'), traversal('a', 18, 'bicycle'), traversal('a', 40, 'car')];
    expect(kmh(computeFluency(list, 'foot').get('a')!.meanSpeedMps)).toBeCloseTo(5, 6);
    expect(kmh(computeFluency(list, 'bicycle').get('a')!.meanSpeedMps)).toBeCloseTo(18, 6);
    expect(kmh(computeFluency(list, 'car').get('a')!.meanSpeedMps)).toBeCloseTo(40, 6);
  });
});
