import { readFileSync } from 'node:fs';
import sizes from '../../../crates/render/unitScale.json';
import { describe, expect, it } from 'vitest';
import { DIRECTIONS, hexAt, tileIndex } from '../hex';
import type { Event, Hex, PlayerView } from '../types';
import { airPacks, flightHeight, flyersOf, middleOf, seenIn, type AirSpot } from './airFlights';
import { AIR_CRAFT, buildCombatPlan, INTERCEPT_FALL_MS, interceptImpacts, world, type CombatPlan } from './combatFx';
import { aircraftPassProgress } from './combatFxDraw';
import { HEX_SIZE } from './grid';
import type { RenderInput } from './render';
import { Board, type Camera } from './view';
import { tableStandIn } from './tableStandIn';
import { POSE_WIDTH } from './poseWidth';
import { unitPoser } from './unitPoses';

// Seat 0's Jet Bomber (40) and Fighter (41) are based at (3,3), seat 2's Fighter (77) at (9,3).
const W = 40, H = 30, AIR = 0x80000000;
const view = (over: { dark?: (h: Hex) => boolean; aircraft?: object[]; seat?: number } = {}) => ({
  me: over.seat ?? 0, team: over.seat ? 1 : 0, turn: 9, width: W, height: H,
  players: [{ id: 0, team: 0, era: 7 }, { id: 2, team: 1, era: 7 }], diplomacy: { met: [0, 2], relations: [], proposals: [] }, barbarian_camps: [], units: [],
  tiles: Array.from({ length: W * H }, (_, i) => ({ explored: true, visible: !over.dark?.(hexAt(i, W)), terrain: 'Grassland' })),
  cities: [{ id: 1, owner: 0, pos: { q: 3, r: 3 }, hp: 200, max_hp: 200, name: 'Bern' }, { id: 2, owner: 2, pos: { q: 9, r: 3 }, hp: 200, max_hp: 200, name: 'Khanbaliq' }],
  aircraft: over.aircraft ?? [{ id: 40, owner: 0, kind: 'JetBomber', city: 1, hp: 100 }, { id: 41, owner: 0, kind: 'Fighter', city: 1, hp: 100 }],
}) as unknown as PlayerView;
const battle = { type: 'Battle', attacker: 40, attacker_owner: 0, defender: { kind: 'Unit', unit: 77, owner: 2, unit_kind: 'Fighter' }, at: { q: 9, r: 3 }, attacker_at: { q: 3, r: 3 },
  damage_to_attacker: 100, damage_to_defender: 20, attacker_hp_after: 0, defender_hp_after: 80, air_strike: true, meeting: false,
  attacker_strength: { total: 70, parts: [] }, defender_strength: { total: 40, parts: [] } };
const intercept = (over = {}) => ({ ...battle, ranged: false, ...over }) as unknown as Event;
const strike = (over = {}) => ({ ...battle, ranged: true, defender: { kind: 'Unit', unit: 88, owner: 2, unit_kind: 'Musketman' }, at: { q: 7, r: 3 }, attacker_hp_after: 100, damage_to_attacker: 0, ...over }) as unknown as Event;
const rivals = { attacker: 77, attacker_owner: 2, attacker_at: { q: 9, r: 3 }, at: { q: 4, r: 3 }, defender: { kind: 'Unit', unit: 5, owner: 0, unit_kind: 'Musketman' } };

/** One map, asked what it shows of a fight at a time. `packs` says whether the aircraft's packs are in. */
function table(plan: CombatPlan, v: PlayerView, more: object = {}) {
  const poser = unitPoser();
  let ids: number[] = [], kinds = new Map<number, string>();
  return (t: number, packs = true) => {
    const input = { view: v, cam: { zoom: 1 }, fx: { plan, t }, unitPos: new Map(), unitShift: new Map(), ghosts: [], ...more } as unknown as RenderInput;
    const cast = poser.cast(input);
    if (cast) { ids = cast.map((c) => c.id); kinds = new Map(cast.map((c) => [c.id, c.kind])); }
    const poses = poser.pose(input, t), rows = new Map<number, number[]>();
    for (let i = 0; i < poses.rows.length; i += POSE_WIDTH) rows.set(ids[poses.rows[i]], [...poses.rows.slice(i, i + POSE_WIDTH)]);
    return { rows, looks: poser.looks(poses, new Set(packs ? rows.keys() : [])), places: poses.places, kinds };
  };
}
const [HOME, X, Y, CLIP, DONE, HEIGHT, ROLL, GONE] = [1, 2, 3, 6, 7, 8, 9, 10];
const CRUISE = 8, STRIKE = 10, FALL = 12;

