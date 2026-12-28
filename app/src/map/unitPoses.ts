import { unitClass } from '../data';
import { pixelToHex, tileIndex } from '../hex';
import type { Hex, PlayerView, UnitKind, UnitView } from '../types';
import { shownPlane } from './aircraftHud';
import { deathPos, DEATH_MS, glideEase, stepPos, world, type CombatPlan, type FxStep, type Pt, type ShotKind } from './combatFx';
import { CITY_UNIT_DROP, HEX_SIZE, stackOffset, stackSpacing } from './grid';
import type { RenderInput } from './render';
import { ELEPHANT_ASIDE, elephantWithGear, unitPiece, type UnitPiece } from './unitModel';

// Solid pieces for the painted tokens' own clock and places. Every unit in sight gets one row on every frame, whatever
// else is going on and however far away the view is.

/** A unit on its way: the hexes it walks, and the eased share behind the base and the linear share for the feet. */
export interface Walk { path: readonly Hex[]; share: number; elapsed: number }

/** crates/render/src/board.rs, `Pose::read`. */
const enum Clip { Rest, Walk, Strike, Hit, Fall }
/** Share of a strike at which it lands. */
const CONTACT = 0.35;
const STRIKE_MS = 1000;
const HIT_MS = 620;
/** A fallen body lies still from here on, and fades. */
const LIES = 0.66;
/** Vehicles, and guns with their powder beside them. A blow hardly moves one, and one that is lost burns and goes down slowly. */
export const MACHINES: ReadonlySet<string> = new Set(['FieldCannon', 'Howitzer', 'Artillery', 'RocketArtillery', 'EarlyTank', 'Tank', 'MainBattleTank', 'MechanisedInfantry', 'CombatDrone', 'HunterKiller', 'AutonomousArmour']);
const MACHINE_LIES = 0.35;
/** How far a blow shoves what it strikes, in world units, and how long until it stands in its place again. */
const SHOVE: Record<ShotKind, number> = { arrows: 2, bolts: 3, shot: 3, stone: 6, ball: 6, shell: 7, rocket: 8, drone: 5, bombs: 5 };
const SHOVE_MS = 560, SHOVE_MOST = 9;
/** The share of a shove that a machine gives, and that there is room for before a town's houses or beside a partner. */
const HEAVY = 0.3, TIGHT = 0.35;
/** How long before the blow a walk gives way to the strike. */
const CHARGE_MS = 120;
/** A body turns to its mark, and later back to rest. Both run on the frame clock. */
const TURN_MS = 220;
const RETURN_MS = 420;
const CORNER_MS = 80;
const SLIP_MS = 90;

interface Beat { clip: Clip.Strike | Clip.Hit; from: number; at: number; to: number; heading: number; shove: number }
interface Member { unit: UnitView; death?: number }
interface Memory { at: Pt; state: string; slip: Pt; gear?: Pt; facing: number; turn: number; rolled: number; road?: readonly unknown[]; done: number }

const clamp = (k: number) => Math.max(0, Math.min(1, k));
const smooth = (k: number) => { const c = clamp(k); return c * c * (3 - 2 * c); };
const heading = (from: Pt, to: Pt) => Math.atan2(from.x - to.x, to.y - from.y);
const span = (from: Pt, to: Pt) => Math.hypot(to.x - from.x, to.y - from.y);

/** Where a unit's siege gear stands from the middle of the hex, in world units: beside it, toward the player, and inside the hex. */
function gearSpot(kind: UnitKind, stacked: boolean, town: boolean): Pt {
  const wide = unitClass(kind) === 'Mounted';
  if (stacked) return town ? { x: wide ? -3 : 1, y: wide ? 23.5 : 25 } : { x: wide ? 5 : 14, y: wide ? 21 : 17 };
  return town ? { x: wide ? 22 : 19, y: wide ? 11 : 12 } : { x: wide ? 23 : 20, y: wide ? 6 : 5 };
}

/** The same for a War Elephant, from its own place: `stack` is its number in a shared hex. */
function elephantGearSpot(stack: number | undefined, town: boolean): Pt {
  if (stack === undefined) return town ? { x: 28.5, y: 4.2 } : { x: 29, y: 17.2 };
  if (stack === 0) return town ? { x: -14.5, y: -25 } : { x: -12, y: 25.5 };
  return town ? { x: 5, y: -28.5 } : { x: 24, y: 17 };
}
/** Between the middle of an elephant and of its gear, it can turn on the spot. */
const ELEPHANT_TURNS = 31.5;
/**
 * The board stands a garrison `out` before its town, on the side of whoever looks (`stand`), but not its gear. If the elephant has its hex to itself,
 * the gear goes back along its side of the town as the table turns, and any gear makes the room its elephant needs.
 */
