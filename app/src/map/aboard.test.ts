import { expect, it } from 'vitest';
import type { Event, Hex, UnitView } from '../types';
import { hexAt } from '../hex';
import { buildCombatPlan, fxUnits, glideEase, SOLID_PACE, stepPos, world, type CombatPlan } from './combatFx';
import { POSE_WIDTH } from './poseWidth';
import type { RenderInput } from './render';
import { unitPoser } from './unitPoses';

// Whoever goes aboard or ashore changes from a figure to a boat at the water's edge, halfway between the two hexes. No frame may jump.

const WALK = 1, STRIKE = 2, HEX = Math.sqrt(3) * 36;
const at = (tile: number): Hex => hexAt(tile, 16), pt = (tile: number) => world(at(tile));
const unit = (id: number, kind: string, owner: number, tile: number) => ({ id, kind, owner, pos: at(tile), hp: 100, military: true }) as unknown as UnitView;
function sea(wet: readonly number[], units: UnitView[], hidden: readonly number[] = []) {
  return {
    width: 16, height: 5, me: 0, team: 0, turn: 4, aircraft: [], cities: [], barbarian_camps: [], units,
    tiles: Array.from({ length: 80 }, (_, i) => ({ visible: !hidden.includes(i), explored: true, terrain: wet.includes(i) ? 'Coast' : 'Grassland' })),
    players: [{ id: 0, team: 0, faction: 'Rome', era: 2 }, { id: 1, team: 1, faction: 'Mongols', era: 2 }],
  } as unknown as RenderInput['view'];
}
interface Row { id: number; home: number; x: number; y: number; facing: number; turned: number; clip: number; progress: number; total: number; gone: number }
function rowsOf(poser: ReturnType<typeof unitPoser>, input: RenderInput, now: number) {
  poser.cast(input);
  const { rows, places } = poser.pose(input, now), out: Row[] = [];
  for (let i = 0; i < rows.length; i += POSE_WIDTH) {
    const [index, home, x, y, facing, turned, clip, progress, total, , fade] = rows.subarray(i, i + POSE_WIDTH);
    // As `Pose::read` has it: a march fades only with its clip below zero.
    out.push({ id: input.view.units[index!]?.id ?? -1, home: home!, x: x!, y: y!, facing: facing!, turned: turned!, clip: Math.abs(clip!), progress: progress!, total: total!, gone: clip! < 0 || clip === STRIKE ? fade! : 0 });
  }
  return { rows: out, places };
}
/** A quiet walk along a road, a frame for each hundredth of a hex. */
function* walk(kind: string, road: readonly number[], wet: readonly number[], hidden: readonly number[] = []) {
  const view = sea(wet, [unit(1, kind, 0, road.at(-1)!)], hidden), poser = unitPoser(), path = road.map(at), legs = road.length - 1, frames = 100 * legs;
  for (let k = 0; k <= frames; k++) {
    const elapsed = k / frames, share = glideEase(elapsed, legs), e = share * legs, i = Math.min(legs - 1, Math.floor(e)), a = pt(road[i]!), b = pt(road[i + 1]!);
    const spot = { x: a.x + (b.x - a.x) * (e - i), y: a.y + (b.y - a.y) * (e - i) };
    const input = { view, cam: { zoom: 2 }, unitPos: new Map(k < frames ? [[1, spot]] : []), walks: new Map([[1, { path, share, elapsed }]]) } as unknown as RenderInput;
    yield { ...rowsOf(poser, input, k * 5), spot, across: e, k };
  }
}
const span = (a: { x: number; y: number }, b: { x: number; y: number }) => Math.hypot(a.x - b.x, a.y - b.y);
const isWet = (wet: readonly number[], row: Row) => wet.includes(row.home);

