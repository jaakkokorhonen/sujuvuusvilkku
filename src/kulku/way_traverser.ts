// Tienpätkien seuranta kulku.js:n osista. Lisäys TypeScript-siirtoon, ei osa
// alkuperäistä kulku.js:ää. Malli on kayttotapaukset.md:n kohdassa "Osuuksien
// muodostus tieosuuksista", kohdat 1–7, ja tietomalli tiedostossa
// tietomalli.md, "Segment".
//
// Tienpätkä on tieverkon segmentti risteyssolmusta seuraavaan risteyssolmuun
// tai tien päähän. Risteys on solmu, jota käyttää useampi tie.
//
// 1. Ensimmäisen pisteen kohdalla otetaan sitä lähin risteys.
// 2. Kustakin risteyksen jälkeisestä pisteestä katsotaan, mikä risteyksestä
//    lähtevä segmentti on sitä lähinnä. Seurattavana on segmentti, jota
//    lähimpänä on eniten pisteitä.
// 3. Vain seurattavan segmentin loppusolmulle on kulku.js:n tasoitin ja
//    ohitusarvio. Kun seurattava vaihtuu, uuden loppusolmun tasoittimelle
//    syötetään muistin pisteet risteyksen ohitusajan jälkeen. Muisti on pisteet
//    FIX_MEMORY_IN_SECONDS ajalta ennen risteyksen ohitusaikaa ja kaikki sen
//    jälkeiset.
// 4.–5. Kun pää on ylitetty, odotetaan vielä kolme pistettä, annetaan
//    kulku.js:n segment analystille reitiksi segmentin alku- ja loppusolmu ja
//    syötetään sille muistin pisteet. Kuljettu segmentti nopeuksineen
//    palautetaan. Sen loppusolmu on seuraava risteys.
// 6. Viimeistä risteystä seuraava segmentti ei valmistu.
import type { KulkuFix } from './fix';
import { FIX_MEMORY_IN_SECONDS, SMOOTHING_WINDOW_IN_SECONDS } from './linestring_traverser';
import { createItineraryWatcher, DEFAULT_OFF_ITINERARY_DISTANCE_IN_METERS } from './itinerary_watcher';
import { createNodePassingEstimator } from './node_passing';
import { createSegmentAnalyst } from './segment_analyst';
import { createSmoother, type Smoothed } from './smoother';
import { linestring, point, pointOnLine, type LineStringFeature } from './turf';
import { calculateDistanceInMeters } from './util';
import { allowsMode, nodeIdOf, segmentPoints, type CompactNetwork } from '../network';
import type { Mode } from '../types';

/** Pisteitä, jotka odotetaan pään ylityksen jälkeen ennen tallennusta. Kohta 5. */
const FIXES_AFTER_END = 3;

/** Hakupisteet ennen ehdokkaan valintaa hylkäyksen jälkeen. Oletus ilman lähdettä: sama kuin kohdan 5 odotus. */
const SEARCH_FIXES = FIXES_AFTER_END;

/**
 * Jatkojen pituus pään jälkeen: kulku.js:n ohitusarvion FAR_ENOUGH_IN_METERS
 * 100 m ja itinerary watcherin säde 50 m. Johdettu kulku.js:n arvoista.
 */
const CONTINUATION_IN_METERS = 150;
/** Haarautumisen yläraja. Oletus ilman lähdettä. */
const MAX_CONTINUATION_SEGMENTS = 6;

/**
 * Kuljettu segmentti kulku.js:n segment analystin muodossa. node on
 * tieverkkotiedoston solmu. AVOIN: tyypin nimi ei tule lähteestä. Se on
 * nimetty kuten KulkuFix, koska sovelluksen rivityyppi on Segment.
 */
export interface KulkuSegment {
  start: { node: string; timestamp: Date };
  end: { node: string; timestamp: Date };
  /** Segment analystin keskinopeus, m/s. */
  averageSpeed: number;
}

