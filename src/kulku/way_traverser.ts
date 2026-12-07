// Tienpätkien seuranta kulku.js:n osista. Lisäys TypeScript-siirtoon, ei osa
// alkuperäistä kulku.js:ää. Malli on kayttotapaukset.md:n osiossa Osuuksien
// muodostus segmenteistä, ja tietomalli tiedostossa tietomalli.md, "Segment".
// Speksi on kulku.md, luku 6.6.
//
// 1. Kun seurattavaa ei ole, jokaisella pisteellä haetaan 50 m hakuruudun segmentit, ja niiden
//    solmuille aloitetaan ohitustunnistus, jos sitä ei vielä ole. Jakson alku ja segmentin
//    vaihto ovat sama tilanne.
//    Poikkeus: kun segmentti päättyy, ehdokkaat ovat ensin sen loppusolmusta lähtevät segmentit,
//    ja äänestävät muistin pisteet loppuohituksen jälkeen. Hakuruutu haetaan, jos ääniä ei tule.
// 2. Kolmannesta pisteestä alkaen piste äänestää lähintä ruudun segmenttiä, jonka suunta vastaa
//    auton liikesuuntaa, enintään 45° siitä. Seurattava on segmentti, jolla on eniten ääniä.
// 3. Kun seurattavan loppusolmun ohitus on tunnistettu, segmentti päättyy heti kulku.js:n tapaan.
//    Jos seuraavankin loppuohitus löytyy jo muistista, sekin päättyy samassa pisteessä.
// 4. Segmentti tallennetaan, kun sen alku- ja loppusolmulla on ohitusaika. Jakson ensimmäinen
//    segmentti hylkääntyy samalla säännöllä, koska alkusolmun ohitusta ei ole tunnistettu.
//    Käyttäjä 6.12.2026: "se on ydinjuttu että ei tuoteta henkilötietoa".
// 5. Segmentin päättyessä tunnistus tyhjennetään, ja vain sen loppusolmu ohitusaikoineen jää,
//    jotta vanhaa ohitusta ei käytetä. Käyttäjä 6.12.2026: "mistä tietäisit että se on tuore?"
import type { KulkuFix } from './fix';
import { createNodePassingEstimator } from './node_passing';
import { calculateAverageSpeed } from './average_speed';
import type { Smoothed } from './node_passing';
import { linestring, point, pointOnLine, type LineStringFeature } from './turf';
import { calculateDistanceInMeters } from './util';
import { allowsMode, nodeIdOf, segmentPoints, type CompactNetwork } from '../network';
import type { Mode } from '../types';


/** Hakuruudun koko asteina, noin 50 m. Käyttäjä 6.12.2026: "hakuruudukko voi olla 50m". */
const CELL_LAT = 0.00045;
const CELL_LON = 0.0009;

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

/** Yhden solmun ohitustunnistus: kulku.js:n tasoitin ja ohitusarvio sekä tunnistettu ohitusaika. */
interface NodeWatch {
  smooth: (distance: number, timestamp: Date) => Smoothed[];
  estimatePassingTime: (smoothed: Smoothed[]) => Date | null;
  passedAt: Date | null;
}


/**
 * Etäisyydet syötetään ohitusarviolle tasoittamatta kaikilla kulkutavoilla. Tasoitin julkaisi arvon
 * puolen ikkunan viiveellä, ja lyhyillä segmenteillä valinta jäi auton jälkeen. 5.12. toistossa ilman
 * tasoitinta 152 autosegmenttiä ja 0 mahdotonta, tasoittimella 151 ja 0. Kulku.js ei perustele
 * tasoitinta, ja ohitusarvion minimiehto suojaa jo heilunnalta. Käyttäjä 6.12.2026: "Poista tasoitin"
 * ja "poista tasoitin kaikilta liikkumismuodoilta. voidaan aina palauttaa jos huomataan tarve."
 * Tasoitin löytyy git-historiasta, jos tarve huomataan.
 */
