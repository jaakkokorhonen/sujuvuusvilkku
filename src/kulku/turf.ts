// Tarkat vastineet niille turf 1.x -paketeille, joita kulku.js käytti:
// turf-point 2.0, turf-linestring 1.0, turf-distance 1.0, turf-bearing,
// turf-destination, turf-explode 1.0, turf-point-on-line 1.0 ja turf-bezier 1.0
// (Leszek Rybickin BezierSpline). Laskukaavat ja vakiot, kuten maan säde 6373 km,
// ovat samat kuin alkuperäisissä paketeissa, koska uudemmat @turf-paketit
// laskevat eri säteellä ja eri algoritmeilla.

export type Position = number[];

export interface PointFeature<P = Record<string, unknown>> {
  type: 'Feature';
  geometry: { type: 'Point'; coordinates: Position };
  properties: P;
}

export interface LineStringFeature<P = Record<string, unknown>> {
  type: 'Feature';
  geometry: { type: 'LineString'; coordinates: Position[] };
  properties: P;
}

// turf-point 2.0
export function point<P = Record<string, unknown>>(coordinates: Position, properties?: P): PointFeature<P> {
  if (!Array.isArray(coordinates)) throw new Error('Coordinates must be an array');
  if (coordinates.length < 2) throw new Error('Coordinates must be at least 2 numbers long');
  return {
    type: 'Feature',
    geometry: { type: 'Point', coordinates },
    properties: properties || ({} as P),
  };
}

// turf-linestring 1.0
export function linestring<P = Record<string, unknown>>(coordinates: Position[], properties?: P): LineStringFeature<P> {
  if (!coordinates) throw new Error('No coordinates passed');
  return {
    type: 'Feature',
    geometry: { type: 'LineString', coordinates },
    properties: properties || ({} as P),
  };
}

const toRad = (degree: number) => (degree * Math.PI) / 180;
const toDeg = (radian: number) => (radian * 180) / Math.PI;

function radius(units: string | undefined, name: string): number {
  switch (units) {
    case 'miles':
      return 3960;
    case 'kilometers':
    case 'kilometres':
      return 6373;
    case 'degrees':
      return 57.2957795;
    case 'radians':
      return 1;
    case undefined:
      return 6373;
    default:
      throw new Error(`unknown option given to "units" (${name})`);
  }
}

// turf-invariant featureOf
function featureOf(value: unknown, type: string, name: string) {
  const v = value as { type?: string; geometry?: { type?: string } } | null;
  if (!v || v.type !== 'Feature' || !v.geometry) {
    throw new Error('Invalid input to ' + name + ', Feature with geometry required');
  }
  if (!v.geometry || v.geometry.type !== type) {
    throw new Error('Invalid input to ' + name + ': must be a ' + type + ', given ' + v.geometry.type);
  }
}

// turf-distance 1.0: haversine, oletusyksikkö kilometrit (R = 6373).
export function distance(point1: PointFeature<unknown>, point2: PointFeature<unknown>, units?: string): number {
  featureOf(point1, 'Point', 'distance');
  featureOf(point2, 'Point', 'distance');
  const coordinates1 = point1.geometry.coordinates;
  const coordinates2 = point2.geometry.coordinates;

  const dLat = toRad(coordinates2[1] - coordinates1[1]);
  const dLon = toRad(coordinates2[0] - coordinates1[0]);
  const lat1 = toRad(coordinates1[1]);
  const lat2 = toRad(coordinates2[1]);

  const a = Math.pow(Math.sin(dLat / 2), 2) + Math.pow(Math.sin(dLon / 2), 2) * Math.cos(lat1) * Math.cos(lat2);
  const c = 2 * Math.atan2(Math.sqrt(a), Math.sqrt(1 - a));

  return radius(units, 'distance') * c;
}

// turf-bearing
function bearing(point1: PointFeature<unknown>, point2: PointFeature<unknown>): number {
  const coordinates1 = point1.geometry.coordinates;
  const coordinates2 = point2.geometry.coordinates;
  const lon1 = toRad(coordinates1[0]);
  const lon2 = toRad(coordinates2[0]);
  const lat1 = toRad(coordinates1[1]);
  const lat2 = toRad(coordinates2[1]);
  const a = Math.sin(lon2 - lon1) * Math.cos(lat2);
  const b = Math.cos(lat1) * Math.sin(lat2) - Math.sin(lat1) * Math.cos(lat2) * Math.cos(lon2 - lon1);
  return toDeg(Math.atan2(a, b));
}

// turf-destination
function destination(point1: PointFeature<unknown>, dist: number, bearingDeg: number, units: string): PointFeature<{ dist?: number }> {
  const coordinates1 = point1.geometry.coordinates;
  const longitude1 = toRad(coordinates1[0]);
  const latitude1 = toRad(coordinates1[1]);
  const bearingRad = toRad(bearingDeg);

  let R = 0;
  switch (units) {
    case 'miles':
      R = 3960;
      break;
    case 'kilometers':
      R = 6373;
      break;
    case 'degrees':
      R = 57.2957795;
      break;
    case 'radians':
      R = 1;
      break;
  }

  const latitude2 = Math.asin(Math.sin(latitude1) * Math.cos(dist / R) + Math.cos(latitude1) * Math.sin(dist / R) * Math.cos(bearingRad));
  const longitude2 =
    longitude1 +
    Math.atan2(Math.sin(bearingRad) * Math.sin(dist / R) * Math.cos(latitude1), Math.cos(dist / R) - Math.sin(latitude1) * Math.sin(latitude2));

  return point([toDeg(longitude2), toDeg(latitude2)]);
}

