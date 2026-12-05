// Testien apufunktiot: käsin tehdyt segmenttirivit.
import type { Mode, Segment } from '../src/index';

export const kmh = (mps: number) => mps * 3.6;

export const segment = (startNode: string, endNode: string, speedKmh: number, mode: Mode = 'bicycle', endT = 60_000): Segment => ({
  start: { node: startNode },
  end: { node: endNode, timestamp: endT },
  averageSpeed: speedKmh / 3.6,
  mode,
});
