// Tasoprojektio metreihin. Riittää kaupunkimittakaavassa.
import type { Fix } from './types';

export type XY = [number, number];

const M_PER_DEG_LAT = 110540;
const M_PER_DEG_LON_EQ = 111320;

export interface Projection {
  toXY(lon: number, lat: number): XY;
}

export function projection(lon0: number, lat0: number): Projection {
  const kx = M_PER_DEG_LON_EQ * Math.cos((lat0 * Math.PI) / 180);
  return { toXY: (lon, lat) => [(lon - lon0) * kx, (lat - lat0) * M_PER_DEG_LAT] };
}

export function distanceM(a: Fix, b: Fix): number {
  const kx = M_PER_DEG_LON_EQ * Math.cos((((a.lat + b.lat) / 2) * Math.PI) / 180);
  return Math.hypot((a.lon - b.lon) * kx, (a.lat - b.lat) * M_PER_DEG_LAT);
}

export const dist = (a: XY, b: XY) => Math.hypot(a[0] - b[0], a[1] - b[1]);

/** Murtoviiva ja sen kumulatiiviset pituudet. */
export interface Polyline {
  pts: XY[];
  cum: number[];
  length: number;
}

export function polyline(pts: XY[]): Polyline {
  const cum = [0];
  for (let i = 1; i < pts.length; i++) cum.push(cum[i - 1] + dist(pts[i - 1], pts[i]));
  return { pts, cum, length: cum[cum.length - 1] };
}

/** Pisteen etäisyys murtoviivasta ja lähimmän kohdan etäisyys alusta. */
export function locate(line: Polyline, p: XY): { distance: number; along: number } {
  let best = { distance: Infinity, along: 0 };
  for (let i = 1; i < line.pts.length; i++) {
    const [ax, ay] = line.pts[i - 1];
    const [bx, by] = line.pts[i];
    const dx = bx - ax;
    const dy = by - ay;
    const len2 = dx * dx + dy * dy;
    const u = len2 === 0 ? 0 : Math.max(0, Math.min(1, ((p[0] - ax) * dx + (p[1] - ay) * dy) / len2));
    const d = Math.hypot(p[0] - (ax + u * dx), p[1] - (ay + u * dy));
    if (d < best.distance) best = { distance: d, along: line.cum[i - 1] + u * Math.sqrt(len2) };
  }
  return best;
}