function makeRoom(gear: Pt, elephant: Pt, out: Pt, alone: boolean): Pt {
  const back = alone ? Math.min(1, (out.x * out.x + Math.min(0, out.y) ** 2) / 300) * 29 : 0;
  const x = gear.x - elephant.x, y = gear.y - back - elephant.y, far = Math.hypot(x, y) || 1, k = Math.max(1, ELEPHANT_TURNS / far);
  return { x: elephant.x + x * k, y: elephant.y + y * k };
}
/** Half the length of a War Elephant and half its width, each with its gear's half. */
const ELEPHANT_LONG = 29.5, ELEPHANT_WIDE = 17;
/** How far an elephant may lunge along `way`, one unit long, from `still` before it runs into its gear. `stood` is where the board stands a piece. */
function lungeRoom(still: Pt, way: Pt, gear: Pt, aside: Pt, stood: (at: Pt) => Pt): number {
  const reach = HEX_SIZE * Math.sqrt(3) / 2;
  // It stops a step short, so that its trunk and the turn of its body have room too.
  for (let far = 2; far <= reach; far += 2) {
    const at = stood({ x: still.x + way.x * far, y: still.y + way.y * far }), x = gear.x - at.x, y = gear.y - at.y;
    if (Math.abs(x * way.y - y * way.x) < ELEPHANT_WIDE && Math.abs(x * way.x + y * way.y) < ELEPHANT_LONG) return Math.max(0, far - 4);
  }
  // No deeper into the enemy than from the usual place.
  return reach - Math.max(0, aside.x * way.x + aside.y * way.y);
}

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
    add(id, { clip: Clip.Strike, from: Math.max(0, at - STRIKE_MS * CONTACT), at, to: at + STRIKE_MS * (1 - CONTACT), heading: heading(from, to), shove: 0 });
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
  for (const list of beats.values()) list.sort((a, b) => a.at - b.at);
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
/** How much of a shove there is room for where the blow lands, whatever the unit does afterwards. */
function roomFor(b: Beat, u: UnitView, everyone: readonly Member[], view: PlayerView, plan: CombatPlan): number {
  const here = hexOf(u, plan, b.at), same = (h: Hex) => h.q === here.q && h.r === here.r;
  // An enemy in the hex is the one that struck.
  return view.cities.some(c => same(c.pos)) || everyone.some(m => m.unit.id !== u.id && m.unit.owner === u.owner && !(m.death! <= b.at) && same(hexOf(m.unit, plan, b.at))) ? TIGHT : 1;
}
/** How far a piece stands from its place at `t` for the blows it took: driven back at once, and slowly up again. */
function shoved(beats: readonly Beat[], t: number, death: number | undefined, room: (b: Beat) => number): Pt {
  // The whole of it, which has a limit, and what there is room for.
  const whole = { x: 0, y: 0 }, given = { x: 0, y: 0 };
  for (const b of beats) {
    const dt = t - b.at;
    // The blow that fells it has the fall itself.
    if (!b.shove || dt <= 0 || dt >= SHOVE_MS || death !== undefined && b.at >= death) continue;
    const k = b.shove * (dt < 60 ? 1 - (1 - dt / 60) ** 2 : 1 - smooth((dt - 60) / (SHOVE_MS - 60))), x = Math.sin(b.heading) * k, y = -Math.cos(b.heading) * k, give = room(b);
    whole.x += x; whole.y += y;
    given.x += x * give; given.y += y * give;
  }
  const k = Math.min(1, SHOVE_MOST / (Math.hypot(whole.x, whole.y) || 1));
  return { x: given.x * k, y: given.y * k };
}

/** When a beat takes over. One that would begin during a walk lets the walk go on, a strike's until just before the blow. */
function starts(b: Beat, steps: readonly FxStep[] | undefined): number {
  const road = steps?.find(s => s.t0 < b.from && s.t1 > b.from);
  return road ? Math.min(road.t1, b.clip === Clip.Strike ? Math.max(b.from, b.at - CHARGE_MS) : b.at) : b.from;
}

