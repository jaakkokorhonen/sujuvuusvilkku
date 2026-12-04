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
import { projection } from './geo';
import { fromGraph, wayIdOf, type CompactNetwork } from './network';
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

/** Suunnattu tieosuus: tieosuus * 2 + suunta (0 = alusta loppuun, 1 = lopusta alkuun). */
type Oriented = number;

interface Candidate {
  o: Oriented;
  watch: PassWatch;
  maxAlong: number;
  /** Pisteiden etäisyydet ehdokkaan geometriasta sopivuuden laskemiseen. */
  offsets: { t: number; d: number }[];
}

/**
 * Tieosuudet numerotaulukoina. Tieosuus e on tien edgeWay[e] solmut
 * net.wayNodes[edgeStart[e] .. edgeEnd[e]] (molemmat mukaan lukien).
 */
interface Segments {
  edgeWay: Int32Array;
  edgeStart: Int32Array;
  edgeEnd: Int32Array;
  /** Pituus kumpaankin suuntaan erikseen laskettuna, kuten murtoviivan kumulatiivinen summa. */
  lenFwd: Float64Array;
  lenRev: Float64Array;
  /** Solmusta lähtevät suunnatut tieosuudet: outList[outOffsets[n] .. outOffsets[n + 1]). */
  outOffsets: Int32Array;
  outList: Int32Array;
  /** Ruutuindeksi: risteyssolmut solukoodin mukaan, ensiesiintymisjärjestyksessä. */
  grid: Map<number, number[]>;
}

const CELL_M = SEARCH_RADIUS_M;
const CELL_BIAS = 2 ** 20;
const cellCode = (cx: number, cy: number) => (cx + CELL_BIAS) * 2 ** 21 + (cy + CELL_BIAS);

// Tieosuusmalli ei riipu kulkutavasta, joten saman verkon kaikki mallit jakavat sen.
const segmentCache = new WeakMap<CompactNetwork, Segments>();

function buildSegments(net: CompactNetwork): Segments {
  const cached = segmentCache.get(net);
  if (cached) return cached;
  const { wayOffsets, wayNodes, x, y } = net;
  const uses = new Int32Array(net.nodeCount);
  for (let k = 0; k < wayNodes.length; k++) uses[wayNodes[k]]++;
  // OSM-tie jaetaan tieosuuksiin jokaisessa solmussa, jota toinen tie käyttää.
  let count = 0;
  for (let w = 0; w < net.wayCount; w++) {
    const a = wayOffsets[w];
    const b = wayOffsets[w + 1];
    for (let k = a + 1; k < b; k++) if (k === b - 1 || uses[wayNodes[k]] > 1) count++;
  }
  const edgeWay = new Int32Array(count);
  const edgeStart = new Int32Array(count);
  const edgeEnd = new Int32Array(count);
  let e = 0;
  for (let w = 0; w < net.wayCount; w++) {
    const a = wayOffsets[w];
    const b = wayOffsets[w + 1];
    let start = a;
    for (let k = a + 1; k < b; k++) {
      if (!(k === b - 1 || uses[wayNodes[k]] > 1)) continue;
      edgeWay[e] = w;
      edgeStart[e] = start;
      edgeEnd[e] = k;
      e++;
      start = k;
    }
  }
  const lenFwd = new Float64Array(count);
  const lenRev = new Float64Array(count);
  for (let i = 0; i < count; i++) {
    let s = 0;
    for (let k = edgeStart[i] + 1; k <= edgeEnd[i]; k++) {
      const p = wayNodes[k - 1];
      const q = wayNodes[k];
      s += Math.hypot(x[p] - x[q], y[p] - y[q]);
    }
    lenFwd[i] = s;
    s = 0;
    for (let k = edgeEnd[i] - 1; k >= edgeStart[i]; k--) {
      const p = wayNodes[k + 1];
      const q = wayNodes[k];
      s += Math.hypot(x[p] - x[q], y[p] - y[q]);
    }
    lenRev[i] = s;
  }
  // Lähtevät tieosuudet tieosuuksien järjestyksessä, ensin alkusolmu sitten loppusolmu.
  const outOffsets = new Int32Array(net.nodeCount + 1);
  for (let i = 0; i < count; i++) {
    outOffsets[wayNodes[edgeStart[i]] + 1]++;
    outOffsets[wayNodes[edgeEnd[i]] + 1]++;
  }
  for (let n = 0; n < net.nodeCount; n++) outOffsets[n + 1] += outOffsets[n];
  const fill = outOffsets.slice(0, net.nodeCount);
  const outList = new Int32Array(2 * count);
  const grid = new Map<number, number[]>();
  const seen = new Uint8Array(net.nodeCount);
  const addToGrid = (n: number) => {
    if (seen[n]) return;
    seen[n] = 1;
    const code = cellCode(Math.floor(x[n] / CELL_M), Math.floor(y[n] / CELL_M));
    const list = grid.get(code);
    if (list) list.push(n);
    else grid.set(code, [n]);
  };
  for (let i = 0; i < count; i++) {
    const from = wayNodes[edgeStart[i]];
    const to = wayNodes[edgeEnd[i]];
    outList[fill[from]++] = i * 2;
    addToGrid(from);
    outList[fill[to]++] = i * 2 + 1;
    addToGrid(to);
  }
  const segs = { edgeWay, edgeStart, edgeEnd, lenFwd, lenRev, outOffsets, outList, grid };
  segmentCache.set(net, segs);
  return segs;
}

type XY = [number, number];
const dist = (a: XY, b: XY) => Math.hypot(a[0] - b[0], a[1] - b[1]);

