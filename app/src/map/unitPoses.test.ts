import { readFileSync } from 'node:fs';
import sizes from '../../../crates/render/unitScale.json';
import { afterEach, expect, it } from 'vitest';
import { aircraftAsUnit } from '../airWing';
import { playedBoard } from './playedBoard';
import { hexAt, hexToPixel } from '../hex';
import type { Event, UnitView } from '../types';
import { buildCombatPlan, DEATH_MS, fallTimes, FLAT_PACE, fxUnits, glideEase, lungeTimes, SOLID_PACE, world, type CombatPlan } from './combatFx';
import { AIR_BEHIND, AIR_BESIDE, AIR_BESIDE_HEADING, BESIDE_AIR, HEX_SIZE, townStack } from './grid';
import { defenderAtContact, type RenderInput } from './render';
import { POSE_WIDTH } from './poseWidth';
import { pieceShape, pieceSpot, restingBadges } from './tableMarks';
import { tableStandIn } from './tableStandIn';
import { contactPlace, unitPoser, type Walk } from './unitPoses';
import { Board } from './view';

const hex = (i: number) => hexAt(i, 16);
const pt = (i: number) => world(hex(i));
const unit = (id: number, kind: string, owner: number, tile: number) =>
  ({ id, kind, owner, pos: hex(tile), hp: 100, military: true }) as unknown as UnitView;

/** The paces a piece is shown at: its own, the quickest a long march gets, and that of a turn which began on the 2D map. */
const PACES = [{ stepMs: SOLID_PACE.step, solid: true }, { stepMs: SOLID_PACE.least, solid: true }, { stepMs: FLAT_PACE.step, solid: false }];
let pace = PACES[0]!;
afterEach(() => { pace = PACES[0]!; });
const atEveryPace = (name: string, test: () => void, timeout?: number) => {
  for (const p of PACES) it(`${name} (${p.stepMs} ms a hex${p.solid ? '' : ', from 2D'})`, () => { pace = p; test(); }, timeout);
};

// Seat 0 thrusts from 33 to 34, shoots from 36 to 38 and fires a cannon from 40 to 42, which falls.
function plan(): CombatPlan {
  const fallen = unit(6, 'Crossbowman', 1, 42);
  const shot = { hit: true, city: false, atCity: false, seed: 1 };
  return { seat: 0, turn: 4, volley: 1500, ...pace, total: 4000,
    shots: [
      { ...shot, kind: 'bolts', shooter: 3, target: 4, from: pt(36), to: pt(38), launch: 0, flight: 440 },
      { ...shot, kind: 'ball', shooter: 5, target: 6, from: pt(40), to: pt(42), launch: 200, flight: 540 },
    ],
    clashes: [{ attacker: 1, defender: 2, from: pt(33), to: pt(34), t: 1700, lunge: true, mounted: false, guns: false, atCity: false, hit: true, seed: 1 }],
    deaths: [{ unit: fallen, t: 740, seed: 1 }], ghosts: new Map([[6, fallen]]),
    captures: [], loots: [], intercepts: [], wallBars: new Map(), breaches: [], moves: new Map(), cueDelay: new Map(), hp: new Map() };
}

function frame(p: CombatPlan, t: number, change: (view: RenderInput['view']) => void = () => {}) {
  const view = {
    width: 16, height: 5, me: 0, turn: 4,
    tiles: Array.from({ length: 80 }, () => ({ visible: true, explored: true, terrain: 'Grassland' })),
    players: [{ id: 0, faction: 'Switzerland', era: 2 }, { id: 1, faction: 'Mongols', era: 2 }],
    cities: [], barbarian_camps: [],
    units: [unit(1, 'Spearman', 0, 33), unit(2, 'Spearman', 1, 34), unit(3, 'Crossbowman', 0, 36),
      unit(4, 'Spearman', 1, 38), unit(5, 'FieldCannon', 0, 40), unit(9, 'Spearman', 1, 60)],
  } as unknown as RenderInput['view'];
  change(view);
  const at = (time: number) => {
    const fx = fxUnits(p, time);
    return { view, cam: { zoom: 2 }, fx: { plan: p, t: time },
      unitPos: fx.pos, unitShift: fx.shift, ghosts: fx.ghosts } as unknown as RenderInput;
  };
  return { ...at(t), at };
}
interface Row { home: number; x: number; y: number; facing: number; turned: number; clip: number; progress: number; total: number; rolled: number; fade: number; gear: { x: number; y: number }; rest: { x: number; y: number }; lean: { x: number; y: number } }
/** One map played through a list of frames: what each unit did on the last one. */
function player() {
  const poser = unitPoser();
  let ids: number[] = [], clock = 0;
  return {
    ids: () => ids,
    show(input: RenderInput, ms = 16) {
      ids = poser.cast(input)?.map(m => m.id) ?? ids;
      const { rows, places, settling } = poser.pose(input, clock += ms);
      const out = new Map<number, Row>(), boats = new Map<number, Row>();
      for (let i = 0; i < rows.length; i += POSE_WIDTH) {
        const [index, home, x, y, facing, turned, clip, progress, total, rolled, fade, gearX, gearY, restX, restY, leanX, leanY] = rows.slice(i, i + POSE_WIDTH);
        // Whoever goes aboard or ashore has a second row for the boat.
        const id = ids[index!]!;
        (out.has(id) ? boats : out).set(id, { home, x, y, facing, turned, clip, progress, total, rolled, fade, gear: { x: gearX, y: gearY }, rest: { x: restX, y: restY }, lean: { x: leanX, y: leanY } } as Row);
      }
      // What flies has no marks.
      expect([...places.keys()]).toEqual([...out.keys()].filter(id => id < 0x80000000));
      return Object.assign(out, { settling, boats, places });
    },
  };
}
const one = (input: RenderInput, id: number) => player().show(input).get(id);
const REST = 0, WALK = 1, STRIKE = 2, HIT = 3, FALL = 4, ADVANCE = 6, CLOSE = 7;

/** Nobody fights: a quiet map, with whoever is walking. */
function quiet(change: (view: RenderInput['view']) => void = () => {}) {
  const { view } = frame(plan(), 0, change);
  return (walk?: Walk & { id: number }, zoom = 2) => {
    const unitPos = new Map<number, { x: number; y: number }>();
    if (walk) {
      const legs = walk.path.length - 1, e = walk.share * legs, i = Math.min(legs - 1, Math.floor(e));
      const a = world(walk.path[i]!), b = world(walk.path[i + 1]!);
      unitPos.set(walk.id, { x: a.x + (b.x - a.x) * (e - i), y: a.y + (b.y - a.y) * (e - i) });
    }
    return { view, cam: { zoom }, unitPos, walks: walk && new Map([[walk.id, walk]]) } as unknown as RenderInput;
  };
}

it('gives every unit a body on every frame of a turn, fighting or not', () => {
  const f = frame(plan(), 0), p = player();
  for (let t = 0; t < 4000; t += 50) {
    const input = f.at(t);
    // Just the units the painted layer draws: the living, and the fallen while their token still shows.
    expect([...p.show(input, 50).keys()].sort()).toEqual([1, 2, 3, 4, 5, 9, ...input.ghosts!.map(g => g.unit.id)].sort());
  }
});

it('keeps each body under a lens, a target picker or an open order, and far out too', () => {
  const input = Object.assign(quiet()(), { lens: 'settle', overlays: { yields: true }, rangedTiles: { valid: [], blocked: [] }, air: {}, place: {} });
  expect(player().show(input).size).toBe(6);
  expect(player().show(quiet()(undefined, 0.3)).size).toBe(6);
});

it('stands wherever this seat sees, on land or water, and nowhere else', () => {
  const water = (tile: number) => (v: RenderInput['view']) => { v.tiles[tile]!.terrain = 'Coast'; };
  expect(one(quiet(water(33))(), 1)).toBeDefined();
  const over = { id: 1, path: [hex(31), hex(32), hex(33)], elapsed: 0.8, share: 0.9 };
  expect(one(quiet(water(32))(over), 1)).toBeDefined();
  expect(one(quiet()(over), 1)).toBeDefined();
  expect(one(quiet(v => { v.tiles[33]!.visible = false; })(), 1)).toBeUndefined();
});

it('keeps siege gear beside its unit and inside the hex, on a march and through a lunge', () => {
  const inside = (row: Row, tile: number) => {
    const mid = world(hex(tile)), x = Math.abs(row.gear.x - mid.x), y = Math.abs(row.gear.y - mid.y);
    expect(x + 8).toBeLessThanOrEqual(HEX_SIZE * Math.sqrt(3) / 2);
    expect(y + 6 + (x + 8) / Math.sqrt(3)).toBeLessThanOrEqual(HEX_SIZE + 0.5);
  };
  const shared = (v: RenderInput['view']) => { v.units.push(unit(10, 'Settler', 0, 33)); };
  const town = (v: RenderInput['view']) => { v.cities.push({ pos: hex(33) } as RenderInput['view']['cities'][number]); };
  for (const change of [() => {}, shared, town, (v: RenderInput['view']) => { shared(v); town(v); }]) {
    for (const [kind, clear] of [['Spearman', 17], ['Horseman', 18.9]] as const) {
      for (const zoom of [0.62, 1.25, 2.4]) {
        const row = one(quiet(v => { change(v); v.units.find(u => u.id === 1)!.kind = kind; })(undefined, zoom), 1)!;
        inside(row, 33);
        // Clear of its own base; a rider who shares a town close up has it at the rim.
        expect(Math.hypot(row.gear.x - row.x, row.gear.y - row.y), `${kind} at ${zoom}`).toBeGreaterThan(clear);
      }
    }
  }
  const still = one(quiet()(), 1)!, path = [hex(33), hex(34)];
  const away = one(quiet()({ id: 1, path, elapsed: 0.45, share: 0.4 }), 1)!;
  expect(away.gear.x - away.x).toBeCloseTo(still.gear.x - still.x, 3);
  const f = frame(plan(), 0), p = player();
  p.show(f.at(1500));
  const lunge = p.show(f.at(1700)).get(1)!;
  expect(lunge.x).not.toBeCloseTo(still.x, 0);
  expect([lunge.gear.x, lunge.gear.y]).toEqual([still.gear.x, still.gear.y]);
  expect([lunge.rest.x, lunge.rest.y]).toEqual([still.x, still.y]);
  expect([away.rest.x, away.rest.y]).toEqual([away.x, away.y]);
});

it('adds nobody from a fight another seat saw', () => {
  const p = player();
  p.show(frame(plan(), 0).at(0));
  expect(p.ids()).toContain(6);
  p.show(frame({ ...plan(), seat: 1 }, 0).at(0));
  expect(p.ids()).not.toContain(6);
});

it('stands the selected aircraft at its city, and takes it away when it flies its strike or another is picked', () => {
  const based = (view: RenderInput['view']) => {
    Object.assign(view, { units: [unit(1, 'Spearman', 0, 33)], cities: [{ id: 70, pos: hex(50), owner: 0 }],
      aircraft: [{ id: 7, kind: 'Bomber', owner: 0, city: 70, hp: 100 }, { id: 8, kind: 'Fighter', owner: 0, city: 70, hp: 100 }] });
  };
  const { view, cam } = frame(plan(), 0, based);
  const input = (selectedAir: number | null, fx?: RenderInput['fx']) => ({ view, cam, fx, selectedAir, unitPos: new Map() }) as unknown as RenderInput;
  const p = player();
  p.show(input(null));
  expect(p.ids()).toEqual([1]);
  const stood = p.show(input(7)).get(7)!;
  expect(p.ids()).toEqual([1, 7]);
  expect([stood.home, stood.clip]).toEqual([50, REST]);
  p.show(input(8));
  expect(p.ids()).toEqual([1, 8]);
  p.show(input(7));
  const strike = plan();
  strike.shots = [{ ...strike.shots[0]!, kind: 'bombs', craft: 'Bomber', shooter: 7 }];
  const flying = { plan: strike, t: strike.shots[0]!.launch } as RenderInput['fx'];
  p.show(input(7, flying));
  expect(p.ids()).not.toContain(7);
});

it('gives the selected aircraft a place clear of whoever is in its city, at every zoom, and leaves it the middle when nobody is', () => {
  const places = (zoom: number, ...others: UnitView[]) => {
    const { view, cam } = frame(plan(), 0, v => Object.assign(v, { units: others, cities: [{ id: 70, pos: hex(50), owner: 0 }], aircraft: [{ id: 7, kind: 'Bomber', owner: 0, city: 70, hp: 100 }] }));
    const p = player(), rows = p.show({ view, cam: { ...cam, zoom }, selectedAir: 7, unitPos: new Map() } as unknown as RenderInput);
    if (others.length === 1) {
      expect(rows.get(7)!.facing).toBeCloseTo(AIR_BESIDE_HEADING);
      expect(rows.get(7)!.turned).toBe(1);
    }
    const at = [7, ...others.map(u => u.id)].map(id => ({ x: rows.get(id)!.x - pt(50).x, y: rows.get(id)!.y - pt(50).y }));
    // Its badge keeps to where it stands, so the town's plate can fade over both.
    const c = { ...pt(50), zoom, table: { lean: 50, turn: 0, board: new Board(tableStandIn(16, 5, 0)) } }, plane = aircraftAsUnit(view.aircraft![0]!, view.cities[0]!);
    const boxes = restingBadges(view, c, 1000, 600, new Map(), new Map(others.length ? [[`${hex(50).q},${hex(50).r}`, { sorted: others }] as const] : []), plane);
    expect(boxes.map(b => b.id)).toEqual([...others.map(u => u.id), 7]);
    [...others.map(u => u.id), 7].forEach((id, i) => {
      const { badge } = pieceSpot(c, 1000, 600, rows.get(id)!, pieceShape(view, id === 7 ? plane : others[i]!, undefined));
      expect(boxes[i]!.badge.x + boxes[i]!.badge.w / 2, `${id}`).toBeGreaterThan(badge.x - 12);
      expect(boxes[i]!.badge.x + boxes[i]!.badge.w / 2, `${id}`).toBeLessThan(badge.x + 12);
      expect(boxes[i]!.badge.y).toBeLessThan(badge.y);
      expect(boxes[i]!.badge.y + boxes[i]!.badge.h).toBeGreaterThan(badge.y);
    });
    return at.map(({ x, y }) => [Math.round(x * 100) / 100 + 0, Math.round(y * 100) / 100 + 0]);
  };
  const gun = unit(1, 'FieldCannon', 0, 50), settler = { ...unit(2, 'Settler', 0, 50), military: false };
  const at = (i: number) => Object.values(townStack(i)).map(n => Math.round(n * 100) / 100);
  for (const zoom of [0.8, 1.25, 4.8]) {
    expect(places(zoom)).toEqual([[0, 0]]);
    expect(places(zoom, gun)).toEqual([at(AIR_BESIDE), at(BESIDE_AIR)]);
    expect(places(zoom, gun, settler)).toEqual([at(AIR_BEHIND), at(0), at(1)]);
  }
});

it('slides the aircraft between town places when a Settler joins or leaves the garrison', () => {
  const { view, cam } = frame(plan(), 0, v => Object.assign(v, { cities: [{ id: 70, pos: hex(50), owner: 0 }], aircraft: [{ id: 7, kind: 'Bomber', owner: 0, city: 70, hp: 100 }] }));
  const tank = unit(1, 'Tank', 0, 50), settler = { ...unit(2, 'Settler', 0, 50), military: false };
  const input = (units: UnitView[]) => ({ view: { ...view, units }, cam, selectedAir: 7, unitPos: new Map() }) as unknown as RenderInput;
  const p = player(), alone = input([tank]), together = input([tank, settler]);
  let last = p.show(alone).get(7)!;
  for (const next of [together, alone]) {
    for (let i = 0; i < 50; i++) {
      const row = p.show(next).get(7)!;
      expect(Math.hypot(row.x - last.x, row.y - last.y)).toBeLessThan(9);
      expect(Math.abs(row.turned - last.turned)).toBeLessThan(0.3);
      last = row;
    }
    const target = townStack(next === together ? AIR_BEHIND : AIR_BESIDE);
    expect(last.x - pt(50).x).toBeCloseTo(target.x);
    expect(last.y - pt(50).y).toBeCloseTo(target.y);
  }
});

it('adds nobody from a fight of another turn', () => {
  const p = player();
  p.show(frame({ ...plan(), turn: 3 }, 0).at(0));
  expect(p.ids()).not.toContain(6);
});

it('holds the crossbow rail through the volley and finishes the one second strike on time', () => {
  const f = frame(plan(), 0);
  for (const [ms, fraction] of [[0, 0.35], [1000 / 60, 22 / 60], [117, 22 / 60], [200, 22 / 60], [400, 0.64815], [649, 0.99859]] as const) {
    const row = one(f.at(ms), 3)!;
    expect(row.clip).toBe(STRIKE);
    expect(row.progress).toBeCloseTo(fraction, 5);
  }
  expect(one(f.at(651), 3)!.clip).toBe(REST);
});

it('lands every blow on the painted clock at the painted position', () => {
  const f = frame(plan(), 0), contact = Math.fround(0.35);
  for (const [id, t] of [[1, 1700], [3, 0], [5, 200]] as const) {
    const row = one(f.at(t), id)!;
    expect([row.clip, row.progress]).toEqual([STRIKE, contact]);
  }
  const input = f.at(1700), spear = one(input, 1)!, shift = input.unitShift!.get(1)!;
  expect(shift.x).toBeGreaterThan(20);
  expect(spear.x).toBeCloseTo(pt(33).x + shift.x, 3);
  expect(spear.y).toBeCloseTo(pt(33).y + shift.y, 3);
  expect(spear.home).toBe(33);
  // Struck as the bolt arrives, not as it leaves. Before that he only turns to face it.
  expect(one(f.at(200), 4)!.clip).toBe(REST);
  expect([300, 440, 750].map(t => { const row = one(f.at(t), 4)!; return [row.clip, row.progress]; })).toEqual([[HIT, 0], [HIT, 0], [HIT, 0.5]]);
});

it('lets a rider go over toward the player, whichever way the table is turned, and never changes the side as he falls', () => {
  const f = frame(plan(), 0), seen = (t: number, turn: number) => { const input = f.at(t); return { ...input, cam: { ...input.cam, table: { lean: 50, turn } } } as RenderInput; };
  // Shot from the west, he faces west. His left is toward the player, until the table is turned right round.
  for (const [turn, left] of [[0, 1], [60, 1], [180, 0], [-130, 3]] as const) {
    const p = player();
    p.show(seen(700, turn));
    expect(p.show(seen(760, turn)).get(6)!.total, `turned ${turn}`).toBe(left);
    expect(p.show(seen(900, turn + 180)).get(6)!.total, `turned ${turn}, then round`).toBe(left);
  }
});

it.each(['Horseman', 'Cavalry', 'Cuirassier', 'Cataphract'])('says which way the %s faced on the screen as he fell', (kind) => {
  const ways = { E: 0, SE: 60, SW: 120, W: 180, NW: 240, NE: 300 };
  for (const turn of [0, 60, -120]) expect(Object.fromEntries(Object.entries(ways).map(([name, way]) => {
    // Whoever kills him stands where he faces.
    const p = plan(), shot = p.shots[1]!, at = (way + turn) * Math.PI / 180;
    p.deaths[0]!.unit.kind = kind as UnitView['kind'];
    shot.from = { x: shot.to.x + 80 * Math.cos(at), y: shot.to.y + 80 * Math.sin(at) };
    const input = frame(p, 760);
    return [name, one({ ...input, cam: { ...input.cam, table: { lean: 50, turn } } } as unknown as RenderInput, 6)!.total];
  })), `table turned ${turn}`).toEqual({ E: 0, SE: 0, SW: 1, W: 1, NW: 2, NE: 3 });
});

atEveryPace('drops the fallen when their blow lands, lets them lie, and fades them and their banner together', () => {
  const f = frame(plan(), 0), { lies, gone } = fallTimes(pace), banner = (t: number) => f.at(t).ghosts!.find(g => g.unit.id === 6)!.alpha;
  expect(one(f.at(739), 6)!.clip).not.toBe(FALL);
  const half = one(f.at(740 + DEATH_MS / 2), 6)!;
  expect([half.clip, half.progress, half.fade]).toEqual([FALL, 0.5, 0]);
  expect(one(f.at(740 + lies), 6)!.fade).toBe(0);
  expect(one(f.at(740 + gone * 0.98), 6)!.fade).toBeGreaterThan(0.8);
  expect(one(f.at(740 + gone), 6)).toBeUndefined();
  if (!pace.solid) return;
  // No full banner stands over a body, and none outlasts it.
  expect(lies).toBeGreaterThanOrEqual(DEATH_MS);
  expect(banner(741)).toBe(1);
  expect(banner(740 + 500)).toBeCloseTo(0.5);
  for (let t = 740 + lies; t < 740 + gone; t += 20) expect(banner(t)).toBeCloseTo((1 - one(f.at(t), 6)!.fade) / 2, 5);
});

/** Seat 0's man at 33 charges 34, kills the one there and steps in, on the clock planFor gives a turn of one round. */
function duel(rounds = 1): CombatPlan {
  const ms = pace.stepMs, t0 = 1700 - ms / 2;
  const step = { t0, t1: t0 + ms * 0.94, path: [pt(33), pt(34)], from: pt(33), to: pt(34) };
  const on = { t0: t0 + ms, t1: t0 + ms * 1.94, path: [pt(34), pt(35)], from: pt(34), to: pt(35) };
  const fallen = unit(2, 'Spearman', 1, 34);
  return { ...plan(), shots: [], clashes: [{ ...plan().clashes[0]!, lunge: false, ...(pace.solid && { walksIn: true as const }) }], deaths: [{ unit: fallen, t: 1700, seed: 1, atContact: pace.solid ? true : undefined }],
    ghosts: new Map([[2, fallen]]), moves: new Map([[1, rounds > 1 ? [step, on] : [step]]]) };
}
const killed = (tile: number) => (v: RenderInput['view']) => { v.units = v.units.filter(u => u.id !== 2); v.units[0] = unit(1, 'Spearman', 0, tile); };

