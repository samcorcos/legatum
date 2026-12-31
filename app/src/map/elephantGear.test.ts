import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { expect, it } from 'vitest';
import { isWaterTerrain } from '../data';
import { hexAt } from '../hex';
import type { Terrain, UnitView } from '../types';
import { fxUnits, world, type CombatPlan, type Pt } from './combatFx';
import { HEX_SIZE } from './grid';
import type { RenderInput } from './render';
import { ELEPHANT_ASIDE } from './unitModel';
import { POSE_WIDTH } from './poseWidth';
import { unitPoser } from './unitPoses';

// The War Elephant is long enough to go through the siege gear beside it. This plays whole blows with the game's own clock and places,
// down to the turn back to rest, and measures how much of the shipped models' surfaces cross.

const packs = resolve(__dirname, '../../../assets/tabletop');
type Tri = Float64Array;
interface Level { corners: [number, number]; indices: [number, number] }
function load(name: string) {
  const file = (f: string) => { const b = readFileSync(join(packs, name, f)); return b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer; };
  const list = JSON.parse(readFileSync(join(packs, name, 'manifest.json'), 'utf8'));
  const bones: number = list.bones ?? 0;
  return { list, bones, mesh: new DataView(file('mesh.v')), index: new Uint16Array(file('mesh.i')), skin: bones ? new Uint8Array(file('skin.v')) : null, poses: bones ? new Float32Array(file('poses.f32')) : null };
}
type Pack = ReturnType<typeof load>;
const CORNER = 24;

/** Nine numbers a triangle: a model at a pose row (between two, a mix), turned and set down. */
function triangles(p: Pack, model: string, level: number, row: number, turn: number, at: Pt): Tri {
  const levels = p.list.models[model].levels as Level[], { corners: [first, count], indices: [from, n] } = levels[Math.min(level, levels.length - 1)]!;
  const placed = new Float64Array(count * 3), [c, s] = [Math.cos(turn), Math.sin(turn)];
  const low = Math.floor(row), share = row - low, step = p.bones * 12, last = p.poses ? p.poses.length / step - 1 : 0;
  for (let i = 0; i < count; i++) {
    const o = (first + i) * CORNER, v = [p.mesh.getFloat32(o, true), p.mesh.getFloat32(o + 4, true), p.mesh.getFloat32(o + 8, true), 1];
    let out = [v[0]!, v[1]!, v[2]!];
    if (p.poses) {
      out = [0, 0, 0];
      for (let k = 0; k < 4; k++) {
        const weight = p.skin![(first + i) * 8 + 4 + k]! / 255, bone = p.skin![(first + i) * 8 + k]! * 12;
        if (weight) for (let r = 0; r < 3; r++) for (let q = 0; q < 4; q++) {
          const a = p.poses[low * step + bone + r * 4 + q]!, b = p.poses[Math.min(low + 1, last) * step + bone + r * 4 + q]!;
          out[r]! += weight * (a + (b - a) * share) * v[q]!;
        }
      }
    }
    placed.set([c * out[0]! - s * out[1]! + at.x, s * out[0]! + c * out[1]! + at.y, out[2]!], i * 3);
  }
  const tris = new Float64Array(n * 3);
  for (let i = 0; i < n; i++) tris.set(placed.subarray(p.index[from + i]! * 3, p.index[from + i]! * 3 + 3), i * 3);
  return tris;
}

