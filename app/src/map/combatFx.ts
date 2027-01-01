// Combat animation: the turn's fighting played back on the map in the order the rules resolved it (legatum-rules,
// resolution phases): first every shot of the ranged phase at once (arrows, bolts, shot and shells, city walls
// answering), then the movement rounds with each melee clash on the step where it happened, losses and captures.
//
// The plan is built once per resolved turn from the viewer's own events (nothing hidden is shown) and every frame is a
// pure function of the time since the turn resolved, so playback is deterministic, seekable (the media captures step it
// 1/60 s at a time) and testable without a canvas. Drawing lives in combatFxDraw.ts.
//
// The animation layer, for anyone adding a map effect (combat here; other payoff moments can follow the same shape):
//   - No library: effects are pure functions of elapsed ms, drawn by the map's own rAF loop on the existing canvas
//     (MapCanvas.tsx draw loop -> render.ts `inp.fx` -> combatFxDraw.ts). That keeps them deterministic, so the media
//     captures can frame-step them on Playwright's clock, and cheap (strokes, fills and pre-rendered wash sprites; no
//     shadowBlur, filters or per-frame canvases). Only canvas 2D calls WebKit (Safari) supports.
//   - Plan once, draw many: build a plain-data plan when the turn resolves (store.ts applyTurn attaches it to `anim`),
//     then each frame asks what is on screen at t (`fxUnits` for unit offsets, `drawCombatFx` for the effects).
//   - Gate every effect on `useCombatFx()` (feel/combatFxPreferences.ts: the Settings toggle and speed) and on
//     `prefers-reduced-motion` (MapCanvas `reducedMotion`): off means the plain behaviour, never a half effect.
//   - Keep the loop alive only while something plays (`fxLive`), so an idle map draws nothing extra.
//   - Atlas effects in combatFxDraw.ts: `cloud` (painted washes for dust, smoke and soot), `rays` (woodcut
//     sunburst), `flash`, `ring`, `debris`. Reuse them so every effect shares one line language (legatum-art).
//     The 3D table plays the same plan with solid marks of its own (combatFxTable.ts).
import type { Event, Hex, PlayerView, UnitKind, UnitView } from '../types';
import { BLOW_MS, crossingsOf, fighterSteps, lay, overAt, sortOut, type Crossings, type Sorted } from './edgeOfSight';
import { isDogfight, isFighter } from '../airText';
import { attackerUnit } from '../types';
import { distance, hexToPixel, hexEq, neighbors, tileIndex } from '../hex';
import { isWaterTerrain, KESHIG_KIND, unitClass, unitEraTier } from '../data';
import { siegePropFor } from '../siegeProps';
import { HEX_SIZE } from './grid';
import { isArmourKind, isGunKind } from './gunKind';

export interface Pt { x: number; y: number }

/** The aircraft kinds a strike can fly. */
export const AIR_CRAFT = ['Biplane', 'Bomber', 'JetBomber', 'Fighter', 'JetFighter', 'StealthBomber', 'StealthFighter'] as const;
export type Craft = (typeof AIR_CRAFT)[number];
const asCraft = (k: string | null | undefined, fallback: Craft): Craft => AIR_CRAFT.find((c) => c === k) ?? fallback;
/** What flies: by the shooter's kind and era (a city's walls by its owner's era). */
export type ShotKind = 'arrows' | 'bolts' | 'shot' | 'stone' | 'ball' | 'shell' | 'rocket' | 'drone' | 'bombs';

export interface FxShot {
  kind: ShotKind;
  /** World px: the shooter (a city's wall facing the target) and the target. */
  from: Pt;
  to: Pt;
  launch: number;
  flight: number;
  /** A known Field Cannon firing its own gun on the 3D table. Cities and siege bombards also fire balls. */
  fieldCannon?: true;
  /** It did damage (a red spark on impact); a miss still lands. */
  hit: boolean;
  /** Fired by a city's walls. */
  city: boolean;
  /** Aimed at a city (stones and dust off the walls). */
  atCity: boolean;
  /** The defending unit, which flinches on impact. */
  target: number | null;
  /** The firing unit, which recoils as it fires (null for a city). */
  shooter: number | null;
  /** The report names no unit and no city as its source: this seat saw neither, before the turn or after it. An aircraft is seen or not where it flies (`launchSeen`). */
  unseen?: true;
  /** An air strike's aircraft kind, whose it is, and whom it strikes. */
  craft?: (typeof AIR_CRAFT)[number];
  owner?: number;
  struck?: number;
  seed: number;
}

export interface FxClash {
  attacker: number | null;
  defender: number | null;
  from: Pt;
  to: Pt;
  /** The moment of contact. */
  t: number;
  /** The attacker lunges and falls back. A step into the hex supplies its own movement. */
  lunge: boolean;
  /** A 3D vehicle never lunges. Keep whether the rules gave it a step into the target this round. */
  vehicle?: 'stay' | 'advance';
  mounted: boolean;
  /** Gunpowder era or later: muskets and rifles fire as the lines close. */
  guns: boolean;
  /** Cartridge rifles (the Industrial era or later), which the gunshot recording fits; a musket has its own. */
  rifles?: boolean;
  /** Armoured vehicles (tanks and autonomous armour): fire a tank gun, not small arms, and have no hooves. */
  armour?: boolean;
  atCity: boolean;
  /** On the 3D map: an attacker on foot or mounted, with no water on either hex, who walks in after a kill (`waitsOf` in unitPoses.ts). */
  walksIn?: true;
  hit: boolean;
  seed: number;
  /** The round length of the plan it came from (an engagement in the queue keeps its own); else the plan's. */
  stepMs?: number;
}

/** Only the defender killed in 3D melee starts falling at contact, before the loss label. `late`: how long an attacker's fall there waits for the blow that kills him. */
export interface FxDeath { unit: UnitView; t: number; seed: number; atContact?: true; late?: number }

/**
 * An air strike met in the air (core `air::resolve_ranged_phase`): the striking aircraft flies in from its base, the
 * defender's Fighter scrambles from its city (or the city's Air Defence opens fire), they trade fire, and whichever
 * is shot down falls trailing smoke; a striker that survives turns back, its strike not landed. Aircraft never stand
 * on the map, so this is drawn in the air and never as a ground unit.
 */
export interface FxIntercept {
  striker: Craft;
  dogfight?: boolean;
  /** The intercepting Fighter's kind; null for a city's Air Defence (guns from the ground). */
  fighter: Craft | null;
  strikerId: number;
  fighterId: number;
  /** World px (ground under the aircraft): the striker's way in starts from `strikerFrom`; the Fighter's base (or the Air Defence city); where they meet. */
  strikerFrom: Pt;
  base: Pt;
  meet: Pt;
  meetHex: Hex;
  /** The striker comes into view, the two meet (first burst), and the exchange is over. */
  t0: number;
  tMeet: number;
  tOut: number;
  strikerHit: boolean;
  fighterHit: boolean;
  strikerDown: boolean;
  fighterDown: boolean;
  /** Whose aircraft each is, from the viewer's side (its team), so the result reads as good or bad news. */
  strikerMine: boolean;
  fighterMine: boolean;
  strikerOwner?: number;
  fighterOwner?: number;
  seed: number;
}
/** An aircraft in the air at one moment: ground position (world px), altitude (share of the cruising height), heading, roll and opacity. */
export interface AirPose { x: number; y: number; alt: number; ang: number; roll: number; alpha: number; smoke: number }
export interface FxCapture { city: number; at: Pt; t: number; owner: number; razed: boolean; orderedRaze: boolean }
/** Barbarians loot a capital (core `barbarians::loot_city`): Gold carried from the city out to the raider. */
export interface FxLoot { city: number; at: Pt; to: Pt; t: number; gold: number; seed: number }
/**
 * One continuous glide along a path: a unit's steps in consecutive rounds run together as one smooth move (eased only
 * at its ends), so a 3-hex charge is one charge, not three hops. Its rounds keep their timing (the middle runs at an
 * even pace, one hex per round), so units still meet where and when the rules had them meet. A unit that waits a
 * round starts a new glide.
 */
export interface FxStep {
  t0: number; t1: number; path: Pt[]; from: Pt; to: Pt;
  /** At the edge of sight (`edgeOfSight.ts`): it fades in before the step and out after it, and `hexes` are the tiles of its path. */
  enters?: { from: number; to: number };
  leaves?: { from: number; to: number };
  hexes?: Hex[];
}

export interface CombatPlan {
  /** Whose events and view it was built from. The 3D map casts nobody without both. */
  seat?: number;
  turn?: number;
  /** When the ranged phase is over: the movement rounds start then, or sooner if a blow follows a march. */
  volley: number;
  stepMs: number;
  /** Paced for the 3D map's pieces (`SOLID_PACE`). A turn keeps the pace it began with, whichever map shows the rest of it. */
  solid?: boolean;
  total: number;
  shots: FxShot[];
  clashes: FxClash[];
  /** On the 3D map: the blows with which those attacked hand to hand cost their attackers health. The attacker of each is the one who strikes back, for `blow`. */
  answers?: (FxClash & { blow: Event })[];
  deaths: FxDeath[];
  captures: FxCapture[];
  loots: FxLoot[];
  intercepts: FxIntercept[];
  /** Visible Walls damage and the impact that breached the ring. */
  wallBars: Map<number, { max: number }>;
  breaches: { city: number; at: Pt; t: number }[];
  /** Every moving unit's steps, round by round (a unit destroyed this turn too). */
  moves: Map<number, FxStep[]>;
  /** Rival units that came into sight or went out of it this turn (`edgeOfSight.ts`). */
  crossings?: Crossings;
  /** Units destroyed this turn, drawn from the view before the turn until they fall. */
  ghosts: Map<number, UnitView>;
  /** Per hex ("q,r"): when its first blow lands, so its damage cue appears then. */
  cueDelay: Map<string, number>;
  /** HP over the playback, per unit ("u7") and city ("c3"): the bars drop as each blow lands. */
  hp: Map<string, { t: number; hp: number }[]>;
  /** Your team's engagements, one after another (`buildCombatPlan` with `queue`); absent when everything plays at once. */
  queue?: FxQueue;
}

export const FLIGHT_MS: Record<ShotKind, number> = { arrows: 680, bolts: 440, shot: 170, stone: 920, ball: 540, shell: 700, rocket: 700, drone: 560, bombs: 760 };
/** Peak height of the arc as a share of the distance flown. */
export const ARC: Record<ShotKind, number> = { arrows: 0.34, bolts: 0.12, shot: 0.02, stone: 0.48, ball: 0.17, shell: 0.4, rocket: 0.4, drone: 0.06, bombs: 0 };
// Short volleys stay 150 to 300 ms apart (a volley and its answer read even in a 1.4 s trailer shot).
const STAGGER_MS = 190;
const STAGGER_CAP_MS = 1100;
const VOLLEY_TAIL_MS = 220;
/** How fast units cross the map: `step` ms a hex, sooner when a turn's longest march would pass `budget`, but never under `least`. */
export interface Pace { step: number; budget: number; least: number; solid?: boolean }
/** The painted tokens of the 2D map. */
export const FLAT_PACE: Readonly<Pace> = { step: 280, budget: 1400, least: 0 };
/** The solid pieces of the 3D map, whose legs, wheels and swings must match the ground they cover: one footfall a hex. */
export const SOLID_PACE: Readonly<Pace> = { step: 500, budget: 2000, least: 400, solid: true };
export const hexMs = (hexes: number, pace: Pace): number => Math.max(pace.least, Math.min(pace.step, pace.budget / Math.max(1, hexes)));
/** How long a fallen unit takes to go, and the longest after-effect (a capture). */
export const DEATH_MS = 700;
/** Delay from a fatal blow to the loss label and, outside 3D melee, the fall. */
export const LOSS_DELAY_MS = 60;
/** On the 3D map a defender strikes back this long after the blow: the attacker is still within his reach. A blow takes `WIND_UP_MS` to land. */
const ANSWER_MS = 200;
export const WIND_UP_MS = 350;
/** After its death (ms): when a fallen piece on the 3D map starts to go and is gone, and when the winner sets off onto its hex and is there.
 *  It falls for `DEATH_MS`, lies whole, and fades. The winner of a melee sets off and arrives later (`waitsOf` in unitPoses.ts). A turn runs on for longer than this after its last death. */
