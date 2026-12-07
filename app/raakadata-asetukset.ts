// Raakadatan asetukset: säilytysajat ja suodattimen 20 lähdettä seitsemässä ryhmässä.
// Lähde: tietomalli.md, osio "Raakadata", kohdat "Suodatin", "Käyttöliittymä" ja "Säilytys".
// Tässä tiedostossa on vain puhdas logiikka, jotta se voidaan testata ilman laitetta.
import { intlKieli, t } from './kieli';

/** Säilytysajan rajat ja oletus päivinä. Rajat 1–730 päivää, oletus 30. Päätös 5.12.2026, tietomalli.md, osio Raakadata. */
export const RETENTION_MIN = 1;
export const RETENTION_MAX = 730;
const RETENTION_DEFAULT = 30;

/**
 * Preferences-avain säilytysajalle. Natiivi liitännäinen Raakadata lukee saman avaimen
 * SharedPreferences-tiedostosta CapacitorStorage.
 * AVOIN: avaimen nimeä ei ole määritelty tietomallissa.
 */
export const RETENTION_KEY = 'sailytysaika';

/** Äänitallenteen säilytys tunteina, issue 19. Rajat 1–720 tuntia, oletus 72. Päätös 5.12.2026, tietomalli.md, osio Äänitallenne. */
export const AUDIO_RETENTION_MIN = 1;
export const AUDIO_RETENTION_MAX = 720;
const AUDIO_RETENTION_DEFAULT = 72;
/** Preferences-avain, sama kuin RaakadataPlugin.AUDIO_RETENTION_KEY. Oma ehdotus. */
export const AUDIO_RETENTION_KEY = 'aanen_sailytysaika';

/** Tallennettu äänen säilytysaika tunteina. Puuttuva tai kelvoton arvo antaa 72, rajojen ulkopuolinen rajataan välille 1–720. */
export function parseAudioRetention(value: string | null): number {
  const n = value === null || value.trim() === '' ? NaN : Number(value);
  if (!Number.isFinite(n)) return AUDIO_RETENTION_DEFAULT;
  return Math.min(AUDIO_RETENTION_MAX, Math.max(AUDIO_RETENTION_MIN, Math.round(n)));
}

/** Kojelautakameran videon säilytys tunteina, issue 24. Rajat 1–730 tuntia, oletus 72. Päätös 5.12.2026. */
export const VIDEO_RETENTION_MIN = 1;
export const VIDEO_RETENTION_MAX = 730;
const VIDEO_RETENTION_DEFAULT = 72;
/** Preferences-avain, sama kuin Kojelautakamera.RETENTION_KEY. Oma ehdotus. */
export const VIDEO_RETENTION_KEY = 'videon_sailytysaika';

/** Tallennettu videon säilytysaika tunteina. Puuttuva tai kelvoton arvo antaa 72, rajojen ulkopuolinen rajataan välille 1–730. */
export function parseVideoRetention(value: string | null): number {
  const n = value === null || value.trim() === '' ? NaN : Number(value);
  if (!Number.isFinite(n)) return VIDEO_RETENTION_DEFAULT;
  return Math.min(VIDEO_RETENTION_MAX, Math.max(VIDEO_RETENTION_MIN, Math.round(n)));
}

interface Source {
  /** Preferences-avain. Taulun nimi, ja sensor_event-ruuduissa lisäksi Androidin anturityypin vakio. */
  key: string;
  /** Raakadatataulu. */
  table: string;
  /** Suomenkielinen nimi tietomallin taulukosta "Ryhmä | Ruudut". */
  label: string;
}

