// Ajaa puhelimen GPS-jäljen kahden tieverkon läpi ja tulostaa ajetut segmentit kulkutavoittain.
// Ajo: node scripts/vertaa-gps.mts JALKI.json VANHA_KANSIO UUSI_KANSIO
//   JALKI.json   {"f": [[aikaleima_ms, lon, lat], ...]}, oikea ajo Gitean sessiorepossa, ei tässä repossa
//   *_KANSIO     postinumeroalueiden ALUE.db
// Alueet valitaan kuten sovellus: jokainen alue, jonka rajasta jäljen piste on enintään 1 km päässä
// (app/postinumerot.ts lahialueet). Alueet yhdistetään kuten app/network.ts merged.
// Tulostaa yhteenvedon ja segmentit, jotka ovat vain toisen verkon kulussa. Ei käytä kielimallia.
import { registerHooks } from 'node:module';
import { readFileSync, existsSync } from 'node:fs';
import { createRequire } from 'node:module';
registerHooks({
  resolve(spec, ctx, next) {
    try { return next(spec, ctx); } catch (e) {
      if (spec.startsWith('.') && !/\.[cm]?[jt]s$/.test(spec)) {
        try { return next(spec + '.ts', ctx); } catch { return next(spec + '/index.ts', ctx); }
      }
      throw e;
    }
  },
});
const [JALKI, VANHA, UUSI] = process.argv.slice(2);
if (!UUSI) { console.error('Ajo: node scripts/vertaa-gps.mts JALKI.json VANHA_KANSIO UUSI_KANSIO'); process.exit(2); }
const { fromSqlite } = await import('../src/index.ts');
const { createWayTraverser } = await import('../src/kulku/index.ts');
// Sama muunnos kuin src/session.ts toKulkuFix.
const toKulkuFix = (lon: number, lat: number, t: number) => ({ type: 'Feature', geometry: { type: 'Point', coordinates: [lon, lat] }, properties: { timestamp: new Date(t) } });
const { pointToPolygonDistance } = await import('@turf/point-to-polygon-distance');
const initSqlJs = createRequire(import.meta.url)('sql.js');
const SQL = await initSqlJs();
const REPO = new URL('..', import.meta.url).pathname;
const fixes: [number, number, number][] = JSON.parse(readFileSync(JALKI, 'utf8')).f;

// Sama valinta kuin app/postinumerot.ts lahialueet, 1 km kuten käyttötapaus Lähialueen automaattinen lataus.
const fc = JSON.parse(readFileSync(REPO + 'public/postinumerot.geojson', 'utf8'));
const alueet = new Set<string>();
const dLat = 1 / 111, dLon = 1 / (111 * Math.cos((60 * Math.PI) / 180));
for (const f of fc.features) {
  const n = f.properties.posti_alue;
  const g = f.geometry; const polys = g.type === 'Polygon' ? [g.coordinates] : g.coordinates;
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  for (const p of polys) for (const [x, y] of p[0]) { x0 = Math.min(x0, x); y0 = Math.min(y0, y); x1 = Math.max(x1, x); y1 = Math.max(y1, y); }
  for (let i = 0; i < fixes.length; i += 10) {
    const [, lon, lat] = fixes[i];
    if (lon < x0 - dLon || lon > x1 + dLon || lat < y0 - dLat || lat > y1 + dLat) continue;
    if (pointToPolygonDistance([lon, lat], f, { units: 'kilometers' }) <= 1) { alueet.add(n); break; }
  }
}

function verkko(kansio: string) {
  const puuttuu = [...alueet].filter((n) => !existsSync(`${kansio}/${n}.db`));
  if (puuttuu.length) console.error(`varoitus: ${kansio} puuttuu ${puuttuu.length} aluetta: ${puuttuu.join(' ')}`);
  if (puuttuu.length === alueet.size) { console.error(`virhe: kansiossa ${kansio} ei ole yhtään jäljen aluetta`); process.exit(1); }
  const dbs = [...alueet].filter((n) => existsSync(`${kansio}/${n}.db`)).map((n) => new SQL.Database(readFileSync(`${kansio}/${n}.db`)));
  const merged = { prepare(sql: string) {
    const seen = new Set<string>(); const sts = dbs.map((db: any) => db.prepare(sql)); let i = 0;
    return {
      step() { for (; i < sts.length; i++) while (sts[i].step()) { const r = sts[i].get(); const k = `${r[0]},${r[1]},${r[3]},${(r[2] as Uint8Array).join(',')}`; if (seen.has(k)) continue; seen.add(k); return true; } return false; },
      get: () => sts[i].get(), free: () => sts.forEach((s: any) => s.free()),
    };
  } };
  return { net: fromSqlite(merged as any), tiedostoja: dbs.length };
}

const tulos: Record<string, Record<string, string[]>> = {};
for (const [nimi, kansio] of [['vanha', VANHA], ['uusi', UUSI]] as const) {
  const { net, tiedostoja } = verkko(kansio);
  console.log(nimi, 'alueita', tiedostoja, '/', alueet.size, 'segmenttejä verkossa', net.segmentStart.length);
  tulos[nimi] = {};
  for (const mode of ['walk', 'bicycle', 'car'] as const) {
    const tr = createWayTraverser(net, mode); const out: string[] = [];
    let virheita = 0;
    for (const [t, lon, lat] of fixes) {
      try { for (const s of tr(toKulkuFix(lon, lat, t) as any)) out.push(`${s.start.node} ${s.end.node}`); }
      catch { virheita++; }  // src/kulku kaatuu yhden tasoitetun pisteen ohitusarvioon, E4-raportti
    }
    if (virheita) console.error(`${nimi} ${mode}: kulku kaatui ${virheita} pisteessä`);
    tulos[nimi][mode] = out;
  }
}
for (const mode of ['walk', 'bicycle', 'car']) {
  const v = new Set(tulos.vanha[mode]), u = new Set(tulos.uusi[mode]);
  const vainV = [...v].filter((s) => !u.has(s)), vainU = [...u].filter((s) => !v.has(s));
  console.log(`${mode}: vanha ${tulos.vanha[mode].length}, uusi ${tulos.uusi[mode].length}, vain vanhassa ${vainV.length}, vain uudessa ${vainU.length}`);
  for (const s of vainV) console.log('  vain vanhassa', s);
  for (const s of vainU) console.log('  vain uudessa', s);
}