export const SOLID_FALL = { lies: 700, gone: 1050, enter: 600, entered: 1200 } as const;
/** The same for a turn that began on the 2D map. */
const FLAT_FALL = { lies: 462, gone: DEATH_MS, enter: 462, entered: DEATH_MS } as const;
export const fallTimes = (plan: Pick<CombatPlan, 'solid'>) => plan.solid ? SOLID_FALL : FLAT_FALL;
/** How much of a fallen piece is gone, `dt` after its death. */
export function fallenAway(plan: Pick<CombatPlan, 'solid'>, dt: number): number {
  const { lies, gone } = fallTimes(plan), k = clamp01((dt - lies) / (gone - lies));
  return k * k * (3 - 2 * k);
}
export const CAPTURE_MS = 1300;
/** How long the looted Gold takes to reach the raider. */
export const LOOT_MS = 1500;
const TAIL_MS = 500;
/** An interception: the striker's way in, the exchange of fire, a fall, the survivors' turn for home, and the gap between two. */
export const INTERCEPT_APPROACH_MS = 1500;
export const INTERCEPT_EXCHANGE_MS = 950;
export const INTERCEPT_FALL_MS = 1400;
export const INTERCEPT_LEAVE_MS = 1300;
export const INTERCEPT_GAP_MS = 900;
/** How long the "Intercepted" plate stays up after the first burst. */
export const INTERCEPT_LABEL_MS = 2600;
/** When the last of an interception has left the screen (the plate, a fall's impact smoke, a survivor heading home). */
export const interceptEnd = (x: FxIntercept) => Math.max(x.tMeet + INTERCEPT_LABEL_MS, x.tOut + INTERCEPT_FALL_MS + 1200, x.tOut + 700 + INTERCEPT_LEAVE_MS, x.tOut + FIGHTER_HOME_MS);

const key = (h: Hex) => `${h.q},${h.r}`;
export const world = (h: Hex): Pt => hexToPixel(h, HEX_SIZE);

/** Deterministic noise in [0, 1) for (seed, i). */
export function rnd(seed: number, i: number): number {
  let x = (seed * 374761393 + i * 668265263) | 0;
  x = Math.imul(x ^ (x >>> 13), 1274126177);
  x ^= x >>> 16;
  return (x >>> 0) / 4294967296;
}

/** The projectile a unit fires (null: it does not shoot). A siege engine's crew throws stones or shot at a city. */
export function shotKindFor(kind: UnitKind | null, era: number, siege: string | null, atCity: boolean): ShotKind {
  if (atCity && siege) return siege === 'bombard' ? 'ball' : 'stone';
  switch (kind) {
    case 'Archer': case 'CompositeArcher': case KESHIG_KIND: return 'arrows';
    case 'Crossbowman': return 'bolts';
    case 'Arquebusier': return 'shot';
    case 'FieldCannon': return 'ball';
    case 'Howitzer': case 'Artillery': return 'shell';
    case 'RocketArtillery': return 'rocket';
    case 'CombatDrone': return 'drone';
    case 'Biplane': case 'Bomber': case 'JetBomber': case 'Fighter': case 'JetFighter': case 'StealthBomber': case 'StealthFighter': return 'bombs';
    default: return cityShotKind(era);
  }
}

/** A Battle that is an air strike met in the air: an aircraft fought hand to hand (core plans the duel as a melee). */
export const isInterception = (e: Event): boolean => e.type === 'Battle' && !e.ranged && !!e.air_strike;

/**
 * Mobile aircraft meet over the target. For a battery, place the encounter on the approach to the city
 * when the attacker’s origin is visible. The map cue and animation share this position.
 */
export function interceptionHex(e: Extract<Event, { type: 'Battle' }>): Hex {
  if (e.meeting) return e.at;
  const from = e.attacker_at;
  if (!from || distance(from, e.at) < 2) return e.at;
  const toward = (h: Hex) => neighbors(h).reduce((best, n) => (distance(n, from) < distance(best, from) ? n : best));
  const one = toward(e.at);
  return distance(from, e.at) >= 4 ? toward(one) : one;
}

const STRIKE_CRAFT: Craft[] = ['Biplane', 'Bomber', 'JetBomber', 'StealthBomber'];
/**
 * The aircraft a rival air strike is drawn with when its kind is not your own: the kind the report or your sightings
 * name (core `air_contacts` from this turn's battles, then rival hangars seen at the base it flew from), else the
 * striking empire's bomber for its era. Never a shell from nowhere: an air strike always reads as an aircraft (#2097).
 */
export function rivalStrikeCraft(e: Extract<Event, { type: 'Battle' }>, before: PlayerView | null, after: PlayerView): Craft {
  const owner = e.attacker_owner;
  const base = e.attacker_at ? (after.cities.find((c) => hexEq(c.pos, e.attacker_at!)) ?? before?.cities.find((c) => hexEq(c.pos, e.attacker_at!))) : undefined;
  const known = (k: string | null | undefined): Craft | null => AIR_CRAFT.find((c) => c === k) ?? null;
  const contacts = [...(after.air_contacts ?? [])].filter((c) => c.owner === owner && known(c.kind)).sort((a, b) => b.turn - a.turn);
  const fromBase = base ? contacts.find((c) => c.city === base.id) ?? (after.air_sightings ?? []).find((s) => s.owner === owner && s.city === base.id && known(s.kind)) : undefined;
  const latest = contacts[0] && contacts[0].turn >= after.turn - 1 ? contacts[0] : undefined;
  const named = known(fromBase?.kind) ?? known(latest?.kind);
  if (isDogfight(e)) return named && isFighter(named) ? named : 'Fighter';
  if (named) return named;
  const era = Math.max(0, (after.players.find((p) => p.id === owner)?.era ?? 1) - 1);
  return [...STRIKE_CRAFT].reverse().find((k) => unitEraTier(k) <= era) ?? 'Biplane';
}

/** The bomber and the fighter an empire of an era (1-based) has, if it has any yet. */
export function craftOfEra(era: number): Craft[] {
  const FIGHTERS: Craft[] = ['Biplane', 'Fighter', 'JetFighter', 'StealthFighter'];
  return [STRIKE_CRAFT, FIGHTERS].flatMap((all) => [...all].reverse().find((k) => unitEraTier(k) <= era - 1) ?? []);
}

/** A city's walls fire by its owner's era (0-based): arrows, then bolts, cannon and shells. */
export function cityShotKind(era: number): ShotKind {
  return era <= 1 ? 'arrows' : era === 2 ? 'bolts' : era === 3 ? 'ball' : 'shell';
}

/**
 * The turn's combat as a plan, from the viewer's events; null when nothing was fought (plain moves keep the glide).
 * `before` is the viewer's view from before the turn (for shooters and units that died), `after` the new one.
 * With `queue`, the fights of the viewer's team play one engagement at a time after the moves (`queuedPlan`).
 */
export function buildCombatPlan(events: Event[], before: PlayerView | null, after: PlayerView, opts: { queue?: boolean; pace?: Pace } = {}): CombatPlan | null {
  if (!events.some((e) => FOUGHT.has(e.type))) return null;
  const pace = opts.pace ?? FLAT_PACE;
  const plan = (opts.queue ? queuedPlan(events, before, after, pace) : null) ?? fightPlan(events, before, after, pace, 0).plan;
  const crossings = crossingsOf(events, before, after);
  return crossings.size ? { ...plan, crossings } : plan;
}

/** The events a fight is made of; everything else (moves aside) is only looked up. */
const FOUGHT = new Set<Event['type']>(['Battle', 'UnitDestroyed', 'CityCaptured', 'CityLiberated', 'CityRazed', 'CityLooted']);

interface Rounds { steps: { unit: number; from: Hex; to: Hex; round: number }[]; battles: Map<number, number>; fought: Set<string>; late: boolean; after: boolean }
/**
 * Movement rounds: every unit takes at most one step per round, so a unit stepping again opens the next one. The engine settles
 * the fights of a step before its moves. With `ordered`, a blow opens a round of its own if either side has just moved, and so does
 * the step of a unit that has just been struck (`late`). `after`: at least one such blow follows a march.
 */
function roundsOf(events: Event[], ordered: boolean): Rounds {
  const out: Rounds = { steps: [], battles: new Map(), fought: new Set(), late: false, after: false };
  let round = 0;
  let moved = new Set<number | null>();
  let struck = new Set<number>();
  const next = () => { round++; moved = new Set(); struck = new Set(); };
  events.forEach((e, i) => {
    if (e.type === 'UnitMoved' && e.from && e.to) {
      if (ordered && struck.has(e.unit)) { next(); out.late = true; }
      if (moved.has(e.unit)) next();
      moved.add(e.unit);
      out.steps.push({ unit: e.unit, from: e.from, to: e.to, round });
    } else if (e.type === 'Battle' && !e.ranged && !isInterception(e)) {
      const attacker = attackerUnit(e.attacker);
      if (ordered && (moved.has(attacker) || e.defender.kind === 'Unit' && moved.has(e.defender.unit))) { next(); out.late = out.after = true; }
      if (e.defender.kind === 'Unit' && !e.meeting) struck.add(e.defender.unit);
      out.battles.set(i, round);
      out.fought.add(`${attacker},${round}`);
    }
  });
  return out;
}