/** Where the edge from corner `i` of triangle `a` meets triangle `b`. */
function meet(A: Tri, a: number, i: number, B: Tri, b: number): number[] | undefined {
  const p = a + i * 3, q = a + (i + 1) % 3 * 3, d = [0, 1, 2].map(k => A[q + k]! - A[p + k]!);
  const e = [0, 1, 2].map(k => B[b + 3 + k]! - B[b + k]!), f = [0, 1, 2].map(k => B[b + 6 + k]! - B[b + k]!), s = [0, 1, 2].map(k => A[p + k]! - B[b + k]!);
  const cross = (u: number[], v: number[]) => [u[1]! * v[2]! - u[2]! * v[1]!, u[2]! * v[0]! - u[0]! * v[2]!, u[0]! * v[1]! - u[1]! * v[0]!];
  const dot = (u: number[], v: number[]) => u[0]! * v[0]! + u[1]! * v[1]! + u[2]! * v[2]!;
  const h = cross(d, f), det = dot(e, h);
  if (Math.abs(det) < 1e-12) return;
  const u = dot(s, h) / det, g = cross(s, e), v = dot(d, g) / det, t = dot(f, g) / det;
  return u >= 0 && v >= 0 && u + v <= 1 && t >= 0 && t <= 1 ? [0, 1, 2].map(k => A[p + k]! + t * d[k]!) : undefined;
}
/** The whole length of the lines where two models cross above the stone, in world units. */
function crossing(A: Tri, B: Tri): number {
  const STONE = 2.8;
  const box = (T: Tri, t: number, k: number) => [Math.min(T[t + k]!, T[t + 3 + k]!, T[t + 6 + k]!), Math.max(T[t + k]!, T[t + 3 + k]!, T[t + 6 + k]!)] as const;
  const all = [0, 1, 2].map(k => { let lo = Infinity, hi = -Infinity; for (let i = k; i < A.length; i += 3) { lo = Math.min(lo, A[i]!); hi = Math.max(hi, A[i]!); } return [lo, hi] as const; });
  const apart = (x: readonly [number, number], y: readonly [number, number]) => x[0] > y[1] || y[0] > x[1];
  let sum = 0;
  for (let b = 0; b < B.length; b += 9) {
    const own = [0, 1, 2].map(k => box(B, b, k));
    if (own.some((x, k) => apart(x, all[k]!))) continue;
    for (let a = 0; a < A.length; a += 9) {
      if (apart(box(A, a, 0), own[0]!) || apart(box(A, a, 1), own[1]!) || apart(box(A, a, 2), own[2]!)) continue;
      const ends = [0, 1, 2].flatMap(i => [meet(A, a, i, B, b), meet(B, b, i, A, a)]).filter(x => x !== undefined);
      let long = 0;
      for (const x of ends) for (const y of ends) if ((x[2]! + y[2]!) / 2 > STONE) long = Math.max(long, Math.hypot(x[0]! - y[0]!, x[1]! - y[1]!, x[2]! - y[2]!));
      sum += long;
    }
  }
  return sum;
}

const elephant = load('unit-elephant'), gearPack = load('siege-gear');
const ME = 18, hex = (i: number) => hexAt(i, 8), middle = world(hex(ME));
/** The hexes round it: east, south-east, south-west, west, north-west, north-east. */
const SIDES = ['E', 'SE', 'SW', 'W', 'NW', 'NE'].map((name, i) => ({ name, x: Math.cos(i * Math.PI / 3) * HEX_SIZE * Math.sqrt(3), y: Math.sin(i * Math.PI / 3) * HEX_SIZE * Math.sqrt(3) }));
const CONTACT = 400;

