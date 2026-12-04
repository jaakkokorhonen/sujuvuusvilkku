// Tieosuusmalli, jonka varaan käyttötapaukset 3 ja 4 rakentuvat.
import { describe, expect, it } from 'vitest';
import { createStore, createWayTracker, recordJourney, usableBy } from '../src/index';
import { graph, kmh, runAll, toLonLat, track, type XY } from './helpers';

const ids = (rs: { wayId: string }[]) => rs.map((r) => r.wayId);

describe('Osuuksien muodostus tieosuuksista', () => {
  // Risteys j1, josta jatkuu kolme tieosuutta: suoraan, vasemmalle ja oikealle.
  const cross = graph(
    {
      home: [0, -80], j0: [0, 0], s0: [0, 200], j1: [500, 0],
      straight: [1000, 0], left: [500, 500], right: [500, -500],
      sEnd: [1000, 200], lEnd: [700, 500], rEnd: [700, -500],
    },
    [
      { id: 'kotipiha', nodes: ['home', 'j0'], tags: { highway: 'service' } },
      { id: 's0', nodes: ['j0', 's0'] },
      { id: 'tulo', nodes: ['j0', 'j1'] },
      { id: 'suoraan', nodes: ['j1', 'straight'] },
      { id: 'vasen', nodes: ['j1', 'left'] },
      { id: 'oikea', nodes: ['j1', 'right'] },
      { id: 'suoraanJatko', nodes: ['straight', 'sEnd'] },
      { id: 'vasenJatko', nodes: ['left', 'lEnd'] },
      { id: 'oikeaJatko', nodes: ['right', 'rEnd'] },
    ],
  );

  it('risteyksessä oikealle kääntyvä tieosuus valitaan, muille ei tallennu mitään', () => {
    const fixes = track([0, -80]).to([0, 0], 12).to([500, 0], 18).to([500, -500], 18).to([700, -500], 15).fixes(3);
    const result = runAll(createWayTracker(cross, { mode: 'bicycle' }), fixes);
    expect(ids(result)).toContain('oikea');
    expect(ids(result)).not.toContain('suoraan');
    expect(ids(result)).not.toContain('vasen');
  });

  it('pyörätie 15 m ajoradan vieressä valitaan, kun jälki seuraa sitä ±8 m kohinalla', () => {
    const g = graph(
      {
        home: [0, -80], j0: [0, 0], s0: [0, 200], cy0: [0, 15],
        j1: [800, 0], cy1: [800, 15], s1: [800, 200], end: [800, -80],
      },
      [
        { id: 'kotipiha', nodes: ['home', 'j0'], tags: { highway: 'service' } },
        { id: 's0', nodes: ['j0', 'cy0', 's0'] },
        { id: 'ajorata', nodes: ['j0', 'j1'], tags: { highway: 'secondary' } },
        { id: 'pyoratie', nodes: ['cy0', 'cy1'], tags: { highway: 'cycleway' } },
        { id: 's1', nodes: ['j1', 'cy1', 's1'] },
        { id: 'perille', nodes: ['j1', 'end'], tags: { highway: 'service' } },
      ],
    );
    const fixes = track([0, -80]).to([0, 0], 12).to([0, 15], 8).to([800, 15], 20).to([800, 0], 8).to([800, -80], 10).fixes(8, 7);
    const result = runAll(createWayTracker(g, { mode: 'bicycle' }), fixes);
    expect(ids(result)).toContain('pyoratie');
    expect(ids(result)).not.toContain('ajorata');
  });

  it('3 minuutin pysähdys risteyksessä ei tuota omaa tieosuutta', () => {
    const fixes = track([0, -80]).to([0, 0], 12).to([500, 0], 18).stay(180).to([1000, 0], 18).to([1000, 200], 15).fixes(2);
    const result = runAll(createWayTracker(cross, { mode: 'bicycle' }), fixes);
    expect(ids(result)).toEqual(['tulo', 'suoraan']);
  });

  it('aloitus- ja lopputieosuuden pisteitä ei ole tietokannassa eikä viennissä', async () => {
    const fixes = track([0, -80]).to([0, 0], 12).to([500, 0], 18).to([1000, 0], 18).to([1000, 200], 10).fixes();
    const store = createStore();
    const id = await recordJourney(store, cross, fixes, 'bicycle');
    const near = (p: { lon: number; lat: number }, xy: XY, m: number) => {
      const [lon, lat] = toLonLat(xy);
      return Math.hypot((p.lon - lon) * 55400, (p.lat - lat) * 110540) < m;
    };
    const kept = await store.fixes(id);
    expect(kept.length).toBeGreaterThan(0);
    expect(kept.some((p) => near(p, [0, -80], 40))).toBe(false);
    expect(kept.some((p) => near(p, [1000, 200], 100))).toBe(false);
    expect(ids(await store.traversals(id))).toEqual(['tulo', 'suoraan']);
    const exported = await store.exportData();
    // Kotiovi on samalla pituuspiirillä kuin risteys j0, joten tarkistetaan leveysaste.
    const [, homeLat] = toLonLat([0, -80]);
    expect(exported).not.toContain(homeLat.toFixed(5));
  });

  it('puiston polku valitaan tieosuudeksi kuten katu', () => {
    const g = graph(
      { home: [0, -80], j0: [0, 0], s0: [0, 200], p1: [300, 150], p2: [600, 0], s2: [600, 200], end: [600, -80] },
      [
        { id: 'kotipiha', nodes: ['home', 'j0'], tags: { highway: 'service' } },
        { id: 's0', nodes: ['j0', 's0'] },
        { id: 'polku', nodes: ['j0', 'p1', 'p2'], tags: { highway: 'path' } },
        { id: 's2', nodes: ['p2', 's2'] },
        { id: 'perille', nodes: ['p2', 'end'], tags: { highway: 'service' } },
      ],
    );
    const fixes = track([0, -80]).to([0, 0], 12).to([300, 150], 15).to([600, 0], 15).to([600, -80], 10).fixes(3);
    const result = runAll(createWayTracker(g, { mode: 'bicycle' }), fixes);
    expect(ids(result)).toEqual(['polku']);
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
    const walk = track([0, -80]).to([0, 0], 5).to([0, 8], 5).to([600, 8], 6).to([600, 0], 5).to([600, -80], 5).fixes(2, 3);
    const ride = track([0, -80]).to([0, 0], 12).to([600, 0], 20).to([600, -80], 10).fixes(2, 4);
    const onFoot = runAll(createWayTracker(g, { mode: 'foot' }), walk);
    const onRoad = runAll(createWayTracker(g, { mode: 'bicycle' }), ride);
    const sidewalk = onFoot.find((r) => r.wayId === 'jalkakaytava');
    const road = onRoad.find((r) => r.wayId === 'ajorata');
    expect(Math.abs(kmh(sidewalk!.speedMps) - 6)).toBeLessThanOrEqual(1);
    expect(Math.abs(kmh(road!.speedMps) - 20)).toBeLessThanOrEqual(1);
    expect(ids(onFoot)).not.toContain('ajorata');
    expect(ids(onRoad)).not.toContain('jalkakaytava');
  });
});

describe('Kulkutavat: kävely, pyöräily ja autoilu', () => {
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

  it('auto kirjautuu ajoradalle eikä viereiselle jalkakäytävälle', () => {
    const drive = track([0, -80]).to([0, 0], 15).to([600, 0], 40).to([600, -80], 15).fixes(2, 5);
    const result = runAll(createWayTracker(g, { mode: 'car' }), drive);
    expect(ids(result)).toContain('ajorata');
    expect(ids(result)).not.toContain('jalkakaytava');
    expect(result.every((r) => r.mode === 'car')).toBe(true);
  });

  it('kävelijä ei kirjaudu moottoritielle', () => {
    expect(usableBy({ highway: 'motorway' }, 'foot')).toBe(false);
    expect(usableBy({ highway: 'footway' }, 'foot')).toBe(true);
    expect(usableBy({ highway: 'footway' }, 'car')).toBe(false);
    expect(usableBy({ highway: 'residential', bicycle: 'no' }, 'bicycle')).toBe(false);
  });
});
