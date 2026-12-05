#!/usr/bin/env node
// Rakentaa sovelluksen mukana tulevan OSM-tieverkon SQLite-tiedostoksi
// public/assets/databases/tieverkkoSQLite.db. Sovellus lukee koko tieverkon
// muistiin käynnistyessään. Tiet pilkotaan segmenteiksi, ja tiedostoon
// tallennetaan vain taulut meta ja segment. Segmentillä on alku- ja loppusolmun
// OSM-tunniste ja geometria. Välisolmujen tunnisteita ei tallenneta. Tietomalli:
// tietomalli.md, "Solmu" ja "Segmentti tieverkossa".
//
// Ajetaan kehityskoneella tai julkaisun rakennuksessa, ei puhelimessa. Alue
// kulkee Overpass-rajapintaan, mutta käyttäjien sijainnit eivät.
//
// Käyttö:
//   node scripts/build-network.mjs --pbf finland-latest.osm.pbf
//       Oletusalue: Helsinki, Espoo, Vantaa ja Kemiönsaari (käyttäjän päätös 4.12.2026).
//   node scripts/build-network.mjs --pbf finland-latest.osm.pbf --relations 34914,36097
//       OSM-relaatiot, joiden rajojen sisältä tiet otetaan.
//   node scripts/build-network.mjs --bbox 60.13,24.80,60.30,25.20
//   node scripts/build-network.mjs --from-json tiedosto.json   Aiemmin haettu Overpass-vastaus
//   Geofabrikin Suomi-ote rajataan kuntien rajoihin osmium-työkalulla.
//   Overpass ei jaksanut palauttaa suurta aluetta, joten --pbf on suositeltu tapa.
import { execFileSync } from 'node:child_process';
import { createReadStream } from 'node:fs';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { DatabaseSync } from 'node:sqlite';

/**
 * Oletusalueen kuntien OSM-relaatiot. Käyttäjä rajasi 4.12.2026: "rajaa vain
 * helsinki, espoo, vantaa, kemiönsaari", koska koko Uudenmaan tieverkko oli liian iso.
 */
const DEFAULT_RELATIONS = {
  Helsinki: [34914],
  Espoo: [36097],
  Vantaa: [34920],
  // Kemiönsaaren oma raja 2373192 ei muodosta suljettua aluetta OSM-datassa
  // 3.12.2026, joten käytetään sen neljää entistä kuntaa: Västanfjärd, Kemiö,
  // Dragsfjärd ja Hiittinen.
  Kemiönsaari: [20579739, 20579740, 20579742, 20579743],
};
/** Overpassia varten: Uudenmaan maakunnan relaatio 37355 aluetunnuksena. */
const UUSIMAA_AREA = '3600037355';
/** Tiet, joilla ei liikuta millään kulkutavalla. */
const EXCLUDE = 'construction|proposed|abandoned|razed|bus_guideway|raceway|elevator|platform|corridor|escape|emergency_bay|rest_area|services';
const OUT = 'public/assets/databases/tieverkkoSQLite.db';

const args = process.argv.slice(2);
const opt = (name) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : undefined;
};

const ENDPOINTS = (process.env.OVERPASS_URL ?? 'https://overpass-api.de/api/interpreter,https://overpass.kumi.systems/api/interpreter,https://overpass.private.coffee/api/interpreter').split(',');
/** Uudenmaan rajaava suorakulmio, jaetaan ruutuihin. Aluesuodatin rajaa tulokset maakuntaan. */
const UUSIMAA_BBOX = [59.75, 23.35, 60.95, 26.55];
const TILE_LAT = 0.3;
const TILE_LON = 0.4;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function overpass(query) {
  let last;
  for (let attempt = 0; attempt < 6; attempt++) {
    const url = ENDPOINTS[attempt % ENDPOINTS.length];
    try {
      const res = await fetch(url, { method: 'POST', body: new URLSearchParams({ data: query }), headers: { 'User-Agent': 'sujuvuusvilkku-build' } });
      if (res.ok) return await res.json();
      last = new Error(`${url} vastasi ${res.status}`);
    } catch (e) {
      last = e;
    }
    console.error(`  ${last.message}, yritetään uudelleen`);
    await sleep(5000 * (attempt + 1));
  }
  throw last;
}

