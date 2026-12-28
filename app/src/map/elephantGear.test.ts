import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { expect, it } from 'vitest';
import { hexAt } from '../hex';
import type { UnitView } from '../types';
import { fxUnits, world, type CombatPlan, type Pt } from './combatFx';
import { HEX_SIZE } from './grid';
import type { RenderInput } from './render';
import { ELEPHANT_ASIDE } from './unitModel';
import { POSE_WIDTH, unitPoser } from './unitPoses';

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

interface Scene { town: boolean; stack?: 0 | 1; turn: number; zoom?: number; faction?: string; size?: number }
/** What the poser sends the board, frame by frame, from before a blow until all is at rest. */
function* played(scene: Scene, side: { x: number; y: number }, struck: boolean, every = 50) {
  const { town, stack, turn, zoom = 1.25, faction = 'India', size = 1.05 } = scene;
  const unit = (id: number, kind: string, owner: number, tile: number) => ({ id, kind, owner, pos: hex(tile), hp: 100, military: true, siege: id === 5 }) as unknown as UnitView;
  const view = {
    width: 8, height: 5, me: 1, turn: 4,
    tiles: Array.from({ length: 40 }, () => ({ visible: true, explored: true, terrain: 'Grassland' })),
    players: [{ id: 0, faction, era: 3 }, { id: 1, faction: 'Rome', era: 3 }],
    cities: town ? [{ pos: hex(ME) }] : [], barbarian_camps: [], research: { known: [] },
    units: [unit(5, 'Knight', 0, ME), ...(stack === undefined ? [] : [unit(stack === 0 ? 9 : 2, 'Spearman', 0, ME)])],
  } as unknown as RenderInput['view'];
  const far = { x: middle.x + side.x, y: middle.y + side.y };
  const clash = struck ? { attacker: null, defender: 5, from: far, to: middle } : { attacker: 5, defender: null, from: middle, to: far };
  const plan: CombatPlan = { seat: 1, turn: 4, volley: 0, stepMs: 280, total: 2000, shots: [], deaths: [], ghosts: new Map(), captures: [], loots: [], intercepts: [],
    clashes: [{ ...clash, t: CONTACT, lunge: true, mounted: true, guns: false, atCity: false, hit: struck, seed: 1 }],
    wallBars: new Map(), breaches: [], moves: new Map(), cueDelay: new Map(), hp: new Map() };
  // `Board::stand` in crates/render/src/board.rs, for a town of this size (`scale` in board/towns.rs).
  const stand = ({ x, y }: Pt): Pt => {
    const k = Math.min(1, Math.hypot(x - middle.x, y - middle.y) / 31), out = town ? (3 + 21 * size) * (1 - k * k * (3 - 2 * k)) : 0, a = turn * Math.PI / 180;
    return { x: x - Math.sin(a) * out, y: y + Math.cos(a) * out };
  };
  const cam = { x: 0, y: 0, zoom, table: { lean: 50, turn, board: { stand: (_: unknown, _w: number, _h: number, at: Pt) => stand(at) } } };
  const poser = unitPoser();
  for (let t = 0; t <= 1500; t += every) {
    const fx = fxUnits(plan, t), input = { view, cam, width: 1000, height: 600, fx: { plan, t }, unitPos: fx.pos, unitShift: fx.shift, ghosts: fx.ghosts } as unknown as RenderInput;
    const cast = poser.cast(input);
    if (cast) expect(cast.find(p => p.id === 5)?.gear).toBe('siege-tower');
    const { rows } = poser.pose(input, t);
    for (let i = 0; i < rows.length; i += POSE_WIDTH) if (view.units[rows[i]!]!.id === 5) {
      const [, , x, y, facing, turned, clip, progress, , , , gx, gy] = rows.slice(i, i + POSE_WIDTH) as unknown as number[];
      const rest: number = elephant.list.base.rest, { first, count } = elephant.list.clips.strike, off = facing! - rest;
      yield { t: t - CONTACT, posed: { x: x!, y: y! }, at: stand({ x: x!, y: y! }), gear: { x: gx!, y: gy! },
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

const TURNS = [0, 45, 90, 135, 180, 225, 270, 315];
it.each(TURNS)('keeps out of its own siege gear in a town, through a blow and back to rest, with the table turned %i', turn => {
  expect(met({ town: true, turn }, 2)).toEqual([]);
}, 60_000);
it.each([0, 1])('and close up, at level %i of detail', level => {
  for (const turn of [0, 270]) expect(met({ town: true, turn }, level)).toEqual([]);
  expect(met({ town: false, turn: 0 }, level)).toEqual([]);
}, 60_000);
it('and on open ground', () => expect(met({ town: false, turn: 0 }, 2)).toEqual([]), 60_000);
it.each([0, 1] as const)('and in a shared hex, in place %i', stack => {
  for (const zoom of [0.62, 1.25, 2.4]) expect(met({ town: false, stack, turn: 0, zoom }, 2)).toEqual([]);
  for (const turn of [0, 90, 180, 270]) for (const zoom of [0.62, 1.25, 2.4]) expect(met({ town: true, stack, turn, zoom }, 2)).toEqual([]);
}, 60_000);

it.each([0.9, 1.32])('and in towns of size %f', size => {
  for (const turn of [30, 105, 240, 315]) expect(met({ town: true, turn, size }, 2, 0.5, ['siege-tower'])).toEqual([]);
}, 60_000);

it('keeps the gear off whoever stands in the next hexes and beside it, however the table is turned', () => {
  const foot = load('unit-foot'), horse = load('unit-horseman');
  const others = [[foot, 'foot'], [horse, 'horseman'], [elephant, 'elephant']] as const;
  const spots = [[0, 0], [16.7, -4.3], [-16.7, 4.3]] as const;
  for (const stack of [undefined, 0, 1] as const) for (const turn of TURNS) {
    const { gear } = played({ town: true, stack, turn }, SIDES[3]!, true).next().value!;
    const tower = triangles(gearPack, 'siege-tower', 1, 0, 0, gear);
    for (const side of SIDES) for (const [x, y] of spots) for (const [pack, model] of others) {
      const at = { x: middle.x + side.x + x, y: middle.y + side.y + y };
      if (Math.hypot(at.x - gear.x, at.y - gear.y) > 34) continue;
      // The old place let a horseman's nose touch it as much.
      expect(crossing(tower, triangles(pack, model, 1, 0, pack.list.base.rest, at)), `${model} ${side.name} ${x}, turned ${turn}, stack ${stack}`).toBeLessThan(15);
    }
  }
}, 60_000);

it('sees the two cross where the gear of any other rider would stand', () => {
  // As it turns back from a blow to the west, 300 ms after it, from where any other rider stands.
  const p = triangles(elephant, 'elephant', 2, elephant.list.clips.strike.first + 0.65 * 35, Math.PI / 2, { x: 0, y: 10.8 });
  expect(crossing(triangles(gearPack, 'siege-tower', 1, 0, 0, { x: 22, y: 11 }), p)).toBeGreaterThan(40);
});

it('stands an elephant aside only for its gear, and still lunges where there is room', () => {
  const frames = (faction: string, side: number, town = false) => [...played({ town, turn: 0, faction }, SIDES[side]!, false)];
  const [own] = frames('India', 3), [other] = frames('Rome', 3);
  expect([own!.posed.x - middle.x, own!.posed.y - middle.y]).toEqual([ELEPHANT_ASIDE.x, ELEPHANT_ASIDE.y].map(v => expect.closeTo(v, 3)));
  expect([other!.posed.x, other!.posed.y]).toEqual([expect.closeTo(middle.x, 3), expect.closeTo(middle.y, 3)]);
  expect([other!.gear.x - middle.x, other!.gear.y - middle.y]).toEqual([expect.closeTo(23, 3), expect.closeTo(6, 3)]);
  const reach = (side: number, faction = 'India', town = false) => {
    const all = frames(faction, side, town), s = SIDES[side]!, d = Math.hypot(s.x, s.y);
    return Math.max(...all.map(f => ((f.posed.x - middle.x) * s.x + (f.posed.y - middle.y) * s.y) / d));
  };
  // West: as deep as ever. East in a town: the tower is in the way, so it strikes from where it stands.
  expect(reach(3)).toBeCloseTo(reach(3, 'Rome'), 1);
  expect(reach(0, 'India', true)).toBeLessThan(5);
  // The gear keeps its place on the ground.
  const gears = frames('India', 3, true).map(f => f.gear);
  for (const g of gears) expect(Math.hypot(g.x - gears[0]!.x, g.y - gears[0]!.y)).toBeLessThan(0.01);
});