atEveryPace('never brings a movement back, or turns anyone twice, from the first frame of an attack to the last', () => {
  // Every phase the refreshes can fall on, at 60 and at 120 a second.
  for (const [ms, first] of [0, 4, 8, 12, 16].flatMap(d => [[1000 / 60, d], [1000 / 120, d]] as const)) {
    const f = frame(duel(), 0, killed(34)), p = player(), seen = new Map<number, string[]>();
    for (let t = 1000 + first; t < 3450; t += ms) for (const [id, row] of p.show(f.at(t), ms)) {
      if (id > 2) continue;
      const side = row.clip === REST ? '' : row.facing.toFixed(2), last = seen.get(id) ?? [], now = `${row.clip} ${side}`;
      if (last.at(-1) !== now) seen.set(id, [...last, now]);
    }
    const [east, west] = [-Math.PI / 2, Math.PI / 2].map(a => a.toFixed(2));
    expect(seen.get(1)).toEqual([`${REST} `, `${STRIKE} ${east}`, `${pace.solid ? ADVANCE : WALK} ${east}`, `${REST} `]);
    expect(seen.get(2)).toEqual([`${REST} `, `${HIT} ${west}`, `${FALL} ${west}`]);
  }
});

it('lands a whole step at the edge while a body blocks the last half hex', () => {
  const f = frame({ ...duel(), clashes: [] }, 0, killed(34));
  for (const t of [1800, 2000, 2150]) {
    const row = one(f.at(t), 1)!;
    expect([row.clip, row.progress, row.total]).toEqual([WALK, 1, 2]);
  }
});

atEveryPace('lets the winner wait at the edge until the fallen one is down, and step in as he fades, within the same time', () => {
  const f = frame(duel(), 0, killed(34)), p = player(), hexes = pt(34).x - pt(33).x;
  // The winner of a melee on the 3D map takes longer over it than anyone else who steps in.
  const { enter } = fallTimes(pace), entered = pace.solid ? 1438 : fallTimes(pace).entered;
  let last = pt(33).x;
  for (let t = 1500; t <= 1700 + entered + 100; t += 1000 / 60) {
    const rows = p.show(f.at(t), 1000 / 60), winner = rows.get(1)!, body = rows.get(2);
    if (t <= 1700 + enter) expect(pt(34).x - winner.x).toBeGreaterThan(hexes * 0.49);
    // He is not over it while most of it shows.
    if (body && body.fade < 0.5) expect(pt(34).x - winner.x).toBeGreaterThan(hexes * 0.24);
    expect(winner.x).toBeGreaterThan(last - 1e-3);
    expect(winner.x - last).toBeLessThan(hexes / 8);
    last = winner.x;
  }
  expect(last).toBeCloseTo(pt(34).x, 3);
  expect(1700 + entered).toBeLessThan(duel().total);
  // With another step to make in the next round he can't wait.
  const on = frame(duel(2), 0, killed(35));
  expect(one(on.at(1700 + pace.stepMs * 0.46), 1)!.x).toBeCloseTo(pt(34).x, 3);
});

atEveryPace('finishes the footfall on the combat clock even if frames are skipped', () => {
  const path = [pt(32), pt(33)], t0 = 100, span = pace.stepMs * 0.94;
  const step = { t0, t1: t0 + span, from: path[0]!, to: path[1]!, path };
  const f = frame({ ...plan(), clashes: [], moves: new Map([[1, [step]]]) }, 0);
  for (const fraction of [0, 0.25, 0.9, 1]) {
    const row = one(f.at(t0 + fraction * span), 1)!;
    expect([row.clip, row.total]).toEqual([WALK, 1]);
    expect(row.progress).toBeCloseTo(fraction);
  }
  expect(one(f.at(step.t1 + 1), 1)!.clip).toBe(REST);
});

it('walks a bent road without a jump in place, heading or wheels, and turns back only once it is there', () => {
  // A modelled body turns through every heading. A painted one shows its next side at once.
  const path = [hex(35), hex(34), hex(49), hex(33)], p = player(), at = quiet(v => { v.units[0] = unit(1, 'HunterKiller', 0, 33); });
  let last = p.show(at()).get(1)!;
  const seen: Row[] = [];
  for (let k = 0; k <= 120; k++) {
    const e = k / 120;
    seen.push(p.show(at({ id: 1, path, elapsed: e, share: e < 0.5 ? 2 * e * e : 1 - 2 * (1 - e) ** 2 })).get(1)!);
  }
  // The turn is over: the same frames the map draws after a walk.
  for (let k = 0; k < 60; k++) seen.push(p.show(at()).get(1)!);
  last = seen[0]!;
  for (const row of seen.slice(1)) {
    expect(Math.hypot(row.x - last.x, row.y - last.y)).toBeLessThan(5);
    expect(Math.abs(row.turned - last.turned)).toBeLessThan(0.15);
    if (last.turned > 0.1 && row.turned > 0.1) expect(Math.abs(Math.sin((row.facing - last.facing) / 2))).toBeLessThan(0.2);
    expect(row.rolled).toBeGreaterThanOrEqual(last.rolled);
    if (row.clip === WALK) expect(row.progress).toBeLessThanOrEqual(row.total);
    last = row;
  }
  // One step per hex, without the base's quadratic ease or a reset at the bend.
  for (const k of [1, 20, 40, 60, 80, 119]) {
    expect(seen[k]!.progress).toBeCloseTo(k / 40);
    expect(seen[k]!.total).toBe(3);
  }
  expect(seen[110]!.turned).toBe(1);
  expect([last.clip, last.turned]).toEqual([REST, 0]);
  // Its wheels have covered the ground its own low view shows, and stay where they stopped.
  expect(last.rolled).toBeGreaterThan(3 * HEX_SIZE * Math.sqrt(3) * 0.95);
  expect(p.show(at()).settling).toBe(false);
});

it('leaves its place in a town to the board, and stands beside its partner exactly where the painted tokens do', () => {
  const town = quiet(v => { v.cities.push({ id: 1, pos: hex(33) } as never); });
  expect(one(town(), 1)!.y).toBeCloseTo(pt(33).y, 3);
  const pair = quiet(v => { v.units.push(unit(20, 'Settler', 0, 33)); v.units.at(-1)!.military = false; });
  const rows = player().show(pair());
  const centre = hexToPixel(hex(33), HEX_SIZE);
  expect(rows.get(1)!.x - centre.x).toBeCloseTo(16.704, 3);
  expect(rows.get(20)!.x - centre.x).toBeCloseTo(-16.704, 3);
  // In a town, at the same two places however far out the view is.
  for (const zoom of [0.12, 0.28, 1, 2.4]) {
    const both = player().show(quiet(v => { v.units.push(unit(20, 'Settler', 0, 33)); v.units.at(-1)!.military = false; v.cities.push({ id: 1, pos: hex(33) } as never); })(undefined, zoom));
    [1, 20].forEach((id, i) => { expect(both.get(id)!.x - centre.x).toBeCloseTo(townStack(i).x, 3); expect(both.get(id)!.y - centre.y).toBeCloseTo(townStack(i).y, 3); });
  }
});

it('steps from the open hex into its place instead of jumping there', () => {
  const at = quiet(v => { v.units.push(unit(20, 'Archer', 0, 33)); }), p = player();
  const arrived = p.show(at({ id: 1, path: [hex(32), hex(33)], elapsed: 1, share: 1 })).get(1)!;
  const next = p.show(at()), row = next.get(1)!;
  expect(Math.abs(row.x - arrived.x)).toBeLessThan(3);
  expect(next.settling).toBe(true);
  let end = next;
  for (let k = 0; k < 60; k++) end = p.show(at());
  expect(end.settling).toBe(false);
  expect(end.get(1)!.x - pt(33).x).toBeCloseTo(16.7, 2);
});

it('holds still when the player asked for less motion', () => {
  const p = player(), still = (input: RenderInput) => Object.assign(input, { reducedMotion: true });
  const at = quiet(v => { v.units.push(unit(20, 'Archer', 0, 33)); });
  p.show(still(at({ id: 1, path: [hex(32), hex(33)], elapsed: 1, share: 1 })));
  const after = p.show(still(at()));
  expect(after.settling).toBe(false);
  expect(after.get(1)!.turned).toBe(0);
});

it('takes a single hit from either side, braces and recovers on the original clock', () => {
  for (const [kind, faction, weight] of [
    ['Spearman', 'Rome', 1], ['Archer', 'Rome', 1], ['Horseman', 'Rome', 0.85],
    ['Knight', 'India', 0.65], ['Knight', 'Rome', 0.85], ['FieldCannon', 'Rome', 0.75],
    ['Artillery', 'Rome', 0.75], ['Howitzer', 'Rome', 0.75], ['HunterKiller', 'Rome', 0.75], ['CombatDrone', 'Rome', 0.65],
  ] as const) for (const side of [-1, 1]) for (const ranged of [false, true]) {
    const p = plan(), tile = ranged ? 38 : 34, id = ranged ? 4 : 2, at = ranged ? 440 : 1700;
    p.shots[0]!.kind = 'arrows';
    p.shots[0]!.from = pt(38 - side * 2);
    p.clashes[0]!.from = pt(34 - side);
    const f = frame(p, 0, v => {
      v.players[1]!.faction = faction;
      v.units[id - 1] = unit(id, kind, 1, tile);
    });
    const row = (dt: number) => one(f.at(at + dt), id)!;
    const back = (dt: number) => side * (row(dt).x - pt(tile).x);
    const peak = (ranged ? 5 : 8) * weight;
    for (const dt of [-1, 0, 620]) {
      expect(back(dt)).toBeCloseTo(0, 3);
      expect(row(dt).lean.x).toBe(0);
    }
    // Count the whole displacement, including the shift shared with the painted map.
    let last = 0;
    for (let dt = 10; dt <= 620; dt += 10) {
      const now = back(dt);
      expect(dt <= 100 ? now >= last - 0.001 : now <= last + 0.001).toBe(true);
      expect(now).toBeGreaterThan(-0.001);
      last = now;
    }
    expect(back(100)).toBeCloseTo(peak, 3);
    expect(back(160)).toBeCloseTo(peak, 3);
    expect(side * row(70).lean.x).toBeGreaterThan(0.17 * weight);
    expect(side * row(400).lean.x).toBeLessThan(0);
    expect([row(100).clip, row(100).fade, row(620).clip]).toEqual([HIT, 0, REST]);
  }
});

it('keeps the short flinch, lighter shove and small rock of tracked and wheeled vehicles on land', () => {
  for (const kind of ['EarlyTank', 'Tank', 'MainBattleTank', 'AutonomousArmour', 'MechanisedInfantry', 'RocketArtillery']) {
    const f = frame(plan(), 0, v => { v.units[3] = unit(4, kind, 1, 38); });
    // The bolt lands at 440. Measure the 3D shove on top of the flinch already in the shared position.
    const shove = (dt: number) => {
      const input = f.at(440 + dt);
      return one(input, 4)!.x - pt(38).x - (input.unitShift!.get(4)?.x ?? 0);
    };
    expect(shove(30)).toBeCloseTo(0.675, 3);
    expect(shove(60)).toBeCloseTo(0.9, 3);
    expect(shove(310)).toBeCloseTo(0.45, 3);
    expect(shove(560)).toBeCloseTo(0, 3);
    expect(one(f.at(510), 4)!.lean.x).toBeCloseTo(0.0325, 5);
    expect(one(f.at(1040), 4)!.lean.x).toBe(0);
  }
  const ship = frame(plan(), 540, v => { v.units[3] = unit(4, 'Tank', 1, 38); v.tiles[38]!.terrain = 'Coast'; });
  expect(one(ship, 4)!.x - pt(38).x).toBeCloseTo(6 * 0.65, 3);
});

it('limits the whole shove in a volley, and gives less ground beside a partner or at a town', () => {
  const pair = frame(plan(), 0, v => { v.units.push(unit(8, 'Settler', 1, 38)); }), gate = frame(plan(), 0, v => { v.cities = [{ id: 1, pos: hex(38) }] as never; });
  for (const p of [pair, gate]) expect(one(p.at(540), 4)!.x - one(p.at(439), 4)!.x).toBeCloseTo(6 * 0.35, 3);
  const crowd = frame({ ...plan(), shots: Array.from({ length: 9 }, () => plan().shots[0]!) }, 0);
  expect(one(crowd.at(540), 4)!.x - pt(38).x).toBeCloseTo(9, 3);
  expect(one(crowd.at(540), 4)!.lean.x).toBeCloseTo(0.3, 5);
});

it('keeps the shove and lean without a shudder when a fatal shot starts a fall', () => {
  for (const [kind, shove, lean] of [['FieldCannon', 9, 0.234], ['Archer', 5, 0.174]] as const) {
    const after = frame(plan(), 0, v => { v.units[4] = unit(5, kind, 0, 40); }).view;
    const before = { ...after, units: [...after.units, unit(6, 'Spearman', 1, 42)] };
    const events: Event[] = [
      { type: 'Battle', attacker: 5, attacker_owner: 0, attacker_at: hex(40), at: hex(42), ranged: true, meeting: false,
        defender: { kind: 'Unit', unit: 6, owner: 1, unit_kind: 'Spearman' }, damage_to_attacker: 0, damage_to_defender: 100,
        attacker_hp_after: 100, defender_hp_after: 0, attacker_roll: 0, defender_roll: 0,
        attacker_strength: { total: 40, parts: [] }, defender_strength: { total: 20, parts: [] } },
      { type: 'UnitDestroyed', unit: 6, owner: 1, unit_kind: 'Spearman', at: hex(42) },
    ];
    const p = buildCombatPlan(events, before, after, { pace: SOLID_PACE, queue: true })!;
    const shot = p.shots[0]!, impact = shot.launch + shot.flight;
    expect(p.deaths[0]!.t).toBe(impact + 60);
    const f = frame(p, 0, v => { v.units = after.units; });
    for (const dt of [100, 120, 140, 160]) {
      const row = one(f.at(impact + dt), 6)!;
      expect(row.clip).toBe(FALL);
      expect(row.progress).toBeCloseTo((dt - 60) / DEATH_MS);
      expect(row.x - pt(42).x).toBeCloseTo(shove, 3);
      if (dt === 100) expect(row.lean.x).toBeCloseTo(lean, 5);
    }
  }
});

it('hurries the winner over the last half hex when he marches on soon', () => {
  const p = duel(), next = 1700 + 900, path = [pt(34), pt(35)];
  p.moves.get(1)!.push({ t0: next, t1: next + 470, path, from: path[0]!, to: path[1]! });
  const f = frame(p, 0, killed(35));
  expect(pt(34).x - one(f.at(1700 + 590), 1)!.x).toBeGreaterThan((pt(34).x - pt(33).x) * 0.49);
  expect(one(f.at(next), 1)!.x).toBeCloseTo(pt(34).x, 3);
});

it('has as much room for a shove as there was where the blow landed, wherever the unit goes or came from', () => {
  // The bolt lands at 440. The one struck walks before or after it, and one of the two hexes is a town or holds a partner.
  const off = (from: number, to: number, t0: number, change: (v: RenderInput['view']) => void) => {
    const step = { t0, t1: t0 + 200, path: [pt(from), pt(to)], from: pt(from), to: pt(to) }, p = { ...plan(), moves: new Map([[4, [step]]]) };
    // Against the same turn with a bolt that does nothing.
    const x = (hit: boolean) => {
      const input = frame({ ...p, shots: p.shots.map(s => ({ ...s, hit })) }, 540, v => { v.units[3] = unit(4, 'Spearman', 1, to); change(v); });
      return one(input, 4)!.x;
    };
    return x(true) - x(false);
  };
  const town = (tile: number) => (v: RenderInput['view']) => { v.cities = [{ id: 1, pos: hex(tile) }] as never; };
  const partner = (tile: number, owner = 1) => (v: RenderInput['view']) => { v.units.push(unit(8, 'Settler', owner, tile)); };
  for (const crowd of [town, partner]) {
    expect(off(38, 39, 480, crowd(38))).toBeCloseTo(6 * 0.35, 1);
    expect(off(38, 39, 480, crowd(39))).toBeCloseTo(6, 1);
    expect(off(37, 38, 100, crowd(38))).toBeCloseTo(6 * 0.35, 1);
    expect(off(37, 38, 100, crowd(37))).toBeCloseTo(6, 1);
  }
  // An enemy who steps in as he strikes is no partner.
  expect(off(38, 39, 480, partner(38, 0))).toBeCloseTo(6, 1);
});

/** Seat 0's man at 33 attacks `to` beside a partner in his hex, in a lunge or in a step that takes the hex. `partner` is the other's number: a lower one stands on the right. */
function attack(to: number, partner: number, charge: boolean, zoom = 1.25) {
  const t = 1700, t0 = t - pace.stepMs / 2, step = { t0, t1: t0 + pace.stepMs * 0.94, path: [pt(33), pt(to)], from: pt(33), to: pt(to) };
  const p = { ...plan(), shots: [], deaths: [], ghosts: new Map(), moves: new Map(charge ? [[5, [step]]] : []),
    clashes: [{ ...plan().clashes[0]!, attacker: 5, defender: null, from: pt(33), to: pt(to), lunge: !charge }] } as CombatPlan;
  const f = frame(p, 0, v => { v.units = [unit(5, 'Musketman', 0, charge ? to : 33), unit(partner, 'Infantry', 0, 33)]; });
  return (time: number) => Object.assign(f.at(time), { cam: { zoom } });
}

atEveryPace('lets a partner stand aside as a unit attacks out of the hex they share, and never outside that hex', () => {
  // Every side of the hex, from either of the two places.
  for (const to of [32, 34, 16, 17, 48, 49]) for (const partner of [1, 9]) for (const charge of [false, true]) for (const zoom of [0.62, 1.25, 2.4]) {
    const at = attack(to, partner, charge, zoom), p = player(), what = `to ${to} past ${partner}, ${charge ? 'charge' : 'lunge'} at ${zoom}`;
    let last: Row | undefined;
    for (let t = 1000; t < 3100; t += 1000 / 60) {
      const rows = p.show(at(t), 1000 / 60), a = rows.get(5)!, b = rows.get(partner)!;
      // Their stones are 21.7 across together. They may brush, but no figure goes through the other.
      expect(Math.hypot(a.x - b.x, a.y - b.y), `${what}, ${t} ms`).toBeGreaterThan(15);
      const x = Math.abs(b.x - pt(33).x), y = Math.abs(b.y - pt(33).y);
      expect(x, what).toBeLessThan(HEX_SIZE * Math.sqrt(3) / 2 - 4);
      expect(y + x / Math.sqrt(3), what).toBeLessThan(HEX_SIZE - 4);
      // At the blow the one who lunges is ahead of him, so that no figure hides the fight.
      if (!charge && Math.abs(t - 1700) < 9) expect(((a.x - b.x) * (pt(to).x - pt(33).x) + (a.y - b.y) * (pt(to).y - pt(33).y)) / (HEX_SIZE * Math.sqrt(3)), what).toBeGreaterThan(12);
      if (last) expect(Math.hypot(b.x - last.x, b.y - last.y), `${what}, partner's pace at ${t}`).toBeLessThan(4);
      last = b;
    }
    // Back in his place, or in the middle once he has the hex to himself.
    expect(Math.hypot(last!.x - pt(33).x, last!.y - pt(33).y)).toBeCloseTo(charge ? 0 : Math.hypot(16.704, 4.32), 1);
  }
});

atEveryPace('leaves the board to make way before a small town, and tells a lunge from a place', () => {
  for (const to of [32, 34, 16, 17, 48, 49]) {
    const at = attack(to, 9, false, 1), p = player();
    let far = 0;
    for (let t = 1000; t < 2900; t += 1000 / 60) {
      const input = at(t);
      input.view.cities.push({ id: 1, pos: hex(33), visible: true, population: 2 } as never);
      const rows = p.show(input, 1000 / 60);
      [5, 9].forEach((id, i) => { expect(rows.get(id)!.rest.x - pt(33).x).toBeCloseTo(townStack(i).x, 3); expect(rows.get(id)!.rest.y - pt(33).y).toBeCloseTo(townStack(i).y, 3); });
      const { x, y, rest } = rows.get(5)!;
      far = Math.max(far, Math.hypot(x - rest.x, y - rest.y));
    }
    expect(far).toBeGreaterThan(20);
  }
});

it('stands two in one hex beside each other until one of them sets off', () => {
  const rows = player().show(attack(34, 9, true)(1000));
  expect(rows.get(5)!.x - rows.get(9)!.x).toBeCloseTo(2 * 18 * 1.16 / 1.25, 3);
});