/** Every fight and move of `events` on one clock: the ranged phase, then the movement rounds with their clashes. */
function planFor({ events, walkers, fighters }: Sorted, before: PlayerView | null, after: PlayerView, pace: Pace, ordered = false, rush = 0, wait = 0): CombatPlan {
  // A bombarding hit (rules 141) does no health damage but lands: show its impact like a hit.
  const bombarded = (at: Hex) => events.some((x) => (x.type === 'CityBombarded' || (x.type === 'BarbarianCampCleared' && x.bombed)) && x.at.q === at.q && x.at.r === at.r);
  const unitOf = (id: number | null): UnitView | null => id == null ? null
    : after.units.find((u) => u.id === id) ?? before?.units.find((u) => u.id === id) ?? null;
  const cityOf = (id: number) => after.cities.find((c) => c.id === id) ?? before?.cities.find((c) => c.id === id) ?? null;
  const eraOf = (player: number) => Math.max(0, (after.players.find((p) => p.id === player)?.era ?? 1) - 1);
  const craftOf = new Map([...(before?.aircraft ?? []), ...(after.aircraft ?? [])].map((a) => [a.id, a.kind]));
  const aircraft = new Set(craftOf.keys());

  const { steps, battles: battleRound, fought } = roundsOf(events, ordered);
  const rounds = steps.length ? Math.max(...steps.map((s) => s.round)) + 1 : 0;

  // The ranged phase: every shot in the order it resolved, staggered so a volley reads as a volley.
  const shots: FxShot[] = [];
  const shotCount = events.filter((e) => e.type === 'Battle' && e.ranged).length;
  // At very high counts the 60 ms floor takes precedence over the 1.1 s target span;
  // clamping launch times to that span would make the final shots fire together.
  const shotGap = shotCount <= 6 ? STAGGER_MS : Math.max(60, Math.min(STAGGER_MS, STAGGER_CAP_MS / (shotCount - 1)));
  // Show the dogfight before the Bomber arrives, just as the turn resolves it.
  let airClear = 0, encounter = 0;
  for (const e of events) {
    if (e.type !== 'Battle' || !isInterception(e)) continue;
    if (isDogfight(e)) airClear = encounter * INTERCEPT_GAP_MS + INTERCEPT_APPROACH_MS + INTERCEPT_EXCHANGE_MS;
    encounter++;
  }
  const impact = new Map<number, number>();
  const cueDelay = new Map<string, number>();
  const firstAt = (h: Hex, t: number) => { const k = key(h); if (!cueDelay.has(k) || cueDelay.get(k)! > t) cueDelay.set(k, t); };
  events.forEach((e, i) => {
    if (e.type !== 'Battle' || !e.ranged) return;
    const id = attackerUnit(e.attacker);
    const city = typeof e.attacker === 'object' ? cityOf(e.attacker.city) : null;
    const shooter = unitOf(id);
    const fromHex = e.attacker_at ?? shooter?.pos ?? city?.pos ?? null;
    const atCity = e.defender.kind === 'City' || after.cities.some((c) => hexEq(c.pos, e.at));
    const siege = shooter && atCity ? siegePropFor(before ?? after, shooter) : null;
    let kind: ShotKind;
    if (city) kind = cityShotKind(eraOf(city.owner));
    else if ((id != null && aircraft.has(id)) || e.air_strike) kind = 'bombs';
    else if (shooter) kind = shotKindFor(shooter.kind as UnitKind, unitEraTier(shooter.kind as UnitKind), siege, atCity);
    else kind = cityShotKind(eraOf(e.attacker_owner));
    const n = shots.length;
    const seed = 1 + i * 31 + (id ?? 0) * 7;
    const flight = FLIGHT_MS[kind] * (1 + rnd(seed, 2) * 0.08);
    // An air strike's aircraft crosses the map for half its pass (1.3 flights) before it is over the target and releases.
    const launch = n * shotGap + (shotCount <= 6 ? rnd(seed, 1) * 40 : 0) + (kind === 'bombs' ? airClear + flight * 1.3 : 0);
    const to = world(e.at);
    // An unseen shooter's fire still lands, from a little way off toward where it came from (or straight down).
    let from = fromHex ? world(fromHex) : { x: to.x - HEX_SIZE * 1.4, y: to.y - HEX_SIZE * 0.6 };
    if (city && fromHex) {
      // A city fires from its wall on the side facing its target.
      const d = Math.hypot(to.x - from.x, to.y - from.y) || 1;
      from = { x: from.x + (to.x - from.x) / d * HEX_SIZE * 0.55, y: from.y + (to.y - from.y) / d * HEX_SIZE * 0.55 };
    }
    const fieldCannon = pace.solid && kind === 'ball' && !city && !siege && shooter?.kind === 'FieldCannon';
    shots.push({ kind, from, to, launch, flight, ...(fieldCannon && { fieldCannon: true }), hit: e.damage_to_defender > 0 || bombarded(e.at), city: !!city, atCity, target: e.defender.kind === 'Unit' ? e.defender.unit : null, shooter: city ? null : id, seed, ...(!city && !shooter && kind !== 'bombs' && { unseen: true }), ...(kind === 'bombs' ? { craft: asCraft(craftOf.get(id ?? -1), rivalStrikeCraft(e, before, after)), owner: e.attacker_owner, struck: e.defender.owner } : {}) });
    impact.set(i, launch + flight);
    firstAt(e.at, launch + flight);
  });
  // Interceptions fly in the same ranged phase, one after another so each exchange reads on its own.
  const intercepts: FxIntercept[] = [];
  const inAir = new Set<number>();
  const team = new Set(after.players.filter((p) => p.team === after.team).map((p) => p.id));
  events.forEach((e, i) => {
    if (e.type !== 'Battle' || !isInterception(e) || e.defender.kind !== 'Unit') return;
    const strikerId = attackerUnit(e.attacker) ?? -1;
    const d = e.defender;
    const meetHex = interceptionHex(e);
    const meet = world(meetHex), base = world(e.at);
    const city = after.cities.find((c) => hexEq(c.pos, e.at)) ?? before?.cities.find((c) => hexEq(c.pos, e.at));
    // A city's Air Defence fights in a Jet Fighter's place and takes no damage (core `AIR_DEFENCE_INTERCEPTOR`).
    const airDefence = !e.meeting && d.unit_kind === 'JetFighter' && e.damage_to_defender === 0 && !!city && !!city.has_air_defence;
    // An unseen base: the striker comes in from a little way off, on the side away from the Fighter's base.
    let strikerFrom = e.attacker_at ? world(e.attacker_at) : null;
    if (!strikerFrom || Math.hypot(strikerFrom.x - meet.x, strikerFrom.y - meet.y) < HEX_SIZE) {
      const away = { x: meet.x - base.x, y: meet.y - base.y };
      const len = Math.hypot(away.x, away.y);
      strikerFrom = len > 1 ? { x: meet.x + away.x / len * HEX_SIZE * 4, y: meet.y + away.y / len * HEX_SIZE * 4 } : { x: meet.x - HEX_SIZE * 3.6, y: meet.y - HEX_SIZE * 1.4 };
    }
    const t0 = intercepts.length * INTERCEPT_GAP_MS;
    const tMeet = t0 + INTERCEPT_APPROACH_MS;
    intercepts.push({
      dogfight: isDogfight(e),
      striker: asCraft(craftOf.get(strikerId), rivalStrikeCraft(e, before, after)), fighter: airDefence ? null : asCraft(d.unit_kind, 'Fighter'),
      strikerId, fighterId: d.unit, strikerFrom, base, meet, meetHex, t0, tMeet, tOut: tMeet + INTERCEPT_EXCHANGE_MS,
      strikerHit: e.damage_to_attacker > 0, fighterHit: e.damage_to_defender > 0,
      strikerDown: e.attacker_hp_after <= 0, fighterDown: !airDefence && e.defender_hp_after <= 0,
      strikerMine: team.has(e.attacker_owner), fighterMine: team.has(d.owner), strikerOwner: e.attacker_owner, fighterOwner: d.owner, seed: 5 + i * 23,
    });
    inAir.add(strikerId); inAir.add(d.unit);
    firstAt(meetHex, tMeet + INTERCEPT_EXCHANGE_MS);
  });
  const volley = Math.max(shots.length ? Math.max(...shots.map((s) => s.launch + s.flight)) + VOLLEY_TAIL_MS : 0, ...intercepts.map((x) => x.tOut + VOLLEY_TAIL_MS));
  const stepMs = hexMs(rounds, pace), marches = volley - rush + wait;

  const moves = new Map<number, FxStep[]>();
  for (const s of steps) {
    const t0 = marches + s.round * stepMs;
    const list = moves.get(s.unit) ?? [];
    const last = list[list.length - 1];
    const to = world(s.to);
    // The next round's step continues the glide; a round spent waiting ends it, and so does a blow: it is struck from beside the target.
    if (last && !(ordered && fought.has(`${s.unit},${s.round}`)) && Math.abs(last.t1 - (t0 - stepMs * 0.06)) < 1 && last.to.x === world(s.from).x && last.to.y === world(s.from).y) {
      last.path.push(to);
      last.to = to;
      last.t1 = t0 + stepMs * 0.94;
    } else list.push({ t0, t1: t0 + stepMs * 0.94, path: [world(s.from), to], from: world(s.from), to });
    moves.set(s.unit, list);
  }

  // Melee: the clash lands mid-step of its round.
  const clashes: FxClash[] = [], blows = new Map<number, FxClash>(), wet = (h: Hex | null) => !!h && isWaterTerrain(after.tiles?.[tileIndex(h, after.width, after.height)]?.terrain);
  events.forEach((e, i) => {
    if (e.type !== 'Battle' || e.ranged || isInterception(e)) return;
    const r = battleRound.get(i) ?? 0;
    const id = attackerUnit(e.attacker);
    const a = unitOf(id);
    const t = marches + r * stepMs + stepMs * 0.5;
    const steppedIn = id != null && steps.some((s) => s.unit === id && s.round === r && hexEq(s.to, e.at));
    const fromHex = e.attacker_at ?? a?.pos ?? null;
    const to = world(e.at);
    const from = fromHex ? world(fromHex) : { x: to.x - HEX_SIZE * 1.5, y: to.y };
    const kind = (a?.kind ?? null) as UnitKind | null;
    const armour = !!kind && isArmourKind(kind);
    const vehicle = pace.solid && (armour || kind === 'MechanisedInfantry' || kind === 'HunterKiller');
    clashes.push({
      attacker: id, defender: e.defender.kind === 'Unit' ? e.defender.unit : null, from, to, t,
      lunge: !steppedIn && !vehicle, mounted: !vehicle && !!kind && unitClass(kind) === 'Mounted', guns: !!kind && unitEraTier(kind) >= 3, rifles: !!kind && unitEraTier(kind) >= 4,
      armour, ...(vehicle ? { vehicle: steppedIn ? 'advance' : 'stay' } : {}),
      atCity: e.defender.kind === 'City', hit: e.damage_to_defender > 0 || e.damage_to_attacker > 0, seed: 7 + i * 13,
      ...(pace.solid && kind && !isGunKind(kind) && !wet(e.at) && !wet(fromHex) && { walksIn: true as const }),
    });
    if (fromHex) blows.set(i, clashes.at(-1)!);
    impact.set(i, t);
    firstAt(e.at, t);
    if (fromHex && e.damage_to_attacker > 0) firstAt(fromHex, t);
  });

  // On the 3D map whoever cost his attacker health is seen to strike him: right after the blow, or with it if he falls to it
  // or has to wind up for an attack of his own.
  const answers: NonNullable<CombatPlan['answers']> = [], waits = new Map<number, number>();
  if (pace.solid) for (const [i, blow] of blows) {
    const e = events[i]!;
    if (e.type !== 'Battle' || e.defender.kind !== 'Unit' || e.damage_to_attacker <= 0) continue;
    const id = e.defender.unit, t = blow.t, kind = (unitOf(id)?.kind ?? e.defender.unit_kind ?? null) as UnitKind | null;
    const falls = events.flatMap((x, j) => x.type === 'Battle' && !x.ranged && !isInterception(x) && impact.has(j)
      && (x.defender.kind === 'Unit' && x.defender.unit === id && x.defender_hp_after <= 0 || attackerUnit(x.attacker) === id && x.attacker_hp_after <= 0) ? [impact.get(j)!] : []);
    const strikes = clashes.filter((c) => c.attacker === id && c.t >= t).map((c) => c.t - WIND_UP_MS);
    const wait = Math.max(0, Math.min(ANSWER_MS, ...[...falls, ...strikes].map((x) => x - t)));
    waits.set(i, wait);
    answers.push({ attacker: id, defender: blow.attacker, from: blow.to, to: blow.from, t: t + wait, lunge: false, mounted: false,
      guns: !!kind && unitEraTier(kind) >= 3, armour: !!kind && isArmourKind(kind), atCity: false, hit: true, seed: blow.seed + 6, blow: e });
  }

  // HP bars: the value before the turn, then each blow's result as it lands.
  const hp = new Map<string, { t: number; hp: number }[]>();
  const wallBars = new Map<number, { max: number }>();
  const wallsLeft = new Map<number, number>();
  const breaches: CombatPlan['breaches'] = [];
  const answered: { list: { t: number; hp: number }[]; at: number; wait: number }[] = [];
  const hpStep = (k: string, start: number | undefined, t: number, value: number, wait = 0) => {
    let list = hp.get(k);
    if (!list) { if (start == null) return; list = [{ t: -Infinity, hp: start }]; hp.set(k, list); }
    list.push({ t, hp: value });
    if (wait) answered.unshift({ list, at: list.length - 1, wait });
  };
  events.forEach((e, i) => {
    if (e.type !== 'Battle' || !impact.has(i)) return;
    const t = impact.get(i)!;
    if (e.defender.kind === 'Unit') { const id = e.defender.unit; hpStep(`u${id}`, before?.units.find((u) => u.id === id)?.hp, t, e.defender_hp_after); }
    else { const id = e.defender.city; hpStep(`c${id}`, before?.cities.find((c) => c.id === id)?.hp, t, e.defender_hp_after); }
    const a = attackerUnit(e.attacker);
    if (a != null && !e.ranged) hpStep(`u${a}`, before?.units.find((u) => u.id === a)?.hp, t, e.attacker_hp_after, waits.get(i));
  });
  // Projectiles can overtake one another: accumulate Walls loss in displayed impact order.
  const cityHits = [...impact].filter(([i]) => {
    const e = events[i]; return e.type === 'Battle' && e.defender.kind === 'City';
  }).sort(([i, t], [j, u]) => t - u || i - j);
  for (const [i, t] of cityHits) {
    const e = events[i];
    if (e.type !== 'Battle') continue;
    if (e.defender.kind === 'City') {
      const id = e.defender.city, old = before?.cities.find((c) => c.id === id);
      const tile = tileIndex(e.at, after.width, after.height);
      if (old?.visible && after.cities.find((c) => c.id === id)?.visible && after.tiles[tile]?.visible && (old.walls_hp ?? 0) > 0) {
        const left = wallsLeft.get(id) ?? old.walls_hp!;
        // Core reports the actual Walls loss + HP loss + carried damage, so Walls consume this first.
        const next = Math.max(0, left - e.damage_to_defender);
        wallBars.set(id, { max: old.walls_max_hp ?? old.walls_hp! });
        hpStep(`w${id}`, old.walls_hp, t, next);
        wallsLeft.set(id, next);
        if (left > 0 && next === 0 && events.some((x) => x.type === 'WallsBreached' && x.city === id)) {
          breaches.push({ city: id, at: world(e.at), t });
        }
      }
    }
  }
  // An attacker's bar drops as he is struck back, but not after the next blow he takes, or it would rise again.
  for (const { list, at, wait } of answered) list[at]!.t = Math.max(list[at]!.t, Math.min(list[at]!.t + wait, list[at + 1]?.t ?? Infinity));
  for (const list of hp.values()) list.sort((x, y) => x.t - y.t);

  // Losses: a unit falls when the blow that killed it lands.
  const deaths: FxDeath[] = [];
  const endMoves = marches + rounds * stepMs;
  const ghosts = new Map<number, UnitView>();
  events.forEach((e, i) => {
    // An aircraft shot down in the air falls in its interception, not as a figure toppling at its base.
    if (e.type !== 'UnitDestroyed' || inAir.has(e.unit)) return;
    let t = -1, atContact = false, late = 0;
    for (let j = i - 1; j >= 0; j--) {
      const b = events[j];
      if (b.type !== 'Battle') continue;
      const defending = b.defender.kind === 'Unit' && b.defender.unit === e.unit;
      if (!defending && attackerUnit(b.attacker) !== e.unit) continue;
      t = impact.get(j) ?? -1;
      atContact = !!pace.solid && defending && !b.ranged && t >= 0;
      if (!defending) late = waits.get(j) ?? 0;
      break;
    }
    const seen = before?.units.find((x) => x.id === e.unit);
    if (t < 0) {
      // No blow it fell to (caught in a city that fell, lost with its city): it still falls, after the moves, so no
      // loss passes silently (#2097). An aircraft lost in its hangar is not a figure on the map; the Losses card tells it.
      if (!seen || craftOf.has(e.unit) || AIR_CRAFT.some((k) => k === e.unit_kind)) return;
      t = Math.max(volley, endMoves);
    }
    const u = seen ?? { id: e.unit, owner: e.owner, kind: e.unit_kind, pos: e.at, hp: 0, military: true } as UnitView;
    deaths.push({ unit: u, seed: 3 + i * 17, ...(atContact ? { t, atContact: true } : { t: t + LOSS_DELAY_MS + late, ...(late && { late }) }) });
    ghosts.set(e.unit, u);
    firstAt(e.at, t + LOSS_DELAY_MS);
  });

  // Fire later so the faster ball still hits on the original clock. Work backwards: in a crowded
  // volley allow a longer flight if delaying the gun would crowd the next release or outlive its crew.
  let nextRelease = Infinity;
  for (let i = shots.length - 1; i >= 0; i--) {
    const s = shots[i]!;
    if (s.fieldCannon) {
      const hit = s.launch + s.flight, fall = deaths.find(d => d.unit.id === s.shooter);
      s.launch = Math.max(s.launch, Math.min(hit - s.flight / 2, nextRelease - Math.min(150, shotGap), (fall?.t ?? Infinity) - 1));
      s.flight = hit - s.launch;
    }
    nextRelease = Math.min(nextRelease, s.launch);
  }

  // Captures: when the taker's unit arrives in the city (else at the end of the moves).
  const captures: FxCapture[] = [];
  for (const e of events) {
    if (e.type !== 'CityCaptured' && e.type !== 'CityLiberated' && e.type !== 'CityRazed') continue;
    const c = cityOf(e.city);
    const pos = e.type === 'CityCaptured' ? c?.pos : e.at;
    if (!pos) continue;
    const taker = e.type === 'CityRazed' ? e.by : e.to;
    // A freed city flies its owner's flag when the liberator's unit walks in.
    const mover = e.type === 'CityLiberated' ? e.by ?? taker : taker;
    const arrive = steps.filter((s) => hexEq(s.to, pos) && unitOf(s.unit)?.owner === mover).map((s) => marches + s.round * stepMs + stepMs * 0.94);
    captures.push({ city: e.city, at: world(pos), t: arrive.length ? Math.min(...arrive) : Math.max(volley, endMoves), owner: taker,
      razed: e.type === 'CityRazed', orderedRaze: e.type === 'CityRazed' && !!e.ordered });
  }

  // Loot: after the blow that broke into the city, its Gold goes out to the raider, which stays where it attacked from.
  const loots: FxLoot[] = [];
  events.forEach((e, i) => {
    if (e.type !== 'CityLooted') return;
    let blow = -1;
    for (let j = i - 1; j >= 0; j--) {
      const b = events[j];
      if (b.type === 'Battle' && b.defender.kind === 'City' && b.defender.city === e.city) { blow = j; break; }
    }
    const b = blow >= 0 ? events[blow] : null;
    const raider = b?.type === 'Battle' ? b.attacker_at ?? unitOf(attackerUnit(b.attacker))?.pos ?? null : null;
    const at = world(e.at);
    const t = (blow >= 0 ? impact.get(blow) : undefined) ?? Math.max(volley, endMoves);
    loots.push({ city: e.city, at, to: raider ? world(raider) : { x: at.x + HEX_SIZE * 1.4, y: at.y + HEX_SIZE * 0.4 }, t: t + 160, gold: e.gold, seed: 11 + i * 19 });
    firstAt(e.at, t + 160);
  });

  // Units at the edge of sight. One that only shoots or is shot at shows up for that, and sets off when it is over.
  const ms = (hexes: number) => hexes * hexMs(hexes, pace);
  for (const [id, runs] of walkers) {
    const lands = shots.filter((s) => s.shooter === id || s.target === id).map((s) => s.launch + s.flight + BLOW_MS), start = Math.max(marches, ...lands);
    moves.set(id, lay(runs, start, ms, lands.length ? 0 : start));
  }
  for (const [id, f] of fighters) {
    const own = moves.get(id) ?? [], at = (e: Event) => impact.get(events.indexOf(e)) ?? own.at(-1)?.t1 ?? marches, blows = (f.blows.size ? [...f.blows] : [f.last]).map(at);
    const falls = deaths.filter((d) => clashes.some((c) => c.attacker === id && c.defender === d.unit.id && blows.includes(c.t))).map((d) => d.t + fallTimes(pace).entered);
    const list = fighterSteps(f, own, Math.min(...blows) - WIND_UP_MS, Math.max(...blows.map((t) => t + BLOW_MS), ...falls), ms);
    if (list.length) moves.set(id, list);
  }

  // A shot-only turn still leaves 600 ms after the volley marker to read the final impact.
  const ends = [volley + 100, endMoves, ...[...moves.values()].map((list) => overAt(list.at(-1)!)), ...clashes.map((c) => c.t + 900), ...deaths.map((d) => lossLabelAt(d) + DEATH_MS + 600), ...captures.map((c) => c.t + CAPTURE_MS), ...loots.map((l) => l.t + LOOT_MS + 400), ...breaches.map((b) => b.t + 900), ...intercepts.map(interceptEnd)];
  return { seat: after.me, turn: after.turn, volley, stepMs, ...(pace.solid ? { solid: true } : {}), total: Math.max(...ends) + TAIL_MS, shots, clashes, ...(answers.length ? { answers } : {}), deaths, captures, loots, intercepts, wallBars, breaches, moves, ghosts, cueDelay, hp };
}

