// Rival units that come into sight or go out of it during a turn. The engine sends the seen part of such a way, with a
// step's hidden end left out. Each unit walks only what this seat saw: it fades in at the first tile it was seen on and
// out at the last. A hidden tile must show in nothing here, so all of it is worked out from the seen tiles alone: there is
// no heading for a step with a hidden end, and no time for one either.
import { hexEq, hexToPixel, pixelToHex, tileIndex } from '../hex';
import type { Event, Hex, PlayerView, UnitView } from '../types';
import { stepNow, type CombatPlan, type FxStep } from './combatFx';
import { HEX_SIZE } from './grid';

/** How long a unit takes to fade in or out (ms). */
export const EDGE_MS = 300;
/** A blow it dealt or took is over this long after it lands. */
export const BLOW_MS = 650;

/** One stretch of the way that this seat saw, and whether the unit fades in before it and out after it. `first`: where it begins among the events. */
export interface Run { path: Hex[]; first: number; enters: boolean; leaves: boolean }
/** `gone`: the new view no longer lists it. `unit` is then as it was last seen, on its last seen tile. */
export interface Crossing { runs: Run[]; unit: UnitView; gone: boolean }
export type Crossings = ReadonlyMap<number, Crossing>;

/** What a frame needs of one such unit. Its steps carry its fades. `tiles`: all it was seen on, the last one first. */
export interface Edge { steps: FxStep[]; unit: UnitView; gone: boolean; tiles: Hex[] }
/** Of one seat's turn: no other view may show it. */
export interface EdgeTimes { units: ReadonlyMap<number, Edge>; end: number; seat?: number; turn?: number }

export function crossingsOf(events: readonly Event[], before: PlayerView | null, after: PlayerView): Crossings {
  const out = new Map<number, Crossing>();
  if (!before || before.me !== after.me) return out;
  const ways = new Map<number, { runs: { path: Hex[]; first: number }[]; open: boolean; hidden: boolean; first: boolean }>(), over = new Set<number>();
  for (const [i, e] of events.entries()) {
    if (e.type === 'UnitDestroyed') over.add(e.unit);
    if (e.type !== 'UnitMoved' || !e.from && !e.to) continue;
    let w = ways.get(e.unit);
    if (!w) ways.set(e.unit, w = { runs: [], open: false, hidden: false, first: !e.from });
    w.hidden ||= !e.from || !e.to;
    if (e.from && !w.open) w.runs.push({ path: [e.from], first: i });
    if (!e.from) w.runs.push({ path: [e.to!], first: i });
    else if (e.to) w.runs.at(-1)!.path.push(e.to);
    w.open = !!e.to;
  }
  const seen = (view: PlayerView, h: Hex) => !!view.tiles[tileIndex(h, view.width, view.height)]?.visible;
  for (const [id, { runs, open, hidden, first }] of ways) {
    // A fallen unit has its fall.
    if (over.has(id)) continue;
    const was = before.units.find((u) => u.id === id), is = after.units.find((u) => u.id === id);
    if (was && first) runs.unshift({ path: [was.pos], first: -1 });
    if (is && !open) runs.push({ path: [is.pos], first: events.length });
    // One that is gone for another reason, such as a Settler that founded its city, was in sight to the end.
    const enters = !was && (first || !seen(before, runs[0]!.path[0]!)), leaves = !is && (!open || !seen(after, runs.at(-1)!.path.at(-1)!));
    if (!hidden && !enters && !leaves || !is && !(was && leaves)) continue;
    out.set(id, {
      runs: runs.map((run, i) => ({ ...run, enters: i > 0 || enters, leaves: i < runs.length - 1 || leaves })),
      unit: is ?? { ...was!, pos: runs.at(-1)!.path.at(-1)! },
      gone: !is,
    });
  }
  return out;
}

