// Tuottaa tiedoston vertailu.json alkuperäisellä kulku.js:llä. Ajo:
//   node test/kulku/generoi-vertailu.mjs <hakemisto>
// <hakemisto> sisältää alkuperäisen kulku.js:n src/-tiedostot ES-moduuleina
// (suhteellisiin tuonteihin lisätty .js), test/helpers.js:n, kansion src_fixed/,
// jossa on src/ ja vain kaksi nimettyä bugikorjausta linestring_traverser.js:ssä,
// sekä node_modules-riippuvuudet lodash@3.10.1, turf-bezier@1, turf-distance@1,
// turf-explode@1, turf-linestring@1, turf-point@2, turf-point-on-line@1 ja should@6.
// Syötteinä ovat alkuperäisen repon testiaineisto (Alppipuiston lenkki) ja
// sovelluksen testijälki ilman kohinaa.
import { writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const dir = process.argv[2];
if (!dir) throw new Error('Anna alkuperäisen kulku.js:n hakemisto.');
const imp = (p) => import(join(dir, p));

const { fakeRealisticMobilityData } = await imp('test/helpers.js');
const util = await imp('src/util.js');
const { padToSymmetry } = await imp('src/padder.js');
const { createSmoother } = await imp('src/smoother.js');
const { createNodePassingEstimator } = await imp('src/node_passing.js');
const { createJourneyWatcher } = await imp('src/journey_watcher.js');
const { createItineraryWatcher } = await imp('src/itinerary_watcher.js');
const { isFix } = await imp('src/fix.js');
const { isLineString } = await imp('src/linestring.js');
const { createLineStringTraverser } = await imp('src_fixed/linestring_traverser.js');
const { createSegmentAnalyst } = await imp('src_fixed/segment_analyst.js');
const { default: bezier } = await import(join(dir, 'node_modules/turf-bezier/index.js'));
const { default: pointOnLine } = await import(join(dir, 'node_modules/turf-point-on-line/index.js'));

const data = fakeRealisticMobilityData();
const fixes = data.fixes;
const line = data.itineraryFeature;
const ms = (d) => (d instanceof Date ? d.getTime() : d);
const passed = (r) => r.map((p) => ({ node: p.node.geometry.coordinates, timestamp: ms(p.timestamp) }));
const pointOf = (c) => ({ type: 'Feature', geometry: { type: 'Point', coordinates: c }, properties: {} });
const fixOf = (c, t) => ({ type: 'Feature', geometry: { type: 'Point', coordinates: c }, properties: { timestamp: new Date(t) } });

// Sovelluksen testijälki: 18 km/h kotipiha, sitten 20, 8 ja 15 km/h kilometri kerrallaan, piste sekunnissa.
const LAT0 = 60.17;
const LON0 = 24.94;
const MLAT = 110540;
const MLON = 111320 * Math.cos((LAT0 * Math.PI) / 180);
const ll = ([x, y]) => [LON0 + x / MLON, LAT0 + y / MLAT];
const appTrack = [];
{
  let xy = [0, -80];
  let t = 0;
  appTrack.push([ll(xy), t]);
  for (const [target, kmh] of [[[0, 0], 18], [[1000, 0], 20], [[2000, 0], 8], [[3000, 0], 15], [[3000, 80], 10]]) {
    const d = Math.hypot(target[0] - xy[0], target[1] - xy[1]);
    const secs = Math.max(1, Math.round(d / (kmh / 3.6)));
    for (let i = 1; i <= secs; i++) {
      const f = i / secs;
      appTrack.push([ll([xy[0] + f * (target[0] - xy[0]), xy[1] + f * (target[1] - xy[1])]), t + i * 1000]);
    }
    xy = target;
    t += secs * 1000;
  }
}
const appLine = { type: 'Feature', geometry: { type: 'LineString', coordinates: [[0, 0], [1000, 0], [2000, 0], [3000, 0]].map(ll) }, properties: {} };
const appFixes = appTrack.map(([c, t]) => fixOf(c, t));

const out = { input: { fixes: fixes.map((f) => [f.geometry.coordinates, ms(f.properties.timestamp)]), line: line.geometry.coordinates, appFixes: appTrack, appLine: appLine.geometry.coordinates } };

out.distance = fixes.slice(1).map((f, i) => util.calculateDistanceInMeters(fixes[i], f));
const ts = data.fixTimestamps;
out.windows = [10, 50, 100].map((w) => ts.map((c) => [util.findFirstIndexWithinWindow(w, ts, c), util.findFirstIndexAfterWindow(w, ts, c)]));
out.timeSince = util.calculateTimeSinceReferenceInSeconds(ts, 7);

const padCases = [];
for (let n = 0; n <= 6; n++) for (let i = 0; i < Math.max(n, 1); i++) {
  const d = Array.from({ length: n }, (_, k) => 10 + 3 * k * k);
  const td = Array.from({ length: n }, (_, k) => 2.5 * k - 4 + (k % 2) * 0.7);
  padCases.push({ index: i, distances: d.slice(), timeDifferences: td.slice(), result: padToSymmetry(i, d, td), timeDifferencesAfter: td });
}
out.padder = padCases;

const smootherRun = (node, f, w = 50) => {
  const smooth = createSmoother(w);
  const estimate = createNodePassingEstimator();
  return f.map((fix) => {
    const s = smooth(util.calculateDistanceInMeters(node, fix), fix.properties.timestamp);
    const p = estimate(s);
    return { smoothed: s.map((x) => [x.distance, ms(x.timestamp)]), passing: p ? ms(p) : p };
  });
};
out.smoother = {
  node0: smootherRun(pointOf(line.geometry.coordinates[0]), fixes),
  node10: smootherRun(pointOf(line.geometry.coordinates[10]), fixes),
  node10w20: smootherRun(pointOf(line.geometry.coordinates[10]), fixes, 20),
  appJ0: smootherRun(pointOf(appLine.geometry.coordinates[0]), appFixes),
  appJ1: smootherRun(pointOf(appLine.geometry.coordinates[1]), appFixes),
};

out.bezier = [line, appLine].map((l) => bezier(l).geometry.coordinates);
out.pointOnLine = fixes.map((f) => pointOnLine(line, f).geometry.coordinates);

out.traverser = (() => {
  const t = createLineStringTraverser(line);
  return fixes.map((f) => passed(t(f)));
})();
out.appTraverser = (() => {
  const t = createLineStringTraverser(appLine);
  return appFixes.map((f) => passed(t(f)));
})();
const analystRun = (l, f) => {
  const a = createSegmentAnalyst(l);
  return f.map((fix) => a(fix).map((s) => ({ start: passed([s.start])[0], end: passed([s.end])[0], averageSpeed: s.averageSpeed })));
};
out.analyst = analystRun(line, fixes);
out.appAnalyst = analystRun(appLine, appFixes);

out.journey = {
  r10d100: fixes.map(createJourneyWatcher(10, 100)),
  defaults: fixes.map(createJourneyWatcher()),
  app: appFixes.map(createJourneyWatcher()),
};
const reversed = { type: 'Feature', geometry: { type: 'LineString', coordinates: line.geometry.coordinates.slice(0, 5) }, properties: {} };
out.itinerary = {
  defaults: fixes.map(createItineraryWatcher(line)),
  partial: fixes.map(createItineraryWatcher(reversed)),
  small: fixes.map(createItineraryWatcher(reversed, 0.05, 2)),
  app: appFixes.map(createItineraryWatcher(appLine, 0.01)),
};
out.validity = {
  isFix: [fixes[0], null, {}, pointOf([0, 0]), fixOf([0, 0], 5)].map(isFix),
  isLineString: [line, null, { type: 'Feature', geometry: { type: 'LineString', coordinates: [] }, properties: {} }, { ...line, properties: null }].map(isLineString),
};

writeFileSync(join(dirname(fileURLToPath(import.meta.url)), 'vertailu.json'), JSON.stringify(out));
console.log('vertailu.json kirjoitettu');