async function fetchOverpass() {
  const filter = `["highway"]["highway"!~"^(${EXCLUDE})$"]["access"!~"^(private|no)$"]`;
  const bboxArg = opt('--bbox');
  const area = bboxArg ? null : opt('--area') ?? UUSIMAA_AREA;
  const [s0, w0, n0, e0] = bboxArg ? bboxArg.split(',').map(Number) : UUSIMAA_BBOX;
  const tiles = [];
  for (let s = s0; s < n0; s += TILE_LAT) for (let w = w0; w < e0; w += TILE_LON) tiles.push([s, w, Math.min(s + TILE_LAT, n0), Math.min(w + TILE_LON, e0)]);
  const elements = new Map();
  let osmBase;
  for (const [i, t] of tiles.entries()) {
    const box = t.map((v) => v.toFixed(4)).join(',');
    const query = area
      ? `[out:json][timeout:300];area(${area})->.a;way${filter}(area.a)(${box});(._;>;);out body;`
      : `[out:json][timeout:300];way${filter}(${box});(._;>;);out body;`;
    console.error(`Ruutu ${i + 1}/${tiles.length} (${box})`);
    const data = await overpass(query);
    osmBase ??= data.osm3s?.timestamp_osm_base;
    for (const el of data.elements) elements.set(`${el.type}${el.id}`, el);
    await sleep(2000);
  }
  const merged = { osm3s: { timestamp_osm_base: osmBase }, elements: [...elements.values()] };
  if (opt('--save-json')) await writeFile(opt('--save-json'), JSON.stringify(merged));
  return merged;
}

/** OPL-muodon merkkijonon koodatut merkit ovat muotoa %heksa%. */
const unOpl = (s) => s.replace(/%([0-9a-fA-F]+)%/g, (_, h) => String.fromCodePoint(parseInt(h, 16)));

async function readPbf(file) {
  const dir = await mkdtemp(join(tmpdir(), 'sujuvuusvilkku-'));
  const run = (...a) => execFileSync('osmium', a, { stdio: ['ignore', 'ignore', 'inherit'] });
  const relations = opt('--relations')?.split(',').map(Number) ?? Object.values(DEFAULT_RELATIONS).flat();
  console.error(`Rajataan alue relaatioiden ${relations.join(', ')} mukaan osmiumilla…`);
  run('getid', '-r', '-O', '-o', join(dir, 'raja.osm.pbf'), file, ...relations.map((r) => `r${r}`));
  // getid -r hakee rekursiivisesti myös jäsenrelaatiot, kuten kuntien
  // kaupunginosat (subarea). Ne ovat päällekkäin kuntarajan kanssa, ja
  // osmium-extract(1) sanoo päällekkäisistä monikulmioista "the result is
  // undefined", mikä jätti alueelle aukkoja. Siksi monikulmioiksi viedään vain
  // pyydetyt relaatiot, ja ne yhdistetään yhdeksi MultiPolygoniksi, koska
  // GeoJSON-tiedostosta extract lukee vain ensimmäisen Featuren.
  run('export', '-O', '-f', 'geojsonseq', '-a', 'type,id', '--geometry-types=polygon', '-o', join(dir, 'raja.geojsonseq'), join(dir, 'raja.osm.pbf'));
  const wanted = new Set(relations);
  const polygons = (await readFile(join(dir, 'raja.geojsonseq'), 'utf8'))
    .split('\n')
    .filter(Boolean)
    .map((l) => JSON.parse(l.replace(/^\x1e/, '')))
    .filter((f) => f.properties['@type'] === 'relation' && wanted.has(Number(f.properties['@id'])));
  if (polygons.length !== wanted.size) throw new Error(`Rajamonikulmioita ${polygons.length}, relaatioita ${wanted.size}`);
  const coordinates = polygons.flatMap((f) => (f.geometry.type === 'Polygon' ? [f.geometry.coordinates] : f.geometry.coordinates));
  await writeFile(join(dir, 'raja.geojson'), JSON.stringify({ type: 'Feature', properties: {}, geometry: { type: 'MultiPolygon', coordinates } }));
  run('tags-filter', '-O', '-o', join(dir, 'tiet-suomi.osm.pbf'), file, 'w/highway');
  run('extract', '-s', 'smart', '-O', '-p', join(dir, 'raja.geojson'), '-o', join(dir, 'tiet.osm.pbf'), join(dir, 'tiet-suomi.osm.pbf'));
  run('cat', '-O', '-f', 'opl', '-o', join(dir, 'tiet.opl'), join(dir, 'tiet.osm.pbf'));
  const osmBase = execFileSync('osmium', ['fileinfo', '-g', 'header.option.osmosis_replication_timestamp', file]).toString().trim();
  const elements = [];
  const lines = createInterface({ input: createReadStream(join(dir, 'tiet.opl')), crlfDelay: Infinity });
  for await (const line of lines) {
    const fields = line.split(' ');
    const id = Number(fields[0].slice(1));
    const get = (c) => fields.find((f) => f[0] === c)?.slice(1) ?? '';
    if (line[0] === 'n') {
      elements.push({ type: 'node', id, lon: Number(get('x')), lat: Number(get('y')) });
    } else if (line[0] === 'w') {
      const tags = Object.fromEntries(get('T').split(',').filter(Boolean).map((kv) => kv.split('=').map(unOpl)));
      const highway = tags.highway ?? '';
      if (new RegExp(`^(${EXCLUDE})$`).test(highway) || /^(private|no)$/.test(tags.access ?? '')) continue;
      elements.push({ type: 'way', id, tags, nodes: get('N').split(',').filter(Boolean).map((n) => Number(n.slice(1))) });
    }
  }
  await rm(dir, { recursive: true, force: true });
  return { osm3s: { timestamp_osm_base: osmBase || 'tuntematon' }, elements };
}

