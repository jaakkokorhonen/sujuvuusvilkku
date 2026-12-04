// OSM-tieverkko. Puhelimessa se tulee sovelluksen mukana SQLite-tiedostona
// (Helsinki, Espoo, Vantaa ja Kemiönsaari, käyttäjän päätös 4.12.2026), josta haetaan tiet sijainnin ympäriltä.
// Selaimessa kehityksen aikana käytetään tiedostoa public/tieverkko.json.
import { Capacitor } from '@capacitor/core';
import { CapacitorSQLite, SQLiteConnection } from '@capacitor-community/sqlite';
import type { Graph } from '../src/index';

declare const __BUILD_ID__: string;

const CELL_LON = 0.018;
const CELL_LAT = 0.009;
const COPIED_KEY = 'tieverkko-kopioitu';

export interface NetworkSource {
  /** Tiet annetun säteen sisältä. */
  around(lon: number, lat: number, radiusM: number): Promise<Graph>;
}

export async function openNetwork(): Promise<NetworkSource | null> {
  return Capacitor.isNativePlatform() ? openSqliteNetwork() : openJsonNetwork();
}

async function openSqliteNetwork(): Promise<NetworkSource> {
  const sqlite = new SQLiteConnection(CapacitorSQLite);
  // Uusi sovellusversio voi tuoda uudemman tieverkon, joten kopio uusitaan versiota vaihdettaessa.
  const overwrite = localStorage.getItem(COPIED_KEY) !== __BUILD_ID__;
  if (overwrite) {
    await sqlite.copyFromAssets(true);
    localStorage.setItem(COPIED_KEY, __BUILD_ID__);
  }
  const db = await sqlite.createConnection('tieverkko', false, 'no-encryption', 1, true);
  await db.open();
  return {
    async around(lon, lat, radiusM) {
      const dLat = radiusM / 110540;
      const dLon = radiusM / (111320 * Math.cos((lat * Math.PI) / 180));
      const params = [
        Math.floor((lon - dLon) / CELL_LON), Math.floor((lon + dLon) / CELL_LON),
        Math.floor((lat - dLat) / CELL_LAT), Math.floor((lat + dLat) / CELL_LAT),
      ];
      const rows = (await db.query(
        `SELECT w.id AS way, w.tags AS tags, n.id AS node, n.lon AS lon, n.lat AS lat
         FROM (SELECT DISTINCT way_id FROM way_cell WHERE cx BETWEEN ? AND ? AND cy BETWEEN ? AND ?) c
         JOIN way w ON w.id = c.way_id
         JOIN way_node wn ON wn.way_id = w.id
         JOIN node n ON n.id = wn.node_id
         ORDER BY w.id, wn.seq`,
        params,
      )).values ?? [];
      const graph: Graph = { nodes: {}, ways: [] };
      let current: Graph['ways'][number] | null = null;
      for (const r of rows) {
        const wayId = `w${r.way}`;
        const nodeId = `n${r.node}`;
        graph.nodes[nodeId] = [Number(r.lon), Number(r.lat)];
        if (!current || current.id !== wayId) {
          current = { id: wayId, nodes: [], tags: JSON.parse(String(r.tags)) };
          graph.ways.push(current);
        }
        current.nodes.push(nodeId);
      }
      return graph;
    },
  };
}

async function openJsonNetwork(): Promise<NetworkSource | null> {
  try {
    const res = await fetch('tieverkko.json');
    if (!res.ok || !res.headers.get('content-type')?.includes('json')) return null;
    const graph = (await res.json()) as Graph;
    return { around: async () => graph };
  } catch {
    return null;
  }
}
