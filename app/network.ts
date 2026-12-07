// OSM-tieverkko postinumeroalueittain, issue 29. Alueiden SQLite-tiedostot
// ladataan puhelimeen (app/alueet.ts) ja luetaan web-näkymässä sql.js:llä,
// joka on SQLite WebAssemblyksi käännettynä.
//
// Aiemmin tiedosto luettiin SQLite-liitännäisen kautta, mutta koko tieverkon
// siirto liitännäisen läpi jäi puhelimessa jumiin. sql.js lukee tiedoston
// muistiin ilman siirtoa. Koko tieverkko ladataan kerran sovelluksen käynnistyessä
// tiiviiksi verkoksi (src/network.ts), jotta se mahtuu puhelimen muistiin.
import initSqlJs from 'sql.js';
import wasmUrl from 'sql.js/dist/sql-wasm.wasm?url';
import { fromSqlite, type CompactNetwork, type SqlDatabase } from '../src/index';

/**
 * Lukee ladattujen postinumeroalueiden tieverkot yhdeksi verkoksi, issue 29.
 * Rajan ylittävä segmentti on katkaistu rajalla, ja kukin pala on vain yhden alueen tiedostossa.
 * Saman segmentin toisto otetaan silti vain kerran.
 */
export async function loadNetwork(files: Uint8Array[], onProgress?: (text: string) => void): Promise<CompactNetwork> {
  const SQL = await initSqlJs({ locateFile: () => wasmUrl });
  onProgress?.('Luetaan tieverkkoa…');
  const dbs = files.filter((b) => new TextDecoder().decode(b.slice(0, 15)) === 'SQLite format 3').map((b) => new SQL.Database(b));
  try {
    return fromSqlite(merged(dbs));
  } finally {
    for (const db of dbs) db.close();
  }
}

/** Yhdistää tiedostojen rivit yhdeksi kyselyksi ja jättää saman segmentin toiston pois. */
function merged(dbs: SqlDatabase[]): SqlDatabase {
  return {
    prepare(sql) {
      const seen = new Set<string>();
      const sts = dbs.map((db) => db.prepare(sql));
      let i = 0;
      return {
        step() {
          for (; i < sts.length; i++)
            while (sts[i].step()) {
              const r = sts[i].get();
              const key = `${r[0]},${r[1]},${r[3]},${(r[2] as Uint8Array).join(',')}`;
              if (seen.has(key)) continue;
              seen.add(key);
              return true;
            }
          return false;
        },
        get: () => sts[i].get(),
        free: () => sts.forEach((st) => st.free()),
      };
    },
  };
}
