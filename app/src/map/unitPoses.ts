import { isWaterTerrain, unitClass } from '../data';
import { pixelToHex, tileIndex } from '../hex';
import type { Hex, PlayerView, Terrain, UnitKind, UnitView } from '../types';
import { shownPlane } from './aircraftHud';
import { asPiece, flightHeight, flyersOf, sighted, type AirLook, type AirSpot, type Flyer } from './airFlights';
import { deathPos, DEATH_MS, fallenAway, fallTimes, flinch, fxUnits, glideEase, hpAt, lungeAmount, lungeReach, lungeTimes, SOLID_PACE, stepPos, WIND_UP_MS, world, type CombatPlan, type FxClash, type FxDeath, type FxShot, type FxStep, type Pt, type ShotKind } from './combatFx';
import { edgeOfPlan, overAt, type EdgeTimes } from './edgeOfSight';
import { AIR_BEHIND, AIR_BESIDE, AIR_BESIDE_HEADING, BESIDE_AIR, HEX_SIZE, pieceOffset, townStack } from './grid';
import { gunTurn, isArmourKind, isStaticMountBase, mountFactions } from './gunKind';
import type { RenderInput } from './render';
import { ELEPHANT_ASIDE, elephantWithGear, unitPiece, type UnitPiece } from './unitModel';
import { watches } from './watch';

// Solid pieces for the painted tokens' own clock and places. Every unit in sight gets one row on every frame, whatever
// else is going on and however far away the view is. One who goes aboard or ashore gets a second for the boat (`shoreOf`).

/** A unit on its way: the hexes it walks, and the eased share behind the base and the linear share for the feet. */
export interface Walk { path: readonly Hex[]; share: number; elapsed: number }

/** crates/render/src/board.rs, `Pose::read`. */
const enum Clip { Rest, Walk, Strike, Hit, Fall, Advance = 6, Close = 7 }
/** Added to the clip of an aircraft in the air, which has no stand. Its height is where the others have what they walk, and its bank where they have how far. */
const ALOFT = 8;
const IN_THE_AIR: Record<AirSpot['clip'], Clip> = { cruise: Clip.Rest, strike: Clip.Strike, fall: Clip.Fall };
/** Share of a strike at which it lands. */
export const CONTACT = 0.35;
const STRIKE_MS = 1000;
const HIT_MS = 620;
/** Vehicles, and guns with their powder beside them. One that is lost burns. */
export const MACHINES: ReadonlySet<string> = new Set(['FieldCannon', 'Howitzer', 'Artillery', 'RocketArtillery', 'EarlyTank', 'Tank', 'MainBattleTank', 'MechanisedInfantry', 'CombatDrone', 'HunterKiller', 'AutonomousArmour']);
/** Strength of each kind of shot. All but tracked and wheeled vehicles add three world units before scaling. */
const SHOVE: Record<ShotKind, number> = { arrows: 2, bolts: 3, shot: 3, stone: 6, ball: 6, shell: 7, rocket: 8, drone: 5, bombs: 5 };
const SHOVE_MS = 560, SHOVE_MOST = 9;
/** How far a body gives under a blow, for each unit of its height, at the hardest shove and under several blows at once. */
const BENDS = 0.24, ROCKS = 0.05, LEAN_MOST = 0.3;
/** How far its own shot rocks a machine back. */
const KICKS: Partial<Record<UnitKind, number>> = { FieldCannon: 0.04, Howitzer: 0.05, Artillery: 0.05, RocketArtillery: 0.035, EarlyTank: 0.04, Tank: 0.07, MainBattleTank: 0.07, MechanisedInfantry: 0.025, AutonomousArmour: 0.045 };
/** When the gun reaches the end of its recoil, and when it settles. */
const DEEP_MS = 70, LEAN_MS = 600;
/** Share of a shove taken by a vehicle, and the share there is room for before a town or beside a partner. */
const HEAVY = 0.3, TIGHT = 0.35;
/** How far apart two of one side keep as one attacks or walks past the other, middle to middle, in world units. */
const PASS = 21;
/** How far behind the blow of a lunge the partner stands by then, so that its figure doesn't hide the one that strikes. */
const BEHIND = 18;
/** How long before he must be out of the way a partner starts to give way, and how long the way back takes. */
const YIELD_MS = 200, REJOIN_MS = 300;
/** How finely the paths of the two are followed. */
const SAMPLE_MS = 16;
/** How much of a hex's time before the blow a walk gives way to the strike: the blow lands half-way over the hex, so its wind-up is the end of the charge. */
const CHARGE = 0.45;
/** A body turns to its mark, and later back to rest. Both run on the frame clock. */
const TURN_MS = 220;
const RETURN_MS = 420;
const CORNER_MS = 80;
/** How gently one at rest turns to another enemy: most of the way in twice this. */
const WATCH_MS = 160;
const SLIP_MS = 90;

interface Beat { clip: Clip.Strike | Clip.Hit; from: number; at: number; to: number; heading: number; shove: number; /** It only shoves and tips him: he goes on with the strike that it answers. */ answer?: true }
interface Member { unit: UnitView; death?: number; atContact?: boolean; /** One that went out of sight: when the last of it was gone, and the last tile of its way that is still in sight. */ until?: number; ground?: number }
/** Whether two players are one side: the same one, or on one permanent team, whose units share hexes too. */
type Allied = (a: number, b: number) => boolean;
/** Dust a machine left on a tile, how long ago, and how fast it went (1 is its usual pace). */
interface Puff { x: number; y: number; ms: number; big: number; seed: number; tile: number }
/** What a machine that rolls does besides, for as long as it rolls. */
interface Rolling {
  /** Which way it is drawn. It turns `from` one angle to `Memory.facing`, or back again, and neither ever jumps by a full turn. */
  way: number; from: number; out: boolean;
  /** Turning back from this march: how long it takes, and when it begins on the clock of a replay. */
  back?: { ms: number; at?: number };
  /** The crew that pushed gets up, or the barrel folded for the road comes up: how long that still takes, how long it takes in all, how far it
   *  was bent or folded on the last frame (0 to 1), and how many hexes it had gone. */
  rises?: { ms: number; long: number; folded: number; walked: number; legs: number };
  /** The ground covered since its last puff of dust. */
  since: number;
  puffs: Puff[];
}
interface Memory { /** The step it was on, of one at the edge of sight. */ edge?: FxStep; /** Which way it faces at rest, if not as its pack has it (`watches`). */ watch?: number; kind: string; at: Pt; state: string; slip: Pt; gear?: Pt; facing: number; turn: number; rolled: number; rolling?: Rolling; road?: readonly unknown[]; done: number; /** The middle of the hex a winner is walking onto, and how far a blow or a passer has pushed him off his way. */ enters?: Pt; off?: Pt; eases?: Pt; /** How soon a winner begins to turn back (ms on the clock of the replay). */ turnsIn?: number; gone?: Pt; pace: Pt; usual: Pt; fall?: number; /** Which way the boat points that lets him off, and how far it has turned there. */ bow?: { facing: number; turn: number } }

const clamp = (k: number) => Math.max(0, Math.min(1, k));
const smooth = (k: number) => { const c = clamp(k); return c * c * (3 - 2 * c); };
const heading = (from: Pt, to: Pt) => Math.atan2(from.x - to.x, to.y - from.y);
const span = (from: Pt, to: Pt) => Math.hypot(to.x - from.x, to.y - from.y);

/** A city of this size keeps its garrison inside (`plan::wide` in crates/render). A smaller one's stands before it. */
const WIDE_FROM = 8;
/** Where a unit's siege gear stands from the middle of the hex, in world units: beside it, toward the player, and inside the hex. */
function gearSpot(kind: UnitKind, stacked: boolean, town: boolean): Pt {
  const wide = unitClass(kind) === 'Mounted';
  // The board reckons with these two (`GEAR_ALONE` and `GEAR_PAIRED` in crates/render/src/board.rs).
  if (town) return stacked ? { x: 2, y: 24.5 } : { x: 22.5, y: 12 };
  return stacked ? { x: wide ? 5 : 14, y: wide ? 21 : 17 } : { x: wide ? 23 : 20, y: wide ? 6 : 5 };
}

/** The same for a War Elephant alone on open ground: far enough for so long an animal to turn. */
const ELEPHANT_GEAR: Pt = { x: 23, y: 13.2 };

/** The tile a piece may stand on: one this seat sees. */
function footing(view: PlayerView, h: Hex): number {
  const i = tileIndex(h, view.width, view.height);
  return view.tiles[i]?.visible ? i : -1;
}

const beatLists = new WeakMap<CombatPlan, Map<number, Beat[]>>();
function beatsOf(plan: CombatPlan): Map<number, Beat[]> {
  const known = beatLists.get(plan);
  if (known) return known;
  const beats = new Map<number, Beat[]>();
  const add = (id: number | null, b: Beat) => { if (id != null) beats.set(id, [...beats.get(id) ?? [], b]); };
  const strike = (id: number | null, at: number, from: Pt, to: Pt) =>
    add(id, { clip: Clip.Strike, from: Math.max(0, at - WIND_UP_MS), at, to: at + STRIKE_MS * (1 - CONTACT), heading: heading(from, to), shove: 0 });
  const hit = (id: number | null, at: number, from: Pt, to: Pt, shove: number) =>
    add(id, { clip: Clip.Hit, from: Math.max(0, at - TURN_MS), at, to: at + HIT_MS, heading: heading(to, from), shove });
  for (const s of plan.shots) {
    strike(s.shooter, s.launch, s.from, s.to);
    if (s.hit) hit(s.target, s.launch + s.flight, s.from, s.to, SHOVE[s.kind]);
  }
  for (const c of plan.clashes) {
    strike(c.attacker, c.t, c.from, c.to);
    if (c.hit) hit(c.defender, c.t, c.from, c.to, c.mounted || c.armour ? 7 : 5);
  }
  for (const c of plan.answers ?? []) {
    // One who has only just struck a blow of his own doesn't begin another: the clip would start over in the middle of it.
    if (!plan.clashes.some(o => o.attacker === c.attacker && o.t <= c.t && o.t > c.t - WIND_UP_MS)) strike(c.attacker, c.t, c.from, c.to);
    add(c.defender, { clip: Clip.Hit, from: c.t, at: c.t, to: c.t + HIT_MS, heading: heading(c.from, c.to) + Math.PI, shove: 5, answer: true });
  }
  // Of two at the same moment, the blow it deals goes before the one it takes.
  for (const list of beats.values()) list.sort((a, b) => a.at - b.at || Number(a.clip === Clip.Strike) - Number(b.clip === Clip.Strike));
  beatLists.set(plan, beats);
  return beats;
}

/** The hex a unit stands on at `t`, on its way through the fight or where the turn leaves it. */
function hexOf(u: UnitView, plan: CombatPlan, t: number): Hex {
  const steps = plan.moves.get(u.id);
  if (!steps?.length) return u.pos;
  const at = stepPos(steps, t);
  return pixelToHex(at.x, at.y, HEX_SIZE);
}
/** The same for one in the fight, whose body stays where it fell. */
const whereabouts = ({ unit, death = Infinity }: Member, plan: CombatPlan, t: number) => hexOf(unit, plan, Math.min(t, death));
/** How much of a shove there is room for where the blow lands, whatever the unit does afterwards. */
function roomFor(b: Beat, u: UnitView, everyone: readonly Member[], view: PlayerView, plan: CombatPlan, allied: Allied): number {
  const here = hexOf(u, plan, b.at), same = (h: Hex) => h.q === here.q && h.r === here.r;
  // An enemy in the hex is the one that struck.
  return view.cities.some(c => same(c.pos)) || everyone.some(m => m.unit.id !== u.id && allied(m.unit.owner, u.owner) && !(m.death! <= b.at) && same(hexOf(m.unit, plan, b.at))) ? TIGHT : 1;
}
/** Vehicles flinch and rock. Other pieces scale both the step back and the bend by weight. */
type Give = number | 'vehicle';
function giveOf({ kind, faction }: UnitPiece): Give {
  if (isStaticMountBase(kind) && mountFactions[kind] === faction) return 0.65;
  if (isArmourKind(kind) || kind === 'MechanisedInfantry' || kind === 'RocketArtillery') return 'vehicle';
  if (kind === 'CombatDrone' || unitClass(kind) === 'Air') return 0.65;
  if (MACHINES.has(kind)) return 0.75;
  return unitClass(kind) === 'Mounted' ? 0.85 : 1;
}