interface Followed {
  o: number;
  smooth: (distance: number, timestamp: Date) => Smoothed[];
  estimatePassingTime: (smoothed: Smoothed[]) => Date | null;
  /** Kulku.js:n itinerary watcher seurattavan segmentin muodolle. */
  isOnItinerary: (fix: KulkuFix) => boolean;
  /**
   * Piste on käynyt loppusolmun watcherin säteellä. Sen jälkeen watcher ei
   * hylkää, vaan pään ylityksen ratkaisee kulku.js:n ohitusarvio, jonka
   * tasoitin viivästää tunnistusta SMOOTHING_WINDOW_IN_SECONDS / 2.
   */
  reachedEnd: boolean;
  /** Piste on ollut loppusolmun säteen ulkopuolella, eli loppusolmua on lähestytty. */
  outsideEnd: boolean;
  /**
   * Risteyksen ohituksen jälkeinen piste on ollut loppusolmun säteellä. Ilman
   * sitä ohitusarvion minimi on vain ensimmäinen syötetty piste, eikä kulku.js
   * ole nähnyt ohitusta. Säde on node_passing.ts:n CLOSE_ENOUGH_IN_METERS, sama
   * 50 m kuin itinerary watcherissa.
   */
  nearEnd: boolean;
}

export const createWayTraverser = (net: CompactNetwork, mode: Mode) => {
  const { segmentStart, segmentEnd } = net;
  // Risteys on segmenttien päätesolmu, johon päättyy useampi kuin yksi
  // segmentin pää. Tien pää, jota mikään muu tie ei käytä, on yhden segmentin pää.
  // Suljetun tien, jota mikään muu tie ei käytä, alku- ja loppusolmu on
  // saman segmentin molemmat päät, joten se lasketaan tässä risteykseksi.
  // Umpikuja palauttaa näin saman segmentin. Käyttäjän päätös 5.12.2026: ei ongelma.
  const ends = new Int32Array(net.nodeCount);
  for (let s = 0; s < net.segmentCount; s++) {
    ends[segmentStart[s]]++;
    ends[segmentEnd[s]]++;
  }
  const isJunction = (n: number) => ends[n] > 1;

  // Segmentit ovat suunnattuja, joten risteyksestä lähtevät vain ne
  // segmentit, joiden alkusolmu se on, ja niitä kuljetaan vain eteenpäin.
  // Ehdokkaina ovat vain segmentit, joiden tags sallii kuljetun
  // liikkumismuodon. o on segmentin indeksi.
  const outgoing = new Map<number, number[]>();
  for (let s = 0; s < net.segmentCount; s++) {
    if (!allowsMode(net, s, mode)) continue;
    const list = outgoing.get(segmentStart[s]) ?? [];
    list.push(s);
    outgoing.set(segmentStart[s], list);
  }

  /** Segmentin koordinaatit kulkusuuntaan. */
  const orientedCoordinates = (o: number): [number, number][] => segmentPoints(net, o);
  const startNodeOf = (o: number) => segmentStart[o];
  const endNodeOf = (o: number) => segmentEnd[o];
  const lines = new Map<number, LineStringFeature>();
  /** Segmentin muoto kaikkien koordinaattien kautta lähimmän segmentin valintaan. */
  const lineOf = (o: number) => {
    let line = lines.get(o);
    if (!line) {
      line = linestring(orientedCoordinates(o));
      lines.set(o, line);
    }
    return line;
  };
  /**
   * Kulku.js:n itinerary watcher valvoo koko reittiä. Reitin tilalla on
   * seurattava segmentti ja sen pään jälkeiset segmentit: kullekin jatkolle on
   * oma watcher, ja reitti kelpaa niin kauan kuin yksikin jatko kelpaa.
   * Johdettu koordinaattorin päätöksellä 5.12.2026 kulku.js:n reitistä ja
   * kayttotapaukset.md:stä, ei käyttäjän päätös. Ilman jatkoa reitti on pelkkä
   * segmentti. Jatkoja kuljetaan, kunnes ne ulottuvat CONTINUATION_IN_METERS pään
   * yli. Ilman jatkoja ohitusarvio ei ehdi tunnistaa päätä, koska se
   * vaatii yli 100 m solmun jälkeen ja watcher hylkää jo 50 m:ssä.
   */
  const watchItinerary = (o: number) => {
    const own = orientedCoordinates(o);
    const paths: [number, number][][] = [];
    const extend = (coords: [number, number][], node: number, beyond: number, depth: number) => {
      const nexts = beyond >= CONTINUATION_IN_METERS || depth >= MAX_CONTINUATION_SEGMENTS ? [] : outgoing.get(node) ?? [];
      if (!nexts.length) {
        paths.push(coords);
        return;
      }
      for (const n of nexts) {
        const next = orientedCoordinates(n);
        let length = 0;
        for (let i = 1; i < next.length; i++) length += calculateDistanceInMeters(point(next[i - 1]), point(next[i]));
        extend([...coords, ...next.slice(1)], endNodeOf(n), beyond + length, depth + 1);
      }
    };
    extend(own, endNodeOf(o), 0, 0);
    const watchers = paths.map((c) => createItineraryWatcher(linestring(c)));
    return (fix: KulkuFix) => watchers.map((w) => w(fix)).some(Boolean);
  };
  const nodePoint = (n: number) => point([net.lon[n], net.lat[n]]);

  /** Kohta 1: ensimmäistä pistettä lähin risteys. */
  const nearestJunction = (fix: KulkuFix): number => {
    let best = -1;
    let bestDistance = Infinity;
    for (let n = 0; n < net.nodeCount; n++) {
      if (!isJunction(n) || !outgoing.has(n)) continue;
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
  /**
   * Kulku.js:n itinerary watcher sanoi, ettei seurattava segmentti kelpaa.
   * Käyttäjän päätös 5.12.2026: "joo jos kulku js ei kerro että se kelpasi,
   * sitten se ei kelvannut".
   */
  let offItinerary = false;
  /** Edellisen palautetun segmentin loppuohitus, ms. Nollataan hylkäyksessä. */
  let lastEnd: number | null = null;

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
    if (distance > DEFAULT_OFF_ITINERARY_DISTANCE_IN_METERS) f.outsideEnd = true;
    else {
      f.nearEnd = true;
      if (f.outsideEnd) f.reachedEnd = true;
    }
    const passed = f.estimatePassingTime(f.smooth(distance, fix.properties.timestamp));
    // Käyttäjän päätös 5.12.2026: "joo jos kulku js ei kerro että se kelpasi,
    // sitten se ei kelvannut".
    return f.nearEnd ? passed : null;
  };

  /** Kohta 2–3: seurattava on segmentti, jota lähimpänä on eniten pisteitä. */
  const chooseFollowed = () => {
    let best: number | null = followed?.o ?? null;
    let bestCount = best === null ? 0 : (counts.get(best) ?? 0);
    // Tasatilanteessa seurattava pysyy, ja ilman seurattavaa valitaan ensimmäinen.
    // Käyttäjän päätös 5.12.2026: "ei ole realistinen tilanne että olisi
    // tilastollisesti merkittävä", joten nykyinen toiminta pidetään.
    for (const [o, c] of counts) {
      if (c > bestCount) {
        best = o;
        bestCount = c;
      }
    }
    if (best === null || best === followed?.o) return;
    // Sama tasoitin ja ohitusarvio kuin linestring_traverser käyttää solmuittain.
    const f: Followed = {
      o: best,
      smooth: createSmoother(SMOOTHING_WINDOW_IN_SECONDS),
      estimatePassingTime: createNodePassingEstimator(),
      isOnItinerary: watchItinerary(best),
      reachedEnd: false,
      outsideEnd: false,
      nearEnd: false,
    };
    followed = f;
    endPassed = null;
    offItinerary = false;
    // Vain risteyksen ohituksen jälkeiset pisteet. Ohitusta edeltävillä
    // pisteillä ohitusarvio löysi saman ohituksen uudelleen, ja syntyi
    // edestakainen silmukka 0 sekunnin segmenttejä (havaittu puhelimen datalla).
    for (const fix of memory) {
      if (!isAfterJunction(fix)) continue;
      const passed = feed(f, fix);
      if (passed && !endPassed) endPassed = passed;
    }
  };

  /** Kohta 4–5: segment analyst segmentin alku- ja loppusolmulle muistin pisteillä. */
  const analyse = (o: number): KulkuSegment[] => {
    const start = startNodeOf(o);
    const end = endNodeOf(o);
    const analyseSegments = createSegmentAnalyst(linestring([[net.lon[start], net.lat[start]], [net.lon[end], net.lat[end]]]));
    // AVOIN: jos segment analyst ei tunnista molempia solmuja muistin
    // pisteillä, segmentistä ei palauteta mitään.
    for (const fix of memory) {
      const [s] = analyseSegments(fix);
      if (s) {
        // Kulku.js kertoo kuljetun segmentin ohitusajoilla. Jos alkuohitus on
        // ennen edellisen kuljetun segmentin loppuohitusta tai loppu ei ole
        // alun jälkeen, analyst löysi vanhan ohituksen uudelleen, eikä tämä
        // kulku kelvannut. Käyttäjän päätös 5.12.2026: "joo jos kulku js ei
        // kerro että se kelpasi, sitten se ei kelvannut".
        const startMs = s.start.timestamp.getTime();
        const endMs = s.end.timestamp.getTime();
        if ((lastEnd !== null && startMs < lastEnd) || endMs <= startMs) return [];
        lastEnd = endMs;
        return [{
          start: { node: nodeIdOf(net, start), timestamp: s.start.timestamp },
          end: { node: nodeIdOf(net, end), timestamp: s.end.timestamp },
          averageSpeed: s.averageSpeed as number,
        }];
      }
    }
    return [];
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

  /**
   * Seurattava segmentti ei kelvannut, joten siitä ei palauteta mitään ja
   * aloitetaan alusta kohdasta 1 tällä pisteellä.
   */
  /**
   * Haku hylkäyksen jälkeen. Ehdotus, ei käyttäjän päätös: ehdokkaina ovat
   * sallitut segmentit, joiden viiva on kulku.js:n itinerary watcherin säteellä
   * ensimmäisestä pisteestä. Jokaisella on oma watcher, ja ehdokas putoaa, kun
   * watcher sanoo, ettei se kelpaa. Kun SEARCH_FIXES pistettä on kulunut,
   * valitaan jäljellä olevista se, jonka loppusolmua kohti on edetty eniten,
   * ja aloitetaan sen alkusolmusta kuten kohdassa 1.
   */
  let search: { o: number; isOnItinerary: (fix: KulkuFix) => boolean; startDistance: number }[] | null = null;
  let searchFixes = 0;
  const endDistance = (o: number, fix: KulkuFix) => calculateDistanceInMeters(nodePoint(endNodeOf(o)), fix);

  const restart = (fix: KulkuFix) => {
    junction = -1;
    lastEnd = null;
    followed = null;
    endPassed = null;
    offItinerary = false;
    memory = [fix];
    searchFixes = 1;
    search = [];
    for (const list of outgoing.values()) {
      for (const o of list) {
        if (calculateDistanceInMeters(fix, pointOnLine(lineOf(o), fix)) > DEFAULT_OFF_ITINERARY_DISTANCE_IN_METERS) continue;
        const isOnItinerary = createItineraryWatcher(lineOf(o));
        isOnItinerary(fix);
        search.push({ o, isOnItinerary, startDistance: endDistance(o, fix) });
      }
    }
  };

  const continueSearch = (fix: KulkuFix) => {
    search = search!.filter((c) => c.isOnItinerary(fix));
    searchFixes++;
    if (search.length === 0) {
      restart(fix);
      return;
    }
    if (searchFixes < SEARCH_FIXES) return;
    let best = search[0];
    let bestProgress = -Infinity;
    for (const c of search) {
      const progress = c.startDistance - endDistance(c.o, fix);
      if (progress > bestProgress) {
        bestProgress = progress;
        best = c;
      }
    }
    search = null;
    startAtJunction(startNodeOf(best.o), null);
  };

  /** Ottaa yhden pisteen ja palauttaa sillä valmistuneen kuljetun segmentin. */
  const traverseWays = (fix: KulkuFix): KulkuSegment[] => {
    memory.push(fix);
    if (search) {
      continueSearch(fix);
      return [];
    }
    if (offItinerary) {
      restart(fix);
      return [];
    }
    if (junction < 0) {
      const n = nearestJunction(fix);
      if (n < 0) return [];
      startAtJunction(n, null);
      return [];
    }
    if (followed && !endPassed && !followed.reachedEnd && !followed.isOnItinerary(fix)) {
      restart(fix);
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

