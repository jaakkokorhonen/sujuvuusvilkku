// kulku.js - Mobility data processing. Copyright (C) 2015 haphut <haphut@gmail.com>.
// TypeScript-siirto tiedostosta src/itinerary_watcher.js. Lisenssi GNU AGPL 3 tai myöhempi,
// https://github.com/okffi/kulku.js.
import { distance, pointOnLine, type LineStringFeature, type PointFeature } from './turf';

// Viety, jotta sovellus voi käyttää samaa sädettä. Arvo on alkuperäinen.
export const DEFAULT_OFF_ITINERARY_DISTANCE_IN_METERS = 50;
const DEFAULT_CONSECUTIVE_OFF_LIMIT = 3;

export const createItineraryWatcher = (
  lineString: LineStringFeature<unknown>,
  offItineraryDistanceInMeters = DEFAULT_OFF_ITINERARY_DISTANCE_IN_METERS,
  consecutiveOffLimit = DEFAULT_CONSECUTIVE_OFF_LIMIT,
) => {
  let nConsecutiveOff = 0;

  const isOnItinerary = (fix: PointFeature<unknown>): boolean => {
    // Kuten alkuperäisessä: turf-distance ilman yksikköä palauttaa kilometrejä.
    const distanceFromLineString = distance(fix, pointOnLine(lineString, fix));

    if (distanceFromLineString > offItineraryDistanceInMeters) {
      ++nConsecutiveOff;
    } else {
      nConsecutiveOff = 0;
    }

    return nConsecutiveOff <= consecutiveOffLimit;
  };

  return isOnItinerary;
};