// A fatal melee hit can still push the defender on the frame his fall begins.
const tooLate = (b: Beat, m: Member) => m.death !== undefined && (m.atContact ? b.at > m.death : b.at >= m.death);

/** The base follows the body. A vehicle reaches the end of its shorter shove in 60 ms. */
function shoved(beats: readonly Beat[], t: number, member: Member, weight: Give, room: (b: Beat) => number): Pt {
  if (!beats.length) return { x: 0, y: 0 };
  const vehicle = weight === 'vehicle';
  const whole = { x: 0, y: 0 }, given = { x: 0, y: 0 }, shake = { x: 0, y: 0 };
  for (const b of beats) {
    const dt = t - b.at;
    if (!b.shove || dt <= 0 || dt >= SHOVE_MS || tooLate(b, member)) continue;
    const dx = Math.sin(b.heading), dy = -Math.cos(b.heading);
    // Keep the shake from fxUnits on vehicles. Elsewhere remove it without disturbing a lunge or shot. An answer has none.
    const f = vehicle || b.answer ? 0 : flinch(dt);
    shake.x += dx * f; shake.y += dy * f;
    const k = vehicle ? b.shove * (dt < 60 ? 1 - (1 - dt / 60) ** 2 : 1 - smooth((dt - 60) / (SHOVE_MS - 60)))
      : Math.min(SHOVE_MOST, 3 + b.shove) * smooth(dt / 100) * (1 - smooth((dt - 160) / (SHOVE_MS - 160)));
    const x = dx * k, y = dy * k, give = room(b) * (vehicle ? HEAVY : weight);
    whole.x += x; whole.y += y;
    given.x += x * give; given.y += y * give;
  }
  const k = Math.min(1, SHOVE_MOST / (Math.hypot(whole.x, whole.y) || 1));
  return { x: given.x * k - shake.x, y: given.y * k - shake.y };
}

/** How much recoil remains after a gun fires or a vehicle takes a hit. */
function spring(dt: number): number {
  if (dt < DEEP_MS) return smooth(dt / DEEP_MS);
  const k = (dt - DEEP_MS) / (LEAN_MS - DEEP_MS);
  return (1 - k) ** 2 * Math.cos(Math.PI * k);
}
/** The upper body takes the blow first, then braces a little forward while the base returns. */
function brace(dt: number): number {
  if (dt < 120) return smooth(dt / DEEP_MS);
  if (dt < 400) return 1 - 1.08 * smooth((dt - 120) / 280);
  return -0.08 * (1 - smooth((dt - 400) / (LEAN_MS - 400)));
}
/** How far a piece leans at `t`, for each unit of its height, away from the blows it took and from its own shots. */
function leaning(beats: readonly Beat[], t: number, member: Member, kind: UnitKind, give: Give): Pt {
  if (!beats.length) return { x: 0, y: 0 };
  const out = { x: 0, y: 0 };
  for (const b of beats) {
    if (tooLate(b, member)) continue;
    const dt = t - b.at;
    if (dt <= 0 || dt >= LEAN_MS) continue;
    const k = b.clip === Clip.Strike ? spring(dt) * (KICKS[kind] ?? 0)
      : give === 'vehicle' ? spring(dt) * ROCKS * Math.min(1, 0.4 + b.shove / 12)
      : give * BENDS * Math.min(1, 0.6 + b.shove / 16) * brace(dt);
    out.x += Math.sin(b.heading) * k; out.y -= Math.cos(b.heading) * k;
  }
  const k = Math.min(1, LEAN_MOST / (Math.hypot(out.x, out.y) || 1));
  return { x: out.x * k, y: out.y * k };
}

/** How far a piece leans, for each unit of its height, as it sets off, turns or stops at its usual pace. A rider and an aircraft lean into it, a vehicle's body the other way.
 *  Who goes on foot, or on a boat, doesn't. */
/** A machine is heavy: its body stays behind as it sets off, and runs on as it stops. The tall and the light ones do it less. */
const DIPS: Partial<Record<UnitKind, number>> = {
  FieldCannon: -0.17, Howitzer: -0.17, Artillery: -0.17, RocketArtillery: -0.15,
  EarlyTank: -0.22, Tank: -0.26, MainBattleTank: -0.26, MechanisedInfantry: -0.2, AutonomousArmour: -0.24,
};
/** Which way they rest (`base.rest` in their packs). */
const restsAt = (kind: UnitKind) => kind === 'MechanisedInfantry' ? 2.6 : kind === 'Artillery' ? -0.55 : -0.8;
const BOAT_RESTS = -0.8;
/** The short way round. */
const short = (angle: number) => Math.atan2(Math.sin(angle), Math.cos(angle));
/** The most of that, for a quick march. */
const DIPS_MOST = 0.27;
/** It begins to turn back to how it rests in the last part of a hex, as it slows down, and is done well after it stands. */
const TURNS_FROM = 0.4, TURNS_BACK_MS = 800;
/** Who is ready for the road only while it rolls: a crew bends to the wheel, and the others fold their barrel, trails or rack. How long each takes
 *  to come up again once it stands (ms), and at the least when a blow or a step follows at once. It begins that much sooner then. */
const FOLDS: Partial<Record<UnitKind, { ms: number; least: number }>> = {
  FieldCannon: { ms: 220, least: 60 }, Howitzer: { ms: 300, least: 200 }, Artillery: { ms: 300, least: 200 }, RocketArtillery: { ms: 300, least: 200 },
};
/** The board blends the first and the last part of a march, in hexes, with how the piece stands (`march::step`). Folding takes this much of a hex's time. */
const FOLDS_IN = 0.125, FOLDS_OVER = 0.3;
/** Dust: how far apart, how long it hangs, and the most of it at once. */
const DUST_BACK = 23, DUST_APART = 9, DUST_MS = 480, DUST_MOST = 10;
const RIDES = 0.17, BANKS = 0.48, PACE = HEX_SIZE * Math.sqrt(3) / SOLID_PACE.step;
/** How soon its body takes up a new pace, and how soon it settles in it. */
const TAKES_MS = 70, SETTLES_MS = 200;
function carried(kind: UnitKind): number {
  const of = unitClass(kind);
  return of === 'Air' || kind === 'CombatDrone' ? BANKS : MACHINES.has(kind) ? DIPS[kind] ?? 0 : of === 'Mounted' ? RIDES : 0;
}

/** The painter's order of the units on one hex. */
const inOrder = (a: Pick<UnitView, 'id' | 'military'>, b: Pick<UnitView, 'id' | 'military'>) => Number(b.military) - Number(a.military) || a.id - b.id;
/** When a beat takes over. One that would begin during a walk lets the walk go on, a strike's until just before the blow. */
function starts(b: Beat, steps: readonly FxStep[] | undefined): number {
  const road = steps?.find(s => s.t0 < b.from && s.t1 > b.from);
  return road ? Math.min(road.t1, b.clip === Clip.Strike ? Math.max(b.from, b.at - CHARGE * (road.t1 - road.t0) / (road.path.length - 1)) : b.at) : b.from;
}

/** A step onto a hex where someone is still falling: it stops at the edge until the body lies, and goes on as it fades (`fallTimes`). */
interface Wait { until: number; end: number; strike?: Beat; drive?: boolean; /** Only for a winner on foot or mounted with nothing else to do: when he begins to turn back to how he stands. */ turns?: number }
/** The least time the half hex over a body takes, and how long a winner takes over it if nothing hurries him. */
const HURRY_MS = 238, STEP_IN_MS = 500;
/** After the blow, a winner on foot or mounted sets off once nine tenths of the body are gone, and is there as soon as any other. */
const LEAVES_MS = 982;
/** How long before he is there he begins to turn back, on foot or mounted, and how long after it his legs go on stepping. */
const TURNS_EARLY_MS = { foot: 250, mounted: 200 }, STEPS_ON_MS = 252;
/** The least time in which a man on foot takes two steps there. */
const TWO_STEPS_MS = 400;
const waitLists = new WeakMap<CombatPlan, Map<FxStep, Wait>>();
const edgeOf = (s: FxStep) => 1 - 0.5 / (s.path.length - 1);
const eased = (s: FxStep, t: number) => glideEase((t - s.t0) / (s.t1 - s.t0), s.path.length - 1);
function waitsOf(plan: CombatPlan): Map<FxStep, Wait> {
  const known = waitLists.get(plan);
  if (known) return known;
  const waits = new Map<FxStep, Wait>();
  const { enter, entered, lies, gone } = fallTimes(plan), bodies = plan.deaths.map(d => ({ id: d.unit.id, at: deathPos(plan, d), atContact: d.atContact, fell: d.t - (d.late ?? 0), until: d.t + enter, end: d.t + entered }));
  for (const [id, steps] of plan.moves) steps.forEach((s, i) => {
    if (s.t1 <= s.t0) return;
    const won = (b: typeof bodies[number]) => b.atContact && plan.clashes.find(c => !c.lunge && c.attacker === id && c.defender === b.id && c.t === b.fell && c.t >= s.t0);
    const body = bodies.filter(b => b.id !== id && Math.hypot(b.at.x - s.to.x, b.at.y - s.to.y) < HEX_SIZE / 2 && b.fell <= s.t1)
      .sort((a, b) => b.end - a.end || Number(!!won(b)) - Number(!!won(a)))[0];
    // Someone who marches on soon hurries over the rest, or has no time to wait at all.
    // A vehicle can win a city without a unit falling there. Only its drive waits, not the capture.
    const win = (body && won(body)) || plan.clashes.find(c => c.vehicle === 'advance' && c.atCity &&
      c.attacker === id && c.t >= s.t0 && c.t <= s.t1 && span(c.to, s.to) < 1);
    if (!body && !win) return;
    const next = steps[i + 1]?.t0 ?? Infinity;
    let end = Math.min(body?.end ?? Infinity, next);
    let until = body?.until ?? 0;
    let strike: Beat | undefined;
    let turns: number | undefined;
    if (win) {
      // About a quarter of the body remains this far into the smooth fade.
      const fades = win.t + lies + (gone - lies) * 0.68, there = fades + STEP_IN_MS;
      // He is there before he goes on, or falls there himself.
      end = Math.min(there, next, plan.deaths.find(d => d.unit.id === id && d.t > win.t)?.t ?? Infinity);
      // Only the winner draws back his weapon while he waits. Leave a later strike its full wind-up.
      for (const b of beatsOf(plan).get(id) ?? []) if (b.clip === Clip.Strike) {
        if (b.at === win.t) strike = b;
        if (b.at > win.t) end = Math.min(end, starts(b, steps));
      }
      // Only one who has nothing else to do until his last step sets off later, draws his weapon back over that wait and turns as he arrives.
      const free = there + STEPS_ON_MS;
      if (win.walksIn && end === there && next >= free && !plan.deaths.some(d => d.unit.id === id && d.t > win.t && d.t < free)
        && !(beatsOf(plan).get(id) ?? []).some(b => b.at > win.t && b.from < free)) turns = there - (win.mounted ? TURNS_EARLY_MS.mounted : TURNS_EARLY_MS.foot);
      until = Math.min(turns === undefined ? fades : win.t + LEAVES_MS, end - HURRY_MS);
      // A vehicle fires from home and crosses a whole hex. Keep the existing charge on
      // a continuous march or if the next order leaves less than a normal step to drive.
      const driveAt = win.t + 730;
      if (win.vehicle && s.path.length === 2 && end - driveAt >= s.t1 - s.t0) {
        waits.set(s, { until: driveAt, end, strike, drive: true });
        return;
      }
    }
    if (body && until >= body.until && end - until >= HURRY_MS && eased(s, until) > edgeOf(s)) waits.set(s, { until, end, strike, turns });
  });
  waitLists.set(plan, waits);
  return waits;
}
/** Whether a unit's weapon is home long before its strike clip ends (measured on the packs in recovery.test.ts). */
export function homeEarly({ kind, faction, raider }: UnitPiece): boolean {
  switch (kind) {
    case 'Spearman': return !raider && faction !== 'Sparta' && faction !== 'Aztecs';
    case 'Knight': return faction !== 'India' && faction !== 'Mongols';
    default: return kind === 'Horseman' || kind === 'Cataphract';
  }
}
/** How far the winner has drawn back his weapon, a share `k` of his wait after the thrust. One that is home early gets most of the
 *  wait for the first part of the way, so that he never stands frozen before he sets off. */
