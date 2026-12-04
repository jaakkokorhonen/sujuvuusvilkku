// kulku.js - Mobility data processing. Copyright (C) 2015 haphut <haphut@gmail.com>.
// TypeScript-siirto tiedostosta src/util.js. Lisenssi GNU AGPL 3 tai myöhempi,
// https://github.com/okffi/kulku.js.
import { sortedIndex } from './lodash';
import { distance, type PointFeature } from './turf';

/**
 * Calculates date1 - date2 in seconds.
 */
export const calculateTimeDifferenceInSeconds = (date1: Date, date2: Date): number => {
  return 1e-3 * (date1.getTime() - date2.getTime());
};

/**
 * Given an array of Dates and an index, calculates the time difference of each
 * Date to the Date at index. Larger dates get positive sign, smaller dates
 * negative.
 */
export const calculateTimeSinceReferenceInSeconds = (dateArray: Date[], index: number): number[] => {
  return dateArray.map((d) => calculateTimeDifferenceInSeconds(d, dateArray[index]));
};

/**
 * Inclusive. Suitable for the first argument of _.range().
 */
export const findFirstIndexWithinWindow = (windowInSeconds: number, timestamps: Date[], center: Date): number => {
  return sortedIndex(timestamps, new Date(center.getTime() - 1e3 * 0.5 * windowInSeconds));
};

/**
 * Exclusive. Suitable for the second argument of _.range().
 */
export const findFirstIndexAfterWindow = (windowInSeconds: number, timestamps: Date[], center: Date): number => {
  return sortedIndex(timestamps, new Date(center.getTime() + 1e3 * 0.5 * windowInSeconds));
};

/**
 * Calculate the distance between two GeoJSON points in meters.
 */
export const calculateDistanceInMeters = (point1: PointFeature<unknown>, point2: PointFeature<unknown>): number => {
  return 1e3 * distance(point1, point2, 'kilometers');
};