// turf-explode 1.0 LineString-syötteelle (turf-meta coordEach): jokainen
// koordinaatti pisteeksi, joka jakaa koordinaattitaulukon alkuperäisen kanssa.
export function explode(layer: LineStringFeature<unknown>): { type: 'FeatureCollection'; features: PointFeature[] } {
  const points: PointFeature[] = [];
  const coords = layer.geometry.coordinates;
  for (let j = 0; j < coords.length; j++) points.push(point(coords[j]));
  return { type: 'FeatureCollection', features: points };
}

type Intersection = [number, number] | false;

// turf-point-on-line 1.0 lineIntersects
function lineIntersects(
  line1StartX: number,
  line1StartY: number,
  line1EndX: number,
  line1EndY: number,
  line2StartX: number,
  line2StartY: number,
  line2EndX: number,
  line2EndY: number,
): Intersection {
  const result = { x: null as number | null, y: null as number | null, onLine1: false, onLine2: false };
  const denominator = (line2EndY - line2StartY) * (line1EndX - line1StartX) - (line2EndX - line2StartX) * (line1EndY - line1StartY);
  if (denominator == 0) {
    if (result.x != null && result.y != null) {
      return [result.x, result.y];
    } else {
      return false;
    }
  }
  let a = line1StartY - line2StartY;
  let b = line1StartX - line2StartX;
  const numerator1 = (line2EndX - line2StartX) * a - (line2EndY - line2StartY) * b;
  const numerator2 = (line1EndX - line1StartX) * a - (line1EndY - line1StartY) * b;
  a = numerator1 / denominator;
  b = numerator2 / denominator;

  result.x = line1StartX + a * (line1EndX - line1StartX);
  result.y = line1StartY + a * (line1EndY - line1StartY);

  if (a > 0 && a < 1) {
    result.onLine1 = true;
  }
  if (b > 0 && b < 1) {
    result.onLine2 = true;
  }
  if (result.onLine1 && result.onLine2) {
    return [result.x, result.y];
  } else {
    return false;
  }
}

type DistProps = { dist: number; index?: number };

// turf-point-on-line 1.0
export function pointOnLine(line: LineStringFeature<unknown>, pt: PointFeature<unknown>): PointFeature<DistProps> {
  if (line.type !== 'Feature') throw new Error('input must be a LineString Feature or Geometry');
  const coords = line.geometry.coordinates;
  const units = 'miles';
  let closestPt = point<DistProps>([Infinity, Infinity], { dist: Infinity });
  for (let i = 0; i < coords.length - 1; i++) {
    const start = point<DistProps>(coords[i], { dist: 0 });
    const stop = point<DistProps>(coords[i + 1], { dist: 0 });
    start.properties.dist = distance(pt, start, units);
    stop.properties.dist = distance(pt, stop, units);
    const direction = bearing(start, stop);
    let perpendicularPt = destination(pt, 1000, direction + 90, units);
    let intersect = lineIntersects(
      pt.geometry.coordinates[0],
      pt.geometry.coordinates[1],
      perpendicularPt.geometry.coordinates[0],
      perpendicularPt.geometry.coordinates[1],
      start.geometry.coordinates[0],
      start.geometry.coordinates[1],
      stop.geometry.coordinates[0],
      stop.geometry.coordinates[1],
    );
    if (!intersect) {
      perpendicularPt = destination(pt, 1000, direction - 90, units);
      intersect = lineIntersects(
        pt.geometry.coordinates[0],
        pt.geometry.coordinates[1],
        perpendicularPt.geometry.coordinates[0],
        perpendicularPt.geometry.coordinates[1],
        start.geometry.coordinates[0],
        start.geometry.coordinates[1],
        stop.geometry.coordinates[0],
        stop.geometry.coordinates[1],
      );
    }
    perpendicularPt.properties.dist = Infinity;
    let intersectPt: PointFeature<DistProps> | undefined;
    if (intersect) {
      intersectPt = point<DistProps>(intersect, { dist: 0 });
      intersectPt.properties.dist = distance(pt, intersectPt, units);
    }

    if (start.properties.dist < closestPt.properties.dist) {
      closestPt = start;
      closestPt.properties.index = i;
    }
    if (stop.properties.dist < closestPt.properties.dist) {
      closestPt = stop;
      closestPt.properties.index = i;
    }
    if (intersectPt && intersectPt.properties.dist < closestPt.properties.dist) {
      closestPt = intersectPt;
      closestPt.properties.index = i;
    }
  }

  return closestPt;
}

interface XYZ {
  x: number;
  y: number;
  z: number;
}

