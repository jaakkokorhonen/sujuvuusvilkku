// Kartta. Pohjakartta tulee ladattujen postinumeroalueiden PMTiles-paketeista,
// issue 29, jotka luetaan muistiin, joten kartta ei hae mitään verkosta.
// Jokainen alue on oma lähteensä. Tekstitasot suodatetaan pois, joten kirjasimia
// ei tarvita. Alueen ulkopuolella näkyy pelkkä tausta.
import { t } from './kieli';
import * as maplibregl from 'maplibre-gl';
import type { GeoJSONSource, StyleSpecification } from 'maplibre-gl';
import type * as GeoJSON from 'geojson';
import 'maplibre-gl/dist/maplibre-gl.css';
import workerUrl from 'maplibre-gl/dist/maplibre-gl-worker.mjs?worker&url';
import { layers, namedFlavor } from '@protomaps/basemaps';
import { PMTiles, Protocol } from 'pmtiles';
import { pointOnFeature } from '@turf/point-on-feature';
import { segmentCoordinates, SPEED_STEPS_KMH, type CompactNetwork, type Mode } from '../src/index';

interface SpeedLine {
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
 * askelten järjestyksessä käänteisenä: hidas on punainen ja nopea violetti,
 * päätös 6.12.2026.
 */
const SPEED_COLORS = [
  '#9d1000', '#b11b06', '#cd310d', '#ed5215', '#fb6719', '#ff811d', '#ff9e22', '#fabf29',
  '#d7e135', '#b9f140', '#7dfd5e', '#5efc74', '#3ff293', '#25cdd0', '#2ca5f1', '#463699',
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

/** PMTiles-paketti muistista: alueen tiedosto on luettu kokonaan, joten tavualueet otetaan taulukosta. */
const memorySource = (key: string, bytes: Uint8Array) => ({
  getKey: () => key,
  getBytes: async (offset: number, length: number) => ({ data: bytes.slice(offset, offset + length).buffer }),
});

const BASE_LAYERS = layers('pohja', namedFlavor('black'), { lang: 'fi' }).filter((l) => l.type !== 'symbol' && l.type !== 'background');

// Kartan alkunäkymä MapLibren tyylin juuritason kentissä center ja zoom.
const CENTER: [number, number] = [24.94, 60.17];
const ZOOM = 13;

export async function createMap(container: HTMLElement) {
  const protocol = new Protocol();
  maplibregl.addProtocol('pmtiles', protocol.tile);
  maplibregl.setWorkerUrl(workerUrl);
  const style: StyleSpecification = {
    version: 8,
    center: CENTER,
    zoom: ZOOM,
    sources: {},
    layers: [{ id: 'tausta', type: 'background', paint: { 'background-color': '#0a0a0a' } }],
  };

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
    // Lähdemaininnat kiinteänä listana julkaistuista lähteistä. Tieverkkotiedoston meta-rivejä ei lueta, koska
    // niissä on rivit mml ja helsinki myös alueilla, joita aineisto ei koske, issue 53.
    attribution: [
      'Tieverkko: Source: Fintraffic, Digiroad, digitraffic.fi, CC BY 4.0',
      'Helsingin kaupunki, CC BY 4.0',
      'Postinumeroalueet © Tilastokeskus, CC BY 4.0',
    ].join(' · '),
  });
  map.addLayer(
    { id: 'postinumeroalueet', type: 'line', source: 'postinumeroalueet', paint: { 'line-color': '#ffffff', 'line-width': 1.5, 'line-opacity': 0.7 } },
    'nopeudet-walk',
  );

  // Viennin aluevalinta: alueet, joilla on vietäviä segmenttejä. Pois jätetty alue himmennetään. Speksi
  // vienti-kayttajapolut.md, Tekninen suunnitelma kohta 5.
  map.addSource('vienti-alueet', { type: 'geojson', data: { type: 'FeatureCollection', features: [] } });
  map.addLayer(
    {
      id: 'vienti-alueet-tayte',
      type: 'fill',
      source: 'vienti-alueet',
      paint: { 'fill-color': '#000000', 'fill-opacity': ['case', ['get', 'valittu'], 0, 0.6] },
    },
    'nopeudet-walk',
  );
  map.addLayer(
    { id: 'vienti-alueet-reuna', type: 'line', source: 'vienti-alueet', paint: { 'line-color': '#ffffff', 'line-width': 1.5, 'line-opacity': ['case', ['get', 'valittu'], 0.9, 0.4] } },
    'nopeudet-walk',
  );
  let vientiKlikkaus: ((postinumero: string) => void) | null = null;
  map.on('click', 'vienti-alueet-tayte', (e) => {
    const n = e.features?.[0]?.properties?.posti_alue;
    if (vientiKlikkaus && typeof n === 'string') vientiKlikkaus(n);
  });

