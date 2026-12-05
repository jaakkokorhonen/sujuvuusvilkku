// Polku: datan poisto. Testit on johdettu tiedostosta kayttajapolut.md.
import { describe, expect, it } from 'vitest';
import { computeFluency, createStore } from '../src/index';
import { segment } from './helpers';

describe('Datan poisto', () => {
  it('kaiken datan poisto tyhjentää tieosuudet ja sujuvuuskartan', async () => {
    const store = createStore();
    await store.add([segment('1', '2', 15), segment('2', '3', 20, 'car')]);
    await store.clear();
    expect(await store.getAll()).toHaveLength(0);
    expect(computeFluency(await store.getAll(), 'bicycle')).toHaveLength(0);
  });
});
