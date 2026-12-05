// Ne lodash 3.10.1 -funktiot, joita kulku.js käytti, samalla toiminnalla.

export const isDate = (value: unknown): value is Date => Object.prototype.toString.call(value) === '[object Date]';

export const isNumber = (value: unknown): value is number =>
  typeof value == 'number' || (!!value && typeof value == 'object' && Object.prototype.toString.call(value) == '[object Number]');

/** _.isNaN */
export const isNaNValue = (value: unknown): boolean => isNumber(value) && value != +value;

export const isString = (value: unknown): value is string =>
  typeof value == 'string' || (!!value && typeof value == 'object' && Object.prototype.toString.call(value) == '[object String]');

/**
 * _.sortedIndex: pienin indeksi, johon value voidaan lisätä järjestystä
 * rikkomatta. Puuttuva alkio (null tai undefined) ei ole arvoa pienempi.
 */
export function sortedIndex<T>(array: readonly T[], value: T): number {
  let low = 0;
  let high = array ? array.length : low;
  while (low < high) {
    const mid = (low + high) >>> 1;
    const computed = array[mid];
    if (computed != null && computed < value) low = mid + 1;
    else high = mid;
  }
  return high;
}

/** _.findLastIndex */
export function findLastIndex<T>(array: readonly T[], predicate: (v: T) => boolean): number {
  for (let i = array.length - 1; i >= 0; i--) if (predicate(array[i])) return i;
  return -1;
}

/** _.range(start, end) askeleella 1. */
export function range(start: number, end: number): number[] {
  const out: number[] = [];
  for (let i = start; i < end; i++) out.push(i);
  return out;
}

/** _.cloneDeep tavallisille olioille, taulukoille ja päivämäärille. */
export function cloneDeep<T>(value: T): T {
  if (Array.isArray(value)) return value.map(cloneDeep) as T;
  if (isDate(value)) return new Date(value.getTime()) as T;
  if (value && typeof value === 'object') {
    const out: Record<string, unknown> = {};
    for (const k of Object.keys(value)) out[k] = cloneDeep((value as Record<string, unknown>)[k]);
    return out as T;
  }
  return value;
}
