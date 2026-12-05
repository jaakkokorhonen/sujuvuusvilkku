// Kartta. Pohjakartta tulee sovelluksen mukana olevasta PMTiles-paketista
// public/kartta.pmtiles, joten kartta ei hae mitään verkosta. Tekstitasot
// suodatetaan pois, joten kirjasimia ei tarvita. Jos pakettia ei ole, näytetään pelkkä tausta.
import { t } from './kieli';
import * as maplibregl from 'maplibre-gl';
import type { GeoJSONSource, StyleSpecification } from 'maplibre-gl';
import type * as GeoJSON from 'geojson';
import 'maplibre-gl/dist/maplibre-gl.css';
import workerUrl from 'maplibre-gl/dist/maplibre-gl-worker.mjs?worker&url';
import { layers, namedFlavor } from '@protomaps/basemaps';
import { Protocol } from 'pmtiles';
import { segmentCoordinates, SPEED_STEPS_KMH, type CompactNetwork, type Mode } from '../src/index';

export interface SpeedLine {
  startNode: string;
  endNode: string;
  mode: Mode;
  speedKmh: number;
  count?: number;
}

/**
 * Yhteinen nopeusasteikko kaikille kulkutaville: turbo-paletti logaritmisena
 * 3–140 km/h, päätös 4.12.2026, kayttotapaukset.md, osio Päätetyt valinnat. Askeleet ovat selitteen merkit, jotka ovat
 * myös jakson nopeusluokat (SPEED_STEPS_KMH tiedostossa src/jakso.ts), ja väri
 * liukuu niiden välillä. Värit on laskettu d3-scale-chromaticin turbosta
 * väliltä 0,05–0,95, jotta ääripäät eivät ole liian tummia. Värit ovat
 * askelten järjestyksessä.
 */
const SPEED_COLORS = [
  '#463699', '#2ca5f1', '#25cdd0', '#3ff293', '#5efc74', '#7dfd5e', '#b9f140', '#d7e135',
  '#fabf29', '#ff9e22', '#ff811d', '#fb6719', '#ed5215', '#cd310d', '#b11b06', '#9d1000',
];
export const SPEED_SCALE: { kmh: number; color: string }[] = SPEED_STEPS_KMH.map((kmh, i) => ({ kmh, color: SPEED_COLORS[i] }));
const LOG_MIN = Math.log(SPEED_SCALE[0].kmh);
const LOG_MAX = Math.log(SPEED_SCALE[SPEED_SCALE.length - 1].kmh);
/** Askeleen kohta selitepalkilla prosentteina. */
export const scalePosition = (kmh: number) => ((Math.log(kmh) - LOG_MIN) / (LOG_MAX - LOG_MIN)) * 100;

