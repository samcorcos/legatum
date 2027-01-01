import { pixelToHex, tileIndex } from '../hex';
import type { PlayerView, UnitKind, UnitView } from '../types';
import { AIR_CRAFT, craftOfEra, interceptPoses, INTERCEPT_FALL_MS, INTERCEPT_LEAVE_MS, rnd, TURN_MS, type CombatPlan, type Craft, type FxIntercept, type FxShot, type Pt } from './combatFx';
import { aircraftPassProgress } from './combatFxDraw';
import { HEX_SIZE } from './grid';
import type { Camera } from './view';

// The solid aircraft of a fight on the 3D map: which fly, and where each is at a moment. They fly the painted sprites' ways on the sprites' own
// clock. The engine sends no aircraft into two fights in a turn, so each has one flight.

/** How high the missing stand of an aircraft is over the sea when it cruises, in world units: over every peak, and on screen over the name of the town it strikes. */
const CRUISE = 108;
/** How high over the foot of that stand its middle is. */
const HELD = 22;
/** Share of a strike at which it lets go. */
const RELEASE = 0.35;
const STRIKE_MS = 1000;
/** How long its nose takes to come round as it leaves a fight. */
const AWAY_MS = 350;
/** A strike's way over the ground, as long as the sprite's. It comes round onto its target and turns off again, each over this share of it. */
const RUN = HEX_SIZE * 5.5, SWING = 0.38, ASIDE = HEX_SIZE * 0.6, BANK = 0.55, DIVE = 16;
/** On the way out a banked biplane reaches 35 above its level line and a propeller reaches 7 below it. */
const APART = 46;
/** Bring simultaneous passes down together so the higher wing clears the ledger at play size.
 * The lower one clears a tower on a hill. Larger formations use the room above their target. */
const LOW_PASS = 84;
/** Interception heights keep the fighter below the striker even at full bank. */
const PATROL = 86, APPROACH = 74, STRIKER = 118;
/** Our own see at least so far around them, wherever somebody attacks them: a hex. */
const SURE = HEX_SIZE * 1.7;

export type AirRole = 'striker' | 'fighter';
/** An aircraft at one moment: over which point, how high its stand would be, its nose (0 south, as a piece faces), its bank and how much of it shows. The shared lift adds the room the camera allows above a raid. */
export interface AirSpot extends Pt { height: number; lift?: (cam: Camera, w: number, h: number) => number; heading: number; roll: number; alpha: number; clip: 'cruise' | 'strike' | 'fall'; share: number }
/** One aircraft and its flight. The first of its `anchors` is what it flies to, the other where it comes from. */
export interface Flyer { id: number; plane: number; craft: Craft; owner: number; of: FxShot | FxIntercept; role: AirRole; anchors: Pt[]; foe?: number; at(t: number): AirSpot | null }
type Flight = Pick<Flyer, 'of' | 'role' | 'anchors' | 'foe' | 'at'>;

const clamp = (k: number) => Math.max(0, Math.min(1, k));
const smooth = (k: number) => { const c = clamp(k); return c * c * (3 - 2 * c); };
/** The nose of a piece whose sprite points along `ang`. */
const nose = (ang: number) => ang - Math.PI / 2;
/** From one heading to another, the short way round. */
const turned = (a: number, b: number, k: number) => a + Math.atan2(Math.sin(b - a), Math.cos(b - a)) * k;
const strikeAt = (t: number, at: number): Pick<AirSpot, 'clip' | 'share'> => {
  const share = RELEASE + (t - at) / STRIKE_MS;
  return share > 0 && share < 1 ? { clip: 'strike', share } : { clip: 'cruise', share: 0 };
};

/** Plan the whole formation once. Keep the aircraft in order across the course
 * of the longest approach, including those aiming at neighbouring hexes. */
