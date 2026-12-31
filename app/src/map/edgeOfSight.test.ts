import { expect, it } from 'vitest';
import { hexAt, hexToPixel } from '../hex';
import type { Event, PlayerView, UnitView } from '../types';
import { buildCombatPlan, fxUnits, plainGlide, skipQueue, SOLID_PACE } from './combatFx';
import { crossingsOf, EDGE_MS, edgeOfPlan, edgeWalks, veilAt, walkAt, type EdgeTimes } from './edgeOfSight';
import { HEX_SIZE } from './grid';
import { POSE_WIDTH } from './poseWidth';
import type { RenderInput } from './render';
import { unitPoser } from './unitPoses';

const REST = 0, WALK = 1, STEP = 500;
const hex = (i: number) => hexAt(i, 16);
const unit = (id: number, owner: number, tile: number) => ({ id, kind: 'Spearman', owner, pos: hex(tile), hp: 100, military: true }) as unknown as UnitView;
const view = (units: UnitView[], dark: number[] = []) => ({ width: 16, height: 5, me: 0, team: 0, turn: 4, tiles: Array.from({ length: 80 }, (_, i) => ({ visible: !dark.includes(i), explored: true, terrain: 'Grassland' })),
  players: [{ id: 0, team: 0, faction: 'Rome', era: 2 }, { id: 1, team: 1, faction: 'Athens', era: 2 }], cities: [], aircraft: [], barbarian_camps: [], units }) as unknown as PlayerView;
/** A way over these tiles as the engine sends it: a hidden tile is null. */
const way = (id: number, ...tiles: (number | null)[]) => tiles.slice(1).flatMap((to, i) => tiles[i] === null && to === null ? [] : [{ type: 'UnitMoved', unit: id, owner: 1, from: tiles[i] === null ? null : hex(tiles[i]!), to: to === null ? null : hex(to) } as Event]);
const ours = unit(1, 0, 60);
const mid = (tile: number) => hexToPixel(hex(tile), HEX_SIZE);