/** What everyone does over a turn, and where a unit's place is from the middle of its hex. */
function played(p: CombatPlan, units: UnitView[], from: number, to: number, teams = [0, 1], zoom = 1.25) {
  const f = frame(p, 0, v => { v.units = units; v.players = teams.map((team, id) => ({ id, team, faction: 'Rome', era: 2 })) as never; }), run = player();
  const seen: { t: number; rows: Map<number, Row> }[] = [];
  for (let t = from; t < to; t += 1000 / 60) seen.push({ t, rows: run.show(Object.assign(f.at(t), { cam: { zoom } }), 1000 / 60) });
  return seen;
}
const settler = (id: number, owner: number, tile: number) => Object.assign(unit(id, 'Settler', owner, tile), { military: false });
const bare = (over: Partial<CombatPlan>): CombatPlan => ({ ...plan(), shots: [], clashes: [], deaths: [], ghosts: new Map(), ...over });
const apart = (a: Row, b: Row) => Math.hypot(a.x - b.x, a.y - b.y);
const glide = (tiles: number[], t0: number) => ({ t0, t1: t0 + pace.stepMs * (tiles.length - 1.06), path: tiles.map(pt), from: pt(tiles[0]!), to: pt(tiles.at(-1)!) });

it('lets a teammate\'s unit stand aside like one of your own', () => {
  for (const charge of [false, true]) {
    const t0 = 1560, clash = { ...plan().clashes[0]!, attacker: 5, defender: null, from: pt(33), to: pt(32), lunge: !charge };
    const p = bare({ clashes: [clash], moves: new Map(charge ? [[5, [glide([33, 32], t0)]]] : []) });
    const units = [unit(5, 'Musketman', 0, charge ? 32 : 33), settler(9, 2, 33)], seen = played(p, units, 1000, 2900, [0, 1, 0]);
    for (const { t, rows } of seen) expect(apart(rows.get(5)!, rows.get(9)!), `${charge} at ${t}`).toBeGreaterThan(15);
    // Exactly as beside his own, and nobody makes way for an enemy.
    expect(seen).toEqual(played(p, [units[0]!, settler(9, 0, 33)], 1000, 2900));
    const foe = played(p, units, 1000, 2900, [0, 1, 1]).filter(s => s.t > 1600 && s.t < 1750).map(s => s.rows.get(9)!);
    for (const row of foe) if (!charge) expect(apart(row, foe[0]!)).toBe(0);
  }
});

it('gives a teammate\'s unit in the hex as little room for a shove as one of your own', () => {
  const x = (hit: boolean, owner: number) => {
    const p = { ...plan(), shots: plan().shots.map(s => ({ ...s, hit })) }, input = frame(p, 540, v => { v.units.push(settler(8, owner, 38)); v.players = [0, 1, 1].map((team, id) => ({ id, team, faction: 'Rome', era: 2 })) as never; });
    return one(input, 4)!.x;
  };
  expect(x(true, 2) - x(false, 2)).toBeCloseTo(6 * 0.35, 1);
});

it('keeps two who share a hex in their own places while others walk through it', () => {
  // The lower number and the higher, one alone and two at once.
  for (const walkers of [[1], [30], [1, 30]]) {
    const p = bare({ moves: new Map(walkers.map((id, i) => [id, [glide(i ? [49, 33, 17] : [32, 33, 34], 1500)]])) });
    const seen = played(p, [...walkers.map((id, i) => unit(id, 'Musketman', 0, i ? 17 : 34)), unit(5, 'Infantry', 0, 33), settler(9, 0, 33)], 1000, 2900), first = seen[0]!.rows;
    for (const { t, rows } of seen) for (const id of [5, 9]) expect(apart(rows.get(id)!, first.get(id)!), `${id} past ${walkers} at ${t}`).toBeLessThan(0.01);
    expect(apart(first.get(5)!, first.get(9)!)).toBeGreaterThan(30);
  }
});

atEveryPace('makes way in both places for one who attacks as he walks through', () => {
  for (const id of [1, 30]) for (const to of [32, 34, 16, 17, 48, 49]) {
    const blow = 1500 + 1.5 * pace.stepMs, p = bare({ moves: new Map([[id, [glide([to === 34 ? 32 : 34, 33], 1500)]]]), clashes: [{ ...plan().clashes[0]!, attacker: id, defender: null, from: pt(33), to: pt(to), t: blow, lunge: true }] });
    // He ends his move elsewhere, but the blow is struck from between the two.
    const seen = played(p, [unit(id, 'Musketman', 0, 33), unit(5, 'Infantry', 0, 33), settler(9, 0, 33)], 1000, blow + 10);
    let last: Map<number, Row> | undefined;
    for (const { t, rows } of seen) {
      for (const r of [5, 9]) if (last) expect(apart(rows.get(r)!, last.get(r)!), `${r}, blow to ${to} at ${t}`).toBeLessThan(5);
      last = rows;
    }
  }
});

it('slides a lone unit to its place and back as others come through, and never jumps it', () => {
  const p = bare({ moves: new Map([[1, [glide([32, 33, 34], 1500)]], [30, [glide([49, 33, 17], 1780)]]]) });
  for (const alone of [unit(5, 'Infantry', 0, 33), settler(9, 0, 33)]) {
    let last: Row | undefined;
    for (const { t, rows } of played(p, [unit(1, 'Musketman', 0, 34), unit(30, 'Musketman', 0, 17), alone], 1000, 3400)) {
      const row = rows.get(alone.id)!;
      if (last) expect(apart(row, last), `at ${t}`).toBeLessThan(4);
      last = row;
    }
    expect(last!.x).toBeCloseTo(pt(33).x, 1);
  }
});

it('stands an escort and its Settler beside each other until the escort has fallen and gone', () => {
  const escort = unit(6, 'Spearman', 1, 33), p = bare({ deaths: [{ unit: escort, t: 1700, seed: 1 }], ghosts: new Map([[6, escort]]) });
  const seen = played(p, [settler(9, 1, 33)], 1000, 1700 + fallTimes(pace).gone - 20);
  for (const { t, rows } of seen) expect(apart(rows.get(6)!, rows.get(9)!), `at ${t}`).toBeGreaterThan(30);
});

it('shows nothing of a unit that this seat may not see', () => {
  // He sets off from beside a lone unit, or walks past it, and ends his way out of sight.
  for (const path of [[33, 49], [32, 33, 49]]) for (const hidden of [1, 30]) for (const lunge of [false, true]) {
    const run = (there: boolean) => {
      const p = bare({ moves: new Map(there ? [[hidden, [glide(path, 2200)]]] : []), clashes: there ? [{ ...plan().clashes[0]!, attacker: hidden, defender: null, from: pt(33), to: pt(49), t: 2620, lunge }] : [] });
      const units = [unit(5, 'Infantry', 0, 33), ...there ? [unit(hidden, 'Musketman', 0, 49)] : []], f = frame(p, 0, v => { v.units = units; v.tiles[49]!.visible = false; }), show = player();
      return Array.from({ length: 150 }, (_, i) => [...show.show(f.at(1000 + i * 16), 16)]);
    };
    expect(run(true)).toEqual(run(false));
  }
  // The same on a quiet map.
  const still = (there: boolean) => [...player().show(frame(plan(), 0, v => { v.units = [unit(5, 'Infantry', 0, 33), ...there ? [settler(9, 0, 49)] : []]; v.tiles[49]!.visible = false; }))];
  expect(still(true)).toEqual(still(false));
});

const WAYS = [32, 34, 16, 17, 48, 49];
/** A soldier on 33 who strikes at 1700 ms beside a Settler, and what the Settler does meanwhile. Both frames and the clock may run faster. */
function pair(to: number, advance: boolean, settlers: { steps?: ReturnType<typeof glide>[]; end?: number; death?: number; struck?: [number, number]; at?: number }, { rate = 1, zoom = 1.25, lead = 0, soldierDies = 0 } = {}) {
  const at = 1700 - lead, end = settlers.end ?? 33, soldier = unit(5, 'Musketman', 0, advance ? to : 33), other = settler(9, 0, end);
  const clashes: CombatPlan['clashes'] = [{ ...plan().clashes[0]!, attacker: 5, defender: null, from: pt(33), to: pt(to), t: at, lunge: !advance }];
  if (settlers.struck) clashes.push({ ...plan().clashes[0]!, attacker: null, defender: 9, from: pt(settlers.struck[0]), to: pt(33), t: settlers.struck[1], lunge: true });
  const fallen = [...settlers.death ? [{ unit: other, t: settlers.death, seed: 1 }] : [], ...soldierDies ? [{ unit: soldier, t: soldierDies, seed: 2 }] : []];
  const p = bare({ clashes, deaths: fallen, ghosts: new Map(fallen.map(d => [d.unit.id, d.unit])), moves: new Map() });
  if (advance) p.moves.set(5, [glide([33, to], at - pace.stepMs / 2)]);
  if (settlers.steps) p.moves.set(9, settlers.steps);
  const f = frame(p, 0, v => { v.units = [soldier, other].filter(u => !fallen.some(d => d.unit === u)); }), run = player(), out = { least: Infinity, when: 0, pace: 0 };
  let last: Row | undefined;
  for (let t = lead ? 0 : 1000; t < 3100 - lead; t += 1000 / 60 * rate) {
    const rows = run.show(Object.assign(f.at(t), { cam: { zoom } }), 1000 / 60), a = rows.get(5), b = rows.get(9);
    // A body that lies is no longer in anyone's way.
    if (a && b && !(t >= Math.min(...fallen.map(d => d.t)))) { const d = apart(a, b); if (d < out.least) { out.least = d; out.when = t; } }
    if (b && last) out.pace = Math.max(out.pace, apart(b, last) / rate);
    last = b;
  }
  return out;
}

atEveryPace('keeps a partner who is moving off clear of the attacker, whichever way both go', () => {
  // The two cases of the review: he leaves east as the other strikes west.
  for (const advance of [false, true]) expect(pair(32, advance, { steps: [glide([33, 34], 1560)], end: 34 }).least, `${advance}`).toBeGreaterThan(15);
});

/** Hops over 33, each told only by its two ends: straight across it, or round a corner with 33 on one side of the line. */
const HOPS = [[32, 34], [16, 49], [17, 48], [32, 17], [32, 49], [34, 16], [34, 48], [16, 48], [17, 49]].flatMap(([a, b]) => [[a!, b!], [b!, a!]]);

atEveryPace('sends one who hops over a friend round him, though only the ends of the hop are told', () => {
  for (const hop of HOPS) for (const id of [1, 30]) for (const t0 of [1380, 1500, 1640, 1700]) {
    const seen = played(bare({ moves: new Map([[id, [glide(hop, t0)]]]) }), [settler(id, 0, hop[1]!), settler(9, 0, 33)], 1000, 2600);
    for (const { t, rows } of seen) expect(apart(rows.get(id)!, rows.get(9)!), `${id} over ${hop} from ${t0}, at ${t}`).toBeGreaterThan(15);
  }
});

atEveryPace('keeps a hop clear of a partner who makes way for an attack, and of the attacker', () => {
  // The case of the review.
  const hop = { t0: 1560, t1: 1560 + pace.stepMs * 0.94, path: [pt(49), pt(16)], from: pt(49), to: pt(16) }, clash = { ...plan().clashes[0]!, attacker: 5, defender: null, from: pt(33), to: pt(32), t: 1700, lunge: true };
  const seen = played(bare({ clashes: [clash], moves: new Map([[1, [hop]]]) }), [settler(1, 0, 16), unit(5, 'Musketman', 0, 33), settler(9, 0, 33)], 1000, 2900);
  for (const { t, rows } of seen) for (const [a, b] of [[1, 9], [1, 5], [5, 9]] as const) expect(apart(rows.get(a)!, rows.get(b)!), `${a} and ${b} at ${t}`).toBeGreaterThan(15);
});

atEveryPace('keeps the two apart whatever the partner does, at every speed', () => {
  const worst: string[] = [], step = pace.stepMs / FLAT_PACE.step;
  const check = (what: string, ...of: Parameters<typeof pair>) => { const r = pair(...of); if (!(r.least > 15)) worst.push(`${what}: ${r.least.toFixed(1)} at ${r.when.toFixed(0)}`); };
  for (const to of WAYS) for (const advance of [false, true]) for (const [rate, zoom] of [[1, 0.62], [1, 1.25], [1, 2.4], [3, 1.25]] as const) {
    const who = `to ${to}, ${advance ? 'advance' : 'lunge'}, x${rate}, zoom ${zoom}`, how = { rate, zoom };
    check(`${who}, still`, to, advance, {}, how);
    check(`${who}, soldier falls`, to, false, {}, { ...how, soldierDies: 1800 });
    for (const way of WAYS) for (const t of [-280, -140, -60, 0, 80, 260].map(d => 1700 + d * step)) {
      check(`${who}, leaves to ${way} at ${t}`, to, advance, { steps: [glide([33, way], t)], end: way }, how);
      check(`${who}, comes from ${way} at ${t}`, to, advance, { steps: [glide([way, 33], t)] }, how);
    }
    for (const hop of HOPS) if (!hop.includes(to)) for (const t of [-280, -140, -60, 0, 80].map(d => 1700 + d * step)) check(`${who}, hops ${hop} at ${t}`, to, advance, { steps: [glide(hop, t)], end: hop[1] }, how);
    for (const from of WAYS) for (const t of [1500, 1600, 1700, 1800]) check(`${who}, struck from ${from} at ${t}`, to, advance, { struck: [from, t] }, how);
    for (const t of [1500, 1640, 1700, 1800]) check(`${who}, falls at ${t}`, to, advance, { death: t }, how);
    // A replay has no lead: the blow lands 140 ms into it.
    check(`${who}, replayed`, to, advance, {}, { ...how, lead: 1560 });
  }
  expect(worst, `${worst.length}`).toEqual([]);
}, 60_000);

atEveryPace('never drops a partner back into his place as he falls', () => {
  for (const to of WAYS) for (const advance of [false, true]) expect(pair(to, advance, { death: 1700 }).pace, `${to} ${advance}`).toBeLessThan(6);
});

it('has a shooter face his mark as he shoots, however short the lead and however fast it plays', () => {
  const east = -Math.PI / 2, west = Math.PI / 2;
  for (const at of [0, 5, 37, 120, 400]) for (const [target, want] of [[38, east], [34, west]] as const) for (const rate of [1, 3]) {
    const p = bare({ shots: [{ ...plan().shots[0]!, shooter: 3, target: null, from: pt(36), to: pt(target), launch: at }] });
    const f = frame(p, 0, v => { v.units = [unit(3, 'Crossbowman', 0, 36)]; }), run = player();
    run.show({ ...f.at(0), fx: undefined, unitPos: new Map(), unitShift: undefined, ghosts: undefined } as unknown as RenderInput);
    // Every frame of the flight, the one of the release first.
    for (let t = 0; t < at + 440; t += 1000 / 60 * rate) {
      const row = run.show(f.at(t), 1000 / 60).get(3)!;
      if (t >= at) { expect(row.turned, `turned at ${t}, shot at ${at}`).toBe(1); expect(row.facing, `faces at ${t}, shot at ${at}`).toBeCloseTo(want, 6); }
    }
  }
  // The frames of the review.
  const p = bare({ shots: [{ ...plan().shots[0]!, launch: 37 }] }), f = frame(p, 0), run = player();
  run.show({ ...f.at(0), fx: undefined } as unknown as RenderInput);
  let row: Row | undefined;
  for (const [t, dt] of [[0, 16], [16, 16], [32, 16], [37, 5]] as const) row = run.show(f.at(t), dt).get(3);
  expect(row!.turned).toBe(1);
  expect(row!.facing).toBeCloseTo(east, 6);
  // A Musketman in a short-lead melee clash (t = 203 ms, stepMs = 400): still turning at 83 ms, fully turned and at strike contact (0.35) at 203 ms.
  const mc = bare({ stepMs: 400, clashes: [{ ...plan().clashes[0]!, attacker: 5, defender: null, from: pt(33), to: pt(34), t: 203, stepMs: 400, lunge: true, guns: true }] });
  const mf = frame(mc, 0, v => { v.units = [unit(5, 'Musketman', 0, 33)]; }), mrun = player();
  mrun.show({ ...mf.at(0), fx: undefined, unitPos: new Map(), unitShift: undefined, ghosts: undefined } as unknown as RenderInput);
  let at83: Row | undefined, at203: Row | undefined;
  for (let t = 0; t <= 203; t += 1) {
    const r = mrun.show(mf.at(t), 1).get(5)!;
    if (t === 83) at83 = r;
    if (t === 203) at203 = r;
  }
  expect(at83!.turned).toBeLessThan(1);
  expect(at203!.turned).toBe(1);
  expect(at203!.facing).toBeCloseTo(east, 6);
  expect([at203!.clip, at203!.progress]).toEqual([STRIKE, Math.fround(0.35)]);
});

it('turns a shooter who has just struck elsewhere all the way round before he shoots', () => {
  const p = bare({ shots: [{ ...plan().shots[0]!, shooter: 3, target: null, from: pt(36), to: pt(34), launch: 700 }, { ...plan().shots[0]!, shooter: 3, target: null, from: pt(36), to: pt(38), launch: 500 }] });
  const run = player(), f = frame(p, 0, v => { v.units = [unit(3, 'Crossbowman', 0, 36)]; });
  for (let t = 0; t < 1000; t += 1000 / 60) { const row = run.show(f.at(t), 1000 / 60).get(3)!; if (t >= 700) expect(Math.cos(row.facing - Math.PI / 2), `${t}`).toBeCloseTo(1, 6); }
});

atEveryPace('sends one who only walks past his friends round them, and lets them stand', () => {
  for (const [id, [way, out]] of [1, 30].flatMap(n => [[32, 34], [34, 32], [16, 49], [49, 16], [17, 48], [48, 17]].map(w => [n, w as [number, number]] as const))) {
    const p = bare({ moves: new Map([[id, [glide([way, 33, out], 1500)]]]) });
    // Straight on through the hex: from any side, past one or two.
    for (const others of [[unit(5, 'Infantry', 0, 33), settler(9, 0, 33)], [settler(9, 0, 33)]]) {
      const units = [unit(id, 'Musketman', 0, way), ...others];
      for (const { t, rows } of played(p, units, 1000, 2900)) for (const o of others) expect(apart(rows.get(id)!, rows.get(o.id)!), `${id} from ${way} past ${o.id} at ${t}`).toBeGreaterThan(15);
    }
  }
});

atEveryPace('keeps a passer clear of both occupants on 33, walking or hopping, with and without a clash', () => {
  const dirs = [[32, 34], [34, 32], [16, 49], [49, 16], [17, 48], [48, 17]] as const;
  const times = Array.from({ length: 48 }, (_, i) => 1200 + i * 12.5);
  const clash = { ...plan().clashes[0]!, attacker: 5, defender: null, from: pt(33), to: pt(32), t: 1700, lunge: true };
  const worst: string[] = [];
  for (const fighting of [false, true]) for (const hop of [false, true]) for (const id of [1, 30]) for (const [way, out] of dirs) for (const t0 of times) {
    const step = hop ? glide([way, out], t0) : glide([way, 33, out], t0);
    const p = bare({ ...(fighting ? { clashes: [clash] } : {}), moves: new Map([[id, [step]]]) });
    const units = [unit(id, 'Musketman', 0, out), unit(5, 'Musketman', 0, 33), settler(9, 0, 33)];
    const seen = played(p, units, 1000, 2900, [0, 1], 1.25), first = seen[0]!.rows;
    let min5 = Infinity, min9 = Infinity, min59 = Infinity, at5 = 0, at9 = 0, at59 = 0, maxJump = 0, prev: Row | undefined;
    for (const { t, rows } of seen) {
      const rp = rows.get(id)!, r5 = rows.get(5)!, r9 = rows.get(9)!;
      const d5 = apart(rp, r5), d9 = apart(rp, r9), d59 = apart(r5, r9);
      if (d5 < min5) { min5 = d5; at5 = t; }
      if (d9 < min9) { min9 = d9; at9 = t; }
      if (d59 < min59) { min59 = d59; at59 = t; }
      if (!fighting) {
        if (apart(r5, first.get(5)!) > 0.01 || apart(r9, first.get(9)!) > 0.01) worst.push(`idle moved ${hop ? 'hop' : 'walk'} id=${id} ${way}->${out} t0=${t0} at ${t.toFixed(0)}`);
      }
      if (prev) maxJump = Math.max(maxJump, apart(rp, prev));
      prev = rp;
    }
    const label = `${fighting ? 'clash' : 'idle'} ${hop ? 'hop' : 'walk'} id=${id} ${way}->${out} t0=${t0}`;
    if (!(min5 > 15)) worst.push(`${label} p-5=${min5.toFixed(2)}@${at5.toFixed(0)}`);
    if (!(min9 > 15)) worst.push(`${label} p-9=${min9.toFixed(2)}@${at9.toFixed(0)}`);
    if (!(min59 > 15)) worst.push(`${label} 5-9=${min59.toFixed(2)}@${at59.toFixed(0)}`);
    if (maxJump > 18) worst.push(`${label} jump=${maxJump.toFixed(2)}`);
  }
  expect(worst.slice(0, 20), `${worst.length} failures`).toEqual([]);
}, 60_000);

it('works out who gives way only for those who meet', () => {
  // A crowd of 240 far from the fight changes nothing of it.
  const p = bare({ clashes: [{ ...plan().clashes[0]!, attacker: 5, defender: null, from: pt(33), to: pt(32), lunge: true }] }), two = [unit(5, 'Musketman', 0, 33), settler(9, 0, 33)];
  const rest = Array.from({ length: 240 }, (_, i) => i % 2 ? settler(100 + i, 0, 40 + i % 24) : unit(100 + i, 'Musketman', 0, 40 + i % 24));
  const alone = played(p, two, 1400, 2200), among = played(p, [...two, ...rest], 1400, 2200);
  for (const [k, { rows }] of alone.entries()) for (const id of [5, 9]) expect(among[k]!.rows.get(id)).toEqual(rows.get(id));
});