function formation(raid: FxShot[], meeting: Pt | undefined, canLower: boolean): Map<FxShot, Flight> {
  const distance = (s: FxShot) => Math.hypot(s.to.x - s.from.x, s.to.y - s.from.y);
  const first = raid.reduce((a, b) => distance(a) >= distance(b) ? a : b);
  const far = distance(first) || 1;
  const u = { x: (first.to.x - first.from.x) / far, y: (first.to.y - first.from.y) / far };
  const across = (p: Pt) => (p.y - first.to.y) * u.x - (p.x - first.to.x) * u.y;
  const large = raid.length >= 3 || raid.length > 1 && !!meeting;
  const columns: FxShot[][] = [];
  const targets = new Map<string, FxShot[]>();
  for (const s of raid) {
    const key = s.to.x + ',' + s.to.y;
    if (!targets.has(key)) targets.set(key, []);
    targets.get(key)!.push(s);
  }
  for (const shots of targets.values()) {
    // At most four abreast, or two beside an interception. Earlier flights lead, so a
    // staggered launch increases the gap between rows instead of closing it.
    shots.sort((a, b) => a.launch - b.launch);
    const width = Math.min(shots.length, meeting ? 2 : 4);
    for (let i = 0; i < width; i++) columns.push(shots.filter((_, j) => j % width === i));
  }
  columns.sort((a, b) => across(a[0].to) - across(b[0].to));
  const mid = (across(columns[0][0].to) + across(columns[columns.length - 1][0].to)) / 2;
  const shift = meeting && large ? Math.sign(mid - across(meeting)) * 0.5 : 0;
  const ends: Pt[] = [], lift = large ? raidLift(ends, !!meeting) : undefined;
  const out = new Map<FxShot, Flight>();
  columns.forEach((column, i) => column.forEach((s, j) => {
    const lane = i - (columns.length - 1) / 2;
    const spread = mid - across(s.to) + (lane + shift) * HEX_SIZE * 1.6;
    // A tighter row behind the leader keeps the last release over the city.
    const row = (column.length - 1) / 2 - j;
    const lead = column.length > 1 ? (meeting ? row * 42 + 10 : row * 60) : large && !lane ? 18 : 0;
    const rank = large ? 0 : raid.indexOf(s) + Number(!!meeting);
    const height = (large || canLower && raid.length > 1 ? LOW_PASS : CRUISE) + APART * rank;
    const side = Math.sign(lane) || (rnd(s.seed, 11) < 0.5 ? -1 : 1);
    const at = { x: s.to.x + u.x * lead - u.y * spread, y: s.to.y + u.y * lead + u.x * spread };
    out.set(s, pass(s, u, at, side, height, lift, ends));
  }));
  return out;
}

/** Bank in and pull out on the original clock. */
function pass(s: FxShot, u: Pt, at: Pt, side: number, height: number, lift: AirSpot['lift'], ends: Pt[]): Flight {
  const turns = (k: number) => [Math.max(0, 1 - k / SWING), Math.max(0, 1 - (1 - k) / SWING)] as const;
  const over = (k: number): Pt => {
    const [a, b] = turns(k), along = (lift ? HEX_SIZE * 3 : RUN) * (k - 0.5), off = side * (lift ? 8 : ASIDE) * (a ** 3 + b ** 3);
    return { x: at.x + u.x * along - u.y * off, y: at.y + u.y * along + u.x * off };
  };
  if (lift) ends.push(over(0), over(1));
  return { of: s, role: 'striker', anchors: [s.to, s.from], foe: s.struck, at: (t) => {
    const k = aircraftPassProgress(s, t);
    if (k == null) return null;
    const p = over(k), q = over(k + 1e-3), [a, b] = turns(k);
    return { ...p, lift, height: height + (lift ? 6 : DIVE) * (a * a + b * b), heading: nose(Math.atan2(q.y - p.y, q.x - p.x)), roll: side * BANK * (a + b), alpha: Math.min(1, k * 6, (1 - k) * 6), ...strikeAt(t, s.launch) };
  } };
}

/** One of the two in an interception. */
function met(x: FxIntercept, role: AirRole): Flight {
  const fighter = role === 'fighter', down = fighter ? x.fighterDown : x.strikerDown;
  return { of: x, role, anchors: [x.meet, fighter ? x.base : x.strikerFrom], foe: fighter ? x.strikerOwner : x.fighterOwner,
    at: (t) => {
      const p = interceptPoses(x, t)[role];
      if (!p) return null;
      const falls = down && t > x.tOut, aimed = t > x.tOut && interceptPoses(x, x.tOut)[role];
      // Keep the fighter below the striker through its turn, but above roofs as it leaves and returns.
      // A loss follows the original falling curve all the way to the ground.
      const height = fighter ? (falls ? PATROL * p.alt : APPROACH + (PATROL - APPROACH) * p.alt) : STRIKER * p.alt;
      return { x: p.x, y: p.y, height, heading: nose(aimed ? turned(aimed.ang, p.ang, smooth((t - x.tOut) / AWAY_MS)) : p.ang), alpha: p.alpha,
        // Its pack has the whole tumble of a fall.
        roll: falls ? 0 : p.roll, ...falls ? { clip: 'fall', share: (t - x.tOut) / INTERCEPT_FALL_MS } : fighter || x.dogfight ? strikeAt(t, x.tMeet) : { clip: 'cruise', share: 0 } } as AirSpot;
    } };
}