const data = opt('--pbf')
  ? await readPbf(opt('--pbf'))
  : opt('--from-json')
    ? JSON.parse(await readFile(opt('--from-json'), 'utf8'))
    : await fetchOverpass();

const nodes = new Map();
for (const el of data.elements) if (el.type === 'node') nodes.set(el.id, [el.lon, el.lat]);
const ways = data.elements.filter((el) => el.type === 'way' && el.nodes.filter((n) => nodes.has(n)).length >= 2);

/**
 * Pilkkomissääntö: tie katkaistaan jokaisessa solmussa, joka esiintyy
 * useammassa tiessä, eli risteyksessä, sekä tien päässä. Sama sääntö on
 * testien tieverkoille funktiossa fromGraph tiedostossa src/network.ts.
 */
const wayNodes = ways.map((w) => w.nodes.filter((n) => nodes.has(n)));
const uses = new Map();
for (const ids of wayNodes) for (const n of new Set(ids)) uses.set(n, (uses.get(n) ?? 0) + 1);
const segments = [];
for (const ids of wayNodes) {
  let current = [ids[0]];
  for (let k = 1; k < ids.length; k++) {
    current.push(ids[k]);
    if (k === ids.length - 1 || uses.get(ids[k]) > 1) {
      segments.push(current);
      current = [ids[k]];
    }
  }
}

/**
 * Renkaat ja silmukat: segmentti, jolla on samat päätesolmut kuin toisella
 * segmentillä, katkaistaan välisolmusta, joka on lähimpänä segmentin pituuden
 * puoliväliä. Silmukka eli segmentti, joka alkaa ja päättyy samaan solmuun,
 * katkaistaan kahdesta välisolmusta, jotka ovat lähimpänä pituuden kolmannesta
 * ja kahta kolmannesta, kolmeksi osaksi. Näin jokainen segmentti
 * yksilöityy alku- ja loppusolmullaan. Suorat kahden solmun segmentit jäävät
 * ennalleen, koska samojen solmujen välinen suora on sama viiva. Käyttäjä
 * 5.12.2026: "katkaise renkaat ja silmukat tieverkon rakennuksessa renkaan tai
 * silmukan puoliväliä lähimpänä olevasta nodesta". Käyttäjä 5.12.2026:
 * "Katkaistaanko silmukat kahdesta kohdasta?" "jep".
 */
