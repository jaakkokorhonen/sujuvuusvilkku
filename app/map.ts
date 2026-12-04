// Kartta. Pohjakartta tulee sovelluksen mukana olevasta PMTiles-paketista
// public/kartta.pmtiles. Jos pakettia ei ole, näytetään pelkkä tausta.
import * as maplibregl from 'maplibre-gl';
import type { GeoJSONSource, StyleSpecification } from 'maplibre-gl';
import 'maplibre-gl/dist/maplibre-gl.css';
import workerUrl from 'maplibre-gl/dist/maplibre-gl-worker.mjs?worker&url';
import { layers, namedFlavor } from '@protomaps/basemaps';
import { Protocol } from 'pmtiles';
import type { Graph, Mode } from '../src/index';

export interface SpeedLine {
  wayId: string;
  mode: Mode;
  speedKmh: number;
  count?: number;
}

/**
 * Yhteinen nopeusasteikko kaikille kulkutaville: turbo-paletti logaritmisena
 * 3–140 km/h. Askeleet ovat käyttäjän päättämät selitteen merkit, ja väri
 * liukuu niiden välillä. Värit on laskettu d3-scale-chromaticin turbosta
 * väliltä 0,05–0,95, jotta ääripäät eivät ole liian tummia.
 */
export const SPEED_SCALE: { kmh: number; color: string }[] = [
  { kmh: 3, color: '#463699' }, { kmh: 6, color: '#2ca5f1' }, { kmh: 8, color: '#25cdd0' },
  { kmh: 12, color: '#3ff293' }, { kmh: 15, color: '#5efc74' }, { kmh: 18, color: '#7dfd5e' },
  { kmh: 25, color: '#b9f140' }, { kmh: 30, color: '#d7e135' }, { kmh: 40, color: '#fabf29' },
  { kmh: 50, color: '#ff9e22' }, { kmh: 60, color: '#ff811d' }, { kmh: 70, color: '#fb6719' },
  { kmh: 80, color: '#ed5215' }, { kmh: 100, color: '#cd310d' }, { kmh: 120, color: '#b11b06' },
  { kmh: 140, color: '#9d1000' },
];
const LOG_MIN = Math.log(SPEED_SCALE[0].kmh);
const LOG_MAX = Math.log(SPEED_SCALE[SPEED_SCALE.length - 1].kmh);
/** Askeleen kohta selitepalkilla prosentteina. */
export const scalePosition = (kmh: number) => ((Math.log(kmh) - LOG_MIN) / (LOG_MAX - LOG_MIN)) * 100;

/** Kulkutavan viivatyyli ja sivuttaissiirto, jotta saman tien kulkutavat näkyvät vierekkäin. */
export const MODE_STYLE: Record<Mode, { label: string; dash?: number[]; offset: number; round?: boolean }> = {
  // Kävely: pyöreät pisteet, joiden väli on yhtä pitkä kuin pisteen halkaisija.
  // Nollan pituinen viiva pyöreällä päällä piirtyy viivan levyiseksi pisteeksi,
  // joten jakso 2 viivan leveyttä jättää pisteiden väliin yhden leveyden.
  foot: { label: 'Kävely', dash: [0, 2], offset: -5, round: true },
  bicycle: { label: 'Pyöräily', dash: [2, 1.2], offset: 0 },
  car: { label: 'Autoilu', offset: 5 },
};

/** Tarkistaa PMTiles-tiedoston tunnisteen, koska kehityspalvelin palauttaa puuttuvan tiedoston tilalle sivun. */
async function isPmtiles(url: string) {
  try {
    const res = await fetch(url, { headers: { Range: 'bytes=0-6' } });
    if (!res.ok) return false;
    return new TextDecoder().decode(new Uint8Array(await res.arrayBuffer()).slice(0, 7)) === 'PMTiles';
  } catch {
    return false;
  }
}

export async function createMap(container: HTMLElement, center: [number, number]) {
  const protocol = new Protocol();
  maplibregl.addProtocol('pmtiles', protocol.tile);
  maplibregl.setWorkerUrl(workerUrl);
  const hasBase = await isPmtiles('kartta.pmtiles');
  const style: StyleSpecification = hasBase
    ? {
        version: 8,
        glyphs: 'https://protomaps.github.io/basemaps-assets/fonts/{fontstack}/{range}.pbf',
        sources: { protomaps: { type: 'vector', url: `pmtiles://${location.origin}/kartta.pmtiles`, attribution: '© OpenStreetMap' } },
        layers: layers('protomaps', namedFlavor('light'), { lang: 'fi' }).filter((l) => l.type !== 'symbol'),
      }
    : { version: 8, sources: {}, layers: [{ id: 'tausta', type: 'background', paint: { 'background-color': '#eef0ec' } }] };

  const map = new maplibregl.Map({ container, style, center, zoom: 13, attributionControl: { compact: true } });
  await new Promise<void>((resolve) => map.on('load', () => resolve()));

  map.addSource('nopeudet', { type: 'geojson', data: { type: 'FeatureCollection', features: [] } });
  for (const mode of Object.keys(MODE_STYLE) as Mode[]) {
    const style = MODE_STYLE[mode];
    map.addLayer({
      id: `nopeudet-${mode}`,
      type: 'line',
      source: 'nopeudet',
      filter: ['==', ['get', 'mode'], mode],
      layout: { 'line-cap': style.dash && !style.round ? 'butt' : 'round', 'line-join': 'round' },
      paint: {
        'line-width': 4,
        'line-offset': style.offset,
        // Väri liukuu logaritmisesti askelten välillä. Alle 3 ja yli 140 km/h saavat ääripään värin.
        'line-color': [
          'interpolate', ['linear'], ['ln', ['max', 0.1, ['get', 'speedKmh']]],
          ...SPEED_SCALE.flatMap((s) => [Math.log(s.kmh), s.color]),
        ] as never,
        ...(style.dash ? { 'line-dasharray': style.dash } : {}),
      },
    });
  }

  return {
    hasBase,
    center(): [number, number] {
      const c = map.getCenter();
      return [c.lng, c.lat];
    },
    show(lines: SpeedLine[], graph: Graph) {
      const ways = new Map(graph.ways.map((w) => [w.id, w]));
      const features = lines
        .filter((l) => ways.has(l.wayId))
        .map((l) => ({
          type: 'Feature' as const,
          geometry: { type: 'LineString' as const, coordinates: ways.get(l.wayId)!.nodes.map((n) => graph.nodes[n]) },
          properties: { speedKmh: l.speedKmh, mode: l.mode },
        }));
      (map.getSource('nopeudet') as GeoJSONSource).setData({ type: 'FeatureCollection', features });
      const coords = features.flatMap((f) => f.geometry.coordinates);
      if (coords.length) {
        const b = new maplibregl.LngLatBounds(coords[0] as [number, number], coords[0] as [number, number]);
        for (const c of coords) b.extend(c as [number, number]);
        map.fitBounds(b, { padding: 40, maxZoom: 16, duration: 0 });
      }
    },
  };
}
