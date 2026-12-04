// Käyttötapaus 2. Sama logiikka kuin kulku.js:n createJourneyWatcher.
import { distanceM } from './geo';
import type { Fix } from './types';

export function createJourneyWatcher(
  opts: { radiusM?: number; durationS?: number } = {},
): (fix: Fix) => boolean {
  const radiusM = opts.radiusM ?? 100;
  const durationMs = (opts.durationS ?? 300) * 1000;
  let recent: Fix[] = [];
  return (fix) => {
    // Unohda kaikki pisteet viimeiseen säteen ulkopuoliseen asti.
    let lastFar = -1;
    for (let i = 0; i < recent.length; i++) if (distanceM(fix, recent[i]) > radiusM) lastFar = i;
    if (lastFar >= 0) recent = recent.slice(lastFar + 1);
    const over = recent.length > 0 && fix.t - recent[0].t > durationMs;
    recent.push(fix);
    return over;
  };
}
