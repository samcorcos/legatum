// How the view of the 3D table moves: every pace and curve of it is here. The flat map keeps its own, in MapCanvas.
// What the player asks for is a goal, and the view follows it: it sets off softly, never passes the goal, and all of it
// goes by the clock, so that it is as fast on any screen and after a slow frame.
import type { Point, Stance } from './view';
import type { Place } from './wholeMap';

/** A number on its way, and how fast it goes, per second. */
export interface Mover { at: number; speed: number }

/** Where it is `seconds` on: a spring that swings back is damped just enough not to. `rate`: most of the way is done after 4 over this. */
export function approach({ at, speed }: Mover, to: number, rate: number, seconds: number): Mover {
  const left = to - at;
  // Speed away from the goal is dropped, and so is any it could not lose on the way there.
  const v = left > 0 ? Math.max(0, Math.min(speed, rate * left)) : Math.min(0, Math.max(speed, rate * left));
  const b = rate * left - v, fade = Math.exp(-rate * seconds), far = left + b * seconds;
  return { at: to - far * fade, speed: (rate * far - b) * fade };
}

/** The view can be ahead of the last frame the player saw. If that is not on the way from there to a new goal, the way starts from what they `saw`. */
function fromSeen(on: Mover, saw: number, to: number): Mover {
  const ahead = on.at - saw, way = to - saw;
  return Math.abs(ahead) > 1e-6 && (ahead * way <= 0 || Math.abs(ahead) > Math.abs(way)) ? { at: saw, speed: 0 } : on;
}
/** From one bearing to another by the shorter way round. */
const round = (from: number, to: number) => ((to - from + 180) % 360 + 360) % 360 - 180;

/** The share of a glide done at a share `k` of its time. The flat map sets off at full speed; the table takes a moment to. */
export function glideShare(k: number, table: boolean): number {
  if (!table) return 1 - (1 - k) ** 3;
  const done = (t: number) => 1 - (1 + 6.5 * t) * Math.exp(-6.5 * t);
  return done(k) / done(1);
}

/** A glide to another place and zoom, at a share `e` of its way. It zooms about one fixed point, so the ground never swings aside. */
export function glidePlace(from: Place, to: Place, e: number): Place {
  if (e >= 1) return { x: to.x, y: to.y, zoom: to.zoom };
  const zoom = from.zoom * (to.zoom / from.zoom) ** e;
  const way = Math.abs(to.zoom / from.zoom - 1) < 1e-3 ? e : (1 / from.zoom - 1 / zoom) / (1 / from.zoom - 1 / to.zoom);
  return { x: from.x + (to.x - from.x) * way, y: from.y + (to.y - from.y) * way, zoom };
}

/** Behind an Option drag the view stays this close; a button takes it there in half a second. */
const DRAG_RATE = 45, PRESS_RATE = 12;

/** The table on its way to another stance. */
export class Turning {
  private lean: Mover;
  private turn: Mover;
  private rate = PRESS_RATE;
  private last: number;
  constructor(from: Stance, now: number) {
    this.lean = { at: from.lean, speed: 0 };
    this.turn = { at: from.turn, speed: 0 };
    this.last = now;
  }
  /** The player, who sees the table stand as `saw`, asks for another stance, with an Option drag or with a button. */
  toward(to: Stance, drag: boolean, saw: Stance): void {
    this.rate = drag ? DRAG_RATE : PRESS_RATE;
    const turn = this.turn.at + round(this.turn.at, saw.turn);
    this.lean = fromSeen(this.lean, saw.lean, to.lean);
    this.turn = fromSeen(this.turn, turn, turn + round(turn, to.turn));
  }
  /** How the table stands at `now`, on its way to `to`. It is there once this is `to` itself. */
  step(to: Stance, now: number): Stance {
    const seconds = Math.max(0, now - this.last) / 1000;
    this.last = Math.max(now, this.last);
    // The shorter way round.
    const turn = this.turn.at + round(this.turn.at, to.turn);
    this.lean = approach(this.lean, to.lean, this.rate, seconds);
    this.turn = approach(this.turn, turn, this.rate, seconds);
    if (Math.abs(to.lean - this.lean.at) < 0.01 && Math.abs(turn - this.turn.at) < 0.01) return to;
    return { lean: this.lean.at, turn: this.turn.at };
  }
}

/** A pinch is held closely. A wheel's steps, and two fingers that slide, run together. */
const PINCH_RATE = 50, WHEEL_RATE = 32;
/** A notch on the way to or from the Empire map changes far more than the size of things, so it builds up over
 * about a fifth of a second. Its way on to the end keeps the same pace, so the two run together. */
export const NOTCH_RATE = 6;
/** Between the 3D map and the Empire map: let go part way, and how long the change alone takes at the press of a button. */
export const SETTLE_RATE = 7, CROSS_MS = 1050;