interface Scene { town?: boolean; stack?: 0 | 1; turn?: number; zoom?: number; faction?: string; size?: number; tile?: { terrain?: Terrain; [key: string]: unknown }; met?: boolean }
/** What the poser sends the board, frame by frame, from before a blow until all is at rest. */
function* played(scene: Scene, side: { x: number; y: number }, struck: boolean, every = 50) {
  const { town = false, stack, turn = 0, zoom = 1.25, faction = 'India', size = 1.05, tile = {}, met = true } = scene;
  const unit = (id: number, kind: string, owner: number, tile: number) => ({ id, kind, owner, pos: hex(tile), hp: 100, military: true, siege: id === 5 }) as unknown as UnitView;
  const view = {
    width: 8, height: 5, me: 1, team: 1, turn: 4, finished: false, diplomacy: { met: met ? [0, 1] : [1], strangers: met ? [] : [0], relations: [] },
    tiles: Array.from({ length: 40 }, (_, i) => ({ visible: true, explored: true, terrain: 'Grassland', ...(i === ME && tile) })),
    players: [{ id: 0, team: 0, faction, era: 3 }, { id: 1, team: 1, faction: 'Rome', era: 3 }],
    cities: town ? [{ pos: hex(ME) }] : [], barbarian_camps: [], research: { known: [] },
    units: [unit(5, 'Knight', 0, ME), ...(stack === undefined ? [] : [unit(stack === 0 ? 9 : 2, 'Spearman', 0, ME)])],
  } as unknown as RenderInput['view'];
  const far = { x: middle.x + side.x, y: middle.y + side.y };
  const clash = struck ? { attacker: null, defender: 5, from: far, to: middle } : { attacker: 5, defender: null, from: middle, to: far };
  const plan: CombatPlan = { seat: 1, turn: 4, volley: 0, stepMs: 280, total: 2000, shots: [], deaths: [], ghosts: new Map(), captures: [], loots: [], intercepts: [],
    clashes: [{ ...clash, t: CONTACT, lunge: true, mounted: true, guns: false, atCity: false, hit: struck, seed: 1 }],
    wallBars: new Map(), breaches: [], moves: new Map(), cueDelay: new Map(), hp: new Map() };
  // The poser never asks the board: it would look through every town and wonder, for each piece on each frame.
  // `Board::stand` in crates/render/src/board.rs, for a town of this size without Walls (`scale` in board/towns.rs).
  const stand = ({ x, y }: Pt): Pt => {
    const k = Math.min(1, Math.hypot(x - middle.x, y - middle.y) / 31), out = town ? (3 + 21 * size) * (1 - k * k * (3 - 2 * k)) : 0, a = turn * Math.PI / 180;
    return { x: x - Math.sin(a) * out, y: y + Math.cos(a) * out };
  };
  const cam = { x: 0, y: 0, zoom, table: { lean: 50, turn, board: {} } };
  const poser = unitPoser();
  for (let t = 0; t <= 1500; t += every) {
    const fx = fxUnits(plan, t), input = { view, cam, width: 1000, height: 600, fx: { plan, t }, unitPos: fx.pos, unitShift: fx.shift, ghosts: fx.ghosts } as unknown as RenderInput;
    const cast = poser.cast(input);
    if (cast) expect(cast.find(p => p.id === 5)).toMatchObject({ gear: 'siege-tower', faction: met ? faction : null });
    const { rows } = poser.pose(input, t);
    for (let i = 0; i < rows.length; i += POSE_WIDTH) if (view.units[rows[i]!]!.id === 5) {
      const [, , x, y, facing, turned, clip, progress, , , , gx, gy] = rows.slice(i, i + POSE_WIDTH) as unknown as number[];
      const rest: number = elephant.list.base.rest, { first, count } = elephant.list.clips.strike, off = facing! - rest;
      yield { t: t - CONTACT, sent: [...rows.slice(i, i + POSE_WIDTH)], posed: { x: x!, y: y! }, at: stand({ x: x!, y: y! }), gear: { x: gx!, y: gy! },
        turn: rest + Math.atan2(Math.sin(off), Math.cos(off)) * turned!, row: clip === 2 ? first + progress! * (count - 1) : 0 };
    }
  }
}
/** Every frame in which more than `slack` of the elephant is in its gear. */
function met(scene: Scene, level: number, slack = 0.5, gears = ['siege-tower', 'ladders'], sides = SIDES) {
  const out: string[] = [];
  for (const struck of [false, true]) for (const side of sides) for (const f of played(scene, side, struck)) {
    if (Math.hypot(f.gear.x - f.at.x, f.gear.y - f.at.y) > 34) continue;
    const body = triangles(elephant, 'elephant', level, f.row, f.turn, f.at);
    for (const g of gears) {
      const long = crossing(triangles(gearPack, g, Math.min(level, 1), 0, 0, f.gear), body);
      if (long > slack) out.push(`${g}, ${struck ? 'struck from' : 'striking'} ${side.name}, ${f.t} ms: ${long.toFixed(1)}`);
    }
  }
  return out;
}

it.each([0, 1, 2])('keeps out of its own siege gear on open ground, through a blow and back to rest, at level %i of detail', level => {
  expect(met({}, level)).toEqual([]);
}, 60_000);

it('would go through it from any other rider\'s places', () => {
  // The poses of a Roman Knight, with the elephant's model.
  for (const side of ['W', 'NW', 'NE']) expect(met({ faction: 'Rome' }, 2, 10, ['siege-tower'], SIDES.filter(s => s.name === side)), side).not.toEqual([]);
}, 60_000);

