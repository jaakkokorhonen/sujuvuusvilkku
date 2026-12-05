// Postinumeroalueiden valinta, issue 29. Käyttäjä kirjoittaa postinumerot
// pilkulla erotettuina, esimerkiksi "00430, 00100, 25900". Valittujen alueiden
// pohjakartta ja tieverkko ladataan puhelimeen (app/alueet.ts), ja koska
// segmenttejä syntyy vain tieverkolla, tallennus rajautuu samalla. Kartalla piirretään valittujen alueiden reunat, eikä
// valitsematonta aluetta merkitä. Päätös 5.12.2026, kayttotapaukset.md, osio Päätetyt valinnat.
//
// Aineisto public/postinumerot.geojson: Tilastokeskus, Paavo-postinumeroalueet
// 2026, geo.stat.fi postialue:pno, CC BY 4.0. Rajat tulevat sovelluksen mukana.
import { Preferences } from '@capacitor/preferences';
import type * as GeoJSON from 'geojson';
import { pointToPolygonDistance } from '@turf/point-to-polygon-distance';

const URL = 'postinumerot.geojson';
const KEY = 'postinumerot';

type Ring = number[][];
type Polygon = Ring[];
export interface Alue {
  postiAlue: string;
  nimi: string;
  kunta: string;
  polygons: Polygon[];
  bbox: [number, number, number, number];
  feature: GeoJSON.Feature;
}

let cache: Promise<Map<string, Alue>> | null = null;

export function loadAlueet(): Promise<Map<string, Alue>> {
  cache ??= fetch(URL)
    .then((r) => r.json() as Promise<GeoJSON.FeatureCollection>)
    .then((fc) => {
      const m = new Map<string, Alue>();
      for (const f of fc.features) {
        const p = f.properties as { posti_alue: string; nimi: string; kunta_nimi: string };
        const g = f.geometry as GeoJSON.Polygon | GeoJSON.MultiPolygon;
        const polygons = (g.type === 'Polygon' ? [g.coordinates] : g.coordinates) as Polygon[];
        const bbox: [number, number, number, number] = [Infinity, Infinity, -Infinity, -Infinity];
        for (const poly of polygons)
          for (const [x, y] of poly[0]) {
            bbox[0] = Math.min(bbox[0], x);
            bbox[1] = Math.min(bbox[1], y);
            bbox[2] = Math.max(bbox[2], x);
            bbox[3] = Math.max(bbox[3], y);
          }
        m.set(p.posti_alue, { postiAlue: p.posti_alue, nimi: p.nimi, kunta: p.kunta_nimi, polygons, bbox, feature: f });
      }
      return m;
    });
  return cache;
}

/** Erottaa tekstistä postinumerot: pilkut ja välilyönnit erottavat, tyhjät jäävät pois. */
export function parsePostinumerot(text: string): string[] {
  return [...new Set(text.split(/[,\s]+/).filter(Boolean))];
}

/** Rivi kentän alle, esimerkiksi "00430 Maununneva - Kuninkaantammi, Helsinki". */
export const alueRivi = (a: Alue) => `${a.postiAlue} ${a.nimi}, ${a.kunta}`;

export async function savedPostinumerot(): Promise<string[]> {
  return parsePostinumerot((await Preferences.get({ key: KEY })).value ?? '');
}

export async function savePostinumerot(numerot: string[]): Promise<void> {
  if (numerot.length) await Preferences.set({ key: KEY, value: numerot.join(', ') });
  else await Preferences.remove({ key: KEY });
}

/**
 * Postinumerot, joiden alueella piste on tai joiden rajasta se on enintään km kilometrin päässä.
 * Suorakulmio rajaa ehdokkaat, ja etäisyyden laskee Turfin pointToPolygonDistance.
 */
export function lahialueet(lon: number, lat: number, alueet: Iterable<Alue>, km: number): string[] {
  const dLat = km / 111;
  const dLon = km / (111 * Math.cos((lat * Math.PI) / 180));
  const out: string[] = [];
  for (const a of alueet) {
    const [x0, y0, x1, y1] = a.bbox;
    if (lon < x0 - dLon || lon > x1 + dLon || lat < y0 - dLat || lat > y1 + dLat) continue;
    if (pointToPolygonDistance([lon, lat], a.feature as GeoJSON.Feature<GeoJSON.Polygon | GeoJSON.MultiPolygon>, { units: 'kilometers' }) <= km) out.push(a.postiAlue);
  }
  return out;
}
