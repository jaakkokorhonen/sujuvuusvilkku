// Käyttötapaus 5. Datan hallinta. Jakovalikon avautuminen on laitetesti.
import { describe, expect, it } from 'vitest';
import { computeFluency, createStore, recordJourney, toGeoJson, toGpx } from '../src/index';
import { graph, track } from './helpers';

const g = graph(
  { home: [0, -80], j0: [0, 0], s0: [0, 200], j1: [800, 0], s1: [800, 200], j2: [1600, 0], s2: [1600, 200], end: [1600, -80] },
  [
    { id: 'kotipiha', nodes: ['home', 'j0'], tags: { highway: 'service' } },
    { id: 's0', nodes: ['j0', 's0'] },
    { id: 'a', nodes: ['j0', 'j1'] },
    { id: 's1', nodes: ['j1', 's1'] },
    { id: 'b', nodes: ['j1', 'j2'] },
    { id: 's2', nodes: ['j2', 's2'] },
    { id: 'perille', nodes: ['j2', 'end'], tags: { highway: 'service' } },
  ],
);
const trip = (speed: number, startT: number) =>
  track([0, -80], startT).to([0, 0], 12).to([1600, 0], speed).to([1600, -80], 10).fixes();

describe('5. Datan hallinta', async () => {
  it('yhden matkan poisto palauttaa sujuvuuskartan tilaan, jossa matkaa ei olisi koskaan ollut', async () => {
    const withAll = createStore();
    await recordJourney(withAll, g, trip(15, 0), 'bicycle');
    const removed = await recordJourney(withAll, g, trip(25, 3_600_000), 'bicycle');
    await withAll.deleteJourney(removed);

    const never = createStore();
    await recordJourney(never, g, trip(15, 0), 'bicycle');

    expect(await withAll.fixes(removed)).toHaveLength(0);
    expect(await withAll.traversals(removed)).toHaveLength(0);
    expect(computeFluency(await withAll.traversals(), 'bicycle')).toEqual(computeFluency(await never.traversals(), 'bicycle'));
  });

  it('kaiken datan poisto tyhjentää kaiken', async () => {
    const store = createStore();
    await recordJourney(store, g, trip(15, 0), 'bicycle');
    await recordJourney(store, g, trip(20, 3_600_000), 'bicycle');
    await store.deleteAll();
    expect(await store.journeys()).toHaveLength(0);
    expect(await store.traversals()).toHaveLength(0);
  });

  it('vienti ja tuonti tyhjään sovellukseen säilyttää matkat, pisteet ja sujuvuuden', async () => {
    const src = createStore();
    await recordJourney(src, g, trip(15, 0), 'bicycle');
    await recordJourney(src, g, trip(20, 3_600_000), 'bicycle');
    const dst = createStore();
    await dst.importData(await src.exportData());
    expect((await dst.journeys()).sort()).toEqual((await src.journeys()).sort());
    for (const id of await src.journeys()) expect(await dst.fixes(id)).toEqual(await src.fixes(id));
    expect(computeFluency(await dst.traversals(), 'bicycle')).toEqual(computeFluency(await src.traversals(), 'bicycle'));
  });
});

describe('5. Vienti karttamuotoihin', () => {
  it('GPX sisältää yhden reitin matkaa kohti ja kaikki tallennetut pisteet', async () => {
    const store = createStore();
    await recordJourney(store, g, trip(15, 0), 'bicycle');
    await recordJourney(store, g, trip(20, 3_600_000), 'bicycle');
    const journeys = await Promise.all((await store.journeys()).map(async (id) => ({ id, fixes: await store.fixes(id) })));
    const gpx = toGpx(journeys);
    expect(gpx.match(/<trk>/g)).toHaveLength(2);
    expect(gpx.match(/<trkpt /g)).toHaveLength(journeys.reduce((n, j) => n + j.fixes.length, 0));
  });

  it('GeoJSON sisältää viivan jokaista sujuvuuskartan tietä kohti nopeuksineen', async () => {
    const store = createStore();
    await recordJourney(store, g, trip(18, 0), 'bicycle');
    const fluency = computeFluency(await store.traversals(), 'bicycle');
    const geo = JSON.parse(toGeoJson({ bicycle: fluency }, g));
    expect(geo.type).toBe('FeatureCollection');
    expect(geo.features.map((f: { properties: { wayId: string } }) => f.properties.wayId).sort()).toEqual([...fluency.keys()].sort());
    const a = geo.features.find((f: { properties: { wayId: string } }) => f.properties.wayId === 'a');
    expect(a.geometry.type).toBe('LineString');
    expect(a.properties.mode).toBe('bicycle');
    expect(Math.abs(a.properties.speedKmh - 18)).toBeLessThanOrEqual(1);
  });
});
