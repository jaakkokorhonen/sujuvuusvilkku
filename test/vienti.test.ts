// Polku: visualisointien vienti. Esimerkit ovat speksin päätöksestä 7.12.2026,
// sessiorepon loydokset/reitti-pr/vienti-kayttajapolut.md, osio Viennin tietosisältö.
import { describe, expect, it } from 'vitest';
import { timeWindow, yhdistaVientiin } from '../src/vienti';

describe('Visualisointien vienti', () => {
  it('aikaikkuna on kuukausi, viikonpäivä ja tunti Suomen aikaa', () => {
    // Joulukuun sunnuntai kello 23 on 12723 ja tammikuun maanantai kello 8 on 01108.
    expect(timeWindow(Date.parse('2026-12-06T23:30:00+02:00'))).toBe('12723');
    expect(timeWindow(Date.parse('2026-01-05T08:10:00+02:00'))).toBe('01108');
  });

  it('alle 3 km/h rivi on pysähdys ja jää pois ennen yhdistämistä, ryhmä jää pois vain jos kaikki rivit ovat pysähdyksiä', () => {
    const aika = Date.parse('2026-12-06T12:00:00+02:00');
    const seg = (end: string, averageSpeed: number) => ({ start: { node: 'a' }, end: { node: end, timestamp: aika }, averageSpeed, mode: 'walk' as const });
    // Kohde b: rivit 0,5 m/s eli 1,8 km/h ja 1,0 m/s eli 3,6 km/h. Pysähdys jää pois ja nopeus on 1,0 m/s.
    // Kohde d: kaikki rivit alle rajan, joten koko kohde jää pois.
    const { rivit, hitaita } = yhdistaVientiin([seg('b', 0.5), seg('b', 1.0), seg('c', 2), seg('d', 0.3), seg('d', 0.7)], 0);
    expect(rivit.map((r) => [r.endNode, r.averageSpeed])).toEqual([['b', 1.0], ['c', 2]]);
    expect(hitaita).toBe(3);
  });
});