// The engagement queue (#2097 Part 2; design review 2026-12-16, legatum-ui "Engagement queue"). Moves with no fight
// and the fights of other teams play together as before; each engagement of the viewer's team (fights within
// ENGAGEMENT_RADIUS of one another, or sharing a unit or city) then plays on its own beat, losses first, then in the
// order they resolved. No fight is dropped: with many beats each fight shortens, down to BEAT_FLOOR_MS after
// its BEAT_LEAD_MS lead, to fit QUEUE_BUDGET_MS. A unit that falls in a later beat stands where it was, at its health then, until its beat.

/** Fights this many hexes apart or closer are one engagement. */
export const ENGAGEMENT_RADIUS = 2;
/** The longest one beat holds the stage before the next starts (ms); a short fight moves on sooner. */
export const BEAT_MAX_MS = 2500;
/** The shortest a beat's fight gets after its lead, however many there are. */
export const BEAT_FLOOR_MS = 600;
/** Each beat opens with this much quiet (ms): the strip names the fight and the camera reaches it (`queueCamera.ts::GLIDE_MS`) before its first blow. */
export const BEAT_LEAD_MS = 400;
/** The camera glides to a fight only when it lies outside this central share of the map; its top edge is measured over the map below the fight strip. A fight inside it that a panel covers also brings the camera (`queueCamera.ts`). */
export const QUEUE_SAFE_FRAME = 0.6;
/** The least a damage figure shows once its blow has landed, when the next fight takes the stage (ms). */
export const CUE_MIN_MS = 900;
/** The whole queue's length when beats must shorten to fit (ms); past the floor it runs longer rather than drop a fight. */
export const QUEUE_BUDGET_MS = 8000;

