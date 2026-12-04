// Keinotekoiset tieverkot ja GPS-jäljet metreinä Helsingin keskustan ympärillä.
import { fromGraph, toKulkuFix, type CompactNetwork, type Fix, type Interval, type KulkuFix, type Mode, type WaySegment } from '../src/index';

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
    fixes(): Fix[] {
      return pts.map(({ xy: [x, y], t }) => {
        const [lon, lat] = toLonLat([x, y]);
        return { lon, lat, t };
      });
    },
  };
  return api;
}

export const kmh = (mps: number) => mps * 3.6;

/** Ajaa kaikki pisteet tienpätkien seurannan läpi ja palauttaa kaikki solmuvälit. */
export function runAll(traverseWays: (f: KulkuFix) => WaySegment[], fixes: Fix[]): WaySegment[] {
  const out: WaySegment[] = [];
  for (const f of fixes) out.push(...traverseWays(toKulkuFix(f)));
  return out;
}

/** Tiet kulkujärjestyksessä, peräkkäiset saman tien solmuvälit kerran. */
export const ways = (rs: { way: string }[]) => rs.map((r) => r.way).filter((w, i, a) => i === 0 || a[i - 1] !== w);

export const interval = (way: string, speedKmh: number, mode: Mode = 'bicycle', endT = 60_000): Interval => ({
  way,
  averageSpeed: speedKmh / 3.6,
  end: { node: `${way}-loppu`, timestamp: endT },
  mode,
});