const recovery = (piece: UnitPiece, k: number) => !homeEarly(piece) ? k : k < 0.85 ? k / 0.85 * 0.615 : 0.615 + 0.385 * (k - 0.85) / 0.15;
/** The share of a step behind its unit. */
function shareOf(s: FxStep, wait: Wait | undefined, t: number): number {
  if (!wait) return eased(s, t);
  if (wait.drive) return smooth((t - wait.until) / (wait.end - wait.until));
  const edge = edgeOf(s);
  return t < wait.until ? Math.min(eased(s, t), edge) : edge + (1 - edge) * smooth((t - wait.until) / (wait.end - wait.until));
}

/** Whether something takes over from blow `i` before its clip has run: a later blow, its own strike, its death, or a wait at a body.
 *  The board can't blend one clip into another, so the clip would break off in the middle of a pose. */
function cutShort(beats: readonly Beat[], i: number, death: number | undefined, steps: readonly FxStep[] | undefined, waits: ReadonlyMap<FxStep, Wait> | null | undefined): boolean {
  const b = beats[i]!;
  return death !== undefined && death < b.to
    || beats.some((o, k) => k > i && (o.clip === Clip.Strike ? starts(o, steps) : o.at) < b.to)
    || !!steps?.some(s => { const wait = waits?.get(s); return wait && wait.until < b.to && wait.end > b.at; });
}

/** Everyone this view, or the fight on screen, may show, and the selected aircraft over its city. */
function members(view: PlayerView, plan: CombatPlan | undefined, plane: UnitView | null, edge?: EdgeTimes): Member[] {
  const out: Member[] = [];
  const add = (unit: UnitView, loss?: FxDeath) => {
    if (footing(view, unit.pos) >= 0) out.push({ unit, death: loss?.t, atContact: loss?.atContact });
  };
  for (const u of view.units) add(u);
  if (plane) add(plane);
  const living = new Set(view.units.map(u => u.id));
  // Only a fight built from this seat's own events of this turn can add someone the view no longer lists.
  if (plan?.seat === view.me && plan.turn === view.turn) for (const d of plan.deaths) if (!living.has(d.unit.id)) add(d.unit, d);
  if (edge?.seat === view.me && edge.turn === view.turn) for (const [id, { unit, gone, steps, tiles }] of edge.units) if (gone && !living.has(id)) {
    // The board draws nobody on a tile that is out of sight now.
    const ground = tiles.map(h => footing(view, h)).find(i => i >= 0);
    if (ground !== undefined) out.push({ unit, until: overAt(steps.at(-1)!), ground });
  }
  return out;
}

/** This frame's step along a walk: its two ends, the share between them, and the ground covered. */
function legOf(path: readonly Pt[], share: number) {
  const legs = path.length - 1, e = clamp(share) * legs, i = Math.min(legs - 1, Math.floor(e));
  let done = 0;
  for (let k = 0; k < legs; k++) {
    const own = span(path[k], path[k + 1]);
    done += own * clamp(e - k);
  }
  return { a: path[i], b: path[i + 1], share: e - i, done, across: e };
}

const hexKey = (h: Hex) => `${h.q},${h.r}`;

/** Going aboard or ashore. A boat waits this far from the middle of its hex, in hexes, where its stone is just clear of the beach. Whoever goes
 *  aboard walks on to it over the water's edge, halfway between the two hexes, and is gone by `ABOARD` of the way from land to sea. Coming ashore
 *  is the same the other way. All of it follows from the place he has reached, so it takes no time of its own. */
const WAITS_OFF = 0.22, ABOARD = 0.72, BOAT_COMES = 0.3, STEPS_OFF = 0.5;
/** Where an enemy's boat still goes down, his own comes only as he goes on from the water's edge, and is there by now. Then he steps aboard. */
const BOAT_THERE = 0.6;
/** How many hexes' worth of rowing brings a boat from where it waits to the middle of its hex. */
const OARS = 0.5;
interface Shore { land: number; sea: number; boards: boolean; /** From the middle of the land hex (0) to the middle of the sea hex (1). */ out: number; /** How far the boat is from the middle of its hex. */ off: number }
function shoreOf(view: PlayerView, kind: UnitKind, a: Pt, b: Pt, share: number): Shore | undefined {
  if (unitClass(kind) === 'Air' || span(a, b) > 2 * HEX_SIZE) return;
  const [from, to] = [a, b].map(p => footing(view, pixelToHex(p.x, p.y, HEX_SIZE))) as [number, number], wet = [from, to].map(i => isWaterTerrain(view.tiles[i]?.terrain));
  // At the edge of sight he keeps to the one tile that is seen.
  if (wet[0] === wet[1] || !view.tiles[from]?.visible || !view.tiles[to]?.visible) return;
  const boards = wet[1]!, out = boards ? share : 1 - share, k = Math.min(1, (1 - out) / (2 * WAITS_OFF));
  return { land: boards ? from : to, sea: boards ? to : from, boards, out, off: WAITS_OFF * k * (2 - k) };
}
/** Where the boat stands, for one whose place on his way is `p`: ahead of whoever comes to it, and behind one who leaves it. */
function boatAt({ shore, leg }: Pick<Located, 'shore' | 'leg'>, p: Pt): Pt {
  if (!shore || !leg) return { x: p.x, y: p.y };
  const by = (1 - shore.off - shore.out) * (shore.boards ? 1 : -1);
  return { x: p.x + (leg.b.x - leg.a.x) * by, y: p.y + (leg.b.y - leg.a.y) * by };
}
/** How much of whoever goes aboard is gone, and how much of the boat has come. */
function changing({ shore, wait, step, leg }: Pick<Located, 'shore' | 'wait' | 'step' | 'leg'>): { aboard: number; comes: number } {
  if (!shore) return { aboard: 0, comes: 0 };
  const over = (from: number, to: number) => smooth((shore.out - from) / (to - from));
  const held = shore.boards && wait && !wait.drive && span(leg!.b, step!.to) < 1;
  return held ? { aboard: over(BOAT_THERE, ABOARD), comes: over(STEPS_OFF, BOAT_THERE) } : { aboard: over(STEPS_OFF, ABOARD), comes: over(BOAT_COMES, STEPS_OFF) };
}
/** How far a boat has rowed on this road, and how far it rows in all, if it is boarded or left on the way. Its oars rest while it waits. */
function rowing(view: PlayerView, kind: UnitKind, road: readonly Pt[], across: number, shore: Shore | undefined): { done: number; total: number } | undefined {
  const legs = road.length - 1, i = Math.min(legs - 1, Math.floor(across)), crosses = (k: number) => k >= 0 && k < legs && !!shoreOf(view, kind, road[k]!, road[k + 1]!, 0);
  const boards = !!shore?.boards, lands = !!shore && !boards;
  let first = boards ? i + 1 : i, end = lands ? i : i + 1;
  while (first > 0 && !crosses(first - 1)) first--;
  while (end < legs && !crosses(end)) end++;
  if (!first && end === legs) return;
  const from = OARS * Number(first > 0), to = OARS * Number(end < legs), waits = (shore?.off ?? 0) / WAITS_OFF;
  const done = boards ? from * (1 - waits) : from + (lands ? i + OARS * waits : across) - first;
  return { done, total: from + end - first + to };
}
/** Whether a point is properly in its hex. A hop round a corner runs right along an edge, where rounding would put it in and out from frame to frame. */
const within = (p: Pt) => span(p, world(pixelToHex(p.x, p.y, HEX_SIZE))) < HEX_SIZE * 0.85;
/** Who has a place beside another at `t`, and which: 0 on the right, any other on the left. An aircraft over its city has one at the back. The rest stand in the middle, or are on their way.
 *  The places belong to those who stay. Whoever only comes through a hex takes none, and moves nobody out of his own.
 *  Only `everyone` counts, the pieces on the board: a unit that this seat may not see must not show in how the others stand. */
function slotsAt(everyone: readonly Member[], plan: CombatPlan | undefined, t: number, allied: Allied): Map<number, number> {
  const waits = plan && waitsOf(plan), staying = new Map<string, { unit: UnitView; came: number }[]>(), passing = new Map<string, UnitView[]>();
  const put = <T>(to: Map<string, T[]>, key: string, one: T) => { const list = to.get(key); if (list) list.push(one); else to.set(key, [one]); };
  for (const m of everyone) {
    const steps = plan?.moves.get(m.unit.id);
    if (m.death !== undefined && plan && t >= m.death + fallTimes(plan).gone || t >= m.until!) continue;
    const at = Math.min(t, m.death ?? t), key = hexKey(plan ? whereabouts(m, plan, t) : m.unit.pos), end = (s: FxStep) => waits?.get(s)?.end ?? s.t1;
    if (steps?.some(s => at >= s.t0 && at <= end(s))) { if (within(stepPos(steps, at))) put(passing, key, m.unit); }
    else put(staying, key, { unit: m.unit, came: Math.max(-Infinity, ...(steps ?? []).filter(s => end(s) < at).map(end)) });
  }
  const slots = new Map<number, number>();
  for (const [key, there] of staying) {
    const all = there.filter(a => unitClass(a.unit.kind as UnitKind) !== 'Air'), plane = there.find(a => !all.includes(a))?.unit;
    const near = plane && passing.get(key)?.some(o => allied(o.owner, plane.owner));
    if (plane && all.length === 1 && !near) { slots.set(plane.id, AIR_BESIDE); slots.set(all[0]!.unit.id, BESIDE_AIR); continue; }
    if (plane && (all.length || near)) slots.set(plane.id, AIR_BEHIND);
    if (!all.length) continue;
    // One who stops on the way, where another of his kind already stands, has no place of his own yet.
    const own = all.filter(a => a.came === -Infinity || !all.some(b => b !== a && b.unit.military === a.unit.military && b.came < a.came)).map(a => a.unit);
    if (own.length > 1) own.sort(inOrder).forEach((u, i) => slots.set(u.id, i));
    else {
      const [u] = own, others = [...passing.get(key) ?? [], ...all.map(a => a.unit).filter(o => o !== u)].filter(o => allied(o.owner, u!.owner));
      if (!others.length) continue;
      // Beside one who sets off from here or comes to stay, he has the place he has with him. Past anyone else, that of his kind.
      const mate = others.find(o => { const steps = plan?.moves.get(o.id); return steps && [steps[0]!.path[0]!, steps.at(-1)!.path.at(-1)!].some(p => hexKey(pixelToHex(p.x, p.y, HEX_SIZE)) === key); });
      slots.set(u!.id, mate ? Number(inOrder(mate, u!) < 0) : Number(!u!.military));
    }
  }
  return slots;
}

/** Two of one side who share a hex at some time in the fight, for as long as either is on the move there: who keeps to his way, and who gives way.
 *  Whoever attacks goes first, then whoever stands. */
interface Meeting { keeps: Member; yields: Member; from: number; to: number; clash?: CombatPlan['clashes'][number]; stands: boolean; heading: Pt }
/** How far one gives way: at each of these times by so much, along `x`, `y`. */
interface Way { x: number; y: number; needs: { t: number; by: number }[] }

/** Every hex whose ground a unit comes over in a fight. A hop over friends is one straight line from its first hex to its last, so the ground
 *  under the line counts, on both sides of it, and not only its ends. */
