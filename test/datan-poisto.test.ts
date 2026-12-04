// Polku: datan poisto. Testit on johdettu tiedostosta kayttajapolut.md.
import { describe, expect, it } from 'vitest';
import { computeFluency, createStore } from '../src/index';
import { interval } from './helpers';

describe('Datan poisto', () => {
  it('kaiken datan poisto tyhjentää tieosuudet ja sujuvuuskartan', async () => {
    const store = createStore();
    await store.addIntervals([interval('a', 15), interval('b', 20, 'car')]);
    await store.deleteAll();
    expect(await store.intervals()).toHaveLength(0);
    expect(computeFluency(await store.intervals(), 'bicycle').size).toBe(0);
  });
});