describe('solid aircraft of a fight', () => {
  it('banks in, lets go over the target at the launch, and pulls out, on the sprite\'s own clock', () => {
    const plan = buildCombatPlan([strike()], view(), view())!, [s] = plan.shots, show = table(plan, view());
    const at = (t: number) => show(t).rows.get(AIR + 40)!;
    const half = s.flight * 1.3, release = at(s.launch), target = world({ q: 7, r: 3 });
    expect(release[X]).toBeCloseTo(target.x, 2);
    expect(release[Y]).toBeCloseTo(target.y, 2);
    expect([release[CLIP], release[DONE], Math.abs(release[ROLL]), release[GONE]]).toEqual([STRIKE, Math.fround(0.35), 0, 0]);
    const [comes, goes] = [at(s.launch - half * 0.7), at(s.launch + half * 0.7)];
    for (const row of [comes, goes]) {
      expect(Math.abs(row[ROLL])).toBeGreaterThan(0.15);
      expect(row[HEIGHT]).toBeGreaterThan(release[HEIGHT]);
    }
    expect(Math.sign(comes[ROLL])).toBe(Math.sign(goes[ROLL]));
    expect(comes[X]).toBeLessThan(target.x - HEX_SIZE);
    expect(goes[X]).toBeGreaterThan(target.x + HEX_SIZE);
    // There exactly as long as the sprite is.
    for (let t = 0; t < plan.total; t += 7) expect(show(t).rows.has(AIR + 40), `${t}`).toBe(aircraftPassProgress(s, t) != null);
    expect(show(s.launch).kinds.get(AIR + 40)).toBe('JetBomber');
  });

  it('turns the way it goes, without a jump', () => {
    const plan = buildCombatPlan([intercept({ attacker_hp_after: 40 })], view(), view())!;
    for (const f of flyersOf(plan)) {
      let last: AirSpot | null = null, seen = 0;
      for (let t = -2000; t < plan.total; t += 8) {
        const spot = f.at(t), was = last;
        last = spot;
        if (!spot || !was) continue;
        seen++;
        const step = Math.hypot(spot.x - was.x, spot.y - was.y);
        expect(step, `${f.craft} at ${t}`).toBeLessThan(4);
        expect(Math.abs(Math.sin((spot.heading - was.heading) / 2)), `${f.craft} at ${t}`).toBeLessThan(0.1);
      }
      expect(seen).toBeGreaterThan(200);
    }
  });

  it('brings the one shot down to the ground where it was met, with the fall of its pack', () => {
    const down = { type: 'UnitDestroyed', unit: 40, owner: 0, unit_kind: 'JetBomber', at: { q: 3, r: 3 } } as unknown as Event;
    const plan = buildCombatPlan([intercept(), down], view(), view({ aircraft: [] }))!, [x] = plan.intercepts, show = table(plan, view({ aircraft: [] }));
    const [begins, half, ends] = [1, INTERCEPT_FALL_MS / 2, INTERCEPT_FALL_MS - 2].map((ms) => show(x.tOut + ms).rows.get(AIR + 40)!);
    expect([begins[CLIP], half[CLIP], ends[CLIP]]).toEqual([FALL, FALL, FALL]);
    expect(half[DONE]).toBeCloseTo(0.5, 2);
    expect(half[HEIGHT]).toBeLessThan(begins[HEIGHT]);
    expect(ends[HEIGHT]).toBeLessThan(1);
    const [hit] = interceptImpacts(x);
    expect(Math.hypot(ends[X] - hit.at.x, ends[Y] - hit.at.y)).toBeLessThan(2);
    expect(show(hit.t + 5).rows.has(AIR + 40)).toBe(false);
    // The one that shot it down fires as they meet, and flies home.
    expect(show(x.tMeet).rows.get(AIR + 77)!.slice(CLIP, DONE + 1)).toEqual([STRIKE, Math.fround(0.35)]);
    expect(show(x.tOut + 700).rows.get(AIR + 77)![CLIP]).toBe(CRUISE);
  });

  it('flies a rival\'s strike in its colours, and only over land in sight', () => {
    const v = view({ dark: (h) => h.q > 4 }), plan = buildCombatPlan([strike({ ...rivals, defender: { ...rivals.defender, owner: 3 } })], v, v)!, [s] = plan.shots, show = table(plan, v);
    const over = show(s.launch).rows.get(AIR + 77)!;
    expect(over[GONE]).toBe(0);
    expect(over[HOME]).toBe(tileIndex({ q: 4, r: 3 }, W, H));
    const early = show(s.launch - s.flight * 0.9);
    expect(early.rows.get(AIR + 77)![GONE]).toBe(1);
    expect(early.looks.get(AIR + 77)).toEqual({ solid: true, share: 0 });
    // It attacks somebody else, where this seat sees nothing of it: no row leaves the page.
    const theirs = strike({ ...rivals, defender: { ...rivals.defender, owner: 3 } });
    const blind = view({ dark: () => true }), none = table(buildCombatPlan([theirs], blind, blind)!, blind)(s.launch);
    expect(none.rows.size).toBe(0);
    expect(none.looks.get(AIR + 77)).toEqual({ solid: true, share: 0 });
    // Its own seat sees it all the way.
    const own = view({ dark: (h) => h.q < 5, seat: 2 }), mine = table(buildCombatPlan([strike(rivals)], own, own)!, own);
    expect(mine(s.launch + s.flight).rows.get(AIR + 77)![GONE]).toBeLessThan(0.7);
  });

  it('shows whoever attacks our own there, though the land is lost with them, and not where he comes from', () => {
    const v = view({ dark: (h) => h.q > 3 }), at = { q: 9, r: 9 }, plan = buildCombatPlan([strike({ ...rivals, attacker_at: { q: 14, r: 9 }, at })], v, v)!, [s] = plan.shots, show = table(plan, v);
    const over = show(s.launch).rows.get(AIR + 77)!;
    expect([over[GONE], v.tiles[over[HOME]]!.visible]).toEqual([0, true]);
    expect(show(s.launch - s.flight * 1.05).rows.get(AIR + 77)![GONE]).toBe(1);
  });

  it('keeps two that strike one place at once apart', () => {
    const plan = buildCombatPlan([strike(), strike({ attacker: 41 })], view(), view())!, show = table(plan, view());
    let both = 0;
    for (let t = 0; t < plan.total; t += 10) {
      const { rows } = show(t), [a, b] = [rows.get(AIR + 40), rows.get(AIR + 41)];
      if (!a || !b) continue;
      both++;
      expect(Math.hypot(a[X] - b[X], a[Y] - b[Y], a[HEIGHT] - b[HEIGHT]), `${t}`).toBeGreaterThan(25);
    }
    expect(both).toBeGreaterThan(50);
  });

  it.each([[1000, 600], [1440, 900]])('shows the three bombers over the city during a nearby interception at %i×%i', (w, h) => {
    // The turn 234 raid. Two arrive from the southwest, one from the north.
    const plan = buildCombatPlan([strike(), intercept()], view(), view())!;
    const to = world({ q: 21, r: 26 }), board = new Board(tableStandIn(60, 40, 0, undefined, true));
    const cam = { ...to, zoom: 1.25, table: { lean: 46, turn: 0, board } };
    plan.intercepts[0].meet = world({ q: 20, r: 25 });
    plan.shots = [1423, 1615, 1746].map((launch, i) => ({
      ...plan.shots[0], shooter: 352 + i, seed: [2837, 3225, 3284][i], launch, flight: [813, 819, 779][i],
      from: world(i === 2 ? { q: 23, r: 21 } : { q: 17, r: 28 }), to, atCity: true,
    }));
    const raid = flyersOf(plan).slice(0, 3);
    const show = table(plan, view(), { cam, width: w, height: h });
    for (const [i, f] of raid.entries()) {
      const release = f.at(plan.shots[i].launch)!;
      const row = show(plan.shots[i].launch).rows.get(AIR + 352 + i)!;
      expect(middleOf(cam, w, h, release).y).toBeCloseTo(board.at(cam, w, h, row[X], row[Y], row[HEIGHT] + 22).y, 2);
      expect(row[HEIGHT]).toBeGreaterThan(108);
      const close = middleOf({ ...cam, zoom: 2.4 }, w, h, release);
      expect(close.y).toBeGreaterThan(65);
      expect(close.y).toBeLessThan(h / 2 - 150);
    }
    for (let t = 350; t < 2800; t += 10) {
      const centres = raid.flatMap((f, i) => {
        const spot = f.at(t);
        expect(!!spot).toBe(aircraftPassProgress(plan.shots[i], t) != null);
        return spot && spot.alpha > 0.1 ? [middleOf(cam, w, h, spot)] : [];
      });
      for (const [i, p] of centres.entries()) {
        expect(Math.min(p.x, w - p.x, p.y, h - p.y), String(t)).toBeGreaterThan(32);
        for (const q of centres.slice(i + 1)) expect(Math.hypot(p.x - q.x, p.y - q.y), String(t)).toBeGreaterThan(50);
      }
    }
  });

  it('keeps neighbouring raids and an interception clear through the whole pass', () => {
    const centre = { q: 20, r: 20 }, to = world(centre);
    const cam = { ...to, zoom: 1.25, table: { lean: 46, turn: 0, board: new Board(tableStandIn(60, 40, 0, undefined, true)) } };
    const plan = buildCombatPlan([strike(), intercept({ attacker_hp_after: 40 })], view(), view())!;
    const bases = [{ q: 14, r: 20 }, { q: 26, r: 20 }, { q: 23, r: 14 }, { q: 17, r: 26 }, { q: 15, r: 24 }].map(world);
    const [x] = plan.intercepts;
    for (const { q, r } of DIRECTIONS) for (const from of bases) {
      const near = world({ q: centre.q + q, r: centre.r + r });
      const shots = [0, 1, 2].map(i => ({ ...plan.shots[0], from, to, launch: x.tMeet + 120 * i, flight: 810 }));
      const neighbour = { ...shots[0], from: bases[0], to: near };
      for (const group of [[...shots.slice(0, 2), neighbour], [...shots, neighbour], shots.slice(0, 2), shots]) {
        const intercepts = group.includes(neighbour) ? [] : [{ ...x, meet: near, strikerFrom: from }];
        const flights = flyersOf({ ...plan, shots: group, intercepts });
        let least = Infinity, top = Infinity;
        for (let t = x.tMeet - 1100; t <= x.tMeet + 1400; t += 20) {
          const spots = flights.map(f => f.at(t));
          for (const a of spots.slice(0, group.length)) {
            if (a && a.alpha > 0.3) top = Math.min(top, middleOf(cam, 1000, 600, a).y);
          }
          for (let i = 0; i < group.length; i++) for (const b of spots.slice(i + 1)) {
            const a = spots[i];
            if (!a || !b || a.alpha < 0.3 || b.alpha < 0.3) continue;
            least = Math.min(least, Math.hypot(a.x - b.x, a.y - b.y, flightHeight(cam, 1000, 600, a) - flightHeight(cam, 1000, 600, b)));
          }
        }
        if (intercepts.length && from.y === to.y) expect(top).toBeGreaterThan(52);
        expect(least).toBeGreaterThanOrEqual(40);
      }
    }
  });

  it.each([5, 6, 8])('fits all %i bombers approaching from the side below the top bar', n => {
    const plan = buildCombatPlan([strike()], view(), view())!, to = world({ q: 20, r: 20 });
    const cam = { ...to, zoom: 1.25, table: { lean: 46, turn: 0, board: new Board(tableStandIn(60, 40, 0, undefined, true)) } };
    for (const q of [14, 26]) {
      const shots = Array.from({ length: n }, (_, i) => ({ ...plan.shots[0], to, from: world({ q, r: 20 }), launch: i * 120, flight: 800 }));
      const flights = flyersOf({ ...plan, shots });
      let top = Infinity, least = Infinity;
      for (let t = -1040; t < n * 120 + 1040; t += 20) {
        const spots = flights.flatMap(f => f.at(t) ?? []);
        for (const [i, a] of spots.entries()) {
          top = Math.min(top, middleOf(cam, 1000, 600, a).y);
          for (const b of spots.slice(i + 1)) least = Math.min(least, Math.hypot(a.x - b.x, a.y - b.y));
        }
      }
      expect(top).toBeGreaterThan(52 + 20);
      expect(least).toBeGreaterThanOrEqual(40);
    }
  });

  it('keeps both passes high over a city sign, even when only one targets the city', () => {
    const city = { q: 9, r: 3 }, field = { q: 8, r: 3 };
    for (const [a, b] of [[city, city], [field, city], [city, field]]) {
      const plan = buildCombatPlan([strike({ at: a }), strike({ attacker: 41, at: b })], view(), view())!;
      expect(flyersOf(plan).map((f, i) => f.at(plan.shots[i]!.launch)!.height)).toEqual([108, 154]);
    }
  });

  it('keeps banked wings above roofs and clear of another flight, including the pull-up', () => {
    // At every roll the same rotation as Air::put carries these corners about the missing rod.
    const corners: [number, number][] = [];
    for (const kind of AIR_CRAFT) {
      const pack = 'unit-' + kind.replace(/(?<=.)[A-Z]/g, '-$&').toLowerCase();
      const mesh = readFileSync(`../assets/tabletop/${pack}/mesh.v`), scale = (sizes as Record<string, number>)[pack]!;
      for (let k = 0; k < mesh.length; k += 24) {
        const z = mesh.readFloatLE(k + 8);
        if (z > 15) corners.push([mesh.readFloatLE(k) * scale, (z - 22) * scale]);
      }
    }
    const limits = (f: ReturnType<typeof flyersOf>[number], end: number) => {
      let low = Infinity, high = -Infinity;
      for (let t = 0; t <= end; t += 20) {
        const p = f.at(t);
        if (!p || p.alpha === 0) continue;
        const c = Math.cos(p.roll), s = Math.sin(p.roll);
        for (const [x, z] of corners) {
          const height = p.height + 22 + x * s + z * c;
          low = Math.min(low, height);
          high = Math.max(high, height);
        }
      }
      expect(low).toBeGreaterThan(88); // Mountain limit 72, tallest tower 70 plus its hill.
      return { low, high };
    };
    const plan = buildCombatPlan([strike(), strike({ attacker: 41 })], view(), view())!;
    const [first, second] = flyersOf(plan).map(f => limits(f, plan.total));
    expect(second.low).toBeGreaterThan(first.high);
    // Keep the higher pass below the ledger when the two reach the target together.
    expect(second.high).toBeLessThan(190);
    const fight = buildCombatPlan([intercept({ attacker_hp_after: 40 })], view(), view())!;
    const [striker, fighter] = flyersOf(fight).map(f => limits(f, fight.total));
    expect(striker.low).toBeGreaterThan(fighter.high);
  });

  it('never stands at its city while it is out', () => {
    const plan = buildCombatPlan([strike({ attacker: 41 })], view(), view())!, [s] = plan.shots, show = table(plan, view(), { selectedAir: 41 });
    for (let t = 0; t < plan.total; t += 10) expect(show(t).rows.has(41), `${t}`).toBe(!show(t).rows.has(AIR + 41));
    expect([...show(s.launch).places.keys()]).toEqual([]);
    expect(show(plan.total).rows.has(41)).toBe(true);
  });

  it('has its smoke and fire at its own height, also over a ridge', () => {
    // A board whose ground is 50 high, and that draws a point as high as it is.
    const board = { at: (_c: unknown, _w: number, _h: number, x: number, _y: number, z: number) => ({ x, y: -z }), place: (_c: unknown, _w: number, _h: number, x: number, _y: number, rise = 0) => ({ x, y: -50 - rise }) };
    const v = view(), plan = buildCombatPlan([strike()], v, v)!, spot = flyersOf(plan)[0].at(plan.shots[0].launch)!;
    expect(middleOf({ table: { board } } as unknown as Camera, 1, 1, spot).y).toBeCloseTo(-(spot.height + 22), 6);
  });

  it('leaves no smoke behind where it was out of sight', () => {
    const v = view({ dark: (h) => h.q > 4 }), plan = buildCombatPlan([strike({ ...rivals, defender: { ...rivals.defender, owner: 3 } })], v, v)!, [s] = plan.shots, looks = table(plan, v)(s.launch).looks;
    const at = (t: number) => seenIn(plan, v, looks, s, 'striker', t).share;
    expect([at(s.launch - s.flight), at(s.launch)]).toEqual([0, 1]);
  });

  it('keeps the sprite to the end when the pack comes too late', () => {
    const plan = buildCombatPlan([strike()], view(), view())!, [s] = plan.shots, show = table(plan, view());
    expect(show(s.launch - 500, false).looks.get(AIR + 40)).toEqual({ solid: false, share: 1 });
    const later = show(s.launch, true);
    expect(later.rows.has(AIR + 40)).toBe(false);
    expect(later.looks.get(AIR + 40)!.solid).toBe(false);
  });

  it('shows none of a fight of another seat or turn', () => {
    const plan = buildCombatPlan([strike()], view(), view())!, t = plan.shots[0].launch;
    expect(table({ ...plan, seat: 2 }, view())(t).rows.size).toBe(0);
    expect(table({ ...plan, turn: 8 }, view())(t).rows.size).toBe(0);
  });

  it('looks ahead for the packs of its own aircraft and of a rival\'s age', () => {
    expect(airPacks(view()).sort()).toEqual(expect.arrayContaining(['unit-fighter', 'unit-jet-bomber']));
    const early = { ...view({ aircraft: [] }), players: [{ id: 0, team: 0, era: 7 }, { id: 2, team: 1, era: 1 }] } as unknown as PlayerView;
    expect(airPacks(early)).toEqual([]);
  });
});
