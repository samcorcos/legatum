import { expect, it } from 'vitest';
import { hexAt, hexToPixel } from '../hex';
import type { Event, Hex, PlayerView, UnitView } from '../types';
import { buildCombatPlan, FLAT_PACE, fxUnits, skipQueue, SOLID_PACE, stepNow, stepPos, type CombatPlan, type Pace } from './combatFx';
import { BLOW_MS, crossingsOf, EDGE_MS, edgeNow, edgeOfPlan, edgeWalks, overAt, type EdgeTimes } from './edgeOfSight';
import { HEX_SIZE } from './grid';
import { POSE_WIDTH } from './poseWidth';
import type { RenderInput } from './render';
import { unitPoser } from './unitPoses';

const REST = 0, WALK = 1, STEP = 500, SEEN = 0.05;
const hex = (i: number) => hexAt(i, 16);
const unit = (id: number, owner: number, tile: number, kind = 'Spearman') => ({ id, kind, owner, pos: hex(tile), hp: 100, military: true }) as unknown as UnitView;
const view = (units: UnitView[], dark: number[] = []) => ({ width: 16, height: 5, me: 0, team: 0, turn: 4, tiles: Array.from({ length: 80 }, (_, i) => ({ visible: !dark.includes(i), explored: true, terrain: 'Grassland' })),
  players: [{ id: 0, team: 0, faction: 'Rome', era: 2 }, { id: 1, team: 1, faction: 'Athens', era: 2 }], cities: [], aircraft: [], barbarian_camps: [], units }) as unknown as PlayerView;
/** A way over these tiles as the engine sends it: a hidden tile is null. */
const way = (id: number, ...tiles: (number | null)[]) => tiles.slice(1).flatMap((to, i) => tiles[i] === null && to === null ? [] : [{ type: 'UnitMoved', unit: id, owner: 1, from: tiles[i] === null ? null : hex(tiles[i]!), to: to === null ? null : hex(to) } as Event]);
const ours = unit(1, 0, 60);
const mid = (tile: number) => hexToPixel(hex(tile), HEX_SIZE);

