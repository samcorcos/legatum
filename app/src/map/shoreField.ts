// The painted map's shoreline and rivers, as distances the 3D map can bend its ground and water to. Both maps read the
// same land field, displacement and river network, so a bay or a bend is in the same place on each.
import type { PlayerView } from '../types';
import { HEX_SIZE, HEX_W, K, ROW_H, centerX, centerY, nearestTile, neighborIndex } from './grid';
import { blurRadius, coastGrid, displacementTiles, probit, sampleTile, updateCoastField } from './noise';
import { RIVER_WARP_PAD, buildRiverNetwork, changedRiverRects, riverCourse, type RiverCurve, type RiverNetwork } from './riverArt';
import { runsBack } from './riverFlow';

type Tiles = PlayerView['tiles'];
type Rect = [x0: number, y0: number, x1: number, y1: number];

/** Field grid spacing (world px) for the coastline field, and its margin round the map. */
export const COAST_GRID = 4;
export const COAST_MARGIN = 96;
/** Blur of the hexes (world px), the field value on the waterline, and the reach of the displacement noise. */
export const COAST_SIGMA = 6.5 * K;
export const COAST_LEVEL = probit(0.506);
export const COAST_SHIFT = 11 * K;

/** 1 for land, 0 for water. An unexplored hex follows its explored neighbours, so it says nothing the player can't see. */
export function landValue(tiles: Tiles, i: number, w: number, h: number): number {
  return majority(tiles, i, w, h, (t) => t !== 'Ocean' && t !== 'Coast');
}

function majority(tiles: Tiles, i: number, w: number, h: number, is: (t: Tiles[number]['terrain']) => boolean): number {
  if (tiles[i].explored) return is(tiles[i].terrain) ? 1 : 0;
  let yes = 0;
  let no = 0;
  for (let e = 0; e < 6; e++) {
    const nb = neighborIndex(i, e, w, h);
    if (nb < 0 || !tiles[nb].explored) continue;
    if (is(tiles[nb].terrain)) yes++;
    else no++;
  }
  return no > yes ? 0 : 1;
}

/** World px per texel. crates/render/src/board/ reads the same scale from the map's top-left corner. */
const PITCH = 2;
const LEFT = -HEX_W / 2;
const TOP = -HEX_SIZE;
/** The deep fades out over most of a hex, or the sea would show the outline of its hexes in two shades. */
const SHELF_SIGMA = 17;
/** The blur of each field: the shoreline, then the shelf. */
const SIGMAS = [COAST_SIGMA, SHELF_SIGMA];
/** Texels settled together where nothing near them is close to a shore. */
const BLOCK = 8;
/** Distance from a bank that still matters (world px). */
const BANK_FAR = 8;

/** On the 3D map a river bends round a town, so its water stays outside the wall of the largest, and stays where it is while the town grows. How far from the middle of the hex its edge keeps, and how far out it starts to bend (world px). */
const TOWN_CLEAR = 30.8, TOWN_BEND = 42;
/** The most a bend moves a point of a river, for what has to be painted again. */
const BEND_PAD = 36;

/** A river opens toward its mouth over this distance, to this many times its width (world px), up to the widest a texel can tell. */
const MOUTH = 20, OPENS = 2, WIDEST = 7.5;

/** Beyond this far inland (in bytes) there is no sea to tell the depth of, and a river's texel says which way it runs instead. */
const DRY = 128 + 8 * 3;

/** One rectangle of texels: distance inland, distance inside a river's bank, shallow or deep sea, half the river's width. In a river inland the third is its bearing: 0 to 255 for once round, clockwise from the east. */
export interface ShorePatch { x: number; y: number; w: number; h: number; bytes: Uint8Array }

/** One seat's shores. Unknown land adds nothing: rivers and coast come from explored hexes only. */
export class ShoreField {
  readonly size: [number, number];
  private readonly fw: number;
  private readonly fh: number;
  private readonly fx0 = LEFT - COAST_MARGIN;
  private readonly fy0 = TOP - COAST_MARGIN;
  private readonly samples: ReturnType<typeof coastGrid>;
  private readonly fields: { of: Float32Array; from: Uint8Array | null }[];
  private rivers: RiverNetwork | null = null;
  private back: ReadonlySet<RiverCurve> = new Set();
  private tiles: Tiles | null = null;
  private towns: ReadonlySet<number> = new Set();