function groundOf({ unit }: Member, plan: CombatPlan): Set<string> {
  const steps = plan.moves.get(unit.id), out = new Set<string>(), add = (x: number, y: number) => out.add(hexKey(pixelToHex(x, y, HEX_SIZE)));
  if (!steps?.length) { const p = world(unit.pos); add(p.x, p.y); }
  for (const { path } of steps ?? []) for (let i = 1; i < path.length; i++) {
    const a = path[i - 1]!, x = path[i]!.x - a.x, y = path[i]!.y - a.y, far = Math.hypot(x, y) || 1, count = Math.ceil(far / (HEX_SIZE / 2));
    for (let k = 0; k <= count; k++) for (const side of [-PASS / 2, PASS / 2]) add(a.x + x * k / count - y / far * side, a.y + y * k / count + x / far * side);
  }
  return out;
}
const timesOf = (c: FxClash, plan: CombatPlan) => lungeTimes(c.stepMs ?? plan.stepMs, plan.solid);
const endOf = (s: FxStep, plan: CombatPlan) => waitsOf(plan).get(s)?.end ?? s.t1;
/** Every such meeting of the fight, in the order they begin. An enemy, or a unit that this seat may not see, is in none. */
function meetingsOf(everyone: readonly Member[], plan: CombatPlan, allied: Allied): Meeting[] {
  interface Act { by: Member; from: number; to: number; along: Pt; clash?: CombatPlan['clashes'][number] }
  const acts = new Map<Member, Act[]>(), units = new Map(everyone.map(m => [m.unit.id, m])), hexes = new Map<string, Set<Member>>(), out: Meeting[] = [];
  const act = (a: Act) => { const list = acts.get(a.by); if (list) list.push(a); else acts.set(a.by, [a]); };
  for (const m of everyone) {
    const steps = plan.moves.get(m.unit.id) ?? [];
    for (const s of steps) if (s.t1 > s.t0) act({ by: m, from: s.t0, to: endOf(s, plan), along: { x: s.to.x - s.from.x, y: s.to.y - s.from.y } });
    for (const key of groundOf(m, plan)) { const there = hexes.get(key); if (there) there.add(m); else hexes.set(key, new Set([m])); }
  }
  for (const c of plan.clashes) {
    const by = c.attacker == null ? undefined : units.get(c.attacker), half = (c.stepMs ?? plan.stepMs) / 2, { out, stay, back } = timesOf(c, plan);
    if (by) act({ by, from: c.t - (c.lunge ? out : half), to: c.t + (c.lunge ? stay + back : half), along: { x: c.to.x - c.from.x, y: c.to.y - c.from.y }, clash: c });
  }
  const done = new Set<string>();
  for (const there of hexes.values()) for (const a of there) for (const b of there) {
    if (a.unit.id >= b.unit.id || !(acts.has(a) || acts.has(b)) || !allied(a.unit.owner, b.unit.owner)) continue;
    const pair = `${a.unit.id} ${b.unit.id}`;
    if (done.has(pair)) continue;
    done.add(pair);
    // What they do at once, or one right after the other, is one meeting.
    const all = [...acts.get(a) ?? [], ...acts.get(b) ?? []].sort((p, q) => p.from - q.from), gone = Math.min(a.death ?? Infinity, b.death ?? Infinity);
    for (let i = 0, j = 0; i < all.length; i = j) {
      let to = all[i]!.to;
      for (j = i + 1; j < all.length && all[j]!.from < to + SAMPLE_MS * 2; j++) to = Math.max(to, all[j]!.to);
      const now = all.slice(i, j), from = Math.max(0, now[0]!.from);
      if (from >= gone) continue;
      const first = now.filter(x => x.clash).sort((p, q) => p.clash!.t - q.clash!.t || p.by.unit.id - q.by.unit.id)[0], moves = (m: Member) => now.some(x => x.by === m);
      const yields = first ? first.by === a ? b : a : moves(a) && !moves(b) ? a : b, along = (first ?? now[0]!).along, far = Math.hypot(along.x, along.y) || 1;
      out.push({ keeps: yields === a ? b : a, yields, from, to: Math.min(to, gone), clash: first?.clash, stands: !moves(yields), heading: { x: along.x / far, y: along.y / far } });
    }
  }
  return out.sort((p, q) => p.from - q.from || p.to - q.to || p.yields.unit.id - q.yields.unit.id || p.keeps.unit.id - q.keeps.unit.id);
}
/** Where a unit is at `t` by its road and its lunges, before its place in the hex. The blows it takes hardly move it beside a partner (`TIGHT`). */
function onRoad({ unit: u }: Member, plan: CombatPlan, t: number): Pt {
  const steps = plan.moves.get(u.id), step = steps?.find(s => t >= s.t0 && t <= (waitsOf(plan).get(s)?.end ?? s.t1)), leg = step && legOf(step.path, shareOf(step, waitsOf(plan).get(step), t));
  const at = leg ? { x: leg.a.x + (leg.b.x - leg.a.x) * leg.share, y: leg.a.y + (leg.b.y - leg.a.y) * leg.share } : steps?.length ? stepPos(steps, t) : world(u.pos);
  const out = { ...at };
  for (const c of plan.clashes) if (c.lunge && c.attacker === u.id) { const k = lungeAmount(t - c.t, timesOf(c, plan), c.mounted); out.x += (c.to.x - c.from.x) * k; out.y += (c.to.y - c.from.y) * k; }
  return out;
}
/** What a need at one time asks for at another: he gives way over a moment before it, and comes back over a longer one. */
const eases = (at: number, t: number) => t < at ? smooth((t - Math.max(0, at - YIELD_MS)) / Math.max(1, at - Math.max(0, at - YIELD_MS))) : 1 - smooth((t - at) / REJOIN_MS);
const most = (needs: Way['needs'], t: number) => needs.reduce((by, n) => n.by > by && t > n.t - YIELD_MS && t < n.t + REJOIN_MS ? Math.max(by, n.by * eases(n.t, t)) : by, 0);
/** How everyone gives way in a fight. Both paths are followed through each meeting, whatever either of them does, and the one who yields keeps
 *  `PASS` away. One who stands steps aside, square to an attack, and in a lunge back past it too. One who is on the move bends his way, or
 *  hurries or lags a little, whichever takes him least off it, against everyone he meets together so clearing one never sends him into another.
 *  A meeting is worked out only as it comes near. */
function givingWay(everyone: readonly Member[], plan: CombatPlan, allied: Allied, towns: ReadonlySet<string>) {
  const meetings = meetingsOf(everyone, plan, allied), crowd = [...new Set(meetings.flatMap(m => [m.keeps, m.yields]))], of = new Map<Member, Meeting[]>();
  meetings.forEach((m) => { const list = of.get(m.yields); if (list) list.push(m); else of.set(m.yields, [m]); });
  interface Group { yields: Member; list: Meeting[]; from: number; to: number; stands: boolean }
  const groups = new Map<Member, Group[]>();
  for (const [m, list] of of) {
    const own: Group[] = [];
    for (let i = 0, j = 0; i < list.length; i = j) {
      let to = list[i]!.to, stands = list[i]!.stands;
      for (j = i + 1; j < list.length && list[j]!.from < to + YIELD_MS + REJOIN_MS; j++) {
        to = Math.max(to, list[j]!.to);
        stands &&= list[j]!.stands;
      }
      own.push({ yields: m, list: list.slice(i, j), from: list[i]!.from, to, stands });
    }
    groups.set(m, own);
  }
  // Whoever else is in one of their hexes has a say in the places there.
  const hexes = new Set(crowd.flatMap(m => [...groundOf(m, plan)]));
  const there = meetings.length ? everyone.filter(m => [...groundOf(m, plan)].some(key => hexes.has(key))) : [];
  const slots = new Map<number, Map<number, number>>(), ways = new Map<Group, Way[]>();
  const slotsNow = (k: number) => { let now = slots.get(k); if (!now) slots.set(k, now = slotsAt(there, plan, k * SAMPLE_MS, allied)); return now; };
  /** Where one stands at every sample of a meeting. A piece slides from one place in its hex to another, as `pose` lets it. */
  const follow = (m: Member, first: number, count: number) => {
    const keep = Math.exp(-SAMPLE_MS / SLIP_MS), out: Pt[] = [];
    let at: Pt | undefined;
    for (let k = Math.max(0, first - 8); k < first + count; k++) {
      const to = slotOffset(m, plan, k * SAMPLE_MS, slotsNow(k).get(m.unit.id), towns);
      at = at ? { x: to.x + (at.x - to.x) * keep, y: to.y + (at.y - to.y) * keep } : to;
      if (k >= first) { const on = onRoad(m, plan, k * SAMPLE_MS); out.push({ x: on.x + at.x, y: on.y + at.y }); }
    }
    return out;
  };
  /** Smallest `by >= start` along unit vector `(x, y)` that keeps at least `PASS` from every keeper. */
  const clearAt = (rels: readonly Pt[], x: number, y: number, start: number) => {
    let by = start;
    for (let pass = 0; pass < rels.length; pass++) {
      let moved = false;
      for (const r of rels) {
        const on = r.x * x + r.y * y, off = r.x * y - r.y * x;
        if (Math.abs(off) >= PASS) continue;
        const reach = Math.sqrt(PASS * PASS - off * off), lo = -on - reach, hi = -on + reach;
        if (by > lo + 1e-6 && by < hi - 1e-6) { by = hi; moved = true; }
      }
      if (!moved) break;
    }
    return by;
  };
  const padOf = (g: Group) => ({ first: Math.floor(Math.max(0, g.from - YIELD_MS) / SAMPLE_MS), last: Math.ceil((g.to + REJOIN_MS) / SAMPLE_MS) });
  const depsOf = (g: Group) => {
    const { first, last } = padOf(g), tMin = first * SAMPLE_MS, tMax = last * SAMPLE_MS;
    const keepers = [...new Set(g.list.map(m => m.keeps))], out: Group[] = [];
    for (const k of keepers) for (const h of groups.get(k) ?? []) {
      if (h !== g && tMax > h.from - YIELD_MS - SAMPLE_MS && tMin < h.to + REJOIN_MS + SAMPLE_MS) out.push(h);
    }
    return out;
  };
  const offsetKnown = (m: Member, t: number): Pt => {
    const out = { x: 0, y: 0 };
    for (const g of groups.get(m) ?? []) if (t > g.from - YIELD_MS - SAMPLE_MS && t < g.to + REJOIN_MS + SAMPLE_MS) {
      const way = ways.get(g);
      if (way) for (const w of way) { const by = most(w.needs, t); out.x += w.x * by; out.y += w.y * by; }
    }
    return out;
  };
  const solve = (g: Group): Way[] => {
    const { yields, list, from, to, stands } = g;
    const { first: padFirst, last: padLast } = padOf(g);
    const activeStart = Math.floor(from / SAMPLE_MS) - padFirst, activeEnd = Math.ceil(to / SAMPLE_MS) - padFirst, count = padLast - padFirst + 1;
    const b = follow(yields, padFirst, count), keepers = [...new Set(list.map(m => m.keeps))];
    // Follow every keeper with its already-resolved giving-way displacement applied.
    const tracks = keepers.map(k => follow(k, padFirst, count).map((p, s) => {
      const off = offsetKnown(k, (padFirst + s) * SAMPLE_MS);
      return { x: p.x + off.x, y: p.y + off.y };
    }));
    const w = list[0]!.heading, c = list.length === 1 ? list[0]!.clash : undefined, back: Way['needs'] = [];
    if (c?.lunge && stands) {
      const { out, stay, back: home } = timesOf(c, plan), r0 = { x: b[activeStart]!.x - tracks[0]![activeStart]!.x, y: b[activeStart]!.y - tracks[0]![activeStart]!.y };
      const along = r0.x * w.x + r0.y * w.y, goes = span(c.from, c.to) * lungeReach(c.mounted), by = Math.max(0, along - Math.max(0, goes - BEHIND));
      if (along > 0 && along < goes + PASS) for (let s = activeStart; s <= activeEnd; s++) { const t = (padFirst + s) * SAMPLE_MS; if (t > c.t - out * 0.6 && t < c.t + stay + home * 0.667) back.push({ t, by }); }
    }
    const samples = b.map((p, s) => {
      const t = (padFirst + s) * SAMPLE_MS, behind = most(back, t);
      return { t, rels: tracks.map(tr => ({ x: p.x - w.x * behind - tr[s]!.x, y: p.y - w.y * behind - tr[s]!.y })) };
    });
    // Subdivide fast relative segments (> 12 world units per 16 ms) so head-on or crossing passers never tunnel between samples at any offset.
    const activeRels = samples.map(({ rels }, s) => {
      if (s >= samples.length - 1) return rels;
      const next = samples[s + 1]!.rels;
      let out: Pt[] | undefined;
      for (let i = 0; i < rels.length; i++) {
        const a = rels[i]!, dx = next[i]!.x - a.x, dy = next[i]!.y - a.y, n = Math.ceil(Math.hypot(dx, dy) / 12);
        for (let m = 1; m < n; m++) (out ??= [...rels]).push({ x: a.x + dx * m / n, y: a.y + dy * m / n });
      }
      return out ?? rels;
    });
    let best: Way = { x: 0, y: 0, needs: [] }, leastPen = Infinity, least = Infinity;
    // Square to it first, on either side.
    for (let k = 0; k < (stands ? 2 : 16); k++) {
      const turn = Math.PI / 2 + (k % 2) * Math.PI + (k >> 1) * Math.PI / 8, x = w.x * Math.cos(turn) - w.y * Math.sin(turn), y = w.x * Math.sin(turn) + w.y * Math.cos(turn);
      const raw = samples.map((_, s) => s >= activeStart && s <= activeEnd ? clearAt(activeRels[s]!, x, y, 0) : 0);
      let needs: Way['needs'] = samples.flatMap(({ t }, s) => raw[s]! > 0 ? [{ t, by: raw[s]! }] : []);
      // With multiple keepers, the smoothing ramp from clearing one can carry the passer into another: lift those samples past it too.
      if (needs.length) for (let pass = 0; pass < 4; pass++) {
        let raised = false;
        for (let s = activeStart; s <= activeEnd; s++) {
          const cur = most(needs, samples[s]!.t), want = clearAt(activeRels[s]!, x, y, cur);
          if (want > cur + 1e-3) { raw[s] = Math.max(raw[s]!, want); raised = true; }
        }
        if (!raised) break;
        needs = samples.flatMap(({ t }, s) => raw[s]! > 0 ? [{ t, by: raw[s]! }] : []);
      }
      let pen = 0;
      for (let s = 0; s < samples.length; s++) {
        const cur = most(needs, samples[s]!.t);
        for (const r of activeRels[s]!) { const d = Math.hypot(r.x + x * cur, r.y + y * cur); if (d < PASS) pen = Math.max(pen, PASS - d); }
      }
      const worst = Math.max(0, ...needs.map(n => n.by));
      if (pen < leastPen - 1e-3 || Math.abs(pen - leastPen) <= 1e-3 && worst < least - 1e-6) { leastPen = pen; least = worst; best = { x, y, needs }; }
    }
    return [best, { x: -w.x, y: -w.y, needs: back }];
  };
  /** Resolve `root` and every dependency reachable from it in topological SCC order, breaking cycles canonically so results never depend on which frame or unit is requested first. */
  const ensure = (root: Group) => {
    if (ways.has(root)) return;
    const index = new Map<Group, number>(), low = new Map<Group, number>(), onStack = new Set<Group>(), stack: Group[] = [];
    let next = 0;
    const visit = (g: Group) => {
      const idx = next++;
      index.set(g, idx); low.set(g, idx);
      stack.push(g); onStack.add(g);
      for (const h of depsOf(g)) {
        if (ways.has(h)) continue;
        if (!index.has(h)) {
          visit(h);
          low.set(g, Math.min(low.get(g)!, low.get(h)!));
        } else if (onStack.has(h)) {
          low.set(g, Math.min(low.get(g)!, index.get(h)!));
        }
      }
      if (low.get(g) === idx) {
        const comp: Group[] = [];
        for (;;) {
          const w = stack.pop()!;
          onStack.delete(w);
          comp.push(w);
          if (w === g) break;
        }
        comp.sort((a, b) => a.from - b.from || a.to - b.to || a.yields.unit.id - b.yields.unit.id);
        for (const w of comp) ways.set(w, solve(w));
      }
    };
    visit(root);
  };
  const at = (m: Member, t: number): Pt => {
    const out = { x: 0, y: 0 };
    for (const g of groups.get(m) ?? []) if (t > g.from - YIELD_MS - SAMPLE_MS && t < g.to + REJOIN_MS + SAMPLE_MS) {
      ensure(g);
      for (const w of ways.get(g)!) { const by = most(w.needs, t); out.x += w.x * by; out.y += w.y * by; }
    }
    return out;
  };
  return { at };
}

