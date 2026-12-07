// Nopeusrajoitusnäyttö lukitusnäytön päällä autoilun ajan, issue 25. Näkymä on
// natiivi NopeusActivity; tämä moduuli kertoo sille, milloin autoilu on päällä,
// ajonopeuden ja juuri päättyneen segmentin nopeusrajoituksen.
// Näytetään juuri päättyneen segmentin rajoitus. Päätös 5.12.2026, issue 25.
// Parhaillaan seurattavan segmentin rajoitus on issuessa 35.
import { Capacitor } from '@capacitor/core';
import initSqlJs from 'sql.js';
import wasmUrl from 'sql.js/dist/sql-wasm.wasm?url';
import type { KulkuSegment } from '../src/kulku';
import { Raakadata } from './raakadata';


/** Autoilun segmenttien nopeusrajoitus avaimella "start_node end_node". */
let limits: Promise<Map<string, number>> | null = null;
/** Ladattujen postinumeroalueiden tieverkkotiedostot, issue 29. */
let files: Uint8Array[] = [];

/** Uudet alueiden tieverkkotiedostot. Kesken autoilun rajoitukset luetaan heti uudelleen, muuten seuraavan autoilun alkaessa. */
export function setNopeusrajoitukset(dbs: Uint8Array[]) {
  files = dbs;
  limits = on ? loadLimits().catch(() => new Map()) : null;
}

async function loadLimits(): Promise<Map<string, number>> {
  const SQL = await initSqlJs({ locateFile: () => wasmUrl });
  const m = new Map<string, number>();
  for (const bytes of files) await readLimits(new SQL.Database(bytes), m);
  return m;
}

async function readLimits(db: import('sql.js').Database, m: Map<string, number>) {
  try {
    // Tagit ovat lista, esimerkiksi tertiary,car,walk,running. Tietomalli.md, Segmentti tieverkossa.
    const st = db.prepare('SELECT start_node, end_node, tags, nopeusrajoitus FROM segment WHERE nopeusrajoitus IS NOT NULL');
    while (st.step()) {
      const [a, b, tags, v] = st.get();
      if (String(tags).split(',').includes('car')) m.set(`${a} ${b}`, Number(v));
    }
    st.free();
  } finally {
    db.close();
  }
}

let on = false;

/** Autoilu alkoi tai päättyi. Vain autoilussa, päätös 5.12.2026, issue 25. */
export function setNopeusnaytto(value: boolean) {
  if (!Capacitor.isNativePlatform() || value === on) return;
  on = value;
  if (value) limits ??= loadLimits().catch(() => new Map());
  void Raakadata.nopeusnaytto({ on: value }).catch(() => undefined);
}

/** Sijainnin nopeus m/s. */
export function naytaNopeus(mps: number | null | undefined) {
  if (!on || mps == null) return;
  void Raakadata.nopeus({ kmh: Math.round(mps * 3.6) }).catch(() => undefined);
}

/** Juuri päättynyt autoilun segmentti. */
export async function naytaSegmentti(segment: KulkuSegment) {
  if (!on || !limits) return;
  const v = (await limits).get(`${segment.start.node} ${segment.end.node}`);
  if (v != null) void Raakadata.nopeus({ rajoitus: v }).catch(() => undefined);
}