/** What the 3D map is given at each time of a turn without a fight, as MapCanvas works it out. */
function quiet(events: Event[], before: PlayerView, after: PlayerView, first?: PlayerView) {
  const edge = edgeWalks(crossingsOf(events, before, after), n => n * STEP, after), poser = unitPoser();
  const stood = first && standing(poser, first);
  let clock = 0, ids: number[] = [];
  return { edge, stood, at: (t: number) => show(poser, after, edge, t, clock += 10, () => {
    const unitPos = new Map<number, { x: number; y: number }>(), walks = new Map();
    for (const [id, { steps }] of edge.units) {
      const s = stepNow(steps, t), path = s.hexes!, k = Math.min(1, Math.max(0, (t - s.t0) / (s.t1 - s.t0)));
      if (path.length < 2) { if (s !== steps.at(-1)) unitPos.set(id, s.from); continue; }
      const at = stepPos(steps, t);
      unitPos.set(id, at);
      walks.set(id, { path, share: Math.hypot(at.x - s.from.x, at.y - s.from.y) / Math.hypot(s.to.x - s.from.x, s.to.y - s.from.y), elapsed: k });
    }
    return { unitPos, walks };
  }, x => ids = x ?? ids) };
}
/** The same in a fight. */
function fought(plan: CombatPlan, after: PlayerView, first?: PlayerView) {
  const edge = edgeOfPlan(plan)!, poser = unitPoser();
  const stood = first && standing(poser, first);
  let clock = 0, ids: number[] = [];
  return { edge, stood, at: (t: number) => show(poser, after, edge, t, clock += 10, () => { const u = fxUnits(plan, t); return { fx: { plan, t }, unitPos: u.pos, unitShift: u.shift, ghosts: u.ghosts }; }, x => ids = x ?? ids) };
}
/** The turn before, at rest: the poser remembers which way everyone faces. */
const standing = (poser: ReturnType<typeof unitPoser>, view: PlayerView) => show(poser, view, { units: new Map(), end: 0 }, 0, 0, () => ({ unitPos: new Map() }), x => x!);
function show(poser: ReturnType<typeof unitPoser>, after: PlayerView, edge: EdgeTimes, t: number, now: number, more: () => object, cast: (ids?: number[]) => number[]) {
  const input = { view: after, cam: { zoom: 2 }, edge, edgeUnits: edgeNow(edge, after, t), ...more() } as unknown as RenderInput;
  const ids = cast(poser.cast(input)?.map(m => m.id)), { rows } = poser.pose(input, now);
  return new Map(Array.from({ length: rows.length / POSE_WIDTH }, (_, i) => {
    const r = rows.subarray(i * POSE_WIDTH);
    return [ids[r[0]!]!, { home: r[1]!, x: r[2]!, y: r[3]!, facing: r[4]!, turn: r[5]!, clip: r[6]!, left: r[8]! - r[7]!, fade: r[6] === WALK ? 0 : r[10]! }] as const;
  }));
}
/** Plays it through: unit 9 never jumps while any of it shows, comes and goes only by fading, and shows only on these tiles. */
function smooth(at: (t: number) => ReturnType<ReturnType<typeof quiet>['at']>, end: number, tiles: number[], from = true, to = false) {
  const seen = tiles.map(mid);
  let was: { x: number; y: number; shows: number } | undefined;
  for (let t = 0; t <= end; t += 10) {
    const u = at(t).get(9), now = u && { x: u.x, y: u.y, shows: 1 - u.fade };
    if (!t) expect(!!now && now.shows > 0.99, 'at first').toBe(from);
    else {
      const jumped = now && was && Math.hypot(now.x - was.x, now.y - was.y) > 12;
      if (jumped) expect(Math.max(now.shows, was!.shows), `jumps at ${t}`).toBeLessThan(SEEN);
      expect(Math.abs((now?.shows ?? 0) - (was?.shows ?? 0)), `pops at ${t}`).toBeLessThan(0.1);
    }
    if (now) expect(Math.min(...seen.map(p => Math.hypot(p.x - now.x, p.y - now.y))), `off its way at ${t}`).toBeLessThan(HEX_SIZE);
    was = now;
  }
  expect(!!was && was.shows > 0.99, 'at last').toBe(to);
}

it('walks one that leaves over the tiles it was seen on, and fades it out on the last', () => {
  const { at, edge } = quiet(way(9, 34, 35, 36, null, null), view([ours, unit(9, 1, 34)]), view([ours], [37, 38]));
  expect(edge.end).toBe(2 * STEP + EDGE_MS);
  let x = -Infinity, fade = 0;
  for (let t = 0; t <= edge.end; t += 10) {
    const u = at(t).get(9);
    if (t === edge.end) { expect(u).toBeUndefined(); break; }
    expect(u!.x, `${t}`).toBeGreaterThanOrEqual(x);
    expect(u!.fade, `${t}`).toBeGreaterThanOrEqual(fade);
    x = u!.x; fade = u!.fade;
    if (t === 0) { expect(x).toBeCloseTo(mid(34).x); expect(fade).toBe(0); }
    if (t > 50 && t < 2 * STEP - 50) expect(u!.clip, `${t}`).toBe(WALK);
    if (t >= 2 * STEP) expect([u!.clip, u!.home, u!.x], `${t}`).toEqual([REST, 36, expect.closeTo(mid(36).x)]);
  }
  expect(fade).toBeGreaterThan(0.9);
});

