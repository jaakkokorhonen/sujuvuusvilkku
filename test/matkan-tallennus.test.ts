// Polku: matkan tallennus. Testit on johdettu tiedostosta kayttajapolut.md.
import { describe, expect, it } from 'vitest';
import { createJourneyWatcher, createStore, createWayTracker, recordJourney, startSession, type Fix } from '../src/index';
import { graph, kmh, runAll, track } from './helpers';

const ids = (rs: { wayId: string }[]) => rs.map((r) => r.wayId);

describe('Matkan tallennus: oikea tieosuus', () => {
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


  it('risteyksessä valitaan tieosuus, jota pitkin jatkettiin', () => {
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


  it('aloitus- ja lopputieosuudesta ei tallennu mitään', async () => {
    const fixes = track([0, -80]).to([0, 0], 12).to([500, 0], 18).to([1000, 0], 18).to([1000, 200], 10).fixes();
    const store = createStore();
    const id = await recordJourney(store, cross, fixes, 'bicycle');
    expect(ids(await store.traversals(id))).toEqual(['tulo', 'suoraan']);
  });
});

describe('Matkan tallennus: nopeudet ja tallentuminen', () => {
  // Kotoa pihatietä risteykseen j0, kolme kilometrin tieosuutta ja pihatietä perille.
  const street = graph(
    {
      home: [0, -80], j0: [0, 0], j1: [1000, 0], j2: [2000, 0], j3: [3000, 0], dest: [3000, 80],
      s0: [0, 200], s1: [1000, 200], s2: [2000, 200], s3: [3200, 0],
    },
    [
      { id: 'kotipiha', nodes: ['home', 'j0'], tags: { highway: 'service' } },
      { id: 'a', nodes: ['j0', 'j1'] },
      { id: 'b', nodes: ['j1', 'j2'] },
      { id: 'c', nodes: ['j2', 'j3'] },
      { id: 'perille', nodes: ['j3', 'dest'], tags: { highway: 'service' } },
      { id: 's0', nodes: ['j0', 's0'] },
      { id: 's1', nodes: ['j1', 's1'] },
      { id: 's2', nodes: ['j2', 's2'] },
      { id: 's3', nodes: ['j3', 's3'] },
    ],
  );

  it('tunnetun nopeuden jäljestä lasketut nopeudet ovat ±1 km/h ja ohitusajat ±5 s', () => {
    // Kotipiha 80 m 18 km/h eli 16 s, sitten 20, 8 ja 15 km/h kilometri kerrallaan.
    const fixes = track([0, -80]).to([0, 0], 18).to([1000, 0], 20).to([2000, 0], 8).to([3000, 0], 15).to([3000, 80], 10).fixes();
    const byId = Object.fromEntries(runAll(createWayTracker(street, { mode: 'bicycle' }), fixes).map((r) => [r.wayId, r]));
    const expected = { a: [20, 16, 196], b: [8, 196, 646], c: [15, 646, 886] } as const;
    for (const [id, [speed, start, end]] of Object.entries(expected)) {
      expect(Math.abs(kmh(byId[id].speedMps) - speed)).toBeLessThanOrEqual(1);
      expect(Math.abs(byId[id].startT / 1000 - start)).toBeLessThanOrEqual(5);
      expect(Math.abs(byId[id].endT / 1000 - end)).toBeLessThanOrEqual(5);
    }
  });

  it('kuuden minuutin pysähdys päättää matkan, neljän minuutin pysähdys ei', () => {
    const endsAt = (fixes: Fix[]) => {
      const isOver = createJourneyWatcher();
      return fixes.findIndex((f) => isOver(f));
    };
    expect(endsAt(track([0, 0]).to([500, 0], 18).stay(360).fixes())).toBeGreaterThan(-1);
    expect(endsAt(track([0, 0]).to([500, 0], 18).stay(240).to([1000, 0], 18).fixes())).toBe(-1);
  });

  it('tieosuus tallentuu heti valmistuessaan, joten se säilyy, vaikka sovellus sulkeutuu kesken matkan', async () => {
    const fixes = track([0, -80]).to([0, 0], 18).to([3000, 0], 18).to([3000, 80], 10).fixes();
    const store = createStore();
    const session = await startSession(store, street, 'bicycle', fixes[0].t);
    // Sovellus sulkeutuu, kun on ajettu risteyksen j1 ohi mutta ei vielä risteykseen j2.
    for (const f of fixes.filter((f) => f.t <= 300_000)) await session.push(f);
    expect(ids(await store.traversals(session.journeyId))).toEqual(['a']);
  });
});
