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
 * Laitteen tietokanta. Kaikki metodit ovat asynkronisia, koska SQLite-liitännäinen
 * on. Testeissä käytetään muistissa toimivaa toteutusta.
 */
export interface Store {
  startJourney(mode: Mode, startedAt: number): Promise<string>;
  addFix(journeyId: string, fix: Fix): Promise<void>;
  addTraversals(journeyId: string, traversals: Traversal[]): Promise<void>;
  /** Poistaa pisteet aikavälin ulkopuolelta ja merkitsee matkan päättyneeksi. */
  finishJourney(journeyId: string, keepFrom: number | null, keepTo: number | null): Promise<void>;
  unfinishedJourneys(): Promise<string[]>;
  journeyInfo(journeyId: string): Promise<{ mode: Mode; startedAt: number; finished: boolean } | undefined>;
  fixes(journeyId: string): Promise<Fix[]>;
  traversals(journeyId?: string): Promise<Traversal[]>;
  journeys(): Promise<string[]>;
  deleteJourney(journeyId: string): Promise<void>;
  deleteAll(): Promise<void>;
  exportData(): Promise<string>;
  importData(data: string): Promise<void>;
}
