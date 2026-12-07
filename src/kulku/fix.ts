// kulku.js - Mobility data processing. Copyright (C) 2015 haphut <haphut@gmail.com>.
// TypeScript-siirto tiedostosta src/fix.js. Lisenssi GNU AGPL 3 tai myöhempi,
// https://github.com/okffi/kulku.js.
import type { PointFeature } from './turf';

/** GeoJSON-piste, jonka properties.timestamp on Date. */
export type KulkuFix = PointFeature<{ timestamp: Date; [key: string]: unknown }>;
