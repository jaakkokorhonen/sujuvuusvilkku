// Keinotekoiset tieverkot ja GPS-jäljet metreinä Helsingin keskustan ympärillä.
import { fromGraph, toKulkuFix, toTraversal, type CompactNetwork, type Fix, type KulkuFix, type Traversal, type WaySegment } from '../src/index';

const LAT0 = 60.17;
const LON0 = 24.94;
const M_PER_DEG_LAT = 110540;
const M_PER_DEG_LON = 111320 * Math.cos((LAT0 * Math.PI) / 180);

export type XY = [number, number];

export const toLonLat = ([x, y]: XY): [number, number] => [
  LON0 + x / M_PER_DEG_LON,
  LAT0 + y / M_PER_DEG_LAT,
];

/** Rakentaa tieverkon metrikoordinaateista. */
export function graph(
  nodes: Record<string, XY>,
  ways: { id: string; nodes: string[]; tags?: Record<string, string> }[],
): CompactNetwork {
  return fromGraph({
    nodes: Object.fromEntries(
      Object.entries(nodes).map(([id, xy]) => [id, toLonLat(xy)]),
    ),
    ways: ways.map((w) => ({ id: w.id, nodes: w.nodes, tags: w.tags ?? { highway: 'residential' } })),
  });
}

/** Toistettava satunnaislukugeneraattori kohinaa varten. */
function rng(seed: number): () => number {
  let s = seed >>> 0;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 2 ** 32;
  };
}

/**
 * Jäljen rakentaja. Piste joka sekunti. to() kulkee suoraa viivaa annetulla
 * nopeudella, stay() pysyy paikallaan.
 */
export function track(start: XY, startT = 0) {
  const pts: { xy: XY; t: number }[] = [{ xy: start, t: startT }];
  const last = () => pts[pts.length - 1];
  const api = {
    to(target: XY, kmh: number) {
      const { xy: [x0, y0], t: t0 } = last();
      const dist = Math.hypot(target[0] - x0, target[1] - y0);
      const secs = Math.max(1, Math.round(dist / (kmh / 3.6)));
      for (let i = 1; i <= secs; i++) {
        const f = i / secs;
        pts.push({ xy: [x0 + f * (target[0] - x0), y0 + f * (target[1] - y0)], t: t0 + i * 1000 });
      }
      return api;
    },
    stay(seconds: number) {
      const { xy, t: t0 } = last();
      for (let i = 1; i <= seconds; i++) pts.push({ xy, t: t0 + i * 1000 });
      return api;
    },
    /** noiseM: keinotekoinen tasainen siirtymä ±noiseM. Ei kuvaa oikeaa GPS-virhettä. */
    fixes(noiseM = 0, seed = 1): Fix[] {
      const r = rng(seed);
      return pts.map(({ xy: [x, y], t }) => {
        const [lon, lat] = toLonLat([x + (r() * 2 - 1) * noiseM, y + (r() * 2 - 1) * noiseM]);
        return { lon, lat, t };
      });
    },
  };
  return api;
}

export const kmh = (mps: number) => mps * 3.6;

/** Ajaa kaikki pisteet kulku.js:n tieosuustunnistuksen läpi ja palauttaa kaikki tieosuudet sovelluksen muodossa. */
export function runAll(
  traverseWays: (f: KulkuFix) => WaySegment[],
  mode: Traversal['mode'],
  fixes: Fix[],
): Traversal[] {
  const out: Traversal[] = [];
  for (const f of fixes) out.push(...traverseWays(toKulkuFix(f)).map((s) => toTraversal(s, mode)));
  return out;
}

export const traversal = (wayId: string, speedKmh: number, mode: Traversal['mode'] = 'bicycle', startT = 0): Traversal => ({
  wayId,
  segment: wayId,
  startT,
  endT: startT + 60_000,
  lengthM: (speedKmh / 3.6) * 60,
  speedMps: speedKmh / 3.6,
  mode,
});
