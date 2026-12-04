// Tiivis tieverkko. Koko tieverkko pidetään muistissa kerralla, joten solmut ja
// tiet ovat numerotaulukoissa eivätkä olioina. Solmuilla ja teillä on sisäinen
// indeksi 0..n-1. Tagit eivät vaikuta tieosuusmalliin, joten niitä ei säilytetä.
import { projection } from './geo';
import type { Graph } from './types';

export interface CompactNetwork {
  nodeCount: number;
  wayCount: number;
  lon: Float64Array;
  lat: Float64Array;
  /** Solmun paikka metreinä ensimmäisen solmun ympärillä, sama projektio kuin tieosuusmallissa. */
  x: Float64Array;
  y: Float64Array;
  /** Tien i solmut ovat wayNodes[wayOffsets[i] .. wayOffsets[i + 1]). */
  wayOffsets: Int32Array;
  wayNodes: Int32Array;
  /** Tien tunniste: merkkijonot (testit) tai OSM-numerot, joiden tunniste on `w${numero}`. */
  wayIds: string[] | Float64Array;
}

export function wayIdOf(net: CompactNetwork, i: number): string {
  return Array.isArray(net.wayIds) ? net.wayIds[i] : `w${net.wayIds[i]}`;
}

function project(lon: Float64Array, lat: Float64Array) {
  const n = lon.length;
  const proj = projection(n ? lon[0] : 0, n ? lat[0] : 0);
  const x = new Float64Array(n);
  const y = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    const [px, py] = proj.toXY(lon[i], lat[i]);
    x[i] = px;
    y[i] = py;
  }
  return { x, y };
}

/** Rakentaa tiiviin verkon Graph-oliosta. Solmujen järjestys on Object.keys(graph.nodes). */
export function fromGraph(graph: Graph): CompactNetwork {
  const ids = Object.keys(graph.nodes);
  const index = new Map(ids.map((id, i) => [id, i]));
  const lon = new Float64Array(ids.length);
  const lat = new Float64Array(ids.length);
  ids.forEach((id, i) => ([lon[i], lat[i]] = graph.nodes[id]));
  const wayOffsets = new Int32Array(graph.ways.length + 1);
  const total = graph.ways.reduce((s, w) => s + w.nodes.length, 0);
  const wayNodes = new Int32Array(total);
  let k = 0;
  graph.ways.forEach((w, i) => {
    wayOffsets[i] = k;
    for (const n of w.nodes) wayNodes[k++] = index.get(n)!;
  });
  wayOffsets[graph.ways.length] = k;
  return { nodeCount: ids.length, wayCount: graph.ways.length, lon, lat, ...project(lon, lat), wayOffsets, wayNodes, wayIds: graph.ways.map((w) => w.id) };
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

/** Rakentaa tiiviin verkon suoraan tieverkon SQLite-tiedostosta (taulut node ja way_node). */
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
  const wayCount = scalar(db, 'SELECT COUNT(DISTINCT way_id) FROM way_node');
  const total = scalar(db, 'SELECT COUNT(*) FROM way_node');
  const wayIds = new Float64Array(wayCount);
  const wayOffsets = new Int32Array(wayCount + 1);
  const wayNodes = new Int32Array(total);
  const rows = db.prepare('SELECT way_id, node_id FROM way_node ORDER BY way_id, seq');
  let w = -1;
  let k = 0;
  while (rows.step()) {
    const r = rows.get() as number[];
    if (w < 0 || r[0] !== wayIds[w]) {
      w++;
      wayIds[w] = r[0];
      wayOffsets[w] = k;
    }
    wayNodes[k++] = indexOf(r[1]);
  }
  rows.free();
  wayOffsets[wayCount] = k;
  return { nodeCount, wayCount, lon, lat, ...project(lon, lat), wayOffsets, wayNodes, wayIds };
}

const stringIndex = new WeakMap<CompactNetwork, Map<string, number>>();

function findWay(net: CompactNetwork, wayId: string): number {
  if (Array.isArray(net.wayIds)) {
    let m = stringIndex.get(net);
    if (!m) stringIndex.set(net, (m = new Map(net.wayIds.map((id, i) => [id, i]))));
    return m.get(wayId) ?? -1;
  }
  if (!/^w\d+$/.test(wayId)) return -1;
  const id = Number(wayId.slice(1));
  const ids = net.wayIds;
  let lo = 0;
  let hi = ids.length - 1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (ids[mid] === id) return mid;
    if (ids[mid] < id) lo = mid + 1;
    else hi = mid - 1;
  }
  return -1;
}

/** Tien koordinaatit [lon, lat] järjestyksessä, tai null jos tietä ei ole. */
/** Tieosuuden koordinaatit tunnisteesta muotoa "w123:4-9". */
export function segmentCoordinates(net: CompactNetwork, segment: string): [number, number][] | null {
  const m = /^(.*):(\d+)-(\d+)$/.exec(segment);
  if (!m) return null;
  const w = findWay(net, m[1]);
  if (w < 0) return null;
  const from = net.wayOffsets[w] + Number(m[2]);
  const to = net.wayOffsets[w] + Number(m[3]);
  if (to >= net.wayOffsets[w + 1]) return null;
  const out: [number, number][] = [];
  for (let k = from; k <= to; k++) out.push([net.lon[net.wayNodes[k]], net.lat[net.wayNodes[k]]]);
  return out;
}

export function wayCoordinates(net: CompactNetwork, wayId: string): [number, number][] | null {
  const w = findWay(net, wayId);
  if (w < 0) return null;
  const out: [number, number][] = [];
  for (let k = net.wayOffsets[w]; k < net.wayOffsets[w + 1]; k++) out.push([net.lon[net.wayNodes[k]], net.lat[net.wayNodes[k]]]);
  return out;
}