const unsmoothed = (distance: number, timestamp: Date): Smoothed[] => [{ distance, timestamp }];

/**
 * Ohitusarvion interpolointi-ikkuna kulkutavoittain, s. Ikkunan keskellä on minimi, joten sekunnin
 * välein tulevilla pisteillä ikkunaan osuu sekuntimäärän verran pisteitä. Käyttäjä 6.12.2026:
 * "vaihdetaan interpolointimatkaksi 5 pistettä" autolle ja "pyöräily 7, juoksu 9, kävely 12".
 * Issue https://github.com/jaakkokorhonen/sujuvuusvilkku/issues/43.
 */
const INTERPOLATION_WINDOW_IN_SECONDS: Record<Mode, number> = { car: 5, bicycle: 7, running: 9, walk: 12 };

/** Suurin kulma auton liikesuunnan ja segmentin suunnan välillä, 45°. Mitattu 5.12. ajosta: seuratun segmentin kulman mediaani 4°, väli 30–60° harva. */
const MAX_ANGLE_COS = Math.cos(Math.PI / 4);

export const createWayTraverser = (net: CompactNetwork, mode: Mode) => {
  const interpolationWindow = INTERPOLATION_WINDOW_IN_SECONDS[mode];
  /**
   * Muisti on puolet ohitusarvion interpolointi-ikkunasta, koska ohitusarvio tarvitsee pisteitä puolen
   * ikkunan verran ennen minimiä: auto 2,5 s, pyöräily 3,5 s, juoksu 4,5 s ja kävely 6 s. Käyttäjä
   * 6.12.2026: "harmonisoi muisti-ikkuna näihin" eli interpolointi-ikkunoihin.
   */
  const fixMemoryInSeconds = interpolationWindow / 2;
  const { segmentStart, segmentEnd } = net;
  // Segmentit ovat suunnattuja: niitä kuljetaan vain alkusolmusta loppusolmuun. o on segmentin indeksi.
  const startNodeOf = (o: number) => segmentStart[o];
  const endNodeOf = (o: number) => segmentEnd[o];
  const nodePoint = (n: number) => point([net.lon[n], net.lat[n]]);
  const lines = new Map<number, LineStringFeature>();
  /** Segmentin muoto kulkusuuntaan kaikkien koordinaattien kautta lähimmän segmentin valintaan. */
  const lineOf = (o: number) => {
    let line = lines.get(o);
    if (!line) {
      line = linestring(segmentPoints(net, o));
      lines.set(o, line);
    }
    return line;
  };

  // Hakuruudukko: segmentti on jokaisessa ruudussa, johon sen koordinaatit osuvat.
  // Mukana vain segmentit, joiden tags sallii kuljetun liikkumismuodon.
  const cellKey = (x: number, y: number) => `${x}:${y}`;
  const cells = new Map<string, number[]>();
  for (let s = 0; s < net.segmentCount; s++) {
    if (!allowsMode(net, s, mode)) continue;
    const added = new Set<string>();
    for (const [lon, lat] of segmentPoints(net, s)) {
      const k = cellKey(Math.floor(lon / CELL_LON), Math.floor(lat / CELL_LAT));
      if (added.has(k)) continue;
      added.add(k);
      (cells.get(k) ?? cells.set(k, []).get(k)!).push(s);
    }
  }
  /** Pisteen ruudun ja kahdeksan naapuriruudun segmentit, jotta ruudun reunalla ei jää ehdokkaita pois. */
  const nearbySegments = (fix: KulkuFix): Set<number> => {
    const [lon, lat] = fix.geometry.coordinates;
    const cx = Math.floor(lon / CELL_LON), cy = Math.floor(lat / CELL_LAT);
    const out = new Set<number>();
    for (let dx = -1; dx <= 1; dx++)
      for (let dy = -1; dy <= 1; dy++)
        for (const s of cells.get(cellKey(cx + dx, cy + dy)) ?? []) out.add(s);
    return out;
  };

  // Poikkeus: kun segmentti päättyy, sen loppusolmusta lähtevät segmentit ovat ensimmäiset ehdokkaat.
  // Segmentit ovat suunnattuja, joten solmusta lähtevät ne, joiden alkusolmu se on.
  // Mukana vain segmentit, joiden tags sallii kuljetun liikkumismuodon.
  const outgoing = new Map<number, number[]>();
  for (let s = 0; s < net.segmentCount; s++) {
    if (!allowsMode(net, s, mode)) continue;
    (outgoing.get(segmentStart[s]) ?? outgoing.set(segmentStart[s], []).get(segmentStart[s])!).push(s);
  }

  /** Suuntavektori pisteestä a pisteeseen b; pituusaste kerrotaan leveyden kosinilla. */
  const heading = (a: number[], b: number[]): [number, number] => {
    const k = Math.cos((a[1] * Math.PI) / 180);
    return [(b[0] - a[0]) * k, b[1] - a[1]];
  };

  let memory: KulkuFix[] = [];
  /** Ruudun segmentit viimeisimmästä hausta. */
  let candidates = new Set<number>();
  /** Tunnistettavat solmut ja niiden ohitusajat. */
  let nodes = new Map<number, NodeWatch>();
  let counts = new Map<number, number>();
  let followed: number | null = null;

  /** Syöttää pisteen solmun tasoittimelle ja kirjaa ohitusajan, kun kulku.js:n ohitusarvio sen antaa. */
  const feed = (n: number, w: NodeWatch, fix: KulkuFix) => {
    if (w.passedAt) return;
    const distance = calculateDistanceInMeters(nodePoint(n), fix);
    w.passedAt = w.estimatePassingTime(w.smooth(distance, fix.properties.timestamp));
  };

  /** Aloittaa ohitustunnistuksen segmenttien solmuille, joilla sitä ei vielä ole, ja syöttää muistin pisteet. */
  const watch = (segments: Iterable<number>, fix: KulkuFix) => {
    for (const s of segments) {
      for (const n of [startNodeOf(s), endNodeOf(s)]) {
        if (nodes.has(n)) continue;
        const w: NodeWatch = {
          smooth: unsmoothed,
          estimatePassingTime: createNodePassingEstimator(interpolationWindow),
          passedAt: null,
        };
        nodes.set(n, w);
        // Nykyinen piste syötetään traverseWays-funktiossa, joten tässä vain sitä edeltävät.
        for (const f of memory) if (f !== fix) feed(n, w, f);
      }
    }
  };

  /** Kohta 1: ruudun segmentit ehdokkaiksi ja niiden solmut tunnistukseen. */
  const search = (fix: KulkuFix) => {
    candidates = nearbySegments(fix);
    watch(candidates, fix);
  };

  /**
   * Kohta 2: lähin ehdokas, jonka suunta vastaa auton liikesuuntaa. Käyttäjä 6.12.2026: "lisätään
   * sama suuntaehto nearestOutgoingiin" ja "Auton liikesuunta lasketaan kolmesta peräkkäisestä
   * pisteestä." Liikesuunta on kahta pistettä aiemmasta pisteestä nykyiseen. Segmentin suunta on
   * sen viivaosan suunta, jota piste on lähinnä. Suunta vastaa, kun pistetulo on positiivinen.
   */
  const nearestOutgoing = (fix: KulkuFix, twoBefore: KulkuFix): number | null => {
    const move = heading(twoBefore.geometry.coordinates, fix.geometry.coordinates);
    let best: number | null = null;
    let bestDistance = Infinity;
    for (const o of candidates) {
      const line = lineOf(o);
      const p = pointOnLine(line, fix);
      const c = line.geometry.coordinates;
      const i = Math.min(p.properties.index ?? 0, c.length - 2);
      const along = heading(c[i], c[i + 1]);
      const dot = move[0] * along[0] + move[1] * along[1];
      if (dot <= MAX_ANGLE_COS * Math.hypot(move[0], move[1]) * Math.hypot(along[0], along[1])) continue; // väärä suunta
      const d = calculateDistanceInMeters(fix, p);
      if (d < bestDistance) {
        bestDistance = d;
        best = o;
      }
    }
    return best;
  };

  /** Muistin i:nnes piste äänestää. Liikesuunta on kahta pistettä aiemmasta, joten vasta kolmannesta pisteestä. */
  const count = (i: number) => {
    if (i < 2) return;
    const o = nearestOutgoing(memory[i], memory[i - 2]);
    if (o !== null) counts.set(o, (counts.get(o) ?? 0) + 1);
  };

  /**
   * Kohta 2: seurattava on segmentti, jolla on eniten ääniä. Tasatilanteessa seurattava pysyy.
   * Päätös 5.12.2026: tilastollisesti merkittävä tasatilanne ei ole realistinen.
   */
  const chooseFollowed = () => {
    let best = followed;
    let bestCount = best === null ? 0 : (counts.get(best) ?? 0);
    for (const [o, c] of counts) {
      if (c > bestCount) {
        best = o;
        bestCount = c;
      }
    }
    followed = best;
  };

  /**
   * Kohta 4: segmentti alku- ja loppusolmun ohitusajoista, keskinopeus kulku.js:n
   * calculateAverageSpeed. Alkuaika on segmentin oman alkusolmun ohitus, koska edellisen
   * segmentin loppusolmu ei aina ole seuraavan alkusolmu.
   */
  const analyse = (o: number): KulkuSegment[] => {
    const start = startNodeOf(o), end = endNodeOf(o);
    const startTime = nodes.get(start)?.passedAt, endTime = nodes.get(end)?.passedAt;
    if (!startTime || !endTime) return []; // alkuohitusta ei tunnistettu
    const averageSpeed = calculateAverageSpeed({ node: nodePoint(start), timestamp: startTime }, { node: nodePoint(end), timestamp: endTime });
    return [{
      start: { node: nodeIdOf(net, start), timestamp: startTime },
      end: { node: nodeIdOf(net, end), timestamp: endTime },
      averageSpeed,
    }];
  };

  /** Ottaa yhden pisteen ja palauttaa sillä valmistuneen kuljetun segmentin. */
  const traverseWays = (fix: KulkuFix): KulkuSegment[] => {
    // Muisti alkaa edellisen segmentin loppuohituksesta, katso alla. Sitä ei rajata ajasta
    // taaksepäin, jotta myöhään tunnistukseen tulevan solmun lähestyminen on aina muistissa.
    memory.push(fix);
    // Kohta 1: hakuruutu, kun seurattavaa ei ole eikä loppusolmusta lähtevä segmentti saanut ääniä.
    if (followed === null && counts.size === 0) search(fix);
    // Kun seurattavaa segmenttiä eikä ääniä ole, esimerkiksi tieverkon ulkopuolella, muisti rajataan samaan
    // ikkunaan kuin haun aloituksessa. Vanhat solmut voivat jäädä tunnistukseen, joten ehto ei vaadi niiden puuttumista.
    // Muuten koko jakson pisteet jäisivät muistiin. Codexin katselmointi 7.12.2026.
    if (followed === null && counts.size === 0) {
      const keepFrom = fix.properties.timestamp.getTime() - fixMemoryInSeconds * 1000;
      if (memory[0] && memory[0].properties.timestamp.getTime() < keepFrom) {
        memory = memory.filter((f) => f.properties.timestamp.getTime() >= keepFrom);
        // memory on uuden haun ikkuna. Jokaisella solmutunnistimella on lisäksi oma ohitusarvion historiansa,
        // joka kasvaa, kunnes ohitus tunnistetaan. Tunnistimet luodaan uudelleen hakuruudun segmenteille
        // rajatusta ikkunasta, kuten haun aloituksessa. Ohitusarvion laskentaan ei kosketa.
        nodes = new Map();
        watch(candidates, fix);
      }
    }
    for (const [n, w] of nodes) feed(n, w, fix);

    count(memory.length - 1);
    chooseFollowed();

    // Kohta 3: kulku.js:n linestring traverserin tapaan segmentti valmistuu heti, kun sen loppusolmun
    // ohitus on tunnistettu. Seuraava valitaan muistin pisteillä, ja jos senkin loppuohitus löytyy jo
    // muistista, sekin valmistuu samassa pisteessä. Kulku.js: while (passingTime) { ... }.
    const out: KulkuSegment[] = [];
    // Sama solmu päättää segmentin yhden pisteen aikana vain kerran, jotta vanhat ohitukset eivät
    // kierrätä silmukkaa edestakaisin kahden solmun välillä.
    const ended = new Set<number>();
    while (followed !== null) {
      const end = nodes.get(endNodeOf(followed));
      if (!end?.passedAt || ended.has(endNodeOf(followed))) break;
      ended.add(endNodeOf(followed));
      out.push(...analyse(followed));
      const n = endNodeOf(followed), passedAt = end.passedAt;
      const prevStart = startNodeOf(followed);
      // Mittaus alkaa edellisen segmentin lopusta: muistiin jäävät puoli interpolointi-ikkunaa ennen
      // loppuohitusta ja kaikki sen jälkeiset pisteet. Käyttäjä 6.12.2026: "eli siksi mittaus
      // pitää aina aloittaa edellisen segmentin lopusta."
      const from = passedAt.getTime() - fixMemoryInSeconds * 1000;
      memory = memory.filter((f) => f.properties.timestamp.getTime() >= from);
      // Kohta 5: vain päättyneen segmentin loppusolmu ohitusaikoineen jää.
      nodes = new Map([[n, end]]);
      counts = new Map();
      followed = null;
      // Loppusolmusta lähtevät segmentit ovat nearestOutgoingin ja chooseFollowedin ensimmäiset
      // ehdokkaat, ja äänestävät muistin pisteet loppusolmun ohituksen jälkeen. Käyttäjä 6.12.2026:
      // "jos samasta nodesta jatkuu toinen segmentti, se segmentti otetaan ensimmäisenä seurattavaksi
      // nearestOutgoingilla" ja "chooseFollowed valitaan myös siitä haarasta samanlaisella poikkeuksella".
      candidates = new Set(outgoing.get(n) ?? []);
      watch(candidates, fix);
      memory.forEach((f, i) => {
        if (f.properties.timestamp.getTime() > passedAt.getTime()) count(i);
      });
      chooseFollowed();
      // Jos äänestys valitsisi saman pätkän, eli juuri päättyneen segmentin vastasuunnan samalla
      // solmuparilla, valintaa ei tehdä. Seuranta ja äänet nollataan, ja seuraava piste hakee
      // hakuruudun. Käyttäjä 6.12.2026: "jos tekee mieli valita sama pätkä, silloin pitää hakea
      // laatikko ja uusi segmentti".
      if (followed !== null && startNodeOf(followed) === n && endNodeOf(followed) === prevStart) {
        followed = null;
        counts = new Map();
        candidates = new Set();
      }
      // Kun jatkoa ei löydy, seuraava piste hakee hakuruudun. Haku aloitetaan alusta kuten jakson
      // alussa: solmujen vanhat ohitusajat ja muistin vanhat pisteet unohdetaan, jotta hakuruudusta
      // palaava sama segmentti ei päädy heti vanhoilla ohitusajoilla. 5.12. kävelyssä sama segmentti
      // tallentui ilman tätä 48 kertaa. Käyttäjä 6.12.2026: "mistä tietäisit että se on tuore?" ja
      // 7.12.2026: "korjaa toistojen syy ensin".
      if (followed === null) {
        counts = new Map();
        candidates = new Set();
        nodes = new Map();
        const keepFrom = fix.properties.timestamp.getTime() - fixMemoryInSeconds * 1000;
        memory = memory.filter((f) => f.properties.timestamp.getTime() >= keepFrom);
      }
    }
    return out;
  };

  return traverseWays;
};
