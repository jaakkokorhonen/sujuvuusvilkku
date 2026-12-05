/** Yksi GPS-piste. timestamp on aikaleima millisekunteina. Tietomalli: tietomalli.md, "GPS-piste". */
export interface Fix {
  lon: number;
  lat: number;
  timestamp: number;
}

/** Kulkutapa OpenTripPlannerin nimillä pienillä kirjaimilla. */
export type Mode = 'walk' | 'running' | 'bicycle' | 'car';

/** OSM-tie testien tieverkoissa. nodes viittaa Graph.nodes-avaimiin järjestyksessä. */
export interface Way {
  id: string;
  nodes: string[];
  tags: Record<string, string>;
}

/** Testien tieverkko. Solmun koordinaatit ovat [lon, lat]. Tiet pilkotaan segmenteiksi funktiossa fromGraph. */
export interface Graph {
  nodes: Record<string, [number, number]>;
  ways: Way[];
}

/**
 * Kuljettu segmentti eli puhelimen tietokannan taulun segment rivi.
 * Tietomalli: tietomalli.md, "Kuljettu segmentti".
 */
export interface Segment {
  start: {
    /** Tieverkkotiedoston solmu. */
    node: string;
  };
  end: {
    /** Tieverkkotiedoston solmu. */
    node: string;
    /** Solmun ohitusaika, ms. */
    timestamp: number;
  };
  /** Segment analystin keskinopeus, m/s. */
  averageSpeed: number;
  mode: Mode;
}

/**
 * Sujuvuus yhdelle segmentille ja kulkutavalle. Nimet maas-serverin
 * kyselystä AVG(speed) ja COUNT(*). Tietomalli: tietomalli.md, "Sujuvuus".
 */
export interface FluencyEntry {
  /** average_speed-arvojen keskiarvo, m/s. */
  speed: number;
  count: number;
}

/**
 * Laitteen tietokanta. Tallennetaan vain jaksojen kuljetut segmentit, ei
 * matkoja. GPS-pisteitä ei vielä tallenneta, raakadatan tallennus on suunniteltu
 * tiedoston tietomalli.md osiossa Raakadata ja issuessa 13. Kaikki metodit ovat asynkronisia, koska
 * SQLite-liitännäinen on. Testeissä ja selainversiossa käytetään muistissa
 * toimivaa toteutusta.
 */
export interface Store {
  /** Nimet IndexedDB:n IDBObjectStore-rajapinnan mukaan. */
  add(segments: Segment[]): Promise<void>;
  getAll(): Promise<Segment[]>;
  clear(): Promise<void>;
}
