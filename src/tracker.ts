// Tieosuusmalli, kuvattu tiedostossa kayttotapaukset.md.
//
// Tila "etsitään": matkan alussa ei ole edellistä risteystä. Seurataan
// lähellä olevia risteyssolmuja, kunnes jonkin ohitus tunnistetaan. Tähän asti
// kuljettu matka on aloitustieosuus, eikä siitä tallennu mitään.
//
// Tila "risteyksessä": ehdokkaina ovat risteyksestä jatkuvat tieosuudet, paitsi
// se, jota pitkin tultiin. Jokaista seurataan samoilla pisteillä. Kun jonkin
// ehdokkaan päätepisteen ohitus tunnistetaan, valitaan valmistuneista se, jonka
// geometria sopii pisteisiin parhaiten. Lopputieosuus ei koskaan valmistu, joten
// siitä ei tallennu mitään.
import { dist, locate, polyline, projection, type Polyline, type XY } from './geo';
import type { Fix, Graph, Mode, Traversal } from './types';

/** Ohitettavan pisteen täytyy käydä tätä lähempänä. */
const PASS_RADIUS_M = 25;
/** Ohitus tunnistetaan, kun etäisyys on kasvanut tämän verran minimistä. */
const PASS_MARGIN_M = 15;
/** ...näin monessa peräkkäisessä pisteessä. */
const PASS_CONSECUTIVE = 3;
/** Etsintätilassa seurataan näin lähellä olevia solmuja. */
const SEARCH_RADIUS_M = 300;
/** Puskuria ei pidetä pidempään etsintätilassa. */
const SEARCH_BUFFER_MS = 10 * 60 * 1000;

interface Edge {
  id: number;
  wayId: string;
  from: string;
  to: string;
  line: Polyline;
}

interface Oriented {
  edge: Edge;
  far: string;
  line: Polyline;
}

/** Seuraa yhden pisteen ohitusta. */
interface PassWatch {
  dFirst: number;
  dMin: number;
  tMin: number;
  consecutive: number;
}

const newWatch = (d: number, t: number): PassWatch => ({ dFirst: d, dMin: d, tMin: t, consecutive: 0 });

function updateWatch(w: PassWatch, d: number, t: number) {
  if (d < w.dMin) {
    w.dMin = d;
    w.tMin = t;
    w.consecutive = 0;
  } else if (d > w.dMin + PASS_MARGIN_M) {
    w.consecutive += 1;
  } else {
    w.consecutive = 0;
  }
}

const watchFired = (w: PassWatch) => w.dMin < PASS_RADIUS_M && w.consecutive >= PASS_CONSECUTIVE;

interface Candidate {
  o: Oriented;
  watch: PassWatch;
  maxAlong: number;
  /** Pisteiden etäisyydet ehdokkaan geometriasta sopivuuden laskemiseen. */
  offsets: { t: number; d: number }[];
}

interface Network {
  xy: Map<string, XY>;
  edges: Edge[];
  /** Solmusta lähtevät tieosuudet suunnattuina solmusta poispäin. */
  out: Map<string, Oriented[]>;
}

// OSM:n highway-arvot, joita kukin kulkutapa ei voi käyttää. Lisäksi tie on
// suljettu, jos sen foot-, bicycle- tai motor_vehicle-tagi on "no".
const BLOCKED: Record<Mode, Set<string>> = {
  foot: new Set(['motorway', 'motorway_link', 'trunk', 'trunk_link']),
  bicycle: new Set(['motorway', 'motorway_link', 'trunk', 'trunk_link', 'steps']),
  car: new Set(['footway', 'path', 'cycleway', 'pedestrian', 'steps', 'bridleway', 'track', 'corridor']),
};
const ACCESS_TAG: Record<Mode, string> = { foot: 'foot', bicycle: 'bicycle', car: 'motor_vehicle' };

export function usableBy(tags: Record<string, string>, mode: Mode): boolean {
  if (BLOCKED[mode].has(tags.highway ?? '')) return false;
  if (tags[ACCESS_TAG[mode]] === 'no') return false;
  return true;
}

function buildNetwork(graph: Graph, toXY: (lon: number, lat: number) => XY, mode: Mode): Network {
  const xy = new Map(Object.entries(graph.nodes).map(([id, [lon, lat]]) => [id, toXY(lon, lat)]));
  const uses = new Map<string, number>();
  for (const w of graph.ways) for (const n of w.nodes) uses.set(n, (uses.get(n) ?? 0) + 1);
  // OSM-tie jaetaan tieosuuksiin jokaisessa solmussa, jota toinen tie käyttää.
  const isJunction = (w: { nodes: string[] }, i: number) =>
    i === 0 || i === w.nodes.length - 1 || (uses.get(w.nodes[i]) ?? 0) > 1;
  const edges: Edge[] = [];
  for (const w of graph.ways) {
    if (!usableBy(w.tags, mode)) continue;
    let start = 0;
    for (let i = 1; i < w.nodes.length; i++) {
      if (!isJunction(w, i)) continue;
      const ids = w.nodes.slice(start, i + 1);
      edges.push({ id: edges.length, wayId: w.id, from: ids[0], to: ids[ids.length - 1], line: polyline(ids.map((n) => xy.get(n)!)) });
      start = i;
    }
  }
  const out = new Map<string, Oriented[]>();
  const add = (node: string, o: Oriented) => out.set(node, [...(out.get(node) ?? []), o]);
  for (const e of edges) {
    add(e.from, { edge: e, far: e.to, line: e.line });
    add(e.to, { edge: e, far: e.from, line: polyline([...e.line.pts].reverse()) });
  }
  return { xy, edges, out };
}

