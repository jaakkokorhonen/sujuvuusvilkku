// Tieosuuksien tunnistus kulku.js:n osista. Lisäys TypeScript-siirtoon, ei osa
// alkuperäistä kulku.js:ää.
//
// Tieosuus on OSM-tien osa risteyksestä risteykseen tai tien päähän; risteys on
// solmu, jota käyttää useampi tie. Jokainen tieosuus kumpaankin suuntaan on
// kulku.js:lle reitti. Kun piste on itinerary watcherin oletussäteen (50 m)
// sisällä tieosuudesta, sille luodaan createSegmentAnalyst ja
// createItineraryWatcher. Tieosuus tallentuu, kun sen viimeisen solmun ohitus
// tunnistetaan, ja se poistetaan, kun siltä on poistuttu.
import type { KulkuFix } from './fix';
import { DEFAULT_OFF_ITINERARY_DISTANCE_IN_METERS, createItineraryWatcher } from './itinerary_watcher';
import { createSegmentAnalyst, type SegmentAnalysis } from './segment_analyst';
import { linestring, point, pointOnLine, type LineStringFeature, type PointFeature } from './turf';
import type { PassedNode } from './linestring_traverser';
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

interface Watch {
  line: LineStringFeature;
  nodeCount: number;
  analyseSegments: (fix: KulkuFix) => SegmentAnalysis[];
  isOnItinerary: (fix: PointFeature<unknown>) => boolean;
  segments: SegmentAnalysis[];
}

export const createWayTraverser = (net: WayNetwork) => {
  const { wayOffsets, wayNodes } = net;
  const uses = new Int32Array(net.nodeCount);
  for (let k = 0; k < wayNodes.length; k++) uses[wayNodes[k]]++;
  const edgeWay: number[] = [];
  const edgeStart: number[] = [];
  const edgeEnd: number[] = [];
  for (let w = 0; w < net.wayCount; w++) {
    let start = wayOffsets[w];
    for (let k = start + 1; k < wayOffsets[w + 1]; k++) {
      if (!(k === wayOffsets[w + 1] - 1 || uses[wayNodes[k]] > 1)) continue;
      edgeWay.push(w);
      edgeStart.push(start);
      edgeEnd.push(k);
      start = k;
    }
  }
  // Tieosuudet ruuduittain solmujensa mukaan; ruutu on säteen kokoinen.
  const metersPerDegree = calculateDistanceInMeters(point([0, 0]), point([0, 1]));
  let maxAbsLat = 0;
  for (let n = 0; n < net.nodeCount; n++) maxAbsLat = Math.max(maxAbsLat, Math.abs(net.lat[n]));
  const cellLat = DEFAULT_OFF_ITINERARY_DISTANCE_IN_METERS / metersPerDegree;
  const cellLon = cellLat / Math.cos((Math.min(maxAbsLat, 89) * Math.PI) / 180);
  const cell = (lon: number, lat: number) => `${Math.floor(lon / cellLon)},${Math.floor(lat / cellLat)}`;
  const grid = new Map<string, Set<number>>();
  for (let e = 0; e < edgeWay.length; e++) {
    for (let k = edgeStart[e]; k <= edgeEnd[e]; k++) {
      const key = cell(net.lon[wayNodes[k]], net.lat[wayNodes[k]]);
      const set = grid.get(key) ?? new Set<number>();
      set.add(e);
      grid.set(key, set);
    }
  }
  const wayIdOf = (w: number) => (Array.isArray(net.wayIds) ? net.wayIds[w] : `w${net.wayIds[w]}`);
  const orientedLine = (o: number) => {
    const e = o >> 1;
    const coords: [number, number][] = [];
    for (let k = edgeStart[e]; k <= edgeEnd[e]; k++) coords.push([net.lon[wayNodes[k]], net.lat[wayNodes[k]]]);
    return linestring(o & 1 ? coords.reverse() : coords);
  };

  const watches = new Map<number, Watch>();

  const toWaySegment = (o: number, c: Watch): WaySegment => {
    const e = o >> 1;
    const w = edgeWay[e];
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
      segment: `${wayIdOf(w)}:${edgeStart[e] - wayOffsets[w]}-${edgeEnd[e] - wayOffsets[w]}`,
    };
  };

  /** Ottaa yhden pisteen ja palauttaa sillä valmistuneet tieosuudet. */
  const traverseWays = (fix: KulkuFix): WaySegment[] => {
    const [lon, lat] = fix.geometry.coordinates;
    const cx = Math.floor(lon / cellLon);
    const cy = Math.floor(lat / cellLat);
    for (let dx = -1; dx <= 1; dx++) {
      for (let dy = -1; dy <= 1; dy++) {
        for (const e of grid.get(`${cx + dx},${cy + dy}`) ?? []) {
          for (const o of [e * 2, e * 2 + 1]) {
            if (watches.has(o)) continue;
            const line = orientedLine(o);
            if (calculateDistanceInMeters(fix, pointOnLine(line, fix)) > DEFAULT_OFF_ITINERARY_DISTANCE_IN_METERS) continue;
            watches.set(o, {
              line,
              nodeCount: line.geometry.coordinates.length,
              analyseSegments: createSegmentAnalyst(line),
              isOnItinerary: createItineraryWatcher(line),
              segments: [],
            });
          }
        }
      }
    }
    const out: WaySegment[] = [];
    for (const [o, c] of watches) {
      if (!c.isOnItinerary(fix)) {
        watches.delete(o);
        continue;
      }
      c.segments.push(...c.analyseSegments(fix));
      if (c.segments.length === c.nodeCount - 1) {
        out.push(toWaySegment(o, c));
        watches.delete(o);
      }
    }
    return out;
  };

  return traverseWays;
};