/** A step onto a hex where someone is still falling: it stops at the edge until the body lies, and ends as it fades. */
interface Wait { until: number; end: number }
const waitLists = new WeakMap<CombatPlan, Map<FxStep, Wait>>();
const edgeOf = (s: FxStep) => 1 - 0.5 / (s.path.length - 1);
const eased = (s: FxStep, t: number) => glideEase((t - s.t0) / (s.t1 - s.t0), s.path.length - 1);
function waitsOf(plan: CombatPlan): Map<FxStep, Wait> {
  const known = waitLists.get(plan);
  if (known) return known;
  const waits = new Map<FxStep, Wait>();
  const bodies = plan.deaths.map(d => ({ id: d.unit.id, at: deathPos(plan, d), until: d.t + DEATH_MS * LIES, end: d.t + DEATH_MS }));
  for (const [id, steps] of plan.moves) steps.forEach((s, i) => {
    const body = bodies.filter(b => b.id !== id && Math.hypot(b.at.x - s.to.x, b.at.y - s.to.y) < HEX_SIZE / 2 && b.end - DEATH_MS <= s.t1)
      .sort((a, b) => b.end - a.end)[0];
    // Someone who marches on in the next round has no time to wait.
    if (body && eased(s, body.until) > edgeOf(s) && !(steps[i + 1]?.t0 < body.end)) waits.set(s, body);
  });
  waitLists.set(plan, waits);
  return waits;
}
/** The share of a step behind its unit. */
function shareOf(s: FxStep, wait: Wait | undefined, t: number): number {
  if (!wait) return eased(s, t);
  const edge = edgeOf(s);
  return t < wait.until ? Math.min(eased(s, t), edge) : edge + (1 - edge) * smooth((t - wait.until) / (wait.end - wait.until));
}