const elsewhere: [string, Scene][] = [
  ['in a town', { town: true }], ['first of two in a town', { town: true, stack: 0 }], ['second of two in a town', { town: true, stack: 1 }],
  ['first of two on open ground', { stack: 0 }], ['second of two on open ground', { stack: 1 }],
  ['on a natural wonder', { tile: { wonder: 'Uluru' } }], ['at sea', { tile: { terrain: 'Coast' } }], ['for a seat that has not met its empire', { met: false }], ['on a landmark', { tile: { landmark: { building: 'MaribDam', city: 1, of: 0 } } }],
];
const elephantToHorse = 0.65 / 0.85;
it.each(elsewhere)('stands, charges and keeps its gear as any other rider does %s', (_, scene) => {
  for (const side of SIDES) for (const struck of [false, true]) {
    const own = [...played(scene, side, struck)], other = [...played({ ...scene, faction: 'Rome' }, side, struck)];
    expect(own.length).toBeGreaterThan(20);
    // Only the shove from rest and lean change, and only when this seat actually sees an elephant.
    const visible = scene.met !== false && !isWaterTerrain(scene.tile?.terrain);
    const expected = other.map(({ sent }) => {
      if (!struck || !visible) return sent;
      const row: unknown[] = [...sent];
      for (const i of [2, 3, 15, 16]) {
        const rest = i < 4 ? sent[i + 11]! : 0;
        row[i] = expect.closeTo(rest + (sent[i]! - rest) * elephantToHorse, 3);
      }
      return row;
    });
    expect(own.map(f => f.sent), `${side.name}, ${struck}`).toEqual(expected);
  }
});

it('gives less ground than a horse on the same line of impact', () => {
  const moves = (faction: string, side: { x: number; y: number }) => { const all = [...played({ faction }, side, true)].map(f => f.posed); return all.map(p => [p.x - all[0]!.x, p.y - all[0]!.y]); };
  for (const side of SIDES) {
    const own = moves('India', side), other = moves('Rome', side);
    expect(Math.max(...other.map(([x, y]) => Math.hypot(x!, y!))), side.name).toBeGreaterThan(5);
    own.forEach((p, k) => expect(Math.hypot(p[0]! - other[k]![0]! * elephantToHorse, p[1]! - other[k]![1]! * elephantToHorse), `${side.name}, frame ${k}`).toBeLessThan(0.001));
  }
});

/** A Knight goes one hex east, from rest to rest. The view already has it where it is going. */
function* crossed(from: string, to: string, faction: string, met = true) {
  const start = world(hex(ME)), end = world(hex(ME + 1));
  const view = {
    width: 8, height: 5, me: 1, team: 1, turn: 4, finished: false, diplomacy: { met: met ? [0, 1] : [1], strangers: met ? [] : [0], relations: [] },
    tiles: Array.from({ length: 40 }, (_, i) => ({ visible: true, explored: true, terrain: i === ME ? from : i === ME + 1 ? to : 'Grassland' })),
    players: [{ id: 0, team: 0, faction, era: 3 }, { id: 1, team: 1, faction: 'Rome', era: 3 }], cities: [], barbarian_camps: [], research: { known: [] },
    units: [{ id: 5, kind: 'Knight', owner: 0, pos: hex(ME + 1), hp: 100, military: true, siege: true }],
  } as unknown as RenderInput['view'];
  const cam = { x: 0, y: 0, zoom: 1.25, table: { lean: 50, turn: 0, board: {} } }, poser = unitPoser();
  let casts = 0;
  for (let t = -200; t <= 3000; t += 20) {
    const share = Math.max(0, Math.min(1, t / 1000)), at = { x: start.x + (end.x - start.x) * share, y: start.y + (end.y - start.y) * share };
    const input = { view, cam, width: 1000, height: 600, unitPos: new Map(share < 1 ? [[5, at]] : []), walks: new Map([[5, { path: [hex(ME), hex(ME + 1)], share, elapsed: share }]]) } as unknown as RenderInput;
    if (poser.cast(input)) casts++;
    const sent = [...poser.pose(input, t + 200).rows];
    yield { t, sent, home: sent[1]!, off: { x: sent[2]! - at.x, y: sent[3]! - at.y }, casts };
  }
}
it.each([['Coast', 'Grassland'], ['Grassland', 'Coast'], ['Ocean', 'Grassland'], ['Coast', 'Coast'], ['Grassland', 'Grassland']])('makes room only while it is drawn on land, on its way from %s to %s', (from, to) => {
  const own = [...crossed(from, to, 'India')], other = [...crossed(from, to, 'Rome')], wet = (home: number) => (home === ME ? from : to) !== 'Grassland';
  expect(own.map(f => f.home)).toEqual(other.map(f => f.home));
  expect(new Set(own.map(f => f.home))).toEqual(new Set([ME, ME + 1]));
  // The board was given its pieces once.
  expect(own.at(-1)!.casts).toBe(1);
  const firstLand = own.findIndex(f => !wet(f.home));
  own.forEach((f, k) => {
    // Before it first stands on land nothing tells it from any other ship.
    if (firstLand < 0 || k < firstLand) expect(f.sent, `${f.t} ms`).toEqual(other[k]!.sent);
    // It never jumps aside: 7.2 units take several frames, on top of its own walk.
    // Between the water and the land another piece takes over, and the boat is ahead of him or behind.
    if (k && wet(f.home) === wet(own[k - 1]!.home)) expect(Math.hypot(f.off.x - own[k - 1]!.off.x, f.off.y - own[k - 1]!.off.y), `${f.t} ms`).toBeLessThan(3);
  });
  const last = own.at(-1)!;
  if (wet(ME + 1)) expect(last.sent).toEqual(other.at(-1)!.sent);
  else expect([last.off.x, last.off.y]).toEqual([expect.closeTo(ELEPHANT_ASIDE.x, 3), expect.closeTo(ELEPHANT_ASIDE.y, 3)]);
  // Of an empire this seat has not met, it is any Knight all the way.
  expect([...crossed(from, to, 'India', false)].map(f => f.sent)).toEqual([...crossed(from, to, 'Rome', false)].map(f => f.sent));
});