it('leans a struck unit away from the blow, and rocks a gun back as it fires', () => {
  const f = frame(plan(), 0), much = (r: Row) => Math.hypot(r.lean.x, r.lean.y);
  // The Crossbowman's bolt lands on the Spearman east of him at 440 ms.
  expect(much(one(f.at(430), 4)!)).toBe(0);
  const deep = one(f.at(510), 4)!;
  expect(deep.lean.x).toBeGreaterThan(0.07);
  expect(Math.abs(deep.lean.y)).toBeLessThan(1e-6);
  // It never jumps, never leans far, and is upright again before the next order could come.
  let last = 0;
  for (let t = 440; t <= 1060; t += 10) {
    const now = one(f.at(t), 4)!.lean.x;
    expect(Math.abs(now - last)).toBeLessThan(0.05);
    expect(now).toBeGreaterThan(-0.02);
    expect(now).toBeLessThan(0.3);
    last = now;
  }
  expect(last).toBe(0);
  // The Field Cannon fires east at 200 ms, and only a little of that shows.
  const kick = one(f.at(270), 5)!;
  expect(kick.lean.x).toBeLessThan(-0.03);
  expect(much(kick)).toBeLessThan(0.05);
  // Who fires a crossbow stands firm.
  expect(much(one(f.at(70), 3)!)).toBe(0);
});

it('keeps reduced motion still', () => {
  const f = frame(plan(), 0);
  for (const t of [70, 270, 510, 800, 1770]) {
    const rows = player().show(Object.assign(f.at(t), { reducedMotion: true }));
    for (const row of rows.values()) expect(row.lean).toEqual({ x: 0, y: 0 });
  }
});

it('leans a rider and a vehicle a little as they set off, turn and stop, and nobody on foot', () => {
  const path = [hex(33), hex(34), hexAt(3, 2)], MS = pace.stepMs, legs = path.length - 1;
  const lean = (kind: string, dt: number, change = {}) => {
    const p = player(), out: { x: number; y: number; settling: boolean }[] = [], show = quiet(v => { v.units.find(u => u.id === 1)!.kind = kind as UnitView['kind']; });
    const input = (k: number) => Object.assign(show(k > 0 && k < 1 ? { id: 1, path, elapsed: k, share: k } : undefined), change);
    for (let t = 0; t <= legs * MS + 1500; t += dt) {
      const drawn = p.show(input(t / (legs * MS)), dt), row = drawn.get(1)!;
      out.push({ ...row.lean, settling: drawn.settling });
    }
    return out;
  };
  const most = (rows: { x: number; y: number }[]) => Math.max(...rows.map(r => Math.hypot(r.x, r.y)));
  const rider = lean('Horseman', 10), tank = lean('Tank', 10);
  // He goes east first: a rider leans that way, and a tank sits back. Each comes upright again, with no jump on the way.
  expect(rider[8]!.x).toBeGreaterThan(0.01);
  expect(tank[8]!.x).toBeLessThan(-0.01);
  for (const [rows, limit] of [[rider, 0.16], [tank, 0.28]] as const) {
    expect(most(rows)).toBeGreaterThan(limit / 3);
    expect(most(rows)).toBeLessThan(limit);
    for (const [k, r] of rows.slice(1).entries()) expect(Math.hypot(r.x - rows[k]!.x, r.y - rows[k]!.y)).toBeLessThan(limit / 4);
    expect(rows.at(-1)).toEqual({ x: 0, y: 0, settling: false });
  }
  // As the frames come more slowly it stays the same movement.
  expect(Math.abs(most(lean('Horseman', 30)) - most(rider))).toBeLessThan(0.02);
  expect(most(lean('Fighter', 10))).toBeGreaterThan(2 * most(rider));
  expect(most(lean('Spearman', 10))).toBe(0);
  expect(most(lean('Horseman', 10, { reducedMotion: true }))).toBe(0);
});

/** A machine's march over `path` and what follows, a frame every `dt` ms. A second order can come `again` ms after it stands. */
function march(kind: string, path: ReturnType<typeof hex>[], dt = 10, again?: { after: number; path: ReturnType<typeof hex>[] }, change = {}) {
  const at = (pos: ReturnType<typeof hex>) => quiet(v => { v.units = [{ ...v.units.find(u => u.id === 1)!, kind: kind as UnitView['kind'], pos }]; });
  const p = player(), shows = [at(path.at(-1)!), at((again?.path ?? path).at(-1)!)], step = SOLID_PACE.step, rows: (Row & { t: number; settling: boolean })[] = [];
  const ends = (path.length - 1) * step, next = again ? ends + again.after : Infinity;
  for (let t = dt; t <= ends + 1500 + (again ? step + again.after : 0); t += dt) {
    const on = t < next ? { path, k: t / ends } : { path: again!.path, k: (t - next) / step / (again!.path.length - 1) };
    const drawn = p.show(Object.assign(shows[Number(t >= next)]!(on.k > 0 && on.k < 1 ? { id: 1, path: on.path, elapsed: on.k, share: glideEase(on.k, on.path.length - 1) } : undefined), change), dt);
    rows.push({ ...drawn.get(1)!, t, settling: drawn.settling });
  }
  return { rows, ends };
}
/** Seat 0's machine crosses from 37 to `to` in a replay of `total` ms: its one unit, and what else the plan has. */
function drive(kind: string, to: number, [t0, t1]: [number, number], total: number, more: Partial<CombatPlan> = {}, from = 37) {
  const step = { t0, t1, path: [pt(from), pt(to)], from: pt(from), to: pt(to) };
  return frame({ ...plan(), shots: [], clashes: [], deaths: [], ghosts: new Map(), moves: new Map([[1, [step]]]), total, ...more }, 0, v => { v.units = [unit(1, kind, 0, to)]; });
}
/** The first frame once the replay of `f` has played to its end, as `MapCanvas` tells it. */
const over = (input: RenderInput, f: ReturnType<typeof drive>) => Object.assign(input, { ended: f.at(0).fx!.plan });
const wrap = (a: number) => Math.atan2(Math.sin(a), Math.cos(a));
const RESTS = -0.8;
/** Which way it is drawn, given how the packs of machines rest (`base.rest`, and `Pose::turn` in board.rs). */
const drawnWay = (r: Row, rests = RESTS) => rests + wrap(r.facing - rests) * r.turned;
/** How far it went sideways to the way it is drawn, on average, from one frame to the next. */
const sideways = (a: Row, b: Row) => {
  const way = drawnWay(a) + wrap(drawnWay(b) - drawnWay(a)) / 2;
  return Math.abs((b.x - a.x) * Math.cos(way) + (b.y - a.y) * Math.sin(way));
};
const AROUND = [38, 53, 52, 36, 20, 21], EACH_WAY = [[38, 39], [53, 70], [52, 68], [36, 35], [20, 4], [21, 6]].map(to => [37, ...to]);

it('knows how every machine rests', () => {
  const packs = { FieldCannon: 'gun', Howitzer: 'howitzer', Artillery: 'artillery', RocketArtillery: 'rockets', EarlyTank: 'landship', Tank: 'tank', MainBattleTank: 'main-battle-tank', MechanisedInfantry: 'carrier', AutonomousArmour: 'autonomous-armour' };
  for (const [kind, pack] of Object.entries(packs)) {
    const { rest } = JSON.parse(readFileSync(`../assets/tabletop/unit-${pack}/manifest.json`, 'utf8')).base as { rest: number };
    expect(march(kind, [37, 38].map(hex)).rows.at(-1)!.facing, kind).toBeCloseTo(rest, 5);
  }
});

it('turns a machine back as it slows down, and never slides it sideways', () => {
  for (const dt of [10, 1000 / 60, 1000 / 30]) for (const tiles of EACH_WAY) for (const legs of [1, 2]) {
    const { rows, ends } = march('Tank', tiles.slice(0, legs + 1).map(hex), dt), stop = rows.findIndex(r => r.t >= ends - 0.01);
    const ahead = drawnWay(rows[Math.floor(stop * 0.6)]!), all = Math.abs(wrap(RESTS - ahead)), share = (r: Row) => Math.abs(wrap(drawnWay(r) - ahead)) / all;
    // It has begun to turn when it stands, but only just.
    expect(share(rows[stop]!)).toBeLessThan(0.22);
    expect(share(rows[stop]!)).toBeGreaterThan(0.05);
    let aside = 0;
    for (let i = 1; i < rows.length; i++) if (rows[i]!.t > ends - 250) {
      aside += sideways(rows[i - 1]!, rows[i]!);
      expect(Math.abs(share(rows[i]!) - share(rows[i - 1]!))).toBeLessThan(0.003 * dt);
    }
    // In map units: 3 pixels at the usual zoom, for the one that has to turn the furthest.
    expect(aside).toBeLessThan(2.4);
    expect(drawnWay(rows.at(-1)!)).toBeCloseTo(RESTS, 6);
    expect(rows.at(-1)!.settling).toBe(false);
  }
});

it('goes no further sideways in a replay that runs faster', () => {
  for (const to of AROUND) for (const rate of [1, 2, 4]) {
    const f = drive('Tank', to, [0, 470], 1000), run = player(), ms = 1000 / 60;
    let was: Row | undefined, aside = 0, last: Row | undefined;
    for (let t = 0; t <= 1000 + ms * rate; t += ms * rate) {
      last = run.show(f.at(Math.min(t, 1000)), ms).get(1)!;
      if (was && t > 280 && t <= 470 + ms * rate) aside += sideways(was, last);
      was = last;
    }
    expect(aside, `to ${to} at ${rate}x`).toBeLessThan(rate === 4 ? 7 : 4.5);
    expect(drawnWay(last!)).toBeCloseTo(RESTS, 6);
  }
});

it('keeps its way as it comes ashore or goes aboard, and slides no further sideways', () => {
  for (const [kind, rests] of [['Tank', RESTS], ['Artillery', -0.55], ['MechanisedInfantry', 2.6]] as const) for (const wet of [37, 0]) for (const to of AROUND) for (const total of [1000, 2000]) for (const ms of [10, 1000 / 60]) {
    const step = { t0: 0, t1: 470, path: [pt(37), pt(to)], from: pt(37), to: pt(to) };
    const f = frame({ ...plan(), shots: [], clashes: [], deaths: [], ghosts: new Map(), moves: new Map([[1, [step]]]), total }, 0, v => {
      v.units = [unit(1, kind, 0, to)];
      v.tiles[wet || to]!.terrain = 'Coast';
    }), run = player(), goes = Math.atan2(pt(37).x - pt(to).x, pt(to).y - pt(37).y);
    let was: Row | undefined, aside = 0;
    for (let t = 0; t <= 470 + ms; t += ms) {
      const row = run.show(f.at(t), ms).get(1)!;
      // From the first quarter on, by when it has turned, until it begins to turn back.
      if (t > 200 && t < 280) expect(Math.abs(wrap(drawnWay(row, row.home === (wet || to) ? RESTS : rests) - goes)), `${kind} ${wet ? 'from' : 'to'} the water, ${to} at ${t}`).toBeLessThan(0.15);
      // Where the boat takes over, it is another piece in another place.
      if (was?.home === row.home && t > 200) aside += sideways(was, row);
      was = row;
    }
    if (wet) expect(aside, `ashore to ${to}`).toBeLessThan(4.5);
  }
});

it('slides no further sideways when a frame comes late', () => {
  for (const to of AROUND) for (const gap of [40, 70, 100]) for (let late = 200; late <= 470; late += 10) for (const replay of [false, true]) {
    const f = drive('Tank', to, [0, 500], 2000), show = quiet(v => { v.units = [unit(1, 'Tank', 0, to)]; }), run = player(), path = [37, to].map(hex);
    let was: Row | undefined, aside = 0;
    for (let t = 0; t <= 700; t += t === late ? gap : 10) {
      const dt = t === late + gap ? gap : 10, k = t / 500;
      const row = run.show(replay ? f.at(t) : show(k > 0 && k < 1 ? { id: 1, path, elapsed: k, share: glideEase(k, 1) } : undefined), dt).get(1)!;
      if (was && t > 250) aside += sideways(was, row);
      was = row;
    }
    expect(aside, `to ${to}, ${gap} ms late at ${late}, ${replay ? 'replay' : 'walk'}`).toBeLessThan(3.5);
  }
});

it('has a winning machine turned back by the end of the replay, without sliding it sideways', () => {
  // How long the replay goes on after he stops (ms). He waits for the one who fell, or drives the whole way at once.
  for (const drives of [false, true]) for (const over of [410, 660]) for (const to of AROUND) {
    const fallen = unit(2, 'Spearman', 1, to), won = duel();
    const make = (total: number) => drives ? drive('Tank', to, [1700 + 730, 1700 + 1438], total) : drive('Tank', to, [won.moves.get(1)![0]!.t0, won.moves.get(1)![0]!.t1], total,
      { clashes: [{ ...won.clashes[0]!, walksIn: undefined, from: pt(37), to: pt(to) }], deaths: [{ ...won.deaths[0]!, unit: fallen }], ghosts: new Map([[2, fallen]]) });
    let ends = 2400;
    while (Math.hypot(one(make(9000).at(ends), 1)!.x - pt(to).x, one(make(9000).at(ends), 1)!.y - pt(to).y) > 0.01) ends += 10;
    expect(ends - 1700).toBeGreaterThan(1100);
    const f = make(ends + over), run = player();
    let aside = 0, was: Row | undefined;
    for (let t = 1400; t <= ends + over + 300; t += 10) {
      const row = run.show(f.at(t), 10).get(1)!;
      if (was && t > ends - 210) {
        if (t <= ends) aside += sideways(was, row);
        expect(Math.abs(wrap(drawnWay(row) - drawnWay(was)))).toBeLessThan(Math.PI * 1.5 * 10 / 530);
      }
      if (t >= ends + over) expect(drawnWay(row)).toBeCloseTo(RESTS, 6);
      was = row;
    }
    expect(aside).toBeLessThan(2.5);
  }
});

it('turns back without a jump when its own shot is over only just before it stops', () => {
  for (const [to, launch] of AROUND.flatMap(to => [2300, 2400, 2450, 2480, 2700].map(launch => [to, launch] as const))) {
    const shot = { ...plan().shots[1]!, shooter: 1, target: null, from: pt(37), to: pt(to), launch, flight: 200 };
    const f = drive('Tank', to, [2430, 3138], 3560, { shots: [shot] }), run = player();
    let was: Row | undefined;
    for (let t = 1800; t <= 4400; t += 10) {
      const row = run.show(f.at(t), 10).get(1)!;
      // It may turn fast to aim, but never this fast to rest.
      if (was && t > 2900) expect(Math.abs(wrap(drawnWay(row) - drawnWay(was))), `to ${to}, shot at ${launch}, ${t}`).toBeLessThan(Math.PI * 1.5 * 10 / 415);
      was = row;
    }
    expect(drawnWay(was!)).toBeCloseTo(RESTS, 6);
  }
});

it('is turned back in time however many frames were skipped, and however fast it plays', () => {
  // The frames stop well before he does, and go on once he stands, or after the replay.
  for (const rate of [1, 2, 4]) for (const [from, to] of [[2930, 3150], [2500, 3400], [3150, 3700], [2930, 3570], [3300, 3570]] as const) {
    const f = drive('Tank', 20, [2430, 3138], 3560), run = player();
    let last = 2400, row: Row | undefined;
    for (let t = last; t <= from; t += 10) { run.show(f.at(t), 10 / rate); last = t; }
    for (let t = to; t <= 3560; t += 10) { row = run.show(f.at(t), (t - last) / rate).get(1)!; last = t; }
    // The first picture without the replay.
    if (to > 3560) row = run.show(over(quiet(v => { v.units = [unit(1, 'Tank', 0, 20)]; })(), f), (to - last) / rate).get(1)!;
    expect(drawnWay(row!), `${from} to ${to} at ${rate}x`).toBeCloseTo(RESTS, 6);
  }
});

it('stands a winner at rest when the replay runs out between two frames, and turns him gently when it is cut off', () => {
  for (const to of AROUND) {
    const fallen = unit(2, 'Spearman', 1, to), won = duel(), total = 3560;
    const f = drive('Tank', to, [won.moves.get(1)![0]!.t0, won.moves.get(1)![0]!.t1], total,
      { clashes: [{ ...won.clashes[0]!, walksIn: undefined, from: pt(37), to: pt(to) }], deaths: [{ ...won.deaths[0]!, unit: fallen }], ghosts: new Map([[2, fallen]]) });
    const after = quiet(v => { v.units = [unit(1, 'Tank', 0, to)]; });
    for (let from = 2700; from < total; from += 30) for (const rate of [1, 4]) {
      const start = () => { const run = player(); let row: Row; for (let t = 1400; t <= from; t += 10) row = run.show(f.at(t), 10 / rate).get(1)!; return { run, row: row! }; };
      // It says so itself: neither the pace so far nor how long the frame took matters, as the speed may just have changed.
      for (const ms of [4, 46, (total - from) / rate]) {
        const who = `to ${to} from ${from} at ${rate}x after ${ms}`, out = start().run.show(over(after(), f), ms).get(1)!;
        expect(drawnWay(out), who).toBeCloseTo(RESTS, 6);
        expect(Math.hypot(out.x - pt(to).x, out.y - pt(to).y), who).toBeLessThan(0.3);
      }
      // Cut off instead: no jump, and at rest soon.
      let { run, row } = start();
      for (let ms = 0; ms < 820; ms += 10) {
        const next = run.show(after(), 10).get(1)!;
        expect(Math.abs(wrap(drawnWay(next) - drawnWay(row))), `to ${to} from ${from} at ${rate}x, cut off`).toBeLessThan(Math.PI * 1.5 * 10 / 415);
        row = next;
      }
      expect(drawnWay(row), `to ${to} from ${from} at ${rate}x, cut off`).toBeCloseTo(RESTS, 6);
    }
  }
});

it('takes a new order in the middle of its turn without a jump, whichever way it goes', () => {
  // Every first and second direction, so that some cross the angle opposite to how it rests.
  for (const first of AROUND) for (const second of Array.from({ length: 35 }, (_, i) => first + i - 17).filter(n => n !== first)) for (const after of [20, 200, 500]) {
    if (Math.hypot(pt(second).x - pt(first).x, pt(second).y - pt(first).y) > HEX_SIZE * 1.8) continue;
    const { rows, ends } = march('FieldCannon', [37, first].map(hex), 10, { after, path: [first, second].map(hex) });
    for (let i = 1; i < rows.length; i++) if (rows[i]!.t > ends - 100)
      expect(Math.abs(wrap(drawnWay(rows[i]!) - drawnWay(rows[i - 1]!))), `37 ${first} ${second} after ${after} at ${rows[i]!.t}`).toBeLessThan(0.26);
    const goes = Math.atan2(pt(first).x - pt(second).x, pt(second).y - pt(first).y);
    expect(Math.abs(wrap(drawnWay(rows.find(r => r.t >= ends + after + 260)!) - goes))).toBeLessThan(0.05);
    expect(drawnWay(rows.at(-1)!)).toBeCloseTo(RESTS, 6);
  }
});

/** The board blends him with how he stands over the first and the last eighth of a hex of his march (`march::step`). */
const standsUp = (r: Row) => Math.min(r.progress, r.total - r.progress) < 0.1249;
it('keeps the gunner pushing until his gun stands, and then lets him get up', () => {
  for (const legs of [1, 2, 4]) {
    const { rows, ends } = march('FieldCannon', [33, 34, 35, 36, 37].slice(0, legs + 1).map(hex)), walks = rows.filter(r => r.clip === WALK);
    expect(walks.filter(r => r.t > 160 && r.t < ends && standsUp(r))).toEqual([]);
    expect(walks.at(-1)!.t).toBeGreaterThan(ends + 150);
    expect(walks.at(-1)!.t).toBeLessThan(ends + 250);
    for (let i = 1; i < walks.length; i++) expect(walks[i]!.progress).toBeGreaterThanOrEqual(walks[i - 1]!.progress);
    expect(rows.at(-1)!.clip).toBe(REST);
  }
  // Nobody pushes a tank, and with still pictures nothing goes on after the stop.
  for (const [kind, change] of [['Tank', {}], ['FieldCannon', { reducedMotion: true }]] as const) {
    const { rows, ends } = march(kind, [33, 34].map(hex), 10, undefined, change);
    expect(rows.filter(r => r.clip === WALK && r.t > ends)).toEqual([]);
  }
});

it('has the gunner push until the stop also when a blow is due, and up before it', () => {
  for (const hit of [700, 750, 900]) {
    const struck = { ...plan().clashes[0]!, attacker: null, defender: 1, from: pt(35), to: pt(34), t: hit, lunge: true };
    const f = drive('FieldCannon', 34, [0, 470], 2000, { clashes: [struck] }, 33), run = player();
    const rows = Array.from({ length: 120 }, (_, i) => ({ t: i * 10, ...run.show(f.at(i * 10), 10).get(1)! })), walks = rows.filter(r => r.clip === WALK);
    expect(walks.filter(r => r.t > 160 && r.t < Math.min(470, hit - 220 - 60) && standsUp(r)), `${hit}`).toEqual([]);
    // Up, within one frame, as the next movement takes over.
    expect(walks.at(-1)!.total - walks.at(-1)!.progress).toBeLessThan(0.03);
  }
});

