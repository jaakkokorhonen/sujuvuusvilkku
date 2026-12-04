// kulku.js - Mobility data processing. Copyright (C) 2015 haphut <haphut@gmail.com>.
// TypeScript-siirto tiedostosta src/smoother.js. Lisenssi GNU AGPL 3 tai myöhempi,
// https://github.com/okffi/kulku.js.

/**
 * @file Smooths raw, timestamped distances.
 */
import { isDate, isNaNValue, isNumber, range, sortedIndex } from './lodash';
import { padToSymmetry } from './padder';
import { calculateTimeSinceReferenceInSeconds, findFirstIndexAfterWindow, findFirstIndexWithinWindow } from './util';

export interface Smoothed {
  distance: number;
  timestamp: Date;
}

/**
 * Limit a value onto the interval [min, max].
 */
const forceBetween = (min: number, max: number, value: number) => Math.max(min, Math.min(max, value));

/**
 * Calculates a weighted average for the distance value at index. The weight is
 * inversely proportional to the temporal proximity to timestamp at index,
 * divided by 0.5 * windowInSeconds.
 */
const calculateWeightedAverage = (windowInSeconds: number, index: number, distances: number[], timestamps: Date[]): number => {
  const timeDifferences = calculateTimeSinceReferenceInSeconds(timestamps, index);

  const padded = padToSymmetry(index, distances, timeDifferences);
  const paddedDistances = padded.distances;
  const paddedTimeDifferences = padded.timeDifferences;
  const paddedLen = paddedDistances.length;

  const halfWindowCoeff = 2 / windowInSeconds;
  const clamp = (value: number) => forceBetween(0, 1, value);
  let sum = 0;
  let divisor = 0;
  for (let i = 0, coeff; i < paddedLen; ++i) {
    coeff = clamp(1 - halfWindowCoeff * Math.abs(paddedTimeDifferences[i]));
    divisor += coeff;
    sum += coeff * paddedDistances[i];
  }
  return sum / divisor;
};

/**
 * Inserts the given distance and timestamp into copies of the distances and
 * timestamps arrays while maintaining chronologically increasing order. Returns
 * the copies.
 */
const insertInOrder = (distances: number[], timestamps: Date[], distance: number, timestamp: Date) => {
  const newDistances = distances.slice();
  const newTimestamps = timestamps.slice();
  let insertionIndex = Infinity;
  if (newDistances.length > 0 && timestamp < newTimestamps[newTimestamps.length - 1]) {
    insertionIndex = sortedIndex(newTimestamps, timestamp);
  }
  newDistances.splice(insertionIndex, 0, distance);
  newTimestamps.splice(insertionIndex, 0, timestamp);
  return {
    distances: newDistances,
    timestamps: newTimestamps,
  };
};

/**
 * Given a time window for smoothing, return a function to do the smoothing.
 * @param windowInSeconds The time window within which values will be smoothed.
 */
export const createSmoother = (windowInSeconds: number) => {
  if (!isNumber(windowInSeconds) || isNaNValue(windowInSeconds) || windowInSeconds < 0) {
    throw new Error('windowInSeconds must be a positive Number.');
  }

  let distances: number[] = [];
  let timestamps: Date[] = [];
  let currentFocusIndex = 0;

  const averager = (index: number, d: number[], t: Date[]) => calculateWeightedAverage(windowInSeconds, index, d, t);
  const findFirstWithin = (t: Date[], center: Date) => findFirstIndexWithinWindow(windowInSeconds, t, center);
  const findFirstAfter = (t: Date[], center: Date) => findFirstIndexAfterWindow(windowInSeconds, t, center);

  /**
   * Collects a distance value and its timestamp. Returns smoothed distance
   * values with corresponding timestamp values. Values are returned only if the
   * given timestamp is late enough so that it is outside of the smoothing
   * window centred on any previous, unsmoothed (distance, timestamp) pair.
   *
   * Smoothing is done with a weighted average smoother that uses temporal
   * proximity for weighting.
   */
  const smooth = (distance: number, timestamp: Date): Smoothed[] => {
    if (!isNumber(distance) || isNaNValue(distance) || distance < 0) {
      throw new Error('distance must be a non-negative Number and not NaN.');
    }
    if (!isDate(timestamp)) {
      throw new Error('timestamp must be a Date.');
    }

    const inserted = insertInOrder(distances, timestamps, distance, timestamp);
    distances = inserted.distances;
    timestamps = inserted.timestamps;

    const smoothed: Smoothed[] = [];
    if (distances.length > 1) {
      const outsideIndex = findFirstWithin(timestamps, timestamp);
      const smoothableIndexArray = range(currentFocusIndex, outsideIndex);
      const len = smoothableIndexArray.length;
      if (len > 0) {
        // It is probably faster in practice to select a single interval of
        // distances than to select an interval of distances for each distance
        // to be smoothed.
        const firstIndex = findFirstWithin(timestamps, timestamps[smoothableIndexArray[0]]);
        const lastIndex = findFirstAfter(timestamps, timestamps[smoothableIndexArray[len - 1]]);
        const distancesWithin = distances.slice(firstIndex, lastIndex);
        const timestampsWithin = timestamps.slice(firstIndex, lastIndex);
        const firstFocusIndexWithin = currentFocusIndex - firstIndex;
        for (let i = 0; i < len; ++i) {
          const index = firstFocusIndexWithin + i;
          const smoothedDistance = averager(index, distancesWithin, timestampsWithin);
          smoothed.push({
            distance: smoothedDistance,
            timestamp: timestampsWithin[index],
          });
        }
        currentFocusIndex += len;
      }
    }
    return smoothed;
  };

  return smooth;
};