  constructor(private readonly w: number, private readonly h: number) {
    const width = HEX_W * (w + 0.5);
    const height = ROW_H * (h - 1) + 2 * HEX_SIZE;
    this.size = [Math.ceil(width / PITCH), Math.ceil(height / PITCH)];
    this.fw = Math.ceil((width + 2 * COAST_MARGIN) / COAST_GRID) + 1;
    this.fh = Math.ceil((height + 2 * COAST_MARGIN) / COAST_GRID) + 1;
    this.samples = coastGrid(this.fw, this.fh, w * h,
      (x, y) => nearestTile(this.fx0 + x * COAST_GRID, this.fy0 + y * COAST_GRID, w, h));
    this.fields = [0, 1].map(() => ({ of: new Float32Array(this.fw * this.fh), from: null }));
  }

  /** Texels that differ from the last view. `towns` are the tiles of those the seat knows. */
  update(view: Pick<PlayerView, 'width' | 'height' | 'tiles'>, towns: ReadonlySet<number> = new Set()): ShorePatch[] {
    const { w, h, tiles: old } = this, { tiles } = view;
    const fresh = !old;
    // An unknown hex follows its neighbours, and a river reads those beside it, so both take a changed hex's ring.
    const near = new Set<number>();
    for (let i = 0; i < tiles.length; i++) {
      const a = old?.[i], b = tiles[i];
      if (a === b || (a && a.explored === b.explored && a.terrain === b.terrain && (a.river ?? 0) === (b.river ?? 0))) continue;
      near.add(i);
      for (let e = 0; e < 6; e++) near.add(neighborIndex(i, e, w, h));
    }
    near.delete(-1);
    this.tiles = tiles;
    const moved = [...towns].filter((i) => !this.towns.has(i)).concat([...this.towns].filter((i) => !towns.has(i))), pad = this.towns.size + towns.size ? BEND_PAD : 0;
    this.towns = towns;
    if (!near.size && !moved.length) return [];
    const rects: Rect[] = [];
    if (near.size) this.fields.forEach((f, k) => {
      const next = f.from?.slice() ?? new Uint8Array(tiles.length);
      for (const i of near) next[i] = k ? majority(tiles, i, w, h, (t) => t !== 'Ocean') : landValue(tiles, i, w, h);
      if (f.from) {
        for (let i = 0; i < next.length; i++) {
          if (next[i] === f.from[i]) continue;
          // All the samples the hex owns (at the map's edge those past it too), then the blur, the step from one sample to
          // the next and the displacement.
          const [left, top, right, bottom] = this.samples.bounds.subarray(4 * i, 4 * i + 4);
          const far = (blurRadius(SIGMAS[k] / COAST_GRID) + 1) * COAST_GRID + COAST_SHIFT / 2;
          rects.push([
            this.fx0 + left * COAST_GRID - far, this.fy0 + top * COAST_GRID - far,
            this.fx0 + (right - 1) * COAST_GRID + far, this.fy0 + (bottom - 1) * COAST_GRID + far,
          ]);
        }
      }
      updateCoastField(f.of, null, this.samples, SIGMAS[k] / COAST_GRID, f.from, next);
      f.from = next;
    });
    if ([...near].some((i) => tiles[i].river || old?.[i].river)) {
      // A mouth that comes or goes also widens the river behind it.
      const rivers = buildRiverNetwork(view), wide = pad + MOUTH + WIDEST;
      rects.push(...changedRiverRects(this.rivers, rivers).map(([x0, y0, x1, y1]): Rect => [x0 - wide, y0 - wide, x1 + wide, y1 + wide]));
      // A mouth that comes into view can turn a whole river about without moving it.
      const back = runsBack(rivers?.curves ?? []), was = new Map(this.rivers?.curves.map((c) => [place(c), this.back.has(c)]));
      for (const c of rivers?.curves ?? []) if (was.has(place(c)) && was.get(place(c)) !== back.has(c)) rects.push([c.minX - RIVER_WARP_PAD - pad, c.minY - RIVER_WARP_PAD - pad, c.maxX + RIVER_WARP_PAD + pad, c.maxY + RIVER_WARP_PAD + pad]);
      [this.rivers, this.back] = [rivers, back];
    }
    // A town that comes or goes moves only the rivers beside it.
    for (const i of moved) {
      const x = centerX(i, w), y = centerY(i, w), reach = TOWN_BEND + RIVER_WARP_PAD + BANK_FAR + PITCH;
      const beside = this.rivers?.curves.some((c) => c.maxX > x - reach && c.minX < x + reach && c.maxY > y - reach && c.minY < y + reach);
      if (beside) rects.push([x - reach, y - reach, x + reach, y + reach]);
    }
    const texels = (r: Rect): Rect => [
      Math.max(0, Math.floor((r[0] - LEFT) / PITCH)), Math.max(0, Math.floor((r[1] - TOP) / PITCH)),
      Math.min(this.size[0], Math.ceil((r[2] - LEFT) / PITCH)), Math.min(this.size[1], Math.ceil((r[3] - TOP) / PITCH)),
    ];
    return (fresh ? [[0, 0, ...this.size] as Rect] : merged(rects.map(texels))).map((r) => this.paint(r));
  }