/** Everyone this view, or the fight on screen, may show, and the selected aircraft over its city. */
function members(view: PlayerView, plan: CombatPlan | undefined, plane: UnitView | null): Member[] {
  const out: Member[] = [];
  const add = (unit: UnitView, death?: number) => {
    if (footing(view, unit.pos) >= 0) out.push({ unit, death });
  };
  for (const u of view.units) add(u);
  if (plane) add(plane);
  const living = new Set(view.units.map(u => u.id));
  // Only a fight built from this seat's own events of this turn can add someone the view no longer lists.
  if (plan?.seat === view.me && plan.turn === view.turn) for (const d of plan.deaths) if (!living.has(d.unit.id)) add(d.unit, d.t);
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

/** Which tiles hold more than one token, in the painter's order. The selected aircraft takes a place too. */
function stacks(input: RenderInput): Map<string, { id: number; military: boolean }[]> {
  const byTile = new Map<string, { id: number; military: boolean }[]>();
  const add = (h: Hex, u: { id: number; military: boolean }) => {
    const k = `${h.q},${h.r}`, group = byTile.get(k);
    if (group) group.push(u);
    else byTile.set(k, [u]);
  };
  for (const u of input.view.units) add(u.pos, u);
  const plane = shownPlane(input);
  if (plane) add(plane.pos, plane);
  for (const group of byTile.values()) if (group.length > 1) group.sort((a, b) => Number(b.military) - Number(a.military) || a.id - b.id);
  return byTile;
}

export const POSE_WIDTH = 13;
export interface Poses {
  rows: Float32Array;
  /** Where each body stands, in map pixels. Its marks go there too. */
  places: Map<number, Pt>;
  /** Someone is still turning or easing into place, so another frame is due. */
  settling: boolean;
}

/** One map's units, with what each body was doing on the last frame. */
export function unitPoser() {
  let shown: { view: PlayerView; plan?: CombatPlan; plane?: number; members: Member[]; elephants: Set<number> } | undefined;
  let memory = new Map<number, Memory>();
  let rooms = new Map<Beat, number>();
  let last = 0;
  return {
    /** The units to name, when they differ from the last call's. */
    cast(input: RenderInput): UnitPiece[] | undefined {
      const { view } = input, plan = input.fx?.plan, plane = shownPlane(input);
      if (shown?.view === view && shown.plan === plan && shown.plane === plane?.id) return;
      if (shown?.view.me !== view.me) memory.clear();
      const all = members(view, plan, plane);
      shown = { view, plan, plane: plane?.id, members: all, elephants: new Set(all.filter(m => elephantWithGear(view, m.unit)).map(m => m.unit.id)) };
      rooms = new Map();
      return shown.members.map(m => unitPiece(view, m.unit));
    },
    pose(input: RenderInput, now: number): Poses {
      const { view, fx, cam } = input;
      const rows: number[] = [], places = new Map<number, Pt>();
      const hexPx = cam.zoom * HEX_SIZE;
      const next = new Map<number, Memory>();
      const dt = Math.max(0, now - last);
      last = now;
      let settling = false;
      if (!shown || !(cam.zoom > 0)) {
        memory = next;
        return { rows: new Float32Array(), places, settling };
      }
      const tiles = stacks(input);
      const towns = new Set(view.cities.map(c => `${c.pos.q},${c.pos.r}`));
      const stood = (at: Pt) => cam.table ? cam.table.board.stand(cam, input.width, input.height, at) : at;
      const beats = fx && beatsOf(fx.plan), waits = fx && waitsOf(fx.plan);
      shown.members.forEach(({ unit: u, death }, index) => {
        const ghost = death === undefined ? undefined : input.ghosts?.find(g => g.unit.id === u.id);
        if (death !== undefined && !ghost) return;
        const t = fx?.t ?? 0, fallen = death !== undefined && t >= death;
        const key = `${u.pos.q},${u.pos.r}`;
        const steps = fx?.plan.moves.get(u.id), walk = input.walks?.get(u.id);
        const step = fallen ? undefined : steps?.find(s => t >= s.t0 && t <= (waits?.get(s)?.end ?? s.t1));
        const wait = step && waits?.get(step);
        const road = step ? step.path : walk && walk.share > 0 && walk.share < 1 ? walk.path : undefined;
        const leg = step ? legOf(step.path, shareOf(step, wait, t))
          : road && legOf(walk!.path.map(world), walk!.share);

        // The painted token's own place.
        const held = wait && leg && { x: leg.a.x + (leg.b.x - leg.a.x) * leg.share, y: leg.a.y + (leg.b.y - leg.a.y) * leg.share };
        const moved = ghost ?? held ?? input.unitPos.get(u.id);
        const at = moved ? { x: moved.x, y: moved.y } : world(u.pos);
        const middle = { ...at };
        const group = tiles.get(key);
        const stacked = !moved && !!group && group.length > 1;
        if (stacked) {
          const o = stackOffset(group.findIndex(m => m.id === u.id), hexPx, stackSpacing(hexPx));
          at.x += o.x / cam.zoom;
          at.y += o.y / cam.zoom;
        }
        if (towns.has(key)) at.y += HEX_SIZE * CITY_UNIT_DROP;
        const elephant = shown!.elephants.has(u.id), aside = elephant && !stacked ? ELEPHANT_ASIDE : { x: 0, y: 0 };
        at.x += aside.x; at.y += aside.y;
        const still = { ...at };
        const shift = ghost ? undefined : input.unitShift?.get(u.id);
        if (shift) { at.x += shift.x; at.y += shift.y; }

        const was = memory.get(u.id);
        const m: Memory = was ? { ...was, slip: { ...was.slip } } : { at: still, state: '', slip: { x: 0, y: 0 }, facing: 0, turn: 0, rolled: 0, done: 0 };
        // Between a stack's two places, the open hex and a town gate the painted token jumps a little. A body steps across.
        const state = `${!!moved}${stacked}${towns.has(key)}${elephant}`;
        if (was && was.state !== state) {
          const gap = { x: was.at.x - still.x, y: was.at.y - still.y };
          m.slip = input.reducedMotion || Math.hypot(gap.x, gap.y) > HEX_SIZE * 0.95 ? { x: 0, y: 0 } : gap;
        }
        const keep = Math.exp(-dt / SLIP_MS);
        m.slip = Math.hypot(m.slip.x, m.slip.y) * keep < 0.05 ? { x: 0, y: 0 } : { x: m.slip.x * keep, y: m.slip.y * keep };
        m.state = state;
        m.at = { x: still.x + m.slip.x, y: still.y + m.slip.y };
        // Its gear keeps its place on the ground through a lunge, and slides across when the unit changes places.
        const spot = gearSpot(u.kind as UnitKind, stacked, towns.has(key));
        const rest = elephant ? elephantGearSpot(stacked ? group.findIndex(o => o.id === u.id) : undefined, towns.has(key)) : { x: middle.x + spot.x - still.x, y: middle.y + spot.y - still.y };
        const lag = !m.gear || input.reducedMotion || Math.hypot(m.gear.x - rest.x, m.gear.y - rest.y) * keep < 0.05 ? 0 : keep;
        m.gear = { x: rest.x + ((m.gear?.x ?? 0) - rest.x) * lag, y: rest.y + ((m.gear?.y ?? 0) - rest.y) * lag };

        let gear = { x: m.at.x + m.gear.x, y: m.at.y + m.gear.y };
        if (elephant) {
          const own = stood(m.at), out = { x: own.x - m.at.x, y: own.y - m.at.y };
          if (out.x || out.y) gear = makeRoom(gear, own, out, !stacked);
          const far = shift ? Math.hypot(shift.x, shift.y) : 0;
          if (shift && far > 0) {
            const k = Math.min(1, lungeRoom(still, { x: shift.x / far, y: shift.y / far }, gear, aside, stood) / far);
            at.x = still.x + shift.x * k; at.y = still.y + shift.y * k;
          }
        }

        // A blow on its way interrupts nothing until it lands.
        const running = [...beats?.get(u.id) ?? []].reverse().filter(b => t >= starts(b, steps) && (t < b.to || fallen));
        const beat = running.find(b => b.clip === Clip.Strike || t >= b.at) ?? running[0];
        const fighting = beat && !(wait && t >= wait.until);
        let clip = Clip.Rest, progress = 0, total = 0, fade = 0;
        if (leg && !fighting) {
          clip = Clip.Walk;
          // The stone eases in and out. The figure completes one step per hex, even
          // on a short combat move. A wait splits the last hex in two, so land
          // a foot at the edge before holding the pose there.
          const legs = road!.length - 1;
          total = wait ? legs + 1 : legs;
          progress = wait ? leg.across + Math.max(0, leg.across - (legs - 1))
            : legs * (step ? clamp((t - step.t0) / (step.t1 - step.t0)) : walk!.elapsed);
          m.rolled += m.road === road ? Math.max(0, leg.done - m.done) : leg.done;
          m.done = leg.done;
        }
        m.road = road;
        if (fighting && beat.clip === Clip.Strike) {
          clip = Clip.Strike;
          progress = t < beat.at ? CONTACT * (t - beat.from) / Math.max(1, beat.at - beat.from) : CONTACT + (1 - CONTACT) * (t - beat.at) / (beat.to - beat.at);
        } else if (fighting) {
          // He faces the blow before it lands.
          clip = Clip.Hit;
          progress = Math.max(0, (t - beat.at) / (beat.to - beat.at));
        }
        if (fallen) {
          const k = (t - death) / DEATH_MS;
          clip = Clip.Fall;
          progress = k;
          const lies = MACHINES.has(u.kind) ? MACHINE_LIES : LIES;
          fade = smooth((k - lies) / (1 - lies));
        }

        const facing = fighting ? beat.heading : leg ? heading(leg.a, leg.b) : undefined;
        if (facing !== undefined) {
          const off = Math.atan2(Math.sin(facing - m.facing), Math.cos(facing - m.facing));
          const near = m.turn === 0 || input.reducedMotion || Math.abs(off) < 0.01;
          m.facing = near ? facing : m.facing + off * (1 - Math.exp(-dt / CORNER_MS));
        }
        if (input.reducedMotion) m.turn = facing === undefined ? 0 : 1;
        else if (facing !== undefined) m.turn = clamp(m.turn + dt / TURN_MS);
        else if (!fallen) m.turn = clamp(m.turn - dt / RETURN_MS);
        settling ||= facing === undefined && !fallen && m.turn > 0 || m.slip.x !== 0 || m.slip.y !== 0 || lag > 0;
        next.set(u.id, m);

        const back = shoved(beats?.get(u.id) ?? [], t, death, b => {
          let room = rooms.get(b);
          if (room === undefined) rooms.set(b, room = (MACHINES.has(u.kind) ? HEAVY : 1) * roomFor(b, u, shown!.members, view, fx!.plan));
          return room;
        });
        const place = { x: at.x + m.slip.x + back.x, y: at.y + m.slip.y + back.y };
        // The tile it stands on, by its own road rather than by a lunge or a place in a stack.
        const home = footing(view, leg ? pixelToHex(leg.share < 0.5 ? leg.a.x : leg.b.x, leg.share < 0.5 ? leg.a.y : leg.b.y, HEX_SIZE)
          : moved ? pixelToHex(still.x, still.y, HEX_SIZE) : u.pos);
        rows.push(index, home >= 0 ? home : footing(view, u.pos), place.x, place.y, m.facing, smooth(m.turn),
          clip, clip === Clip.Walk ? progress : clamp(progress), total, m.rolled, fade, gear.x, gear.y);
        places.set(u.id, place);
      });
      memory = next;
      return { rows: new Float32Array(rows), places, settling };
    },
  };
}
