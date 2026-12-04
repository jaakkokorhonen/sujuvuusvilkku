// kulku.js - Mobility data processing. Copyright (C) 2015 haphut <haphut@gmail.com>.
// TypeScript-siirto tiedostosta src/padder.js. Lisenssi GNU AGPL 3 tai myöhempi,
// https://github.com/okffi/kulku.js.

/** _.times(n, _.constant(value)) */
const times = (n: number, value: number): number[] => {
  const count = Math.floor(n);
  if (count < 1 || !Number.isFinite(count)) return [];
  return Array.from({ length: count }, () => value);
};

/**
 * Returns how much the array should be padded.
 *
 * @param length The length of the array.
 * @param index The index of the array.
 * @returns padNeed The absolute value of padNeed is the amount of elements one
 *     should pad with. If the value is negative, one should prepend. If
 *     positive, append. If zero, do not pad.
 */
const calculatePadNeed = (length: number, index: number): number => {
  let padNeed = 0;
  if (length > 0) {
    const mid = (length - 1) / 2;
    padNeed = Math.round(2 * (index - mid));
  }
  return padNeed;
};

/** lodash 3.10.1:n LARGE_ARRAY_SIZE, joka ratkaisee ketjun suoritustavan. */
const LODASH_LARGE_ARRAY_SIZE = 200;

/**
 * Alkuperäinen: _(timeDifferences).slice(startIndex, endIndex).reverse().map(...).
 * lodash 3.10.1 suorittaa ketjun alle 200 alkion taulukolle niin, että se ensin
 * kääntää koko syötetaulukon paikallaan ja leikkaa sitten käännetystä
 * taulukosta. Tulos ja syötetaulukon muuttuminen ovat siksi samat kuin
 * alkuperäisessä, mitattu lodash 3.10.1:llä. Vähintään 200 alkion taulukolle
 * ketju toimii kirjoitetussa järjestyksessä.
 */
const mirrorTime = (reference: number, timeDifferences: number[], startIndex: number, endIndex: number): number[] => {
  if (timeDifferences.length < LODASH_LARGE_ARRAY_SIZE) {
    return timeDifferences
      .reverse()
      .slice(startIndex, endIndex)
      .map((diff) => 2 * reference - diff);
  }
  return timeDifferences
    .slice(startIndex, endIndex)
    .reverse()
    .map((diff) => 2 * reference - diff);
};

const prependTimeDifferences = (timeDifferences: number[], padNeed: number, index: number): number[] => {
  const reference = timeDifferences[index];
  const start = 2 * index + 1;
  const end = start - padNeed;
  const toPrependTime = mirrorTime(reference, timeDifferences, start, end);
  return toPrependTime.concat(timeDifferences);
};

const appendTimeDifferences = (timeDifferences: number[], padNeed: number, index: number): number[] => {
  const reference = timeDifferences[index];
  const end = 2 * index - timeDifferences.length + 1;
  const start = end - padNeed;
  const toAppendTime = mirrorTime(reference, timeDifferences, start, end);
  return timeDifferences.concat(toAppendTime);
};

const prependDistances = (distances: number[], padNeed: number): number[] => {
  return times(-padNeed, distances[0]).concat(distances);
};

const appendDistances = (distances: number[], padNeed: number): number[] => {
  return distances.concat(times(padNeed, distances[distances.length - 1]));
};

/**
 * Extrapolates distances and timeDifferences to have an odd number of elements
 * so that the element at the given index is in the middle.
 *
 * Copies distance values at array edges to extrapolate distances. Mirrors the
 * timestamps from the longer side.
 *
 * @param index The index for the given arrays around which symmetry will be
 *     built.
 */
export const padToSymmetry = (
  index: number,
  distances: number[],
  timeDifferences: number[],
): { index: number; distances: number[]; timeDifferences: number[] } => {
  if (!Array.isArray(distances) || !Array.isArray(timeDifferences)) {
    throw new Error('distances and timeDifferences must be arrays.');
  }
  const originalLength = distances.length;

  if (originalLength !== timeDifferences.length) {
    throw new Error('distances must have the same length as timeDifferences.');
  }

  let paddedIndex: number;
  let paddedDistances: number[];
  let paddedTimeDifferences: number[];

  if (originalLength > 0) {
    if (index < 0 || index >= originalLength) {
      throw new Error('index must be within bounds.');
    }

    const padNeed = calculatePadNeed(originalLength, index);

    if (padNeed < 0) {
      // Prepend.
      paddedIndex = index - padNeed;
      paddedTimeDifferences = prependTimeDifferences(timeDifferences, padNeed, index);
      paddedDistances = prependDistances(distances, padNeed);
    } else {
      // Append.
      paddedIndex = index;
      paddedTimeDifferences = appendTimeDifferences(timeDifferences, padNeed, index);
      paddedDistances = appendDistances(distances, padNeed);
    }
  } else {
    paddedIndex = index;
    paddedDistances = distances.slice();
    paddedTimeDifferences = timeDifferences.slice();
  }

  return {
    index: paddedIndex,
    distances: paddedDistances,
    timeDifferences: paddedTimeDifferences,
  };
};
