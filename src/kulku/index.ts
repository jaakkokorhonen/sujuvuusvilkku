// kulku.js - Mobility data processing. Copyright (C) 2015 haphut <haphut@gmail.com>.
// TypeScript-siirto tiedostosta index.js. Lisenssi GNU AGPL 3 tai myöhempi,
// https://github.com/okffi/kulku.js. Alkuperäinen vei myös util.isNonNegative-
// funktion, jota util.js ei määritellyt (arvo oli undefined), joten sitä ei ole.
export { type KulkuFix } from './fix';
export { createWayTraverser, type KulkuSegment } from './way_traverser';