for (const kind of ['Spearman', 'Horseman', 'FieldCannon', 'Tank', 'Settler']) it.each([
  ['goes aboard', [33, 34], [34]], ['lands', [33, 34], [33]], ['sails off', [33, 34, 35, 36], [34, 35, 36]], ['comes from the sea', [33, 34, 35, 36], [33, 34]],
  ['crosses a strait', [33, 34, 35, 36], [34, 35]], ['crosses one hex of water', [33, 34, 35], [34]], ['crosses an isthmus', [33, 34, 35], [33, 35]],
] as const)(`changes without a jump: a ${kind} %s`, (_, road, wet) => {
  let was: { rows: Row[]; place: { x: number; y: number } } | undefined;
  for (const { rows, places, spot, k } of walk(kind, road, wet)) {
    const name = `frame ${k}`, boat = rows.find(r => isWet(wet, r)), man = rows.find(r => !isWet(wet, r)), place = places.get(1)!;
    expect(rows.length, name).toBe(Number(!!boat) + Number(!!man));
    // One of them is always there in full.
    expect(Math.min(boat?.gone ?? 1, man?.gone ?? 1), name).toBeLessThan(0.02);
    if (was) {
      const [b0, m0] = [was.rows.find(r => isWet(wet, r)), was.rows.find(r => !isWet(wet, r))];
      // Neither comes, goes or moves at once.
      for (const [now, before] of [[boat, b0], [man, m0]]) {
        expect(Math.abs((now?.gone ?? 1) - (before?.gone ?? 1)), name).toBeLessThan(0.2);
        if (now && before && now.home === before.home) expect(span(now, before), name).toBeLessThan(2.5);
      }
      expect(span(place, was.place), `marks, ${name}`).toBeLessThan(3);
    }
    if (boat) {
      // Its stone, 20 units wide, stays off the beach: the water's edge is half a hex from each middle.
      for (const land of road.filter(t => !wet.includes(t as never))) expect(span(boat, pt(land)) - 20, name).toBeGreaterThan(HEX / 2 - 3);
      if (boat.clip === WALK) expect(boat.total, name).toBeGreaterThan(0);
      expect(boat.progress, name).toBeLessThanOrEqual(boat.total + 1e-4);
    }
    // The figure goes just as it always did.
    if (man && kind !== 'FieldCannon' && kind !== 'Tank') expect(span(man, spot), name).toBeLessThan(0.1);
    was = { rows, place };
  }
  // On its last frame there is only the one piece, in its place.
  expect(was!.rows).toHaveLength(1);
  expect(was!.rows[0]!.gone).toBe(0);
  expect(span(was!.rows[0]!, pt(road.at(-1)!))).toBeLessThan(0.1);
});

it('rests its oars while the boat waits, and rows on without a break', () => {
  for (const [road, wet] of [[[33, 34, 35, 36], [34, 35]], [[33, 34], [34]], [[33, 34], [33]]] as const) {
    let was: Row | undefined, least = 9;
    for (const { rows, k } of walk('Spearman', road, wet)) {
      const boat = rows.find(r => isWet(wet, r));
      if (boat?.clip === WALK) {
        const rests = Math.min(boat.progress, boat.total - boat.progress);
        least = Math.min(least, rests);
        if (was?.clip === WALK) expect(Math.abs(boat.progress - was.progress), `${road} frame ${k}`).toBeLessThan(0.08);
      }
      was = boat;
    }
    expect(least).toBeLessThan(0.02);
  }
});

it('stays one piece where the other tile is out of sight, and with nobody on the move', () => {
  for (const { rows } of walk('Spearman', [33, 34], [33], [33])) expect(rows).toHaveLength(1);
  const view = sea([34], [unit(1, 'Spearman', 0, 34)]);
  // Map animations Off and reduced motion: there is no walk to be halfway through.
  for (const reducedMotion of [false, true]) {
    const { rows, places } = rowsOf(unitPoser(), { view, cam: { zoom: 2 }, unitPos: new Map(), reducedMotion } as unknown as RenderInput, 0);
    expect(rows).toMatchObject([{ home: 34, clip: 0, gone: 0 }]);
    expect(places.get(1)).toEqual({ ...pt(34), home: 34 });
  }
});