/** One engagement of the viewer's team in the queue. */
export interface FxBeat {
  /** When it takes the stage on the turn's clock; its own plan starts `lead` ms later, sooner than `BEAT_LEAD_MS` if a march comes before the first blow. */
  start: number;
  lead: number;
  /** How much of the usual quiet its first march already fills (ms). */
  early: number;
  /** How long it holds the stage before the next one starts. */
  gap: number;
  /** Where to look (its first blow) and every tile it touches ("q,r"), for a replay. */
  at: Hex;
  center: Pt;
  hexes: string[];
  /** Everyone who takes part. */
  units: readonly number[];
  /** The viewer's team lost a unit or city in it. */
  loss: boolean;
  /** What is hitting you, for the playback strip (the store fills it: `celebrate/losses.ts::fightLabel`). */
  label?: string;
  /** Its own events, and its plan from 0 (replayed alone from the Losses card or the report). */
  events: Event[];
  plan: CombatPlan;
}
export interface FxQueue {
  beats: FxBeat[];
  /** When the first beat may start (the moves are over) and when the last one has played. */
  start: number;
  end: number;
  /** Everything else of the turn, on its own clock. */
  background: CombatPlan;
  /** One engagement replayed on its own: no camera moves and no count. */
  replay?: boolean;
  /** Skipped: what was left played at once. */
  skipped?: boolean;
  /** How much sooner a skip ended it: what waits for its end (`playedBoard.ts`, `momentFx.ts`) runs that far ahead. */
  jump?: number;
}

// The queue and the playback tail still count from the word, even when the fall starts sooner or waits for the blow.
export const lossLabelAt = (d: FxDeath) => d.t + (d.atContact ? LOSS_DELAY_MS : 0) - (d.late ?? 0);
/** When the 3D map shows the word: an attacker's waits for the blow that kills him. */
export const lossShownAt = (d: FxDeath) => lossLabelAt(d) + (d.late ?? 0);

/** When an engagement's outcome has been shown: its last blow, fall or capture. */
function decisiveMs(p: CombatPlan): number {
  return Math.max(0, ...p.shots.map((s) => s.launch + s.flight + 400), ...p.clashes.map((c) => c.t + 500), ...p.deaths.map((d) => lossLabelAt(d) + DEATH_MS),
    ...p.captures.map((c) => c.t + CAPTURE_MS / 2), ...p.loots.map((l) => l.t + LOOT_MS / 2), ...p.intercepts.map((x) => x.tOut + 400));
}

/** When a fight's last damage figure has had its least time on show (`CUE_MIN_MS`). */
const figuresMs = (p: CombatPlan) => Math.max(0, ...p.cueDelay.values()) + CUE_MIN_MS;

/**
 * Each beat's hold: its lead, then its fight clamped to [floor, max], the fights shortened to fit the budget but never
 * below the floor. What the budget has left lets a fight stay until its last figure has been `seen`, before the camera leaves.
 */
export function beatGaps(natural: number[], seen: number[] = natural): number[] {
  const clamp = (n: number) => Math.min(BEAT_MAX_MS, Math.max(BEAT_FLOOR_MS, n)), total = (list: number[]) => list.reduce((a, b) => a + b, 0);
  const fights = natural.map(clamp), waits = seen.map((s, i) => Math.max(0, clamp(s) - fights[i]));
  const sum = total(fights), room = QUEUE_BUDGET_MS - BEAT_LEAD_MS * fights.length;
  if (sum > room) return fights.map((f) => BEAT_LEAD_MS + Math.max(BEAT_FLOOR_MS, f * room / sum));
  const k = Math.min(1, (room - sum) / Math.max(1, total(waits)));
  return fights.map((f, i) => BEAT_LEAD_MS + f + waits[i] * k);
}

/** The approach to such a fight on the 3D map (ms a hex): a little quicker than a march, so that no turn gets longer, and never quicker than this. */
const APPROACH_MS = 433;
/** How long before the camera arrives a shot may leave (ms). */
const LOOSED_MS = 180;
/**
 * A plan whose blows land with the attacker beside its target. A march before the blow needs a round of its own. So that nothing
 * ends later it sets off sooner: while others still shoot, and then up to `spare` ms before the camera is there (`lead` is what
 * remains of that). A fight for which this is not enough keeps the shorter rounds, where the blow lands during the march.
 */
function fightPlan(all: Event[], before: PlayerView | null, after: PlayerView, pace: Pace, spare: number, divided: ReadonlySet<number> = new Set()): { plan: CombatPlan; lead: number; short: CombatPlan } {
  const townOf = (id: number) => (after.cities.find((c) => c.id === id) ?? before?.cities.find((c) => c.id === id))?.pos;
  const taken = all.flatMap((e) => e.type === 'CityCaptured' ? townOf(e.city) ?? [] : e.type === 'CityLiberated' || e.type === 'CityRazed' ? e.at : []);
  // One whose way is divided between two parts of the turn is not at the edge of sight where the first part ends.
  const crossings = new Map([...crossingsOf(all, before, after)].filter(([id]) => !divided.has(id)));
  const events = sortOut(all, crossings, taken);
  // A fight in the queue has its lead for a fade. Without one, the rounds wait for it.
  const plans = (by: Pace, ordered = false, rush = 0) => {
    const plan = planFor(events, before, after, by, ordered, rush), wait = spare ? 0 : fadesBefore(plan);
    return wait ? planFor(events, before, after, by, ordered, rush, wait) : plan;
  };
  const short = plans(pace);
  const { late, after: approach } = roundsOf(events.events, true);
  if (!late) return { plan: short, lead: spare, short };
  // Only an approach is quicker, and with it everyone in that fight, who share its clock. Where there is no spare time, or a unit only
  // leaves, the pace stays.
  const ms = spare && pace.solid && approach ? Math.min(APPROACH_MS, short.stepMs) : short.stepMs, own = { ...pace, step: ms, least: ms };
  let plan = plans(own, true);
  // In a queue a march, such as that of a unit leaving, may go on until the fight's last figure has been seen.
  const marched = Math.max(movesEnd(short), spare ? Math.max(decisiveMs(short), figuresMs(short)) : 0);
  let sooner = Math.max(0, movesEnd(plan) - marched, ...[decisiveMs, figuresMs, (p: CombatPlan) => p.total].map((end) => end(plan) - end(short)));
  if (sooner && plan.volley) {
    const rush = Math.min(sooner, idleMs(plan));
    plan = plans(own, true, rush);
    sooner -= rush;
  }
  // Nothing lands before the camera is there, though a shot may be on its way by then.
  const first = Math.min(...plan.shots.map((s) => Math.min(s.launch + LOOSED_MS, s.launch + s.flight)), ...plan.intercepts.map((x) => x.t0), ...plan.clashes.map((c) => c.t));
  return sooner <= Math.min(spare, first) + 1e-6 ? { plan, lead: spare - sooner, short } : { plan: short, lead: spare, short };
}
/** How much sooner the marches and blows could start with each shot still landing first on whoever and wherever they concern. */
function idleMs(plan: CombatPlan): number {
  const near = (a: Pt, b: Pt) => Math.hypot(a.x - b.x, a.y - b.y) < 1;
  let idle = plan.volley;
  for (const s of plan.shots) {
    const concerns = (id: number | null) => id != null && (id === s.shooter || id === s.target), lands = s.launch + s.flight;
    for (const [id, steps] of plan.moves) for (const step of steps) if (concerns(id) || step.path.some((p) => near(p, s.to))) idle = Math.min(idle, step.t0 - lands);
    for (const c of plan.clashes) if (concerns(c.attacker) || concerns(c.defender) || near(c.to, s.to)) idle = Math.min(idle, c.t - lands);
  }
  return idle;
}
/** When the last march ends, and at the least the volley. */
const movesEnd = (p: CombatPlan) => Math.max(p.volley, ...[...p.moves.values()].flatMap((steps) => steps.map(overAt)));
/** How long before a plan's own beginning its first fade starts. */
const fadesBefore = (p: CombatPlan) => Math.max(0, ...[...p.moves.values()].flatMap((steps) => steps.flatMap((s) => [s.enters, s.leaves].map((f) => -(f?.from ?? 0)))));

interface Engagement { members: Set<number>; units: Set<number>; hexes: Set<string>; at: Hex; mine: boolean; loss: boolean; first: number }

/** The turn's fights grouped into engagements (event indices), in resolution order. */
function engagements(events: Event[], before: PlayerView | null, after: PlayerView): Engagement[] {
  const team = new Set(after.players.filter((p) => p.team === after.team).map((p) => p.id));
  const cityPos = (id: number) => (after.cities.find((c) => c.id === id) ?? before?.cities.find((c) => c.id === id))?.pos ?? null;
  const parent = new Map<number, number>();
  const find = (i: number): number => { let r = i; while (parent.get(r) !== r) r = parent.get(r)!; parent.set(i, r); return r; };
  const union = (a: number, b: number) => { const x = find(a), y = find(b); if (x !== y) parent.set(Math.max(x, y), Math.min(x, y)); };
  const byKey = new Map<string, number>();
  const places: { i: number; at: Hex }[] = [];
  // Joined to what shares a unit or city with it, else to a fight close by, else on its own.
  const attach = (i: number, keys: string[], at: Hex | null, battle: boolean) => {
    parent.set(i, i);
    let joined = false;
    for (const k of keys) { const j = byKey.get(k); if (j == null) byKey.set(k, i); else { union(i, j); joined = true; } }
    if (at && (battle || !joined)) for (const p of places) if (distance(p.at, at) <= ENGAGEMENT_RADIUS) union(i, p.i);
    if (at && battle) places.push({ i, at });
  };
  const fought: number[] = [];
  events.forEach((e, i) => {
    if (e.type !== 'Battle') return;
    const a = attackerUnit(e.attacker);
    attach(i, [a != null ? `u${a}` : `c${(e.attacker as { city: number }).city}`, e.defender.kind === 'Unit' ? `u${e.defender.unit}` : `c${e.defender.city}`], e.at, true);
    fought.push(i);
  });
  events.forEach((e, i) => {
    if (e.type === 'UnitDestroyed') attach(i, [`u${e.unit}`], e.at, false);
    else if (e.type === 'CityLiberated') attach(i, [`c${e.city}`], e.at, false);
    else if (e.type === 'CityCaptured') attach(i, [`c${e.city}`], cityPos(e.city), false);
    else if (e.type === 'CityRazed' || e.type === 'CityLooted') attach(i, [`c${e.city}`], e.at, false);
    else return;
    fought.push(i);
  });
  const groups = new Map<number, Engagement>();
  for (const i of fought.sort((a, b) => a - b)) {
    const e = events[i];
    const root = find(i);
    const at = e.type === 'Battle' || e.type === 'UnitDestroyed' || e.type === 'CityRazed' || e.type === 'CityLiberated' || e.type === 'CityLooted' ? e.at : e.type === 'CityCaptured' ? cityPos(e.city) : null;
    let g = groups.get(root);
    if (!g) { g = { members: new Set(), units: new Set(), hexes: new Set(), at: at ?? { q: 0, r: 0 }, mine: false, loss: false, first: i }; groups.set(root, g); }
    g.members.add(i);
    if (at) g.hexes.add(key(at));
    if (e.type === 'Battle') {
      const a = attackerUnit(e.attacker);
      if (a != null) g.units.add(a);
      if (e.defender.kind === 'Unit') g.units.add(e.defender.unit);
      if (e.attacker_at) g.hexes.add(key(e.attacker_at));
      g.mine ||= team.has(e.attacker_owner) || team.has(e.defender.owner);
    } else if (e.type === 'UnitDestroyed') {
      g.units.add(e.unit);
      if (team.has(e.owner)) g.mine = g.loss = true;
    } else if (e.type === 'CityCaptured' || e.type === 'CityLiberated' || e.type === 'CityRazed') {
      const taker = e.type === 'CityRazed' ? e.by : e.type === 'CityLiberated' ? e.by ?? e.to : e.to;
      g.mine ||= team.has(e.from) || team.has(taker) || (e.type === 'CityLiberated' && team.has(e.to));
      if (team.has(e.from) && !team.has(taker)) g.loss = true;
      // The unit that walks in to take it plays in its beat.
      const pos = at;
      if (pos) for (const m of events) if (m.type === 'UnitMoved' && m.owner === taker && m.to && hexEq(m.to, pos)) g.units.add(m.unit);
    } else if (e.type === 'CityLooted') g.mine ||= team.has(e.owner);
  }
  return [...groups.values()];
}