/** How far it goes toward a side from where it stood, and from the middle of its hex. */
function charge(scene: Scene, side: typeof SIDES[number]) {
  const d = Math.hypot(side.x, side.y), all = [...played(scene, side, false)].map(f => ((f.posed.x - middle.x) * side.x + (f.posed.y - middle.y) * side.y) / d);
  return { gone: Math.max(...all) - all[0]!, deep: Math.max(...all) };
}
it('charges all the way to the edge of its hex from a town, its gear in the way or not', () => {
  for (const side of SIDES) expect(charge({ town: true }, side).gone, side.name).toBeCloseTo(HEX_SIZE * Math.sqrt(3) / 2, 0);
});
it('charges as deep on open ground as any other rider, though it stands aside, and its gear stays put', () => {
  for (const side of SIDES) {
    const own = charge({}, side), other = charge({ faction: 'Rome' }, side);
    expect(own.deep, side.name).toBeLessThan(other.deep + 0.1);
    expect(own.deep, side.name).toBeGreaterThan(other.deep - 7);
    expect(own.gone, side.name).toBeGreaterThan(24);
  }
  const [first, ...rest] = [...played({}, SIDES[3]!, false)], [other] = played({ faction: 'Rome' }, SIDES[3]!, false);
  expect([first!.posed.x - other!.posed.x, first!.posed.y - other!.posed.y]).toEqual([ELEPHANT_ASIDE.x, ELEPHANT_ASIDE.y].map(v => expect.closeTo(v, 3)));
  for (const f of rest) expect(Math.hypot(f.gear.x - first!.gear.x, f.gear.y - first!.gear.y)).toBeLessThan(0.01);
});

it.each([234, 240, 245])('in the largest town turned %i, leaves its tower clear of an elephant in the hex to the north-east', turn => {
  // The second place of two there, seen at 1.25x.
  const at = { x: middle.x + 18 * Math.sqrt(3) - 16.704, y: middle.y - 54 + 4.32 };
  const tower = triangles(gearPack, 'siege-tower', 1, 0, 0, played({ town: true, turn, size: 1.32 }, SIDES[3]!, true).next().value!.gear);
  expect(crossing(tower, triangles(elephant, 'elephant', 1, 0, elephant.list.base.rest, at))).toBe(0);
});

it('leaves its gear on open ground clear of every piece at rest on open ground round it', () => {
  const others = [[load('unit-foot'), 'foot'], [load('unit-horseman'), 'horseman'], [elephant, 'elephant']] as const;
  const { gear } = played({}, SIDES[3]!, true).next().value!;
  for (const name of ['siege-tower', 'ladders']) {
    const own = triangles(gearPack, name, 1, 0, 0, gear);
    for (const side of SIDES) for (const [x, y] of [[0, 0], [16.7, -4.3], [-16.7, 4.3]] as const) for (const [pack, model] of others) {
      const at = { x: middle.x + side.x + x, y: middle.y + side.y + y };
      expect(crossing(own, triangles(pack, model, 1, 0, pack.list.base.rest, at)), `${name}, ${model} ${side.name} ${x}`).toBeLessThan(0.5);
    }
  }
}, 60_000);