it('fades one in on the first tile it was seen on, and only then walks it on', () => {
  const { at, edge } = quiet(way(9, null, 36, 35, 34), view([ours], [37]), view([ours, unit(9, 1, 34)]));
  expect(edge.end).toBe(EDGE_MS + 2 * STEP);
  expect(at(0).has(9)).toBe(false);
  for (let t = 10; t <= EDGE_MS; t += 10) { const u = at(t).get(9)!; expect([u.clip, u.x], `${t}`).toEqual([REST, expect.closeTo(mid(36).x)]); }
  expect(at(EDGE_MS + 20).get(9)).toMatchObject({ clip: WALK, fade: 0 });
  expect(at(edge.end).get(9)!.x).toBeCloseTo(mid(34).x);
  expect(at(edge.end).get(9)!.fade).toBe(0);
});

it('fades one that comes back out and in again, however long it was away', () => {
  const before = view([ours, unit(9, 1, 34)]), after = view([ours, unit(9, 1, 50)]);
  const short = quiet(way(9, 34, 35, null, 51, 50), before, after), long = quiet(way(9, 34, 35, null, null, null, null, 51, 50), before, after);
  expect(short.edge).toEqual(long.edge);
  expect(short.edge.end).toBe(2 * STEP + 2 * EDGE_MS);
  let far = 0, was = short.at(0).get(9)!;
  for (let t = 10; t <= short.edge.end; t += 10) {
    const u = short.at(t).get(9);
    if (!u) continue;
    if (Math.hypot(u.x - was.x, u.y - was.y) > 10) { far++; expect(was.fade).toBeGreaterThan(0.9); expect(u.fade).toBeGreaterThan(0.9); }
    was = u;
  }
  expect(far).toBe(1);
});

it('shows nothing of a hidden tile: nobody comes near one, turns to one, or takes time for one', () => {
  // The hidden tile lies above, below or straight on. The engine sends the same for all of them.
  const before = view([ours, unit(9, 1, 34)]), after = view([ours], [20, 37, 52]);
  const events = way(9, 34, 35, 36, null);
  for (const e of events) expect(JSON.stringify(e)).not.toContain(JSON.stringify(hex(37)));
  const { at, edge } = quiet(events, before, after), more = quiet([...events, ...way(9, null, null, null)], before, after);
  expect(more.edge).toEqual(edge);
  const seen = [34, 35, 36].map(mid), along = Math.atan2(mid(34).x - mid(35).x, mid(35).y - mid(34).y);
  for (let t = 0; t < edge.end; t += 10) {
    const u = at(t).get(9)!;
    expect(u.x, `${t}`).toBeGreaterThanOrEqual(seen[0]!.x - 1e-3);
    expect(u.x, `${t}`).toBeLessThanOrEqual(seen[2]!.x + 1e-3);
    expect(u.y, `${t}`).toBeCloseTo(seen[0]!.y, 3);
    // It only ever turns along a step that was seen, or back to how it rests.
    if (u.turn) expect(u.facing, `${t}`).toBeCloseTo(along, 5);
  }
  // One that was seen for a single tile has no way at all to go by.
  for (const [events, was, is] of [[way(9, 34, null), before, after], [way(9, null, 34), view([ours]), view([ours, unit(9, 1, 34)])]] as const) {
    const one = quiet([...events], was, is);
    expect(one.edge.end).toBe(EDGE_MS);
    for (let t = 10; t < EDGE_MS; t += 10) expect(one.at(t).get(9), `${t}`).toMatchObject({ clip: REST, turn: 0, x: expect.closeTo(mid(34).x), y: expect.closeTo(mid(34).y) });
  }
});

