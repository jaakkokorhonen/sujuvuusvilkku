// Tiivis tieverkko. Koko tieverkko pidetään muistissa kerralla, joten
// segmentit ja niiden päätesolmut ovat numerotaulukoissa eivätkä olioina.
// Tieverkkotiedostossa ei ole solmutaulua: segmentillä on alku- ja loppusolmun
// OSM-tunniste ja koordinaatit järjestyksessä. Päätesolmuilla on sisäinen
// indeksi 0..n-1, ja niiden koordinaatit ovat segmentin ensimmäinen ja viimeinen
// koordinaatti. Risteys tunnistetaan yhteisestä päätesolmun tunnisteesta.
// Segmentit ovat suunnattuja: segmenttiä kuljetaan vain alkusolmusta
// loppusolmuun, ja kaksisuuntaisella tiellä on oma segmentti kumpaankin
// suuntaan. Päätös 5.12.2026, kayttotapaukset.md, osio Osuuksien muodostus segmenteistä, kohta Seurattava segmentti.
// Tietomalli: tietomalli.md, "Solmu" ja "Segmentti tieverkossa".
import type { Mode } from './types';

/**
 * Liikkumismuodon bitti kentässä segmentModes. Tieverkkotiedoston `tags` on
 * pilkuin erotettu lista: ensin segmentin tagi, sitten liikkumismuodot, kukin
 * millä tahansa tietomalli.md:n Tagit-taulukon viidestä kielestä.
 */
const MODE_WORDS: Record<Mode, string[]> = {
  car: ['car', 'autoilu', 'bilkorning', 'coche', 'autoelu'],
  bicycle: ['bicycle', 'pyoraily', 'cykling', 'bicicleta', 'pyoraely'],
  walk: ['walk', 'kavely', 'gang', 'a_pie'],
  running: ['running', 'juoksu', 'lopning', 'carrera'],
};
const MODE_BIT: Record<Mode, number> = { car: 1, bicycle: 2, walk: 4, running: 8 };
const WORD_BIT = new Map(Object.entries(MODE_WORDS).flatMap(([m, ws]) => ws.map((w) => [w, MODE_BIT[m as Mode]] as const)));

/** Tags-listan liikkumismuodot bitteinä. */
export function modeBits(tags: string): number {
  let b = 0;
  for (const t of tags.split(',')) b |= WORD_BIT.get(t.trim()) ?? 0;
  return b;
}

/** Salliiko segmentti s liikkumismuodon. */
export const allowsMode = (net: CompactNetwork, s: number, mode: Mode): boolean => (net.segmentModes[s] & MODE_BIT[mode]) !== 0;

export interface CompactNetwork {
  /** Päätesolmujen määrä. Välisolmuja ei ole solmuina. */
  nodeCount: number;
  segmentCount: number;
  /** Päätesolmun OSM-tunniste tieverkkotiedostossa. */
  nodeIds: Float64Array;
  /** Päätesolmun koordinaatit segmentin ensimmäisestä tai viimeisestä koordinaatista. */
  lon: Float64Array;
  lat: Float64Array;
  /** Suunnatun segmentin alku- ja loppusolmun indeksit kulkusuunnassa. */
  segmentStart: Int32Array;
  segmentEnd: Int32Array;
  /** Segmentin i pisteet järjestyksessä ovat segmentOffsets[i] .. segmentOffsets[i + 1]). */
  segmentOffsets: Int32Array;
  /** Pisteen k pituusaste on coords[2k] ja leveysaste coords[2k + 1]. */
  coords: Float64Array;
  /** Segmentin sallimat liikkumismuodot bitteinä, katso modeBits. */
  segmentModes: Uint8Array;
}

interface RawSegment<Id> {
  start: Id;
  end: Id;
  /** Koordinaatit lon, lat, lon, lat… järjestyksessä. */
  coords: ArrayLike<number>;
  modes: number;
}

function build(segments: RawSegment<number>[]): CompactNetwork {
  const index = new Map<number, number>();
  const ids: number[] = [];
  const lonList: number[] = [];
  const latList: number[] = [];
  const nodeOf = (id: number, lon: number, lat: number) => {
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
  const segmentModes = new Uint8Array(segments.length);
  let k = 0;
  segments.forEach((g, i) => {
    const c = g.coords;
    segmentOffsets[i] = k / 2;
    segmentStart[i] = nodeOf(g.start, c[0], c[1]);
    segmentEnd[i] = nodeOf(g.end, c[c.length - 2], c[c.length - 1]);
    segmentModes[i] = g.modes;
    for (let j = 0; j < c.length; j++) coords[k++] = c[j];
  });
  segmentOffsets[segments.length] = k / 2;
  return {
    nodeCount: ids.length,
    segmentCount: segments.length,
    nodeIds: Float64Array.from(ids),
    lon: Float64Array.from(lonList),
    lat: Float64Array.from(latList),
    segmentStart,
    segmentEnd,
    segmentOffsets,
    coords,
    segmentModes,
  };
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
  const rows = db.prepare('SELECT start_node, end_node, geometry, tags FROM segment');
  while (rows.step()) {
    const r = rows.get();
    segments.push({ start: Number(r[0]), end: Number(r[1]), coords: decodeGeometry(r[2] as Uint8Array), modes: modeBits(String(r[3])) });
  }
  rows.free();
  return build(segments);
}

/** Päätesolmun tunniste tieverkkotiedostossa merkkijonona. */
export const nodeIdOf = (net: CompactNetwork, n: number): string => String(net.nodeIds[n]);

/** Segmentin s koordinaatit [lon, lat] tieverkkotiedoston järjestyksessä. */
export function segmentPoints(net: CompactNetwork, s: number): [number, number][] {
  const out: [number, number][] = [];
  for (let k = net.segmentOffsets[s]; k < net.segmentOffsets[s + 1]; k++) out.push([net.coords[2 * k], net.coords[2 * k + 1]]);
  return out;
}

const segmentIndex = new WeakMap<CompactNetwork, Map<string, number[]>>();

/**
 * Kuljetun segmentin (alkusolmu, loppusolmu, liikkumismuoto) koordinaatit
 * [lon, lat] kulkusuuntaan, tai null jos sitä ei ole. Samalla solmuparilla voi
 * olla useampi segmentti, esimerkiksi ajorata ja pyöräkaista; valitaan se,
 * jonka tags sallii liikkumismuodon. Tietomalli.md, Segmentti tieverkossa.
 */
export function segmentCoordinates(net: CompactNetwork, startNode: string, endNode: string, mode: Mode): [number, number][] | null {
  const s = findSegment(net, startNode, endNode, mode);
  return s === undefined ? null : segmentPoints(net, s);
}

/** Kuljetun segmentin (alkusolmu, loppusolmu, liikkumismuoto) indeksi tiiviissä verkossa, valittu kuten segmentCoordinates. */
export function findSegment(net: CompactNetwork, startNode: string, endNode: string, mode: Mode): number | undefined {
  let m = segmentIndex.get(net);
  if (!m) {
    m = new Map();
    for (let s = 0; s < net.segmentCount; s++) {
      const key = `${nodeIdOf(net, net.segmentStart[s])} ${nodeIdOf(net, net.segmentEnd[s])}`;
      const list = m.get(key) ?? [];
      list.push(s);
      m.set(key, list);
    }
    segmentIndex.set(net, m);
  }
  return (m.get(`${startNode} ${endNode}`) ?? []).find((i) => allowsMode(net, i, mode));
}