/** How far a machine is folded for the road (0 to 1), as the board blends it (`march::step`). */
const folded = (r: Row) => { const k = r.clip === WALK ? Math.min(1, Math.min(r.progress, r.total - r.progress) / 0.125) : 0; return k * k * (3 - 2 * k); };
const FOLDING = ['Howitzer', 'Artillery', 'RocketArtillery'];
/** Folding over 141 ms, or coming up over 200, at its steepest: 1.5 times the average. */
const steepest = (ms: number, long = 140) => 1.5 * ms / long + 0.01;
/** The machine crosses from 37 to 38, where a body still falls: it stops at the edge until the body lies. */
const overBody = (kind: string, total = 9000, more: Partial<CombatPlan> = {}) => {
  const fallen = unit(2, 'Spearman', 1, 38);
  return drive(kind, 38, [1700, 2170], total, { deaths: [{ unit: fallen, t: 1690, seed: 1 }], ghosts: new Map([[2, fallen]]), ...more });
};
/** When it stands on its new hex. */
const standsAt = (f: ReturnType<typeof drive>) => {
  for (let t = 1700; t <= f.at(0).fx!.plan.total; t += 10) if (Math.hypot(one(f.at(t), 1)!.x - pt(38).x, one(f.at(t), 1)!.y - pt(38).y) <= 0.01) return t;
  throw new Error('It never arrives in its replay');
};

it('folds a machine for the road as it sets off and brings it up once it stands, neither at a blow', () => {
  for (const kind of FOLDING) for (const legs of [1, 2, 4]) for (const dt of [10, 1000 / 60, 1000 / 30]) {
    const path = [33, 34, 35, 36, 37].slice(0, legs + 1).map(hex), { rows, ends } = march(kind, path, dt), tank = march('Tank', path, dt).rows, who = `${kind}, ${legs}, ${dt}`;
    rows.forEach((r, i) => {
      if (i) expect(Math.abs(folded(r) - folded(rows[i - 1]!)), `${who} at ${r.t}`).toBeLessThan(steepest(dt));
      if (r.t > 160 && r.t <= ends) expect(folded(r), who).toBeCloseTo(1, 5);
      if (r.t >= ends + 300) expect(r.clip, who).toBe(REST);
      // It goes as far, as soon, and turns its wheels as any other.
      expect([r.x, r.y, r.rolled, r.turned], who).toEqual([tank[i]!.x, tank[i]!.y, tank[i]!.rolled, tank[i]!.turned]);
      // Artillery turns through a larger angle from its own rest to the same eastward heading.
      const share = (way: number, rest: number) => (way - rest) / (-Math.PI / 2 - rest);
      expect(share(r.facing, kind === 'Artillery' ? -0.55 : RESTS), who).toBeCloseTo(share(tank[i]!.facing, RESTS), 5);
    });
    expect(rows.filter(r => r.t > ends && r.clip === WALK).length, who).toBeGreaterThan(200 / dt);
    expect(rows.at(-1)!.settling).toBe(false);
  }
});

it('has the barrel up when a shot or a step follows at once', () => {
  for (const kind of FOLDING) for (const wait of [0, 40, 150, 290]) {
    // The strike clip begins 350 ms before the shot.
    const shot = { ...plan().shots[1]!, shooter: 1, target: null, from: pt(34), to: pt(36), launch: 470 + wait + 350, flight: 200 };
    const next = { t0: 470 + wait, t1: 940 + wait, path: [pt(34), pt(35)], from: pt(34), to: pt(35) };
    const first = { t0: 0, t1: 470, path: [pt(33), pt(34)], from: pt(33), to: pt(34) };
    for (const [what, f] of [['shot', drive(kind, 34, [0, 470], 3000, { shots: [shot] }, 33)], ['step', drive(kind, 35, [0, 470], 3000, { moves: new Map([[1, [first, next]]]) }, 33)]] as const) {
      const run = player(), rows = Array.from({ length: 200 }, (_, i) => ({ t: i * 10, ...run.show(f.at(i * 10), 10).get(1)! }));
      const last = rows.filter(r => r.t < 470 + wait).at(-1)!;
      expect(folded(last), `${kind}, ${what} after ${wait}`).toBeLessThan(0.02);
      rows.forEach((r, i) => { if (i) expect(Math.abs(folded(r) - folded(rows[i - 1]!)), `${kind}, ${what} after ${wait} at ${r.t}`).toBeLessThan(steepest(10)); });
      if (what === 'shot') expect(rows.find(r => r.t === 480 + wait)!.clip).toBe(STRIKE);
    }
  }
});

it('has a machine that moves in over a body settled before what comes next, and by the end of the replay', () => {
  for (const kind of FOLDING) {
    const ends = standsAt(overBody(kind));
    expect(ends).toBeGreaterThan(2300);
    const shot = { ...plan().shots[1]!, shooter: 1, target: null, from: pt(38), to: pt(39), launch: ends + 360, flight: 200 };
    for (const [f, by] of [[overBody(kind), ends + 300], [overBody(kind, ends + 100), ends + 100], [overBody(kind, 9000, { shots: [shot] }), ends + 10]] as const) {
      const run = player(), total = f.at(0).fx!.plan.total;
      let was: Row | undefined;
      for (let t = 1600; t < Math.min(total, ends + 700); t += 10) {
        const row = run.show(f.at(t), 10).get(1)!;
        if (was) expect(Math.abs(folded(row) - folded(was)), `${kind} by ${by} at ${t}`).toBeLessThan(steepest(10));
        if (t > 1860 && t < by - 310) expect(folded(row), `${kind} by ${by} at ${t}`).toBeCloseTo(1, 5);
        if (t >= by - 10) expect(folded(row), `${kind} by ${by} at ${t}`).toBeLessThan(0.02);
        was = row;
      }
    }
  }
});

it('is up in time however fast the replay plays or many frames are skipped, and comes up from where it was when it is cut off', () => {
  for (const kind of FOLDING) for (const rate of [1, 2, 4]) for (let from = 20; from < 970; from += 50) {
    const f = drive(kind, 34, [0, 470], 970, {}, 33), after = quiet(v => { v.units = [unit(1, kind, 0, 34)]; });
    const start = () => { const run = player(); let row: Row; for (let t = 0; t <= from; t += 10) row = run.show(f.at(t), 10 / rate).get(1)!; return { run, row: row! }; };
    const who = `${kind} from ${from} at ${rate}x`;
    // The next picture comes late, or only once the replay is over.
    expect(folded(start().run.show(f.at(Math.max(from, 770)), 300 / rate).get(1)!), who).toBe(0);
    expect(folded(start().run.show(over(after(), f), 4).get(1)!), who).toBe(0);
    let { run, row } = start();
    for (let ms = 0; ms < 320; ms += 10) {
      const next = run.show(after(), 10).get(1)!;
      expect(Math.abs(folded(next) - folded(row)), `${who}, cut off`).toBeLessThan(steepest(10));
      row = next;
    }
    expect(folded(row), `${who}, cut off`).toBe(0);
  }
});

it('lets the gunner up without a jump when his replay is cut off, also with a blow due', () => {
  const struck = { ...plan().clashes[0]!, attacker: null, defender: 1, from: pt(35), to: pt(34), t: 700, lunge: true };
  for (const clashes of [[], [struck]]) for (let from = 20; from < 470; from += 30) {
    const f = drive('FieldCannon', 34, [0, 470], 2000, { clashes }, 33), after = quiet(v => { v.units = [unit(1, 'FieldCannon', 0, 34)]; }), run = player();
    let row: Row | undefined;
    for (let t = 0; t <= from; t += 10) row = run.show(f.at(t), 10).get(1)!;
    for (let ms = 0; ms < 240; ms += 10) {
      const next = run.show(after(), 10).get(1)!;
      expect(Math.abs(folded(next) - folded(row!)), `from ${from}`).toBeLessThan(steepest(10, clashes.length ? 60 : 140));
      row = next;
    }
    expect(folded(row!)).toBe(0);
  }
});

it('lets the feet go on from where they were when a march is cut off, and tells the board that it stands', () => {
  const struck = { ...plan().clashes[0]!, attacker: null, defender: 1, from: pt(35), to: pt(34), t: 700, lunge: true };
  for (const kind of ['FieldCannon', ...FOLDING]) for (const clashes of [[], [struck]]) for (let from = 20; from < 760; from += 10) {
    const f = drive(kind, 34, [0, 470], 2000, { clashes }, 33), after = quiet(v => { v.units = [unit(1, kind, 0, 34)]; }), run = player(), who = `${kind} from ${from}, ${clashes.length} blows`;
    const whole = player(), steps = Array.from({ length: 47 }, (_, i) => whole.show(f.at(i * 10), 10).get(1)!), most = Math.max(...steps.map((r, i) => i && r.clip === WALK ? r.progress - steps[i - 1]!.progress : 0));
    expect(most, who).toBeLessThan(0.08);
    let row: Row | undefined;
    for (let t = 0; t <= from; t += 10) row = run.show(f.at(t), 10).get(1)!;
    for (let ms = 0; ms < 340; ms += 10) {
      const next = run.show(after(), 10).get(1)!;
      // `march::step` makes the pose from these two alone: where it is in its step, and how much of that shows. It steps no faster than on its march.
      if (row!.clip === WALK && next.clip === WALK) expect(Math.abs(next.progress - row!.progress), who).toBeLessThan(most + 0.001);
      expect(Math.abs(folded(next) - folded(row!)), who).toBeLessThan(steepest(10, clashes.length ? 60 : 140));
      if (next.clip === WALK) expect(next.progress + next.fade, who).toBeCloseTo(next.total, 5);
      row = next;
    }
    expect(row!.clip, who).toBe(REST);
  }
});

it('tells the board how far a folded machine has gone, which stands as soon as any other', () => {
  for (const kind of ['FieldCannon', ...FOLDING]) for (const legs of [1, 2, 4]) {
    const path = [33, 34, 35, 36, 37].slice(0, legs + 1).map(hex), { rows, ends } = march(kind, path), tank = march('Tank', path).rows;
    rows.forEach((r, i) => { if (r.clip === WALK) expect(r.progress + r.fade, `${kind}, ${legs} at ${r.t}`).toBeCloseTo(r.t < ends ? tank[i]!.progress : legs, 5); });
    for (const r of tank) expect(r.fade).toBe(0);
  }
});

it('hands nothing on to another machine that takes the place of a gun', () => {
  const show = (kind: string) => quiet(v => { v.units = [unit(1, kind, 0, 34)]; }), path = [33, 34].map(hex), fresh = player().show(show('Howitzer')()).get(1)!;
  for (const until of [100, 300, 490]) {
    const p = player();
    for (let t = 10; t < until; t += 10) p.show(show('FieldCannon')({ id: 1, path, elapsed: t / 500, share: glideEase(t / 500, 1) }), 10);
    // How it leans, how far its wheels went and where it stands are its own.
    expect(p.show(show('Howitzer')(), 10).get(1)!, `${until}`).toEqual(fresh);
    // Also when it takes over on the way.
    const q = player(), walk = { id: 1, path, elapsed: 0.6, share: glideEase(0.6, 1) };
    for (let t = 10; t < until; t += 10) q.show(show('FieldCannon')({ id: 1, path, elapsed: t / 500, share: glideEase(t / 500, 1) }), 10);
    const row = q.show(show('Howitzer')(walk), 10).get(1)!, alone = player().show(show('Howitzer')(walk), 10).get(1)!;
    expect(row, `${until}, on the way`).toEqual(alone);
  }
});

/** The dust of a march from 33 on over `tiles`, frame by frame. */
function dusty(kind: string, land: (tile: number) => object = () => ({}), change: (t: number) => object = () => ({}), legs = 4) {
  const poser = unitPoser(), path = [33, 34, 35, 36, 37].slice(0, legs + 1).map(hex), ends = legs * 500;
  const show = quiet(v => { v.units = [{ ...v.units[0]!, kind: kind as UnitView['kind'], pos: path.at(-1)! }]; v.tiles.forEach((t, i) => Object.assign(t, land(i))); });
  return Array.from({ length: 400 }, (_, i) => {
    const t = i * 10 + 10, k = t / ends, input = Object.assign(show(k < 1 ? { id: 1, path, elapsed: k, share: glideEase(k, legs) } : undefined), change(t));
    poser.cast(input);
    const { dust, settling } = poser.pose(input, t);
    return { t, dust, settling, x: input.unitPos.get(1)?.x };
  });
}
it('raises a little dust behind a machine that rolls, and none under a man or a boat', () => {
  const tank = dusty('Tank'), most = (rows: typeof tank) => Math.max(...rows.map(r => r.dust.length));
  expect(most(tank)).toBeGreaterThan(4);
  expect(most(tank)).toBeLessThanOrEqual(10);
  // It lies behind: the piece goes east.
  for (const { dust, x } of tank) if (x !== undefined) for (const d of dust) expect(d.x).toBeLessThan(x - 10);
  expect(tank.at(-1)).toMatchObject({ dust: [], settling: false });
  for (const rows of [dusty('Spearman'), dusty('HunterKiller'), dusty('Tank', () => ({ terrain: 'Coast' }))]) expect(most(rows)).toBe(0);
});

it('leaves dust only on dry land the player sees, and none once motion is off', () => {
  // It comes ashore, or out of the dark, from 33.
  for (const land of [{ terrain: 'Coast' }, { visible: false }]) {
    const rows = dusty('Tank', i => i === 33 ? land : {}), edge = (pt(33).x + pt(34).x) / 2;
    expect(rows.some(r => r.dust.length > 0)).toBe(true);
    for (const { dust } of rows) for (const d of dust) expect(d.x).toBeGreaterThan(edge - 0.01);
  }
  const off = dusty('Tank', undefined, t => ({ reducedMotion: t > 260 }), 1);
  expect(off.some(r => r.t <= 260 && r.dust.length > 0)).toBe(true);
  for (const r of off) if (r.t > 260) expect(r.dust).toEqual([]);
  expect(off.find(r => r.t > 500)!.settling).toBe(false);
});

/** Unit 4 at 38 is struck at each of `hits`, and strikes at each of `strikes`. */
function blows(hits: readonly number[], { death, strikes = [], steps, kinds = [] }: { death?: number; strikes?: number[]; steps?: { t0: number; t1: number }; kinds?: CombatPlan['shots'][number]['kind'][] } = {}): CombatPlan {
  const shot = { ...plan().shots[0]!, launch: 0 }, me = unit(4, 'Spearman', 1, 38);
  return { ...plan(), clashes: [],
    shots: [...hits.map((at, i) => ({ ...shot, kind: kinds[i] ?? 'arrows' as const, flight: at })), ...strikes.map(launch => ({ ...shot, hit: false, shooter: 4, target: null, from: shot.to, to: shot.from, launch }))],
    deaths: death === undefined ? [] : [{ unit: me, t: death, seed: 1 }], ghosts: new Map(death === undefined ? [] : [[4, me]]),
    moves: new Map(steps ? [[4, [{ ...steps, path: [pt(39), pt(38)], from: pt(39), to: pt(38) }]]] : []) };
}
const mourned = (v: RenderInput['view']) => { v.units = v.units.filter(u => u.id !== 4); };
/** When each blow whose clip is played lands. A clip that starts must run to its end: the board can't blend out of the middle of one. */
function clips(p: CombatPlan, id = 4, change: (v: RenderInput['view']) => void = p.deaths.some(d => d.unit.id === id) ? mourned : () => {}) {
  const f = frame(p, 0, change), show = player(), out: number[] = [];
  let was: Row | undefined;
  const lands = [...p.shots.map(s => s.launch + s.flight), ...p.clashes.map(c => c.t)];
  for (let t = Math.min(...lands) - 5; t <= Math.max(...lands) + 700; t++) {
    const row = show.show(f.at(t), 1).get(id), moving = row?.clip === HIT ? row.progress : 0, before = was?.clip === HIT ? was.progress : 0;
    if (before > 0 && moving <= before) expect(before, `cut off at ${t}`).toBeGreaterThan(0.995);
    if (moving > 0 && moving < before || moving > 0 && before === 0) { expect(moving, `picked up at ${t}`).toBeLessThan(0.005); out.push(t - 1); }
    was = row;
  }
  return out;
}

it('plays the clip of a blow only when nothing takes over before it ends', () => {
  expect(clips(blows([500]))).toEqual([500]);
  // `planFor` lets a unit fall 60 ms after the blow that kills it.
  expect(clips(blows([500], { death: 560 }))).toEqual([]);
  expect(clips(blows([500], { death: 1119 }))).toEqual([]);
  expect(clips(blows([500], { death: 1120 }))).toEqual([500]);
  for (const gap of [0, 2, 63, 82, 113, 188, 260, 360, 619]) {
    expect(clips(blows([500, 500 + gap])), `${gap}`).toEqual([500 + gap]);
    expect(clips(blows([500, 500 + gap, 500 + 2 * gap])), `${gap} twice`).toEqual([500 + 2 * gap]);
    expect(clips(blows([500, 500 + gap], { death: 560 + gap })), `${gap}, killed`).toEqual([]);
    expect(clips(blows([500, 500 + gap, 500 + 2 * gap], { death: 560 + 2 * gap })), `${gap} twice, killed`).toEqual([]);
  }
  expect(clips(blows([500, 1120]))).toEqual([500, 1120]);
  expect(clips(blows([500, 1120, 1740]))).toEqual([500, 1120, 1740]);
  expect(clips(blows([500, 1120], { death: 1180 }))).toEqual([500]);
  // Arrows may overtake one another, and a whole volley ends in one answer.
  expect(clips(blows([900, 500]))).toEqual([900]);
  expect(clips(blows([500, 690, 880, 1070, 1260]))).toEqual([1260]);
});

it('gives way to a strike from its wind-up on, standing or on the move, and to one at the same moment', () => {
  // The strike begins 350 ms before it lands, and 0.45 of his time on the hex before when he is still walking.
  expect(clips(blows([500], { strikes: [1469] }))).toEqual([]);
  expect(clips(blows([500], { strikes: [1470] }))).toEqual([500]);
  const steps = { t0: 700, t1: 1300 };
  expect(clips(blows([500], { strikes: [1389], steps }))).toEqual([]);
  expect(clips(blows([500], { strikes: [1390], steps }))).toEqual([500]);
  const clash = plan().clashes[0]!, give = { ...clash, lunge: false }, take = { ...give, attacker: 2, defender: 1, from: clash.to, to: clash.from };
  for (const clashes of [[give, take], [take, give]]) {
    const p = { ...plan(), shots: [], deaths: [], ghosts: new Map(), clashes } as CombatPlan, f = frame(p, 0);
    for (const id of [1, 2]) {
      expect(clips(p, id)).toEqual([]);
      for (const t of [1351, 1699, 1700, 1900, 2320, 2349]) expect(one(f.at(t), id)!.clip, `${id} at ${t}`).toBe(STRIKE);
    }
  }
});

it('holds the clip of a blow that a wait at a body would break off, or let in halfway', () => {
  // The wait is from 2300 to 2900.
  const p = (at: number) => ({ ...duel(), clashes: [], shots: [{ ...plan().shots[0]!, target: 1, launch: 0, flight: at }] });
  for (const at of [1681, 2000, 2299, 2300, 2700, 2899]) expect(clips(p(at), 1, killed(34)), `${at}`).toEqual([]);
  for (const at of [1680, 2900]) expect(clips(p(at), 1, killed(34)), `${at}`).toEqual([at]);
});

it('shoves, tips and turns him for every blow, whether its clip plays or not', () => {
  for (const gap of [2, 82, 188, 360]) {
    // The first from the west, the second from the east.
    const p = blows([500, 500 + gap], { kinds: ['arrows', 'bolts'] }), home = pt(38);
    p.shots[1]!.from = pt(40);
    const both = frame(p, 0), each = p.shots.map(s => frame({ ...p, shots: [s] }, 0));
    for (let t = 480; t < 1500; t += 20) {
      const row = one(both.at(t), 4)!, parts = each.map(f => one(f.at(t), 4)!);
      expect(row.x - home.x).toBeCloseTo(parts.reduce((n, r) => n + r.x - home.x, 0), 3);
      expect(row.lean.x).toBeCloseTo(parts.reduce((n, r) => n + r.lean.x, 0), 5);
      expect([row.gear, row.rest]).toEqual([parts[0]!.gear, parts[0]!.rest]);
      if (t < 500 || t >= 500 + gap + 620) continue;
      const first = t < 500 + gap;
      expect([row.clip, row.facing]).toEqual([HIT, Math.fround(first ? Math.PI / 2 : -Math.PI / 2)]);
      expect(row.progress).toBeCloseTo(first ? 0 : (t - 500 - gap) / 620, 6);
    }
  }
  const fatal = frame(blows([500], { death: 560 }), 0, mourned), before = one(fatal.at(559), 4)!, after = one(fatal.at(560), 4)!;
  expect([before.clip, before.progress, after.clip, after.progress]).toEqual([HIT, 0, FALL, 0]);
  expect(before.x).not.toBeCloseTo(pt(38).x, 0);
  expect(one(fatal.at(560 + DEATH_MS / 2), 4)!.progress).toBe(0.5);
});

it('shows the same blow at a moment however the replay got there', () => {
  for (const p of [blows([500]), blows([500, 582, 1202]), blows([500, 688], { death: 748 }), blows([500], { strikes: [1400] })]) {
    const f = frame(p, 0, p.deaths.length ? mourned : () => {}), of = (row?: Row) => row && [row.clip, row.progress, row.x, row.y, row.lean];
    for (const ms of [1000 / 30, 1000 / 60]) {
      const p1 = player(), back = player(), times = Array.from({ length: Math.floor(2500 / ms) }, (_, i) => i * ms);
      const on = times.map(t => of(p1.show(f.at(t), ms).get(4))), rewound = [...times].reverse().map(t => of(back.show(f.at(t), ms).get(4))).reverse();
      expect(rewound).toEqual(on);
      expect(times.map(t => of(one(f.at(t), 4)))).toEqual(on);
    }
  }
});

