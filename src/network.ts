// Tiivis tieverkko. Koko tieverkko pidetään muistissa kerralla, joten
// segmentit ja niiden päätesolmut ovat numerotaulukoissa eivätkä olioina.
// Tieverkkotiedostossa ei ole solmutaulua: segmentillä on alku- ja loppusolmun
// OSM-tunniste ja koordinaatit järjestyksessä. Päätesolmuilla on sisäinen
// indeksi 0..n-1, ja niiden koordinaatit ovat segmentin ensimmäinen ja viimeinen
// koordinaatti. Risteys tunnistetaan yhteisestä päätesolmun tunnisteesta.
// Tietomalli: tietomalli.md, "Solmu" ja "Segmentti tieverkossa".
import type { Graph } from './types';

export interface CompactNetwork {
  /** Päätesolmujen määrä. Välisolmuja ei ole solmuina. */
  nodeCount: number;
  segmentCount: number;
  /** Päätesolmun tunniste tieverkkotiedostossa: merkkijonot (testit) tai OSM-numerot. */
  nodeIds: string[] | Float64Array;
  /** Päätesolmun koordinaatit segmentin ensimmäisestä tai viimeisestä koordinaatista. */
  lon: Float64Array;
  lat: Float64Array;
  /** Segmentin alku- ja loppusolmun indeksit. */
  segmentStart: Int32Array;
  segmentEnd: Int32Array;
  /** Segmentin i pisteet järjestyksessä ovat segmentOffsets[i] .. segmentOffsets[i + 1]). */
  segmentOffsets: Int32Array;
  /** Pisteen k pituusaste on coords[2k] ja leveysaste coords[2k + 1]. */
  coords: Float64Array;
}

interface RawSegment<Id> {
  start: Id;
  end: Id;
  /** Koordinaatit lon, lat, lon, lat… järjestyksessä. */
  coords: ArrayLike<number>;
}

function build<Id extends string | number>(segments: RawSegment<Id>[], makeIds: (ids: Id[]) => string[] | Float64Array): CompactNetwork {
  const index = new Map<Id, number>();
  const ids: Id[] = [];
  const lonList: number[] = [];
  const latList: number[] = [];
  const nodeOf = (id: Id, lon: number, lat: number) => {
    let i = index.get(id);
    if (i === undefined) {
      i = ids.length;
      index.set(id, i);
      ids.push(id);
      lonList.push(lon);
      latList.push(lat);
    }
    return i;
  };
  const segmentOffsets = new Int32Array(segments.length + 1);
  const coords = new Float64Array(segments.reduce((s, g) => s + g.coords.length, 0));
  const segmentStart = new Int32Array(segments.length);
  const segmentEnd = new Int32Array(segments.length);
  let k = 0;
  segments.forEach((g, i) => {
    const c = g.coords;
    segmentOffsets[i] = k / 2;
    segmentStart[i] = nodeOf(g.start, c[0], c[1]);
    segmentEnd[i] = nodeOf(g.end, c[c.length - 2], c[c.length - 1]);
    for (let j = 0; j < c.length; j++) coords[k++] = c[j];
  });
  segmentOffsets[segments.length] = k / 2;
  return {
    nodeCount: ids.length,
    segmentCount: segments.length,
    nodeIds: makeIds(ids),
    lon: Float64Array.from(lonList),
    lat: Float64Array.from(latList),
    segmentStart,
    segmentEnd,
    segmentOffsets,
    coords,
  };
}

/**
 * Rakentaa tiiviin verkon testien Graph-oliosta. Tiet pilkotaan segmenteiksi
 * samalla pilkkomissäännöllä kuin scripts/build-network.mjs: tie katkaistaan
 * jokaisessa solmussa, joka esiintyy useammassa tiessä, sekä tien päässä.
 * Välisolmujen tunnisteet jäävät pois kuten tieverkkotiedostossa.
 */
export function fromGraph(graph: Graph): CompactNetwork {
  const uses = new Map<string, number>();
  for (const w of graph.ways) for (const n of new Set(w.nodes)) uses.set(n, (uses.get(n) ?? 0) + 1);
  const segments: RawSegment<string>[] = [];
  for (const w of graph.ways) {
    let current = [w.nodes[0]];
    for (let k = 1; k < w.nodes.length; k++) {
      current.push(w.nodes[k]);
      if (k === w.nodes.length - 1 || uses.get(w.nodes[k])! > 1) {
        segments.push({ start: current[0], end: current[current.length - 1], coords: current.flatMap((n) => graph.nodes[n]) });
        current = [w.nodes[k]];
      }
    }
  }
  return build(segments, (ids) => ids);
}

/** sql.js-tietokannan se osa, jota rakentaja käyttää. */
export interface SqlDatabase {
  prepare(sql: string): { step(): boolean; get(): unknown[]; free(): unknown };
}

/**
 * Purkaa geometry-sarakkeen: pisteet järjestyksessä Int32-pareina (lon, lat)
 * little-endian-muodossa, kiintopisteenä 1e-7 astetta kuten OSM:n koordinaatit.
 */
export function decodeGeometry(blob: Uint8Array): Float64Array {
  const view = new DataView(blob.buffer, blob.byteOffset, blob.byteLength);
  const out = new Float64Array(blob.byteLength / 4);
  for (let i = 0; i < out.length; i++) out[i] = view.getInt32(i * 4, true) / 1e7;
  return out;
}

/** Rakentaa tiiviin verkon tieverkon SQLite-tiedostosta (taulu segment). */
export function fromSqlite(db: SqlDatabase): CompactNetwork {
  const segments: RawSegment<number>[] = [];
  const rows = db.prepare('SELECT start_node, end_node, geometry FROM segment');
  while (rows.step()) {
    const r = rows.get();
    segments.push({ start: Number(r[0]), end: Number(r[1]), coords: decodeGeometry(r[2] as Uint8Array) });
  }
  rows.free();
  return build(segments, (ids) => Float64Array.from(ids));
}

/** Päätesolmun tunniste tieverkkotiedostossa merkkijonona. */
export const nodeIdOf = (net: CompactNetwork, n: number): string => String(net.nodeIds[n]);

/** Segmentin s koordinaatit [lon, lat] tieverkkotiedoston järjestyksessä. */
export function segmentPoints(net: CompactNetwork, s: number): [number, number][] {
  const out: [number, number][] = [];
  for (let k = net.segmentOffsets[s]; k < net.segmentOffsets[s + 1]; k++) out.push([net.coords[2 * k], net.coords[2 * k + 1]]);
  return out;
}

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
  const out = segmentPoints(net, s);
  return forward === undefined ? out.reverse() : out;
}
