// kulku.js - Mobility data processing. Copyright (C) 2015 haphut <haphut@gmail.com>.
// TypeScript-siirto tiedostosta src/linestring.js. Lisenssi GNU AGPL 3 tai myöhempi,
// https://github.com/okffi/kulku.js.
import type { LineStringFeature } from './turf';

export const isLineString = (lineString: unknown): lineString is LineStringFeature<unknown> => {
  const l = lineString as { type?: unknown; geometry?: { type?: unknown; coordinates?: unknown }; properties?: unknown } | null;
  if (!l) {
    return false;
  }
  if (l.type !== 'Feature') {
    return false;
  }

  const geometry = l.geometry;
  if (!geometry || geometry.type !== 'LineString') {
    return false;
  }
  // Let's not check coordinate values and get into the trouble of verifying
  // coordinate reference systems.
  const coordinates = geometry.coordinates;
  if (!Array.isArray(coordinates) || coordinates.length === 0 || !coordinates.map((c) => Array.isArray(c)).every(Boolean)) {
    return false;
  }

  if (!l.properties) {
    return false;
  }

  return true;
};
