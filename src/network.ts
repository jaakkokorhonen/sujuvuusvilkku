// Tiivis tieverkko. Koko tieverkko pidetään muistissa kerralla, joten solmut ja
// segmentit ovat numerotaulukoissa eivätkä olioina. Solmuilla ja segmenteillä on
// sisäinen indeksi 0..n-1. Tietomalli: tietomalli.md, "Solmu" ja "Segmentti
// tieverkossa".
import type { Graph } from './types';

export interface CompactNetwork {
  nodeCount: number;
  segmentCount: number;
  /** Solmun tunniste tieverkkotiedostossa: merkkijonot (testit) tai OSM-numerot. */
  nodeIds: string[] | Float64Array;
  lon: Float64Array;
  lat: Float64Array;
  /** Segmentin alku- ja loppusolmun indeksit. */
  segmentStart: Int32Array;
  segmentEnd: Int32Array;
  /** Segmentin i solmut järjestyksessä ovat segmentNodes[segmentOffsets[i] .. segmentOffsets[i + 1]). */
  segmentOffsets: Int32Array;
  segmentNodes: Int32Array;
}

function build(nodeIds: string[] | Float64Array, lon: Float64Array, lat: Float64Array, segments: number[][]): CompactNetwork {
  const segmentOffsets = new Int32Array(segments.length + 1);
  const segmentNodes = new Int32Array(segments.reduce((s, n) => s + n.length, 0));
  const segmentStart = new Int32Array(segments.length);
  const segmentEnd = new Int32Array(segments.length);
  let k = 0;
  segments.forEach((nodes, i) => {
    segmentOffsets[i] = k;
    segmentStart[i] = nodes[0];
    segmentEnd[i] = nodes[nodes.length - 1];
    for (const n of nodes) segmentNodes[k++] = n;
  });
  segmentOffsets[segments.length] = k;
  return { nodeCount: lon.length, segmentCount: segments.length, nodeIds, lon, lat, segmentStart, segmentEnd, segmentOffsets, segmentNodes };
}

/**
 * Rakentaa tiiviin verkon testien Graph-oliosta. Tiet pilkotaan segmenteiksi
 * samalla pilkkomissäännöllä kuin scripts/build-network.mjs: tie katkaistaan
 * jokaisessa solmussa, joka esiintyy useammassa tiessä, sekä tien päässä.
 */
export function fromGraph(graph: Graph): CompactNetwork {
  const ids = Object.keys(graph.nodes);
  const index = new Map(ids.map((id, i) => [id, i]));
  const lon = new Float64Array(ids.length);
  const lat = new Float64Array(ids.length);
  ids.forEach((id, i) => ([lon[i], lat[i]] = graph.nodes[id]));
  const uses = new Map<string, number>();
  for (const w of graph.ways) for (const n of new Set(w.nodes)) uses.set(n, (uses.get(n) ?? 0) + 1);
  const segments: number[][] = [];
  for (const w of graph.ways) {
    let current = [index.get(w.nodes[0])!];
    for (let k = 1; k < w.nodes.length; k++) {
      current.push(index.get(w.nodes[k])!);
      if (k === w.nodes.length - 1 || uses.get(w.nodes[k])! > 1) {
        segments.push(current);
        current = [index.get(w.nodes[k])!];
      }
    }
  }
  return build(ids, lon, lat, segments);
}

/** sql.js-tietokannan se osa, jota rakentaja käyttää. */
export interface SqlDatabase {
  prepare(sql: string): { step(): boolean; get(): unknown[]; free(): unknown };
}

function scalar(db: SqlDatabase, sql: string): number {
  const s = db.prepare(sql);
  s.step();
  const v = Number(s.get()[0]);
  s.free();
  return v;
}

/** Rakentaa tiiviin verkon tieverkon SQLite-tiedostosta (taulut node ja segment). */
export function fromSqlite(db: SqlDatabase): CompactNetwork {
  const nodeCount = scalar(db, 'SELECT COUNT(*) FROM node');
  const nodeIds = new Float64Array(nodeCount);
  const lon = new Float64Array(nodeCount);
  const lat = new Float64Array(nodeCount);
  const nodes = db.prepare('SELECT id, lon, lat FROM node ORDER BY id');
  for (let i = 0; nodes.step(); i++) {
    const r = nodes.get() as number[];
    nodeIds[i] = r[0];
    lon[i] = r[1];
    lat[i] = r[2];
  }
  nodes.free();
  // Solmun indeksi puolitushaulla järjestetystä id-taulukosta, ilman erillistä hakurakennetta.
  const indexOf = (id: number) => {
    let lo = 0;
    let hi = nodeCount - 1;
    while (lo <= hi) {
      const mid = (lo + hi) >> 1;
      const v = nodeIds[mid];
      if (v === id) return mid;
      if (v < id) lo = mid + 1;
      else hi = mid - 1;
    }
    throw new Error(`Tieverkosta puuttuu solmu ${id}`);
  };
  const segments: number[][] = [];
  const rows = db.prepare('SELECT nodes FROM segment');
  while (rows.step()) segments.push((JSON.parse(String(rows.get()[0])) as number[]).map(indexOf));
  rows.free();
  return build(nodeIds, lon, lat, segments);
}

/** Solmun tunniste tieverkkotiedostossa merkkijonona. */
export const nodeIdOf = (net: CompactNetwork, n: number): string => String(net.nodeIds[n]);

const segmentIndex = new WeakMap<CompactNetwork, Map<string, number>>();

/** Segmentin koordinaatit [lon, lat] alku- ja loppusolmun järjestyksessä, tai null jos segmenttiä ei ole. */
export function segmentCoordinates(net: CompactNetwork, startNode: string, endNode: string): [number, number][] | null {
  let m = segmentIndex.get(net);
  if (!m) {
    m = new Map();
    for (let s = 0; s < net.segmentCount; s++) m.set(`${nodeIdOf(net, net.segmentStart[s])} ${nodeIdOf(net, net.segmentEnd[s])}`, s);
    segmentIndex.set(net, m);
  }
  const forward = m.get(`${startNode} ${endNode}`);
  const s = forward ?? m.get(`${endNode} ${startNode}`);
  if (s === undefined) return null;
  const out: [number, number][] = [];
  for (let k = net.segmentOffsets[s]; k < net.segmentOffsets[s + 1]; k++) out.push([net.lon[net.segmentNodes[k]], net.lat[net.segmentNodes[k]]]);
  return forward === undefined ? out.reverse() : out;
}