/** Stands on one tile, or walks a path of them. One that only stands is never on its way: it ends before it begins. */
const stretch = (path: Hex[], t0: number, ms = 0): FxStep => {
  const way = (path.length > 1 ? path : [path[0]!, path[0]!]).map((h) => hexToPixel(h, HEX_SIZE));
  return { t0, t1: path.length > 1 ? t0 + ms : t0 - 1, path: way, from: way[0]!, to: way.at(-1)!, hexes: path };
};
/** A unit's stretches on its own clock, one after another: it fades in, walks, and fades out. `ms`: how long so many hexes take. `shows`: when the first may begin to show, if sooner than it sets off. */
export function lay(runs: readonly Run[], start: number, ms: (hexes: number) => number, shows = start): FxStep[] {
  let t = start;
  return runs.map(({ path, enters, leaves }, i) => {
    const from = i ? t : shows;
    if (enters) t = Math.max(t, from + EDGE_MS);
    const step = stretch(path, t, ms(path.length - 1));
    if (enters) step.enters = { from, to: from + EDGE_MS };
    t = Math.max(t, step.t1);
    if (leaves) step.leaves = { from: t, to: t += EDGE_MS };
    return step;
  });
}
/** When a step is over, with its fades. */
export const overAt = (s: FxStep) => s.leaves?.to ?? Math.max(s.t1, s.enters?.to ?? s.t1);

const edgesOf = (crossings: Crossings, stepsOf: (id: number, runs: Run[]) => FxStep[] | undefined): EdgeTimes => {
  const units = new Map<number, Edge>();
  for (const [id, { runs, unit, gone }] of crossings) {
    const steps = stepsOf(id, runs);
    if (steps?.length) units.set(id, { steps, unit, gone, tiles: runs.flatMap((r) => r.path).reverse() });
  }
  return { units, end: Math.max(0, ...[...units.values()].map((u) => overAt(u.steps.at(-1)!))) };
};
/** On a turn without a fight. */
export const edgeWalks = (crossings: Crossings, ms: (hexes: number) => number, view: PlayerView): EdgeTimes => ({ ...edgesOf(crossings, (_, runs) => lay(runs, 0, ms)), seat: view.me, turn: view.turn });
const planned = new WeakMap<CombatPlan, EdgeTimes>();
/** The same in a plan, whose steps have the fades already (`sortOut`). */
export function edgeOfPlan(plan: CombatPlan): EdgeTimes | undefined {
  if (!plan.crossings?.size) return undefined;
  let edge = planned.get(plan);
  if (!edge) planned.set(plan, edge = { ...edgesOf(plan.crossings, (id) => plan.moves.get(id)), seat: plan.seat, turn: plan.turn });
  return edge;
}

/** One in a melee, or taking a town. Only the stretch with its last blow keeps to the fight's rounds. Before it, one that was in sight stands on
 *  its first tile (`stood`) and fades out there. What comes `later` is on its own clock. `blows`: those of that stretch. */
interface Fighter { stood?: Hex; run?: Run; later: Run[]; last: Event; blows: Set<Event> }
export interface Sorted { events: Event[]; walkers: Map<number, Run[]>; fighters: Map<number, Fighter> }
/**
 * The events that set a fight's rounds, without the steps of units at the edge of sight. Those walk on their own clocks: a place among
 * everyone's steps would tell how long a unit was on its way in the dark.
 */