it('keeps both stands at contact when the defender shares a hex, in either lookup order', () => {
  for (const first of ['attacker', 'defender'] as const) {
    const clash = plan().clashes[0]!, p = bare({ clashes: [clash] });
    const f = frame(p, clash.t, v => { v.units.push(settler(7, 1, 34)); });
    const shown = player().show(f);
    expect(shown.get(2)!.x).toBeGreaterThan(clash.to.x + 16);
    const cached = contactPlace(f, clash, first);
    for (const role of ['attacker', 'defender'] as const) {
      const expected = shown.get(clash[role]!)!;
      const at = role === 'attacker' ? contactPlace(f, clash) : contactPlace(f, clash, role);
      expect(at!.x).toBeCloseTo(expected.x);
      expect(at!.y).toBeCloseTo(expected.y);
      expect(at!.home).toBe(expected.home);
      if (first === role) expect(at).toBe(cached);
      expect(contactPlace(f.at(clash.t + 100), clash, role)).toBe(at);
    }
    expect(contactPlace(f, { ...clash, defender: 99 }, 'defender')).toBeNull();
    expect(contactPlace({ ...f, view: { ...f.view, me: 1 } }, clash, 'defender')).toBeNull();
  }
});

it('uses a visible casualty’s stand at the blow, even if it is gone by the next frame', () => {
  const clash = plan().clashes[0]!, fallen = unit(2, 'Spearman', 1, 34);
  const p = bare({ clashes: [clash], deaths: [{ unit: fallen, t: clash.t, seed: 1 }], ghosts: new Map([[2, fallen]]) });
  for (const visible of [true, false]) {
    const f = frame(p, clash.t, v => {
      v.units = [unit(1, 'Spearman', 0, 33), settler(7, 1, 34)];
      v.tiles[34]!.visible = visible;
    });
    const at = contactPlace(f.at(clash.t + DEATH_MS), clash, 'defender');
    if (!visible) expect(at).toBeNull();
    else expect(at!.x).toBeCloseTo(one(f, 2)!.x);
  }
});

it('keeps a casualty on his stand beside a partner until the last dirt of the blow is gone', () => {
  const clash = plan().clashes[0]!, fallen = unit(2, 'Spearman', 1, 34);
  // The longest puff of `jolt` in combatFxTable.ts.
  const lastDirt = 620 * 1.2;
  for (const solid of [true, false]) {
    const death = solid ? { t: clash.t, atContact: true as const } : { t: clash.t + 60 };
    const p = bare({ solid, clashes: [clash], deaths: [{ unit: fallen, ...death, seed: 1 }], ghosts: new Map([[2, fallen]]) });
    const f = frame(p, clash.t, v => { v.units = [unit(1, 'Spearman', 0, 33), settler(7, 1, 34)]; });
    const at = contactPlace(f, clash, 'defender')!;
    expect(at.x).toBeGreaterThan(clash.to.x + 16);
    for (let dt = 0; dt <= lastDirt; dt += 1000 / 60) {
      // Without his row the dirt would go to the middle of the hex.
      expect(one(f.at(clash.t + dt), 2), `${solid} ${dt}`).toBeDefined();
      expect(contactPlace(f.at(clash.t + dt), clash, 'defender')).toEqual(at);
    }
    const { gone } = fallTimes(p);
    expect(one(f.at(death.t + gone - 1), 2)).toBeDefined();
    expect(one(f.at(death.t + gone), 2)).toBeUndefined();
  }
});

it('matches pose at contact when the attacker arrived beside a partner the round before', () => {
  for (const stepMs of [200, 280, SOLID_PACE.least, SOLID_PACE.step]) {
    const t0 = 1500, step = { t0, t1: t0 + stepMs * 0.94, path: [pt(32), pt(33)], from: pt(32), to: pt(33) };
    const clash = { ...plan().clashes[0]!, attacker: 5, defender: null, from: pt(33), to: pt(34), t: t0 + stepMs * 1.5, stepMs, lunge: true, guns: true };
    const p = bare({ stepMs, solid: stepMs >= SOLID_PACE.least, clashes: [clash], moves: new Map([[5, [step]]]) });
    const f = frame(p, 0, v => { v.units = [unit(5, 'Musketman', 0, 33), settler(9, 0, 33)]; });
    const run = player();
    for (let t = 1400; t < clash.t; t += 1000 / 60) run.show(f.at(t), 1000 / 60);
    const atClash = f.at(clash.t), posed = run.show(atClash, clash.t % (1000 / 60) || 1000 / 60).get(5)!;
    const contact = contactPlace(atClash, clash)!;
    expect(Math.hypot(contact.x - posed.x, contact.y - posed.y), `stepMs=${stepMs}`).toBeLessThan(0.5);
    const still = Object.assign(f.at(clash.t), { reducedMotion: true });
    const posedStill = one(still, 5)!, contactStill = contactPlace(still, clash)!;
    expect(Math.hypot(contactStill.x - posedStill.x, contactStill.y - posedStill.y), `reducedMotion stepMs=${stepMs}`).toBeLessThan(0.01);
  }
});

it('matches pose at contact when a selected aircraft stands over the attacker\'s city', () => {
  const clash = { ...plan().clashes[0]!, attacker: 5, defender: null, from: pt(33), to: pt(34), t: 1700, lunge: true, guns: true };
  const p = bare({ clashes: [clash] });
  const f = frame(p, 0, v => {
    v.units = [unit(5, 'Musketman', 0, 33)];
    v.cities = [{ id: 70, pos: hex(33), owner: 0, visible: true, population: 10 }] as never;
    v.aircraft = [{ id: 7, kind: 'Bomber', owner: 0, city: 70, hp: 100 }] as never;
  });
  const input = Object.assign(f.at(clash.t), { selectedAir: 7 });
  const posed = one(input, 5)!;
  const contact = contactPlace(input, clash)!;
  expect(Math.hypot(contact.x - posed.x, contact.y - posed.y)).toBeLessThan(0.01);
  // While the selected aircraft is out flying its strike at contact, it no longer shifts the garrison aside.
  const flying = bare({ clashes: [clash], shots: [{ ...plan().shots[0]!, kind: 'bombs', craft: 'Bomber', shooter: 7, launch: 1700 }] });
  const ff = frame(flying, 0, v => {
    v.units = [unit(5, 'Musketman', 0, 33)];
    v.cities = [{ id: 70, pos: hex(33), owner: 0, visible: true, population: 10 }] as never;
    v.aircraft = [{ id: 7, kind: 'Bomber', owner: 0, city: 70, hp: 100 }] as never;
  });
  const flyIn = Object.assign(ff.at(clash.t), { selectedAir: 7 });
  const posedFly = one(flyIn, 5)!, contactFly = contactPlace(flyIn, clash)!;
  expect(Math.hypot(contactFly.x - posedFly.x, contactFly.y - posedFly.y)).toBeLessThan(0.01);
  expect(Math.hypot(contact.x - contactFly.x, contact.y - contactFly.y)).toBeGreaterThan(15);
});

it('keeps two legal passers through one hex apart from each other and from the units there', () => {
  const mk = (stepMs: number, to: number, clashR: number, moves: [number, ReturnType<typeof glide>[]][]) =>
    bare({ stepMs, solid: stepMs >= SOLID_PACE.least, clashes: [{ ...plan().clashes[0]!, attacker: 5, defender: null, from: pt(33), to: pt(to), t: 1500 + clashR * stepMs + stepMs * 0.5, stepMs, lunge: true }], moves: new Map(moves) });
  const step = (tiles: number[], t0: number, stepMs: number) => ({ t0, t1: t0 + stepMs * (tiles.length - 1) - stepMs * 0.06, path: tiles.map(pt), from: pt(tiles[0]!), to: pt(tiles.at(-1)!) });
  const cases: { name: string; p: CombatPlan; units: UnitView[] }[] = [
    // Simultaneous head-on and crossing hops across 33 (legal swap / distinct landings at fast stepMs=200).
    { name: 'head-on hops 49<->16 at 200 ms',
      p: mk(200, 34, 1, [[1, [step([49, 16], 1700, 200)]], [30, [step([16, 49], 1700, 200)]]]),
      units: [unit(1, 'Horseman', 0, 16), unit(30, 'Horseman', 0, 49), unit(5, 'Musketman', 0, 33), settler(9, 0, 33)] },
    { name: 'head-on corner hops 32<->17 at 200 ms',
      p: mk(200, 34, 1, [[1, [step([32, 17], 1700, 200)]], [30, [step([17, 32], 1700, 200)]]]),
      units: [unit(1, 'Horseman', 0, 17), settler(30, 0, 32), unit(5, 'Musketman', 0, 33), settler(9, 0, 33)] },
    { name: 'crossing hops 49->17 & 16->49 at 200 ms',
      p: mk(200, 34, 1, [[1, [step([49, 17], 1700, 200)]], [30, [step([16, 49], 1700, 200)]]]),
      units: [unit(1, 'Horseman', 0, 17), settler(30, 0, 49), unit(5, 'Musketman', 0, 33), settler(9, 0, 33)] },
    // Military + civilian hopping across 33 onto the same legal destination 34 (rejoin ramp must not drag through partner).
    { name: 'military + civilian hops onto shared 34 at 200 ms',
      p: mk(200, 49, 0, [[1, [step([32, 34], 1900, 200)]], [30, [step([48, 34], 1900, 200)]]]),
      units: [unit(1, 'Horseman', 0, 34), settler(30, 0, 34), unit(5, 'Musketman', 0, 33), settler(9, 0, 33)] },
    // Two staggered hops whose YIELD_MS/REJOIN_MS windows overlap with reverse keeper/yielder order (must not cache a cyclic solve).
    { name: 'staggered mutual-dependency hops 49->16 & 16->48 at 200 ms',
      p: mk(200, 34, 2, [[1, [step([16, 48], 1900, 200)]], [30, [step([49, 16], 1500, 200)]]]),
      units: [unit(1, 'Horseman', 0, 48), settler(30, 0, 16), unit(5, 'Musketman', 0, 33), settler(9, 0, 33)] },
    // Civilian walks 17->33->49 from round 0, military hops 16->49 in round 2 (solo military 5 lunges on 33).
    { name: 'civilian walk + military hop onto shared 49',
      p: mk(280, 34, 1, [[1, [step([17, 33, 49], 1500, 280)]], [30, [step([16, 49], 1500 + 560, 280)]]]),
      units: [settler(1, 0, 49), unit(30, 'Horseman', 0, 49), unit(5, 'Musketman', 0, 33)] },
    // Two civilians walking staggered through 33 to distinct destinations (30 enters 33 as 1 leaves 33).
    { name: 'staggered civilian walks through 33',
      p: mk(280, 34, 1, [[1, [step([17, 33, 49], 1500, 280)]], [30, [step([16, 33, 48], 1500 + 280, 280)]]]),
      units: [settler(1, 0, 49), settler(30, 0, 48), unit(5, 'Musketman', 0, 33)] },
  ];
  // The same meetings at the 3D pace: on one hop's time they are as close in step as those above.
  for (const ms of [SOLID_PACE.step, SOLID_PACE.least]) cases.push(
    { name: `head-on hops 49<->16 at ${ms} ms`,
      p: mk(ms, 34, 1, [[1, [step([49, 16], 1500 + ms, ms)]], [30, [step([16, 49], 1500 + ms, ms)]]]),
      units: [unit(1, 'Horseman', 0, 16), unit(30, 'Horseman', 0, 49), unit(5, 'Musketman', 0, 33), settler(9, 0, 33)] },
    { name: `military + civilian hops onto shared 34 at ${ms} ms`,
      p: mk(ms, 49, 0, [[1, [step([32, 34], 1500 + 2 * ms, ms)]], [30, [step([48, 34], 1500 + 2 * ms, ms)]]]),
      units: [unit(1, 'Horseman', 0, 34), settler(30, 0, 34), unit(5, 'Musketman', 0, 33), settler(9, 0, 33)] },
    { name: `civilian walk + military hop onto shared 49 at ${ms} ms`,
      p: mk(ms, 34, 1, [[1, [step([17, 33, 49], 1500, ms)]], [30, [step([16, 49], 1500 + 2 * ms, ms)]]]),
      units: [settler(1, 0, 49), unit(30, 'Horseman', 0, 49), unit(5, 'Musketman', 0, 33)] },
    { name: `staggered civilian walks through 33 at ${ms} ms`,
      p: mk(ms, 34, 1, [[1, [step([17, 33, 49], 1500, ms)]], [30, [step([16, 33, 48], 1500 + ms, ms)]]]),
      units: [settler(1, 0, 49), settler(30, 0, 48), unit(5, 'Musketman', 0, 33)] });
  const worst: string[] = [];
  for (const c of cases) {
    const ids = c.units.map(u => u.id);
    for (const { t, rows } of played(c.p, c.units, 1200, 4000)) {
      for (let i = 0; i < ids.length; i++) for (let j = i + 1; j < ids.length; j++) {
        const a = ids[i]!, b = ids[j]!, d = apart(rows.get(a)!, rows.get(b)!);
        if (!(d > 15)) worst.push(`${c.name}: ${a}-${b}=${d.toFixed(2)}@${t.toFixed(0)}`);
      }
    }
  }
  expect(worst.slice(0, 20), `${worst.length} failures`).toEqual([]);
});

it('resolves cyclic giving-way groups deterministically regardless of which frame is sought first', () => {
  const step = (tiles: number[], t0: number, stepMs: number) => ({ t0, t1: t0 + stepMs * (tiles.length - 1) - stepMs * 0.06, path: tiles.map(pt), from: pt(tiles[0]!), to: pt(tiles.at(-1)!) });
  const p = bare({
    stepMs: 200,
    moves: new Map([[30, [step([48, 17], 1500, 200)]], [1, [step([17, 48], 1900, 200)]]]),
    clashes: [{ ...plan().clashes[0]!, attacker: 5, defender: null, from: pt(33), to: pt(34), t: 2000, stepMs: 200, lunge: true }],
  });
  const setup = (v: RenderInput['view']) => {
    v.units = [unit(1, 'Horseman', 0, 48), settler(30, 0, 17), unit(5, 'Musketman', 0, 33), settler(9, 0, 33)];
  };
  const fA = frame(p, 0, setup), fB = frame(p, 0, setup);
  // Prime equivalent views at different frames, then discard both posers.
  player().show(fA.at(1400));
  player().show(fB.at(2040));
  const pA = player(), pB = player();
  const ids = [1, 30, 5, 9];
  for (let t = 1400; t <= 2600; t += 16) {
    const rA = pA.show(fA.at(t), 16), rB = pB.show(fB.at(t), 16);
    for (const id of ids) {
      expect(apart(rA.get(id)!, rB.get(id)!), `unit ${id} at ${t} ms`).toBeLessThan(1e-6);
    }
    for (let i = 0; i < ids.length; i++) for (let j = i + 1; j < ids.length; j++) {
      const a = ids[i]!, b = ids[j]!;
      expect(apart(rA.get(a)!, rA.get(b)!), `${a}-${b} clearance at ${t} ms`).toBeGreaterThan(15);
    }
  }
});

it('matches continuous 60 Hz pose at contact when a selected bomber returns just before the garrison lunges', () => {
  const baseView = frame(plan(), 0, v => {
    v.team = 0;
    v.players = [{ id: 0, team: 0, faction: 'Switzerland', era: 7 }, { id: 1, team: 1, faction: 'Mongols', era: 7 }] as never;
    v.cities = [{ id: 70, pos: hex(33), owner: 0, visible: true, population: 10 }] as never;
    v.aircraft = [{ id: 7, kind: 'Bomber', owner: 0, city: 70, hp: 100 }] as never;
    v.units = [unit(5, 'Musketman', 0, 33), unit(6, 'Rifleman', 1, 34)];
  }).view;
  const events = [
    { type: 'Battle', attacker: 7, attacker_owner: 0, attacker_at: hex(33), at: hex(34), ranged: true, air_strike: true, meeting: false,
      defender: { kind: 'Unit', unit: 6, owner: 1, unit_kind: 'Rifleman' },
      damage_to_attacker: 0, damage_to_defender: 20, attacker_hp_after: 100, defender_hp_after: 80,
      attacker_strength: { total: 60, parts: [] }, defender_strength: { total: 40, parts: [] } },
    { type: 'Battle', attacker: 5, attacker_owner: 0, attacker_at: hex(33), at: hex(34), ranged: false, air_strike: false, meeting: false,
      defender: { kind: 'Unit', unit: 6, owner: 1, unit_kind: 'Rifleman' },
      damage_to_attacker: 10, damage_to_defender: 20, attacker_hp_after: 90, defender_hp_after: 60,
      attacker_strength: { total: 40, parts: [] }, defender_strength: { total: 40, parts: [] } },
  ] as never;
  const p = buildCombatPlan(events, baseView, baseView, { queue: true })!;
  expect(p.clashes).toHaveLength(1);
  const clash = p.clashes[0]!;
  const at = (time: number, selectedAir: number | null = 7) => {
    const fx = fxUnits(p, time);
    return { view: baseView, cam: { zoom: 2 }, fx: { plan: p, t: time }, selectedAir,
      unitPos: fx.pos, unitShift: fx.shift, ghosts: fx.ghosts } as unknown as RenderInput;
  };
  const run = player(), dt = 1000 / 60;
  let prev = 0;
  for (let t = 0; t < clash.t; t += dt) { run.show(at(t), t === 0 ? 0 : dt); prev = t; }
  const atClash = at(clash.t), posed = run.show(atClash, clash.t - prev).get(5)!;
  const contact = contactPlace(atClash, clash)!;
  expect(Math.hypot(contact.x - posed.x, contact.y - posed.y)).toBeLessThan(0.5);
  // Reduced motion snaps immediately with no residual ease.
  const still = Object.assign(at(clash.t), { reducedMotion: true });
  const posedStill = one(still, 5)!, contactStill = contactPlace(still, clash)!;
  expect(Math.hypot(contactStill.x - posedStill.x, contactStill.y - posedStill.y)).toBeLessThan(0.01);
  // Reverse transition: selected bomber takes off shortly before contact (airborne at clash.t), and querying with selectedAir=null first must not pollute the selectedAir=7 cache.
  const takeoff = bare({
    clashes: [{ ...clash, t: 1050 }],
    shots: [{ ...plan().shots[0]!, kind: 'bombs', craft: 'Bomber', shooter: 7, owner: 0, from: pt(33), to: pt(34), launch: 1450, flight: 400 }],
  });
  const atTakeoff = (time: number, selectedAir: number | null) => {
    const fx = fxUnits(takeoff, time);
    return { view: baseView, cam: { zoom: 2 }, fx: { plan: takeoff, t: time }, selectedAir,
      unitPos: fx.pos, unitShift: fx.shift, ghosts: fx.ghosts } as unknown as RenderInput;
  };
  const takeClash = takeoff.clashes[0]!;
  // Prime cache with selectedAir=null at clash.t (where bomber 7 is also airborne).
  const noAirPlace = contactPlace(atTakeoff(takeClash.t, null), takeClash)!;
  const runTakeoff = player();
  let prevT = 0;
  for (let t = 0; t < takeClash.t; t += dt) { runTakeoff.show(atTakeoff(t, 7), t === 0 ? 0 : dt); prevT = t; }
  const atTakeClash = atTakeoff(takeClash.t, 7), posedTake = runTakeoff.show(atTakeClash, takeClash.t - prevT).get(5)!;
  const contactTake = contactPlace(atTakeClash, takeClash)!;
  expect(Math.hypot(contactTake.x - posedTake.x, contactTake.y - posedTake.y)).toBeLessThan(0.5);
  expect(Math.hypot(contactTake.x - noAirPlace.x, contactTake.y - noAirPlace.y)).toBeGreaterThan(2);
});

atEveryPace('has a solid attacker there from the blow through the follow-through, and home as his swing ends', () => {
  const p = bare({ clashes: [plan().clashes[0]!] }), f = frame(p, 0), run = player(), home = pt(33).x, reach = (pt(34).x - home) * 0.4;
  const { out, stay, back } = lungeTimes(p.stepMs, p.solid), at = new Map<number, Row>();
  for (let t = 1000; t <= 2600; t += 10) at.set(t, run.show(f.at(t), 10).get(1)!);
  const x = (t: number) => at.get(t)!.x - home, busy = [...at].filter(([, r]) => r.clip === STRIKE).map(([t]) => t);
  expect(x(1700)).toBeCloseTo(reach, 3);
  // He never leaves his place outside his strike, whatever the pace.
  for (const [t, r] of at) if (Math.abs(r.x - home) > 0.01) expect(r.clip, `${t}`).toBe(STRIKE);
  if (!p.solid) return;
  // He winds up in his place, and the swing and the way back end together.
  expect(1700 - out).toBeGreaterThanOrEqual(busy[0]! + 100);
  expect(x(1700 + stay)).toBeCloseTo(reach, 3);
  expect(Math.abs(1700 + stay + back - busy.at(-1)!)).toBeLessThanOrEqual(10);
  expect(x(2500)).toBeCloseTo(0, 3);
});

it('keeps the original strike and hit clocks on every frame when the defender survives', () => {
  for (const mounted of [true, false]) {
    const p = bare({ clashes: [{ ...plan().clashes[0]!, mounted }] }), run = player();
    const f = frame(p, 0, v => {
      v.units[0] = unit(1, mounted ? 'Cavalry' : 'Spearman', 0, 33);
      v.units[1] = unit(2, mounted ? 'Spearman' : 'Tank', 1, 34);
    });
    for (let dt = -350; dt <= 650; dt += 5) {
      const rows = run.show(f.at(1700 + dt), 5), a = rows.get(1)!, b = rows.get(2)!;
      expect(a.clip).toBe(dt < 650 ? STRIKE : REST);
      if (dt < 650) expect(a.progress).toBeCloseTo((dt + 350) / 1000, 6);
      if (dt >= 0 && dt < 620) {
        expect(b.clip).toBe(HIT);
        expect(b.progress).toBeCloseTo(dt / 620, 6);
      }
    }
  }
});

