// Tienpätkien seuranta kulku.js:n osista. Lisäys TypeScript-siirtoon, ei osa
// alkuperäistä kulku.js:ää. Malli on kayttotapaukset.md:n kohdassa "Osuuksien
// muodostus tieosuuksista", kohdat 1–7.
//
// Risteys on solmu, jota käyttää useampi tie. Tienpätkä on tien osa
// risteyksestä seuraavaan risteykseen.
//
// 1. Ensimmäisen pisteen kohdalla otetaan sitä lähin risteys.
// 2. Kustakin risteyksen jälkeisestä pisteestä katsotaan, mikä risteyksestä
//    lähtevä tienpätkä on sitä lähinnä. Seurattavana on tienpätkä, jota
//    lähimpänä on eniten pisteitä.
// 3. Vain seurattavan tienpätkän päätesolmulle on kulku.js:n tasoitin ja
//    ohitusarvio. Kun seurattava vaihtuu, uuden päätesolmun tasoittimelle
//    syötetään muistissa olevat pisteet. Muisti on pisteet
//    FIX_MEMORY_IN_SECONDS ajalta ennen risteyksen ohitusaikaa ja kaikki sen
//    jälkeiset.
// 4.–5. Kun pää on ylitetty, odotetaan vielä kolme pistettä, annetaan
//    tienpätkä kulku.js:n segment analystille reitiksi ja syötetään sille
//    muistin pisteet. Sen solmuvälit nopeuksineen palautetaan. Tienpätkän
//    päätepiste on seuraava risteys.
// 6. Viimeistä risteystä seuraava tienpätkä ei valmistu.
import type { KulkuFix } from './fix';
import { FIX_MEMORY_IN_SECONDS, SMOOTHING_WINDOW_IN_SECONDS } from './linestring_traverser';
import { createNodePassingEstimator } from './node_passing';
import { createSegmentAnalyst } from './segment_analyst';
import { createSmoother, type Smoothed } from './smoother';
import { linestring, point, pointOnLine, type LineStringFeature } from './turf';
import { calculateDistanceInMeters } from './util';

/** Pisteitä, jotka odotetaan pään ylityksen jälkeen ennen tallennusta. Kohta 5. */
const FIXES_AFTER_END = 3;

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
  /** Tieverkkotiedoston solmutunnisteet indeksin mukaan. */
  nodeIds: string[] | Float64Array;
}

export interface PassedWayNode {
  /** Tieverkkotiedoston solmu. */
  node: string;
  timestamp: Date;
}

/** Yksi segment analystin solmuväli tienpätkällä. */
export interface WaySegment {
  /** Tieverkkotiedoston tie. */
  way: string;
  start: PassedWayNode;
  end: PassedWayNode;
  /** Segment analystin keskinopeus, m/s. */
  averageSpeed: number;
}

interface Followed {
  o: number;
  smooth: (distance: number, timestamp: Date) => Smoothed[];
  estimatePassingTime: (smoothed: Smoothed[]) => Date | null;
}

