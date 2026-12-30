// The one place that says where a point of the map is on the screen, and which point is under the pointer. The 2D map
// is flat, so both are one multiplication. On the 3D table the renderer owns the view and this module only asks it.
import { hexToPixel, pixelToHex } from '../hex';
import { HEX_SIZE } from './grid';
import type { Hex } from '../types';

export type Point = { x: number; y: number };
export type Size = { w: number; h: number };

/** Where the map looks: the world point in the middle of the screen, and screen px per world px. On the 3D table, also how it leans and turns. */
export interface Camera { x: number; y: number; zoom: number; table?: Table }

/** How the table stands to the player. `lean`: degrees above the horizon, 90 straight down. `turn`: degrees, 0 is north up. */
export interface Stance { readonly lean: number; readonly turn: number }
export interface Table extends Stance { readonly board: Board }

/** The renderer's own view (crates/map-web). World and screen px as the page counts them. */
export interface TableRenderer {
  /** Column by column: a world point (x, y, height, 1) to clip space. */
  set_view(aim_x: number, aim_y: number, zoom: number, lean: number, turn: number, width: number, height: number): ArrayLike<number>;
  ground(x: number, y: number): number;
  /** Where a piece posed at a place stands as seen now: a garrison steps out in front of its town. */
  stand(x: number, y: number): ArrayLike<number>;
  /** The world point and tile under a screen point; empty off the map. */
  pick(px: number, py: number): ArrayLike<number>;
}

type Matrix = ArrayLike<number>;
type Aim = readonly [x: number, y: number, zoom: number, lean: number, turn: number, w: number, h: number];
/** Views kept at once: the one on screen, the one coming, and the two a zoom compares. */
const KEPT = 4;
/** Far enough behind or beside the view that nothing drawn there shows. */
const AWAY: Point = { x: -1e6, y: -1e6 };
/** Ground is taken as going on no further than this many times the distance of the middle of the screen. */
const REACH = 8;

/** How high level ground lies on the 3D table (`land.rs::OPEN`). */
export const LEVEL_GROUND = 4.3;

/** The renderer's view as the page uses it. The renderer holds one view at a time, so every question names its camera. */
export class Board {
  private readonly kept: { aim: Aim; m: Matrix }[] = [];
  private set: Aim | null = null;
  private readonly bases = new Map<string, number>();
  private last: { sx: number; sy: number; hex: Hex | null } | null = null;
  /** The renderer works on land that is not on screen yet. A pointer at rest keeps the hex it was over. */
  waiting = false;
  /** Idle frames per second requested by the last presented 3D frame. */
  ambient = 0;
  constructor(private readonly renderer: TableRenderer) {}

  private aimOf(cam: Camera, w: number, h: number): Aim { return [cam.x, cam.y, cam.zoom, cam.table!.lean, cam.table!.turn, w, h]; }

  /** Points the renderer at `cam`: before it draws or picks. */
  look(cam: Camera, w: number, h: number): Matrix {
    const aim = this.aimOf(cam, w, h);
    const same = (a: Aim | null) => !!a && a.every((v, i) => v === aim[i]);
    const known = this.kept.find((k) => same(k.aim));
    if (known && same(this.set)) return known.m;
    const m = this.renderer.set_view(...aim);
    this.set = aim;
    if (!known) {
      if (this.kept.length >= KEPT) this.kept.shift();
      this.kept.push({ aim, m });
    }
    return m;
  }

  /** The matrix alone, whichever view the renderer holds now. */
  private matrix(cam: Camera, w: number, h: number): Matrix {
    for (let i = this.kept.length - 1; i >= 0; i--) {
      const { aim: a, m } = this.kept[i];
      if (a[0] === cam.x && a[1] === cam.y && a[2] === cam.zoom && a[3] === cam.table!.lean && a[4] === cam.table!.turn && a[5] === w && a[6] === h) return m;
    }
    return this.look(cam, w, h);
  }

  place(cam: Camera, w: number, h: number, x: number, y: number, rise = 0): Point {
    return this.at(cam, w, h, x, y, this.renderer.ground(x, y) + rise);
  }

  /** How high a flat base of radius `wide` stands: on the highest ground under it. The same samples as `under` in crates/render/src/board/land.rs. */
  under(x: number, y: number, wide: number): number {
    const key = `${x},${y},${wide}`, known = this.bases.get(key);
    if (known !== undefined) return known;
    // Every pass of one frame asks again about the same pieces. The land may have changed by the next.
    if (!this.bases.size) queueMicrotask(() => this.bases.clear());
    let z = this.renderer.ground(x, y);
    for (let k = 0; k < 16; k++) for (const r of [0.25, 0.5, 0.75, 1]) {
      z = Math.max(z, this.renderer.ground(x + r * wide * Math.cos(k * Math.PI / 8), y + r * wide * Math.sin(k * Math.PI / 8)));
    }
    this.bases.set(key, z);
    return z;
  }

