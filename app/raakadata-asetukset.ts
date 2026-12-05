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
  /**
   * Suomenkielinen nimi. Tietomallissa suomenkielinen nimi on vain osalle lähteistä.
   * AVOIN: muille lähteille käytetään lähderajapinnan nimeä tietomallin Lähde-sarakkeesta.
   */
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
      { key: 'fused', table: 'fused', label: 'Fused Location Provider' },
      { key: 'location', table: 'location', label: 'LocationManager' },
    ],
  },
  {
    label: 'GNSS',
    sources: [
      { key: 'gnss_clock', table: 'gnss_clock', label: 'GnssClock' },
      { key: 'gnss_measurement', table: 'gnss_measurement', label: 'GnssMeasurement' },
      { key: 'gnss_agc', table: 'gnss_agc', label: 'GnssAutomaticGainControl' },
    ],
  },
  {
    label: 'Bluetooth',
    sources: [
      { key: 'ble_scan', table: 'ble_scan', label: 'ScanResult' },
      { key: 'ble_record', table: 'ble_record', label: 'ScanRecord' },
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
      { key: 'activity_transition', table: 'activity_transition', label: 'ActivityTransitionEvent' },
      { key: 'activity_recognition', table: 'activity_recognition', label: 'ActivityRecognitionResult' },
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