export const createWayTraverser = (net: WayNetwork) => {
  const { wayOffsets, wayNodes } = net;
  const uses = new Int32Array(net.nodeCount);
  for (let k = 0; k < wayNodes.length; k++) uses[wayNodes[k]]++;
  const isJunction = (n: number) => uses[n] > 1;

  // Tienpätkät. Tienpätkä o = 2e kulkee tien suuntaan ja 2e + 1 vastaan.
  // AVOIN: speksi määrittelee tienpätkän risteyksestä risteykseen. Tien päätä,
  // joka ei ole risteys, ei nimetä. Tässä tienpätkä päättyy myös tien päähän,
  // ja sen päätesolmusta lähtee seuraavaksi vain sama tienpätkä takaisin.
  const edgeWay: number[] = [];
  const edgeStart: number[] = [];
  const edgeEnd: number[] = [];
  const outgoing = new Map<number, number[]>();
  const addOutgoing = (n: number, o: number) => {
    const list = outgoing.get(n) ?? [];
    list.push(o);
    outgoing.set(n, list);
  };
  for (let w = 0; w < net.wayCount; w++) {
    let start = wayOffsets[w];
    for (let k = start + 1; k < wayOffsets[w + 1]; k++) {
      if (!(k === wayOffsets[w + 1] - 1 || isJunction(wayNodes[k]))) continue;
      const e = edgeWay.length;
      edgeWay.push(w);
      edgeStart.push(start);
      edgeEnd.push(k);
      addOutgoing(wayNodes[start], 2 * e);
      addOutgoing(wayNodes[k], 2 * e + 1);
      start = k;
    }
  }

  const wayIdOf = (w: number) => (Array.isArray(net.wayIds) ? net.wayIds[w] : `w${net.wayIds[w]}`);
  const nodeIdOf = (n: number) => String(net.nodeIds[n]);
  /** Tienpätkän solmut kulkusuuntaan. */
  const orientedNodes = (o: number): number[] => {
    const e = o >> 1;
    const nodes: number[] = [];
    for (let k = edgeStart[e]; k <= edgeEnd[e]; k++) nodes.push(wayNodes[k]);
    return o & 1 ? nodes.reverse() : nodes;
  };
  const lines = new Map<number, LineStringFeature>();
  const lineOf = (o: number) => {
    let line = lines.get(o);
    if (!line) {
      line = linestring(orientedNodes(o).map((n) => [net.lon[n], net.lat[n]]));
      lines.set(o, line);
    }
    return line;
  };
  const nodePoint = (n: number) => point([net.lon[n], net.lat[n]]);
  const endNodeOf = (o: number) => {
    const nodes = orientedNodes(o);
    return nodes[nodes.length - 1];
  };

  /** Kohta 1: ensimmäistä pistettä lähin risteys. */
  const nearestJunction = (fix: KulkuFix): number => {
    let best = -1;
    let bestDistance = Infinity;
    for (let n = 0; n < net.nodeCount; n++) {
      if (!isJunction(n)) continue;
      const d = calculateDistanceInMeters(fix, nodePoint(n));
      if (d < bestDistance) {
        bestDistance = d;
        best = n;
      }
    }
    return best;
  };

  let junction = -1;
  /**
   * Risteyksen ohitusaika. AVOIN: aloitusristeykselle ei ole ohitusaikaa, joten
   * kaikki pisteet ensimmäisestä alkaen ovat sen jälkeisiä ja muistissa.
   */
  let junctionTime: Date | null = null;
  let memory: KulkuFix[] = [];
  let counts = new Map<number, number>();
  let followed: Followed | null = null;
  let endPassed: Date | null = null;
  let fixesAfterEnd = 0;

  const nearestOutgoing = (fix: KulkuFix): number | null => {
    let best: number | null = null;
    let bestDistance = Infinity;
    for (const o of outgoing.get(junction) ?? []) {
      const d = calculateDistanceInMeters(fix, pointOnLine(lineOf(o), fix));
      if (d < bestDistance) {
        bestDistance = d;
        best = o;
      }
    }
    return best;
  };

  const isAfterJunction = (fix: KulkuFix) => !junctionTime || fix.properties.timestamp.getTime() > junctionTime.getTime();

  const count = (fix: KulkuFix) => {
    if (!isAfterJunction(fix)) return;
    const o = nearestOutgoing(fix);
    if (o !== null) counts.set(o, (counts.get(o) ?? 0) + 1);
  };

  /** Syöttää pisteen seurattavan päätesolmun tasoittimelle ja palauttaa ohitusajan, jos se tunnistettiin. */
  const feed = (f: Followed, fix: KulkuFix): Date | null => {
    const distance = calculateDistanceInMeters(nodePoint(endNodeOf(f.o)), fix);
    return f.estimatePassingTime(f.smooth(distance, fix.properties.timestamp));
  };

  /** Kohta 2–3: seurattava on tienpätkä, jota lähimpänä on eniten pisteitä. */
  const chooseFollowed = () => {
    let best: number | null = followed?.o ?? null;
    let bestCount = best === null ? 0 : (counts.get(best) ?? 0);
    // AVOIN: speksi ei kerro, mitä tehdään tasatilanteessa. Tässä seurattava
    // pysyy, ja ilman seurattavaa valitaan ensimmäinen.
    for (const [o, c] of counts) {
      if (c > bestCount) {
        best = o;
        bestCount = c;
      }
    }
    if (best === null || best === followed?.o) return;
    // Sama tasoitin ja ohitusarvio kuin linestring_traverser käyttää solmuittain.
    const f: Followed = { o: best, smooth: createSmoother(SMOOTHING_WINDOW_IN_SECONDS), estimatePassingTime: createNodePassingEstimator() };
    followed = f;
    endPassed = null;
    for (const fix of memory) {
      const passed = feed(f, fix);
      if (passed && !endPassed) endPassed = passed;
    }
  };

  /** Kohta 4–5: segment analyst tienpätkälle muistin pisteillä. */
  const analyse = (o: number): WaySegment[] => {
    const nodes = orientedNodes(o);
    const analyseSegments = createSegmentAnalyst(lineOf(o));
    const out: WaySegment[] = [];
    // Solmuvälit tulevat järjestyksessä reitin alusta, joten i:s väli päättyy solmuun i + 1.
    // AVOIN: jos segment analyst ei tunnista kaikkia solmuja muistin pisteillä,
    // palautetaan ne välit, jotka se antoi.
    for (const fix of memory) {
      for (const s of analyseSegments(fix)) {
        const i = out.length;
        out.push({
          way: wayIdOf(edgeWay[o >> 1]),
          start: { node: nodeIdOf(nodes[i]), timestamp: s.start.timestamp },
          end: { node: nodeIdOf(nodes[i + 1]), timestamp: s.end.timestamp },
          averageSpeed: s.averageSpeed as number,
        });
      }
    }
    return out;
  };

  const startAtJunction = (n: number, time: Date | null) => {
    junction = n;
    junctionTime = time;
    if (time) {
      const from = time.getTime() - FIX_MEMORY_IN_SECONDS * 1000;
      memory = memory.filter((f) => f.properties.timestamp.getTime() >= from);
    }
    counts = new Map();
    followed = null;
    endPassed = null;
    fixesAfterEnd = 0;
    for (const fix of memory) count(fix);
    chooseFollowed();
  };

  /** Ottaa yhden pisteen ja palauttaa sillä valmistuneen tienpätkän solmuvälit. */
  const traverseWays = (fix: KulkuFix): WaySegment[] => {
    memory.push(fix);
    if (junction < 0) {
      const n = nearestJunction(fix);
      if (n < 0) return [];
      startAtJunction(n, null);
      return [];
    }
    if (endPassed) {
      fixesAfterEnd++;
      if (fixesAfterEnd < FIXES_AFTER_END) return [];
      const o = followed!.o;
      const passedAt = endPassed;
      const out = analyse(o);
      startAtJunction(endNodeOf(o), passedAt);
      return out;
    }
    count(fix);
    const before = followed;
    chooseFollowed();
    if (followed && followed === before) {
      const passed = feed(followed, fix);
      if (passed) endPassed = passed;
    }
    return [];
  };

  return traverseWays;
};