/** Which way it is drawn, given how its pack rests (`Pose::turn` in board.rs). */
const drawn = (r: Row, rests: number) => rests + Math.atan2(Math.sin(r.facing - rests), Math.cos(r.facing - rests)) * r.turned;
it.each([['Tank', -0.8], ['Artillery', -0.55], ['MechanisedInfantry', 2.6]] as const)('holds the bow of the boat over the shore while a %s turns on the beach', (kind, rests) => {
  for (const to of [36, 38, 20, 21, 52, 53]) for (const wet of [37, to]) {
    const a = pt(37), b = pt(to), over = Math.atan2(a.x - b.x, b.y - a.y);
    let boatWas: number | undefined, manWas: number | undefined, both = 0;
    for (const { rows, k } of walk(kind, [37, to], [wet])) {
      const name = `${wet === to ? 'aboard' : 'ashore'} ${to}, frame ${k}`, boat = rows.find(r => r.home === wet), man = rows.find(r => r.home !== wet);
      if (boat && k < 100) {
        const way = drawn(boat, -0.8);
        // It only ever turns to the way over the shore, and none of its frames twitches.
        if (boatWas !== undefined) {
          expect(off(way, boatWas), name).toBeLessThan(0.15);
          expect(off(way, over), name).toBeLessThan(off(boatWas, over) + 1e-3);
        }
        if (man && wet === to) expect(off(way, over), name).toBeLessThan(1e-3);
        boatWas = way;
      }
      if (man && boat) both++;
      if (man && !boat) manWas = undefined; else if (man) {
        // He steps out as the boat points, and goes on from there.
        if (manWas !== undefined) expect(off(drawn(man, rests), manWas), name).toBeLessThan(0.2);
        else if (wet === 37) expect(off(drawn(man, rests), drawn(boat!, -0.8)), name).toBeLessThan(0.2);
        manWas = drawn(man, rests);
      }
    }
    expect(both).toBeGreaterThan(5);
  }
});

/** An attack on whoever is on the next hex. The attacker goes in if it wins. */
function attack(kind: string, wins: boolean, wet: readonly number[], from = 33, to = 34) {
  const before = sea(wet, [unit(1, kind, 0, from), unit(2, 'Spearman', 1, to)]), after = sea(wet, wins ? [unit(1, kind, 0, to)] : before.units), strength = { total: 20, parts: [] };
  const events = [
    { type: 'Battle', attacker: 1, attacker_owner: 0, defender: { kind: 'Unit', unit: 2, owner: 1, unit_kind: 'Spearman' }, at: at(to), attacker_at: at(from), attacker_strength: strength, defender_strength: strength,
      damage_to_attacker: 30, damage_to_defender: wins ? 100 : 30, attacker_roll: 0, defender_roll: 0, attacker_hp_after: 70, defender_hp_after: wins ? 0 : 70, ranged: false, meeting: false },
    ...(wins ? [{ type: 'UnitDestroyed', unit: 2, owner: 1, unit_kind: 'Spearman', at: at(to) }, { type: 'UnitMoved', unit: 1, owner: 0, from: at(from), to: at(to) }] : []),
  ] as unknown as Event[];
  return { plan: buildCombatPlan(events, before, after, { pace: SOLID_PACE, queue: true })!, view: after };
}
function* fight(plan: CombatPlan, view: RenderInput['view']) {
  const poser = unitPoser();
  for (let t = 0; t <= plan.total; t += 10) {
    const fx = fxUnits(plan, t), steps = plan.moves.get(1);
    const input = { view, cam: { zoom: 2 }, fx: { plan, t }, unitPos: fx.pos, unitShift: fx.shift, ghosts: fx.ghosts } as unknown as RenderInput;
    yield { t, rows: rowsOf(poser, input, t).rows.filter(r => r.id === 1), spot: steps ? stepPos(steps, t) : undefined };
  }
}
const off = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b)));
const EAST = Math.atan2(pt(33).x - pt(34).x, pt(34).y - pt(33).y);