const known = new WeakMap<CombatPlan, Flyer[]>();
/** Everyone in the air in a fight, each once. */
export function flyersOf(plan: CombatPlan): Flyer[] {
  const all = known.get(plan);
  if (all) return all;
  const out: Flyer[] = [];
  // One this seat cannot name is a stranger. The numbers are far above those of the units.
  const add = (plane: number, craft: Craft, owner: number, flight: Flight) =>
    out.push({ ...flight, id: plane >= 0 ? 0x80000000 + plane : 0xc0000000 + flight.of.seed * 2 + Number(flight.role === 'fighter'), plane, craft, owner });
  const strikes = plan.shots.filter((s) => s.kind === 'bombs' && s.flight > 0);
  const near = (a: Pt, b: Pt) => Math.hypot(a.x - b.x, a.y - b.y) < HEX_SIZE * 3.5;
  const canLower = !plan.intercepts.length && !strikes.some(s => s.atCity);
  const flights = new Map<FxShot, Flight>();
  for (const s of strikes) {
    if (flights.has(s)) continue;
    // A can overlap B and B overlap C even when A and C never meet.
    const group = new Set([s]);
    for (const a of group) for (const b of strikes) {
      if (Math.abs(a.launch - b.launch) < (a.flight + b.flight) * 1.3 && near(a.to, b.to)) group.add(b);
    }
    const raid = [...group];
    const meeting = plan.intercepts.find(x => raid.some(o => o.launch - o.flight * 1.3 < x.tOut + TURN_MS + INTERCEPT_LEAVE_MS
      && o.launch + o.flight * 1.3 > x.t0 && near(x.meet, o.to)));
    for (const [shot, flight] of formation(raid, meeting?.meet, canLower)) flights.set(shot, flight);
  }
  for (const s of strikes) add(s.shooter ?? -1, s.craft ?? 'Bomber', s.owner ?? -1, flights.get(s)!);
  for (const x of plan.intercepts) {
    add(x.strikerId, x.striker, x.strikerOwner ?? -1, met(x, 'striker'));
    if (x.fighter) add(x.fighterId, x.fighter, x.fighterOwner ?? -1, met(x, 'fighter'));
  }
  known.set(plan, out);
  return out;
}
const flyerOf = (plan: CombatPlan, of: FxShot | FxIntercept, role: AirRole) => flyersOf(plan).find((f) => f.of === of && f.role === role);
/** Whether this aircraft is out in the fight on screen. */
export const isOut = (plan: CombatPlan, plane: number, t: number) => flyersOf(plan).some((f) => f.plane === plane && f.at(t) !== null);

const tileAt = (view: PlayerView, p: Pt) => {
  const i = tileIndex(pixelToHex(p.x, p.y, HEX_SIZE), view.width, view.height);
  return view.tiles[i]?.visible ? i : -1;
};
const inSight = new WeakMap<PlayerView, number>();
/** Any tile this seat sees. */
const someTile = (view: PlayerView) => {
  let i = inSight.get(view);
  if (i === undefined) inSight.set(view, i = view.tiles.findIndex((t) => t?.visible));
  return i;
};
/** The tile a flyer is drawn on, -1 for nowhere, and how much of him this seat sees: all of its own team's, and a rival over land in sight. Whom he
 *  attacks sees him come too, though the view after the turn has lost that land with him who stood there. The board takes no tile out of sight, so
 *  one in sight stands in for that. */
export function sighted(view: PlayerView, f: Flyer, spot: AirSpot): { home: number; share: number } {
  const teams = new Map(view.players.map((p) => [p.id, p.team])), ours = (id: number | undefined) => id !== undefined && (id === view.me || teams.has(id) && teams.get(id) === view.team);
  const attacked = ours(f.foe), mine = ours(f.owner);
  const near = [spot, ...f.anchors].map((p) => tileAt(view, p)).find((i) => i >= 0), home = near ?? (mine || attacked ? someTile(view) : -1);
  if (home < 0) return { home, share: 0 };
  if (mine) return { home, share: 1 };
  const x = -Math.sin(spot.heading), y = Math.cos(spot.heading), [at] = f.anchors;
  const seen = [-0.5, -0.25, 0, 0.25, 0.5].map((k) => ({ x: spot.x + x * k * HEX_SIZE, y: spot.y + y * k * HEX_SIZE }))
    .filter((p) => attacked && Math.hypot(p.x - at.x, p.y - at.y) < SURE || tileAt(view, p) >= 0).length;
  return { home, share: seen / 5 };
}

