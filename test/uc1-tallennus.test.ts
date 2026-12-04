// Matkan tallennus. Laitetesti lukitusta näytöstä ajetaan puhelimessa.
// GPS-pisteitä ei tallenneta, vaan vain tunnistetut tieosuudet.
import { describe, expect, it } from 'vitest';
import { createStore, startSession } from '../src/index';
import { graph, track } from './helpers';

describe('Matkan tallennus', () => {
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

  it('tieosuus tallentuu heti, kun se valmistuu, joten sovelluksen sulkeutuminen kesken matkan ei hävitä sitä', async () => {
    const fixes = track([0, -80]).to([0, 0], 12).to([1600, 0], 18).to([1600, -80], 10).fixes();
    const store = createStore();
    const session = await startSession(store, g, 'bicycle', fixes[0].t);
    // Sovellus sulkeutuu, kun on ajettu risteyksen j1 ohi mutta ei vielä risteykseen j2.
    for (const f of fixes.slice(0, Math.floor(fixes.length * 0.7))) await session.push(f);
    expect((await store.traversals(session.journeyId)).map((t) => t.wayId)).toEqual(['a']);
  });
});