it.each(['Spearman', 'Horseman'])('lands a %s to strike from the beach, with the boat behind and its bow to the shore', kind => {
  const { plan, view } = attack(kind, true, [33]), blow = plan.clashes[0]!.t;
  let struck = 0;
  for (const { t, rows } of fight(plan, view)) {
    if (t < blow || t >= blow + 400) continue;
    const man = rows.find(r => r.home === 34)!, boat = rows.find(r => r.home === 33)!;
    expect([man.clip, man.gone, boat.gone], `${t - blow}`).toEqual([STRIKE, 0, 0]);
    expect(off(man.facing, EAST)).toBeLessThan(0.05);
    expect(off(boat.facing, EAST)).toBeLessThan(0.05);
    expect(boat.x + 20).toBeLessThan(pt(33).x + HEX / 2 + 3);
    struck++;
  }
  expect(struck).toBeGreaterThan(30);
});

it.each(['Spearman', 'Horseman', 'Tank'])('brings the boat of a %s that sinks an enemy boat only as it goes on, and without a jump', kind => {
  for (const to of [36, 38, 20, 21, 52, 53]) {
    const { plan, view } = attack(kind, true, [to], 37, to), blow = plan.clashes[0]!.t, a = pt(37), b = pt(to);
    const frames = [...fight(plan, view)], out = (r: Row) => ((r.x - a.x) * (b.x - a.x) + (r.y - a.y) * (b.y - a.y)) / HEX ** 2;
    let was: Row[] | undefined, held = 0, both = 0;
    for (const { t, rows } of frames) {
      const name = `to ${to}, ${t - blow}`, man = rows.find(r => r.home === 37), boat = rows.find(r => r.home === to);
      expect(Math.min(man?.gone ?? 1, boat?.gone ?? 1), name).toBeLessThan(0.02);
      if (t > blow && t < blow + 700) { expect(boat, name).toBeUndefined(); held++; }
      // A man waits at the water's edge, and a tank fires from home.
      if (kind !== 'Tank' && man && out(man) < 0.499) expect(boat, name).toBeUndefined();
      if (man && boat) both++;
      if (was) for (const home of [37, to]) expect(Math.abs((rows.find(r => r.home === home)?.gone ?? 1) - (was.find(r => r.home === home)?.gone ?? 1)), name).toBeLessThan(0.25);
      was = rows;
    }
    expect(held).toBeGreaterThan(60);
    expect(both, `${to}`).toBeGreaterThan(5);
    expect(was).toMatchObject([{ home: to, gone: 0 }]);
  }
});

it.each(['Spearman', 'Horseman'])('keeps a %s that does not get ashore in its boat, off the beach, its bow to the enemy before the blow', kind => {
  for (const to of [36, 38, 20, 21, 52, 53]) {
    const { plan, view } = attack(kind, false, [37], 37, to), blow = plan.clashes[0]!.t, a = pt(37), b = pt(to), bow = Math.atan2(a.x - b.x, b.y - a.y);
    expect(span(a, b), `${to}`).toBeCloseTo(HEX, 3);
    let near = 0;
    for (const { t, rows } of fight(plan, view)) {
      expect(rows.map(r => r.home), `${t}`).toEqual([37]);
      near = Math.max(near, span(rows[0]!, a));
      if (Math.abs(t - blow) <= 200) expect(off(rows[0]!.facing, bow), `to ${to}, ${t - blow}`).toBeLessThan(0.05);
    }
    expect(near).toBeGreaterThan(8);
    expect(near + 20).toBeLessThan(HEX / 2 + 3);
  }
});