/** Kulkutavan viivatyyli: kävely pisteinä, juoksu katkoviivana, pyöräily viiva-pisteenä, autoilu yhtenäisenä. */
export const MODE_STYLE: Record<Mode, { dash?: number[]; round?: boolean }> = {
  // Kävely: pyöreät pisteet, joiden väli on yhtä pitkä kuin pisteen halkaisija.
  // Nollan pituinen viiva pyöreällä päällä piirtyy viivan levyiseksi pisteeksi,
  // joten jakso 2 viivan leveyttä jättää pisteiden väliin yhden leveyden.
  walk: { dash: [0, 2], round: true },
  // Juoksu: katkoviiva tasapäisellä päällä.
  running: { dash: [2, 1.2] },
  // Pyöräily: viiva-piste. Nollan pituinen viiva pyöreällä päällä piirtyy pisteeksi.
  bicycle: { dash: [3, 1.5, 0, 1.5], round: true },
  car: {},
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

// Kartan alkunäkymä MapLibren tyylin juuritason kentissä center ja zoom.
const CENTER: [number, number] = [24.94, 60.17];
const ZOOM = 13;

export async function createMap(container: HTMLElement) {
  const protocol = new Protocol();
  maplibregl.addProtocol('pmtiles', protocol.tile);
  maplibregl.setWorkerUrl(workerUrl);
  const hasBase = await isPmtiles('kartta.pmtiles');
  const style: StyleSpecification = hasBase
    ? {
        version: 8,
        center: CENTER,
        zoom: ZOOM,
        sources: { protomaps: { type: 'vector', url: `pmtiles://${location.origin}/kartta.pmtiles`, attribution: '© OpenStreetMap' } },
        layers: layers('protomaps', namedFlavor('black'), { lang: 'fi' }).filter((l) => l.type !== 'symbol'),
      }
    : { version: 8, center: CENTER, zoom: ZOOM, sources: {}, layers: [{ id: 'tausta', type: 'background', paint: { 'background-color': '#0a0a0a' } }] };

  const map = new maplibregl.Map({ container, style, attributionControl: false });
  // Attribuutio vasempaan yläkulmaan, jotta alaosan ohjaimet eivät peitä sitä.
  map.addControl(new maplibregl.AttributionControl({ compact: true }), 'top-left');
  let bounds: maplibregl.LngLatBounds | null = null;
  // Alaosan selite ja ohjaimet peittävät kartan alareunaa.
  const fit = () => {
    if (bounds) map.fitBounds(bounds, { padding: { top: 40, left: 40, right: 40, bottom: 260 }, maxZoom: 16, duration: 0 });
  };
  // Keskityspainike sovittaa kartan omiin segmentteihin.
  map.addControl(
    {
      onAdd() {
        const div = document.createElement('div');
        div.className = 'maplibregl-ctrl maplibregl-ctrl-group';
        const b = document.createElement('button');
        b.type = 'button';
        b.className = 'keskita';
        b.setAttribute('aria-label', t('kartta.omatSegmentit'));
        b.title = t('kartta.omatSegmentit');
        b.dataset.i18nAria = b.dataset.i18nTitle = 'kartta.omatSegmentit';
        b.textContent = '⌖';
        b.addEventListener('click', fit);
        div.append(b);
        return div;
      },
      onRemove() {},
    },
    'top-right',
  );
  // Oman sijainnin painike: MapLibren GeolocateControl.
  map.addControl(new maplibregl.GeolocateControl({ positionOptions: { enableHighAccuracy: true }, trackUserLocation: true }), 'top-right');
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
        // Väri liukuu logaritmisesti askelten välillä. Alle 3 ja yli 140 km/h saavat ääripään värin.
        'line-color': [
          'interpolate', ['linear'], ['ln', ['max', 0.1, ['get', 'speedKmh']]],
          ...SPEED_SCALE.flatMap((s) => [Math.log(s.kmh), s.color]),
        ] as never,
        ...(style.dash ? { 'line-dasharray': style.dash } : {}),
      },
    });
  }

  // Valittujen postinumeroalueiden reunat, issue 29. Valitsematonta aluetta ei merkitä. Päätös 5.12.2026.
  map.addSource('postinumeroalueet', {
    type: 'geojson',
    data: { type: 'FeatureCollection', features: [] },
    attribution: 'Postinumeroalueet © Tilastokeskus, CC BY 4.0',
  });
  map.addLayer(
    { id: 'postinumeroalueet', type: 'line', source: 'postinumeroalueet', paint: { 'line-color': '#ffffff', 'line-width': 1.5, 'line-opacity': 0.7 } },
    'nopeudet-walk',
  );

  return {
    hasBase,
    /** Piirtää valittujen alueiden reunat ja kohdistaa kartan niihin. */
    showAlueet(features: GeoJSON.Feature[], bbox: [number, number, number, number] | null) {
      (map.getSource('postinumeroalueet') as GeoJSONSource).setData({ type: 'FeatureCollection', features });
      if (bbox) map.fitBounds(bbox, { padding: { top: 40, left: 40, right: 40, bottom: 260 }, duration: 0 });
    },
    center(): [number, number] {
      const c = map.getCenter();
      return [c.lng, c.lat];
    },
    show(lines: SpeedLine[], network: CompactNetwork) {
      const features = lines.flatMap((l) => {
        const coordinates = segmentCoordinates(network, l.startNode, l.endNode, l.mode);
        return coordinates
          ? [{ type: 'Feature' as const, geometry: { type: 'LineString' as const, coordinates }, properties: { speedKmh: l.speedKmh, mode: l.mode } }]
          : [];
      });
      (map.getSource('nopeudet') as GeoJSONSource).setData({ type: 'FeatureCollection', features });
      const coords = features.flatMap((f) => f.geometry.coordinates);
      bounds = null;
      if (coords.length) {
        bounds = new maplibregl.LngLatBounds(coords[0] as [number, number], coords[0] as [number, number]);
        for (const c of coords) bounds.extend(c as [number, number]);
        fit();
      }
    },
  };
}