interface Group {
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
      // Issue 20: osamatkat ja kulkutavan vaihdot tekijöineen.
      { key: 'leg', table: 'leg', label: 'Osamatkat' },
      { key: 'mode_switch', table: 'mode_switch', label: 'Kulkutavan vaihdot' },
    ],
  },
  {
    // Issue 18: MediaPipe Audio Classifier, vain luokat. Issue 19: äänitallenne FLAC-tiedostoina.
    label: 'Ääni',
    sources: [
      { key: 'audio_classifier', table: 'audio_classifier', label: 'Äänen luokittelu' },
      { key: 'audio_record', table: 'audio_record', label: 'Äänitallenne' },
    ],
  },
  {
    // Puhelimen akku ja lämpökuristus. Kentät ovat BatteryManagerin ja PowerManagerin nimillä, teho lasketaan lukiessa.
    label: 'Laite',
    sources: [
      { key: 'battery_changed', table: 'battery_changed', label: 'Akku' },
      { key: 'battery_property', table: 'battery_property', label: 'Akun mittarit' },
      { key: 'thermal_status', table: 'thermal_status', label: 'Lämpökuristus' },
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

/** Lähteet, jotka ovat oletuksena pois päältä. Issue 18 äänen luokittelu ja issue 19 äänitallenne. */
const DEFAULT_OFF = new Set(['audio_classifier', 'audio_record']);

/** Lähteen valinta. Oletuksena päällä, joten vain "false" kytkee pois. Oletuksena pois oleva lähde kytkeytyy vain arvolla "true". */
export function parseEnabled(value: string | null, key = ''): boolean {
  return DEFAULT_OFF.has(key) ? value === 'true' : value !== 'false';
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
const BLOB_COLUMNS = new Set(['ble_record.bytes']);

/** base64 heksoiksi lokinäkymää varten. */
function base64ToHex(b64: string): string {
  const bin = atob(b64);
  let out = '';
  for (let i = 0; i < bin.length; i++) out += bin.charCodeAt(i).toString(16).padStart(2, '0');
  return out;
}

/** Ryhmien värit lokinäkymässä, Okabe–Ito-paletti. Tietomalli, osio "Raakadata", Lokinäkymän värit. */
const GROUP_COLORS: Record<string, string> = {
  Sijainti: '#56B4E9',
  GNSS: '#E69F00',
  Bluetooth: '#CC79A7',
  Anturit: '#009E73',
  'Liikkumisen tunnistus': '#F0E442',
  Ääni: '#D55E00',
  Laite: '#0072B2',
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
function groupHex(hex: string): string {
  return (hex.match(/.{1,4}/g) ?? []).join(' ');
}

interface LogField {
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

/** Näkymät otsikkorivin valitsimessa. Tietomalli, osio "Raakadata", Näkymät. */
export const VIEWS = ['Kartta', 'Virta', 'Viimeisimmät', 'Läheisyys'] as const;
export type View = (typeof VIEWS)[number];
/** Preferences-avain valitulle näkymälle. AVOIN: avaimen nimeä ei ole määritelty tietomallissa. */
export const VIEW_KEY = 'nakyma';

/** Tallennettu näkymä. Puuttuva tai tuntematon arvo antaa Kartan. */
export function parseView(value: string | null): View {
  return (VIEWS as readonly string[]).includes(value ?? '') ? (value as View) : 'Kartta';
}

/** Ikä, jonka ylittyessä ikä näytetään oranssina. Oma ehdotus, tietomalli Viimeisimmät. */
const STALE_MS = 10_000;
/** Nopeuden ikkuna. Tietomalli Viimeisimmät: viimeisen 10 sekunnin rivimäärä jaettuna kymmenellä. */
const RATE_WINDOW_MS = 10_000;

/** Luku suomalaisittain yhdellä desimaalilla, esimerkiksi 0,4. */
function fi1(n: number) {
  return new Intl.NumberFormat(intlKieli(), { minimumFractionDigits: 1, maximumFractionDigits: 1, useGrouping: false }).format(n);
}

/**
 * Ikä tekstinä. Alle minuutin ikä sekunteina yhdellä desimaalilla, esimerkiksi "0,4 s sitten", alle tunnin
 * minuutteina, esimerkiksi "12 min sitten", ja sitä pidempi tunteina ja minuutteina, esimerkiksi "6 h 33 min sitten".
 * Tietomalli, Viimeisimmät.
 */
export function ageText(nowMs: number, rowMs: number): string {
  const ms = Math.max(0, nowMs - rowMs);
  if (ms < 60_000) return t('raakadata.sekuntiaSitten', { s: fi1(ms / 1000) });
  const min = Math.floor(ms / 60_000);
  if (min < 60) return t('raakadata.minuuttiaSitten', { min });
  return t('raakadata.tuntiaSitten', { h: Math.floor(min / 60), min: min % 60 });
}

export interface CounterSample {
  /** Näytteen aika millisekunteina. */
  at: number;
  /** Liitännäisen kumulatiivinen rivilaskuri. */
  count: number;
}

/**
 * Rivejä sekunnissa laskurinäytteistä: viimeisen 10 sekunnin lisäys jaettuna kymmenellä.
 * Lähtötasona on uusin ikkunaa vanhempi näyte, tai ikkunan vanhin, jos vanhempaa ei ole.
 * Ilman näytteitä nopeus on 0.
 */
export function rateFromSamples(samples: CounterSample[], nowMs: number): number {
  const latest = samples.at(-1);
  if (!latest) return 0;
  const from = nowMs - RATE_WINDOW_MS;
  let base: CounterSample | undefined;
  for (const s of samples) if (s.at <= from) base = s;
  base ??= samples[0];
  const added = latest.count - base.count;
  return Math.max(0, added) / (RATE_WINDOW_MS / 1000);
}

/** Säilyttää näytteet, joita nopeus vielä tarvitsee: ikkunan näytteet ja yhden sitä vanhemman. */
export function pruneSamples(samples: CounterSample[], nowMs: number): CounterSample[] {
  const from = nowMs - RATE_WINDOW_MS;
  let i = 0;
  while (i + 1 < samples.length && samples[i + 1].at <= from) i++;
  return samples.slice(i);
}

/** Nopeus tekstinä, esimerkiksi "18,0/s". */
export function rateText(perSecond: number): string {
  return `${fi1(perSecond)}/s`;
}

/** Lähteet, jotka tuottavat rivejä vain tapahtumista, joten niiden ikää ei näytetä oranssina. Tietomalli, Viimeisimmät. */
const EVENT_SOURCES = new Set(['step_detector', 'step_counter', 'activity_transition', 'activity_recognition', 'audio_record', 'leg', 'mode_switch', 'battery_changed']);

type LatestState = 'off' | 'empty' | 'fresh' | 'stale';

/** Viimeisimmät-rivin tila: ei kerätä, ei rivejä, tuore tai yli 10 sekuntia vanha. Tapahtumalähde ei ole koskaan vanha. */
export function latestState(enabled: boolean, rowMs: number | null, nowMs: number, key = ''): LatestState {
  if (!enabled) return 'off';
  if (rowMs == null) return 'empty';
  return nowMs - rowMs > STALE_MS && !EVENT_SOURCES.has(key) ? 'stale' : 'fresh';
}
