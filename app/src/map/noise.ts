// Deterministic noise for the map: integer hashes, periodic value-noise tiles (sampled bilinearly, so a sample costs a
// few multiplies), and the blurred coast field.

function hash3(i: number, j: number, s: number): number {
  let h = Math.imul(i, 374761393) + Math.imul(j, 668265263) + Math.imul(s, 982451653);
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h ^= h >>> 16;
  return (h >>> 0) / 4294967296;
}

/** Stable 0..1 per (a, b, salt). */
export const rnd = (a: number, b: number, s = 0) => hash3(a * 7 + 13, b * 11 + 5, s + 101);

export function hashString(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619);
  return h >>> 0;
}

/** A square periodic noise tile: `size` texels, octave lattice cells `cells` (each must divide size). */
export interface NoiseTile {
  size: number;
  data: Float32Array;
}

function periodicFbm(size: number, cells: number[], seed: number): NoiseTile {
  const data = new Float32Array(size * size);
  let norm = 0;
  let amp = 1;
  for (let o = 0; o < cells.length; o++) {
    const cell = cells[o];
    const n = size / cell; // lattice points per side (wraps)
    for (let y = 0; y < size; y++) {
      const fy = y / cell;
      const yi = Math.floor(fy);
      const yf = fy - yi;
      const v = yf * yf * (3 - 2 * yf);
      for (let x = 0; x < size; x++) {
        const fx = x / cell;
        const xi = Math.floor(fx);
        const xf = fx - xi;
        const u = xf * xf * (3 - 2 * xf);
        const s = seed + o * 17;
        const a = hash3(xi % n, yi % n, s);
        const b = hash3((xi + 1) % n, yi % n, s);
        const c = hash3(xi % n, (yi + 1) % n, s);
        const d = hash3((xi + 1) % n, (yi + 1) % n, s);
        data[y * size + x] += amp * (a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v);
      }
    }
    norm += amp;
    amp *= 0.5;
  }
  for (let i = 0; i < data.length; i++) data[i] /= norm;
  return { size, data };
}

/** Bilinear sample of a periodic tile at texel coordinates (any real numbers). */
export function sampleTile(t: NoiseTile, x: number, y: number): number {
  const s = t.size;
  const xi = Math.floor(x);
  const yi = Math.floor(y);
  const fx = x - xi;
  const fy = y - yi;
  const x0 = ((xi % s) + s) % s;
  const y0 = ((yi % s) + s) % s;
  const x1 = x0 + 1 === s ? 0 : x0 + 1;
  const y1 = y0 + 1 === s ? 0 : y0 + 1;
  const d = t.data;
  const a = d[y0 * s + x0];
  const b = d[y0 * s + x1];
  const c = d[y1 * s + x0];
  const e = d[y1 * s + x1];
  return a + (b - a) * fx + (c - a) * fy + (a - b - c + e) * fx * fy;
}

let dispX: NoiseTile | null = null;
let dispY: NoiseTile | null = null;
/** Coastline displacement noise (two channels), 256 texels, lattice cells 16/8/4. */
export function displacementTiles(): [NoiseTile, NoiseTile] {
  if (!dispX || !dispY) {
    dispX = periodicFbm(256, [16, 8, 4], 11);
    dispY = periodicFbm(256, [16, 8, 4], 29);
  }
  return [dispX, dispY];
}

export type Ctx2D = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;

/**
 * Inverse of the standard normal CDF (probit), via a lookup table. The blurred land field of a
 * straight coast is Phi(d / sigma), so sigma * probit(field) is the distance to the coast.
 */
const PROBIT_N = 4096;
const probitLut = (() => {
  const lut = new Float32Array(PROBIT_N + 1);
  for (let i = 0; i <= PROBIT_N; i++) {
    const p = Math.min(1 - 1e-5, Math.max(1e-5, i / PROBIT_N));
    lut[i] = acklam(p);
  }
  return lut;
})();
export function probit(p: number): number {
  const f = (p < 0 ? 0 : p > 1 ? 1 : p) * PROBIT_N;
  const i = f | 0;
  if (i >= PROBIT_N) return probitLut[PROBIT_N];
  const t = f - i;
  return probitLut[i] + (probitLut[i + 1] - probitLut[i]) * t;
}
function acklam(p: number): number {
  const a = [-39.69683028665376, 220.9460984245205, -275.9285104469687, 138.357751867269, -30.66479806614716, 2.506628277459239];
  const b = [-54.47609879822406, 161.5858368580409, -155.6989798598866, 66.80131188771972, -13.28068155288572];
  const c = [-0.007784894002430293, -0.3223964580411365, -2.400758277161838, -2.549732539343734, 4.374664141464968, 2.938163982698783];
  const d = [0.007784695709041462, 0.3224671290700398, 2.445134137142996, 3.754408661907416];
  const lo = 0.02425;
  if (p < lo) {
    const q = Math.sqrt(-2 * Math.log(p));
    return (((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5]) / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1);
  }
  if (p > 1 - lo) {
    const q = Math.sqrt(-2 * Math.log(1 - p));
    return -(((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5]) / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1);
  }
  const q = p - 0.5;
  const r = q * q;
  return ((((((a[0] * r + a[1]) * r + a[2]) * r + a[3]) * r + a[4]) * r + a[5]) * q) / (((((b[0] * r + b[1]) * r + b[2]) * r + b[3]) * r + b[4]) * r + 1);
}

