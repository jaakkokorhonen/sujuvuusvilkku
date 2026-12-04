// kulku.js - Mobility data processing. Copyright (C) 2015 haphut <haphut@gmail.com>.
// TypeScript-siirto tiedostosta src/journey_watcher.js. Lisenssi GNU AGPL 3 tai myöhempi,
// https://github.com/okffi/kulku.js.
import { isFix, type KulkuFix } from './fix';
import { findLastIndex } from './lodash';
import { calculateDistanceInMeters, calculateTimeDifferenceInSeconds } from './util';

const DEFAULT_STATIONARY_RADIUS_IN_METERS = 100;
const DEFAULT_STATIONARY_DURATION_LIMIT_IN_SECONDS = 300;

/**
 * Create a function to figure out whether a journey has ended.
 */
export const createJourneyWatcher = (
  stationaryRadiusInMeters = DEFAULT_STATIONARY_RADIUS_IN_METERS,
  stationaryDurationLimitInSeconds = DEFAULT_STATIONARY_DURATION_LIMIT_IN_SECONDS,
) => {
  // FIXME: Check arguments.
  let fixes: KulkuFix[] = [];

  /**
   * Return true if the journey seems to have stopped.
   *
   * Assume that fixes are given in chronological order.
   */
  const isJourneyOver = (fix: KulkuFix): boolean => {
    if (!isFix(fix)) {
      throw new Error('fix must be a valid fix.');
    }

    let isOver = false;

    const lastToRemoveIndex = findLastIndex(
      fixes.map((f) => calculateDistanceInMeters(fix, f)),
      (distance) => distance > stationaryRadiusInMeters,
    );
    if (lastToRemoveIndex >= 0) {
      fixes = fixes.slice(lastToRemoveIndex + 1);
    }
    if (fixes.length > 0) {
      const firstTimestamp = fixes[0].properties.timestamp;
      const duration = calculateTimeDifferenceInSeconds(fix.properties.timestamp, firstTimestamp);
      isOver = duration > stationaryDurationLimitInSeconds;
    }
    fixes.push(fix);
    return isOver;
  };

  return isJourneyOver;
};