  /** The screen point over a place at height `z`, whatever the ground is there. Level ground lies at `LEVEL_GROUND`. */
  at(cam: Camera, w: number, h: number, x: number, y: number, z: number): Point {
    const m = this.matrix(cam, w, h);
    const at = (row: number) => m[row] * x + m[4 + row] * y + m[8 + row] * z + m[12 + row];
    const d = at(3);
    return d > 0 ? { x: (at(0) / d + 1) * w / 2, y: (1 - at(1) / d) * h / 2 } : AWAY;
  }

  stand(cam: Camera, w: number, h: number, { x, y }: Point): Point {
    this.look(cam, w, h);
    const at = this.renderer.stand(x, y);
    return { x: at[0], y: at[1] };
  }

  /** The point under a screen point on level ground at height `z`. */
  level(cam: Camera, w: number, h: number, sx: number, sy: number, z = 0): Point {
    const m = this.matrix(cam, w, h);
    // On one level the matrix is 3 x 3, so it can be turned round. Rows: across, up, distance.
    const [a, b, c] = [m[0], m[4], m[8] * z + m[12]];
    const [d, e, f] = [m[1], m[5], m[9] * z + m[13]];
    const [g, i, k] = [m[3], m[7], m[11] * z + m[15]];
    const det = a * (e * k - f * i) - b * (d * k - f * g) + c * (d * i - e * g);
    // One over the distance changes evenly across the screen and reaches nothing at the horizon: stop short of it.
    const near = (nx: number, ny: number) => ((d * i - e * g) * nx - (a * i - b * g) * ny + (a * e - b * d)) / det;
    const nx = sx / w * 2 - 1, least = near(0, 0) / REACH;
    let ny = 1 - sy / h * 2;
    if (near(nx, ny) < least) {
      const down = near(nx, ny - 1) - near(nx, ny);
      if (down > 0) ny -= (least - near(nx, ny)) / down;
    }
    const q = near(nx, ny) * det;
    return {
      x: ((e * k - f * i) * nx - (b * k - c * i) * ny + (b * f - c * e)) / q,
      y: (-(d * k - f * g) * nx + (a * k - c * g) * ny - (a * f - c * d)) / q,
    };
  }

  /** How high the ground under a screen point is, for holding it there while the view moves. */
  height(cam: Camera, w: number, h: number, at: Point): number {
    this.look(cam, w, h);
    const hit = this.renderer.pick(at.x, at.y);
    return hit.length ? this.renderer.ground(hit[0], hit[1]) : 0;
  }

  pick(cam: Camera, w: number, h: number, sx: number, sy: number): Hex | null {
    if (this.waiting && this.last?.sx === sx && this.last.sy === sy) return this.last.hex;
    this.look(cam, w, h);
    const hit = this.renderer.pick(sx, sy), hex = hit.length ? pixelToHex(hit[0], hit[1], HEX_SIZE) : null;
    if (!this.waiting) this.last = { sx, sy, hex };
    return hex;
  }
}

/** `rise`: world units above the ground there, on the 3D table. */
export function worldToScreen(cam: Camera, w: number, h: number, x: number, y: number, rise = 0): Point {
  if (cam.table) return cam.table.board.place(cam, w, h, x, y, rise);
  return { x: (x - cam.x) * cam.zoom + w / 2, y: (y - cam.y) * cam.zoom + h / 2 };
}

/** On the 3D table: on level ground, which is what moving the view needs. For the hex under the pointer use `hexUnder`. */
export function screenToWorld(cam: Camera, w: number, h: number, sx: number, sy: number): Point {
  if (cam.table) return cam.table.board.level(cam, w, h, sx, sy);
  return { x: (sx - w / 2) / cam.zoom + cam.x, y: (sy - h / 2) / cam.zoom + cam.y };
}

/** A hex off every map: where the pointer is over the table's rim or the sky. */
const NOWHERE: Hex = { q: -9999, r: -9999 };

/** The hex under a screen point, by line of sight on the 3D table. */
export function hexUnder(cam: Camera, w: number, h: number, sx: number, sy: number): Hex {
  if (cam.table) return cam.table.board.pick(cam, w, h, sx, sy) ?? NOWHERE;
  const p = screenToWorld(cam, w, h, sx, sy);
  return pixelToHex(p.x, p.y, HEX_SIZE);
}

/** Where a hex's centre is on the screen. */
export function hexOnScreen(cam: Camera, w: number, h: number, hex: Hex): Point {
  const p = hexToPixel(hex, HEX_SIZE);
  return worldToScreen(cam, w, h, p.x, p.y);
}

