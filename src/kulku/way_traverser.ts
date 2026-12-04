// Tieosuuksien tunnistus kulku.js:n osista. Lisäys TypeScript-siirtoon, ei osa
// alkuperäistä kulku.js:ää. Malli on kuvattu tiedostossa kayttotapaukset.md,
// osio "Osuuksien muodostus tieosuuksista".
//
// Reitin paikalla on OSM-tieosuus. Tieosuus on OSM-tien osa risteyksestä
// risteykseen tai tien päähän; risteys on solmu, jota käyttää useampi tie.
//
// Aloitus: edellistä risteystä ei ole. Jokaiselle risteykselle, joka on
// itinerary watcherin oletussäteen (50 m) sisällä, luodaan kulku.js:n smoother ja
// node passing -estimaattori kuten linestring traverserin solmulle. Ensimmäinen
// risteys, jota on lähestytty ja joka on sitten ohitettu, aloittaa seurannan.
// Jos ohitusaika on sama kuin risteyksen ensimmäisen pisteen aika, risteystä ei
// lähestytty vaan siitä vain lähdettiin, eikä se kelpaa.
//
// Ehdokkaat: risteyksestä jatkuvat tieosuudet paitsi tulosuunta. Kukin annetaan
// kulku.js:lle reittinä ehdokkaan suunnassa: createSegmentAnalyst tunnistaa
// solmujen ohitukset ja createItineraryWatcher oletusarvoilla reitillä pysymisen.
// Ehdokas, jolta on poistuttu, hylätään. Uusille ehdokkaille syötetään ensin
// pisteet FIX_MEMORY_IN_SECONDS ajalta ennen risteyksen ohitusaikaa, kuten
// linestring traverser tekee siirtyessään seuraavaan solmuun.
//
// Päätös: ehdokas valmistuu, kun sen viimeisen solmun ohitus tunnistetaan. Jos
// valmistuu useampi, valitaan se, jonka geometriasta pisteiden keskimääräinen
// etäisyys alku- ja loppusolmun ohitusten välillä on pienin. Valmistumaton
// lopputieosuus ja aloitusta edeltävä matka eivät tuota tulosta.
import type { KulkuFix } from './fix';
import { DEFAULT_OFF_ITINERARY_DISTANCE_IN_METERS, createItineraryWatcher } from './itinerary_watcher';
import { FIX_MEMORY_IN_SECONDS, SMOOTHING_WINDOW_IN_SECONDS, type PassedNode } from './linestring_traverser';
import { createNodePassingEstimator } from './node_passing';
import { createSegmentAnalyst, type SegmentAnalysis } from './segment_analyst';
import { createSmoother } from './smoother';
import { linestring, point, pointOnLine, type LineStringFeature, type PointFeature } from './turf';
import { calculateDistanceInMeters } from './util';

/** Tieverkko numerotaulukoina (sama muoto kuin sovelluksen tiivis verkko). */
export interface WayNetwork {
  nodeCount: number;
  wayCount: number;
  lon: Float64Array;
  lat: Float64Array;
  /** Tien i solmut ovat wayNodes[wayOffsets[i] .. wayOffsets[i + 1]). */
  wayOffsets: Int32Array;
  wayNodes: Int32Array;
  /** Merkkijonot sellaisinaan tai OSM-numerot, joiden tunniste on `w${numero}`. */
  wayIds: string[] | Float64Array;
}

/** Kuljettu tieosuus createSegmentAnalystin tuloksen muodossa ja tieosuuden tunnisteet. */
export interface WaySegment {
  start: PassedNode;
  end: PassedNode;
  /** Tieosuuden pituus jaettuna ohitusaikojen erotuksella, m/s. */
  averageSpeed: number;
  /** Tieosuuden pituus solmujen väleistä calculateDistanceInMetersillä. */
  lengthInMeters: number;
  wayId: string;
  /** Tie ja päätesolmujen paikat tien solmulistassa, esim. "w123:4-9". */
  segment: string;
}

