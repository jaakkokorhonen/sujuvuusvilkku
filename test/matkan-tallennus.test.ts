// Polku: tallennus. Testit on johdettu tiedostosta kayttajapolut.md.
import { describe, expect, it } from 'vitest';
import { createStore, createWayTraverser, recordFixes, startRecorder } from '../src/index';
import { graph, kmh, runAll, track, segments } from './helpers';

describe('Tallennus: oikea tieosuus', () => {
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
    const fixes = track([0, -80]).to([0, 0], 12).to([500, 0], 18).to([500, -500], 18).to([700, -500], 15).fixes();
    const result = runAll(createWayTraverser(cross), fixes);
    expect(segments(result)).toContain('j1-right');
    expect(segments(result)).not.toContain('j1-straight');
    expect(segments(result)).not.toContain('j1-left');
  });

  it('ajoradan vieressä kulkeva pyörätie valitaan, kun jälki seuraa pyörätietä', () => {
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
    const fixes = track([0, -80]).to([0, 0], 12).to([0, 15], 8).to([800, 15], 20).to([800, 0], 8).to([800, -80], 10).fixes();
    const result = runAll(createWayTraverser(g), fixes);
    expect(segments(result)).toContain('cy0-cy1');
    expect(segments(result)).not.toContain('j0-j1');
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
    const drive = track([0, -80]).to([0, 0], 15).to([600, 0], 40).to([600, -80], 15).fixes();
    const result = runAll(createWayTraverser(g), drive);
    expect(segments(result)).toContain('j0-j1');
    expect(segments(result)).not.toContain('w0-w1');
  });


  it('aloitus- ja lopputienpätkästä ei tallennu mitään', () => {
    const fixes = track([0, -80]).to([0, 0], 12).to([500, 0], 18).to([1000, 0], 18).to([1000, 200], 10).fixes();
    expect(segments(runAll(createWayTraverser(cross), fixes))).toEqual(['j0-j1', 'j1-straight']);
  });

  it('kotona käynti ei tallenna kotipihaa, vaikka koti on umpikujassa ja sieltä lähdetään samaa tietä', async () => {
    // Kotipiha kuljetaan alle 3 km/h, koska kotona ollaan kaksi tuntia, joten sen jakso ei tallennu.
    const g = graph(
      { a: [-1000, 0], j: [0, 0], b: [1000, 0], sa: [-1000, 200], sb: [1000, 200], home: [0, -80] },
      [
        { id: 'katu1', nodes: ['a', 'j'] },
        { id: 'katu2', nodes: ['j', 'b'] },
        { id: 'sa', nodes: ['a', 'sa'] },
        { id: 'sb', nodes: ['b', 'sb'] },
        { id: 'kotipiha', nodes: ['j', 'home'], tags: { highway: 'service' } },
      ],
    );
    // Kadulta risteykseen j, pihatietä kotiin, kaksi tuntia kotona ja samaa pihatietä takaisin.
    const fixes = track([-1000, 200]).to([-1000, 0], 15).to([0, 0], 18).to([0, -80], 8).stay(7200)
      .to([0, 0], 8).to([1000, 0], 18).to([1000, 200], 15).fixes();
    const store = createStore();
    await recordFixes(store, g, fixes, 'bicycle');
    expect(segments(await store.segments()).filter((s) => s.includes('home'))).toEqual([]);
  });

  it('neljän minuutin liikennevalopysähdys ei katkaise tienpätkää', () => {
    const fixes = track([0, -80]).to([0, 0], 12).to([250, 0], 18).stay(240).to([500, 0], 18).to([1000, 0], 18).to([1000, 200], 10).fixes();
    expect(segments(runAll(createWayTraverser(cross), fixes))).toEqual(['j0-j1', 'j1-straight']);
  });
});

describe('Tallennus: nopeudet ja tallentuminen', () => {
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
    const byId = Object.fromEntries(runAll(createWayTraverser(street), fixes).map((r) => [`${r.start.node}-${r.end.node}`, r]));
    const expected = { 'j0-j1': [20, 16, 196], 'j1-j2': [8, 196, 646], 'j2-j3': [15, 646, 886] } as const;
    for (const [id, [speed, start, end]] of Object.entries(expected)) {
      expect(Math.abs(kmh(byId[id].averageSpeed) - speed)).toBeLessThanOrEqual(1);
      expect(Math.abs(byId[id].start.timestamp.getTime() / 1000 - start)).toBeLessThanOrEqual(5);
      expect(Math.abs(byId[id].end.timestamp.getTime() / 1000 - end)).toBeLessThanOrEqual(5);
    }
  });

  it('jakso tallentuu heti nopeuden muuttuessa, joten se säilyy, vaikka sovellus sulkeutuu kesken tallennuksen', async () => {
    // a 20 km/h ja b 8 km/h ovat eri nopeusluokissa, joten jakso a valmistuu, kun b on kuljettu.
    const fixes = track([0, -80]).to([0, 0], 18).to([1000, 0], 20).to([2000, 0], 8).to([3000, 0], 15).to([3000, 80], 10).fixes();
    const store = createStore();
    const recorder = startRecorder(store, street, 'bicycle');
    // Sovellus sulkeutuu, kun on ajettu risteyksen j2 ohi mutta ei vielä risteykseen j3.
    for (const f of fixes.filter((f) => f.timestamp <= 750_000)) await recorder.push(f);
    expect(segments(await store.segments())).toEqual(['j0-j1']);
  });

  it('alle 3 km/h kuljettu tienpätkä ei tallennu, ja yli 3 km/h kuljettu tallentuu', async () => {
    // Kotipiha 18 km/h, sitten tieosuus a 2 km/h, b 4 km/h ja c 15 km/h.
    const fixes = track([0, -80]).to([0, 0], 18).to([1000, 0], 2).to([2000, 0], 4).to([3000, 0], 15).to([3000, 80], 10).fixes();
    const store = createStore();
    await recordFixes(store, street, fixes, 'bicycle');
    // c:n jakso on kesken tallennuksen loppuessa, joten se ei tallennu.
    expect(segments(await store.segments())).toEqual(['j1-j2']);
  });
});
