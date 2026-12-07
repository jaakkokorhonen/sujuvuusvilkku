// Polku: visualisointien vienti. Esimerkit ovat speksin päätöksestä 7.12.2026,
// sessiorepon loydokset/reitti-pr/vienti-kayttajapolut.md, osio Viennin tietosisältö.
import { describe, expect, it } from 'vitest';
import { timeWindow } from '../src/vienti';

describe('Visualisointien vienti', () => {
  it('aikaikkuna on kuukausi, viikonpäivä ja tunti Suomen aikaa', () => {
    // Joulukuun sunnuntai kello 23 on 12723 ja tammikuun maanantai kello 8 on 01108.
    expect(timeWindow(Date.parse('2026-12-06T23:30:00+02:00'))).toBe('12723');
    expect(timeWindow(Date.parse('2026-01-05T08:10:00+02:00'))).toBe('01108');
  });
});