interface Edges {
  edgeWay: Int32Array;
  edgeStart: Int32Array;
  edgeEnd: Int32Array;
  /** Solmusta lähtevät suunnatut tieosuudet (tieosuus * 2 + suunta): outList[outOffsets[n] .. outOffsets[n + 1]). */
  outOffsets: Int32Array;
  outList: Int32Array;
  /** Risteyssolmut ruuduittain. */
  grid: Map<string, number[]>;
  cellLat: number;
  cellLon: number;
}

const edgeCache = new WeakMap<WayNetwork, Edges>();

function buildEdges(net: WayNetwork): Edges {
  const cached = edgeCache.get(net);
  if (cached) return cached;
  const { wayOffsets, wayNodes } = net;
  const uses = new Int32Array(net.nodeCount);
  for (let k = 0; k < wayNodes.length; k++) uses[wayNodes[k]]++;
  const starts: number[] = [];
  const ends: number[] = [];
  const ways: number[] = [];
  for (let w = 0; w < net.wayCount; w++) {
    const a = wayOffsets[w];
    const b = wayOffsets[w + 1];
    let start = a;
    for (let k = a + 1; k < b; k++) {
      if (!(k === b - 1 || uses[wayNodes[k]] > 1)) continue;
      ways.push(w);
      starts.push(start);
      ends.push(k);
      start = k;
    }
  }
  const count = ways.length;
  const outOffsets = new Int32Array(net.nodeCount + 1);
  for (let i = 0; i < count; i++) {
    outOffsets[wayNodes[starts[i]] + 1]++;
    outOffsets[wayNodes[ends[i]] + 1]++;
  }
  for (let n = 0; n < net.nodeCount; n++) outOffsets[n + 1] += outOffsets[n];
  const fill = outOffsets.slice(0, net.nodeCount);
  const outList = new Int32Array(2 * count);
  for (let i = 0; i < count; i++) {
    outList[fill[wayNodes[starts[i]]]++] = i * 2;
    outList[fill[wayNodes[ends[i]]]++] = i * 2 + 1;
  }
  // Ruutu on vähintään itinerary watcherin säteen kokoinen, joten säteen sisällä
  // olevat risteykset löytyvät viereisistä ruuduista.
  const metersPerDegree = calculateDistanceInMeters(point([0, 0]), point([0, 1]));
  let maxAbsLat = 0;
  for (let n = 0; n < net.nodeCount; n++) maxAbsLat = Math.max(maxAbsLat, Math.abs(net.lat[n]));
  const cellLat = DEFAULT_OFF_ITINERARY_DISTANCE_IN_METERS / metersPerDegree;
  const cellLon = cellLat / Math.cos((Math.min(maxAbsLat, 89) * Math.PI) / 180);
  const grid = new Map<string, number[]>();
  for (let n = 0; n < net.nodeCount; n++) {
    if (uses[n] < 2) continue;
    const key = `${Math.floor(net.lon[n] / cellLon)},${Math.floor(net.lat[n] / cellLat)}`;
    const list = grid.get(key);
    if (list) list.push(n);
    else grid.set(key, [n]);
  }
  const edges = {
    edgeWay: Int32Array.from(ways),
    edgeStart: Int32Array.from(starts),
    edgeEnd: Int32Array.from(ends),
    outOffsets,
    outList,
    grid,
    cellLat,
    cellLon,
  };
  edgeCache.set(net, edges);
  return edges;
}

interface Candidate {
  oriented: number;
  line: LineStringFeature;
  nodeCount: number;
  analyseSegments: (fix: KulkuFix) => SegmentAnalysis[];
  isOnItinerary: (fix: PointFeature<unknown>) => boolean;
  segments: SegmentAnalysis[];
  offsets: { timestamp: Date; distance: number }[];
}

