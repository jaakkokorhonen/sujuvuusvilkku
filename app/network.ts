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
import { findSegment, fromSqlite, type CompactNetwork, type Mode, type SqlDatabase } from '../src/index';

/** Alueen tieverkkotiedosto ja sen postinumero. */
export interface AlueTiedosto {
  postinumero: string;
  bytes: Uint8Array;
}

/** Kunkin segmentin aluetiedoston postinumero segmentin indeksin mukaan, vientiä varten. */
const segmenttienAlueet = new WeakMap<CompactNetwork, string[]>();

/**
 * Lukee ladattujen postinumeroalueiden tieverkot yhdeksi verkoksi, issue 29.
 * Rajan ylittävä segmentti on katkaistu rajalla, ja kukin pala on vain yhden alueen tiedostossa,
 * tieverkko/src/alueet.rs. Saman segmentin toisto otetaan silti vain kerran.
 * Jokaiselle segmentille pidetään sen aluetiedoston postinumero, jonka vienti lukee.
 */
export async function loadNetwork(files: AlueTiedosto[], onProgress?: (text: string) => void): Promise<CompactNetwork> {
  const SQL = await initSqlJs({ locateFile: () => wasmUrl });
  onProgress?.('Luetaan tieverkkoa…');
  const valid = files.filter((f) => new TextDecoder().decode(f.bytes.slice(0, 15)) === 'SQLite format 3');
  const dbs = valid.map((f) => new SQL.Database(f.bytes));
  try {
    const alueet: string[] = [];
    const net = fromSqlite(merged(dbs, (i) => alueet.push(valid[i].postinumero)));
    segmenttienAlueet.set(net, alueet);
    return net;
  } finally {
    for (const db of dbs) db.close();
  }
}

/** Kuljetun segmentin aluetiedoston postinumero, tai null, jos segmenttiä ei ole puhelimen tieverkossa. */
export function segmentinAlue(net: CompactNetwork, startNode: string, endNode: string, mode: Mode): string | null {
  const s = findSegment(net, startNode, endNode, mode);
  return s === undefined ? null : (segmenttienAlueet.get(net)?.[s] ?? null);
}

/**
 * Yhdistää tiedostojen rivit yhdeksi kyselyksi ja jättää saman segmentin toiston pois.
 * onRow saa jokaisen annetun rivin tiedoston indeksin rivien järjestyksessä.
 */
function merged(dbs: SqlDatabase[], onRow: (file: number) => void): SqlDatabase {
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
              // Sama segmentti on kahden alueen tiedostossa, kun se ylittää alueiden rajan ilman katkaisua.
              // Avaimessa on geometria, koska samojen solmujen välillä voi olla kaksi eri tietä samoilla tageilla.
              // Merkkijonoavaimen nopeutus on issuessa 56, eikä sitä tehdä ennen mittausta.
              const key = `${r[0]},${r[1]},${r[3]},${(r[2] as Uint8Array).join(',')}`;
              if (seen.has(key)) continue;
              seen.add(key);
              onRow(i);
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