/** The events of one part of the turn: its fights and the moves that play with them, with everything only looked up. */
const partOf = (events: Event[], members: Set<number>, plays: (unit: number, event: number) => boolean) =>
  events.filter((e, i) => (e.type === 'UnitMoved' ? plays(e.unit, i) : FOUGHT.has(e.type) ? members.has(i) : true));

/**
 * Nobody walks onto a tile before the one who stood there has left it or fallen there. The turn settled it in that order, but a
 * fight in the queue plays after the other moves, and its units wait for it. So whoever had a tile that another then entered
 * leaves it with the other moves, if he had not fought yet. Otherwise the one who comes after him waits before the tile for that
 * fight, and walks in with it. The result holds the last event of each such unit that plays with the other moves. Changes `all`.
 */
function handOver(events: Event[], before: PlayerView | null, after: PlayerView, all: Engagement[]): Map<number, number> {
  const early = new Map<number, number>(), fought = new Map<number, number>(), part = new Map<number, Engagement>();
  const crossings = crossingsOf(events, before, after);
  for (const g of all) for (const id of g.units) part.set(id, g);
  const entered: { unit: number; i: number; round: number; to: Hex }[] = [], left = new Map<string, { unit: number; i: number; round: number; fell: boolean }[]>();
  const leave = (at: Hex, unit: number, i: number, round: number, fell: boolean) => { const k = key(at); left.set(k, [...left.get(k) ?? [], { unit, i, round, fell }]); };
  let round = 0, moved = new Set<number>();
  events.forEach((e, i) => {
    const fights = (id: number | null) => { if (id != null && !fought.has(id)) fought.set(id, i); };
    if (e.type === 'UnitMoved') {
      // The steps of one round are made together, in no order.
      if (moved.has(e.unit)) { round++; moved = new Set(); }
      moved.add(e.unit);
      if (e.from) leave(e.from, e.unit, i, round, false);
      if (e.to) entered.push({ unit: e.unit, i, round, to: e.to });
    } else if (e.type === 'Battle') { fights(attackerUnit(e.attacker)); if (e.defender.kind === 'Unit') fights(e.defender.unit); }
    else if (e.type === 'UnitDestroyed') leave(e.at, e.unit, i, round, true);
  });
  /** The queued fight an event of this unit plays in, if any. */
  const queued = (unit: number, i: number) => { const g = part.get(unit); return g?.mine && !(i <= (early.get(unit) ?? -1)) ? g : undefined; };
  const late = new Set<number>();
  const join = (g: Engagement, unit: number) => {
    const other = part.get(unit);
    if (other === g) return;
    if (!other) { g.units.add(unit); part.set(unit, g); return; }
    for (const id of other.units) { g.units.add(id); part.set(id, g); }
    for (const m of other.members) g.members.add(m);
    for (const h of other.hexes) g.hexes.add(h);
    if (other.mine && (other.loss && !g.loss || other.loss === g.loss && other.first < g.first)) g.at = other.at;
    g.loss ||= other.loss;
    g.first = Math.min(g.first, other.first);
    all.splice(all.indexOf(other), 1);
  };
  for (let again = true; again;) {
    again = false;
    for (const { unit, i, round: at, to } of entered) for (const was of left.get(key(to)) ?? []) {
      if (was.unit === unit || (was.fell ? was.i > i : was.round > at)) continue;
      const first = queued(was.unit, was.i), then = queued(unit, i);
      if (!first || first === then || then && playsBefore(first, then)) continue;
      again = true;
      if (!then && !was.fell && !late.has(was.unit) && !crossings.has(was.unit) && (fought.get(was.unit) ?? Infinity) > was.i) early.set(was.unit, was.i);
      else {
        late.add(unit);
        // His steps up to that tile need not wait, unless they belong to a fight or to the edge of sight.
        if (!then) { if (crossings.has(unit) || (fought.get(unit) ?? Infinity) < i) early.delete(unit); else early.set(unit, i - 1); }
        join(first, unit);
      }
    }
  }
  return early;
}
const playsBefore = (a: Engagement, b: Engagement) => (a.loss === b.loss ? a.first < b.first : a.loss);

/** The turn with the viewer's team's engagements queued after the rest; null when the team fought nothing. */
function queuedPlan(events: Event[], before: PlayerView | null, after: PlayerView, pace: Pace): CombatPlan | null {
  const all = engagements(events, before, after);
  if (!all.some((g) => g.mine)) return null;
  const early = handOver(events, before, after, all), divided = new Set(early.keys()), sooner = (unit: number, i: number) => i <= (early.get(unit) ?? -1);
  const mine = all.filter((g) => g.mine).sort((a, b) => (playsBefore(a, b) ? -1 : 1));
  const queuedFights = new Set(mine.flatMap((g) => [...g.members]));
  const queuedUnits = new Set(mine.flatMap((g) => [...g.units]));
  const rest = new Set(events.flatMap((e, i) => (FOUGHT.has(e.type) && !queuedFights.has(i) ? [i] : [])));
  const background = fightPlan(partOf(events, rest, (unit, i) => !queuedUnits.has(unit) || sooner(unit, i)), before, after, pace, 0, divided).plan;
  const plans = mine.map((g) => { const part = partOf(events, g.members, (unit, i) => g.units.has(unit) && !sooner(unit, i)); return { g, part, ...fightPlan(part, before, after, pace, BEAT_LEAD_MS) }; });
  // Each fight keeps the slot its shorter rounds would have: time saved in one must not lengthen another.
  const gaps = beatGaps(plans.map((p) => decisiveMs(p.short)), plans.map((p) => figuresMs(p.short)));
  // The first fight's lead may be too short for one who has to fade out and in before it.
  const start = Math.max(movesEnd(background), fadesBefore(plans[0]!.plan) - plans[0]!.lead);
  let t = start;
  const beats: FxBeat[] = plans.map(({ g, part, plan, lead }, k) => {
    const beat: FxBeat = { start: t, lead, early: BEAT_LEAD_MS - lead, gap: gaps[k], at: g.at, center: world(g.at), hexes: [...g.hexes], units: [...g.units], loss: g.loss, events: part, plan };
    t += gaps[k];
    return beat;
  });
  return withQueue(background, beats, { start, end: queueEnd(beats) });
}

/** When the last beat has played and its last figure has been seen: then the turn's cards may cover the map. */
const queueEnd = (beats: FxBeat[]) => Math.max(0, ...beats.map((b) => b.start + b.lead + b.early + Math.max(BEAT_FLOOR_MS, Math.min(BEAT_MAX_MS, Math.max(decisiveMs(b.plan), figuresMs(b.plan)) - b.early))));

const laterBy = (s: FxStep, dt: number): FxStep => {
  const by = (f: FxStep['enters']) => f && { from: f.from + dt, to: f.to + dt };
  return { ...s, t0: s.t0 + dt, t1: s.t1 + dt, ...(s.enters && { enters: by(s.enters) }), ...(s.leaves && { leaves: by(s.leaves) }) };
};
/** The background with each beat's plan shifted to its start, as one plan on one clock. */
function withQueue(bg: CombatPlan, beats: FxBeat[], q: Omit<FxQueue, 'beats' | 'background'>): CombatPlan {
  const out: CombatPlan = {
    ...bg, shots: [...bg.shots], clashes: bg.clashes.map((c) => ({ ...c, stepMs: c.stepMs ?? bg.stepMs })), answers: [...bg.answers ?? []], deaths: [...bg.deaths], captures: [...bg.captures],
    loots: [...bg.loots], intercepts: [...bg.intercepts], wallBars: new Map(bg.wallBars), breaches: [...bg.breaches], moves: new Map(bg.moves),
    ghosts: new Map(bg.ghosts), cueDelay: new Map(bg.cueDelay), hp: new Map(bg.hp),
  };
  for (const { plan: p, start, lead } of beats) {
    const dt = start + lead;
    out.shots.push(...p.shots.map((s) => ({ ...s, launch: s.launch + dt })));
    out.clashes.push(...p.clashes.map((c) => ({ ...c, t: c.t + dt, stepMs: c.stepMs ?? p.stepMs })));
    out.answers!.push(...(p.answers ?? []).map((c) => ({ ...c, t: c.t + dt })));
    out.deaths.push(...p.deaths.map((d) => ({ ...d, t: d.t + dt })));
    out.captures.push(...p.captures.map((c) => ({ ...c, t: c.t + dt })));
    out.loots.push(...p.loots.map((l) => ({ ...l, t: l.t + dt })));
    out.intercepts.push(...p.intercepts.map((x) => ({ ...x, t0: x.t0 + dt, tMeet: x.tMeet + dt, tOut: x.tOut + dt })));
    out.breaches.push(...p.breaches.map((b) => ({ ...b, t: b.t + dt })));
    for (const [id, w] of p.wallBars) out.wallBars.set(id, w);
    for (const [id, u] of p.ghosts) out.ghosts.set(id, u);
    for (const [id, steps] of p.moves) out.moves.set(id, [...(out.moves.get(id) ?? []), ...steps.map((s) => laterBy(s, dt))]);
    for (const [k, d] of p.cueDelay) out.cueDelay.set(k, Math.min(out.cueDelay.get(k) ?? Infinity, d + dt));
    for (const [k, list] of p.hp) {
      const shifted = list.map((x) => ({ t: x.t + dt, hp: x.hp }));
      const old = out.hp.get(k);
      out.hp.set(k, old ? [...old, ...shifted.filter((x) => x.t !== -Infinity)].sort((a, b) => a.t - b.t) : shifted);
    }
    out.total = Math.max(out.total, dt + p.total);
  }
  return { ...out, queue: { ...q, beats, background: bg } };
}

/** The beat on stage at `t` (its index), or -1 before the first and once the queue is over. */
export function beatAt(q: FxQueue, t: number): number {
  if (t >= q.end) return -1;
  let k = -1;
  q.beats.forEach((b, i) => { if (b.start <= t) k = i; });
  return k;
}

