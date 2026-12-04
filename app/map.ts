// Kartta. Pohjakartta tulee sovelluksen mukana olevasta PMTiles-paketista
// public/kartta.pmtiles. Jos pakettia ei ole, näytetään pelkkä tausta.
import * as maplibregl from 'maplibre-gl';
import type { GeoJSONSource, StyleSpecification } from 'maplibre-gl';
import 'maplibre-gl/dist/maplibre-gl.css';
import workerUrl from 'maplibre-gl/dist/maplibre-gl-worker.mjs?worker&url';
import { layers, namedFlavor } from '@protomaps/basemaps';
import { Protocol } from 'pmtiles';
import type { Graph } from '../src/index';

export interface SpeedLine {
  wayId: string;
  speedKmh: number;
  count?: number;
}

/** Värit nopeusluokittain, km/h. */
export const SPEED_CLASSES: { max: number; color: string; label: string }[] = [
  { max: 10, color: '#d7301f', label: 'alle 10' },
  { max: 15, color: '#fc8d59', label: '10–15' },
  { max: 20, color: '#91cf60', label: '15–20' },
  { max: Infinity, color: '#1a9850', label: 'yli 20' },
];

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

  const step: (string | number)[] = [];
  SPEED_CLASSES.forEach((c, i) => {
    if (i === 0) step.push(c.color);
    else step.push(SPEED_CLASSES[i - 1].max, c.color);
  });
  map.addSource('nopeudet', { type: 'geojson', data: { type: 'FeatureCollection', features: [] } });
  map.addLayer({
    id: 'nopeudet',
    type: 'line',
    source: 'nopeudet',
    layout: { 'line-cap': 'round', 'line-join': 'round' },
    paint: { 'line-width': 5, 'line-color': ['step', ['get', 'speedKmh'], ...step] as never },
  });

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
          properties: { speedKmh: l.speedKmh },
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