export function createWayTracker(graph: Graph, opts: { mode: Mode }) {
  const nodeIds = Object.keys(graph.nodes);
  const [lon0, lat0] = nodeIds.length ? graph.nodes[nodeIds[0]] : [0, 0];
  const proj = projection(lon0, lat0);
  const net = buildNetwork(graph, proj.toXY, opts.mode);
  // Ruutuindeksi: etsintätilassa käydään läpi vain lähellä olevat risteykset.
  const CELL_M = SEARCH_RADIUS_M;
  const cellKey = (p: XY) => `${Math.floor(p[0] / CELL_M)}:${Math.floor(p[1] / CELL_M)}`;
  const grid = new Map<string, string[]>();
  for (const n of net.out.keys()) {
    const k = cellKey(net.xy.get(n)!);
    grid.set(k, [...(grid.get(k) ?? []), n]);
  }
  const nearbyNodes = (p: XY) => {
    const cx = Math.floor(p[0] / CELL_M);
    const cy = Math.floor(p[1] / CELL_M);
    const out: string[] = [];
    for (let dx = -1; dx <= 1; dx++) for (let dy = -1; dy <= 1; dy++) out.push(...(grid.get(`${cx + dx}:${cy + dy}`) ?? []));
    return out;
  };

  let buffer: { t: number; p: XY }[] = [];
  let mode: 'search' | 'junction' = 'search';
  let searchWatches = new Map<string, PassWatch>();
  let junctionT = 0;
  let candidates: Candidate[] = [];

  const startSearch = () => {
    mode = 'search';
    searchWatches = new Map();
    candidates = [];
  };

  const enterJunction = (node: string, t: number, incoming: Edge | null, out: Traversal[]) => {
    mode = 'junction';
    junctionT = t;
    candidates = (net.out.get(node) ?? [])
      .filter((o) => o.edge !== incoming)
      .map((o) => ({ o, watch: newWatch(dist(net.xy.get(node)!, net.xy.get(o.far)!), t), maxAlong: 0, offsets: [] }));
    if (candidates.length === 0) {
      startSearch();
      return;
    }
    buffer = buffer.filter((b) => b.t >= t);
    for (const b of buffer) {
      stepJunction(b, out);
      if (mode !== 'junction' || junctionT !== t) return;
    }
  };

  const stepSearch = (b: { t: number; p: XY }, out: Traversal[]) => {
    buffer = buffer.filter((x) => x.t >= b.t - SEARCH_BUFFER_MS);
    for (const [n, w] of searchWatches) {
      const d = dist(b.p, net.xy.get(n)!);
      if (d > 2 * SEARCH_RADIUS_M) searchWatches.delete(n);
      else updateWatch(w, d, b.t);
    }
    for (const n of nearbyNodes(b.p)) {
      if (searchWatches.has(n)) continue;
      const d = dist(b.p, net.xy.get(n)!);
      if (d < SEARCH_RADIUS_M) searchWatches.set(n, newWatch(d, b.t));
    }
    let best: [string, PassWatch] | null = null;
    for (const entry of searchWatches) {
      const w = entry[1];
      // Solmua on lähestytty eikä vain lähdetty siitä, kuten kotiovelta.
      if (watchFired(w) && w.dFirst - w.dMin >= PASS_MARGIN_M && (!best || w.tMin < best[1].tMin)) best = entry;
    }
    if (best) enterJunction(best[0], best[1].tMin, null, out);
  };

  const stepJunction = (b: { t: number; p: XY }, out: Traversal[]) => {
    const done: Candidate[] = [];
    for (const c of candidates) {
      const { distance, along } = locate(c.o.line, b.p);
      c.offsets.push({ t: b.t, d: distance });
      c.maxAlong = Math.max(c.maxAlong, along);
      updateWatch(c.watch, dist(b.p, net.xy.get(c.o.far)!), b.t);
      const L = c.o.line.length;
      const progressed = c.maxAlong >= L - Math.min(10, 0.3 * L);
      if (progressed && watchFired(c.watch) && c.watch.tMin > junctionT) done.push(c);
    }
    if (done.length === 0) return;
    const fit = (c: Candidate) => {
      const rel = c.offsets.filter((o) => o.t <= c.watch.tMin);
      return rel.reduce((s, o) => s + o.d, 0) / Math.max(1, rel.length);
    };
    const winner = done.reduce((a, c) => (fit(c) < fit(a) ? c : a));
    const seconds = (winner.watch.tMin - junctionT) / 1000;
    const L = winner.o.line.length;
    out.push({ wayId: winner.o.edge.wayId, startT: junctionT, endT: winner.watch.tMin, lengthM: L, speedMps: L / seconds, mode: opts.mode });
    enterJunction(winner.o.far, winner.watch.tMin, winner.o.edge, out);
  };

  return {
    push(fix: Fix): Traversal[] {
      const out: Traversal[] = [];
      const b = { t: fix.t, p: proj.toXY(fix.lon, fix.lat) };
      buffer.push(b);
      if (mode === 'search') stepSearch(b, out);
      else stepJunction(b, out);
      return out;
    },
    /** Matka päättyi. Kesken oleva lopputieosuus hylätään. */
    finish(): Traversal[] {
      buffer = [];
      startSearch();
      return [];
    },
  };
}
