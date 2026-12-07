// kulku.js - Mobility data processing. Copyright (C) 2015 haphut <haphut@gmail.com>.
// TypeScript-siirto tiedostosta src/node_passing.js. Lisenssi GNU AGPL 3 tai myöhempi,
// https://github.com/okffi/kulku.js.
/** Etäisyys solmuun ja sen aikaleima ohitusarvion syötteenä. */
export interface Smoothed {
  distance: number;
  timestamp: Date;
}
import { bezier, linestring, type LineStringFeature } from './turf';
import { calculateTimeSinceReferenceInSeconds, findFirstIndexAfterWindow, findFirstIndexWithinWindow } from './util';

const INTERPOLATION_WINDOW_IN_SECONDS = 50;

interface Storage {
  smoothed: Smoothed[];
  minIndex: number;
}

/**
 * Add new values into storage and update the index of the minimum distance.
 * Do not modify input and return a new object.
 */
const updateStorage = (storage: Storage, smoothed: Smoothed[]): Storage => {
  let storedSmoothed = storage.smoothed;
  let minIndex = storage.minIndex;

  const oldMinSmoothed = storedSmoothed[minIndex];
  let minSmoothedDistance = Infinity;
  if (oldMinSmoothed) {
    minSmoothedDistance = oldMinSmoothed.distance;
  }

  const length = smoothed.length;
  const oldStoredLength = storedSmoothed.length;

  for (let i = 0; i < length; ++i) {
    const smoothedDistance = smoothed[i].distance;
    if (smoothedDistance < minSmoothedDistance) {
      minSmoothedDistance = smoothedDistance;
      minIndex = oldStoredLength + i;
    }
  }
  storedSmoothed = storedSmoothed.concat(smoothed);

  return {
    smoothed: storedSmoothed,
    minIndex,
  };
};

/**
 * If the presumably global minimum has been reached, return true, false
 * otherwise.
 */
const isMinimumPassed = (storage: Storage): boolean => {
  // FIXME: move to general config elsewhere
  const N_POINTS_AFTER_MIN = 4;
  // Poistettu alkuperäisen ehto latestSmoothedDistance > FAR_ENOUGH_IN_METERS eli 100 m.
  // Käyttäjän päätös 6.12.2026: "no 100 metrin ehto voidaan poistaa".
  const MINIMUM_DISTANCE_MULTIPLIER = 2;

  const storedSmoothed = storage.smoothed;
  const minIndex = storage.minIndex;

  const storedLength = storedSmoothed.length;
  if (storedLength < 1) {
    return false;
  }

  const minSmoothedDistance = storedSmoothed[minIndex].distance;
  const latestSmoothedDistance = storedSmoothed[storedLength - 1].distance;

  return (
    storedLength - minIndex > N_POINTS_AFTER_MIN &&
    latestSmoothedDistance > MINIMUM_DISTANCE_MULTIPLIER * minSmoothedDistance
  );
};

/**
 * Select those smoothed values from storage that occur within the given window
 * centered on storage.minIndex.
 */
const selectAroundMinimum = (windowInSeconds: number, storage: Storage): Smoothed[] => {
  const storedSmoothed = storage.smoothed;
  const minIndex = storage.minIndex;
  const minTimestamp = storedSmoothed[minIndex].timestamp;
  const timestamps = storedSmoothed.map((s) => s.timestamp);
  const startIdx = findFirstIndexWithinWindow(windowInSeconds, timestamps, minTimestamp);
  const endIdx = findFirstIndexAfterWindow(windowInSeconds, timestamps, minTimestamp);
  return storedSmoothed.slice(startIdx, endIdx);
};

/**
 * Present timestamps and smoothed distances as longitudes and langitudes for
 * use in turf routines.
 */
const transformSmoothedToLineString = (smoothed: Smoothed[]): LineStringFeature => {
  const timestamps = smoothed.map((s) => s.timestamp);
  const timeDifferences = calculateTimeSinceReferenceInSeconds(timestamps, 0);
  const distances = smoothed.map((s) => s.distance);
  const coordinates = timeDifferences.map((t, i) => [t, distances[i]]);
  return linestring(coordinates);
};

const interpolate = bezier;

/**
 * Interpreting the longitudes and latitudes of a LineString as timestamps and
 * distances, find the timestamp corresponding to the minimum distance.
 */
const findMinimumTimestamp = (lineString: LineStringFeature): Date | null => {
  const coordinates = lineString.geometry.coordinates;
  const length = coordinates.length;
  let minDistance = Infinity;
  let minTimestamp: number | null = null;
  for (let i = 0; i < length; ++i) {
    const coordinate = coordinates[i];
    const timestamp = coordinate[0];
    const distance = coordinate[1];
    if (distance < minDistance) {
      minDistance = distance;
      minTimestamp = timestamp;
    }
  }
  if (minTimestamp) {
    return new Date(minTimestamp * 1e3);
  }
  return minTimestamp as null;
};

const replaceTimestamps = (lineString: LineStringFeature, smoothed: Smoothed[]): LineStringFeature => {
  const referenceTimestamp = smoothed[0].timestamp;
  const copy = { ...lineString, geometry: { ...lineString.geometry } };
  copy.geometry.coordinates = lineString.geometry.coordinates.map(([relTime, distance]) => [referenceTimestamp.getTime() * 1e-3 + relTime, distance]);
  return copy;
};

/**
 * Assuming that the distances and timestamps in smoothed form samples of a
 * curve, estimate the time for when the distance reaches minimum.
 */
const estimateMinimumTime = (smoothed: Smoothed[]): Date | null => {
  // Yhdestä pisteestä ei saa käyrää, joten ohitusta ei tunnisteta. Käyttäjän päätös 6.12.2026.
  if (smoothed.length < 2) return null;
  const lineString = transformSmoothedToLineString(smoothed);
  const curve = interpolate(lineString);
  const correctedCurve = replaceTimestamps(curve, smoothed);
  return findMinimumTimestamp(correctedCurve);
};

const tryToEstimatePassingTime = (storage: Storage, interpolationWindowInSeconds: number): Date | null => {
  let result: Date | null = null;
  if (isMinimumPassed(storage)) {
    const selected = selectAroundMinimum(interpolationWindowInSeconds, storage);
    result = estimateMinimumTime(selected);
  }
  return result;
};

export const createNodePassingEstimator = (interpolationWindowInSeconds = INTERPOLATION_WINDOW_IN_SECONDS) => {
  let storage: Storage = {
    smoothed: [],
    minIndex: Infinity,
  };

  const estimatePassingTime = (smoothed: Smoothed[]): Date | null => {
    storage = updateStorage(storage, smoothed);
    return tryToEstimatePassingTime(storage, interpolationWindowInSeconds);
  };

  return estimatePassingTime;
};