it.each(['Spearman', 'Howitzer', 'Tank'])('keeps the way a %s last walked, or stood, until it is gone', (kind) => {
  // It rests facing the player, and has enemies to look at. With `back` it comes into sight again elsewhere.
  const east = Math.atan2(mid(34).x - mid(35).x, mid(35).y - mid(34).y), near = [ours, unit(2, 0, 19)], first = view([...near, unit(9, 1, 34, kind)]);
  for (const back of [false, true]) for (const busy of [false, true]) for (const walked of [true, false]) {
    const end = back ? [unit(9, 1, 50, kind)] : [], after = view([...near, ...end]);
    const events = [...walked ? way(9, 34, 35, 36, null) : way(9, 34, null), ...back ? way(9, null, 50) : [], ...busy ? [fight(1, 20, 61, 60)] : []];
    const { at, edge, stood } = busy ? fought(planOf(events, first, after), after, first) : quiet(events, first, after, first);
    const { leaves } = edge.units.get(9)!.steps[0]!, way9 = walked ? east : stood!.get(9)!.facing;
    expect(stood!.get(9)!.turn).toBe(1);
    let seen = 0;
    for (let t = 0; t < leaves!.to; t += 10) {
      const u = at(t).get(9)!;
      if (walked && t < leaves!.from - 100) continue;
      seen++;
      expect(u.turn, `${back} ${busy} ${walked} ${t}`).toBeCloseTo(1, 5);
      expect(Math.cos(u.facing - way9), `${back} ${busy} ${walked} ${t}`).toBeGreaterThan(0.9999);
    }
    expect(seen).toBeGreaterThan(20);
    // One that comes back has stood the way it does all along.
    if (back) { const [a, b] = [10, 250].map((ms) => at(leaves!.to + ms).get(9)!); expect([a!.facing, a!.turn]).toEqual([b!.facing, b!.turn]); }
  }
});

it('leaves everyone else alone', () => {
  const both = view([ours, unit(9, 1, 34)]), moved = view([ours, unit(9, 1, 35)]), gone = view([ours]);
  expect(crossingsOf(way(9, 34, 35), both, moved).size).toBe(0);
  // It fell, or founded a city in plain sight.
  expect(crossingsOf([...way(9, 34, 35), { type: 'UnitDestroyed', unit: 9, owner: 1, unit_kind: 'Spearman', at: hex(35) } as Event], both, gone).size).toBe(0);
  expect(crossingsOf(way(9, 34, 35), both, gone).size).toBe(0);
  // The tile it went to was in sight then, and is not now.
  expect(crossingsOf(way(9, 34, 35), both, view([ours], [35])).get(9)!.runs).toEqual([{ path: [hex(34), hex(35)], first: 0, enters: false, leaves: true }]);
  // Without its last view nobody knows what it was.
  expect(crossingsOf(way(9, 34, null), gone, gone).size).toBe(0);
});

const fight = (attacker: number, defender: number, at: number, from: number, left = 70) => ({ type: 'Battle', attacker, attacker_owner: Number(attacker > 1), defender: { kind: 'Unit', unit: defender, owner: Number(defender > 1), unit_kind: 'Spearman' }, at: hex(at), attacker_at: hex(from),
  damage_to_attacker: 0, damage_to_defender: 30, attacker_hp_after: 100, defender_hp_after: left, ranged: false, meeting: false }) as unknown as Event;

const shot = (shooter: number, target: number, at: number, from: number) => ({ ...fight(shooter, target, at, from), ranged: true }) as unknown as Event;
const planOf = (events: Event[], before: PlayerView, after: PlayerView, pace: Pace = SOLID_PACE, queue = true) => buildCombatPlan(events, before, after, { pace, queue })!;

