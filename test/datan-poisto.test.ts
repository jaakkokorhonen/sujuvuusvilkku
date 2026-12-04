// Polku: datan poisto. Testit on johdettu tiedostosta kayttajapolut.md.
import { describe, expect, it } from 'vitest';
import { computeFluency, createStore } from '../src/index';
import { traversal } from './helpers';

describe('Datan poisto', () => {
  it('kaiken datan poisto tyhjentää tieosuudet ja sujuvuuskartan', async () => {
    const store = createStore();
    await store.addTraversals([traversal('a', 15), traversal('b', 20, 'car')]);
    await store.deleteAll();
    expect(await store.traversals()).toHaveLength(0);
    expect(computeFluency(await store.traversals(), 'bicycle').size).toBe(0);
  });
});
