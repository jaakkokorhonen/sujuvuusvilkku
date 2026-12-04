/** Yksi GPS-piste. t on aikaleima millisekunteina. */
export interface Fix {
  lon: number;
  lat: number;
  t: number;
}

export type Mode = 'bicycle' | 'foot' | 'car';

/** OSM-tieosuus. nodes viittaa Graph.nodes-avaimiin järjestyksessä. */
export interface Way {
  id: string;
  nodes: string[];
  tags: Record<string, string>;
}

/** Ajoalueen tieverkko. Solmun koordinaatit ovat [lon, lat]. */
export interface Graph {
  nodes: Record<string, [number, number]>;
  ways: Way[];
}

/** Yksi kokonaan kuljettu tieosuus risteyksestä risteykseen. */
export interface Traversal {
  wayId: string;
  /**
   * Tieosuuden tunniste: tie ja tieosuuden päätesolmujen paikat tien
   * solmulistassa, esim. "w123:4-9". Sujuvuus ryhmitellään tämän mukaan kuten
   * maas-server ryhmitteli nopeudet tallennetun osuuden geometrian mukaan.
   */
  segment: string;
  /** Alkupäätepisteen ohitusaika, ms. */
  startT: number;
  /** Loppupäätepisteen ohitusaika, ms. */
  endT: number;
  lengthM: number;
  speedMps: number;
  mode: Mode;
}

export interface FluencyEntry {
  meanSpeedMps: number;
  count: number;
}

/**
 * Laitteen tietokanta. Tallennetaan vain tunnistetut tieosuudet, ei matkoja eikä
 * GPS-pisteitä. Kaikki metodit ovat asynkronisia, koska SQLite-liitännäinen on.
 * Testeissä ja selainversiossa käytetään muistissa toimivaa toteutusta.
 */
export interface Store {
  addTraversals(traversals: Traversal[]): Promise<void>;
  traversals(): Promise<Traversal[]>;
  deleteAll(): Promise<void>;
}