/** The view on its way to another zoom, with one place of the ground held under one point of the screen. */
export class Zooming {
  /** The logarithm of the zoom, so that it grows by the same share all the way. */
  private zoom: Mover;
  private last: number;
  private rate = WHEEL_RATE;
  goal: number;
  /** The game's own move and not the player's: their next step starts from what they see. */
  own = false;
  /** Which place of the ground is under `at` at a zoom, for a move that also crosses the land. */
  path?: (zoom: number) => Point & { z: number };
  /** How far the map had gone over to the Empire map when it began. */
  from?: number;
  constructor(from: number, readonly ground: Point & { z: number }, readonly at: Point, now: number, before?: Zooming) {
    this.zoom = { at: Math.log(from), speed: before?.zoom.speed ?? 0 };
    this.goal = from;
    this.last = before?.last ?? now;
    this.before = Math.log(before?.goal ?? from);
  }
  /** The player, who sees the zoom `saw`, asks for another. */
  toward(goal: number, pinch: boolean, saw: number, changes = false): void {
    this.goal = goal;
    this.zoom = fromSeen(this.zoom, Math.log(saw), Math.log(goal));
    this.rate = pinch ? PINCH_RATE : changes ? NOTCH_RATE : WHEEL_RATE;
  }
  /** The game takes the zoom to `goal` softly. */
  ease(goal: number, rate: number): this {
    this.goal = goal;
    this.rate = rate;
    this.own = true;
    return this;
  }
  /** The game takes the zoom to `goal` in `ms`, as slowly at its start as at its end. One that takes over from another move goes on at its speed and loses it softly. */
  cross(goal: number, ms: number): this {
    const way = Math.log(goal) - this.zoom.at, left = this.before - this.zoom.at, run = this.zoom.speed * ms / 1000;
    // Never past the new goal, nor, on the way back, past the one it was going to.
    const most = run * way >= 0 ? 3 * Math.abs(way) : run * left > 0 ? 27 / 4 * Math.abs(left) : 0;
    this.goal = goal;
    this.own = true;
    this.crossing = { from: this.zoom.at, began: this.last, ms, run: Math.sign(run) * Math.min(Math.abs(run), most) };
    return this;
  }
  private crossing?: { from: number; began: number; ms: number; run: number };
  /** Where the move before this one was going. */
  private before: number;
  /** The zoom at `now`. It is there once this is `goal` itself. */
  step(now: number): number {
    const to = Math.log(this.goal);
    if (this.crossing) {
      const { from, began, ms, run } = this.crossing, k = Math.min(1, Math.max(0, now - began) / ms);
      this.last = Math.max(now, this.last);
      this.zoom = { at: from + (to - from) * k * k * (3 - 2 * k) + run * k * (1 - k) ** 2, speed: ((to - from) * 6 * k * (1 - k) + run * (1 - k) * (1 - 3 * k)) / ms * 1000 };
      return k === 1 ? this.goal : Math.exp(this.zoom.at);
    }
    this.zoom = approach(this.zoom, to, this.rate, Math.max(0, now - this.last) / 1000);
    this.last = Math.max(now, this.last);
    return Math.abs(to - this.zoom.at) < 0.0003 ? this.goal : Math.exp(this.zoom.at);
  }
}

/** How fast held keys move the view, in px a second, and how many seconds it takes most of the way to that speed and back to rest. */
const KEY_SPEED = 1200, KEY_START = 0.06, KEY_STOP = 0.035;

/** A key let go sooner than this moves the view as if it had been held as long: about 12 px. */
export const SHORT_PRESS_MS = 16;

/** A key that pulls the view one way (`x` and `y` each -1, 0 or 1) between two moments, by the clock of events. `until` is Infinity while it is held. One that is `beaten` still cancels a key against it, but moves nothing. */
export interface Pull extends Point { from: number; until: number; beaten?: boolean }

/** Which way some keys pull together, each way -1, 0 or 1: two for the same way pull no harder than one. */
export function pulled(pulls: readonly (Point & { beaten?: boolean })[]): Point {
  const way = (v: 'x' | 'y') => {
    const side = Number(pulls.some((p) => p[v] > 0)) - Number(pulls.some((p) => p[v] < 0));
    return pulls.some((p) => !p.beaten && p[v] === side) ? side : 0;
  };
  return { x: way('x'), y: way('y') };
}

/** The view under held keys. However long a frame takes, each key counts for just as long as it was held. */
export class Drifting {
  private x = 0;
  private y = 0;
  constructor(private at: number) {}
  get resting(): boolean { return Math.hypot(this.x, this.y) < 12; }
  /** Stops what runs against `way`, and only that: left and right are one matter, up and down another. */
  halt(way: Point) {
    if (this.x * way.x < 0) this.x = 0;
    if (this.y * way.y < 0) this.y = 0;
  }
  /** How far the ground moves on the screen until `now`. */
  step(pulls: readonly Pull[], now: number): Point {
    const by = { x: 0, y: 0 };
    for (const to of [...pulls.flatMap((p) => [p.from, p.until]).filter((t) => t > this.at && t < now).sort((a, b) => a - b), now]) {
      const pull = pulled(pulls.filter((p) => p.from <= this.at && p.until >= to));
      // Behind a long frame it goes on from where it was.
      const seconds = Math.min(0.1, Math.max(0, to - this.at) / 1000);
      this.at = Math.max(to, this.at);
      const go = (from: number, side: number): [speed: number, far: number] => {
        const end = side * KEY_SPEED, slow = side ? KEY_START : KEY_STOP, left = (from - end) * Math.exp(-seconds / slow);
        return [end + left, end * seconds + (from - end - left) * slow];
      };
      const [vx, x] = go(this.x, pull.x), [vy, y] = go(this.y, pull.y);
      this.x = vx;
      this.y = vy;
      by.x += x;
      by.y += y;
    }
    return by;
  }
}
