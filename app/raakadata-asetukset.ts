// Raakadatan asetukset: säilytysaika ja suodattimen 13 lähdettä viidessä ryhmässä.
// Lähde: tietomalli.md, osio "Raakadata", kohdat "Suodatin", "Käyttöliittymä" ja "Säilytys".
// Tässä tiedostossa on vain puhdas logiikka, jotta se voidaan testata ilman laitetta.

/** Säilytysajan rajat ja oletus päivinä. Käyttäjä 5.12.2026: "pienin 1 päivä, suurin 730 päivää", oletus 30. */
export const RETENTION_MIN = 1;
export const RETENTION_MAX = 730;
export const RETENTION_DEFAULT = 30;

/**
 * Preferences-avain säilytysajalle. Natiivi liitännäinen Raakadata lukee saman avaimen
 * SharedPreferences-tiedostosta CapacitorStorage.
 * AVOIN: avaimen nimeä ei ole määritelty tietomallissa.
 */
export const RETENTION_KEY = 'sailytysaika';

export interface Source {
  /** Preferences-avain. Taulun nimi, ja sensor_event-ruuduissa lisäksi Androidin anturityypin vakio. */
  key: string;
  /** Raakadatataulu. */
  table: string;
  /** Suomenkielinen nimi tietomallin taulukosta "Ryhmä | Ruudut". */
  label: string;
}

export interface Group {
  label: string;
  sources: Source[];
}

/** Ryhmät tietomallin taulukosta "Ryhmä | Lähteet". */
export const GROUPS: Group[] = [
  {
    label: 'Sijainti',
    sources: [
      { key: 'fused', table: 'fused', label: 'Yhdistetty sijainti' },
      { key: 'location', table: 'location', label: 'Sijainnit lähteittäin' },
    ],
  },
  {
    label: 'GNSS',
    sources: [
      { key: 'gnss_clock', table: 'gnss_clock', label: 'Kellotiedot' },
      { key: 'gnss_measurement', table: 'gnss_measurement', label: 'Satelliittimittaukset' },
      { key: 'gnss_agc', table: 'gnss_agc', label: 'Vahvistuksensäätö' },
    ],
  },
  {
    label: 'Bluetooth',
    sources: [
      { key: 'ble_scan', table: 'ble_scan', label: 'Vastaanotetut mainokset' },
      { key: 'ble_record', table: 'ble_record', label: 'Mainosten sisältö' },
    ],
  },
  {
    label: 'Anturit',
    sources: [
      { key: 'sensor_event TYPE_ACCELEROMETER', table: 'sensor_event', label: 'Kiihtyvyysanturi' },
      { key: 'sensor_event TYPE_GYROSCOPE', table: 'sensor_event', label: 'Gyroskooppi' },
      { key: 'step_detector', table: 'step_detector', label: 'Askeltunnistin' },
      { key: 'step_counter', table: 'step_counter', label: 'Askelmittari' },
    ],
  },
  {
    label: 'Liikkumisen tunnistus',
    sources: [
      { key: 'activity_transition', table: 'activity_transition', label: 'Vaihdokset' },
      { key: 'activity_recognition', table: 'activity_recognition', label: 'Arviot' },
    ],
  },
];

export const SOURCES: Source[] = GROUPS.flatMap((g) => g.sources);

/**
 * Tallennettu säilytysaika päivinä. Puuttuva tai kelvoton arvo antaa oletuksen 30,
 * ja rajojen ulkopuolinen arvo rajataan välille 1–730.
 */
export function parseRetention(value: string | null): number {
  const n = value === null || value.trim() === '' ? NaN : Number(value);
  if (!Number.isFinite(n)) return RETENTION_DEFAULT;
  return Math.min(RETENTION_MAX, Math.max(RETENTION_MIN, Math.round(n)));
}

/** Lähteen valinta. Oletuksena kaikki ovat päällä, joten vain "false" kytkee pois. */
export function parseEnabled(value: string | null): boolean {
  return value !== 'false';
}

