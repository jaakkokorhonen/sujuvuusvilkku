// kulku.js - Mobility data processing. Copyright (C) 2015 haphut <haphut@gmail.com>.
// TypeScript-siirto tiedostosta index.js. Lisenssi GNU AGPL 3 tai myöhempi,
// https://github.com/okffi/kulku.js. Alkuperäinen vei myös util.isNonNegative-
// funktion, jota util.js ei määritellyt (arvo oli undefined), joten sitä ei ole.
export { calculateAverageSpeed } from './average_speed';
export { isFix, type KulkuFix } from './fix';
export { createItineraryWatcher } from './itinerary_watcher';
export { createJourneyWatcher } from './journey_watcher';
export { isLineString } from './linestring';
export { createLineStringTraverser, type PassedNode } from './linestring_traverser';
export { createNodePassingEstimator } from './node_passing';
export { padToSymmetry } from './padder';
export { createSegmentAnalyst, type SegmentAnalysis } from './segment_analyst';
export { createSmoother } from './smoother';
export {
  calculateDistanceInMeters,
  calculateTimeDifferenceInSeconds,
  calculateTimeSinceReferenceInSeconds,
  findFirstIndexAfterWindow,
  findFirstIndexWithinWindow,
} from './util';
export { createWayTraverser, type WayNetwork, type WaySegment } from './way_traverser';
