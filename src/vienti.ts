// Visualisointien vienti. Speksi: sessiorepon loydokset/reitti-pr/vienti-kayttajapolut.md,
// päätökset 7.12.2026. Kuljetut segmentit yhdistetään avaimella start_node, end_node, mode ja
// time_window, ja yhdistetty nopeus on average_speed-arvojen keskiarvo kuten src/fluency.ts:ssä.
// Muoto: sujuvuuskartta-repon schema/visualisointi.schema.json.
import { SPEED_STEPS_KMH } from './jakso';
import type { Mode, Segment } from './types';

/** Hitain vietävä keskinopeus, m/s. Sama kuin skeeman average_speed-minimi 0,8333 eli 3 km/h. */
export const MIN_VIENTI_SPEED_MPS = SPEED_STEPS_KMH[0] / 3.6;

/** Viety kohde ennen geometriaa. */
export interface VientiRivi {
  startNode: string;
  endNode: string;
  mode: Mode;
  /** Kuukausi 01–12, viikonpäivä 1–7 maanantaista alkaen ja tunti 00–23 Suomen aikaa, esim. 12723. */
  timeWindow: string;
  /** average_speed-arvojen keskiarvo, m/s. */
  averageSpeed: number;
}

const HELSINKI = new Intl.DateTimeFormat('en-US', {
  timeZone: 'Europe/Helsinki',
  month: '2-digit',
  weekday: 'short',
  hour: '2-digit',
  hourCycle: 'h23',
});
const WEEKDAY: Record<string, string> = { Mon: '1', Tue: '2', Wed: '3', Thu: '4', Fri: '5', Sat: '6', Sun: '7' };

/** Aikaleiman (ms) aikaikkuna aikavyöhykkeellä Europe/Helsinki. */
export function timeWindow(ms: number): string {
  const p = Object.fromEntries(HELSINKI.formatToParts(new Date(ms)).map((x) => [x.type, x.value]));
  return `${p.month}${WEEKDAY[p.weekday]}${p.hour}`;
}

/**
 * Yhdistää rivit, joiden end_timestamp on myöhäisempi kuin edellinen vienti, avaimella
 * start_node, end_node, mode ja time_window. Tallennus ei kirjoita alle 3 km/h rivejä lainkaan, koska
 * src/jakso.ts jättää sen nopeusluokan jakson tallentamatta. Suodatus alle 3 km/h riveille on siksi
 * varmistus skeeman average_speed-minimille, eikä se tavallisesti poista yhtään riviä. Pois jätetty
 * rivi lasketaan hitaiden määrään.
 */
export function yhdistaVientiin(segments: Segment[], edellinenVienti: number): { rivit: VientiRivi[]; hitaita: number } {
  let pysahdyksia = 0;
  const sums = new Map<string, { rivi: Omit<VientiRivi, 'averageSpeed'>; sum: number; count: number }>();
  for (const r of segments) {
    if (r.end.timestamp <= edellinenVienti || !Number.isFinite(r.averageSpeed)) continue;
    if (r.averageSpeed < MIN_VIENTI_SPEED_MPS) {
      pysahdyksia += 1;
      continue;
    }
    const tw = timeWindow(r.end.timestamp);
    const key = `${r.start.node} ${r.end.node} ${r.mode} ${tw}`;
    const s = sums.get(key) ?? { rivi: { startNode: r.start.node, endNode: r.end.node, mode: r.mode, timeWindow: tw }, sum: 0, count: 0 };
    s.sum += r.averageSpeed;
    s.count += 1;
    sums.set(key, s);
  }
  const rivit = [...sums.values()].map((s) => ({ ...s.rivi, averageSpeed: s.sum / s.count }));
  return { rivit, hitaita: pysahdyksia };
}

/** GeoJSON-kohde skeeman mukaan: ominaisuuksina vain average_speed, mode ja time_window. */
export const vientiKohde = (r: VientiRivi, coordinates: [number, number][]) => ({
  type: 'Feature' as const,
  geometry: { type: 'LineString' as const, coordinates },
  properties: { average_speed: r.averageSpeed, mode: r.mode, time_window: r.timeWindow },
});