interface StartWatch {
  node: PointFeature;
  firstTimestamp: Date;
  smooth: (distance: number, timestamp: Date) => ReturnType<ReturnType<typeof createSmoother>>;
  estimatePassingTime: ReturnType<typeof createNodePassingEstimator>;
}

export const createWayTraverser = (network: WayNetwork) => {
  const net = network;
  const E = buildEdges(net);
  const nodePoint = (n: number) => point([net.lon[n], net.lat[n]]);
  const wayIdOf = (w: number) => (Array.isArray(net.wayIds) ? net.wayIds[w] : `w${net.wayIds[w]}`);

  const orientedNodes = (o: number): number[] => {
    const e = o >> 1;
    const out: number[] = [];
    for (let k = E.edgeStart[e]; k <= E.edgeEnd[e]; k++) out.push(net.wayNodes[k]);
    return o & 1 ? out.reverse() : out;
  };

  let fixes: KulkuFix[] = [];
  let watches = new Map<number, StartWatch>();
  let candidates: Candidate[] = [];
  /** Risteyksen ohitusaika, jolloin ehdokkaat luotiin; null aloitustilassa. */
  let junctionTimestamp: Date | null = null;

  const memoryStart = (timestamp: Date) => new Date(timestamp.getTime() - 1e3 * FIX_MEMORY_IN_SECONDS);

  const startSearch = () => {
    junctionTimestamp = null;
    watches = new Map();
    candidates = [];
  };

  const createCandidate = (o: number): Candidate => {
    const nodes = orientedNodes(o);
    const line = linestring(nodes.map((n) => [net.lon[n], net.lat[n]]));
    return {
      oriented: o,
      line,
      nodeCount: nodes.length,
      analyseSegments: createSegmentAnalyst(line),
      isOnItinerary: createItineraryWatcher(line),
      segments: [],
      offsets: [],
    };
  };

  const meanOffset = (c: Candidate) => {
    const start = c.segments[0].start.timestamp;
    const end = c.segments[c.segments.length - 1].end.timestamp;
    const within = c.offsets.filter((o) => o.timestamp >= start && o.timestamp <= end);
    return within.reduce((s, o) => s + o.distance, 0) / within.length;
  };

  const toWaySegment = (c: Candidate): WaySegment => {
    const e = c.oriented >> 1;
    const w = E.edgeWay[e];
    const coords = c.line.geometry.coordinates;
    let lengthInMeters = 0;
    for (let i = 1; i < coords.length; i++) lengthInMeters += calculateDistanceInMeters(point(coords[i - 1]), point(coords[i]));
    const start = c.segments[0].start;
    const end = c.segments[c.segments.length - 1].end;
    const seconds = 1e-3 * (end.timestamp.getTime() - start.timestamp.getTime());
    return {
      start,
      end,
      averageSpeed: lengthInMeters / seconds,
      lengthInMeters,
      wayId: wayIdOf(w),
      segment: `${wayIdOf(w)}:${E.edgeStart[e] - net.wayOffsets[w]}-${E.edgeEnd[e] - net.wayOffsets[w]}`,
    };
  };

  /** Syöttää pisteen ehdokkaille. Palauttaa valitun valmistuneen ehdokkaan tai null. */
  const feedCandidates = (fix: KulkuFix): Candidate | null => {
    const completed: Candidate[] = [];
    candidates = candidates.filter((c) => {
      if (!c.isOnItinerary(fix)) return false;
      c.offsets.push({ timestamp: fix.properties.timestamp, distance: calculateDistanceInMeters(fix, pointOnLine(c.line, fix)) });
      c.segments.push(...c.analyseSegments(fix));
      if (c.segments.length === c.nodeCount - 1) completed.push(c);
      return true;
    });
    if (completed.length === 0) return null;
    return completed.reduce((best, c) => (meanOffset(c) < meanOffset(best) ? c : best));
  };

  /** Risteys ohitettiin: luo ehdokkaat ja syöttää niille muistin pisteet. */
  const enterJunction = (node: number, timestamp: Date, incomingEdge: number, out: WaySegment[]) => {
    junctionTimestamp = timestamp;
    watches = new Map();
    candidates = [];
    for (let k = E.outOffsets[node]; k < E.outOffsets[node + 1]; k++) {
      const o = E.outList[k];
      if (o >> 1 === incomingEdge) continue;
      candidates.push(createCandidate(o));
    }
    const from = memoryStart(timestamp);
    fixes = fixes.filter((f) => f.properties.timestamp >= from);
    for (const f of fixes) {
      if (candidates.length === 0) break;
      const winner = feedCandidates(f);
      if (winner) {
        complete(winner, out);
        return;
      }
    }
    if (candidates.length === 0) startSearch();
  };

  const complete = (winner: Candidate, out: WaySegment[]) => {
    const result = toWaySegment(winner);
    out.push(result);
    const nodes = orientedNodes(winner.oriented);
    enterJunction(nodes[nodes.length - 1], result.end.timestamp, winner.oriented >> 1, out);
  };

  const search = (fix: KulkuFix, out: WaySegment[]) => {
    const timestamp = fix.properties.timestamp;
    const [lon, lat] = fix.geometry.coordinates;
    const cx = Math.floor(lon / E.cellLon);
    const cy = Math.floor(lat / E.cellLat);
    for (let dx = -1; dx <= 1; dx++) {
      for (let dy = -1; dy <= 1; dy++) {
        for (const n of E.grid.get(`${cx + dx},${cy + dy}`) ?? []) {
          if (watches.has(n)) continue;
          const node = nodePoint(n);
          if (calculateDistanceInMeters(node, fix) > DEFAULT_OFF_ITINERARY_DISTANCE_IN_METERS) continue;
          watches.set(n, {
            node,
            firstTimestamp: timestamp,
            smooth: createSmoother(SMOOTHING_WINDOW_IN_SECONDS),
            estimatePassingTime: createNodePassingEstimator(),
          });
        }
      }
    }
    let first: { node: number; timestamp: Date } | null = null;
    for (const [n, w] of watches) {
      const passingTime = w.estimatePassingTime(w.smooth(calculateDistanceInMeters(w.node, fix), timestamp));
      if (!passingTime) continue;
      // Risteyksestä vain lähdettiin, sitä ei lähestytty.
      if (passingTime.getTime() <= w.firstTimestamp.getTime()) {
        watches.delete(n);
        continue;
      }
      if (!first || passingTime < first.timestamp) first = { node: n, timestamp: passingTime };
    }
    if (first) {
      enterJunction(first.node, first.timestamp, -1, out);
      return;
    }
    // Uuden risteyksen ohitus on aikaisintaan sen ensimmäisen pisteen aikaan,
    // joten pisteitä tarvitaan muistin verran ennen vanhinta seurattua risteystä.
    let oldest = timestamp;
    for (const w of watches.values()) if (w.firstTimestamp < oldest) oldest = w.firstTimestamp;
    const from = memoryStart(oldest);
    fixes = fixes.filter((f) => f.properties.timestamp >= from);
  };

  /** Ottaa yhden pisteen ja palauttaa sillä valmistuneet tieosuudet. */
  const traverseWays = (fix: KulkuFix): WaySegment[] => {
    const out: WaySegment[] = [];
    fixes.push(fix);
    if (junctionTimestamp === null) {
      search(fix, out);
    } else {
      const winner = feedCandidates(fix);
      if (winner) complete(winner, out);
      else if (candidates.length === 0) startSearch();
      else {
        const from = memoryStart(junctionTimestamp);
        fixes = fixes.filter((f) => f.properties.timestamp >= from);
      }
    }
    return out;
  };

  return traverseWays;
};