/** Tieosuusmalli. Ottaa tiiviin verkon; Graph muunnetaan sellaiseksi (testit). */
/** Sama projektio, jolla verkon x ja y on laskettu. */
const projectionOf = (net: CompactNetwork) => projection(net.nodeCount ? net.lon[0] : 0, net.nodeCount ? net.lat[0] : 0);

export function createWayTracker(network: CompactNetwork | Graph, opts: { mode: Mode }) {
  const net = 'wayNodes' in network ? network : fromGraph(network);
  const proj = projectionOf(net);
  const S = buildSegments(net);
  const { x, y, wayNodes } = net;
  const nodeXY = (n: number): XY => [x[n], y[n]];
  const edgeOf = (o: Oriented) => o >> 1;
  const farOf = (o: Oriented) => wayNodes[o & 1 ? S.edgeStart[o >> 1] : S.edgeEnd[o >> 1]];
  const lengthOf = (o: Oriented) => (o & 1 ? S.lenRev[o >> 1] : S.lenFwd[o >> 1]);

  /** Pisteen etäisyys suunnatusta tieosuudesta ja lähimmän kohdan etäisyys alusta. */
  const locate = (o: Oriented, p: XY) => {
    const e = o >> 1;
    const first = o & 1 ? S.edgeEnd[e] : S.edgeStart[e];
    const last = o & 1 ? S.edgeStart[e] : S.edgeEnd[e];
    const step = o & 1 ? -1 : 1;
    let distance = Infinity;
    let along = 0;
    let cum = 0;
    for (let k = first + step; k !== last + step; k += step) {
      const a = wayNodes[k - step];
      const b = wayNodes[k];
      const ax = x[a];
      const ay = y[a];
      const dx = x[b] - ax;
      const dy = y[b] - ay;
      const len2 = dx * dx + dy * dy;
      const u = len2 === 0 ? 0 : Math.max(0, Math.min(1, ((p[0] - ax) * dx + (p[1] - ay) * dy) / len2));
      const d = Math.hypot(p[0] - (ax + u * dx), p[1] - (ay + u * dy));
      if (d < distance) {
        distance = d;
        along = cum + u * Math.sqrt(len2);
      }
      cum += Math.hypot(ax - x[b], ay - y[b]);
    }
    return { distance, along };
  };

  // Ruutuindeksi: etsintätilassa käydään läpi vain lähellä olevat risteykset.
  const nearbyNodes = (p: XY) => {
    const cx = Math.floor(p[0] / CELL_M);
    const cy = Math.floor(p[1] / CELL_M);
    const out: number[] = [];
    for (let dx = -1; dx <= 1; dx++) for (let dy = -1; dy <= 1; dy++) out.push(...(S.grid.get(cellCode(cx + dx, cy + dy)) ?? []));
    return out;
  };

  let buffer: { t: number; p: XY }[] = [];
  let mode: 'search' | 'junction' = 'search';
  let searchWatches = new Map<number, PassWatch>();
  let junctionT = 0;
  let candidates: Candidate[] = [];

  const startSearch = () => {
    mode = 'search';
    searchWatches = new Map();
    candidates = [];
  };

  const enterJunction = (node: number, t: number, incoming: number, out: Traversal[]) => {
    mode = 'junction';
    junctionT = t;
    candidates = [];
    for (let k = S.outOffsets[node]; k < S.outOffsets[node + 1]; k++) {
      const o = S.outList[k];
      if (edgeOf(o) === incoming) continue;
      candidates.push({ o, watch: newWatch(dist(nodeXY(node), nodeXY(farOf(o))), t), maxAlong: 0, offsets: [] });
    }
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
      const d = dist(b.p, nodeXY(n));
      if (d > 2 * SEARCH_RADIUS_M) searchWatches.delete(n);
      else updateWatch(w, d, b.t);
    }
    for (const n of nearbyNodes(b.p)) {
      if (searchWatches.has(n)) continue;
      const d = dist(b.p, nodeXY(n));
      if (d < SEARCH_RADIUS_M) searchWatches.set(n, newWatch(d, b.t));
    }
    let best: [number, PassWatch] | null = null;
    for (const entry of searchWatches) {
      const w = entry[1];
      // Solmua on lähestytty eikä vain lähdetty siitä, kuten kotiovelta.
      if (watchFired(w) && w.dFirst - w.dMin >= PASS_MARGIN_M && (!best || w.tMin < best[1].tMin)) best = entry;
    }
    if (best) enterJunction(best[0], best[1].tMin, -1, out);
  };

  const stepJunction = (b: { t: number; p: XY }, out: Traversal[]) => {
    const done: Candidate[] = [];
    for (const c of candidates) {
      const { distance, along } = locate(c.o, b.p);
      c.offsets.push({ t: b.t, d: distance });
      c.maxAlong = Math.max(c.maxAlong, along);
      updateWatch(c.watch, dist(b.p, nodeXY(farOf(c.o))), b.t);
      const L = lengthOf(c.o);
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
    const L = lengthOf(winner.o);
    const e = edgeOf(winner.o);
    const w = S.edgeWay[e];
    const wayId = wayIdOf(net, w);
    const segment = `${wayId}:${S.edgeStart[e] - net.wayOffsets[w]}-${S.edgeEnd[e] - net.wayOffsets[w]}`;
    out.push({ wayId, segment, startT: junctionT, endT: winner.watch.tMin, lengthM: L, speedMps: L / seconds, mode: opts.mode });
    enterJunction(farOf(winner.o), winner.watch.tMin, edgeOf(winner.o), out);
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
