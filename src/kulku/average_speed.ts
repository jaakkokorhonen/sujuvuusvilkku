// kulku.js - Mobility data processing. Copyright (C) 2015 haphut <haphut@gmail.com>.
// TypeScript-siirto tiedostosta src/average_speed.js. Lisenssi GNU AGPL 3 tai myöhempi,
// https://github.com/okffi/kulku.js.
import type { PointFeature } from './turf';
import { calculateDistanceInMeters, calculateTimeDifferenceInSeconds } from './util';

/** Ohitettu solmu ja sen ohitusaika, kulku.js:n linestring traverserin muodossa. */
export interface PassedNode {
  node: PointFeature;
  timestamp: Date;
}

/**
 * Sovelluksessa kutsuja on tunnistimen analyse (way_traverser.ts), joka antaa risteyksen ja pään
 * ohitusajat. Alkuperäinen kulku.js-kommentti alla viittaa poistettuun traverseItinerary-funktioon.
 *
 * @param start something returned by the return value of traverseItinerary().
 * @param end something returned by the return value of traverseItinerary().
 */
export const calculateAverageSpeed = (start: PassedNode, end: PassedNode): number => {
  const distance = calculateDistanceInMeters(end.node, start.node);
  const duration = calculateTimeDifferenceInSeconds(end.timestamp, start.timestamp);
  return distance / duration;
};