/** How it is drawn this frame: a solid one, or the sprite because its pack is not here, and how much of it shows for what this seat sees. */
export interface AirLook { solid: boolean; share: number }
/** What this seat sees at `t` of the aircraft in one encounter, solid or a sprite: what it left behind counts by where it was then. */
export function seenIn(plan: CombatPlan, view: PlayerView, looks: ReadonlyMap<number, AirLook> | undefined, of: FxShot | FxIntercept, role: AirRole, t: number): AirLook & { spot: AirSpot | null } {
  const f = flyerOf(plan, of, role), spot = f ? f.at(t) : null;
  return { solid: !!f && !!looks?.get(f.id)?.solid, share: f && spot ? sighted(view, f, spot).share : 0, spot };
}
/** Whether this seat sees an aircraft of an encounter at `t`. */
export const planeSeen = (plan: CombatPlan, view: PlayerView, of: FxShot | FxIntercept, role: AirRole, t: number): boolean => seenIn(plan, view, undefined, of, role, t).share > 0;
/** Whether this seat sees who lets a shot go, on either map. */
export const launchSeen = (plan: CombatPlan, view: PlayerView, s: FxShot): boolean => s.kind === 'bombs' ? planeSeen(plan, view, s, 'striker', s.launch) : !s.unseen;
/** Raise a formation together. Use the target throughout the pass so that banking
 * never changes the cruise height. Both the model and the bombs use this height. */
function raidLift(ends: Pt[], intercepted: boolean) {
  let last: { x: number; y: number; zoom: number; lean: number; turn: number; w: number; h: number; lift: number } | undefined;
  return (cam: Camera, w: number, h: number) => {
    if (!cam.table) return 0;
    const { x, y, zoom } = cam, { board, lean, turn } = cam.table;
    if (last && last.x === x && last.y === y && last.zoom === zoom && last.lean === lean && last.turn === turn && last.w === w && last.h === h) return last.lift;
    const high = STRIKER + 40;
    // Fit the highest wing, including its bank and pull-up, below the top bar.
    const row = (height: number) => Math.min(...ends.map(p => board.at(cam, w, h, p.x, p.y, height + HELD + 6).y));
    const bottom = row(LOW_PASS), top = row(high);
    const margin = 52 + 20 * zoom;
    // Clear the intercepted aircraft while there is room above the target.
    const cleared = intercepted ? clamp((2.4 - zoom) / (2.4 - 1.25)) : 0;
    const share = Math.max(cleared, clamp((bottom - margin) / Math.max(1, bottom - top)));
    const lift = (high - LOW_PASS) * share;
    last = { x, y, zoom, lean, turn, w, h, lift };
    return lift;
  };
}

export const flightHeight = (cam: Camera, w: number, h: number, spot: AirSpot) => spot.height + (spot.lift?.(cam, w, h) ?? 0);

/** Where the middle of an aircraft is on the screen. Its height is over the sea, whatever land it crosses. */
export const middleOf = (cam: Camera, w: number, h: number, spot: AirSpot): Pt => cam.table!.board.at(cam, w, h, spot.x, spot.y, flightHeight(cam, w, h, spot) + HELD);

export const asPiece = (f: Flyer): UnitView => ({ id: f.id, owner: f.owner, kind: f.craft as UnitKind, pos: pixelToHex(f.anchors[0].x, f.anchors[0].y, HEX_SIZE), hp: 100, military: true }) as UnitView;

/** The packs of the aircraft that this seat will probably see fly: its own, a rival's it knows of, and those of a rival's age. */
export function airPacks(view: PlayerView): string[] {
  const kinds = new Set<string | null | undefined>([...view.aircraft ?? [], ...view.air_contacts ?? [], ...view.air_sightings ?? []].map((a) => a.kind));
  for (const p of view.players) if (p.id !== view.me) for (const kind of craftOfEra(p.era ?? 1)) kinds.add(kind);
  return AIR_CRAFT.filter((k) => kinds.has(k)).map((k) => `unit-${k.replace(/(?<=.)[A-Z]/g, '-$&').toLowerCase()}`);
}