  private paint([x0, y0, x1, y1]: Rect): ShorePatch {
    const w = x1 - x0, h = y1 - y0;
    const bytes = new Uint8Array(w * h * 4);
    const [dx, dy] = displacementTiles();
    const [land, shallow] = this.fields.map((f) => f.of);
    for (let by = 0; by < h; by += BLOCK) {
      for (let bx = 0; bx < w; bx += BLOCK) {
        const [r, b] = [this.settled(land, x0 + bx, y0 + by), this.settled(shallow, x0 + bx, y0 + by)];
        for (let y = by; y < Math.min(h, by + BLOCK); y++) {
          for (let x = bx, o = (y * w + bx) * 4; x < Math.min(w, bx + BLOCK); x++, o += 4) {
            if (r >= 0) bytes[o] = r;
            if (b >= 0) bytes[o + 2] = b;
            if (r >= 0 && b >= 0) continue;
            const wx = LEFT + (x0 + x + 0.5) * PITCH, wy = TOP + (y0 + y + 0.5) * PITCH;
            const u = wx + (sampleTile(dx, wx / 2, wy / 2) - 0.5) * COAST_SHIFT;
            const v = wy + (sampleTile(dy, wx / 2, wy / 2) - 0.5) * COAST_SHIFT;
            if (r < 0) bytes[o] = byte(COAST_SIGMA * (probit(this.at(land, u, v)) - COAST_LEVEL), 8);
            if (b < 0) bytes[o + 2] = Math.round(255 * this.at(shallow, u, v));
          }
        }
      }
    }
    this.carve(bytes, [x0, y0, x1, y1]);
    return { x: x0, y: y0, w, h, bytes };
  }

  /** The one value of a whole block, or -1 where it has to be worked out texel by texel. */
  private settled(f: Float32Array, x: number, y: number): number {
    const cell = (v: number, n: number) => Math.min(n - 1, Math.max(0, Math.floor(v / COAST_GRID)));
    const wx = LEFT + x * PITCH - this.fx0, wy = TOP + y * PITCH - this.fy0;
    const half = COAST_SHIFT / 2, side = BLOCK * PITCH;
    let lo = 1, hi = 0;
    for (let r = cell(wy - half, this.fh); r <= Math.min(this.fh - 1, cell(wy + side + half, this.fh) + 1); r++) {
      for (let c = cell(wx - half, this.fw); c <= Math.min(this.fw - 1, cell(wx + side + half, this.fw) + 1); c++) {
        const a = f[r * this.fw + c];
        if (a < lo) lo = a;
        if (a > hi) hi = a;
      }
    }
    return lo > 0.999 ? 255 : hi < 0.001 ? 0 : -1;
  }

  private at(f: Float32Array, x: number, y: number): number {
    const gx = Math.min(this.fw - 1.001, Math.max(0, (x - this.fx0) / COAST_GRID));
    const gy = Math.min(this.fh - 1.001, Math.max(0, (y - this.fy0) / COAST_GRID));
    const o = Math.floor(gy) * this.fw + Math.floor(gx);
    const tx = gx % 1, ty = gy % 1;
    const a = f[o], b = f[o + 1], c = f[o + this.fw], d = f[o + this.fw + 1];
    return a + (b - a) * tx + (c - a) * ty + (a - b - c + d) * tx * ty;
  }