const alliedOf = (view: PlayerView): Allied => {
  const teams = new Map(view.players.map(p => [p.id, p.team]));
  return (a, b) => a === b || teams.get(a) !== undefined && teams.get(a) === teams.get(b);
};

const slotOffset = (m: Member, plan: CombatPlan, t: number, slot: number | undefined, towns: ReadonlySet<string>): Pt =>
  slot === undefined ? { x: 0, y: 0 } : (towns.has(hexKey(whereabouts(m, plan, t))) ? townStack : pieceOffset)(slot);

type Side = 'attacker' | 'defender';
/** Where a unit is drawn, and the boat that waits for him or has let him off, if it shows too. */
type Contact = Pt & { home: number; kind: UnitKind; owner: number; boat?: Pt & { home: number } };
type ContactCache = Map<FxClash | FxShot | FxDeath, Partial<Record<Side, Contact | null>>>;
interface FightContext { all: Member[]; allied: Allied; towns: Set<string>; small: Set<string>; giving: ReturnType<typeof givingWay>; rooms: Map<Beat, number>; places: Map<number | null, [ContactCache, ContactCache]> }
const fightCache = new WeakMap<PlayerView, WeakMap<CombatPlan, Map<number | null, FightContext>>>();
function fightContext(view: PlayerView, plan: CombatPlan, plane: UnitView | null): FightContext {
  let byPlan = fightCache.get(view);
  if (!byPlan) fightCache.set(view, byPlan = new WeakMap());
  let byPlane = byPlan.get(plan);
  if (!byPlane) byPlan.set(plan, byPlane = new Map());
  const key = plane?.id ?? null;
  let ctx = byPlane.get(key);
  if (!ctx) {
    const all = members(view, plan, plane, edgeOfPlan(plan)), allied = alliedOf(view), towns = new Set(view.cities.map(c => hexKey(c.pos)));
    const small = new Set(view.cities.filter(c => c.visible && c.population < WIDE_FROM).map(c => hexKey(c.pos)));
    byPlane.set(key, ctx = { all, allied, towns, small, giving: givingWay(all.filter(m => m.until === undefined), plan, allied, towns), rooms: new Map(), places: new Map() });
  }
  return ctx;
}

/** Where a member stands at `t`, before slide-into-place, shoves and giving-way. Shared by `pose` and `contactPlace`. */
function locateMember(member: Member, view: PlayerView, plan: CombatPlan | undefined, t: number, slots: ReadonlyMap<number, number>, towns: ReadonlySet<string>, piece: UnitPiece, waits: ReadonlyMap<FxStep, Wait> | null | undefined, opts: { walk?: Walk; ghost?: Pt; unitPos?: Pt; unitShift?: Pt } = {}) {
  const { unit: u, death } = member, fallen = death !== undefined && t >= death;
  const steps = plan?.moves.get(u.id), step = fallen ? undefined : steps?.find(s => t >= s.t0 && t <= (waits?.get(s)?.end ?? s.t1));
  const wait = step && waits?.get(step), road = step ? step.path : opts.walk && opts.walk.share > 0 && opts.walk.share < 1 ? opts.walk.path : undefined;
  const leg = step ? legOf(step.path, shareOf(step, wait, t)) : road && legOf(opts.walk!.path.map(world), opts.walk!.share);
  const held = wait && leg && { x: leg.a.x + (leg.b.x - leg.a.x) * leg.share, y: leg.a.y + (leg.b.y - leg.a.y) * leg.share };
  // A winner who falls later in the turn walks in like any other until then. His ghost knows only the road.
  const ghost = wait?.strike ? undefined : opts.ghost;
  const moved = ghost ?? held ?? opts.unitPos, at = moved ? { x: moved.x, y: moved.y } : world(u.pos);
  const middle = { ...at }, here = hexKey(pixelToHex(at.x, at.y, HEX_SIZE)), town = towns.has(here);
  // One who waits for his step, or has made it, shares a hex like anyone else.
  const slot = !moved || ghost || steps && !step ? slots.get(u.id) : undefined, stacked = slot !== undefined;
  if (stacked) { const o = (town ? townStack : pieceOffset)(slot); at.x += o.x; at.y += o.y; }
  // The tile it stands on, by its own road rather than by a lunge or a place in a stack.
  const under = footing(view, leg ? pixelToHex(leg.share < 0.5 ? leg.a.x : leg.b.x, leg.share < 0.5 ? leg.a.y : leg.b.y, HEX_SIZE)
    : moved ? pixelToHex(at.x, at.y, HEX_SIZE) : u.pos), shore = leg && shoreOf(view, u.kind as UnitKind, leg.a, leg.b, leg.share);
  const home = shore ? shore.out < ABOARD ? shore.land : shore.sea : under >= 0 ? under : member.ground ?? footing(view, u.pos);
  const elephant = !stacked && elephantWithGear(view, piece, home);
  if (elephant) { at.x += ELEPHANT_ASIDE.x; at.y += ELEPHANT_ASIDE.y; }
  const still = { ...at }, shift = ghost ? undefined : opts.unitShift;
  if (shift) { at.x += shift.x; at.y += shift.y; }
  // A charge ends as deep in the next hex as any rider's, though this one starts nearer. What else moves it, such as a blow it takes, stays whole.
  if (elephant) for (const c of plan?.clashes ?? []) if (c.lunge && c.attacker === u.id) {
    const dx = c.to.x - c.from.x, dy = c.to.y - c.from.y, far = Math.hypot(dx, dy) || 1;
    const back = Math.max(0, (ELEPHANT_ASIDE.x * dx + ELEPHANT_ASIDE.y * dy) / far) * lungeAmount(t - c.t, timesOf(c, plan!), c.mounted) / lungeReach(c.mounted);
    at.x -= dx / far * back; at.y -= dy / far * back;
  }
  // A boat that attacks the land stops short of the beach.
  const wet = (tile: number) => isWaterTerrain(view.tiles[tile]?.terrain);
  if (!leg && wet(home)) for (const c of plan?.clashes ?? []) if (c.lunge && c.attacker === u.id && !wet(footing(view, pixelToHex(c.to.x, c.to.y, HEX_SIZE)))) {
    const back = lungeAmount(t - c.t, timesOf(c, plan!), c.mounted) * (1 - WAITS_OFF / lungeReach(c.mounted));
    at.x -= (c.to.x - c.from.x) * back; at.y -= (c.to.y - c.from.y) * back;
  }
  return { at, middle, still, here, town, slot, stacked, home, shore, elephant, step, wait, road, leg, moved, fallen, piece };
}

type Located = ReturnType<typeof locateMember>;

/** Final world coordinates of a located member after its slide-into-place, shoves and giving-way. */
function finishPlace(base: Located, slip: Pt, member: Member, view: PlayerView, plan: CombatPlan | undefined, t: number, all: readonly Member[], allied: Allied, small: ReadonlySet<string>, giving: ReturnType<typeof givingWay> | undefined, rooms: Map<Beat, number>, own: readonly Beat[]) {
  const { unit: u, death } = member;
  // Every unit on water is drawn as a ship, even a rider with a distinctive mount.
  const give = !own.length ? 0 : isWaterTerrain(view.tiles[base.home]?.terrain) ? 0.65 : giveOf(base.piece);
  const back = plan ? shoved(own, t, member, give, b => {
    let room = rooms.get(b);
    if (room === undefined) rooms.set(b, room = roomFor(b, u, all, view, plan, allied));
    return room;
  }) : { x: 0, y: 0 };
  // One who falls stays where he was struck.
  const way = { ...(plan && giving?.at(member, base.fallen ? death! : t) || { x: 0, y: 0 }) }, rest = { x: base.still.x + slip.x, y: base.still.y + slip.y };
  // Before a small town the board sets out the places anew, and makes room there itself (`Board::feet`).
  if (small.has(base.here)) { const c = world(pixelToHex(base.middle.x, base.middle.y, HEX_SIZE)), k = smooth((span(c, rest) - 16) / 15); way.x *= k; way.y *= k; }
  return { x: base.at.x + slip.x + back.x + way.x, y: base.at.y + slip.y + back.y + way.y, home: base.home, way, give };
}