/** What the 3D map is given at each time of a turn without a fight, as MapCanvas works it out. */
function quiet(events: Event[], before: PlayerView, after: PlayerView) {
  const edge = edgeWalks(crossingsOf(events, before, after), n => n * STEP), poser = unitPoser();
  let clock = 0, ids: number[] = [];
  return { edge, at: (t: number) => show(poser, after, edge, t, clock += 10, () => {
    const unitPos = new Map<number, { x: number; y: number }>(), walks = new Map();
    for (const [id, { walks: own }] of edge.units) {
      const { path, t0, ms } = walkAt(own, t);
      if (path.length < 2) { if (path !== own.at(-1)!.path) unitPos.set(id, hexToPixel(path[0]!, HEX_SIZE)); continue; }
      const { k, e } = plainGlide(path.length - 1, t - t0, ms, STEP);
      const s = e * (path.length - 1), i = Math.min(path.length - 2, Math.floor(s)), a = hexToPixel(path[i]!, HEX_SIZE), b = hexToPixel(path[i + 1]!, HEX_SIZE);
      unitPos.set(id, { x: a.x + (b.x - a.x) * (s - i), y: a.y + (b.y - a.y) * (s - i) });
      walks.set(id, { path, share: e, elapsed: k });
    }
    return { unitPos, walks };
  }, x => ids = x ?? ids) };
}
function show(poser: ReturnType<typeof unitPoser>, after: PlayerView, edge: EdgeTimes, t: number, now: number, more: () => object, cast: (ids?: number[]) => number[]) {
  const veils = new Map([...edge.units].map(([id, u]) => [id, veilAt(u.ramps, t)]));
  const input = { view: after, cam: { zoom: 2 }, edge, veils, ...more() } as unknown as RenderInput;
  const ids = cast(poser.cast(input)?.map(m => m.id)), { rows } = poser.pose(input, now);
  return new Map(Array.from({ length: rows.length / POSE_WIDTH }, (_, i) => {
    const r = rows.subarray(i * POSE_WIDTH);
    return [ids[r[0]!]!, { home: r[1]!, x: r[2]!, y: r[3]!, facing: r[4]!, turn: r[5]!, clip: r[6]!, fade: r[6] === WALK ? 0 : r[10]! }] as const;
  }));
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

it('leaves everyone else alone', () => {
  const both = view([ours, unit(9, 1, 34)]), moved = view([ours, unit(9, 1, 35)]), gone = view([ours]);
  expect(crossingsOf(way(9, 34, 35), both, moved).size).toBe(0);
  // It fell, or founded a city in plain sight.
  expect(crossingsOf([...way(9, 34, 35), { type: 'UnitDestroyed', unit: 9, owner: 1, unit_kind: 'Spearman', at: hex(35) } as Event], both, gone).size).toBe(0);
  expect(crossingsOf(way(9, 34, 35), both, gone).size).toBe(0);
  // The tile it went to was in sight then, and is not now.
  expect(crossingsOf(way(9, 34, 35), both, view([ours], [35])).get(9)!.runs).toEqual([{ path: [hex(34), hex(35)], enters: false, leaves: true }]);
  // Without its last view nobody knows what it was.
  expect(crossingsOf(way(9, 34, null), gone, gone).size).toBe(0);
});

const fight = (attacker: number, defender: number, at: number, from: number, left = 70) => ({ type: 'Battle', attacker, attacker_owner: Number(attacker > 1), defender: { kind: 'Unit', unit: defender, owner: Number(defender > 1), unit_kind: 'Spearman' }, at: hex(at), attacker_at: hex(from),
  damage_to_attacker: 0, damage_to_defender: 30, attacker_hp_after: 100, defender_hp_after: left, ranged: false, meeting: false }) as unknown as Event;

it('does the same on a turn with a fight', () => {
  // 9 leaves, 10 arrives, 11 comes out of the dark and attacks.
  const events = [...way(9, 34, 35, null), ...way(10, null, 5, 6), ...way(11, null, 63, 62, 61), fight(11, 1, 60, 61)];
  const before = view([ours, unit(9, 1, 34)]), after = view([ours, unit(10, 1, 6), unit(11, 1, 61)]);
  const plan = buildCombatPlan(events, before, after, { pace: SOLID_PACE, queue: true })!, bare = buildCombatPlan([...way(10, 5, 6), ...events.slice(4)], view([ours, unit(10, 1, 5)]), after, { pace: SOLID_PACE, queue: true })!;
  const edge = edgeOfPlan(plan)!, poser = unitPoser();
  let ids: number[] = [], clock = 0;
  const at = (t: number) => show(poser, after, edge, t, clock += 10, () => { const u = fxUnits(plan, t); return { fx: { plan, t }, unitPos: u.pos, unitShift: u.shift, ghosts: u.ghosts }; }, x => ids = x ?? ids);
  const [left, came, foe] = [9, 10, 11].map(id => edge.units.get(id)!);
  expect(left!.ramps).toEqual([{ from: plan.moves.get(9)!.at(-1)!.t1, to: plan.moves.get(9)!.at(-1)!.t1 + EDGE_MS, out: true }]);
  expect(came!.ramps).toEqual([{ from: 0, to: EDGE_MS, out: false }]);
  expect(plan.moves.get(10)![0]!.t0).toBe(EDGE_MS);
  // Whoever attacks keeps his time after the camera is there, and is whole when he sets off.
  expect(foe!.ramps.at(-1)!.to).toBe(plan.moves.get(11)![0]!.t0);
  expect(plan.clashes[0]!.t - plan.queue!.beats[0]!.start).toBe(bare.clashes[0]!.t - bare.queue!.beats[0]!.start);
  const seen = new Map([[9, [34, 35]], [10, [5, 6]]]);
  for (let t = 0; t < plan.total; t += 10) {
    const now = at(t);
    for (const [id, tiles] of seen) {
      const u = now.get(id), xs = tiles.map(i => mid(i).x);
      if (!u) continue;
      expect(u.x, `${id} at ${t}`).toBeGreaterThanOrEqual(Math.min(...xs) - 1e-3);
      expect(u.x, `${id} at ${t}`).toBeLessThanOrEqual(Math.max(...xs) + 1e-3);
      expect(u.y, `${id} at ${t}`).toBeCloseTo(mid(tiles[0]!).y, 3);
    }
    expect(now.has(9), `${t}`).toBe(t < left!.ramps[0]!.to);
    expect(now.has(11), `${t}`).toBe(t > foe!.ramps[0]!.from);
  }
  expect(edge.end).toBeLessThan(plan.total);
  // Skipping the fights keeps them.
  expect(skipQueue(plan, 10).crossings).toBe(plan.crossings);
});

it('waits for the blow before one that was struck slips away', () => {
  const events = [fight(1, 9, 61, 60), ...way(9, 61, null)], plan = buildCombatPlan(events, view([ours, unit(9, 1, 61)]), view([ours]), { pace: SOLID_PACE, queue: true })!;
  const [out] = edgeOfPlan(plan)!.units.get(9)!.ramps;
  expect(out!.from).toBe(plan.clashes[0]!.t + 650);
  expect(out!.to).toBeLessThan(plan.total);
});

it('keeps the tiles of the way for a unit whose last tile is out of sight now', () => {
  // Seen on 35 at the time. The board draws nobody on a dark tile, so the piece is still counted to the one before.
  const { at } = quiet(way(9, 34, 35, null), view([ours, unit(9, 1, 34)]), view([ours], [35]));
  expect(at(STEP + 50).get(9)).toMatchObject({ home: 34, x: expect.closeTo(mid(35).x) });
});
