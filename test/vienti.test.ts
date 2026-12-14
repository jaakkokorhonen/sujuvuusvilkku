// Polku: visualisointien vienti. Esimerkit ovat speksin päätöksestä 7.12.2026,
// sessiorepon loydokset/reitti-pr/vienti-kayttajapolut.md, osio Viennin tietosisältö.
import { describe, expect, it } from 'vitest';
import { timeWindow, yhdistaVientiin } from '../src/vienti';
import { kuittaa, lueRajat, vietavatRivit } from '../app/vienti';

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

  it('vienti kuittaa vain viedyt alueet, valitsemattoman alueen ja tuntemattoman alueen rivit jäävät vietäviksi', () => {
    const rivi = (ts: number) => ({ end: { timestamp: ts } });
    const rivit = [
      { rivi: rivi(100), alue: '00100' },
      { rivi: rivi(200), alue: '00430' },
      { rivi: rivi(300), alue: null },
    ];
    // Ensimmäinen vienti raja 500, 00430 jätetään valitsematta.
    expect(vietavatRivit(rivit, {}, 500).map((r) => r.alue)).toEqual(['00100', '00430']);
    const rajat = kuittaa({}, ['00100'], 500);
    expect(rajat).toEqual({ '00100': 500 });
    // Toinen vienti tarjoaa yhä 00430:n rivin.
    expect(vietavatRivit(rivit, rajat, 600).map((r) => r.alue)).toEqual(['00430']);
  });

  it('vanhan globaalin rajan kuittaamat rivit tarjotaan uudelleen, koska alueella ei ole omaa rajaa', () => {
    expect(lueRajat(null)).toEqual({});
    expect(lueRajat('roskaa')).toEqual({});
    expect(lueRajat('{"00100":5,"x":"y"}')).toEqual({ '00100': 5 });
    expect(vietavatRivit([{ rivi: { end: { timestamp: 1 } }, alue: '00430' }], lueRajat(null), 10)).toHaveLength(1);
  });
});
