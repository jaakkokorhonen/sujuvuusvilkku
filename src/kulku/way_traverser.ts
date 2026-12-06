// Tienpätkien seuranta kulku.js:n osista. Lisäys TypeScript-siirtoon, ei osa
// alkuperäistä kulku.js:ää. Malli on kayttotapaukset.md:n osiossa Osuuksien
// muodostus segmenteistä, kohdat 1–7, ja tietomalli tiedostossa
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
//    syötetään kaikki muistin pisteet. Muisti on pisteet puolen tasoitusikkunan
//    ajalta ennen risteyksen ohitusaikaa ja kaikki sen jälkeiset.
// 4.–5. Kun pään ohitus on havaittu ja sen jälkeen on tullut kolme uutta pistettä,
//    segmentti valmistuu. Alku on risteyksen ohitusaika, loppu pään ohitusaika,
//    ja keskinopeus lasketaan kulku.js:n calculateAverageSpeed-funktiolla.
//    Loppusolmusta tulee seuraava risteys.
// 6. Ensimmäinen segmentti ei tallennu, koska aloitusristeykselle ei ole ohitusaikaa,
//    eikä viimeistä risteystä seuraava segmentti valmistu.
import type { KulkuFix } from './fix';
import { createNodePassingEstimator } from './node_passing';
import { calculateAverageSpeed } from './average_speed';
import { createSmoother, type Smoothed } from './smoother';
import { linestring, point, pointOnLine, type LineStringFeature } from './turf';
import { calculateDistanceInMeters } from './util';
import { allowsMode, nodeIdOf, segmentPoints, type CompactNetwork } from '../network';
import type { Mode } from '../types';

/**
 * Kulku.js:n tasoittimen ja ohitusarvion ikkuna, s. Arvo on alkuperäisen kulku.js-repon
 * (github.com/okffi/kulku.js) tiedostosta src/linestring_traverser.js:29, haphut 2015.
 */
const SMOOTHING_WINDOW_IN_SECONDS = 50;

/** Pisteitä, jotka odotetaan pään ylityksen jälkeen ennen tallennusta. Kohta 5. */
const FIXES_AFTER_END = 3;

/**
 * Kuljettu segmentti: alku- ja loppusolmu ohitusaikoineen ja keskinopeus. node on
 * tieverkkotiedoston solmu. Tyypin nimi on valittu kuten KulkuFix, koska sovelluksen
 * rivityyppi on Segment.
 */
export interface KulkuSegment {
  start: { node: string; timestamp: Date };
  end: { node: string; timestamp: Date };
  /** Keskinopeus ohitusajoista, m/s, kulku.js:n calculateAverageSpeed. */
  averageSpeed: number;
}

interface Followed {
  o: number;
  smooth: (distance: number, timestamp: Date) => Smoothed[];
  estimatePassingTime: (smoothed: Smoothed[]) => Date | null;
}

/**
 * Tasoittimen ja ohitusarvion ikkuna kulkutavoittain, s. Kulku.js:n 50 s on tehty polkupyörälle,
 * ja auto on nopeampi. Käyttäjän päätökset 6.12.2026: "ni autolla kokeillaanpas 7 sekunnilla" ja
 * "Kaikki ja 7 s" (myös ohitusarvion interpolointi-ikkuna).
 */
const smoothingWindowInSeconds = (mode: Mode) => (mode === 'car' ? 7 : SMOOTHING_WINDOW_IN_SECONDS);

