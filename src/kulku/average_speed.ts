// kulku.js - Mobility data processing. Copyright (C) 2015 haphut <haphut@gmail.com>.
// TypeScript-siirto tiedostosta src/average_speed.js. Lisenssi GNU AGPL 3 tai myöhempi,
// https://github.com/okffi/kulku.js.
import type { PassedNode } from './linestring_traverser';
import { calculateDistanceInMeters, calculateTimeDifferenceInSeconds } from './util';

/**
 * @param start something returned by the return value of traverseItinerary().
 * @param end something returned by the return value of traverseItinerary().
 */
export const calculateAverageSpeed = (start: PassedNode, end: PassedNode): number => {
  const distance = calculateDistanceInMeters(end.node, start.node);
  const duration = calculateTimeDifferenceInSeconds(end.timestamp, start.timestamp);
  return distance / duration;
};
