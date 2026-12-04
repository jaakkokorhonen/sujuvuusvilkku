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

/** Nopeusluokkien värit hitaimmasta nopeimpaan. Väriasteikko on vielä päättämättä. */
export const CLASS_COLORS = ['#d7301f', '#fc8d59', '#91cf60', '#1a9850'];

/**
 * Luokkarajat km/h kulkutavoittain. Oletuksia tutkimuslähteistä: kävely
 * 1,0–1,4 m/s, pyöräily 15–20 km/h. Autoilun rajat ovat oletuksia, kunnes
 * nopeusrajoitus on tieverkossa.
 */
export const MODE_CLASSES: Record<Mode, number[]> = {
  foot: [3.6, 4.3, 5.0],
  bicycle: [10, 15, 20],
  car: [20, 30, 50],
};

/** Kulkutavan viivatyyli ja sivuttaissiirto, jotta saman tien kulkutavat näkyvät vierekkäin. */
export const MODE_STYLE: Record<Mode, { label: string; dash?: number[]; offset: number }> = {
  foot: { label: 'Kävely', dash: [0.6, 1.6], offset: -5 },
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
    const step: (string | number)[] = [CLASS_COLORS[0]];
    MODE_CLASSES[mode].forEach((limit, i) => step.push(limit, CLASS_COLORS[i + 1]));
    map.addLayer({
      id: `nopeudet-${mode}`,
      type: 'line',
      source: 'nopeudet',
      filter: ['==', ['get', 'mode'], mode],
      layout: { 'line-cap': style.dash ? 'butt' : 'round', 'line-join': 'round' },
      paint: {
        'line-width': 4,
        'line-offset': style.offset,
        'line-color': ['step', ['get', 'speedKmh'], ...step] as never,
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
