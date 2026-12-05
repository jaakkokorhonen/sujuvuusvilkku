// OSM-tieverkko. Sovelluksen mukana tulee SQLite-tiedosto
// public/assets/databases/tieverkkoSQLite.db (Helsinki, Espoo, Vantaa ja
// Kemiönsaari, päätös 4.12.2026, kayttotapaukset.md, osio Päätetyt valinnat). Tiedosto luetaan suoraan
// web-näkymässä sql.js:llä, joka on SQLite WebAssemblyksi käännettynä.
//
// Aiemmin tiedosto luettiin SQLite-liitännäisen kautta, mutta koko tieverkon
// siirto liitännäisen läpi jäi puhelimessa jumiin. sql.js lukee tiedoston
// muistiin ilman siirtoa. Koko tieverkko ladataan kerran sovelluksen käynnistyessä
// tiiviiksi verkoksi (src/network.ts), jotta se mahtuu puhelimen muistiin.
import initSqlJs from 'sql.js';
import wasmUrl from 'sql.js/dist/sql-wasm.wasm?url';
import { decodeGeometry, fromSqlite, type CompactNetwork, type SqlDatabase } from '../src/index';

const NETWORK_URL = 'assets/databases/tieverkkoSQLite.db';

/**
 * Lukee tieverkon. Jos keep on annettu, verkkoon otetaan vain segmentit, joiden
 * geometrian se hyväksyy, esimerkiksi valittujen postinumeroalueiden segmentit, issue 29.
 */
export async function loadNetwork(
  onProgress?: (text: string) => void,
  keep?: (coords: Float64Array) => boolean,
): Promise<CompactNetwork | null> {
  const SQL = await initSqlJs({ locateFile: () => wasmUrl });
  const res = await fetch(NETWORK_URL);
  if (!res.ok) return null;
  const bytes = new Uint8Array(await res.arrayBuffer());
  if (new TextDecoder().decode(bytes.slice(0, 15)) !== 'SQLite format 3') return null;
  onProgress?.('Luetaan tieverkkoa…');
  const db = new SQL.Database(bytes);
  try {
    // Taulu segment luetaan numerotaulukoihin, geometry-sarake Int32-pareista.
    return fromSqlite(keep ? filtered(db, keep) : db);
  } finally {
    db.close();
  }
}

/** Rajaa kyselyn rivit geometrian mukaan. Geometria on rivin kolmas sarake kuten fromSqlite sen lukee. */
function filtered(db: SqlDatabase, keep: (coords: Float64Array) => boolean): SqlDatabase {
  return {
    prepare(sql) {
      const st = db.prepare(sql);
      return {
        step() {
          while (st.step()) if (keep(decodeGeometry(st.get()[2] as Uint8Array))) return true;
          return false;
        },
        get: () => st.get(),
        free: () => st.free(),
      };
    },
  };
}
