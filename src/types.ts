/** Yksi GPS-piste. t on aikaleima millisekunteina. */
export interface Fix {
  lon: number;
  lat: number;
  t: number;
}

/** Kulkutapa OpenTripPlannerin nimillä pienillä kirjaimilla. */
export type Mode = 'walk' | 'bicycle' | 'car';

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

/**
 * Jakson rivi: yksi kulku.js:n solmuväli tienpätkällä. Käyttäjä: "eikö ole
 * helpoin tallentaa meidän sqlitessä olevalle waylle averageSpeed ja end: node,
 * timestamp" ja "kulkutapa voi olla tuossa myös".
 */
export interface Interval {
  /** Tieverkkotiedoston tie. */
  way: string;
  /** Segment analystin keskinopeus solmuvälille, m/s. */
  averageSpeed: number;
  end: {
    /** Tieverkkotiedoston solmu. */
    node: string;
    /** Solmun ohitusaika, ms. */
    timestamp: number;
  };
  mode: Mode;
}

export interface FluencyEntry {
  meanSpeedMps: number;
  count: number;
}

/**
 * Laitteen tietokanta. Tallennetaan vain jaksojen solmuvälit, ei matkoja eikä
 * GPS-pisteitä. Kaikki metodit ovat asynkronisia, koska SQLite-liitännäinen on.
 * Testeissä ja selainversiossa käytetään muistissa toimivaa toteutusta.
 */
export interface Store {
  addIntervals(intervals: Interval[]): Promise<void>;
  intervals(): Promise<Interval[]>;
  deleteAll(): Promise<void>;
}