it('does the same on a turn with a fight', () => {
  // 9 leaves, 10 arrives, 11 comes out of the dark and attacks.
  const events = [...way(9, 34, 35, null), ...way(10, null, 5, 6), ...way(11, null, 63, 62, 61), fight(11, 1, 60, 61)];
  const before = view([ours, unit(9, 1, 34)]), after = view([ours, unit(10, 1, 6), unit(11, 1, 61)]);
  const plan = planOf(events, before, after), { at, edge } = fought(plan, after);
  const [left, came, foe] = [9, 10, 11].map(id => edge.units.get(id)!.steps);
  expect(left!.at(-1)!.leaves).toEqual({ from: left!.at(-1)!.t1, to: left!.at(-1)!.t1 + EDGE_MS });
  expect(came![0]!.enters).toEqual({ from: 0, to: EDGE_MS });
  expect(came![0]!.t0).toBe(EDGE_MS);
  // Whoever attacks is whole when he sets off, and the fights wait until the others are done.
  expect(foe![0]!.enters!.to).toBeCloseTo(foe![0]!.t0);
  expect(plan.queue!.start).toBeGreaterThanOrEqual(Math.max(overAt(left!.at(-1)!), overAt(came!.at(-1)!)));
  smooth(at, plan.total, [34, 35]);
  expect(edge.end).toBeLessThan(plan.total);
  // Skipping the fights keeps them.
  expect(skipQueue(plan, 10).crossings).toBe(plan.crossings);
});

it('takes no time for hidden steps on a turn with a fight, whoever moves meanwhile', () => {
  const before = view([ours, unit(9, 1, 34), unit(12, 1, 0)]), after = view([ours, unit(9, 1, 50), unit(12, 1, 5)]), other = way(12, 0, 1, 2, 3, 4, 5);
  // The other's steps come between the two ends of its time in the dark: one of them, or all five.
  const turn = (between: number) => [...way(9, 34, 35, null), ...other.slice(0, between), ...way(9, null, 51, 50), ...other.slice(between), fight(1, 20, 61, 60)];
  for (const pace of [SOLID_PACE, FLAT_PACE]) for (const queue of [true, false]) {
    const plans = [1, 5].map(n => planOf(turn(n), before, after, pace, queue));
    const timing = ({ crossings: _, queue: __, ...plan }: CombatPlan) => plan;
    expect(timing(plans[0]!)).toEqual(timing(plans[1]!));
    expect(plans[0]!.queue?.start).toBe(plans[1]!.queue?.start);
    expect(edgeOfPlan(plans[0]!)).toEqual(edgeOfPlan(plans[1]!));
  }
});

it.each<[string, Event[], number[], boolean, boolean]>([
  ['goes and comes back', [...way(9, 34, 35, null, 51, 50), fight(1, 20, 61, 60)], [34, 35, 51, 50], true, true],
  ['is seen on one tile between two times in the dark', [...way(9, 34, 35, null, 53, null, 51, 50), fight(1, 20, 61, 60)], [34, 35, 53, 51, 50], true, true],
  ['is seen on one tile and then walks', [...way(9, 34, null, 51, 50), fight(1, 20, 61, 60)], [34, 51, 50], true, true],
  ['comes back to attack', [...way(9, 34, 35, null, 62, 61), fight(9, 1, 60, 61)], [34, 62, 61], true, true],
  ['attacks and slips away again', [...way(9, 34, 35, null, 62, 61), fight(9, 1, 60, 61), ...way(9, 61, 62, null)], [34, 62, 61], true, false],
  ['attacks, goes and comes back', [...way(9, 62, 61), fight(9, 1, 60, 61), ...way(9, 61, 62, null, 35, 34)], [62, 61, 35, 34], true, true],
  ['strikes from the dark', [...way(9, 34, 35, null), { ...fight(9, 1, 60, 61), attacker_at: undefined } as Event, ...way(9, null, 51, 50)], [34, 51, 50], true, true],
  ['comes out of the dark to attack', [...way(9, null, 62, 61), fight(9, 1, 60, 61)], [62, 61], false, true],
])('neither jumps nor pops when it %s', (_, events, tiles, from, to) => {
  const first = events.find(e => e.type === 'UnitMoved') as { from: Hex | null }, last = events.findLast(e => e.type === 'UnitMoved') as { to: Hex | null };
  const pos = (h: Hex) => ({ ...unit(9, 1, 0), pos: h });
  const before = view([ours, ...first.from ? [pos(first.from)] : []]), after = view([ours, ...last.to ? [pos(last.to)] : []]);
  for (const queue of [true, false]) {
    const plan = planOf(events, before, after, SOLID_PACE, queue), { at, edge } = fought(plan, after);
    expect(edge.end).toBeLessThanOrEqual(plan.total);
    smooth(at, plan.total, tiles, from, to);
  }
});

