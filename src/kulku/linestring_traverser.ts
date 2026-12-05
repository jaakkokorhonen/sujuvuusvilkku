// kulku.js - Mobility data processing. Copyright (C) 2015 haphut <haphut@gmail.com>.
// TypeScript-siirto tiedostosta src/linestring_traverser.js. Lisenssi GNU AGPL 3 tai myöhempi,
// https://github.com/okffi/kulku.js.
import type { KulkuFix } from './fix';
import { isDate } from './lodash';
import { isLineString } from './linestring';
import { createNodePassingEstimator } from './node_passing';
import { createSmoother, type Smoothed } from './smoother';
import { explode, type LineStringFeature, type PointFeature } from './turf';
import { calculateDistanceInMeters, findFirstIndexWithinWindow } from './util';

// Viety, jotta sovellus voi syöttää uusille reiteille saman muistin. Arvot ovat alkuperäiset.
export const SMOOTHING_WINDOW_IN_SECONDS = 50;
// As memory only extends backwards, it's set to half a window.
export const FIX_MEMORY_IN_SECONDS = SMOOTHING_WINDOW_IN_SECONDS / 2;

export interface PassedNode {
  node: PointFeature;
  timestamp: Date;
}

const createDistanceFunction = (point: PointFeature) => {
  return (fix: KulkuFix) => calculateDistanceInMeters(point, fix);
};

const forgetOldFixes = (fixMemoryInSeconds: number, fixes: KulkuFix[], referenceTimestamp: Date): KulkuFix[] => {
  // Korjattu bugi: alkuperäinen luki _.property('timestamp'), joka on GeoJSON-
  // pisteessä aina undefined, joten mitään ei unohdettu. Aikaleima on
  // properties.timestamp.
  const timestamps = fixes.map((f) => f.properties.timestamp);
  // A window looks both ways from the reference but a memory only backwards.
  const fakeWindowInSeconds = 2 * fixMemoryInSeconds;
  const startIdx = findFirstIndexWithinWindow(fakeWindowInSeconds, timestamps, referenceTimestamp);
  return fixes.slice(startIdx);
};

const createNodeDistanceHandler = (distanceFunction: (fix: KulkuFix) => number, smoothingFunction: (d: number, t: Date) => Smoothed[]) => {
  const calculateSmoothedDistanceToNode = (fix: KulkuFix): Smoothed[] => {
    const distance = distanceFunction(fix);
    const timestamp = fix.properties.timestamp;
    return smoothingFunction(distance, timestamp);
  };
  return calculateSmoothedDistanceToNode;
};

const transformLineStringToPoints = (lineString: LineStringFeature<unknown>): PointFeature[] => {
  return explode(lineString).features;
};

const createNodeHandler = (lineString: LineStringFeature<unknown>, smoothingWindowInSeconds: number) => {
  const nodes = transformLineStringToPoints(lineString);
  const length = nodes.length;

  const createNodeTools = (index: number) => {
    // FIXME: ugly
    if (index >= length) {
      return null;
    }
    const node = nodes[index];
    const distanceFunction = createDistanceFunction(node);
    const smoothingFunction = createSmoother(smoothingWindowInSeconds);
    const calculateSmoothedDistanceToNode = createNodeDistanceHandler(distanceFunction, smoothingFunction);
    const estimatePassingTime = createNodePassingEstimator();
    return {
      node,
      calculateSmoothedDistanceToNode,
      estimatePassingTime,
    };
  };

  return createNodeTools;
};

export const createLineStringTraverser = (
  lineString: LineStringFeature<unknown>,
  smoothingWindowInSeconds = SMOOTHING_WINDOW_IN_SECONDS,
  fixMemoryInSeconds = FIX_MEMORY_IN_SECONDS,
) => {
  if (!isLineString(lineString)) {
    throw new Error('lineString must be a valid GeoJSON LineString.');
  }

  const nodeHandler = createNodeHandler(lineString, smoothingWindowInSeconds);
  let fixes: KulkuFix[] = [];
  let node: PointFeature | null = null;
  let smooth: ((fix: KulkuFix) => Smoothed[]) | null = null;
  let estimatePassingTime: ((smoothed: Smoothed[]) => Date | null) | null = null;
  let focusedIdx = 0;

  const prepareNextSegment = () => {
    const nodeTools = nodeHandler(focusedIdx);
    if (nodeTools) {
      node = nodeTools.node;
      smooth = nodeTools.calculateSmoothedDistanceToNode;
      estimatePassingTime = nodeTools.estimatePassingTime;
    } else {
      node = null;
      smooth = null;
      estimatePassingTime = null;
    }
  };

  prepareNextSegment();

  const forget = (f: KulkuFix[], referenceTimestamp: Date) => forgetOldFixes(fixMemoryInSeconds, f, referenceTimestamp);

  /** Edellisen ohitetun solmun ohitusaika, katso korjattu bugi alempana. */
  let lastPassed = -Infinity;

  const traverseLineString = (fix: KulkuFix): PassedNode[] => {
    fixes.push(fix);
    const passedNodes: PassedNode[] = [];
    // Korjattu bugi: viimeisen solmun jälkeen smooth ja estimatePassingTime ovat
    // null, ja alkuperäinen kaatui seuraavassa kutsussa. Nyt kutsu palauttaa
    // tyhjän tuloksen.
    if (!smooth || !estimatePassingTime) {
      return passedNodes;
    }
    let passingTime: Date | null | undefined = estimatePassingTime(smooth(fix));
    if (passingTime && passingTime.getTime() <= lastPassed) passingTime = null;
    while (passingTime) {
      lastPassed = passingTime.getTime();
      passedNodes.push({
        node: node!,
        timestamp: passingTime,
      });
      fixes = forget(fixes, passingTime);
      // FIXME: Ugly.
      ++focusedIdx;
      prepareNextSegment();
      if (smooth) {
        const s: (fix: KulkuFix) => Smoothed[] = smooth;
        const e: (smoothed: Smoothed[]) => Date | null = estimatePassingTime!;
        // Korjattu bugi: muistin pisteistä seuraava solmu voitiin arvioida
        // ohitetuksi ennen edellistä solmua, jos reitti oli kulkenut sen
        // vierestä aiemmin, ja segmentin kesto oli negatiivinen (puhelimen
        // GPS-datan toisto 5.12.2026, J→E alku 99,9 s ja loppu 76 s). Nyt
        // ohitus hyväksytään vain edellisen solmun ohituksen jälkeen.
        const times: Date[] = fixes.map(s).map(e).filter(isDate).filter((d: Date) => d.getTime() > lastPassed);
        passingTime = times[times.length - 1];
      } else {
        passingTime = null;
      }
    }
    return passedNodes;
  };

  return traverseLineString;
};
