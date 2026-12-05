// Regressiotesti: kun risteys oli ohitettu, uuden seurattavan segmentin
// tasoittimelle syötettiin myös ohitusta edeltävät muistin pisteet. Jos
// segmentin loppusolmu oli lähellä risteykseen johtanutta reittiä, ohitusarvio
// löysi ohituksen heti, ja syntyi edestakainen silmukka segmenttejä, joiden
// kesto oli nolla tai negatiivinen. Havaittu puhelimen GPS-datan toistossa
// 5.12.2026. Polku: kayttotapaukset.md, "Osuuksien muodostus tieosuuksista", kohta 3.
import { describe, expect, it } from 'vitest';
import { createWayTraverser, fromGraph, toKulkuFix } from '../../src/index';

const M = 111_320;
const K = Math.cos((60 * Math.PI) / 180);
/** Metrit origosta (25 E, 60 N) koordinaateiksi [lon, lat]. */
const p = (x: number, y: number): [number, number] => [25 + x / (M * K), 60 + y / M];

describe('Tienpätkien seuranta', () => {
  it('ei muodosta edestakaista silmukkaa, kun loppusolmu on risteykseen johtaneen reitin vieressä', () => {
    // Risteyksestä J lähtevä segmentti kiertää takaisin solmuun E, joka on
    // 200 m ennen risteystä 8 m tulotien vieressä. Segmentit ovat suunnattuja,
    // joten kaksisuuntaisen tien umpikuja As on kahden segmentin pää eli
    // risteys, ja seuranta alkaa siitä. Siksi reitti jatkuu E:n jälkeen 600 m,
    // jotta tasoittimen viive ehtii vahvistaa E:n ohituksen ennen reitin loppua.
    const nodes: Record<string, [number, number]> = {
      As: p(0, -200), A: p(0, 0), J: p(1000, 0),
      q1: p(1300, 0), q2: p(1300, 150), q3: p(800, 150), E: p(800, 8), Es: p(800, 600),
    };
    const net = fromGraph({ nodes, ways: [{ id: 'w1', tags: {}, nodes: ['As', 'A', 'J'] }, { id: 'w2', tags: {}, nodes: ['J', 'q1', 'q2', 'q3', 'E'] }, { id: 'w3', tags: {}, nodes: ['E', 'Es'] }] });
    const route: [number, number][] = [[0, 0], [1000, 0], [1300, 0], [1300, 150], [800, 150], [800, 8], [800, 600]];
    const traverse = createWayTraverser(net, 'walk');
    const durations: number[] = [];
    let t = 0;
    for (let i = 0; i < route.length - 1; i++) {
      const [x0, y0] = route[i];
      const [x1, y1] = route[i + 1];
      const length = Math.hypot(x1 - x0, y1 - y0);
      // 10 m/s, piste sekunnin välein ja 3 m tien sivussa.
      for (let s = 0; s < length; s += 10, t++) {
        const [lon, lat] = p(x0 + ((x1 - x0) * s) / length + 2, y0 + ((y1 - y0) * s) / length + 3);
        for (const segment of traverse(toKulkuFix({ lon, lat, timestamp: t * 1000 }))) {
          durations.push(segment.end.timestamp.getTime() - segment.start.timestamp.getTime());
        }
      }
    }
    expect(durations.length).toBeGreaterThan(0);
    expect(durations.every((d) => d > 0)).toBe(true);
  });

  it('ei palauta umpikujan segmenttiä uudelleen vanhoilla ohituksilla', () => {
    // Regressio 5.12.2026 klo 14:54: auto ajoi 41 m umpikujaan ja takaisin, ja
    // analyst palautti saman ohituksen moneen kertaan, nopeudet jopa 5876 km/h.
    // Kulku.js:n ohitusajat kertovat, kelpasiko kulku: segmentti, jonka
    // alkuohitus on ennen edellisen loppuohitusta, ei kelpaa.
    const nodes: Record<string, [number, number]> = {
      As: p(-600, 0), A: p(0, 0), An: p(0, 300), J: p(500, 0), D: p(500, 41), B: p(1000, 0), Bn: p(1000, 300), Bs: p(2000, 0),
    };
    // A ja B ovat risteyksiä poikkikatujen An ja Bn ansiosta, joten A–J ja
    // J–B ovat kokonaisia segmenttejä. Reitti jatkuu B:n jälkeen 1000 m, jotta
    // tasoittimen viive ehtii vahvistaa B:n ohituksen.
    const net = fromGraph({ nodes, ways: [
      { id: 'w1', tags: { highway: 'residential' }, nodes: ['As', 'A', 'J', 'B', 'Bs'] },
      { id: 'w2', tags: { highway: 'residential' }, nodes: ['J', 'D'] },
      { id: 'w3', tags: { highway: 'residential' }, nodes: ['A', 'An'] },
      { id: 'w4', tags: { highway: 'residential' }, nodes: ['B', 'Bn'] },
    ] });
    const route: [number, number][] = [[-600, 0], [500, 0], [500, 41], [500, 0], [2000, 0]];
    const traverse = createWayTraverser(net, 'car');
    const found: { speed: number; start: number; end: number }[] = [];
    let t = 0;
    for (let i = 0; i < route.length - 1; i++) {
      const [x0, y0] = route[i];
      const [x1, y1] = route[i + 1];
      const length = Math.hypot(x1 - x0, y1 - y0);
      // Umpikujassa 3 m/s, muualla 10 m/s, piste sekunnin välein.
      const step = length < 100 ? 3 : 10;
      for (let s = 0; s < length; s += step, t++) {
        const [lon, lat] = p(x0 + ((x1 - x0) * s) / length + 1, y0 + ((y1 - y0) * s) / length + 2);
        for (const g of traverse(toKulkuFix({ lon, lat, timestamp: t * 1000 }))) {
          found.push({ speed: g.averageSpeed * 3.6, start: g.start.timestamp.getTime(), end: g.end.timestamp.getTime() });
        }
      }
    }
    expect(found.length).toBeGreaterThan(0);
    expect(found.every((g) => g.speed < 100)).toBe(true);
    for (let i = 1; i < found.length; i++) expect(found[i].start).toBeGreaterThanOrEqual(found[i - 1].end);
  });
});