it('waits for the blow before one that was struck slips away', () => {
  const plan = planOf([fight(1, 9, 61, 60), ...way(9, 61, null)], view([ours, unit(9, 1, 61)]), view([ours]));
  const { leaves } = edgeOfPlan(plan)!.units.get(9)!.steps.at(-1)!;
  expect(leaves!.from).toBe(plan.clashes[0]!.t + BLOW_MS);
  expect(leaves!.to).toBeLessThan(plan.total);
});

it('lets one that was only shot at walk into the dark, and ends after that', () => {
  const after = view([ours]), plan = planOf([shot(1, 9, 62, 60), ...way(9, 62, 46, 30, 14, null)], view([ours, unit(9, 1, 62)]), after), { at, edge } = fought(plan, after);
  const [walk] = edge.units.get(9)!.steps;
  expect(walk!.t0).toBe(plan.shots[0]!.launch + plan.shots[0]!.flight + BLOW_MS);
  expect(walk!.leaves!.to).toBeLessThanOrEqual(plan.total);
  smooth(at, plan.total, [62, 46, 30, 14]);
});

it('folds a gun up again before it fades', () => {
  const events = way(9, 34, 35, 36, null), before = view([ours, unit(9, 1, 34, 'Howitzer')]), after = view([ours]);
  const calm = quiet(events, before, after), plan = planOf([...events, fight(1, 20, 61, 60)], before, after), busy = fought(plan, after);
  for (const { at, edge } of [calm, busy]) {
    smooth(at, edge.end, [34, 35, 36]);
    const { leaves } = edge.units.get(9)!.steps.at(-1)!;
    // Its barrel is up as it stops, so that it does not spring up as the fade begins.
    for (let t = 0; t < leaves!.from - 2; t += 10) at(t);
    expect(at(leaves!.from - 1).get(9)).toMatchObject({ clip: WALK });
    expect(at(leaves!.from - 1).get(9)!.left).toBeLessThan(0.05);
    for (let t = leaves!.from + 10; t < leaves!.to; t += 10) expect(at(t).get(9)!.clip, `${t}`).not.toBe(WALK);
  }
});

it('shows nobody in the view of another seat', () => {
  const events = [...way(9, 34, 35, null), fight(1, 20, 61, 60)], plan = planOf(events, view([ours, unit(9, 1, 34)]), view([ours]));
  const other = { ...view([ours]), me: 1 } as PlayerView;
  expect(fought(plan, view([ours])).at(10).has(9)).toBe(true);
  expect(fought(plan, other).at(10).has(9)).toBe(false);
});

it('makes no room beside a unit for one that has not come into sight', () => {
  const mate = unit(8, 1, 34, 'Settler'), before = view([ours, mate]), after = view([ours, mate, unit(9, 1, 34)]);
  const { at, edge } = quiet(way(9, null, 34), before, after);
  expect(at(0).get(8)!.x).toBeCloseTo(mid(34).x);
  for (let t = 10; t < edge.end + 500; t += 10) at(t);
  expect(at(edge.end + 500).get(8)!.x).not.toBeCloseTo(mid(34).x);
});

it('keeps the tiles of the way for a unit whose last tile is out of sight now', () => {
  // Seen on 35 at the time. The board draws nobody on a dark tile, so the piece is still counted to the one before.
  const { at } = quiet(way(9, 34, 35, null), view([ours, unit(9, 1, 34)]), view([ours], [35]));
  expect(at(STEP + 50).get(9)).toMatchObject({ home: 34, x: expect.closeTo(mid(35).x) });
});
