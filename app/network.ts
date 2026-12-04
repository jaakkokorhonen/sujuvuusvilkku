// OSM-tieverkko. Sovelluksen mukana tulee SQLite-tiedosto
// public/assets/databases/tieverkkoSQLite.db (Helsinki, Espoo, Vantaa ja
// Kemiönsaari, käyttäjän päätös 4.12.2026). Tiedosto luetaan suoraan
// web-näkymässä sql.js:llä, joka on SQLite WebAssemblyksi käännettynä.
//
// Aiemmin tiedosto luettiin SQLite-liitännäisen kautta, mutta koko tieverkon
// siirto liitännäisen läpi jäi puhelimessa jumiin. sql.js lukee tiedoston
// muistiin ilman siirtoa. Koko tieverkko ladataan kerran sovelluksen käynnistyessä
// tiiviiksi verkoksi (src/network.ts), jotta se mahtuu puhelimen muistiin.
import initSqlJs from 'sql.js';
import wasmUrl from 'sql.js/dist/sql-wasm.wasm?url';
import { fromSqlite, type CompactNetwork } from '../src/index';

const NETWORK_URL = 'assets/databases/tieverkkoSQLite.db';

export async function loadNetwork(onProgress?: (text: string) => void): Promise<CompactNetwork | null> {
  const SQL = await initSqlJs({ locateFile: () => wasmUrl });
  const res = await fetch(NETWORK_URL);
  if (!res.ok) return null;
  const bytes = new Uint8Array(await res.arrayBuffer());
  if (new TextDecoder().decode(bytes.slice(0, 15)) !== 'SQLite format 3') return null;
  onProgress?.('Luetaan tieverkkoa…');
  const db = new SQL.Database(bytes);
  try {
    // Taulut node ja segment luetaan suoraan numerotaulukoihin, ilman välissä olevia olioita.
    return fromSqlite(db);
  } finally {
    db.close();
  }
}
