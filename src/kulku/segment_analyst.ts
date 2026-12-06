// kulku.js - Mobility data processing. Copyright (C) 2015 haphut <haphut@gmail.com>.
// TypeScript-siirto tiedostosta src/segment_analyst.js. Lisenssi GNU AGPL 3 tai myöhempi,
// https://github.com/okffi/kulku.js.
import { calculateAverageSpeed } from './average_speed';
import type { KulkuFix } from './fix';
import { isString } from './lodash';
import { isLineString } from './linestring';
import { createLineStringTraverser, type PassedNode } from './linestring_traverser';
import type { LineStringFeature } from './turf';

type SegmentAnalysis = { start: PassedNode; end: PassedNode; [analysisName: string]: unknown };

export const createSegmentAnalyst = (
  lineString: LineStringFeature<unknown>,
  analyse: (start: PassedNode, end: PassedNode) => unknown = calculateAverageSpeed,
  analysisName = 'averageSpeed',
  // Lisäys: tasoittimen ikkuna välitetään linestring traverserille, joka ottaa sen alkuperäisessäkin
  // parametrina. Autolle 7 s. Käyttäjän päätökset 6.12.2026: "ni autolla kokeillaanpas 7 sekunnilla" ja "otetaan pois 50 sekunnin tasoitusikkuna ja 25 sekunnin muisti".
  smoothingWindowInSeconds?: number,
) => {
  if (!isLineString(lineString)) {
    throw new Error('lineString must be a GeoJSON LineString.');
  }
  if (!isString(analysisName) || analysisName.length === 0 || analysisName === 'start' || analysisName === 'end') {
    throw new Error('analysisName must be a non-empty string but not ' + "'start' or 'end'.");
  }

  let latestPassedNode: PassedNode | null = null;
  const traverseSegments =
    smoothingWindowInSeconds === undefined
      ? createLineStringTraverser(lineString)
      : createLineStringTraverser(lineString, smoothingWindowInSeconds, smoothingWindowInSeconds / 2);

  const analyseSegments = (fix: KulkuFix): SegmentAnalysis[] => {
    let result: SegmentAnalysis[] = [];
    const traversed = traverseSegments(fix);
    if (traversed.length > 0) {
      let nodes: PassedNode[];
      if (latestPassedNode) {
        nodes = [latestPassedNode].concat(traversed);
      } else {
        nodes = traversed;
      }

      // _(nodes).initial().zip(_.rest(nodes))
      const segments: [PassedNode, PassedNode][] = nodes.slice(0, -1).map((start, i) => [start, nodes[i + 1]]);
      const analyses = segments.map(([start, end]) => analyse(start, end));
      result = segments.map(([start, end], i) => {
        const segment: SegmentAnalysis = {
          start,
          end,
        };
        segment[analysisName] = analyses[i];
        return segment;
      });
      latestPassedNode = traversed[traversed.length - 1];
    }
    return result;
  };

  return analyseSegments;
};
