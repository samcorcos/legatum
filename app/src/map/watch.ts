import { isBarbarian } from '../barbarians';
import { unitClass } from '../data';
import { atWar } from '../diplomacy';
import { unmetSeats } from '../empires';
import { distance } from '../hex';
import type { Hex, PlayerView, UnitKind, UnitView } from '../types';
import { world } from './combatFx';

/** An enemy this near always holds a unit's eye, also on a march. */
const NEAR = 3;
/** An army turns to the front from this far. */
const FRONT = 8;

interface Foe { pos: Hex; owner: number; fights: boolean }

/** Which way a piece on `from` faces to look at `to` (`Pose::heading` in crates/render/src/board.rs). */
function toward(from: Hex, to: Hex): number {
  const a = world(from), b = world(to);
  return Math.atan2(a.x - b.x, b.y - a.y);
}

/** Whether units of these two owners would fight, as far as this seat may know: an empire in `unmet` shows neither its wars nor its people. */
export function hostile(view: PlayerView, unmet: ReadonlySet<number>, a: number, b: number): boolean {
  if (a === b || unmet.has(a) || unmet.has(b) || !atWar(view, b, a)) return false;
  // Barbarians and the Celts leave each other alone.
  const celts = [a, b].some(id => view.players.find(p => p.id === id)?.faction === 'Celts');
  return !(celts && (isBarbarian(a) || isBarbarian(b)) && !view.rule_experiments?.faction_rules_off?.includes('celts_barbarian_peace'));
}

/** Of the nearest foes, those who can fight, and of these the one in the middle. */
function pick(from: Hex, foes: readonly Foe[]): number {
  const armed = foes.filter(f => f.fights), ways = (armed.length ? armed : foes).map(f => toward(from, f.pos));
  const x = ways.reduce((sum, w) => sum + Math.cos(w), 0), y = ways.reduce((sum, w) => sum + Math.sin(w), 0);
  const middle = (w: number) => Math.cos(w) * x + Math.sin(w) * y;
  return ways.reduce((best, w) => middle(w) > middle(best) + 1e-6 ? w : best);
}

const known = new WeakMap<PlayerView, ReadonlyMap<number, number>>();
/** Which way each unit faces at rest: to the enemy beside it, along its march, or to the front. One with nothing to look at is left out,
 *  and stands as its pack has it. Only what this seat sees counts, so nobody's facing gives away a unit in the fog. */
export function watches(view: PlayerView): ReadonlyMap<number, number> {
  const before = known.get(view);
  if (before) return before;
  const out = new Map<number, number>(), wars = new Map<number, boolean>();
  // A save with the old permanent War has no record of who has met.
  const unmet: ReadonlySet<number> = view.diplomacy?.legacy ? new Set() : unmetSeats(view);
  const fights = (a: number, b: number) => {
    const key = a * 256 + b;
    let war = wars.get(key);
    if (war === undefined) wars.set(key, war = hostile(view, unmet, a, b));
    return war;
  };
  const foes: Foe[] = [
    ...view.units.map(u => ({ pos: u.pos, owner: u.owner, fights: u.military })),
    ...view.cities.map(c => ({ pos: c.pos, owner: c.owner, fights: true })),
  ];
  const facing = (u: UnitView): number | undefined => {
    let least = FRONT, nearest: Foe[] = [];
    if (u.military) for (const f of foes) {
      const far = distance(u.pos, f.pos);
      if (!far || far > least || !fights(u.owner, f.owner)) continue;
      if (far < least) { least = far; nearest = []; }
      nearest.push(f);
    }
    const next = u.path?.find(h => distance(u.pos, h) > 0) ?? (u.goto && distance(u.pos, u.goto) > 0 ? u.goto : undefined);
    if (next && (!nearest.length || least > NEAR)) return toward(u.pos, next);
    return nearest.length ? pick(u.pos, nearest) : undefined;
  };
  for (const u of view.units) {
    if (unitClass(u.kind as UnitKind) === 'Air') continue;
    const way = facing(u);
    if (way !== undefined) out.set(u.id, way);
  }
  known.set(view, out);
  return out;
}