/** The camera's centre once the ground under `from` has moved to `to`. */
export function panned(cam: Camera, size: Size, from: Point, to: Point): Point {
  if (cam.table) return held(cam, cam, size, from, to);
  return { x: cam.x + (from.x - to.x) / cam.zoom, y: cam.y + (from.y - to.y) / cam.zoom };
}

/** The camera's centre at another zoom, with the ground under `from` now under `to`. */
export function zoomed(cam: Camera, size: Size, from: Point, to: Point, zoom: number): Point {
  if (cam.table) return held(cam, { ...cam, zoom }, size, from, to);
  return {
    x: cam.x + (from.x - size.w / 2) / cam.zoom - (to.x - size.w / 2) / zoom,
    y: cam.y + (from.y - size.h / 2) / cam.zoom - (to.y - size.h / 2) / zoom,
  };
}

/** The aim that shows, in the view `next`, the ground `cam` has under `from` under `to`. */
function held(cam: Camera, next: Camera, size: Size, from: Point, to: Point): Point {
  return aimedAt(next, size, groundUnder(cam, size, from), to);
}

/** On the 3D table: the place of the ground under a screen point, and how high it lies. */
export function groundUnder(cam: Camera, { w, h }: Size, at: Point): Point & { z: number } {
  const board = cam.table!.board, z = board.height(cam, w, h, at);
  return { ...board.level(cam, w, h, at.x, at.y, z), z };
}

/** On the 3D table: the aim that shows a place of the ground under a screen point. */
export function aimedAt(cam: Camera, { w, h }: Size, ground: Point & { z: number }, at: Point): Point {
  const under = cam.table!.board.level(cam, w, h, at.x, at.y, ground.z);
  return { x: cam.x + ground.x - under.x, y: cam.y + ground.y - under.y };
}

export interface Inset { left: number; top: number; right: number; bottom: number }

/** The camera that shows every point inside what `inset` leaves of the screen, as large as `maxZoom` allows and no
 * smaller than `minZoom`, where points at the edges stay out. A leaned table narrows with distance, so it is found in
 * steps, each closer than the last. */
export function framed(from: Camera, size: Size, points: readonly Point[], inset: Inset, maxZoom: number, minZoom = 0): Camera {
  const wide = Math.max(80, size.w - inset.left - inset.right), high = Math.max(80, size.h - inset.top - inset.bottom);
  const to = { x: inset.left + wide / 2, y: inset.top + high / 2 };
  const mean = (k: 'x' | 'y') => points.reduce((n, p) => n + p[k], 0) / points.length;
  let cam: Camera = { ...from, x: mean('x'), y: mean('y') };
  for (let step = 0; step < 12; step++) {
    const at = points.map((p) => worldToScreen(cam, size.w, size.h, p.x, p.y));
    if (at.includes(AWAY)) { cam = { ...cam, zoom: cam.zoom / 2 }; continue; }
    const xs = at.map((p) => p.x), ys = at.map((p) => p.y);
    const [left, right, top, bottom] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    const middle = { x: (left + right) / 2, y: (top + bottom) / 2 };
    const zoom = Math.max(minZoom, Math.min(maxZoom, cam.zoom * Math.min(wide / Math.max(1, right - left), high / Math.max(1, bottom - top))));
    if (Math.abs(zoom / cam.zoom - 1) < 0.002 && Math.hypot(middle.x - to.x, middle.y - to.y) < 0.5) break;
    const next = { ...cam, zoom };
    cam = { ...next, ...cam.table ? aimedAt(next, size, { ...cam.table.board.level(cam, size.w, size.h, middle.x, middle.y, LEVEL_GROUND), z: LEVEL_GROUND }, to) : zoomed(cam, size, middle, to, zoom) };
  }
  return cam;
}

/** The ground in view, as the four corners of the screen clockwise from the top left. */
export function groundInView(cam: Camera, { w, h }: Size): Point[] {
  return [[0, 0], [w, 0], [w, h], [0, h]].map(([x, y]) => screenToWorld(cam, w, h, x, y));
}

/** Lays what is drawn round a map point flat on the 3D table: a circle there becomes a circle on the ground. Nothing to do on the flat map. */
export function layFlat(ctx: CanvasRenderingContext2D, cam: Camera, w: number, h: number, x: number, y: number): void {
  if (!cam.table) return;
  const at = worldToScreen(cam, w, h, x, y), step = 4, px = step * cam.zoom;
  const east = worldToScreen(cam, w, h, x + step, y), west = worldToScreen(cam, w, h, x - step, y);
  const south = worldToScreen(cam, w, h, x, y + step), north = worldToScreen(cam, w, h, x, y - step);
  const [a, b, c, d] = [(east.x - west.x) / 2 / px, (east.y - west.y) / 2 / px, (south.x - north.x) / 2 / px, (south.y - north.y) / 2 / px];
  ctx.transform(a, b, c, d, at.x - a * at.x - c * at.y, at.y - b * at.x - d * at.y);
}