/** Residual slide-into-place offset at `t` after a recent stack change, matching `pose`'s `SLIP_MS` ease. */
function slipAt(member: Member, view: PlayerView, plan: CombatPlan, t: number, all: readonly Member[], allied: Allied, towns: ReadonlySet<string>, airUnit: UnitView | null): Pt {
  const hexes = groundOf(member, plan);
  const air = airUnit && footing(view, airUnit.pos) >= 0 && hexes.has(hexKey(airUnit.pos)) ? { unit: airUnit } : null;
  const near = all.filter(m => (!air || m.unit.id !== air.unit.id) && (m === member || [...groundOf(m, plan)].some(k => hexes.has(k))));
  const nearWithAir = air ? [...near, air] : near;
  const dt = SAMPLE_MS / 2, start = Math.max(0, t - SLIP_MS * 6);
  const offsetAt = (at: number) => {
    const group = air && shownPlane({ view, selectedAir: air.unit.id, fx: { plan, t: at } } as RenderInput, true) ? nearWithAir : near;
    return slotOffset(member, plan, at, slotsAt(group, plan, at, allied).get(member.unit.id), towns);
  };
  let cur = offsetAt(start), prev = start;
  for (let ts = start + dt; ; ts += dt) {
    const now = Math.min(t, ts), keep = Math.exp(-(now - prev) / SLIP_MS), to = offsetAt(now);
    cur = { x: to.x + (cur.x - to.x) * keep, y: to.y + (cur.y - to.y) * keep };
    if (now >= t) {
      const slip = { x: cur.x - to.x, y: cur.y - to.y };
      return Math.hypot(slip.x, slip.y) < 0.05 ? { x: 0, y: 0 } : slip;
    }
    prev = now;
  }
}

/** The stand at contact, or the last stand before a body disappears, including stack and giving-way offsets. */
export function contactPlace(input: Pick<RenderInput, 'view' | 'fx' | 'selectedAir' | 'reducedMotion'>, blow: FxClash | FxShot | FxDeath, role: Side = 'attacker'): Contact | null {
  const { view } = input, plan = input.fx?.plan, id = 'unit' in blow ? blow.unit.id : 'target' in blow ? role === 'attacker' ? blow.shooter : blow.target : blow[role];
  if (!plan || id == null || plan.seat !== view.me || plan.turn !== view.turn) return null;
  const t = 'unit' in blow ? blow.t + fallTimes(plan).gone - 1 : 'target' in blow ? blow.launch + (role === 'attacker' ? 0 : blow.flight) : blow.t;
  const ctx = fightContext(view, plan, shownPlane({ ...input, fx: { plan, t } } as RenderInput, true));
  const airUnit = shownPlane({ view, selectedAir: input.selectedAir } as RenderInput, true);
  const airKey = airUnit?.id ?? null;
  let pair = ctx.places.get(airKey);
  if (!pair) ctx.places.set(airKey, pair = [new Map(), new Map()]);
  const cache = pair[Number(!!input.reducedMotion)]!;
  let places = cache.get(blow);
  if (!places) cache.set(blow, places = {});
  if (places[role] !== undefined) return places[role];
  const member = ctx.all.find(m => m.unit.id === id);
  if (!member || member.death !== undefined && t >= member.death + fallTimes(plan).gone) { places[role] = null; return null; }
  const steps = plan.moves.get(member.unit.id), units = fxUnits(plan, t);
  const base = locateMember(member, view, plan, t, slotsAt(ctx.all, plan, t, ctx.allied), ctx.towns, unitPiece(view, member.unit), waitsOf(plan), {
    ghost: 'unit' in blow ? units.ghosts.find(g => g.unit.id === id) : undefined,
    unitPos: steps?.length ? stepPos(steps, Math.min(t, member.death ?? t)) : undefined, unitShift: units.shift.get(member.unit.id),
  });
  const slip = input.reducedMotion ? { x: 0, y: 0 } : slipAt(member, view, plan, t, ctx.all, ctx.allied, ctx.towns, airUnit);
  const { x, y, home } = finishPlace(base, slip, member, view, plan, t, ctx.all, ctx.allied, ctx.small, ctx.giving, ctx.rooms, beatsOf(plan).get(member.unit.id) ?? []);
  const boat = boatAt(base, { x, y }), afloat = isWaterTerrain(view.tiles[home]?.terrain), waits = !afloat && changing(base).comes > 0;
  const place: Contact = { ...(afloat ? boat : { x, y }), home, kind: member.unit.kind as UnitKind, owner: member.unit.owner, ...(waits && { boat: { ...boat, home: base.shore!.sea } }) };
  places[role] = place;
  return place;
}

/** The land tile of one who goes aboard or ashore, and how far his marks have gone from their place over him to that over the boat (0 to 1). */
export interface Boarding { land: number; share: number }

export interface Poses {
  rows: Float32Array;
  /** Where each body stands, in map pixels, and the tile it is drawn on. Its marks go there too. */
  places: Map<number, Pt & { home: number; boarding?: Boarding }>;
  /** The aircraft in the air now, by number: the tile each is drawn on, and how much of it this seat sees. */
  air: Map<number, { home: number; share: number }>;
  /** What the machines raise behind them: and how far gone each puff is (0 to 1). */
  dust: { x: number; y: number; big: number; seed: number; k: number; land: Terrain | null }[];
  /** Someone is still turning or easing into place, so another frame is due. */
  settling: boolean;
}

/** Squad health bucket covering both 4-figure (75/50/25) and 3-figure (67/34) attrition thresholds. */
function squadBand(hp: number): number {
  if (hp < 25) return 0;
  if (hp < 34) return 1;
  if (hp < 50) return 2;
  if (hp < 67) return 3;
  if (hp < 75) return 4;
  return 5;
}

/** Health displayed for a squad at the current frame: follows the health bar through non-lethal hits,
 *  and holds at the pre-lethal health once the fatal blow lands so every remaining soldier falls together. */
function displayedHp(unit: UnitView, fx?: RenderInput['fx']): number {
  if (!fx) return unit.hp;
  const key = `u${unit.id}`;
  const lethal = fx.plan.hp.get(key)?.find(s => s.t > -Infinity && s.hp <= 0);
  const t = lethal && fx.t >= lethal.t ? lethal.t - 1e-6 : fx.t;
  return hpAt(fx.plan, key, t) ?? unit.hp;
}