it('holds a lethal thrust, recovers as the Cuirassier falls, then walks in as the body fades', () => {
  const p = duel();
  p.deaths[0]!.unit.kind = 'Cuirassier';
  const f = frame(p, 0, killed(34)), row = (dt: number, id = 1) => one(f.at(1700 + dt), id)!;
  expect(row(0, 2).progress).toBe(0);
  expect(row(60, 2).progress).toBeGreaterThan(0.15);
  expect(row(60, 2).lean.x).toBeGreaterThan(0);
  expect(row(140, 2).progress).toBeCloseTo(0.328);
  expect(row(DEATH_MS, 2).progress).toBe(1);
  expect(row(0).progress).toBe(Math.fround(0.35));
  expect(row(60).progress).toBe(row(0).progress);
  expect(row(250).progress).toBeCloseTo(0.48);
  for (let dt = 0; dt < 982; dt += 5) {
    const winner = row(dt);
    expect(winner.clip).toBe(STRIKE);
    expect(row(dt, 2).x - winner.x).toBeGreaterThan(10.836 + 15.624);
    if (dt > 60) expect(winner.progress).toBeGreaterThan(row(dt - 5).progress);
  }
  expect(row(981.9).progress).toBeCloseTo(1, 2);
  expect(row(982, 2).fade).toBeGreaterThanOrEqual(0.9);
  // Two steps over the last half hex, and one more where he stands, as he turns.
  for (const dt of [982, 1050, 1210, 1300, 1438]) {
    const step = row(dt);
    expect([step.clip, step.total, step.fade]).toEqual([ADVANCE, 3, 0]);
    expect(step.progress).toBeCloseTo(2 * (dt - 982) / 456, 5);
  }
  expect(pt(34).x - row(1300).x).toBeGreaterThan(1);
  expect(row(1438).x).toBeCloseTo(pt(34).x, 4);
  expect(1700 + 1438).toBeLessThan(p.total);
});

it('gives only a man on foot two steps over the last half hex, half as many again as he turns, and one if he has to hurry', () => {
  const steps = (kind: string, tune: (p: CombatPlan) => void = () => {}, faction = 'Switzerland', terrain = 'Grassland') => {
    const p = duel();
    // The planner leaves out who fires and who is on the water.
    if (['Tank', 'HunterKiller'].includes(kind) || terrain !== 'Grassland') p.clashes[0]!.walksIn = undefined;
    tune(p);
    const f = frame(p, 0, v => {
      killed(34)(v); v.units[0] = unit(1, kind, 0, 34); v.players[0]!.faction = faction as never;
      if (terrain !== 'Grassland') v.tiles.forEach(t => { t.terrain = terrain as never; });
    });
    const row = one(f.at(1700 + 1020), 1)!;
    expect(row.clip).toBe(['Spearman', 'Pikeman', 'Musketman', 'Infantry'].includes(kind) && terrain === 'Grassland' ? ADVANCE : WALK);
    return row.total;
  };
  for (const kind of ['Spearman', 'Pikeman', 'Musketman', 'Infantry']) expect(steps(kind), kind).toBe(3);
  for (const kind of ['Horseman', 'Cuirassier', 'Cavalry']) expect(steps(kind), kind).toBe(1.5);
  for (const kind of ['Tank', 'HunterKiller']) expect(steps(kind), kind).toBe(1);
  expect(steps('Knight', undefined, 'India')).toBe(1.5);
  expect(steps('Spearman', undefined, 'Switzerland', 'Ocean')).toBe(1);
  const path = [pt(34), pt(35)], next = 1700 + 1250;
  expect(steps('Spearman', p => p.moves.get(1)!.push({ t0: next, t1: next + 470, path, from: path[0]!, to: path[1]! }))).toBe(1);
});

it.each(['MainBattleTank', 'Tank'])('holds opposing %s barrels apart from rest through firing and back', kind => {
  const p = plan(), run = player();
  Object.assign(p.clashes[0]!, { lunge: false, vehicle: 'stay', guns: true, armour: true });
  const f = frame(p, 0, v => {
    v.players.forEach((seat, team) => Object.assign(seat, { team, faction: 'Germany' }));
    v.units = [unit(1, kind, 0, 33), unit(2, kind, 1, 34)];
  });
  const rest = { ...f, fx: null };
  const check = (input: RenderInput) => {
    const rows = run.show(input, 20);
    expect(wrap(drawnWay(rows.get(1)!) + Math.PI / 2)).toBeCloseTo(Math.PI / 36, 5);
    expect(wrap(drawnWay(rows.get(2)!) - Math.PI / 2)).toBeCloseTo(Math.PI / 36, 5);
  };
  check(rest);
  for (let t = 0; t <= p.total; t += 20) check(f.at(t));
  check(rest);
});

it('keeps the defending barrel out of the firing line in a tank duel', () => {
  for (const tile of [34, 48]) {
    const p = plan(), run = player();
    Object.assign(p.clashes[0]!, { to: pt(tile), lunge: false, vehicle: 'stay', guns: true, armour: true });
    const f = frame(p, 0, v => { v.units = [unit(1, 'MainBattleTank', 0, 33), unit(2, 'MainBattleTank', 1, tile)]; });
    for (let t = 1000; t < 1700; t += 20) run.show(f.at(t), 20);
    const rows = run.show(f.at(1700), 20), a = rows.get(1)!, b = rows.get(2)!;
    const line = Math.atan2(a.x - b.x, b.y - a.y);
    // Each muzzle is about three units to its own right of the line between the two stands.
    const reach = 26.2 * sizes['unit-main-battle-tank'];
    expect(reach * Math.sin(drawnWay(a) - line)).toBeGreaterThan(3);
    expect(reach * Math.sin(drawnWay(b) - line)).toBeLessThan(-3);
    expect(contactPlace(f.at(1700), p.clashes[0]!, 'defender')).toMatchObject({ kind: 'MainBattleTank', owner: 1 });
  }
});

it('fires from the starting hex and drives in after a kill or capture, on the same clash and turn clocks', () => {
  for (const kind of ['EarlyTank', 'Tank', 'MainBattleTank', 'AutonomousArmour', 'MechanisedInfantry', 'HunterKiller']) for (const result of ['stay', 'kill', 'capture']) {
    const city = result === 'capture', advance = result !== 'stay';
    const view = (after: boolean) => frame(plan(), 0, v => {
      if (city || after && advance) killed(34)(v);
      if (city) v.cities = [{ id: 70, pos: hex(34), owner: after ? 0 : 1, visible: true, population: 8, hp: after ? 50 : 38, max_hp: 100 }] as typeof v.cities;
      v.units[0] = unit(1, kind, 0, after && advance ? 34 : 33);
    }).view;
    const before = view(false), after = view(true);
    const events: Event[] = [{
      type: 'Battle', attacker: 1, attacker_owner: 0, attacker_at: hex(33), at: hex(34), ranged: false, meeting: false,
      defender: city ? { kind: 'City', city: 70, owner: 1 } : { kind: 'Unit', unit: 2, owner: 1, unit_kind: 'Spearman' },
      damage_to_attacker: 10, damage_to_defender: result === 'kill' ? 100 : 38,
      attacker_hp_after: 90, defender_hp_after: advance ? 0 : 62, attacker_roll: 0, defender_roll: 0,
      attacker_strength: { total: 40, parts: [] }, defender_strength: { total: 20, parts: [] },
    }];
    if (city) events.push({ type: 'CityCaptured', city: 70, from: 1, to: 0 });
    if (result === 'kill') events.push({ type: 'UnitDestroyed', unit: 2, owner: 1, unit_kind: 'Spearman', at: hex(34) });
    if (advance) events.push({ type: 'UnitMoved', unit: 1, owner: 0, from: hex(33), to: hex(34) });
    const p = buildCombatPlan(events, before, after, { pace: SOLID_PACE, queue: true })!;
    const c = p.clashes[0]!;
    expect(c).toMatchObject({ t: 650, lunge: false, guns: true, mounted: false });
    expect(p.hp.get('u1')!.at(-1)).toEqual({ t: c.t + (result === 'stay' ? 200 : 0), hp: 90 });
    if (city) {
      expect([p.total, p.queue!.end, p.captures[0]!.t]).toEqual([2670, 1550, 870]);
      const board = playedBoard(events, before, after, p.total, p, null)!;
      expect([499, 500].map(dt => board.at(c.t + dt).cities[0]!.owner)).toEqual([1, 0]);
    } else expect(p.total - c.t).toBe(advance ? 1860 : 1400);
    const f = frame(p, 0, v => { v.units = after.units; v.cities = after.cities; });
    const row = (dt: number) => one(f.at(c.t + dt), 1)!;
    for (const dt of [-150, 0, 70, 400, 730]) {
      // A unit it attacks strikes back, which pushes it a little: a Hunter-Killer more than a tank.
      if (city || dt <= 0) expect(row(dt).x, kind).toBeCloseTo(pt(33).x, 4);
      else { expect(row(dt).x, kind).toBeLessThanOrEqual(pt(33).x + 1e-4); expect(row(dt).x, kind).toBeGreaterThan(pt(33).x - (kind === 'HunterKiller' ? 6 : 4)); }
    }
    expect(contactPlace(f.at(c.t), c)!.x).toBeCloseTo(pt(33).x, 4);
    expect(row(0).clip).toBe(STRIKE);
    expect(one({ ...f.at(c.t + 70), reducedMotion: true }, 1)!.lean).toEqual({ x: 0, y: 0 });
    if (kind !== 'HunterKiller') expect(row(70).lean.x).toBeLessThan(0);
    if (advance) {
      expect(row(1084).x).toBeCloseTo((pt(33).x + pt(34).x) / 2, 4);
      expect(row(1438).x).toBeCloseTo(pt(34).x, 4);
    } else {
      expect(buildCombatPlan(events, before, after, { pace: FLAT_PACE })!.clashes[0]!.lunge).toBe(true);
      const hidden = frame(p, c.t, v => { v.units = after.units; v.tiles[33]!.visible = false; });
      expect(contactPlace(hidden, c)).toBeNull();
      expect(one(hidden, 1)).toBeUndefined();
    }
  }
});

it('keeps the original charge when the next move leaves no time for a full drive', () => {
  const p = duel(2);
  Object.assign(p.clashes[0]!, { vehicle: 'advance', guns: true, armour: true });
  const f = frame(p, 0, v => { killed(35)(v); v.units[0] = unit(1, 'Tank', 0, 35); });
  expect(one(f.at(1700), 1)!.x).toBeGreaterThan(pt(33).x + 0.45 * (pt(34).x - pt(33).x));
  expect(one(f.at(1920), 1)!.x).toBeCloseTo(pt(34).x, 4);
});

it('walks a winner in the same way when he falls later in the turn, and brings him there first', () => {
  const far = pt(34).x - pt(33).x;
  for (const kind of ['Spearman', 'Cuirassier']) {
    const drawn = (dies?: number) => {
      const p = duel(), winner = unit(1, kind, 0, 34);
      if (dies !== undefined) {
        p.clashes.push({ ...p.clashes[0]!, attacker: 9, defender: 1, from: pt(35), to: pt(34), t: 1700 + dies });
        p.deaths.push({ unit: winner, t: 1700 + dies, seed: 2, atContact: true }); p.ghosts.set(1, winner);
      }
      const f = frame(p, 0, v => { killed(34)(v); v.units[0] = winner; v.units = v.units.filter(u => u.id !== 9 && (dies === undefined || u.id !== 1)).concat(unit(9, 'Spearman', 1, 35)); });
      return (dt: number) => one(f.at(1700 + dt), 1)!;
    };
    const lives = drawn(), late = drawn(2200), soon = drawn(1000);
    // Until the blow is on its way he does what a survivor does.
    for (let dt = 0; dt < 1250; dt += 25) {
      const [a, b] = [late(dt), lives(dt)];
      expect(a.x, `${kind} ${dt}`).toBeCloseTo(b.x, 3);
      expect([a.clip, a.progress]).toEqual([b.clip, b.progress]);
    }
    expect(pt(34).x - late(1210).rest.x).toBeCloseTo(far / 4, 1);
    expect(late(1438).rest.x).toBeCloseTo(pt(34).x, 2);
    // With less time he stays at the edge as long, and hurries.
    expect(pt(34).x - soon(760).rest.x).toBeGreaterThan(far * 0.49);
    expect(pt(34).x - soon(881).rest.x).toBeCloseTo(far / 4, 1);
    expect(soon(999.9).rest.x).toBeCloseTo(pt(34).x, 1);
    // The blow itself moves him a little.
    expect(Math.abs(pt(34).x - soon(1001).rest.x)).toBeLessThan(0.5);
  }
});

it('keeps the times of a turn from the 2D map for a winner who falls later', () => {
  pace = PACES[2]!;
  const p = duel(), winner = unit(1, 'Spearman', 0, 34);
  p.clashes.push({ ...p.clashes[0]!, attacker: 9, defender: 1, from: pt(35), to: pt(34), t: 1700 + 620 });
  p.deaths.push({ unit: winner, t: 1700 + 620, seed: 2 }); p.ghosts.set(1, winner);
  const f = frame(p, 0, v => { killed(34)(v); v.units = v.units.filter(u => u.id !== 1); });
  for (const dt of [550, 600]) expect(one(f.at(1700 + dt), 1)!.clip, `${dt}`).toBe(WALK);
});

/** A 3D melee winner of this kind, who goes on as `more` says. The replay ends 1860 ms after the blow, as it does in a turn with one kill. */
function victory(kind: string, more: (p: CombatPlan) => void = () => {}, faction = 'Switzerland') {
  const p = { ...duel(), total: 1700 + 1860 }, mounted = ['Horseman', 'Cataphract', 'Knight', 'Cuirassier', 'Cavalry'].includes(kind);
  p.clashes[0]!.mounted = mounted;
  if (['Tank', 'MechanisedInfantry'].includes(kind)) p.clashes[0]!.walksIn = undefined;
  more(p);
  return Object.assign(frame(p, 0, v => { killed(34)(v); v.units[0] = unit(1, kind, 0, 34); v.players[0]!.faction = faction as never; }), { mounted });
}

it('turns a winner back as he arrives, stepping until he has turned, and brings him there when it always did', () => {
  for (const kind of ['Spearman', 'Pikeman', 'Musketman', 'TrenchInfantry', 'Horseman', 'Knight', 'Cuirassier', 'Cavalry']) {
    const f = victory(kind), run = player(), begins = f.mounted ? 1238 : 1188;
    let was: Row | undefined;
    for (let dt = -400; dt <= 1860; dt += 10) {
      const row = run.show(f.at(1700 + dt), 10).get(1)!, name = `${kind} ${dt}`;
      const advance = f.mounted ? WALK : ADVANCE;
      if (dt >= 0) expect(row.clip, name).toBe(dt < 982 ? STRIKE : dt < 1690 ? advance : REST);
      if (dt >= 0 && dt <= 982) expect(pt(34).x - row.x, name).toBeGreaterThan((pt(34).x - pt(33).x) * 0.49);
      if (dt === 1430) expect(pt(34).x - row.x, name).toBeGreaterThan(0.01);
      if (dt >= 1440) expect(row.x, name).toBeCloseTo(pt(34).x, 4);
      if (dt >= 0 && dt <= begins) expect(row.turned, name).toBe(1);
      if (dt > begins + 10 && dt < begins + 420) { expect(row.turned, name).toBeLessThan(1); expect(row.turned, name).toBeGreaterThan(0); }
      if (dt >= begins + 420) expect(row.turned, name).toBe(0);
      // He turns one way, and evenly.
      if (was && dt > 0) { expect(row.turned, name).toBeLessThanOrEqual(was.turned); expect(was.turned - row.turned, name).toBeLessThan(1.5 * 10 / 415); }
      // No step is cut off or taken back.
      if (was?.clip === advance && row.clip === advance) expect(row.progress - was.progress, name).toBeCloseTo((dt <= 1438 ? 10 / 456 : 10 / 504) * (f.mounted ? 1 : 2), 1);
      if (was?.clip === advance && row.clip === REST) expect(was.progress / was.total, name).toBeGreaterThan(0.97);
      was = row;
    }
  }
});

it('turns a winner toward whoever he strikes or is struck by after he has turned back', () => {
  const blow = { ...plan().clashes[0]!, lunge: true }, west = Math.PI / 2;
  for (const kind of ['Spearman', 'Cuirassier']) for (const strikes of [true, false]) for (const ms of [10, 1000 / 60, 133]) {
    const lands = 2150, name = `${kind} ${strikes ? 'strikes' : 'is struck'}, ${ms}`;
    const f = victory(kind, p => {
      p.clashes.push(strikes ? { ...blow, attacker: 1, defender: null, from: pt(34), to: pt(33), t: 1700 + lands } : { ...blow, attacker: 9, defender: 1, from: pt(33), to: pt(34), t: 1700 + lands });
      p.total += 2200;
    }), run = player();
    let faced = 0, before = 1, last = 1;
    for (let dt = 0; dt < 4000; dt += ms) {
      const row = run.show(f.at(1700 + dt), ms).get(1)!;
      if (dt > 1700 && dt < 1750) before = row.turned;
      if (dt >= lands + (strikes ? 0 : 60) && dt < lands + 200) { faced++; expect(row.turned, `${name} ${dt}`).toBe(1); expect(row.facing, `${name} ${dt}`).toBeCloseTo(west, 2); }
      last = row.turned;
    }
    expect(faced, name).toBeGreaterThan(0);
    if (ms < 20) expect(before, name).toBe(0);
    expect(last, name).toBe(0);
  }
});

/** A 3D melee win from 33 to 34 as the planner lays it out, with these tiles under water. */
function won(kind: string, wet: readonly number[]) {
  const sea = (v: RenderInput['view']) => { Object.assign(v, { team: 0, aircraft: [] }); v.players.forEach((p, i) => { p.team = i; }); for (const tile of wet) v.tiles[tile]!.terrain = 'Coast'; };
  const was = frame(plan(), 0, v => { sea(v); v.units = [unit(1, kind, 0, 33), unit(2, 'Spearman', 1, 34)]; }).view, now = (v: RenderInput['view']) => { sea(v); v.units = [unit(1, kind, 0, 34)]; };
  const strength = { total: 20, parts: [] };
  const events = [
    { type: 'Battle', attacker: 1, attacker_owner: 0, defender: { kind: 'Unit', unit: 2, owner: 1, unit_kind: 'Spearman' }, at: hex(34), attacker_at: hex(33), attacker_strength: strength, defender_strength: strength,
      damage_to_attacker: 0, damage_to_defender: 100, attacker_roll: 0, defender_roll: 0, attacker_hp_after: 100, defender_hp_after: 0, ranged: false, meeting: false },
    { type: 'UnitDestroyed', unit: 2, owner: 1, unit_kind: 'Spearman', at: hex(34) },
    { type: 'UnitMoved', unit: 1, owner: 0, from: hex(33), to: hex(34) },
  ] as unknown as Event[];
  const p = buildCombatPlan(events, was, frame(plan(), 0, now).view, { pace: SOLID_PACE, queue: true })!;
  return { p, now };
}

it('leaves a winner on the water his own times, as the turn is planned', () => {
  for (const kind of ['Spearman', 'Cuirassier']) for (const wet of [[], [33, 34], [34], [33]]) {
    const { p, now } = won(kind, wet), blow = p.clashes[0]!.t, f = frame(p, 0, now), run = player();
    for (let dt = 0; dt <= 1700; dt += 5) {
      const row = run.show(f.at(blow + dt), 5).get(1)!, name = `${kind} on ${wet} ${dt}`;
      // Before he is aboard and once he is ashore, his own feet take these steps. He fades with his clip below zero.
      const advance = kind === 'Spearman' && !wet.includes(row.home) ? ADVANCE : WALK;
      if (!wet.length) { expect(row.clip, name).toBe(dt < 982 ? STRIKE : dt < 1690 ? advance : REST); continue; }
      expect(Math.abs(row.clip), name).toBe(dt < 938 ? STRIKE : dt < 1438 ? advance : REST);
      if (dt >= 250 && dt < 938) expect(row.progress, name).toBeCloseTo(0.48 + 0.52 * (dt - 250) / 688, 3);
      if (dt < 1438) expect(row.turned, name).toBe(1);
    }
  }
});

it('closes the stride before a blow cuts an ordinary march short, without moving the blow', () => {
  for (const kind of ['Scout', 'Cuirassier', 'FieldCannon']) for (const attacks of [true, false]) {
    const p = plan(), path = [pt(33), pt(34)];
    p.shots = [];
    p.moves.set(1, [{ t0: 1000, t1: 1500, path, from: path[0]!, to: path[1]! }]);
    // Strike gives way to the wind-up 45% of a hex before contact. A hit takes over at contact.
    p.clashes = [{ ...p.clashes[0]!, attacker: attacks ? 1 : 9, defender: attacks ? 9 : 1, t: attacks ? 1475 : 1250 }];
    const f = frame(p, 0, v => { v.units[0] = unit(1, kind, 0, 34); });
    const row = (t: number) => one(f.at(t), 1)!;
    expect(row(1039).clip).toBe(WALK);
    for (const t of [1040, 1200, 1249]) {
      const r = row(t);
      expect(r.clip).toBe(kind === 'Scout' ? CLOSE : WALK);
      if (kind === 'Scout') expect([r.rolled, r.total, r.fade]).toEqual([1250 - t, 1, 0]);
    }
    expect(row(1250).clip).toBe(attacks ? STRIKE : HIT);
    if (attacks) expect(row(1475).progress).toBeCloseTo(.35);
  }
});

