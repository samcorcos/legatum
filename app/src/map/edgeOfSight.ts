// Rival units that come into sight or go out of it during a turn. The engine sends the seen part of such a way, with a
// step's hidden end left out. Each unit walks only what this seat saw: it fades in at the first tile it was seen on and
// out at the last. A hidden tile must show in nothing here, so all of it is worked out from the seen tiles alone: there is
// no heading for a step with a hidden end, and no time for one either.
import { tileIndex } from '../hex';
import type { Event, Hex, PlayerView, UnitView } from '../types';
import type { CombatPlan } from './combatFx';

/** How long a unit takes to fade in or out (ms). */
export const EDGE_MS = 300;
/** A blow it dealt or took is over this long after it lands. */
const BLOW_MS = 650, WIND_UP_MS = 350;

/** One stretch of the way that this seat saw, and whether the unit fades in before it and out after it. */
export interface Run { path: Hex[]; enters: boolean; leaves: boolean }
/** `gone`: the unit as last seen, on its last seen tile, if the new view no longer lists it. */
export interface Crossing { runs: Run[]; gone?: UnitView }
export type Crossings = ReadonlyMap<number, Crossing>;

interface Ramp { from: number; to: number; out: boolean }
interface Stretch { path: Hex[]; t0: number; ms: number }
/** The same on a clock. `tiles`: all it was seen on, the last one first. `walks`, where no fight has the steps: when each stretch begins. */
export interface Edge { ramps: Ramp[]; gone?: UnitView; tiles: Hex[]; walks: Stretch[] }
export interface EdgeTimes { units: ReadonlyMap<number, Edge>; end: number }
const tilesOf = (runs: Run[]) => runs.flatMap((r) => r.path).reverse();

export function crossingsOf(events: readonly Event[], before: PlayerView | null, after: PlayerView): Crossings {
  const out = new Map<number, Crossing>();
  if (!before || before.me !== after.me) return out;
  const ways = new Map<number, { runs: Hex[][]; open: boolean; hidden: boolean; first: boolean }>(), over = new Set<number>();
  for (const e of events) {
    if (e.type === 'UnitDestroyed') over.add(e.unit);
    if (e.type !== 'UnitMoved' || !e.from && !e.to) continue;
    let w = ways.get(e.unit);
    if (!w) ways.set(e.unit, w = { runs: [], open: false, hidden: false, first: !e.from });
    w.hidden ||= !e.from || !e.to;
    if (e.from && !w.open) w.runs.push([e.from]);
    if (!e.from) w.runs.push([e.to!]);
    else if (e.to) w.runs.at(-1)!.push(e.to);
    w.open = !!e.to;
  }
  const seen = (view: PlayerView, h: Hex) => !!view.tiles[tileIndex(h, view.width, view.height)]?.visible;
  for (const [id, { runs, open, hidden, first }] of ways) {
    // A fallen unit has its fall.
    if (over.has(id)) continue;
    const was = before.units.find((u) => u.id === id), is = after.units.find((u) => u.id === id);
    if (was && first) runs.unshift([was.pos]);
    if (is && !open) runs.push([is.pos]);
    // One that is gone for another reason, such as a Settler that founded its city, was in sight to the end.
    const enters = !was && (first || !seen(before, runs[0]![0]!)), leaves = !is && (!open || !seen(after, runs.at(-1)!.at(-1)!));
    if (!hidden && !enters && !leaves || !is && !(was && leaves)) continue;
    out.set(id, {
      runs: runs.map((path, i) => ({ path, enters: i > 0 || enters, leaves: i < runs.length - 1 || leaves })),
      ...(!is && { gone: { ...was!, pos: runs.at(-1)!.at(-1)! } }),
    });
  }
  return out;
}