/** One map's units, with what each body was doing on the last frame. */
export function unitPoser() {
  let shown: { view: PlayerView; edge?: EdgeTimes; plan?: CombatPlan; plane?: number; members: Member[]; flyers: Flyer[]; pieces: UnitPiece[]; bands: number[] } | undefined;
  let looks = new Map<number, AirLook>();
  let memory = new Map<number, Memory>();
  let rooms = new Map<Beat, number>();
  let giving: ReturnType<typeof givingWay> | undefined;
  let allied: Allied = (a, b) => a === b;
  let last = 0;
  let played: { plan: CombatPlan; t: number } | undefined;
  const pieceFor = (view: PlayerView, u: UnitView, fx?: RenderInput['fx']) => {
    const hp = displayedHp(u, fx);
    return unitPiece(view, hp === u.hp ? u : { ...u, hp });
  };
  return {
    /** The units to name, when they differ from the last call's or cross a squad health threshold during a replay. */
    cast(input: RenderInput): UnitPiece[] | undefined {
      const { view, fx } = input, plan = fx?.plan, plane = shownPlane(input, true);
      if (shown?.view === view && shown.plan === plan && shown.edge === input.edge && shown.plane === plane?.id) {
        if (!fx) return;
        let changed = false;
        const bands = shown.members.map((m, i) => {
          const band = squadBand(displayedHp(m.unit, fx));
          if (band !== shown!.bands[i]) changed = true;
          return band;
        });
        if (!changed) return;
        shown.bands = bands;
        shown.pieces = [...shown.members.map(m => pieceFor(view, m.unit, fx)), ...shown.flyers.map(f => unitPiece(view, asPiece(f)))];
        return shown.pieces;
      }
      if (shown?.view.me !== view.me) memory.clear();
      const ctx = plan && fightContext(view, plan, plane);
      const all = ctx ? ctx.all : members(view, undefined, plane, input.edge);
      // As with the fallen, only a fight of this seat's own events of this turn.
      const flyers = plan?.seat === view.me && plan.turn === view.turn ? flyersOf(plan) : [];
      const bands = all.map(m => squadBand(displayedHp(m.unit, fx)));
      shown = {
        view, edge: input.edge, plan, plane: plane?.id, members: all, flyers, bands,
        pieces: [...all.map(m => pieceFor(view, m.unit, fx)), ...flyers.map(f => unitPiece(view, asPiece(f)))],
      };
      rooms = ctx ? ctx.rooms : new Map();
      allied = ctx ? ctx.allied : alliedOf(view);
      giving = ctx?.giving;
      return shown.pieces;
    },
    /** One row for each unit in sight, and a second for the boat of one who goes aboard or ashore, while both show. */
    pose(input: RenderInput, now: number): Poses {
      const { view, fx, cam } = input;
      const rows: number[] = [], places: Poses['places'] = new Map(), air: Poses['air'] = new Map(), dust: Poses['dust'] = [];
      const next = new Map<number, Memory>(), watched = watches(view);
      const dt = Math.max(0, now - last);
      last = now;
      let settling = false;
      if (!shown || !(cam.zoom > 0)) {
        memory = next;
        return { rows: new Float32Array(), places, air, dust, settling };
      }
      const veilOf = (m: Member) => input.edgeUnits?.get(m.unit.id)?.veil ?? Number(m.until !== undefined);
      const slots = slotsAt(shown.members.filter(m => veilOf(m) < 1), fx?.plan, fx?.t ?? 0, allied);
      const towns = new Set(view.cities.map(c => `${c.pos.q},${c.pos.r}`));
      const small = new Set(view.cities.filter(c => c.visible && c.population < WIDE_FROM).map(c => hexKey(c.pos)));
      // How far the fight went on since the last frame, on its own clock, which may run faster than the frames.
      const same = !!fx && played?.plan === fx.plan, went = same ? Math.max(0, fx.t - played!.t) : 0;
      // The first frame after a replay that played to its end covers what was left of it. One cut off before that did not get there.
      const unseen = !fx && played && input.ended === played.plan ? Math.max(0, played.plan.total - played.t) : 0;
      const cut = played !== undefined && played.plan !== fx?.plan;
      played = fx ? { plan: fx.plan, t: fx.t } : undefined;
      const beats = fx && beatsOf(fx.plan), waits = fx && waitsOf(fx.plan);
      shown.members.forEach((member, index) => {
        const { unit: u, death } = member;
        const ghost = death === undefined ? undefined : input.ghosts?.find(g => g.unit.id === u.id);
        const veil = veilOf(member);
        if (death !== undefined && !ghost || veil >= 1) return;
        const t = fx?.t ?? 0, steps = fx?.plan.moves.get(u.id), walk = input.walks?.get(u.id);
        const base = locateMember(member, view, fx?.plan, t, slots, towns, shown!.pieces[index]!, waits, {
          walk, ghost, unitPos: input.unitPos.get(u.id), unitShift: input.unitShift?.get(u.id),
        });
        const { middle, still, town, slot, stacked, home, shore, elephant, step, wait, road, leg, moved, fallen } = base;

        // Another model in its place starts afresh.
        // So does one that comes back into sight. Until one that leaves is gone, it keeps the way it last walked, or stood.
        const edge = input.edgeUnits?.get(u.id)?.step, leaves = !!edge?.leaves;
        const before = memory.get(u.id), was = before?.kind === u.kind && (before.edge === edge || !edge?.enters) ? before : undefined;
        const m: Memory = was ? { ...was, slip: { ...was.slip } } : { kind: u.kind, at: still, state: '', slip: { x: 0, y: 0 }, facing: 0, turn: 0, rolled: 0, done: 0, pace: { x: 0, y: 0 }, usual: { x: 0, y: 0 } };
        // Between a stack's two places, the open hex and a town gate the painted token jumps a little. A body steps across.
        const state = `${!!moved}${slot}${stacked && town}${elephant}`;
        // A winner cut off on the way in has up to half a hex left (a whole hex for a vehicle) and may march on at once.
        const from = step ? step.path[0]! : road ? world(walk!.path[0]!) : middle;
        const arrives = was?.enters && Math.hypot(from.x - was.enters.x, from.y - was.enters.y) < 1;
        const broken = cut && arrives;
        if (was && (was.state !== state || broken)) {
          const gap = { x: was.at.x - still.x, y: was.at.y - still.y };
          // An aircraft crosses most of a hex when a second unit joins its garrison.
          const limit = HEX_SIZE * (shown!.plane === u.id ? 1.5 : 0.95);
          m.slip = input.reducedMotion || !arrives && Math.hypot(gap.x, gap.y) > limit ? { x: 0, y: 0 } : gap;
        }
        m.enters = wait?.strike && step!.to;
        const keep = Math.exp(-Math.max(dt, went, unseen) / SLIP_MS);
        m.slip = input.reducedMotion || Math.hypot(m.slip.x, m.slip.y) * keep < 0.05 ? { x: 0, y: 0 } : { x: m.slip.x * keep, y: m.slip.y * keep };
        m.state = state;
        m.edge = edge;
        m.at = { x: still.x + m.slip.x, y: still.y + m.slip.y };
        // Its gear keeps its place on the ground through a lunge, and slides across when the unit changes places.
        const spot = elephant ? ELEPHANT_GEAR : gearSpot(u.kind as UnitKind, stacked, town), rest = { x: middle.x + spot.x - still.x, y: middle.y + spot.y - still.y };
        const lag = !m.gear || input.reducedMotion || Math.hypot(m.gear.x - rest.x, m.gear.y - rest.y) * keep < 0.05 ? 0 : keep;
        m.gear = { x: rest.x + ((m.gear?.x ?? 0) - rest.x) * lag, y: rest.y + ((m.gear?.y ?? 0) - rest.y) * lag };

        // A blow on its way interrupts nothing until it lands.
        const blows = beats?.get(u.id) ?? [], own = blows.some(b => b.answer) ? blows.filter(b => !b.answer) : blows;
        const running = [...own].reverse().filter(b => t >= starts(b, steps) && (t < b.to || fallen || (b === wait?.strike && t < wait.until)));
        const beat = running.find(b => b.clip === Clip.Strike || t >= b.at) ?? running[0];
        // A second attack may begin exactly as the winner arrives.
        const fighting = beat && (!wait || t < wait.until || (wait.strike && t === wait.end && beat !== wait.strike));
        const water = isWaterTerrain(view.tiles[home]?.terrain), spent = Math.max(dt, went, leg ? 0 : unseen);
        const rolls = !water && !input.reducedMotion && DIPS[u.kind as UnitKind] !== undefined, packs = restsAt(u.kind as UnitKind);
        // In a replay it keeps its eye where it was until its own part is over, or it would turn from an enemy who is about to strike.
        const acted = own.some(b => b.to <= t) || !!steps?.some(s => (waits?.get(s)?.end ?? s.t1) <= t);
        const pending = death !== undefined || own.some(b => b.to > t) || !!steps?.some(s => (waits?.get(s)?.end ?? s.t1) > t);
        const gunOffset = water ? 0 : gunTurn(u.kind, base.piece.faction);
        const looks = watched.get(u.id), eyes = looks === undefined ? undefined : looks + gunOffset;
        // Between two of them it stays as the last one left it.
        const eyed = was?.watch !== undefined || eyes !== undefined;
        m.watch = leaves && was ? was.watch : !fx || !was || acted && !pending ? eyes : acted && eyed && m.turn > 0 ? m.rolling?.way ?? m.facing : was.watch;
        // Going aboard or ashore, it goes on the way it was drawn.
        if (!rolls) {
          if (m.rolling && (m.turn > 0 || was?.watch !== undefined)) { m.facing = m.rolling.way; m.turn = 1; }
          m.rolling = undefined;
        } else if (!m.rolling) {
          const out = m.turn > 0, way = out ? BOAT_RESTS + short(m.facing - BOAT_RESTS) * smooth(m.turn) : m.watch ?? packs;
          m.rolling = { way, from: out ? BOAT_RESTS : way, out, since: DUST_APART, puffs: [] };
          // He may still be turning to the shore as the boat lets him off.
          if (out) m.facing = BOAT_RESTS + short(m.facing - BOAT_RESTS);
        }
        const heavy = m.rolling && { ...m.rolling };
        m.rolling = heavy;
        // The time it began to turn back was one on the clock of that replay only.
        if (heavy?.back && !same) heavy.back = { ms: heavy.back.ms };
        // When it stops, how long a hex of its march takes, and what comes next: a blow or another step. A walk has no clock of its own.
        const ends = step ? wait?.end ?? step.t1 : 0, hexMs = step ? (step.t1 - step.t0) / (road!.length - 1) : SOLID_PACE.step;
        let after = Infinity, busy = -Infinity;
        if (heavy && step) {
          for (const b of own) if (b.to > ends) after = Math.min(after, starts(b, steps)); else busy = Math.max(busy, b.to);
          for (const s of steps!) if (s.t0 >= ends) after = Math.min(after, s.t0);
        }
        let ending = false, begun = Infinity;
        if (heavy && leg && !leaves) {
          if (!step) {
            heavy.back = { ms: TURNS_BACK_MS };
            begun = (TURNS_FROM - (1 - walk!.elapsed) * (road!.length - 1)) * SOLID_PACE.step;
            ending = begun > 0;
          } else if (after < (eyed ? Infinity : ends + TURNS_BACK_MS)) heavy.back = undefined;
          else {
            // It is done turning when the replay ends, also when it stops late, such as a winner who moves in.
            const at = Math.max(busy, ends - TURNS_FROM * Math.min(SOLID_PACE.step, hexMs) * (wait ? 0.7 : 1));
            heavy.back = { at, ms: Math.max(RETURN_MS, Math.min(TURNS_BACK_MS, fx!.plan.total - at)) };
            ending = t >= at;
          }
        }
        // A winner on foot or mounted who has nothing else to do turns back as he arrives.
        const latest = steps?.findLast(s => s.t0 <= t), last = latest && waits?.get(latest);
        const turning = !leaves && last?.turns !== undefined && t >= last.strike!.at && !input.reducedMotion && !fallen && !own.some(b => b.at > last.strike!.at && t >= starts(b, steps)) ? last : undefined;
        // Coming to a stop, it turns to whatever it will look at from there.
        if (turning || ending) m.watch = eyes;
        const rests = m.watch ?? packs;
        // He has turned back by the time he does anything else, also if no frame showed it.
        if (!turning && went > 0 && was?.turnsIn !== undefined && !input.reducedMotion) {
          m.turn = Number(m.watch !== undefined);
          m.facing = m.watch ?? m.facing;
        }
        // `ahead`: how many hexes further it has gone than its steps show. The board lifts it over a bridge by the way it has gone.
        let clip = Clip.Rest, progress = 0, total = 0, fade = 0, ahead = 0;
        if (leg && !fighting) {
          clip = Clip.Walk;
          // The stone eases in and out. The pack sets the steps per hex. A wait counts
          // each half of the last hex separately so a foot lands at the edge.
          const legs = road!.length - 1;
          total = wait ? legs + 1 : legs;
          progress = wait ? leg.across + Math.max(0, leg.across - (legs - 1))
            : legs * (step ? clamp((t - step.t0) / (step.t1 - step.t0)) : walk!.elapsed);
          if (wait?.strike && t >= wait.until) {
            // The strike ends in guard. Begin a fresh walking step there and let the feet
            // keep their ordinary, linear clock while the base eases across the last half hex.
            // A man slides less in two short steps. A horse's one round is as long as the way.
            const takes = wait.end - wait.until;
            total = takes >= TWO_STEPS_MS && giveOf(base.piece) === 1 && !isWaterTerrain(view.tiles[home]?.terrain) ? 2 : 1;
            progress = total * (t - wait.until) / takes;
            if (turning) total *= 1.5;
          }
          if (heavy) heavy.rises = undefined;
          const folds = FOLDS[u.kind as UnitKind];
          // A crew that waits for a body to fall keeps its feet where they are.
          if (heavy && folds && !wait?.strike && !(wait && u.kind === 'FieldCannon')) {
            // It is up a little after it stands, but before what comes at once, such as a fade, and by the end of the replay.
            const sets = step ? step.t0 : 0, stop = step ? ends : legs * hexMs, clock = step ? t : walk!.elapsed * stop;
            const up = Math.min(stop + (leaves ? 0 : folds.ms), after, step ? Math.max(stop, fx!.plan.total) : Infinity);
            const from = Math.max(sets, Math.min(stop, up - folds.least)), long = Math.max(1, up - from), over = sets + Math.min(FOLDS_OVER * hexMs, (from - sets) / 2);
            // How far its march is at a given time, without the folding.
            const marched = (at: number) => {
              if (!wait) return (at - sets) / hexMs;
              const { across } = legOf(step!.path, shareOf(step!, wait, at));
              return across + Math.max(0, across - (legs - 1));
            };
            const goes = progress;
            progress = clock < over ? (clock - sets) / (over - sets) * FOLDS_IN
              : clock < from ? FOLDS_IN + (marched(clock) - marched(over)) / (marched(from) - marched(over) || 1) * (total - 2 * FOLDS_IN)
              : total - FOLDS_IN * clamp((up - clock) / long);
            heavy.rises = { ms: up - clock, long, folded: clamp(Math.min(progress, total - progress) / FOLDS_IN), walked: progress, legs: total };
            ahead = goes - progress;
          }
          const covered = m.road === road ? Math.max(0, leg.done - m.done) : leg.done;
          m.rolled += covered;
          if (heavy) heavy.since += covered;
          m.done = leg.done;
        } else if (heavy?.rises && !fighting && !fallen && !veil && spent < heavy.rises.ms) {
          // Cut off on its way, it comes up from where it was.
          const { long, folded, walked } = heavy.rises, ms = Math.min(heavy.rises.ms - spent, long * folded);
          // Its feet go on from there too: only one that had the time to arrive, to the millisecond, has walked the whole way.
          const legs = heavy.rises.ms - spent <= long + 1 ? heavy.rises.legs : Math.min(heavy.rises.legs, walked + FOLDS_IN * folded);
          clip = Clip.Walk;
          total = legs;
          progress = legs - FOLDS_IN * ms / long;
          heavy.rises = { ms, long, folded: ms / long, walked: progress, legs };
          // It stands already.
          ahead = total - progress;
        } else if (heavy) heavy.rises = undefined;
        // How it goes over the ground, taken up by its body at once and by the rest of it later: between the two it leans.
        const sway = { x: 0, y: 0 }, bends = carried(u.kind as UnitKind), gone = bends && leg && !fighting ? { x: leg.a.x + (leg.b.x - leg.a.x) * leg.share, y: leg.a.y + (leg.b.y - leg.a.y) * leg.share } : undefined;
        // Most units stand, and have not moved yet.
        if (gone || m.gone || m.usual.x || m.usual.y) {
          const by = gone && m.gone && m.road === road && spent > 0 ? { x: (gone.x - m.gone.x) / spent, y: (gone.y - m.gone.y) / spent } : { x: 0, y: 0 };
          const mix = (from: Pt, to: Pt, ms: number) => { const k = Math.exp(-spent / ms); return { x: to.x + (from.x - to.x) * k, y: to.y + (from.y - to.y) * k }; };
          m.gone = gone;
          m.pace = mix(m.pace, by, TAKES_MS);
          m.usual = mix(m.usual, m.pace, SETTLES_MS);
          const much = water ? 0 : bends / PACE, dx = (m.pace.x - m.usual.x) * much, dy = (m.pace.y - m.usual.y) * much;
          const held = rolls ? Math.min(1, DIPS_MOST / (Math.hypot(dx, dy) || 1)) : 1, x = dx * held, y = dy * held;
          if (Math.hypot(x, y) >= 0.0005) { sway.x = x; sway.y = y; }
        }
        m.road = road;
        const lastLeg = latest?.path.slice(-2);
        if (turning && !leg && !fighting && !veil && t < turning.end + STEPS_ON_MS && !(water && shoreOf(view, u.kind as UnitKind, lastLeg![0]!, lastLeg![1]!, 1))) {
          // He goes on stepping where he stands while he turns.
          const steps = giveOf(base.piece) === 1 ? 2 : 1;
          clip = Clip.Walk; total = steps * 1.5; progress = steps * (1 + (t - turning.end) / STEPS_ON_MS / 2);
        }
        if (fighting && beat.clip === Clip.Strike) {
          clip = Clip.Strike;
          progress = t < beat.at ? CONTACT * (t - beat.from) / Math.max(1, beat.at - beat.from) : CONTACT + (1 - CONTACT) * (t - beat.at) / (beat.to - beat.at);
          if (base.piece.kind === 'Crossbowman' && !water && t >= beat.at + STRIKE_MS / 60) {
            // Row 22 clears the bolt. Keep the rail up through the last release and finish on time.
            const elapsed = t - beat.at, clear = 22 / 60, hold = 200;
            progress = clear + (1 - clear) * Math.max(0, elapsed - hold) / (beat.to - beat.at - hold);
          }
          if (beat === wait?.strike && t >= beat.at) {
            // The spear is still extended at 48% of the clip. Stay at contact briefly,
            // reach that pose at a quarter second, then recover up to the step.
            const elapsed = t - beat.at, hold = 60, withdraw = 250, extended = 0.48, drawn = (elapsed - withdraw) / (wait.until - beat.at - withdraw);
            progress = elapsed < withdraw ? CONTACT + (extended - CONTACT) * clamp((elapsed - hold) / (withdraw - hold))
              : extended + (1 - extended) * (wait.turns === undefined ? drawn : recovery(base.piece, drawn));
          }
        } else if (fighting) {
          // He faces the blow before it lands. One he has no time to recover from only shoves and tips him.
          clip = Clip.Hit;
          progress = cutShort(own, own.indexOf(beat), death, steps, waits) ? 0 : Math.max(0, (t - beat.at) / (beat.to - beat.at));
        }
        if (fallen) {
          clip = Clip.Fall;
          const k = clamp((t - death!) / DEATH_MS);
          // Leave idle twice as fast and still land at the end of the original fall.
          progress = member.atContact ? k + k * (1 - k) ** 2 : k;
          fade = fallenAway(fx!.plan, t - death!);
          // Which of his falls a rider shows (`fell` in board.rs): 1 facing left on the screen, 2 left and up, 3 right and up, 0 the rest. He never changes it on the way down.
          const seen = (fighting ? beat.heading : m.facing) - (cam.table?.turn ?? 0) * Math.PI / 180;
          total = m.fall ??= Math.cos(seen) > -0.5 ? +(Math.sin(seen) > 0) : Math.sin(seen) > 0 ? 2 : 3;
        }

        // A march has another number in the place of the fade, so whoever comes into sight or leaves it doesn't fade on one. Going aboard is sent apart, below.
        if (veil > 0 && clip !== Clip.Walk) fade = Math.max(fade, veil);

        // A winning tank straightens its gun before it starts driving into the hex.
        const aside = gunOffset && fighting && beat === wait?.strike ? gunOffset * smooth(clamp((wait.until - t) / TURN_MS)) : gunOffset;
        const beside = town && slot === AIR_BESIDE;
        const facing = fighting ? beat.heading + aside : leg ? heading(leg.a, leg.b) : beside ? AIR_BESIDE_HEADING : undefined;
        // His turn runs by the clock of the fight, also over what a fast replay left out at its end.
        m.turnsIn = turning && turning.turns! - t;
        const turnsIn = m.turnsIn ?? (unseen && !input.reducedMotion ? was?.turnsIn : undefined), back = turnsIn !== undefined && turnsIn <= unseen;
        // At rest, or as he arrives, he turns to the enemy he watches, if there is one.
        const calm = back || facing === undefined, holds = leaves && !!was && calm, aim = calm && !fallen && m.watch !== undefined ? m.watch : facing;
        // Whoever strikes faces his mark by then, however little time he has: his shot leaves along that line.
        const due = beside && !was ? 1 : !fighting || beat.clip !== Clip.Strike ? 0 : t >= beat.at ? 1 : went / (beat.at - t + went);
        if (heavy) {
          if (facing !== undefined && (!ending || fighting)) {
            if (!heavy.out) { heavy.out = true; heavy.from = m.facing = heavy.way; m.turn = 0; }
            if (!leg) heavy.back = undefined;
            const off = short(facing - m.facing);
            m.facing += off * (m.turn === 0 || due === 1 || Math.abs(off) < 0.01 ? 1 : Math.max(due, 1 - Math.exp(-spent / CORNER_MS)));
            m.turn = clamp(m.turn + Math.max(spent / TURN_MS, (1 - m.turn) * due));
          } else if (!fallen && !holds) {
            if (heavy.out) { heavy.out = false; heavy.from = heavy.way + short(rests - heavy.way); m.facing = heavy.way; m.turn = 1; }
            // It watches another enemy now.
            if (Math.abs(short(rests - heavy.from)) > 0.01) { heavy.from = heavy.way + short(rests - heavy.way); m.facing = heavy.way; m.turn = 1; heavy.back = undefined; }
            const { ms, at } = heavy.back ?? { ms: RETURN_MS };
            // However many frames were skipped, it is as far as the clock says, and no further: it still moves.
            m.turn = clamp(at === undefined ? m.turn - Math.min(spent, begun) / ms : Math.min(m.turn, 1 - (t - at) / ms));
          }
          heavy.way = heavy.from + (m.facing - heavy.from) * smooth(m.turn);
        } else if (!holds) {
          if (aim !== undefined) {
            const off = short(aim - m.facing);
            const near = m.turn === 0 || input.reducedMotion || due === 1 || Math.abs(off) < 0.01;
            m.facing = near ? aim : m.facing + off * Math.max(due, 1 - Math.exp(-(calm ? spent / WATCH_MS : dt / CORNER_MS)));
          }
          // One that comes into sight has stood that way all along.
          if (input.reducedMotion || !was && calm) m.turn = aim === undefined ? 0 : 1;
          else if (aim !== undefined) m.turn = clamp(m.turn + Math.max(dt / (calm ? RETURN_MS : TURN_MS), (1 - m.turn) * due));
          else if (!fallen) m.turn = clamp(m.turn - dt / RETURN_MS);
        }
        if (back && m.watch === undefined) m.turn = Math.min(m.turn, clamp(1 - (unseen - turnsIn!) / RETURN_MS));
        next.set(u.id, m);

        const placed = finishPlace(base, m.slip, member, view, fx?.plan, t, shown!.members, allied, small, giving, rooms, blows);
        const { way, give } = placed, off = { x: placed.x - m.at.x, y: placed.y - m.at.y };
        // What had pushed him when he was cut off eases away as well, but for what still does.
        const left = broken && was!.off ? { x: was!.off.x - off.x, y: was!.off.y - off.y } : m.eases ?? { x: 0, y: 0 };
        m.eases = input.reducedMotion || Math.hypot(left.x, left.y) * keep < 0.05 ? undefined : { x: left.x * keep, y: left.y * keep };
        const x = placed.x + (m.eases?.x ?? 0), y = placed.y + (m.eases?.y ?? 0);
        m.off = m.enters && { x: x - m.at.x, y: y - m.at.y };
        if (heavy) {
          const { puffs } = heavy, dry = (tile: number) => view.tiles[tile]?.visible && !isWaterTerrain(view.tiles[tile]!.terrain);
          for (const p of puffs) p.ms += dt;
          while (puffs.length && puffs[0]!.ms >= DUST_MS) puffs.shift();
          // Its wheels raise the dust at the back edge of its stand, and it hangs there as the machine goes on.
          if (!leg) heavy.since = DUST_APART;
          else if (!fighting && heavy.since >= DUST_APART) {
            const px = x + Math.sin(m.facing) * DUST_BACK, py = y - Math.cos(m.facing) * DUST_BACK, tile = footing(view, pixelToHex(px, py, HEX_SIZE));
            if (dry(tile)) puffs.push({ x: px, y: py, ms: 0, big: Math.min(1, Math.hypot(m.pace.x, m.pace.y) / PACE), seed: u.id + Math.round(m.rolled), tile });
            if (puffs.length > DUST_MOST) puffs.shift();
            heavy.since %= DUST_APART;
          }
          for (const p of puffs) if (dry(p.tile)) dust.push({ x: p.x, y: p.y, big: p.big, seed: p.seed, k: p.ms / DUST_MS, land: view.tiles[p.tile]!.terrain });
        }
        settling ||= !!m.eases || !fallen && calm && !holds && (heavy || aim === undefined ? m.turn > 0 : m.turn < 1 || m.facing !== aim) || !!heavy && (!!heavy.rises || heavy.puffs.length > 0) || m.slip.x !== 0 || m.slip.y !== 0 || lag > 0 || !input.reducedMotion && (sway.x !== 0 || sway.y !== 0);
        const lean = leaning(blows, t, member, base.piece.kind, give);
        lean.x = input.reducedMotion ? 0 : lean.x + sway.x; lean.y = input.reducedMotion ? 0 : lean.y + sway.y;
        let sent: Clip = clip, rolled = m.rolled;
        if (clip === Clip.Walk && giveOf(base.piece) === 1 && !water) {
          // A foot soldier counts individual steps after a win. Only the pack knows how many it takes per hex.
          if (leg ? wait?.strike && t >= wait.until : turning) sent = Clip.Advance;
          else if (step) {
            // His next blow can cut a road short. Close the stride before it takes over, without moving the blow.
            // A man on foot has no wheels. Send the remaining milliseconds in their place.
            let stop = ends;
            for (const beat of own) {
              const at = starts(beat, steps);
              if (at > t && at < stop) stop = at;
            }
            if (stop < ends && stop - t <= 210) { sent = Clip.Close; rolled = stop - t; }
          }
        }
        // His boat keeps to the way over the shore, whatever he does on the beach.
        if (shore) {
          const over = heading(leg!.a, leg!.b), bow = shore.boards || !was?.bow && !water ? { facing: over, turn: 1 } : water ? { facing: m.facing, turn: m.turn }
            : { facing: was!.bow!.facing + short(over - was!.bow!.facing) * (1 - Math.exp(-spent / CORNER_MS)), turn: clamp(was!.bow!.turn + spent / TURN_MS) };
          m.bow = bow;
          if (water) { m.facing = bow.facing; m.turn = bow.turn; }
        } else m.bow = undefined;
        const boat = boatAt(base, { x, y }), turned = heavy ? Number(m.turn > 0 || m.watch !== undefined) : smooth(m.turn), faces = heavy ? short(heavy.way) : m.facing;
        const oars = leg && (water || shore) && rowing(view, u.kind as UnitKind, step ? step.path : walk!.path.map(world), leg.across, shore);
        const change = changing(base), aboard = shore && water ? 1 : change.aboard, comes = water ? 0 : change.comes;
        const drawn = water ? boat : { x, y }, walks = clip === Clip.Walk, fades = !water && aboard > 0;
        if (walks && water && oars) { progress = oars.done; total = oars.total; }
        // A walk fades only with its number below zero: `ahead` has the place of the fade.
        rows.push(index, home, drawn.x, drawn.y, faces, turned, walks && fades ? -sent : sent, walks ? progress : clamp(progress), total, rolled,
          fades ? Math.max(fade, aboard) : walks ? ahead : fade, m.at.x + m.gear.x, m.at.y + m.gear.y, m.at.x + way.x + drawn.x - x, m.at.y + way.y + drawn.y - y, lean.x, lean.y);
        if (comes && oars) {
          rows.push(index, shore!.sea, boat.x, boat.y, m.bow!.facing, smooth(m.bow!.turn), -Clip.Walk, oars.done, oars.total, 0, 1 - comes, boat.x, boat.y, boat.x, boat.y, 0, 0);
        }
        places.set(u.id, { x: x + (boat.x - x) * aboard, y: y + (boat.y - y) * aboard, home, ...(shore && { boarding: { land: shore.land, share: smooth((shore.out - STEPS_OFF) / (1 - STEPS_OFF)) } }) });
      });
      memory = next;
      if (fx) shown.flyers.forEach((f, i) => {
        const spot = f.at(fx.t);
        if (!spot) return;
        const { home, share } = sighted(view, f, spot);
        air.set(f.id, { home, share });
        // One that set out as a sprite stays one until it is back.
        if (home >= 0 && looks.get(f.id)?.solid !== false) rows.push(shown!.members.length + i, home, spot.x, spot.y, spot.heading, 1,
          ALOFT + IN_THE_AIR[spot.clip], clamp(spot.share), flightHeight(input.cam, input.width, input.height, spot), spot.roll, 1 - clamp(spot.alpha * share), spot.x, spot.y, spot.x, spot.y, 0, 0);
      });
      return { rows: new Float32Array(rows), places, air, dust, settling };
    },
    /** How every aircraft of the fight is drawn, now that the board has said which pieces it `has`. */
    looks({ air }: Poses, has: ReadonlySet<number>): ReadonlyMap<number, AirLook> {
      // A solid one's bombs still fall once it is gone.
      const all = new Map(shown?.flyers.flatMap(f => { const was = looks.get(f.id); return was?.solid ? [[f.id, was] as const] : []; }));
      for (const [id, { home, share }] of air) all.set(id, { solid: looks.get(id)?.solid !== false && (home < 0 || has.has(id)), share });
      return looks = all;
    },
  };
}