it('ends a short walk-in at the idle blend before a new road starts its own step', () => {
  const path = [pt(34), pt(35)], start = 1700 + 1438;
  const f = victory('Scout', p => {
    p.moves.get(1)!.push({ t0: start, t1: start + 470, path, from: path[0]!, to: path[1]! });
    p.total += 1000;
  }), run = player();
  const before = run.show(f.at(start - 1), 1).get(1)!, after = run.show(f.at(start + 1), 2).get(1)!;
  expect(before.clip).toBe(ADVANCE);
  expect(before.progress / before.total).toBeGreaterThan(0.99);
  expect(after.clip).toBe(WALK);
  expect(after.progress / after.total).toBeLessThan(0.01);
});

it('leaves a winner with something else to do soon the times he had', () => {
  const path = [pt(34), pt(35)], blow = { ...plan().clashes[0]!, lunge: true };
  for (const kind of ['Spearman', 'Cuirassier']) for (const at of [1250, 1300, 1438, 1600, 1680]) for (const [what, more] of [
    ['marches', (p: CombatPlan) => { p.moves.get(1)!.push({ t0: 1700 + at, t1: 1700 + at + 470, path, from: path[0]!, to: path[1]! }); }],
    ['is struck', (p: CombatPlan) => { p.clashes.push({ ...blow, attacker: 9, defender: 1, from: pt(35), to: pt(34), t: 1700 + at }); }],
  ] as const) {
    const f = victory(kind, p => { more(p); p.total += 2000; }), drawn = (dt: number) => one(f.at(1700 + dt), 1)!, name = `${kind} ${what} at ${at}`;
    expect([drawn(930).clip, drawn(945).clip], name).toEqual([STRIKE, (kind === 'Spearman' ? ADVANCE : WALK)]);
    expect(drawn(600).progress, name).toBeCloseTo(0.48 + 0.52 * 350 / 688, 3);
    const run = player();
    for (let dt = 0; dt < Math.min(at, 1438); dt += 10) expect(run.show(f.at(1700 + dt), 10).get(1)!.turned, `${name}, ${dt}`).toBe(1);
  }
});

it('holds a winning vehicle on its own hex until it drives in, and turns it back its own way, as the turn is planned', () => {
  for (const kind of ['Tank', 'MainBattleTank', 'MechanisedInfantry']) {
    const { p, now } = won(kind, []), blow = p.clashes[0]!.t, f = frame(p, 0, now), run = player(), half = (pt(33).x + pt(34).x) / 2;
    expect([p.clashes[0]!.vehicle, p.clashes[0]!.walksIn], kind).toEqual(['advance', undefined]);
    let turnedAt = Infinity, rest = 0;
    const ways: number[] = [];
    for (let dt = -300; blow + dt < p.total; dt += 10) {
      const row = run.show(f.at(blow + dt), 10).get(1)!, name = `${kind} ${dt}`;
      if (dt >= 0 && dt <= 730) expect(row.rest.x, name).toBeCloseTo(pt(33).x, 1);
      if (dt >= 0) expect(row.clip === WALK, name).toBe(dt >= 730 && dt < 1438);
      if (dt === 1080) expect(row.rest.x, name).toBeLessThan(half);
      if (dt === 1090) expect(row.rest.x, name).toBeGreaterThan(half);
      if (dt >= 1440) expect(row.x, name).toBeCloseTo(pt(34).x, 3);
      if (dt >= 0) ways.push(row.facing * row.turned);
      rest = row.facing * row.turned;
    }
    // It keeps to its line until it slows down, and turns on after it stands.
    expect(ways[0]! - ways[73]!, kind).toBeCloseTo(kind === 'MainBattleTank' ? Math.PI / 36 : 0, 2);
    turnedAt = ways.findIndex((way, i) => i >= 73 && Math.abs(way - ways[73]!) > 0.02) * 10;
    expect(turnedAt, kind).toBeGreaterThan(1250);
    expect(turnedAt, kind).toBeLessThan(1500);
    expect(Math.abs(rest - ways[143]!), kind).toBeGreaterThan(0.3);
  }
});

it('has a winner turned back by the end of a replay at any speed, and eases one who is cut off', () => {
  for (const kind of ['Spearman', 'Cuirassier']) for (const speed of [1, 2, 4, 8, 16]) for (const phase of [0, 0.3, 0.7]) {
    const f = victory(kind), plan = f.at(0).fx!.plan, dt = 1000 / 60, went = dt * speed;
    const quietly = (ended: boolean) => ({ ...f.at(0), fx: undefined, ghosts: undefined, unitPos: new Map(), unitShift: undefined, ...(ended && { ended: plan }) }) as unknown as RenderInput;
    const run = player(), name = `${kind} ${speed} ${phase}`;
    for (let t = 1000 + phase * went; t < plan.total; t += went) run.show(f.at(t), dt);
    const row = run.show(quietly(true), dt).get(1)!;
    expect([row.turned, row.clip], name).toEqual([0, REST]);
    expect(row.x, name).toBeCloseTo(pt(34).x, 3);
    for (const cut of [900, 1100, 1250, 1400, 1500, 1600]) {
      const run = player();
      let was: Row | undefined;
      for (let t = 1000 + phase * went; t <= 1700 + cut; t += went) was = run.show(f.at(t), dt).get(1)!;
      for (let k = 0; k < 40; k++) {
        const row = run.show(quietly(false), dt).get(1)!;
        expect(was!.turned - row.turned, `${name} cut at ${cut}, ${k}`).toBeLessThan(1.5 * dt / 415);
        was = row;
      }
      expect(was!.turned, `${name} cut at ${cut}`).toBe(0);
    }
  }
});

it('does not turn a winner early if he marches on, strikes or is struck soon after', () => {
  const path = [pt(34), pt(35)], blow = { ...plan().clashes[0]!, lunge: true };
  for (const kind of ['Spearman', 'Cuirassier']) for (const [what, at, more] of [1300, 1438, 1500, 1680, 1700, 1800].flatMap(at => ([
    ['marches', (p: CombatPlan) => { p.moves.get(1)!.push({ t0: 1700 + at, t1: 1700 + at + 470, path, from: path[0]!, to: path[1]! }); }],
    ['strikes', (p: CombatPlan) => { p.clashes.push({ ...blow, attacker: 1, defender: null, from: pt(34), to: pt(35), t: 1700 + at + 350 }); }],
    ['is struck', (p: CombatPlan) => { p.clashes.push({ ...blow, attacker: 9, defender: 1, from: pt(35), to: pt(34), t: 1700 + at + 220 }); }],
  ] as const).map(([what, more]) => [what, at, more] as const))) {
    const f = victory(kind, p => { more(p); p.total += 2000; }), run = player();
    let was: Row | undefined;
    for (let dt = 0; dt < 3000; dt += 10) {
      const row = run.show(f.at(1700 + dt), 10).get(1)!, name = `${kind} ${what} at ${at}: ${dt}`;
      if (dt < at && dt > 0 && at < 1690) expect(row.turned, name).toBeGreaterThan(dt <= 1438 ? 0.999 : 0.05);
      if (was && row.clip !== STRIKE && was.clip !== STRIKE) expect(Math.hypot(row.x - was.x, row.y - was.y), name).toBeLessThan((pt(34).x - pt(33).x) * 0.09);
      if (was) expect(Math.abs(row.turned - was.turned), name).toBeLessThan(1.5 * 10 / 215);
      was = row;
    }
    if (at >= 1690) expect(one(f.at(1700 + 1500), 1)!.clip, `${kind} ${what} at ${at}`).toBe((kind === 'Spearman' ? ADVANCE : WALK));
  }
});

it('waits for the one he killed when two bodies lie there', () => {
  const step = (first: boolean) => {
    const p = duel(), other = unit(8, 'Settler', 1, 34);
    p.deaths[first ? 'unshift' : 'push']({ unit: other, t: 1700, seed: 3 }); p.ghosts.set(8, other);
    const row = one(frame(p, 0, killed(34)).at(1700 + 1210), 1)!;
    return [row.clip, row.progress, row.total];
  };
  expect(step(true)).toEqual(step(false));
  expect(step(true)).toEqual([ADVANCE, 1, 3]);
});

it('brings a winner cut off on his way to his place beside another', () => {
  for (const city of [false, true]) for (const cut of [1000, 1100, 1200, 1400]) {
    const f = frame(duel(), 0, v => {
      killed(34)(v); v.units.push(unit(7, 'Settler', 0, 34));
      if (city) v.cities = [{ id: 1, owner: 0, pos: hex(34), population: 5, visible: true, buildings: [], districts: [] }] as never;
    }), p = player();
    let last = { x: 0, y: 0 };
    for (let t = 1700; t <= 1700 + cut; t += 1000 / 60) last = p.show(f.at(t), 1000 / 60).get(1)!;
    const quietly = { ...f.at(0), fx: undefined, ghosts: undefined, unitPos: new Map(), unitShift: undefined } as unknown as RenderInput;
    const place = one(quietly, 1)!;
    for (let k = 0; k < 60; k++) {
      const row = p.show(quietly, 1000 / 60).get(1)!;
      expect(Math.hypot(row.x - last.x, row.y - last.y), `${city} ${cut} ${k}`).toBeLessThan((pt(34).x - pt(33).x) * 0.15);
      last = row;
    }
    expect(last.x).toBeCloseTo(place.x, 1);
    expect(last.y).toBeCloseTo(place.y, 1);
  }
});

it('carries a winner cut off on his way into his next march', () => {
  const far = pt(34).x - pt(33).x;
  for (const [to, first] of [[35, 0], [35, 0.02], [50, 0]] as const) for (const cut of [1000, 1100, 1200, 1400]) for (const still of [false, true]) {
    const f = frame(duel(), 0, killed(34)), p = player(), seen = (input: RenderInput) => Object.assign(input, { reducedMotion: still });
    let last = { x: 0, y: 0 };
    for (let t = 1700; t <= 1700 + cut; t += 1000 / 60) last = p.show(seen(f.at(t)), 1000 / 60).get(1)!;
    const { view } = frame(plan(), 0, killed(to)), path = [hex(34), hex(to)];
    for (let k = 0; k <= 50; k++) {
      const share = Math.min(1, first + k / 30), a = pt(34), b = pt(to), on = { x: a.x + (b.x - a.x) * share, y: a.y + (b.y - a.y) * share };
      const row = p.show(seen({ view, cam: { zoom: 2 }, unitPos: share < 1 ? new Map([[1, on]]) : new Map(), walks: share < 1 ? new Map([[1, { path, share, elapsed: share }]]) : undefined } as unknown as RenderInput), 1000 / 60).get(1)!;
      if (still) { if (share < 1) expect(Math.hypot(row.rest.x - on.x, row.rest.y - on.y)).toBeLessThan(0.01); }
      else expect(Math.hypot(row.x - last.x, row.y - last.y), `${to} ${first} ${cut} ${k}`).toBeLessThan(far * 0.15);
      last = row;
    }
    expect(last.x).toBeCloseTo(pt(to).x, 1);
    expect(last.y).toBeCloseTo(pt(to).y, 1);
  }
});

it('eases a winner out of a shove when his fight is cut off, and stops him at once when motion is turned off', () => {
  const far = pt(34).x - pt(33).x;
  for (const mounted of [false, true]) for (const struck of [950, 1000, 1150]) for (let cut = struck + 20; cut < 1438; cut += 40) for (const off of [undefined, 0, 6]) {
    const p = duel(), winner = unit(1, mounted ? 'Cuirassier' : 'Spearman', 0, 34);
    p.clashes.push({ ...p.clashes[0]!, attacker: 9, defender: 1, from: pt(35), to: pt(34), t: 1700 + struck, lunge: true });
    const f = frame(p, 0, v => { killed(34)(v); v.units[0] = winner; v.units = v.units.filter(u => u.id !== 9).concat(unit(9, 'Horseman', 1, 35)); }), run = player();
    let last = { x: 0, y: 0 };
    for (let t = 1700; t <= 1700 + cut; t += 1000 / 60) last = run.show(f.at(t), 1000 / 60).get(1)!;
    const quietly = { ...f.at(0), fx: undefined, ghosts: undefined, unitPos: new Map(), unitShift: undefined } as unknown as RenderInput;
    for (let k = 0; k < 60; k++) {
      const still = off !== undefined && k >= off, row = run.show({ ...quietly, reducedMotion: still }, 1000 / 60), at = row.get(1)!;
      if (still) { expect(at.x, `${mounted} ${struck} ${cut} ${off} ${k}`).toBeCloseTo(pt(34).x, 3); expect(row.settling).toBe(false); }
      else expect(Math.hypot(at.x - last.x, at.y - last.y), `${mounted} ${struck} ${cut} ${k}`).toBeLessThan(far * 0.15);
      last = at;
    }
    expect(last.x).toBeCloseTo(pt(34).x, 1);
    expect(last.y).toBeCloseTo(pt(34).y, 1);
  }
});

it('never jumps a winner on his way in, whoever strikes or kills him then', () => {
  const far = pt(34).x - pt(33).x;
  for (const mounted of [false, true]) for (const fatal of [false, true]) for (let dt = 400; dt <= 1700; dt += 50) {
    const p = duel(), at = 1700 + dt, winner = unit(1, mounted ? 'Cuirassier' : 'Spearman', 0, 34);
    p.clashes.push({ ...p.clashes[0]!, attacker: 9, defender: 1, from: pt(35), to: pt(34), t: at, lunge: !fatal });
    if (fatal) { p.deaths.push({ unit: winner, t: at, seed: 2, atContact: true }); p.ghosts.set(1, winner); }
    const f = frame(p, 0, v => { killed(34)(v); v.units[0] = winner; v.units = v.units.filter(u => u.id !== 9 && (!fatal || u.id !== 1)).concat(unit(9, 'Spearman', 1, 35)); });
    const run = player();
    let last: number | undefined, rest = NaN;
    // Until he has arrived and recovered, or has nearly faded away.
    for (let t = 1700; t < (fatal ? at + 1000 : Math.max(at + 900, 1700 + 1500)); t += 1000 / 60) {
      const row = run.show(f.at(t), 1000 / 60).get(1)!;
      // A glide over a whole hex peaks near a tenth of it a frame. A shove adds a little.
      if (last !== undefined) expect(Math.abs(row.rest.x - last), `${mounted} ${fatal} ${dt} at ${t - 1700}`).toBeLessThan(far / 8);
      last = row.rest.x; rest = row.rest.x;
    }
    expect(rest).toBeCloseTo(pt(34).x, 1);
  }
});

it('brings a winner cut off half-way to his place without a jump', () => {
  const f = frame(duel(), 0, killed(34)), p = player();
  let last = 0;
  for (let t = 1700; t <= 1700 + 1150; t += 1000 / 60) last = p.show(f.at(t), 1000 / 60).get(1)!.x;
  expect(pt(34).x - last).toBeGreaterThan(10);
  // The replay was skipped, or the next turn began.
  const quietly = { ...f.at(0), fx: undefined, ghosts: undefined, unitPos: new Map(), unitShift: undefined } as unknown as RenderInput;
  for (let k = 0; k < 40; k++) {
    const x = p.show(quietly, 1000 / 60).get(1)!.x;
    expect(x).toBeGreaterThanOrEqual(last - 1e-3);
    expect(x - last).toBeLessThan((pt(34).x - pt(33).x) / 8);
    last = x;
  }
  expect(last).toBeCloseTo(pt(34).x, 3);
});

it('leaves the winner time for the next wind-up', () => {
  const p = duel(), next = 3150;
  p.clashes.push({ ...p.clashes[0]!, from: pt(34), to: pt(35), defender: null, t: next, lunge: true });
  const f = frame(p, 0, killed(34));
  const start = one(f.at(next - 350), 1)!;
  expect(start.x).toBeCloseTo(pt(34).x, 4);
  expect([start.clip, start.progress]).toEqual([STRIKE, 0]);
  expect(one(f.at(next), 1)!.progress).toBe(Math.fround(0.35));
});

it('only aims at the visible defender, even beside a hidden one or after a cached lookup', () => {
  const shot = { ...plan().shots[1]!, target: 4, to: pt(38), fieldCannon: true as const };
  const f = frame(bare({ shots: [shot] }), shot.launch + shot.flight, view => {
    view.units.push(unit(10, 'Tank', 1, 39));
    view.tiles[39]!.visible = false;
  });
  const shown = player().show(f);
  expect(shown.has(10)).toBe(false);
  const input = { ...f, modeledUnits: shown };
  const visible = defenderAtContact(input, shot);
  expect(visible?.x).toBeCloseTo(shown.get(4)!.x);
  expect(defenderAtContact(input, { ...shot, target: 10 })).toBeNull();
  expect(defenderAtContact({ ...input, modeledUnits: new Map() }, shot)).toBeNull();
  expect(defenderAtContact({ ...input, view: { ...f.view, me: 1 } }, shot)).toBeNull();
});

it('keeps full squad health before a blow, updates after non-lethal contact, and holds pre-lethal squad size through a fall', () => {
  const p = plan();
  p.hp.set('u2', [{ t: -Infinity, hp: 100 }, { t: 1700, hp: 40 }]);
  p.hp.set('u6', [{ t: -Infinity, hp: 100 }, { t: 740, hp: 0 }]);
  p.hp.set('u4', [{ t: -Infinity, hp: 100 }, { t: 300, hp: 60 }, { t: 1200, hp: 20 }]);
  const f = frame(p, 0, view => {
    // Post-turn view already reflects final post-fight HP.
    view.units.find(u => u.id === 2)!.hp = 40;
    view.units.find(u => u.id === 4)!.hp = 20;
  });
  const poser = unitPoser();
  const hpOf = (pieces: ReturnType<typeof poser.cast>, id: number) => {
    const piece = pieces?.find(u => u.id === id);
    return piece ? (piece.hp ?? 100) : undefined;
  };

  // Before any blow lands (t = 0): survivor, dying unit, and twice-hit unit all start at full health (100).
  const initial = poser.cast(f.at(0));
  expect(initial).toBeDefined();
  expect(hpOf(initial, 2)).toBe(100);
  expect(hpOf(initial, 6)).toBe(100);
  expect(hpOf(initial, 4)).toBe(100);

  // While no unit crosses a squad health threshold, cast() returns undefined (no redundant update_units).
  expect(poser.cast(f.at(200))).toBeUndefined();

  // After first blow on u4 finishes draining (300 + 380 = 680): u4 is at 60 (3-figure band) while u2 and u6 stay full.
  const afterFirstHit = poser.cast(f.at(700));
  expect(afterFirstHit).toBeDefined();
  expect(hpOf(afterFirstHit, 4)).toBe(60);
  expect(hpOf(afterFirstHit, 6)).toBe(100);
  expect(hpOf(afterFirstHit, 2)).toBe(100);

  // Lethal blow on u6 (100 -> 0 at t = 740): u6 holds at 100 through its fall so all 4 soldiers fall together,
  // and cast() sends no extra packet for its lethal drain.
  expect(poser.cast(f.at(740))).toBeUndefined();
  expect(poser.cast(f.at(900))).toBeUndefined();
  expect(poser.cast(f.at(1150))).toBeUndefined();

  // After second blow on u4 finishes draining (1200 + 380 = 1580): u4 drops to 20 (1-figure band),
  // u6 still holds at 100 through its fall, and u2 still awaits its blow.
  const afterSecondHit = poser.cast(f.at(1600));
  expect(afterSecondHit).toBeDefined();
  expect(hpOf(afterSecondHit, 4)).toBe(20);
  expect(hpOf(afterSecondHit, 6)).toBe(100);
  expect(hpOf(afterSecondHit, 2)).toBe(100);

  // After blow on survivor u2 finishes draining (1700 + 380 = 2080): u2 drops to 40 (2-figure band).
  const afterSurvivorHit = poser.cast(f.at(2100));
  expect(afterSurvivorHit).toBeDefined();
  expect(hpOf(afterSurvivorHit, 2)).toBe(40);
  expect(hpOf(afterSurvivorHit, 4)).toBe(20);
});

it('drops a squad on a non-lethal hit and holds the remaining soldiers together through a later lethal fall', () => {
  const p = plan();
  p.deaths = [{ unit: unit(6, 'Crossbowman', 1, 42), t: 900, seed: 1 }];
  p.hp.set('u6', [{ t: -Infinity, hp: 100 }, { t: 300, hp: 60 }, { t: 900, hp: 0 }]);
  const f = frame(p, 0);
  const poser = unitPoser();
  const hpOf = (pieces: ReturnType<typeof poser.cast>, id: number) => {
    const piece = pieces?.find(u => u.id === id);
    return piece ? (piece.hp ?? 100) : undefined;
  };

  // Full 4-figure squad before the first blow.
  const initial = poser.cast(f.at(0));
  expect(hpOf(initial, 6)).toBe(100);

  // Non-lethal first hit (100 -> 60 at t = 300) drops the squad to 3 figures once drained.
  const afterWound = poser.cast(f.at(700));
  expect(afterWound).toBeDefined();
  expect(hpOf(afterWound, 6)).toBe(60);

  // Subsequent lethal blow (60 -> 0 at t = 900) sends no further packet so all 3 surviving soldiers fall together.
  expect(poser.cast(f.at(900))).toBeUndefined();
  expect(poser.cast(f.at(1100))).toBeUndefined();
  expect(poser.cast(f.at(1350))).toBeUndefined();
});
