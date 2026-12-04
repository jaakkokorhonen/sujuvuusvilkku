// kulku.js - Mobility data processing. Copyright (C) 2015 haphut <haphut@gmail.com>.
// TypeScript-siirto tiedostosta src/fix.js. Lisenssi GNU AGPL 3 tai myöhempi,
// https://github.com/okffi/kulku.js.
import { isDate } from './lodash';
import type { PointFeature } from './turf';

/** GeoJSON-piste, jonka properties.timestamp on Date. */
export type KulkuFix = PointFeature<{ timestamp: Date; [key: string]: unknown }>;

export const isFix = (fix: unknown): fix is KulkuFix => {
  const f = fix as { type?: unknown; geometry?: { type?: unknown; coordinates?: unknown }; properties?: { timestamp?: unknown } } | null;
  if (!f) {
    return false;
  }
  if (f.type !== 'Feature') {
    return false;
  }

  const geometry = f.geometry;
  if (!geometry || geometry.type !== 'Point') {
    return false;
  }
  // Let's not check coordinate values and get into the trouble of verifying
  // coordinate reference systems.
  if (!Array.isArray(geometry.coordinates)) {
    return false;
  }

  const properties = f.properties;
  if (!properties) {
    return false;
  }
  const timestamp = properties.timestamp;
  if (!timestamp || !isDate(timestamp)) {
    return false;
  }

  return true;
};