  let pohjat: string[] = [];
  let nimet: maplibregl.Marker[] = [];
  // Päällekkäinen nimi piilotetaan, jotta pienellä zoomilla nimet eivät mene toistensa päälle.
  // Ensimmäinen nimi jää näkyviin, kuten MapLibren tekstitasojen törmäystarkistuksessa.
  const piilotaPaallekkaiset = () => {
    const naytetyt: DOMRect[] = [];
    for (const m of nimet) {
      const el = m.getElement();
      el.style.visibility = 'visible';
      const r = el.getBoundingClientRect();
      const osuu = naytetyt.some((o) => r.left < o.right && r.right > o.left && r.top < o.bottom && r.bottom > o.top);
      if (osuu) el.style.visibility = 'hidden';
      else naytetyt.push(r);
    }
  };
  map.on('moveend', piilotaPaallekkaiset);
  return {
    /** Kartta itse, jotta katselin voi lisätä omat tasonsa samaan karttaan. */
    map,
    /** Piirtää ladattujen alueiden pohjakartat, jokainen omana lähteenään nopeusviivojen alle. */
    showPohjakartat(alueet: { postinumero: string; bytes: Uint8Array }[]) {
      for (const n of pohjat) {
        for (const l of BASE_LAYERS) if (map.getLayer(`${n}-${l.id}`)) map.removeLayer(`${n}-${l.id}`);
        map.removeSource(`pohja-${n}`);
      }
      pohjat = [];
      for (const { postinumero: n, bytes } of alueet) {
        const key = `alue-${n}`;
        // Protokolla pitää aluepaketit avaimen mukaan, ja sama alue korvaa aiemman paketin samalla avaimella.
        // Poistetun alueen paketti jää protokollaan sovelluksen sulkemiseen asti. Jokainen alue on oma lähteensä
        // tasoineen, koska aluepaketit ladataan ja päivitetään erikseen.
        protocol.add(new PMTiles(memorySource(key, bytes)));
        map.addSource(`pohja-${n}`, { type: 'vector', url: `pmtiles://${key}`, attribution: '© OpenStreetMapin tekijät, ODbL' });
        for (const l of BASE_LAYERS) map.addLayer({ ...l, id: `${n}-${l.id}`, source: `pohja-${n}` } as maplibregl.LayerSpecification, 'postinumeroalueet');
        pohjat.push(n);
      }
    },
    /** Piirtää valittujen alueiden reunat ja kohdistaa kartan niihin. */
    showAlueet(features: GeoJSON.Feature[], bbox: [number, number, number, number] | null) {
      (map.getSource('postinumeroalueet') as GeoJSONSource).setData({ type: 'FeatureCollection', features });
      // Alueen numero ja nimi valkoisella alueen sisällä. Käyttäjä 6.12.2026: "näihin
      // postinumeroaluieisiin voisi laittaa valkoisella alueen rajojen lisäksi alueen nimen ja numeron".
      // HTML-merkki, koska tyyli ei lataa kirjasimia tekstitasoille.
      for (const m of nimet) m.remove();
      nimet = features.map((f) => {
        const el = document.createElement('div');
        el.className = 'alue-nimi';
        const p = f.properties as { posti_alue: string; nimi: string };
        el.textContent = `${p.posti_alue} ${p.nimi}`;
        const [lon, lat] = pointOnFeature(f as GeoJSON.Feature<GeoJSON.Polygon | GeoJSON.MultiPolygon>).geometry.coordinates;
        return new maplibregl.Marker({ element: el }).setLngLat([lon, lat]).addTo(map);
      });
      piilotaPaallekkaiset();
      if (bbox) map.fitBounds(bbox, { padding: { top: 40, left: 40, right: 40, bottom: 260 }, duration: 0 });
    },
    /**
     * Viennin aluevalinta. Alueen klikkaus kutsuu onClick postinumerolla. null lopettaa vientitilan
     * ja palauttaa valittujen alueiden reunat näkyviin.
     */
    showVientiAlueet(alueet: { feature: GeoJSON.Feature; valittu: boolean }[] | null, onClick?: (postinumero: string) => void) {
      vientiKlikkaus = alueet ? (onClick ?? null) : null;
      map.setLayoutProperty('postinumeroalueet', 'visibility', alueet ? 'none' : 'visible');
      const features = (alueet ?? []).map(({ feature, valittu }) => ({ ...feature, properties: { ...feature.properties, valittu } }));
      (map.getSource('vienti-alueet') as GeoJSONSource).setData({ type: 'FeatureCollection', features });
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
      this.showViivat(features);
    },
    /** Piirtää valmiit viivat, joilla on ominaisuudet speedKmh ja mode, ja kohdistaa kartan niihin. */
    showViivat(features: { geometry: { coordinates: number[][] } }[]) {
      (map.getSource('nopeudet') as GeoJSONSource).setData({ type: 'FeatureCollection', features } as GeoJSON.FeatureCollection);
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