  private carve(bytes: Uint8Array, [x0, y0, x1, y1]: Rect) {
    const [left, top, right, bottom] = [LEFT + x0 * PITCH, TOP + y0 * PITCH, LEFT + x1 * PITCH, TOP + y1 * PITCH];
    const reach = RIVER_WARP_PAD + WIDEST + BANK_FAR + PITCH + (this.towns.size ? BEND_PAD : 0);
    const towns = [...this.towns].map((i) => ({ x: centerX(i, this.w), y: centerY(i, this.w) }));
    const mouths = (this.rivers?.curves ?? []).filter((c) => c.estuary).map((c) => c.p0);
    for (const c of this.rivers?.curves ?? []) {
      if (c.maxX + reach < left || c.minX - reach > right || c.maxY + reach < top || c.minY - reach > bottom) continue;
      const course = riverCourse(c).map((p) => bent(opened(p, c.estuary, mouths), towns));
      const back = this.back.has(c);
      for (let s = 1; s < course.length; s++) {
        const a = course[s - 1], b = course[s];
        const run = Math.round(Math.atan2(back ? a.y - b.y : b.y - a.y, back ? a.x - b.x : b.x - a.x) / Math.PI * 128) & 255;
        const pad = Math.max(a.half, b.half) + BANK_FAR + PITCH;
        const from = (v: number, o: number, lo: number) => Math.max(lo, Math.floor((v - pad - o) / PITCH));
        const to = (v: number, o: number, hi: number) => Math.min(hi, Math.ceil((v + pad - o) / PITCH));
        const ex = b.x - a.x, ey = b.y - a.y, len = ex * ex + ey * ey || 1;
        for (let y = from(Math.min(a.y, b.y), TOP, y0); y < to(Math.max(a.y, b.y), TOP, y1); y++) {
          for (let x = from(Math.min(a.x, b.x), LEFT, x0); x < to(Math.max(a.x, b.x), LEFT, x1); x++) {
            const px = LEFT + (x + 0.5) * PITCH - a.x, py = TOP + (y + 0.5) * PITCH - a.y;
            const t = Math.min(1, Math.max(0, (px * ex + py * ey) / len));
            const half = a.half + (b.half - a.half) * t;
            const inside = byte(half - Math.hypot(px - ex * t, py - ey * t), 16);
            const o = ((y - y0) * (x1 - x0) + x - x0) * 4;
            if (inside <= bytes[o + 1]) continue;
            bytes[o + 1] = inside;
            bytes[o + 3] = Math.min(255, Math.round(half * 32));
            if (bytes[o] >= DRY && inside > 128 - 16 * 3) bytes[o + 2] = run;
          }
        }
      }
    }
  }
}

const place = (c: RiverCurve) => [c.p0.x, c.p0.y, c.p1.x, c.p1.y].map((v) => Math.round(v * 8)).join();
const byte = (v: number, scale: number) => Math.round(128 + scale * Math.min(127 / scale, Math.max(-128 / scale, v)));

/** A point of a river's course, as wide as it is that near the sea. */
function opened<P extends { x: number; y: number; half: number }>(p: P, estuary: boolean, mouths: readonly { x: number; y: number }[]): P {
  const near = estuary ? 1 : Math.max(0, ...mouths.map((m) => 1 - Math.hypot(p.x - m.x, p.y - m.y) / MOUTH));
  return { ...p, half: Math.max(p.half, Math.min(WIDEST, p.half * (1 + (OPENS - 1) * near * near))) };
}

/** A point of a river's course, moved out from the town it would run under. Beyond `TOWN_BEND` nothing moves, and the bend runs smoothly into it. */
function bent<P extends { x: number; y: number; half: number }>(p: P, towns: readonly { x: number; y: number }[]): P {
  const town = towns.find((t) => Math.hypot(p.x - t.x, p.y - t.y) < TOWN_BEND);
  if (!town) return p;
  const dx = p.x - town.x, dy = p.y - town.y, r = Math.hypot(dx, dy) || 1;
  // The board draws a river a little wider than the painted map does.
  const keep = TOWN_CLEAR + Math.max(1.2 * p.half, 2.16), room = TOWN_BEND - keep;
  const k = (keep + room * (r / TOWN_BEND) ** (TOWN_BEND / room)) / r;
  return { ...p, x: town.x + dx * k, y: town.y + dy * k };
}

/** Join rectangles that overlap, so no texel is worked out twice. */
function merged(rects: Rect[]): Rect[] {
  const out: Rect[] = [];
  for (let r of rects) {
    if (r[0] >= r[2] || r[1] >= r[3]) continue;
    for (let i = 0; i < out.length; i++) {
      const o = out[i];
      if (o[0] >= r[2] || o[2] <= r[0] || o[1] >= r[3] || o[3] <= r[1]) continue;
      r = [Math.min(o[0], r[0]), Math.min(o[1], r[1]), Math.max(o[2], r[2]), Math.max(o[3], r[3])];
      out.splice(i, 1);
      i = -1;
    }
    out.push(r);
  }
  return out;
}
