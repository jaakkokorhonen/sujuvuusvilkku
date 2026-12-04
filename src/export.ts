// Käyttötapaus 5. Vienti yleisiin karttamuotoihin: GPX matkoille ja GeoJSON
// sujuvuuskartalle. Käyttäjä hyväksyi muodot 4.12.2026.
import type { Fix, FluencyEntry, Graph, Mode } from './types';

const esc = (s: string) => s.replace(/[<>&"']/g, (c) => `&#${c.charCodeAt(0)};`);
const iso = (t: number) => new Date(t).toISOString();

export function toGpx(journeys: { id: string; fixes: Fix[] }[]): string {
  const tracks = journeys
    .filter((j) => j.fixes.length > 0)
    .map((j) => {
      const pts = [...j.fixes]
        .sort((a, b) => a.t - b.t)
        .map((f) => `      <trkpt lat="${f.lat.toFixed(7)}" lon="${f.lon.toFixed(7)}"><time>${iso(f.t)}</time></trkpt>`)
        .join('\n');
      return `  <trk>\n    <name>${esc(j.id)}</name>\n    <trkseg>\n${pts}\n    </trkseg>\n  </trk>`;
    })
    .join('\n');
  return `<?xml version="1.0" encoding="UTF-8"?>\n<gpx version="1.1" creator="sujuvuusvilkku" xmlns="http://www.topografix.com/GPX/1/1">\n${tracks}\n</gpx>\n`;
}

/** Yksi viiva jokaista sujuvuuskartan OSM-tietä ja kulkutapaa kohti. Nopeus km/h. */
export function toGeoJson(byMode: Partial<Record<Mode, Map<string, FluencyEntry>>>, graph: Graph): string {
  const ways = new Map(graph.ways.map((w) => [w.id, w]));
  const features = (Object.entries(byMode) as [Mode, Map<string, FluencyEntry>][]).flatMap(([mode, fluency]) =>
    [...fluency]
      .filter(([id]) => ways.has(id))
      .map(([id, e]) => ({
        type: 'Feature',
        geometry: { type: 'LineString', coordinates: ways.get(id)!.nodes.map((n) => graph.nodes[n]) },
        properties: { wayId: id, mode, speedKmh: Math.round(e.meanSpeedMps * 36) / 10, count: e.count },
      })),
  );
  return JSON.stringify({ type: 'FeatureCollection', features });
}
