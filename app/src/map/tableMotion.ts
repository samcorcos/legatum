// How the view of the 3D table moves: every pace and curve of it is here. The flat map keeps its own, in MapCanvas.
// What the player asks for is a goal, and the view follows it: it sets off softly, never passes the goal, and all of it
// goes by the clock, so that it is as fast on any screen and after a slow frame.
import type { Point, Stance } from './view';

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

/** The share of a glide done at a share `k` of its time. The flat map sets off at full speed; the table takes a moment to. */
export function glideShare(k: number, table: boolean): number {
  if (!table) return 1 - (1 - k) ** 3;
  const done = (t: number) => 1 - (1 + 6.5 * t) * Math.exp(-6.5 * t);
  return done(k) / done(1);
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
  /** The player asks for another stance, with an Option drag or with a button. */
  toward(drag: boolean): void { this.rate = drag ? DRAG_RATE : PRESS_RATE; }
  /** How the table stands at `now`, on its way to `to`. It is there once this is `to` itself. */
  step(to: Stance, now: number): Stance {
    const seconds = Math.max(0, now - this.last) / 1000;
    this.last = Math.max(now, this.last);
    // The shorter way round.
    const round = this.turn.at + (((to.turn - this.turn.at + 180) % 360 + 360) % 360 - 180);
    this.lean = approach(this.lean, to.lean, this.rate, seconds);
    this.turn = approach(this.turn, round, this.rate, seconds);
    if (Math.abs(to.lean - this.lean.at) < 0.01 && Math.abs(round - this.turn.at) < 0.01) return to;
    return { lean: this.lean.at, turn: this.turn.at };
  }
}

/** A pinch is held closely. A wheel's steps, and two fingers that slide, run together. */
const PINCH_RATE = 50, WHEEL_RATE = 32;

/** The view on its way to another zoom, with one place of the ground held under one point of the screen. */
export class Zooming {
  /** The logarithm of the zoom, so that it grows by the same share all the way. */
  private zoom: Mover;
  private last: number;
  private rate = WHEEL_RATE;
  goal: number;
  constructor(from: number, readonly ground: Point & { z: number }, readonly at: Point, now: number, before?: Zooming) {
    this.zoom = { at: Math.log(from), speed: before?.zoom.speed ?? 0 };
    this.goal = from;
    this.last = before?.last ?? now;
  }
  toward(goal: number, pinch: boolean): void {
    this.goal = goal;
    this.rate = pinch ? PINCH_RATE : WHEEL_RATE;
  }
  /** The zoom at `now`. It is there once this is `goal` itself. */
  step(now: number): number {
    const to = Math.log(this.goal);
    this.zoom = approach(this.zoom, to, this.rate, Math.max(0, now - this.last) / 1000);
    this.last = Math.max(now, this.last);
    return Math.abs(to - this.zoom.at) < 0.0003 ? this.goal : Math.exp(this.zoom.at);
  }
}

/** How fast held keys move the view, in px a second, and how many seconds it takes most of the way to that speed and back to rest. */
const KEY_SPEED = 1200, KEY_START = 0.06, KEY_STOP = 0.035;

/** A key let go sooner than this moves the view as if it had been held as long: about 12 px. */
export const SHORT_PRESS_MS = 14;

/** The view under held keys. `held`: which way they pull, each -1, 0 or 1. */
export class Drifting {
  private x = 0;
  private y = 0;
  private last: number;
  constructor(now: number) { this.last = now; }
  get resting(): boolean { return Math.hypot(this.x, this.y) < 12; }
  /** How far the ground moves on the screen until `now`. */
  step(held: Point, now: number): Point {
    // Behind a long frame it goes on from where it was.
    const seconds = Math.min(0.1, Math.max(0, now - this.last) / 1000);
    this.last = Math.max(now, this.last);
    const way = (from: number, pull: number): [speed: number, far: number] => {
      const to = pull * KEY_SPEED, slow = pull ? KEY_START : KEY_STOP, left = (from - to) * Math.exp(-seconds / slow);
      return [to + left, to * seconds + (from - to - left) * slow];
    };
    const [vx, x] = way(this.x, held.x), [vy, y] = way(this.y, held.y);
    this.x = vx;
    this.y = vy;
    return { x, y };
  }
}
