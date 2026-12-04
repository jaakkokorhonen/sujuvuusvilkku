// Käyttötapaus 2. Matkan päättyminen.
import { describe, expect, it } from 'vitest';
import { createJourneyWatcher, createWayTracker, type Fix } from '../src/index';
import { graph, track } from './helpers';

const endsAt = (fixes: Fix[]) => {
  const isOver = createJourneyWatcher();
  return fixes.findIndex((f) => isOver(f));
};

describe('2. Matkan päättyminen', () => {
  it('pysähdys 6 minuutiksi 50 metrin säteelle päättää matkan', () => {
    const fixes = track([0, 0]).to([500, 0], 18).to([530, 20], 5).stay(360).fixes();
    expect(endsAt(fixes)).toBeGreaterThan(-1);
  });

  it('4 minuutin pysähdys liikennevaloihin ei päätä matkaa', () => {
    const fixes = track([0, 0]).to([500, 0], 18).stay(240).to([1000, 0], 18).fixes();
    expect(endsAt(fixes)).toBe(-1);
  });

  it('hidas 150 metrin liike 6 minuutissa ei päätä matkaa', () => {
    const fixes = track([0, 0]).to([150, 0], 1.5).fixes();
    expect(endsAt(fixes)).toBe(-1);
  });

  it('umpikujaan ajo ja pysähdys ei kaada käsittelyä, ja matka päättyy (regressio: kulku.js viimeinen solmu)', () => {
    const g = graph(
      { home: [0, -80], j0: [0, 0], j0s: [0, 100], j1: [400, 0], j1s: [400, 100], end: [700, 0] },
      [
        { id: 'piha', nodes: ['home', 'j0'], tags: { highway: 'service' } },
        { id: 'sivu0', nodes: ['j0', 'j0s'] },
        { id: 'a', nodes: ['j0', 'j1'] },
        { id: 'sivu1', nodes: ['j1', 'j1s'] },
        { id: 'umpikuja', nodes: ['j1', 'end'] },
      ],
    );
    const fixes = track([0, -80]).to([0, 0], 15).to([700, 0], 18).to([720, 0], 5).stay(360).fixes();
    const tracker = createWayTracker(g, { mode: 'bicycle' });
    const isOver = createJourneyWatcher();
    let over = false;
    expect(() => {
      for (const f of fixes) {
        tracker.push(f);
        if (isOver(f)) over = true;
      }
      tracker.finish();
    }).not.toThrow();
    expect(over).toBe(true);
  });
});
