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

  it('kohde, jonka yhdistetty keskinopeus on alle 3 km/h, jää pois ja lasketaan hitaisiin', () => {
    const aika = Date.parse('2026-12-06T12:00:00+02:00');
    const seg = (end: string, averageSpeed: number) => ({ start: { node: 'a' }, end: { node: end, timestamp: aika }, averageSpeed, mode: 'walk' as const });
    // Hidas kohde b: rivit 0,5 ja 1,0 m/s, keskiarvo 0,75 m/s eli 2,7 km/h, vaikka toinen rivi yksin ylittäisi rajan.
    const { rivit, hitaita } = yhdistaVientiin([seg('b', 0.5), seg('b', 1.0), seg('c', 2)], 0);
    expect(rivit.map((r) => r.endNode)).toEqual(['c']);
    expect(hitaita).toBe(1);
  });
});