const meters = (a, b) => {
  const [lon1, lat1] = nodes.get(a);
  const [lon2, lat2] = nodes.get(b);
  const k = Math.cos(((lat1 + lat2) / 2) * (Math.PI / 180));
  return Math.hypot((lon2 - lon1) * k, lat2 - lat1) * 111320;
};
const pairKey = (seg) => {
  const a = seg[0];
  const b = seg[seg.length - 1];
  return a < b ? `${a},${b}` : `${b},${a}`;
};
// Katkaisu voi tuottaa uuden saman solmuparin segmentin, esimerkiksi kun
// renkaan puolivälin solmu on toisen renkaan päätesolmu. Siksi kierroksia
// toistetaan, kunnes katkaistavaa ei enää ole.
let splitCount = 0;
for (let round = 0, splitBefore = -1; splitBefore !== splitCount; round++) {
splitBefore = splitCount;
const pairCount = new Map();
for (const seg of segments) pairCount.set(pairKey(seg), (pairCount.get(pairKey(seg)) ?? 0) + 1);
for (let i = segments.length - 1; i >= 0; i--) {
  const seg = segments[i];
  const loop = seg[0] === seg[seg.length - 1];
  if (seg.length < 3 || !(loop || pairCount.get(pairKey(seg)) > 1)) continue;
  const cum = [0];
  for (let k = 1; k < seg.length; k++) cum.push(cum[k - 1] + meters(seg[k - 1], seg[k]));
  const total = cum[cum.length - 1];
  const nearest = (target, from, to) => {
    let best = from;
    for (let k = from + 1; k <= to; k++) if (Math.abs(cum[k] - target) < Math.abs(cum[best] - target)) best = k;
    return best;
  };
  if (loop && seg.length >= 4) {
    // Kaksi eri välisolmua: ensimmäiselle jätetään tilaa toiselle.
    const b1 = nearest(total / 3, 1, seg.length - 3);
    const b2 = nearest((2 * total) / 3, b1 + 1, seg.length - 2);
    segments.splice(i, 1, seg.slice(0, b1 + 1), seg.slice(b1, b2 + 1), seg.slice(b2));
  } else {
    // AVOIN: kolmen solmun silmukassa on vain yksi välisolmu, joten se katkaistaan puolivälistä kahdeksi suoraksi.
    const best = nearest(total / 2, 1, seg.length - 2);
    segments.splice(i, 1, seg.slice(0, best + 1), seg.slice(best));
  }
  splitCount++;
}
}
console.error(`Renkaita ja silmukoita katkaistu: ${splitCount}`);

await mkdir('public/assets/databases', { recursive: true });
await rm(OUT, { force: true });
const db = new DatabaseSync(OUT);
db.exec(`
  PRAGMA journal_mode = OFF;
  PRAGMA synchronous = OFF;
  CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
  CREATE TABLE segment (start_node INTEGER NOT NULL, end_node INTEGER NOT NULL, geometry BLOB NOT NULL);
`);
const insSegment = db.prepare('INSERT INTO segment (start_node, end_node, geometry) VALUES (?, ?, ?)');

/**
 * Geometria: segmentin koordinaatit järjestyksessä little-endian Int32-pareina
 * (lon, lat) kiintopisteenä 1e-7 astetta. OSM tallentaa koordinaatit samalla
 * tarkkuudella: https://wiki.openstreetmap.org/wiki/Node#Structure
 */
const geometry = (seg) => {
  const buf = Buffer.alloc(seg.length * 8);
  seg.forEach((id, k) => {
    const [lon, lat] = nodes.get(id);
    buf.writeInt32LE(Math.round(lon * 1e7), k * 8);
    buf.writeInt32LE(Math.round(lat * 1e7), k * 8 + 4);
  });
  return buf;
};

db.exec('BEGIN');
for (const seg of segments) insSegment.run(seg[0], seg[seg.length - 1], geometry(seg));
const used = new Set(wayNodes.flat());
const insMeta = db.prepare('INSERT INTO meta (key, value) VALUES (?, ?)');
insMeta.run('osm_base', data.osm3s?.timestamp_osm_base ?? 'tuntematon');
insMeta.run('area', opt('--pbf') ? `relaatiot ${opt('--relations') ?? Object.values(DEFAULT_RELATIONS).flat().join(',')}` : opt('--bbox') ?? opt('--area') ?? UUSIMAA_AREA);
insMeta.run('attribution', '© OpenStreetMapin tekijät, ODbL');
db.exec('COMMIT');
db.exec('VACUUM');
db.close();

const { size } = await import('node:fs').then((fs) => fs.promises.stat(OUT));
console.error(`Valmis: ${ways.length} tietä, ${segments.length} segmenttiä, ${used.size} solmua, ${(size / 1e6).toFixed(1)} Mt tiedostossa ${OUT}`);