/** On a turn without a fight: every such unit sets off as soon as it has faded in. `ms`: how long a way of so many hexes takes. */
export function edgeWalks(crossings: Crossings, ms: (hexes: number) => number): EdgeTimes {
  let end = 0;
  const units = new Map<number, Edge>([...crossings].map(([id, { runs, gone }]) => {
    let t = 0;
    const ramps: Ramp[] = [], fade = (out: boolean) => ramps.push({ from: t, to: t += EDGE_MS, out });
    const walks = runs.map(({ path, enters, leaves }) => {
      if (enters) fade(false);
      const walk = { path, t0: t, ms: path.length > 1 ? ms(path.length - 1) : 0 };
      t += walk.ms;
      if (leaves) fade(true);
      return walk;
    });
    end = Math.max(end, t);
    return [id, { ramps, gone, tiles: tilesOf(runs), walks }] as const;
  }));
  return { units, end };
}

/** How much later each step of a unit starts in a fight's rounds, so that it can fade first. One that fights keeps to the rounds. */
export function edgeDelays(crossings: Crossings, busy: (id: number) => boolean): Map<number, number[]> {
  const out = new Map<number, number[]>();
  for (const [id, { runs }] of crossings) {
    if (busy(id)) continue;
    let late = 0;
    out.set(id, runs.flatMap(({ path, enters }, i) => {
      late += enters ? EDGE_MS * (i ? 2 : 1) : 0;
      return path.slice(1).map(() => late);
    }));
  }
  return out;
}

const planned = new WeakMap<CombatPlan, EdgeTimes>();
/** The same in a plan, between the steps and the blows that are there. */
export function edgeOfPlan(plan: CombatPlan): EdgeTimes | undefined {
  if (!plan.crossings?.size) return undefined;
  const known = planned.get(plan);
  if (known) return known;
  let end = 0;
  const units = new Map<number, Edge>([...plan.crossings].map(([id, { runs, gone }]) => {
    const steps = plan.moves.get(id) ?? [], ramps: Ramp[] = [];
    const lands = [...plan.clashes.filter((c) => c.attacker === id || c.defender === id).map((c) => c.t),
      ...plan.shots.filter((s) => s.shooter === id || s.target === id).flatMap((s) => s.shooter === id ? [s.launch] : [s.launch + s.flight])];
    // Steps with no break between them are one glide.
    let k = 0, free = 0;
    const own = runs.map(({ path }) => {
      let legs = path.length - 1;
      const from = k;
      while (legs > 0 && k < steps.length) legs -= steps[k++]!.path.length - 1;
      return steps.slice(from, k);
    });
    runs.forEach(({ enters, leaves }, i) => {
      const [first] = own[i]!, next = own.slice(i + 1).flat()[0]?.t0 ?? Infinity;
      if (enters) {
        const to = Math.max(free, first?.t0 ?? Math.min(Math.max(free, plan.volley) + EDGE_MS, ...lands.map((t) => t - WIND_UP_MS)));
        ramps.push({ from: Math.max(free, to - EDGE_MS), to, out: false });
        free = to;
      }
      free = Math.max(free, own[i]!.at(-1)?.t1 ?? 0);
      if (leaves) {
        const from = Math.max(free, first ? 0 : i ? 0 : plan.volley, ...lands.filter((t) => t < next).map((t) => t + BLOW_MS)), room = (next - free) / 2;
        const start = Math.min(from, Math.max(free, next - 2 * EDGE_MS), free + room);
        ramps.push({ from: start, to: free = start + Math.min(EDGE_MS, room), out: true });
      }
    });
    end = Math.max(end, free);
    return [id, { ramps, gone, tiles: tilesOf(runs), walks: [] }] as const;
  }));
  const times = { units, end };
  planned.set(plan, times);
  return times;
}

/** How much of a unit is not there at `t`: 0 all of it is, 1 nothing. */
export function veilAt(ramps: readonly Ramp[], t: number): number {
  let veil = Number(!ramps[0]?.out);
  for (const { from, to, out } of ramps) {
    if (t < from) break;
    const k = to > from ? Math.min(1, (t - from) / (to - from)) : 1, e = k * k * (3 - 2 * k);
    veil = out ? e : 1 - e;
  }
  return veil;
}
/** The stretch a unit walks at `t`, or stands at an end of. */
export const walkAt = (walks: Stretch[], t: number) => walks.findLast((w, i) => !i || t >= w.t0 - EDGE_MS)!;