/**
 * When the fight after this tile's takes the stage: its damage figure goes then (`cues.ts::cuesAt`). Undefined for the
 * last fight, a tile outside the queue and a replay. Once the queue is skipped what is left plays together, so only a
 * figure whose next fight had already taken the stage still goes then.
 */
export function cueLeave(plan: CombatPlan, hex: Hex): number | undefined {
  const q = plan.queue;
  if (!q) return undefined;
  const k = q.beats.findIndex((b) => b.plan.cueDelay.has(`${hex.q},${hex.r}`));
  const next = k < 0 ? undefined : q.beats[k + 1]?.start;
  return next != null && q.skipped && next >= q.end ? undefined : next;
}

/** Skipped at `t`: every beat whose fight has not begun starts it now, or once its units are there, all together, with no more camera moves. */
export function skipQueue(plan: CombatPlan, t: number): CombatPlan {
  const q = plan.queue;
  if (!q || q.skipped || q.replay) return plan;
  // A beat already on stage keeps its start (its fight begins now): the figures it sent off stay gone (`cueLeave`).
  const beats = q.beats.map((b) => {
    if (b.start + b.lead <= t) return b;
    // Who marched with the others first finishes that march, and his whole fight waits for him.
    const from = Math.max(t, ...b.units.flatMap((id) => q.background.moves.get(id)?.map((s) => overAt(s) - Math.min(0, b.plan.moves.get(id)?.[0]?.enters?.from ?? 0)) ?? []));
    const start = Math.min(b.start, t);
    return { ...b, start, lead: from - start };
  });
  return { ...withQueue(q.background, beats, { start: q.start, end: t, skipped: true, jump: Math.max(0, q.end - t) }), crossings: plan.crossings };
}

/** One engagement on its own, from its start (a tap on a loss in the Losses card or the turn report). */
export function replayPlan(beat: FxBeat): CombatPlan {
  const one = { ...beat, start: 0, lead: 0 };
  return { ...beat.plan, queue: { beats: [one], start: 0, end: queueEnd([one]), background: beat.plan, replay: true } };
}

const easeInOut = (k: number) => (k < 0.5 ? 2 * k * k : 1 - Math.pow(-2 * k + 2, 2) / 2);
const clamp01 = (k: number) => Math.max(0, Math.min(1, k));

/**
 * A glide's progress at k in [0, 1]: eased in and out over its first and last half-hex, an even pace in between, so
 * a one-hex step is a smooth ease and a long charge keeps one hex per round in the middle.
 */
export function glideEase(k: number, hexes: number): number {
  const e = Math.min(0.5, 0.5 / Math.max(1, hexes));
  if (k <= 0) return 0;
  if (k >= 1) return 1;
  // Trapezoidal speed: accelerate over e, cruise, decelerate over e; the area under it is 1.
  const v = 1 / (1 - e);
  if (k < e) return (v * k * k) / (2 * e);
  if (k > 1 - e) { const r = 1 - k; return 1 - (v * r * r) / (2 * e); }
  return v * (k - e / 2);
}

/**
 * How long the moves of a turn without a fight take, and with a solid pace each unit's own time a hex: there every unit
 * walks at the pace of a fight's rounds and is done after its own hexes. Tokens all glide for the whole of it.
 */
export function plainMoves(hexes: number, pace: Pace): { duration: number; stepMs?: number } {
  if (!pace.solid) return { duration: Math.min(1400, 260 + hexes * 230) };
  const stepMs = hexMs(hexes, pace);
  return { duration: hexes * stepMs, stepMs };
}
/** A unit's progress on such a move at `t`: the even share `k` of its time, and the eased share `e` of its way. */
export function plainGlide(hexes: number, t: number, duration: number, stepMs?: number): { k: number; e: number } {
  const k = clamp01(t / (stepMs ? stepMs * hexes : duration));
  return { k, e: stepMs ? glideEase(k, hexes) : easeInOut(k) };
}

/** A point `k` (0..1) of the way along a path, by length. */
function along(path: Pt[], k: number): Pt {
  let total = 0;
  for (let i = 1; i < path.length; i++) total += Math.hypot(path[i].x - path[i - 1].x, path[i].y - path[i - 1].y);
  let d = k * total;
  for (let i = 1; i < path.length; i++) {
    const a = path[i - 1], b = path[i];
    const seg = Math.hypot(b.x - a.x, b.y - a.y);
    if (d <= seg || i === path.length - 1) {
      const f = seg ? Math.min(1, d / seg) : 1;
      return { x: a.x + (b.x - a.x) * f, y: a.y + (b.y - a.y) * f };
    }
    d -= seg;
  }
  return path[path.length - 1];
}

/** The step a planned unit is on at `t`, or waits for, or has made last. One that was out of sight between two is on the second as soon as it begins to show there. */
export const stepNow = (steps: readonly FxStep[], t: number): FxStep => steps.findLast((s, i) => !i || (s.enters ? t >= s.enters.from : t > steps[i - 1]!.t1))!;
/** Where it stands then. How much of it is there: `veilAt` in edgeOfSight.ts. */
export function stepPos(steps: readonly FxStep[], t: number): Pt {
  const s = stepNow(steps, t);
  return t <= s.t0 ? s.from : t <= s.t1 ? along(s.path, glideEase((t - s.t0) / (s.t1 - s.t0), s.path.length - 1)) : s.to;
}

/** A fallen unit as drawn: it topples (`tilt`, radians, about its base), sinks and fades. */
export interface FxGhost { unit: UnitView; x: number; y: number; alpha: number; sink: number; tilt: number }

export interface FxUnits {
  /** World positions of every unit the plan moves. */
  pos: Map<number, Pt>;
  /** World offsets: lunges, recoils and flinches. */
  shift: Map<number, Pt>;
  /** Units destroyed this turn, still standing (or falling). */
  ghosts: FxGhost[];
}

/** When a lunge sets out before the blow, how long it stays there after it, and how long it takes to come back (ms). */
export interface LungeTimes { out: number; stay: number; back: number }
/**
 * A token darts at the pace of its round. A solid piece goes with its strike (`STRIKE_MS` in unitPoses.ts): it winds up in
 * its place, is there as the weapon lands, stays for the follow-through and is back as the swing is over.
 */
export const lungeTimes = (stepMs: number, solid = false): LungeTimes =>
  ({ out: stepMs * 0.42, ...(solid ? { stay: 100, back: 550 } : { stay: 0, back: stepMs * 0.9 }) });
export const lungeReach = (mounted: boolean) => (mounted ? 0.5 : 0.4);

/** The lunge's offset toward the target, as a share of the way: out fast, a beat at contact, back slower. */
export function lungeAmount(dt: number, { out, stay, back }: LungeTimes, mounted: boolean): number {
  const reach = lungeReach(mounted);
  if (dt < -out || dt > stay + back) return 0;
  if (dt < 0) { const k = 1 + dt / out; return reach * k * k; }
  return reach * (1 - easeInOut(clamp01((dt - stay) / back)));
}

/** A struck unit's flinch: a short damped shake away from the blow. */
export function flinch(dt: number): number {
  if (dt < 0 || dt > 260) return 0;
  const k = dt / 260;
  return Math.sin(k * Math.PI * 5) * (1 - k) * 2.6;
}

/** How far a shooter kicks back (share of a hex) `dt` ms after it fires: guns hard, bows barely. */
export function recoil(dt: number, kind: ShotKind): number {
  const amount = kind === 'ball' || kind === 'shell' || kind === 'rocket' ? 0.13 : kind === 'shot' || kind === 'stone' ? 0.07 : 0.035;
  if (dt < 0 || dt > 420) return 0;
  return dt < 50 ? amount * (dt / 50) : amount * (1 - easeInOut((dt - 50) / 370));
}

/** Unit positions, lunges, flinches and the fallen at `t` ms into the plan. */
export function fxUnits(plan: CombatPlan, t: number): FxUnits {
  const pos = new Map<number, Pt>();
  for (const [id, steps] of plan.moves) {
    pos.set(id, stepPos(steps, t));
  }
  const shift = new Map<number, Pt>();
  const add = (id: number | null, dx: number, dy: number) => {
    if (id == null || (!dx && !dy)) return;
    const s = shift.get(id) ?? { x: 0, y: 0 };
    shift.set(id, { x: s.x + dx, y: s.y + dy });
  };
  for (const c of plan.clashes) {
    const dx = c.to.x - c.from.x, dy = c.to.y - c.from.y;
    const d = Math.hypot(dx, dy) || 1;
    if (c.lunge) { const k = lungeAmount(t - c.t, lungeTimes(c.stepMs ?? plan.stepMs, plan.solid), c.mounted); add(c.attacker, dx * k, dy * k); }
    if (c.hit) { const f = flinch(t - c.t); add(c.defender, dx / d * f, dy / d * f); }
  }
  for (const s of plan.shots) {
    const dx = s.to.x - s.from.x, dy = s.to.y - s.from.y, d = Math.hypot(dx, dy) || 1;
    if (s.shooter != null) {
      const k = recoil(t - s.launch, s.kind) * HEX_SIZE;
      add(s.shooter, -dx / d * k, -dy / d * k);
    }
    if (!s.hit || s.target == null) continue;
    const f = flinch(t - s.launch - s.flight);
    add(s.target, dx / d * f, dy / d * f);
  }
  const ghosts: FxGhost[] = [];
  for (const d of plan.deaths) {
    const k = (t - d.t) / DEATH_MS;
    if (t - d.t >= fallTimes(plan).gone) continue;
    const steps = plan.moves.get(d.unit.id);
    const p = steps ? stepPos(steps, Math.min(t, d.t)) : world(d.unit.pos);
    const s = shift.get(d.unit.id) ?? { x: 0, y: 0 };
    const fall = clamp01(k);
    const side = rnd(d.seed, 5) < 0.5 ? -1 : 1;
    // A solid piece's banner is half gone as its body comes to lie, and goes with it.
    const alpha = plan.solid ? (1 - easeInOut(clamp01((t - d.t - 150) / 350)) / 2) * (1 - fallenAway(plan, t - d.t)) : 1 - Math.max(0, fall - 0.35) / 0.65;
    ghosts.push({ unit: d.unit, x: p.x + s.x, y: p.y + s.y, alpha, sink: fall * 5, tilt: side * 1.25 * easeInOut(Math.min(1, fall * 1.6)) });
  }
  return { pos, shift, ghosts };
}

/** Is anything of the plan still on screen at `t`? */
export const fxLive = (plan: CombatPlan, t: number) => t >= 0 && t < plan.total;

/** Where a fallen unit was when its blow landed. */
export function deathPos(plan: CombatPlan, d: FxDeath): Pt {
  const steps = plan.moves.get(d.unit.id);
  return steps ? stepPos(steps, d.t) : world(d.unit.pos);
}

/** When a cue appears (ms): with the first blow on its hex, but what an attacker lost appears as he is struck back for that very blow. */
export const cueShownAt = (plan: CombatPlan, hex: Hex, blow?: Event): number =>
  (blow && plan.answers?.find((a) => a.blow === blow)?.t) ?? plan.cueDelay.get(`${hex.q},${hex.r}`) ?? 0;