/** Ryhmän otsikkoruudun tila sen lähteiden valinnoista. */
export function groupState(enabled: boolean[]): { checked: boolean; indeterminate: boolean } {
  const on = enabled.filter(Boolean).length;
  return { checked: on === enabled.length, indeterminate: on > 0 && on < enabled.length };
}

/** Lähde, jonka valinta koskee riviä. sensor_event-rivit erotellaan Androidin anturityypin mukaan: TYPE_ACCELEROMETER 1, TYPE_GYROSCOPE 4. */
export function sourceKeyOf(table: string, row: Record<string, unknown>): string {
  if (table !== 'sensor_event') return table;
  return row.sensorType === 1 ? 'sensor_event TYPE_ACCELEROMETER' : row.sensorType === 4 ? 'sensor_event TYPE_GYROSCOPE' : '';
}

/** BLOB-sarakkeet, jotka tulevat sillan yli base64-muodossa. Tietomallissa ainoa byte[]-getteri on ScanRecord.getBytes. */
export const BLOB_COLUMNS = new Set(['ble_record.bytes']);

/** base64 heksoiksi lokinäkymää varten. */
export function base64ToHex(b64: string): string {
  const bin = atob(b64);
  let out = '';
  for (let i = 0; i < bin.length; i++) out += bin.charCodeAt(i).toString(16).padStart(2, '0');
  return out;
}

/** Ryhmien värit lokinäkymässä, Okabe–Ito-paletti. Tietomalli, osio "Raakadata", Lokinäkymän värit. */
export const GROUP_COLORS: Record<string, string> = {
  Sijainti: '#56B4E9',
  GNSS: '#E69F00',
  Bluetooth: '#CC79A7',
  Anturit: '#009E73',
  'Liikkumisen tunnistus': '#F0E442',
};

/** Taulun ryhmän väri. */
export function tableColor(table: string): string {
  const group = GROUPS.find((g) => g.sources.some((s) => s.table === table));
  return (group && GROUP_COLORS[group.label]) || '#E8E8E8';
}

/** Unix-millisekunnit paikallisena kellonaikana HH.MM.SS,mmm. */
export function formatTime(ms: number): string {
  const d = new Date(ms);
  const p = (n: number, w = 2) => String(n).padStart(w, '0');
  return `${p(d.getHours())}.${p(d.getMinutes())}.${p(d.getSeconds())},${p(d.getMilliseconds(), 3)}`;
}

/** Heksamerkkijono kahden tavun ryhmiin, ryhmät välilyönnillä. */
export function groupHex(hex: string): string {
  return (hex.match(/.{1,4}/g) ?? []).join(' ');
}

export interface LogField {
  name: string;
  /** Näytettävä arvo. Tyhjä, kun kind on null. */
  text: string;
  kind: 'value' | 'null';
}

/** Lokirivin kentät esitysmuodossa. Aika `time` jätetään pois, koska se näytetään rivin alussa. BLOB on heksoina kahden tavun ryhmissä.
 * Kun decimals on annettu, desimaaliluvut pyöristetään niin moneen desimaaliin. Suljettu rivi käyttää kolmea, avattu rivi koko arvoa.
 * Tietomalli, osio "Raakadata", Lokinäkymä kohta 4. */
export function formatRow(table: string, row: Record<string, unknown>, options: { decimals?: number } = {}): LogField[] {
  const { decimals } = options;
  return Object.entries(row)
    .filter(([k]) => k !== 'time')
    .map(([k, v]) =>
      v == null
        ? { name: k, text: 'null', kind: 'null' as const }
        : {
            name: k,
            text:
              BLOB_COLUMNS.has(`${table}.${k}`) && typeof v === 'string'
                ? groupHex(base64ToHex(v))
                : decimals !== undefined && typeof v === 'number' && !Number.isInteger(v)
                  ? v.toFixed(decimals)
                  : String(v),
            kind: 'value' as const,
          },
    );
}

/** Lokinäkymän puskurin koko riveinä. Oma ehdotus ilman muuta lähdettä, tietomalli Lokinäkymä kohta 5. */
export const LOG_BUFFER = 1000;