export const blurRadius = (sigma: number) => Math.max(1, Math.ceil(sigma * 3));

/** Separable gaussian blur of a scalar field in place (edges clamp). Most of a map is all land or all sea for further
 * than the kernel reaches, so a stretch of one value is worked out once. */
export function blurField(f: Float32Array, w: number, h: number, sigma: number) {
  const r = blurRadius(sigma);
  const k = new Float32Array(2 * r + 1);
  let sum = 0;
  for (let i = -r; i <= r; i++) {
    k[i + r] = Math.exp(-(i * i) / (2 * sigma * sigma));
    sum += k[i + r];
  }
  for (let i = 0; i < k.length; i++) k[i] /= sum;
  const line = new Float32Array(Math.max(w, h) + 2 * r);
  const sweep = (start: number, step: number, length: number) => {
    for (let i = 0; i < length; i++) line[i + r] = f[start + i * step];
    line.fill(line[r], 0, r);
    line.fill(line[r + length - 1], r + length, length + 2 * r);
    // How many equal values end at the last one under the kernel, and what the kernel makes of nothing but `flat`.
    let same = 1, flat = NaN, level = 0;
    for (let i = 1; i < 2 * r; i++) same = line[i] === line[i - 1] ? same + 1 : 1;
    for (let i = 0; i < length; i++) {
      const last = line[i + 2 * r];
      same = last === line[i + 2 * r - 1] ? same + 1 : 1;
      if (same >= k.length && last === flat) { f[start + i * step] = level; continue; }
      let acc = 0;
      for (let j = 0; j < k.length; j++) acc += line[i + j] * k[j];
      f[start + i * step] = acc;
      if (same >= k.length) { flat = last; level = acc; }
    }
  };
  for (let y = 0; y < h; y++) sweep(y * w, 1, w);
  for (let x = 0; x < w; x++) sweep(x, w, h);
}

/** Record exact sample ownership, including clamped margins, while building the static grid.
 * Four integers per tile let reveals find the changed rectangle without scanning the grid. */
export function coastGrid(w: number, h: number, tiles: number, tileAt: (x: number, y: number) => number) {
  const samples = new Int32Array(w * h);
  const bounds = new Int32Array(tiles * 4);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const tile = tileAt(x, y);
      samples[y * w + x] = tile;
      const b = tile * 4;
      // Exclusive bottom is zero until the first sample. Rows arrive in order.
      if (!bounds[b + 3]) {
        bounds[b] = x;
        bounds[b + 1] = y;
      }
      bounds[b] = Math.min(bounds[b], x);
      bounds[b + 2] = Math.max(bounds[b + 2], x + 1);
      bounds[b + 3] = y + 1;
    }
  }
  return { w, h, samples, bounds };
}

/**
 * Update the exact sampled land field. Compare the derived values of every
 * tile, including unexplored rim cells inferred from explored neighbours.
 * One kernel radius bounds changed outputs. Another supplies their original
 * inputs, so blurField only clamps at real map edges for outputs we keep.
 */
export function updateCoastField(
  field: Float32Array, grid: ReturnType<typeof coastGrid>,
  sigma: number, previous: Uint8Array | null, land: Uint8Array,
) {
  const { w, h, samples, bounds } = grid;
  const radius = blurRadius(sigma);
  let left = 0, top = 0, right = w, bottom = h;
  if (previous) {
    left = w;
    top = h;
    right = bottom = 0;
    for (let i = 0; i < land.length; i++) {
      if (land[i] === previous[i]) continue;
      const b = i * 4;
      if (!bounds[b + 3]) continue;
      left = Math.min(left, bounds[b]);
      top = Math.min(top, bounds[b + 1]);
      right = Math.max(right, bounds[b + 2]);
      bottom = Math.max(bottom, bounds[b + 3]);
    }
    if (!right) return;
    left = Math.max(0, left - radius);
    top = Math.max(0, top - radius);
    right = Math.min(w, right + radius);
    bottom = Math.min(h, bottom + radius);
  }

  const x0 = Math.max(0, left - radius), y0 = Math.max(0, top - radius);
  const width = Math.min(w, right + radius) - x0;
  const height = Math.min(h, bottom + radius) - y0;
  if (width * height >= field.length * 0.75) {
    for (let i = 0; i < field.length; i++) field[i] = land[samples[i]];
    blurField(field, w, h, sigma);
  } else {
    const patch = new Float32Array(width * height);
    for (let y = 0; y < height; y++) {
      const start = (y0 + y) * w + x0;
      for (let x = 0; x < width; x++) patch[y * width + x] = land[samples[start + x]];
    }
    blurField(patch, width, height, sigma);
    for (let y = top; y < bottom; y++) {
      const start = (y - y0) * width + left - x0;
      field.set(patch.subarray(start, start + right - left), y * w + left);
    }
  }
}
