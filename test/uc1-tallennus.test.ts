// Käyttötapaus 1. Matkan tallennus. Laitetestit (lukittu näyttö, sovelluksen
// uudelleenkäynnistys) ajetaan puhelimessa, eivät tässä.
import { describe, expect, it } from 'vitest';
import { createStore, recoverUnfinished, startSession } from '../src/index';
import { graph, toLonLat, track } from './helpers';

describe('1. Matkan tallennus', () => {
  it('sama piste samalla aikaleimalla tallentuu kerran (regressio: kaksinkertainen start_recording)', async () => {
    const store = createStore();
    const id = await store.startJourney('bicycle', 0);
    const [fix] = track([0, 0]).fixes();
    await store.addFix(id, fix);
    await store.addFix(id, { ...fix });
    expect(await store.fixes(id)).toHaveLength(1);
  });
});

describe('1. Matkan tallennus, sovelluksen sulkeminen kesken matkan', () => {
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

  it('sulkemista edeltäneet pisteet säilyvät, ja käynnistyksessä matka päätetään ja alku karsitaan', async () => {
    const fixes = track([0, -80]).to([0, 0], 12).to([1600, 0], 18).to([1600, -80], 10).fixes();
    const store = createStore();
    const session = await startSession(store, g, 'bicycle', fixes[0].t);
    const half = fixes.slice(0, Math.floor(fixes.length * 0.7));
    for (const f of half) await session.push(f);
    // Sovellus suljetaan tässä. Pisteet ovat jo tietokannassa.
    expect(await store.fixes(session.journeyId)).toHaveLength(half.length);
    expect(await store.unfinishedJourneys()).toEqual([session.journeyId]);

    await recoverUnfinished(store, g);
    expect(await store.unfinishedJourneys()).toEqual([]);
    const kept = await store.fixes(session.journeyId);
    expect(kept.length).toBeGreaterThan(0);
    const [, homeLat] = toLonLat([0, -80]);
    expect(kept.every((f) => f.lat > homeLat + 0.0005)).toBe(true);
    expect((await store.traversals(session.journeyId)).map((t) => t.wayId)).toEqual(['a']);
  });
});