// turf-bezier 1.0 spline.js (BezierSpline, Leszek Rybicki, MIT).
class Spline {
  points: XYZ[];
  duration: number;
  sharpness: number;
  centers: XYZ[] = [];
  controls: [XYZ, XYZ][] = [];
  stepLength: number;
  length: number;
  delay = 0;
  steps: number[];

  constructor(options: { points?: { x: number; y: number; z?: number }[]; duration?: number; sharpness?: number; stepLength?: number }) {
    this.points = (options.points || []) as XYZ[];
    this.duration = options.duration || 10000;
    this.sharpness = options.sharpness || 0.85;
    this.stepLength = options.stepLength || 60;
    this.length = this.points.length;
    for (let i = 0; i < this.length; i++) this.points[i].z = this.points[i].z || 0;
    for (let i = 0; i < this.length - 1; i++) {
      const p1 = this.points[i];
      const p2 = this.points[i + 1];
      this.centers.push({ x: (p1.x + p2.x) / 2, y: (p1.y + p2.y) / 2, z: (p1.z + p2.z) / 2 });
    }
    this.controls.push([this.points[0], this.points[0]]);
    for (let i = 0; i < this.centers.length - 1; i++) {
      const dx = this.points[i + 1].x - (this.centers[i].x + this.centers[i + 1].x) / 2;
      const dy = this.points[i + 1].y - (this.centers[i].y + this.centers[i + 1].y) / 2;
      // Alkuperäisessä on tässä y eikä z; säilytetään sellaisenaan.
      const dz = this.points[i + 1].z - (this.centers[i].y + this.centers[i + 1].z) / 2;
      this.controls.push([
        {
          x: (1.0 - this.sharpness) * this.points[i + 1].x + this.sharpness * (this.centers[i].x + dx),
          y: (1.0 - this.sharpness) * this.points[i + 1].y + this.sharpness * (this.centers[i].y + dy),
          z: (1.0 - this.sharpness) * this.points[i + 1].z + this.sharpness * (this.centers[i].z + dz),
        },
        {
          x: (1.0 - this.sharpness) * this.points[i + 1].x + this.sharpness * (this.centers[i + 1].x + dx),
          y: (1.0 - this.sharpness) * this.points[i + 1].y + this.sharpness * (this.centers[i + 1].y + dy),
          z: (1.0 - this.sharpness) * this.points[i + 1].z + this.sharpness * (this.centers[i + 1].z + dz),
        },
      ]);
    }
    this.controls.push([this.points[this.length - 1], this.points[this.length - 1]]);
    this.steps = this.cacheSteps(this.stepLength);
  }

  cacheSteps(mindist: number): number[] {
    const steps: number[] = [];
    let laststep = this.pos(0);
    steps.push(0);
    for (let t = 0; t < this.duration; t += 10) {
      const step = this.pos(t);
      const dist = Math.sqrt(
        (step.x - laststep.x) * (step.x - laststep.x) + (step.y - laststep.y) * (step.y - laststep.y) + (step.z - laststep.z) * (step.z - laststep.z),
      );
      if (dist > mindist) {
        steps.push(t);
        laststep = step;
      }
    }
    return steps;
  }

  pos(time: number): XYZ {
    const bezier = (t: number, p1: XYZ, c1: XYZ, c2: XYZ, p2: XYZ): XYZ => {
      const t2 = t * t;
      const t3 = t2 * t;
      const b = [t3, 3 * t2 * (1 - t), 3 * t * (1 - t) * (1 - t), (1 - t) * (1 - t) * (1 - t)];
      return {
        x: p2.x * b[0] + c2.x * b[1] + c1.x * b[2] + p1.x * b[3],
        y: p2.y * b[0] + c2.y * b[1] + c1.y * b[2] + p1.y * b[3],
        z: p2.z * b[0] + c2.z * b[1] + c1.z * b[2] + p1.z * b[3],
      };
    };
    let t = time - this.delay;
    if (t < 0) t = 0;
    if (t > this.duration) t = this.duration - 1;
    const t2 = t / this.duration;
    if (t2 >= 1) return this.points[this.length - 1];

    const n = Math.floor((this.points.length - 1) * t2);
    const t1 = (this.length - 1) * t2 - n;
    return bezier(t1, this.points[n], this.controls[n][1], this.controls[n + 1][0], this.points[n + 1]);
  }
}

// turf-bezier 1.0: oletukset resolution 10000 ja sharpness 0.85 (Spline).
export function bezier<P>(line: LineStringFeature<P>, resolution?: number, sharpness?: number): LineStringFeature<P> {
  const lineOut = linestring<P>([]);
  lineOut.properties = line.properties;
  const pts = line.geometry.coordinates.map((pt) => ({ x: pt[0], y: pt[1] }));
  const spline = new Spline({ points: pts, duration: resolution, sharpness });
  for (let i = 0; i < spline.duration; i += 10) {
    const pos = spline.pos(i);
    if (Math.floor(i / 100) % 2 === 0) {
      lineOut.geometry.coordinates.push([pos.x, pos.y]);
    }
  }
  return lineOut;
}
