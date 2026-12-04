// OSM-tieverkko. Puhelimessa se tulee sovelluksen mukana SQLite-tiedostona
// (Helsinki, Espoo, Vantaa ja Kemiönsaari, käyttäjän päätös 4.12.2026), josta haetaan tiet sijainnin ympäriltä.
// Selaimessa kehityksen aikana käytetään tiedostoa public/tieverkko.json.
// Koko tieverkko ladataan kerran sovelluksen käynnistyessä.
import { Capacitor } from '@capacitor/core';
import { CapacitorSQLite, SQLiteConnection } from '@capacitor-community/sqlite';
import type { Graph } from '../src/index';

declare const __BUILD_ID__: string;

const COPIED_KEY = 'tieverkko-kopioitu';

/** Koko sovelluksen mukana tuleva tieverkko yhtenä graafina. Ladataan kerran. */
export async function loadNetwork(): Promise<Graph | null> {
  return Capacitor.isNativePlatform() ? loadSqliteNetwork() : loadJsonNetwork();
}

async function loadSqliteNetwork(): Promise<Graph> {
  const sqlite = new SQLiteConnection(CapacitorSQLite);
  // Uusi sovellusversio voi tuoda uudemman tieverkon, joten kopio uusitaan versiota vaihdettaessa.
  if (localStorage.getItem(COPIED_KEY) !== __BUILD_ID__) {
    await sqlite.copyFromAssets(true);
    localStorage.setItem(COPIED_KEY, __BUILD_ID__);
  }
  const db = await sqlite.createConnection('tieverkko', false, 'no-encryption', 1, true);
  await db.open();
  const rows = (await db.query(
    `SELECT w.id AS way, w.tags AS tags, n.id AS node, n.lon AS lon, n.lat AS lat
     FROM way w JOIN way_node wn ON wn.way_id = w.id JOIN node n ON n.id = wn.node_id
     ORDER BY w.id, wn.seq`,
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
}

async function loadJsonNetwork(): Promise<Graph | null> {
  try {
    const res = await fetch('tieverkko.json');
    if (!res.ok || !res.headers.get('content-type')?.includes('json')) return null;
    return (await res.json()) as Graph;
  } catch {
    return null;
  }
}