/** A unit's ("u7") or city's ("c3") HP as its bar shows it at `t`; undefined when the plan does not touch it. */
export function hpAt(plan: CombatPlan, key: string, t: number): number | undefined {
  const list = plan.hp.get(key);
  if (!list) return undefined;
  // Each blow drains the bar over a short moment rather than jumping it.
  let v = list[0].hp;
  for (const s of list) {
    if (s.t > t) break;
    const k = Math.min(1, (t - s.t) / HP_DRAIN_MS);
    const now = v + (s.hp - v) * (1 - (1 - k) * (1 - k));
    // On the 3D map the bar shows a loss in the same frame as its number, not once enough has drained to round to a point.
    v = plan.solid && s.hp < v ? Math.max(s.hp, Math.min(v - 1, now)) : now;
  }
  return Math.round(v);
}

/** When a unit's own fights are over: its last blow, given or taken, or the city it takes. Null for a unit that did not fight. */
export function fightsOver(plan: CombatPlan, unit: number): number | null {
  const last = plan.moves.get(unit)?.at(-1)?.to;
  const ends = [...plan.shots.filter((s) => s.shooter === unit || s.target === unit).map((s) => s.launch + s.flight),
    ...[...plan.clashes, ...plan.answers ?? []].filter((c) => c.attacker === unit || c.defender === unit).map((c) => c.t),
    ...plan.captures.filter((c) => last && Math.hypot(c.at.x - last.x, c.at.y - last.y) < 1).map((c) => c.t)];
  return ends.length ? Math.max(...ends) : null;
}
export const HP_DRAIN_MS = 380;

/** When the plan takes the city on `hex` (null: it takes none there). */
export function captureTime(plan: CombatPlan, hex: Hex): number | null {
  const at = world(hex);
  const c = plan.captures.find((x) => Math.abs(x.at.x - at.x) < 1 && Math.abs(x.at.y - at.y) < 1);
  return c ? c.t : null;
}

const INTERCEPT_RUN_HEX = 3.4;
export const TURN_MS = 700;
const unitDir = (a: Pt, b: Pt): Pt => { const d = Math.hypot(b.x - a.x, b.y - a.y); return d > 0.5 ? { x: (b.x - a.x) / d, y: (b.y - a.y) / d } : { x: 1, y: 0 }; };
const turnSide = (x: FxIntercept) => (rnd(x.seed, 1) < 0.5 ? -1 : 1);

/** A shot-down aircraft: it slews off to one side and back from where it was heading (never on into its target), loses height ever faster, yaws and rolls, trailing smoke; null once it has hit the ground. */
function fallPose(p: Pt, u: Pt, speed: number, dt: number, side: number): AirPose | null {
  const k = dt / INTERCEPT_FALL_MS;
  if (k > 1) return null;
  const a = side * 2.5;
  const off = { x: u.x * Math.cos(a) - u.y * Math.sin(a), y: u.x * Math.sin(a) + u.y * Math.cos(a) };
  // It carries on for a moment, then slews round onto `off`.
  const w = easeInOut(clamp01(k * 1.6));
  const d = { x: u.x * (1 - w) + off.x * w, y: u.y * (1 - w) + off.y * w };
  const run = speed * dt * (1 - 0.4 * k);
  return { x: p.x + d.x * run, y: p.y + d.y * run, alt: 1 - k * k, ang: Math.atan2(d.y, d.x) + side * 0.4 * k, roll: side * k * 2.4, alpha: Math.min(1, (1 - k) * 12), smoke: 1 };
}

/** A Fighter that came through: it peels off its wing and flies home to its own city, losing height as it nears it, fading out over it. */
function homePose(p: Pt, u: Pt, base: Pt, dt: number, smoke: number): AirPose | null {
  const k = dt / FIGHTER_HOME_MS;
  if (k > 1) return null;
  const c = { x: p.x + u.x * HEX_SIZE * 1.1, y: p.y + u.y * HEX_SIZE * 1.1 };
  const e = easeInOut(k);
  const q = 1 - e;
  const pos = { x: q * q * p.x + 2 * q * e * c.x + e * e * base.x, y: q * q * p.y + 2 * q * e * c.y + e * e * base.y };
  const d = { x: 2 * q * (c.x - p.x) + 2 * e * (base.x - c.x), y: 2 * q * (c.y - p.y) + 2 * e * (base.y - c.y) };
  return { ...pos, alt: 1 - 0.6 * e, ang: Math.atan2(d.y, d.x), roll: 0, alpha: Math.min(1, (1 - k) * 3), smoke: smoke * (1 - k) };
}
export const FIGHTER_HOME_MS = 1500;

/** A survivor breaking off: a banked half-turn toward `side`, then away the way it came, fading out; null once gone. */
function breakPose(p: Pt, u: Pt, speed: number, dt: number, side: number, smoke: number): AirPose | null {
  const R = speed * TURN_MS / Math.PI;
  const perp = { x: -u.y * side, y: u.x * side };
  if (dt <= TURN_MS) {
    const phi = Math.PI * easeInOut(dt / TURN_MS);
    const h = { x: u.x * Math.cos(phi) + perp.x * Math.sin(phi), y: u.y * Math.cos(phi) + perp.y * Math.sin(phi) };
    return { x: p.x + u.x * R * Math.sin(phi) + perp.x * R * (1 - Math.cos(phi)), y: p.y + u.y * R * Math.sin(phi) + perp.y * R * (1 - Math.cos(phi)), alt: 1, ang: Math.atan2(h.y, h.x), roll: side * 0.5 * Math.sin(phi), alpha: 1, smoke };
  }
  const after = dt - TURN_MS;
  const alpha = 1 - after / INTERCEPT_LEAVE_MS;
  if (alpha <= 0) return null;
  const back = speed * 1.3 * after;
  return { x: p.x + perp.x * 2 * R - u.x * back, y: p.y + perp.y * 2 * R - u.y * back, alt: 1, ang: Math.atan2(-u.y, -u.x), roll: 0, alpha, smoke: smoke * alpha };
}

/**
 * Both aircraft of an interception at `t` ms (null: not in the air or not on screen at that moment). Ground positions in
 * world px; the drawing lifts each by its altitude. Pure, so the sequence is tested without a canvas.
 */
export function interceptPoses(x: FxIntercept, t: number): { striker: AirPose | null; fighter: AirPose | null } {
  const u = unitDir(x.strikerFrom, x.meet);
  const ang = Math.atan2(u.y, u.x);
  const run = HEX_SIZE * INTERCEPT_RUN_HEX;
  const speed = run / INTERCEPT_APPROACH_MS;
  // Met, it is slowed and held short of its target while the fight goes on.
  const cruise = speed * 0.25;
  const side = turnSide(x);
  const perp = { x: -u.y, y: u.x };
  const strikerIn = (tt: number): Pt => {
    const dt = Math.min(tt, x.tOut) - x.tMeet;
    return { x: x.meet.x + u.x * cruise * dt, y: x.meet.y + u.y * cruise * dt };
  };
  let striker: AirPose | null = null;
  if (t >= x.t0) {
    if (t <= x.tMeet) {
      const k = (t - x.t0) / INTERCEPT_APPROACH_MS;
      striker = { x: x.meet.x - u.x * run * (1 - k), y: x.meet.y - u.y * run * (1 - k), alt: 1, ang, roll: 0, alpha: Math.min(1, k * 5), smoke: 0 };
    } else if (t <= x.tOut) {
      const p = strikerIn(t);
      striker = { ...p, alt: 1, ang, roll: 0, alpha: 1, smoke: x.strikerHit && t > x.tMeet + 300 ? 0.45 : 0 };
    } else {
      const p = strikerIn(x.tOut);
      striker = x.strikerDown ? fallPose(p, u, speed * 0.5, t - x.tOut, side) : breakPose(p, u, cruise, t - x.tOut, side, x.strikerHit ? 0.45 : 0);
    }
  }
  let fighter: AirPose | null = null;
  if (x.fighter) {
    // It flies out at the striker, wheels round and settles off its flank and a little behind, guns on it.
    const wing = -side;
    const flank = (tt: number): Pt => { const p = strikerIn(tt); return { x: p.x - u.x * HEX_SIZE * 1.05 + perp.x * wing * HEX_SIZE * 0.85, y: p.y - u.y * HEX_SIZE * 1.05 + perp.y * wing * HEX_SIZE * 0.85 }; };
    const aimAt = (f: Pt, tt: number) => { const p = strikerIn(tt); const a = Math.atan2(p.y - f.y, p.x - f.x); let d = a - ang; d = Math.atan2(Math.sin(d), Math.cos(d)); return ang + d * 0.5; };
    const tL = x.tMeet - FIGHTER_CLIMB_MS;
    if (t >= tL && t <= x.tMeet) {
      const k = (t - tL) / FIGHTER_CLIMB_MS;
      const e = 1 - (1 - k) * (1 - k);
      const T = flank(x.tMeet);
      const dir = unitDir(x.base, T);
      const climb = Math.atan2(dir.y, dir.x);
      // The wheel onto the striker's heading over the last part of the climb, always turning toward its own wing.
      let turn = aimAt(T, x.tMeet) - climb;
      turn = Math.atan2(Math.sin(turn), Math.cos(turn));
      if (Math.sign(turn) !== wing && Math.abs(turn) > 0.3) turn += wing * Math.PI * 2;
      const blend = easeInOut(clamp01((k - 0.45) / 0.55));
      // Bowed out toward its wing as it wheels, so the turn reads as a turn.
      const bow = Math.sin(Math.PI * k) * HEX_SIZE * 0.5;
      fighter = { x: x.base.x + (T.x - x.base.x) * e + perp.x * wing * bow, y: x.base.y + (T.y - x.base.y) * e + perp.y * wing * bow, alt: 0.3 + 0.7 * e, ang: climb + turn * blend, roll: wing * 0.6 * Math.sin(Math.PI * blend), alpha: Math.min(1, k * 6), smoke: 0 };
    } else if (t > x.tMeet && t <= x.tOut) {
      const f = flank(t);
      fighter = { ...f, alt: 1, ang: aimAt(f, t), roll: 0, alpha: 1, smoke: x.fighterHit && t > x.tMeet + 450 ? 0.4 : 0 };
    } else if (t > x.tOut) {
      const p = flank(x.tOut);
      fighter = x.fighterDown ? fallPose(p, u, speed * 0.7, t - x.tOut, wing) : homePose(p, u, x.base, t - x.tOut, x.fighterHit ? 0.4 : 0);
    }
  }
  return { striker, fighter };
}
/** How long the Fighter takes from its base to the striker's tail. */
export const FIGHTER_CLIMB_MS = 1100;

/** The bursts of the exchange (ms from the meeting): the Fighter's guns, or the Air Defence's, three times over. */
export const INTERCEPT_BURSTS = [0, 340, 680];
/** Where a shot-down aircraft hits the ground, when, and which of the two it is; none when neither is shot down there. */
export function interceptImpacts(x: FxIntercept): { which: 'striker' | 'fighter'; at: Pt; t: number }[] {
  const out: ReturnType<typeof interceptImpacts> = [];
  const end = x.tOut + INTERCEPT_FALL_MS - 1;
  const p = interceptPoses(x, end);
  if (x.strikerDown && p.striker) out.push({ which: 'striker', at: { x: p.striker.x, y: p.striker.y }, t: x.tOut + INTERCEPT_FALL_MS });
  if (x.fighterDown && p.fighter) out.push({ which: 'fighter', at: { x: p.fighter.x, y: p.fighter.y }, t: x.tOut + INTERCEPT_FALL_MS });
  return out;
}