export const createWayTraverser = (net: CompactNetwork, mode: Mode) => {
  const smoothingWindow = smoothingWindowInSeconds(mode);
  /** Muisti on kulku.js:n tapaan puolet tasoittimen ikkunasta. */
  const fixMemoryInSeconds = smoothingWindow / 2;
  const { segmentStart, segmentEnd } = net;
  // Risteys on solmu, jota käyttää useampi tie (kayttotapaukset.md kohta 1, tietomalli.md osio Risteys).
  // Segmentit katkeavat vain risteyksissä ja tien päissä, joten tien pää on solmu, josta pääsee
  // vain yhteen naapurisolmuun, ja muut segmenttien päätesolmut ovat risteyksiä.
  const neighbours = new Map<number, Set<number>>();
  for (let s = 0; s < net.segmentCount; s++) {
    const a = segmentStart[s], b = segmentEnd[s];
    if (a === b) continue;
    (neighbours.get(a) ?? neighbours.set(a, new Set()).get(a)!).add(b);
    (neighbours.get(b) ?? neighbours.set(b, new Set()).get(b)!).add(a);
  }
  const isJunction = (n: number) => (neighbours.get(n)?.size ?? 0) > 1;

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
   * Risteyksen ohitusaika. Aloitusristeykselle ei ole ohitusaikaa, joten ensimmäinen
   * segmentti ei tallennu (katso analyse), ja kaikki pisteet ovat muistissa.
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
    // Kelpaa, kun kulku.js:n ohitusarvio kertoo ohituksen. Käyttäjän päätös 6.12.2026.
    return f.estimatePassingTime(f.smooth(distance, fix.properties.timestamp));
  };

  /** Kohta 2–3: seurattava on segmentti, jota lähimpänä on eniten pisteitä. */
  const chooseFollowed = () => {
    let best: number | null = followed?.o ?? null;
    let bestCount = best === null ? 0 : (counts.get(best) ?? 0);
    // Tasatilanteessa seurattava pysyy, ja ilman seurattavaa valitaan ensimmäinen.
    // Päätös 5.12.2026: tilastollisesti merkittävä tasatilanne ei ole realistinen,
    // joten nykyinen toiminta pidetään.
    for (const [o, c] of counts) {
      if (c > bestCount) {
        best = o;
        bestCount = c;
      }
    }
    if (best === null || best === followed?.o) return;
    // Kulku.js:n tasoitin ja ohitusarvio seurattavan loppusolmulle.
    const f: Followed = {
      o: best,
      smooth: createSmoother(smoothingWindow),
      estimatePassingTime: createNodePassingEstimator(smoothingWindow),
    };
    followed = f;
    endPassed = null;
    // Kohta 3: uuden päätesolmun tasoittimelle syötetään muistissa olevat pisteet.
    // Tunnettu seuraus: muistissa voi olla ohitus, joka tapahtui ennen risteysaikaa, esimerkiksi
    // juuri kuljetun segmentin vastasuunnan pää. Silloin seuranta vuorottelee kahden vastasuuntaisen
    // segmentin välillä. Korjauksesta ei ole päätöstä, katso kulku.md luku 6, Vuorottelu.
    for (const fix of memory) {
      const passed = feed(f, fix);
      if (passed && !endPassed) endPassed = passed;
    }
  };

  /**
   * Kohdat 4–5: kuljettu segmentti tunnistimen omista ohitusajoista. Alkuohitus on risteyksen
   * ohitusaika ja loppuohitus pään ohitusaika, ja keskinopeus lasketaan kulku.js:n
   * calculateAverageSpeed-funktiolla. Aloitusristeykselle ei ole ohitusaikaa, joten ensimmäinen
   * segmentti ei valmistu. Tarkoituksellinen: ensimmäinen segmentti kertoisi, mistä kulku alkoi.
   * Käyttäjä 6.12.2026: "se on ydinjuttu että ei tuoteta henkilötietoa".
   */
  // Jos passedAt on ennen junctionTime-aikaa (vuorottelu, katso chooseFollowed), keskinopeus on
  // negatiivinen, ja jakso hylkää sen alle 3 km/h:n sääntönä.
  const analyse = (o: number, passedAt: Date): KulkuSegment[] => {
    if (!junctionTime) return [];
    const start = startNodeOf(o);
    const end = endNodeOf(o);
    const averageSpeed = calculateAverageSpeed({ node: nodePoint(start), timestamp: junctionTime }, { node: nodePoint(end), timestamp: passedAt });
    return [{
      start: { node: nodeIdOf(net, start), timestamp: junctionTime },
      end: { node: nodeIdOf(net, end), timestamp: passedAt },
      averageSpeed,
    }];
  };

  const startAtJunction = (n: number, time: Date | null) => {
    junction = n;
    junctionTime = time;
    if (time) {
      const from = time.getTime() - fixMemoryInSeconds * 1000;
      memory = memory.filter((f) => f.properties.timestamp.getTime() >= from);
    }
    counts = new Map();
    followed = null;
    endPassed = null;
    fixesAfterEnd = 0;
    for (const fix of memory) count(fix);
    chooseFollowed();
  };

  /** Ottaa yhden pisteen ja palauttaa sillä valmistuneen kuljetun segmentin. */
  const traverseWays = (fix: KulkuFix): KulkuSegment[] => {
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
      const out = analyse(o, passedAt);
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