export function sortOut(events: Event[], crossings: Crossings, taken: readonly Hex[]): Sorted {
  const out: Sorted = { events, walkers: new Map(), fighters: new Map() }, keeps = new Map<number, [number, number]>();
  if (!crossings.size) return out;
  for (const [id, { runs }] of crossings) {
    const fights = events.flatMap((e, i): { e: Event; i: number; at?: Hex }[] => {
      if (e.type === 'UnitMoved') return e.unit === id && e.to && taken.some((h) => hexEq(h, e.to!)) ? [{ e, i, at: e.to }] : [];
      if (e.type !== 'Battle' || e.ranged) return [];
      return e.attacker === id ? [{ e, i, at: e.attacker_at }] : e.defender.kind === 'Unit' && e.defender.unit === id ? [{ e, i, at: e.at }] : [];
    });
    const last = fights.at(-1);
    if (!last) { out.walkers.set(id, runs); keeps.set(id, [0, 0]); continue; }
    const runOf = ({ i, at }: { i: number; at?: Hex }) => { const on = runs.filter((r) => r.path.some((h) => hexEq(h, at))); return on.findLast((r) => r.first <= i) ?? on[0]; };
    const run = runOf(last), k = run ? runs.indexOf(run) : runs.filter((r) => r.first <= last.i).length;
    out.fighters.set(id, { run, later: runs.slice(run ? k + 1 : k), last: last.e, blows: new Set(fights.filter((f) => run && runOf(f) === run).map((f) => f.e)),
      ...(k > 0 && !runs[0]!.enters && { stood: runs[0]!.path[0]! }) });
    keeps.set(id, run ? [run.first, runs[k + 1]?.first ?? Infinity] : [0, 0]);
  }
  out.events = events.filter((e, i) => {
    const keep = e.type === 'UnitMoved' && keeps.get(e.unit);
    return !keep || i >= keep[0] && i < keep[1];
  });
  return out;
}
/** A fighter's steps with its fades. `steps`: those it has in the rounds. `ready`, `done`: before its first blow of that stretch and after its last one. */
export function fighterSteps({ stood, run, later }: Fighter, steps: FxStep[], ready: number, done: number, ms: (hexes: number) => number): FxStep[] {
  const from = Math.min(steps[0]?.t0 ?? Infinity, ready), out = run ? steps.length ? steps.map((s) => ({ ...s })) : [stretch(run.path, from)] : [];
  let over = Math.max(done, steps.at(-1)?.t1 ?? done);
  if (run?.enters) out[0]!.enters = { from: from - EDGE_MS, to: from };
  if (run?.leaves) out.at(-1)!.leaves = { from: over, to: over += EDGE_MS };
  if (stood) {
    const to = out[0]?.enters?.from ?? from, stand = stretch([stood], to - EDGE_MS);
    out.unshift({ ...stand, leaves: { from: to - EDGE_MS, to } });
  }
  return [...out, ...lay(later, over, ms)];
}

/** How much of a unit is not there at `t`: 0 all of it is, 1 nothing. Where it is then: `stepPos`. */
export function veilAt(steps: readonly FxStep[], t: number): number {
  const gone = ({ from, to }: { from: number; to: number }) => { const k = Math.min(1, Math.max(0, (t - from) / (to - from))); return k * k * (3 - 2 * k); };
  let veil = Number(!!steps[0]?.enters);
  for (const { enters, leaves } of steps) {
    if (enters && t >= enters.from) veil = 1 - gone(enters);
    if (leaves && t >= leaves.from) veil = gone(leaves);
  }
  return veil;
}

/** Such a unit at one moment. `unit` is on the last tile of the stretch that it is on. */
export interface Shown { unit: UnitView; veil: number; gone: boolean; /** It fades out right after this step. */ leaves: boolean; /** Whether the 3D map has a tile in sight to stand it on. */ lit: boolean }
export function edgeNow(edge: EdgeTimes, view: PlayerView, t: number): Map<number, Shown> {
  return new Map([...edge.units].map(([id, { steps, unit, gone, tiles }]) => {
    const now = stepNow(steps, t);
    let k = steps.indexOf(now);
    while (steps[k + 1] && !steps[k + 1]!.enters) k++;
    const { hexes, to } = steps[k]!, pos = hexes?.at(-1) ?? pixelToHex(to.x, to.y, HEX_SIZE);
    return [id, { unit: { ...unit, pos }, veil: veilAt(steps, t), gone, leaves: !!now.leaves, lit: !gone || tiles.some((h) => view.tiles[tileIndex(h, view.width, view.height)]?.visible) }];
  }));
}
