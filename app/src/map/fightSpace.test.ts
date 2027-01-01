// @vitest-environment happy-dom
// Where the words and numbers of a fight go on the 3D map, through the game's own plan, poses, meshes and drawing. No graphics chip.
//
// The 864 cases, with and without `fightSpace.ts` and the later number of a striker's own loss: LABELS=DIR/1of8 npx vitest run src/map/fightSpace.test.ts
// Run 1of8 to 8of8 side by side, in any order, then LABELS=DIR/table for the table (DIR/table.txt).
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, dirname, resolve } from 'node:path';
import { afterAll, beforeAll, expect, it, vi } from 'vitest';
import sizes from '../../../crates/render/unitScale.json';
import { hexAt, hexToPixel } from '../hex';
import type { Event, PlayerView } from '../types';
import { buildCombatPlan, fxUnits, cueShownAt, SOLID_PACE } from './combatFx';
import { battleCues, cuesAt } from './cues';
import { drawTableFx } from './combatFxTable';
import { edgeNow, edgeOfPlan } from './edgeOfSight';
import { besideFight, fightSpaces } from './fightSpace';
import { HEX_SIZE } from './grid';
import { onStone } from './gunKind';
import { draw, type RenderInput } from './render';
import { tableStandIn } from './tableStandIn';
import { unitPoser } from './unitPoses';
import { Board, worldToScreen, type Camera } from './view';

const without = vi.hoisted(() => ({ fight: false }));
const ironArt = vi.hoisted(() => ({ width: 20 }));
vi.mock('../icons', async (original) => ({ ...await original<object>(), resourceArtSprite: () => ironArt }));
vi.mock('./unitStandard', async (original) => ({ ...await original<object>(), drawUnitStandard: vi.fn() }));
vi.mock('./combatFxTable', async (original) => ({ ...await original<object>(), drawTableFx: vi.fn() }));
vi.mock('./fightSpace', async (original) => { const real = await original<typeof import('./fightSpace')>(); return { ...real, fightSpaces: (...a: Parameters<typeof real.fightSpaces>) => without.fight ? [] : real.fightSpaces(...a) }; });
const getContext = HTMLCanvasElement.prototype.getContext;
const paper = (record = {}) => new Proxy({
  canvas: { width: 1000, height: 600 }, measureText: (s: string) => ({ width: s === 'Destroyed' ? 94 : 35 }), createLinearGradient: () => ({ addColorStop() {} }), createRadialGradient: () => ({ addColorStop() {} }),
  createPattern: () => ({ setTransform() {} }), getImageData: () => ({ data: new Uint8ClampedArray(16) }), createImageData: () => ({ data: new Uint8ClampedArray(16) }), ...record,
}, { get: (o, k) => (o as Record<PropertyKey, unknown>)[k] ?? (() => {}), set: (o, k, v) => { (o as Record<PropertyKey, unknown>)[k] = v; return true; } }) as unknown as CanvasRenderingContext2D;
beforeAll(() => {
  vi.stubGlobal('OffscreenCanvas', undefined);
  vi.stubGlobal('Path2D', class { moveTo() {} lineTo() {} closePath() {} arc() {} });
  HTMLCanvasElement.prototype.getContext = (() => paper()) as unknown as typeof getContext;
});
afterAll(() => { vi.unstubAllGlobals(); HTMLCanvasElement.prototype.getContext = getContext; });

const W = 1000, H = 600, SIZE = 24, AT = hexAt(12 * SIZE + 12, SIZE);
const DIRS = { E: [1, 0], SE: [0, 1], SW: [-1, 1], W: [-1, 0], NW: [0, -1], NE: [1, -1] } as const;
type Dir = keyof typeof DIRS;
type Box = { x: number; y: number; w: number; h: number };
type Mask = Set<number>;
const NAMES = Object.keys(DIRS) as Dir[];
const PACKS: Record<string, string> = { Spearman: 'foot', Cuirassier: 'cuirassier', Archer: 'archer', Tank: 'tank', Artillery: 'artillery' };
/** Others whose size differs from their pack. */
const SIZED: Record<string, string> = { EarlyTank: 'landship', MainBattleTank: 'main-battle-tank', AutonomousArmour: 'autonomous-armour' };
const AIR: Record<string, string> = { CombatDrone: 'drones', Biplane: 'biplane', Fighter: 'fighter', JetFighter: 'jet-fighter', StealthFighter: 'stealth-fighter', Bomber: 'bomber', JetBomber: 'jet-bomber', StealthBomber: 'stealth-bomber' };
const cut = (a: Box, b: Box) => Math.max(0, Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x)) * Math.max(0, Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y));

/** A figure's middle level of detail in any pose. Bone 0 is its base, which is left out. */
function load(name: string) {
  const dir = resolve(__dirname, `../../../assets/tabletop/unit-${name}`), m = JSON.parse(readFileSync(`${dir}/manifest.json`, 'utf8')), B = m.bones;
  const buf = (f: string) => { const b = readFileSync(`${dir}/${f}`); return b.buffer.slice(b.byteOffset, b.byteOffset + b.length); };
  const v = new DataView(buf('mesh.v')), skin = new Uint8Array(buf('skin.v')), idx = new Uint16Array(buf('mesh.i')), poses = new Float32Array(buf('poses.f32')), stride = v.byteLength / (skin.length / 8);
  const { corners: [c0, cn], indices: [i0, inum] } = (Object.values(m.models)[0] as { levels: { corners: [number, number]; indices: [number, number] }[] }).levels[1]!, tris: number[] = [];
  for (let i = i0; i < i0 + inum; i += 3) { const t = [0, 1, 2].map((n) => idx[i + n]! + c0); if (!t.every((k) => skin[k * 8] === 0 && skin[k * 8 + 4] === 255)) tris.push(...t.map((k) => k - c0)); }
  const at = (rows: [number, number][]) => {
    const out = new Float32Array(cn * 3);
    for (let n = 0; n < cn; n++) for (let h = 0; h < 4; h++) {
      const p = c0 + n, s = skin[p * 8 + 4 + h]! / 255;
      if (s) for (const [row, k] of rows) for (let a = 0; k && a < 3; a++) { const o = (row * B + skin[p * 8 + h]!) * 12 + a * 4; out[n * 3 + a]! += s * k * (poses[o]! * v.getFloat32(p * stride, true) + poses[o + 1]! * v.getFloat32(p * stride + 4, true) + poses[o + 2]! * v.getFloat32(p * stride + 8, true) + poses[o + 3]!); }
    }
    return out;
  };
  const clip = (name: string, share: number) => { const c = m.clips[name], round = name === 'march', f = round ? ((share % 1) + 1) % 1 * c.count : Math.min(1, Math.max(0, share)) * (c.count - 1), i = Math.floor(f);
    return at([[c.first + i % c.count, 1 - f + i], [c.first + (round ? (i + 1) % c.count : Math.min(c.count - 1, i + 1)), f - i]]); };
  return { rest: m.base.rest as number, tris, clip, idle: m.clips.idle ? 'idle' : 'march' };
}
const packs: Record<string, ReturnType<typeof load>> = {};
/** The screen pixels of a posed figure: one row of the poser. A winner who steps in, closes a stride or fades on his way marches (`Pose::read` in board.rs). */
function pixels(name: string, r: Float32Array | number[], o: number, cam: Camera): Mask {
  const size = (sizes as Record<string, number>)[`unit-${name}`] ?? 1, p = packs[name] ??= load(name), clip = ['idle', 'march', 'strike', 'hit', 'fall', 'strike', 'march', 'march'][Math.abs(r[o + 6]!)]!, done = clip === 'march' ? r[o + 7]! / r[o + 8]! : r[o + 7]!, still = clip === 'idle' || clip === 'hit';
  const verts = p.clip(still ? p.idle : clip, clip === 'march' && p.idle !== 'march' ? 0.0625 + 0.5 * done : still ? 0 : done), turn = p.rest + Math.atan2(Math.sin(r[o + 4]! - p.rest), Math.cos(r[o + 4]! - p.rest)) * r[o + 5]!, c = Math.cos(turn), s = Math.sin(turn), at: { x: number; y: number }[] = [], mask: Mask = new Set();
  for (let i = 0; i < verts.length; i += 3) { const x = verts[i]! * size, y = verts[i + 1]! * size, z = verts[i + 2]!; at.push(worldToScreen(cam, W, H, r[o + 2]! + x * c - y * s + r[o + 15]! * z * size, r[o + 3]! + x * s + y * c + r[o + 16]! * z * size, onStone(z, size))); }
  for (let i = 0; i < p.tris.length; i += 3) {
    const [A, B, C] = [0, 1, 2].map((n) => at[p.tris[i + n]!]!) as [Box, Box, Box], area = (B.x - A.x) * (C.y - A.y) - (B.y - A.y) * (C.x - A.x);
    if (area) for (let y = Math.ceil(Math.min(A.y, B.y, C.y) - 0.5); y + 0.5 <= Math.max(A.y, B.y, C.y); y++) for (let x = Math.ceil(Math.min(A.x, B.x, C.x) - 0.5); x + 0.5 <= Math.max(A.x, B.x, C.x); x++)
      if ([[A, B], [B, C], [C, A]].every(([P, Q]) => ((Q!.x - P!.x) * (y + 0.5 - P!.y) - (Q!.y - P!.y) * (x + 0.5 - P!.x)) / area >= 0)) mask.add(y * 4096 + x);
  }
  return mask;
}
const disc = (p: { x: number; y: number }, r: number): Mask => { const s: Mask = new Set(); for (let y = -r; y <= r; y++) for (let x = -r; x <= r; x++) if (x * x + y * y <= r * r) s.add(Math.round(p.y + y) * 4096 + Math.round(p.x + x)); return s; };
const covered = (mask: Mask, by: Box[]) => { let n = 0; for (const k of mask) { const x = k % 4096 + 0.5, y = Math.floor(k / 4096) + 0.5; if (by.some((b) => x >= b.x && x <= b.x + b.w && y >= b.y && y <= b.y + b.h)) n++; } return mask.size ? n / mask.size : 0; };

interface Case { kind: string; what: 'kill' | 'hurt' | 'city' | 'dies'; scene?: string; loss: number; dir: Dir; zoom: number }
/** A unit strikes a Spearman or a city to its `dir`. In the scene `iron` every tile has a resource. It `slips`: whoever is struck then goes out of sight. It `raids`: a rival strikes, and then goes out of sight. A Settler stands `beside us` or `beside them`. The attacker `marched` there first, or strikes from the sea: `lands`. Without `figures`, only the labels and the medallions. At `times` (ms) after the blow: the labels as drawn, and how much of each part of the fight they cover. */
function fight({ kind, what, scene = '', loss, dir, zoom }: Case, times: number[], figures = true) {
  const kills = what === 'kill', town = what === 'city', di = NAMES.indexOf(dir), turned = (n: number) => DIRS[NAMES[(di + n) % 6]!], side = turned(2), ranged = kind === 'Archer' || kind === 'Artillery', far = ranged ? 2 : 1, back = ranged ? 0 : what === 'dies' ? 100 : loss;
  const iron = scene.startsWith('iron'), marched = scene.endsWith('marched'), slips = scene.endsWith('slips'), raids = scene.endsWith('raids'), hills = scene.startsWith('hills'), me = scene.includes('raid') ? 1 : 0;
  const by = (p: { q: number; r: number }, [q, r]: readonly [number, number], n: number) => ({ q: p.q + q * n, r: p.r + r * n }), home = by(AT, DIRS[dir], -far);
  const unit = (id: number, owner: number, kind: string, pos: object, hp = 100) => ({ id, owner, kind, military: true, siege: false, pos, hp, moves_left: 2, max_moves: 2, strength: 20, level: 0, xp: 0 });
  const crowd = scene === 'crowd' ? NAMES.flatMap((n, i) => n === NAMES[(di + 3) % 6] ? [] : [unit(20 + i, i % 2, 'Spearman', by(AT, DIRS[n], 1))]) : [];
  const view = (units: object[]) => ({
    me, team: me, turn: 5, width: SIZE, height: SIZE, finished: false, diplomacy: { met: [0, 1], strangers: [], relations: [] },
    tiles: Array.from({ length: SIZE * SIZE }, (_, i) => ({ explored: true, visible: true, terrain: hills ? 'Hills' : scene === 'sea' || scene === 'lands' && i === home.r * SIZE + home.q + (home.r >> 1) ? 'Ocean' : 'Plains', owner: null, resource: iron ? 'Iron' : null, improvement: null, road: 0, river: 0, ruin: false, wonder: null })),
    players: [{ id: 0, name: 'Russia', faction: 'Russia', era: 3, team: 0, alive: true }, { id: 1, name: 'Byzantium', faction: 'Byzantium', era: 3, team: 1, alive: true }], units: [...units, ...crowd, ...scene.endsWith('beside us') ? [{ ...unit(30, 0, 'Settler', home), military: false }] : scene.endsWith('beside them') ? [{ ...unit(31, 1, 'Settler', AT), military: false }] : []],
    cities: town ? [{ id: 50, owner: 1, name: 'Nicaea', pos: AT, hp: 160, max_hp: 200, population: 5, visible: true, capital: false, buildings: [], tiles: [], walls: 0, walls_hp: 0, strength: 20 }] : [], barbarian_camps: [], research: { known: [] }, aircraft: [],
  }) as unknown as PlayerView;
  const pairs = [0, ...scene === 'two' ? [1] : scene === 'three' ? [1, -1] : []].map((n, i) => ({ a: 7 + 2 * i, d: 8 + 2 * i, foe: by(AT, side, n), from: by(home, side, n) }));
  const before = view(pairs.flatMap((p) => [unit(p.a, 0, kind, marched ? by(p.from, DIRS[dir], -1) : p.from), ...town ? [] : [unit(p.d, 1, 'Spearman', p.foe)]]));
  const after = view(pairs.flatMap((p) => [...what === 'dies' || raids ? [] : [unit(p.a, 0, kind, kills && !ranged ? p.foe : p.from, 100 - back)], ...kills || town || slips ? [] : [unit(p.d, 1, 'Spearman', p.foe, 62)]]));
  const events = [
    ...marched ? pairs.map((p) => ({ type: 'UnitMoved', unit: p.a, owner: 0, from: by(p.from, DIRS[dir], -1), to: p.from })) : [],
    ...pairs.map((p) => ({ type: 'Battle', attacker: p.a, attacker_owner: 0, defender: town ? { kind: 'City', city: 50, owner: 1 } : { kind: 'Unit', unit: p.d, owner: 1, unit_kind: 'Spearman' }, at: p.foe, attacker_at: p.from, attacker_strength: { total: 30, parts: [] }, defender_strength: { total: 10, parts: [] },
      damage_to_attacker: back, damage_to_defender: kills ? 100 : 38, attacker_roll: 0, defender_roll: 0, attacker_hp_after: 100 - back, defender_hp_after: town ? 160 : kills ? 0 : 62, ranged, meeting: false })),
    ...pairs.flatMap((p) => [...kills ? [{ type: 'UnitDestroyed', unit: p.d, owner: 1, unit_kind: 'Spearman', at: p.foe }] : what === 'dies' ? [{ type: 'UnitDestroyed', unit: p.a, owner: 0, unit_kind: kind, at: p.from }] : [], ...kills && !ranged ? [{ type: 'UnitMoved', unit: p.a, owner: 0, from: p.from, to: p.foe }] : []]),
    ...slips || raids ? pairs.map((p) => ({ type: 'UnitMoved', unit: slips ? p.d : p.a, owner: slips ? 1 : 0, from: slips || kills && !ranged ? p.foe : p.from, to: null })) : [],
  ] as unknown as Event[];
  const plan = buildCombatPlan(events, before, after, { queue: true, pace: SOLID_PACE })!, clash = plan.clashes.find((c) => c.attacker === 7), shot = plan.shots.find((s) => s.shooter === 7), hit = clash ? clash.t : shot!.launch + shot!.flight;
  const mid = hexToPixel(AT, HEX_SIZE), [ex, ey] = scene === 'left' ? [W / 2 - 30, 0] : scene === 'right' ? [30 - W / 2, 0] : scene === 'foot' ? [0, 40 - H / 2] : [0, 0];
  const board = new Board(tableStandIn(SIZE, SIZE, hills ? 14 : 0, undefined, true)), cam: Camera = { x: mid.x + ex! / zoom, y: mid.y + ey! / zoom / 0.77, zoom, table: { board, lean: 50, turn: 0 } };
  board.look(cam, W, H);
  const poser = unitPoser(), cues = battleCues(events, after, '3d'), start = hexToPixel(home, HEX_SIZE), away = Math.hypot(mid.x - start.x, mid.y - start.y), short = town ? 22 : 0;
  const shotAt = clash ? [] : [worldToScreen(cam, W, H, mid.x - (mid.x - start.x) / away * short, mid.y - (mid.y - start.y) / away * short, town ? 8 : 26)];
  let list: { id: number }[] = [], points: { x: number; y: number }[] = [], targets: { x: number; y: number }[] = [], input!: RenderInput;
  const frames = times.map((dt) => {
    const t = Math.max(0, hit + dt), u = fxUnits(plan, t), on = t < plan.total, edge = on ? edgeOfPlan(plan) : undefined, labels: (Box & { text: string; alpha: number })[] = [], medallions: string[] = [];
    input = { view: after, cam, width: W, height: H, dpr: 1, time: t, hover: null, selectedUnit: null, selectedCity: null, path: null, pathAttack: false, pathUnreachable: null, pendingLines: [], pendingMarks: new Map(), rangedTiles: null,
      seatColor: '#8c3a32', reducedMotion: false, unitPos: u.pos, unitShift: u.shift, ghosts: u.ghosts, edge, edgeUnits: edge && edgeNow(edge, after, t), fx: on ? { plan, t } : null, ended: on ? null : plan, panelFaces: scene === 'panel' ? [{ x: W / 2 + 45, y: 0, w: W, h: H }] : [], cues: cuesAt(cues, t, false, (h, blow) => without.fight ? plan.cueDelay.get(`${h.q},${h.r}`) ?? 0 : cueShownAt(plan, h, blow)) } as unknown as RenderInput;
    list = poser.cast(input) as typeof list | undefined ?? list;
    const posed = poser.pose(input, t), r = posed.rows, parts: Record<string, Mask[]> = { body: [], attacker: [], weapon: [], boat: [] };
    input.modeledUnits = posed.places;
    const ctx: CanvasRenderingContext2D = paper({ globalAlpha: 1, font: '', drawImage: (image: unknown, x: number, y: number) => { if (image === ironArt) medallions.push(`${x.toFixed(1)},${y.toFixed(1)}`); }, fillText: (text: string, x: number, y: number) => {
      // A word is centred to the right of its unit's symbol.
      if (/^(Destroyed|−\d+)$/.test(text)) { const s = Number(/(\d+)px/.exec(ctx.font)?.[1] ?? 18), w = text === 'Destroyed' ? 94 : 35, icon = text === 'Destroyed' ? s + 4 : 0; labels.push({ text, x: x - w / 2 - icon, y: y - s * 0.42, w: w + icon, h: s * 0.84, alpha: ctx.globalAlpha }); }
    } });
    vi.mocked(drawTableFx).mockClear();
    const flags = draw(ctx, input).unitHits.map((h) => ({ ...h.rect })), look = vi.mocked(drawTableFx).mock.calls[0]?.[3];
    for (let o = 0; figures && o < r.length; o += 17) { const id = list[r[o]!]!.id; if (id > 12 || id % 2 === 0 && r[o + 10]! >= 0.9) continue; const lets = scene === 'lands' && after.tiles[r[o + 1]!]!.terrain === 'Ocean'; if (lets && r[o + 10]! >= 0.9) continue; parts[lets ? 'boat' : id % 2 ? 'attacker' : 'body']!.push(pixels(scene === 'sea' || lets ? 'ship' : id % 2 ? PACKS[kind] ?? SIZED[kind] ?? AIR[kind]! : 'foot', r as Float32Array, o, cam)); }
    // Where the blows land and the shots leave: the same places for the whole fight.
    const now = [...plan.clashes.flatMap((c) => look?.muzzle?.(c, look.defender?.(c) ?? undefined) ?? []), ...plan.shots.flatMap((s) => s.shooter === 7 ? look?.muzzle?.(s) ?? [] : [])];
    if (now.length > points.length) points = now;
    if (dt === 0) targets = [...plan.clashes, ...plan.shots].flatMap((s) => look?.defender?.(s) ?? []);
    return { dt, labels, medallions, flags, parts };
  });
  const weapon = [...points, ...shotAt].map((p) => disc(p, Math.round(10 * zoom)));
  return { plan, input, points, targets, frames: frames.map(({ dt, labels, medallions, flags, parts }) => {
    const on = labels.filter((l) => l.alpha > 0.3), most = (m: Mask[]) => Math.max(0, ...m.map((k) => covered(k, on)));
    return { dt, labels, medallions, parts, shares: { body: most(parts.body!), attacker: most(parts.attacker!), boat: most(parts.boat!), weapon: most(weapon), flag: Math.max(0, ...flags.flatMap((f) => on.map((l) => cut(l, f) / (f.w * f.h)))) } };
  }) };
}

it.each(['Spearman', 'Cuirassier', 'Tank', ...Object.keys(SIZED), 'boat'])('knows how much room each piece takes as it strikes: %s', (piece) => {
  const boat = piece === 'boat', kind = boat ? 'Spearman' : piece;
  const inside = NAMES.flatMap((dir) => [1, 1.25].map((zoom) => {
    const { frames, input, plan } = fight({ kind, what: 'hurt', scene: boat ? 'sea' : '', loss: 12, dir, zoom }, [0]), space = fightSpaces(input, plan, new Map([[0, 'Russia'], [1, 'Byzantium']]));
    return covered(frames[0]!.parts.attacker![0]!, space.flatMap((s) => s.boxes));
  }));
  expect(Math.min(...inside)).toBeGreaterThan(0.88);
  expect(inside.reduce((a, b) => a + b) / inside.length).toBeGreaterThan(0.955);
});

it.each(Object.keys(AIR))('knows how much room an aircraft takes, and keeps little more: %s', (kind) => {
  const shares: number[] = [];
  for (const zoom of [1, 1.25]) for (const dir of NAMES) {
    const { frames, input, plan } = fight({ kind, what: 'hurt', loss: 12, dir, zoom }, [0]), space = fightSpaces(input, plan, new Map([[0, 'Russia'], [1, 'Byzantium']]));
    const mask = frames[0]!.parts.attacker![0]!, own = space[0]!.boxes[1]!, xs = [...mask].map((k) => k % 4096);
    expect(mask.size, `${dir} ${zoom}`).toBeGreaterThan(100);
    expect(covered(mask, [own]), `${dir} ${zoom}`).toBeGreaterThan(0.95);
    shares.push((Math.max(...xs) - Math.min(...xs) + 1) / own.w);
  }
  expect(Math.max(...shares)).toBeGreaterThan(0.7);
});

it('knows how wide a boat is as a foot unit goes down with it', () => {
  for (const zoom of [1, 1.25]) for (const dir of NAMES) {
    const { frames, input, plan } = fight({ kind: 'Spearman', what: 'kill', scene: 'sea', loss: 12, dir, zoom }, [100, 300, 500]), [space] = fightSpaces(input, plan, new Map([[0, 'Russia'], [1, 'Byzantium']]));
    // Up and down the screen it is pushed as far as a boat that stays afloat.
    for (const { dt, parts } of frames) expect(covered(parts.body![0]!, [{ ...space!.boxes[0]!, y: 0, h: H }]), `${dir} ${zoom} at ${dt}`).toBeGreaterThan(0.95);
  }
});

it.each(NAMES)('keeps the labels off the boat that let a winner off to strike %s', (dir) => {
  for (const kind of ['Spearman', 'Cuirassier']) for (const loss of [0, 12]) for (const zoom of [1, 1.25]) {
    const name = `${kind} ${loss} ${zoom}`, { frames, input, plan } = fight({ kind, what: 'kill', scene: 'lands', loss, dir, zoom }, [0, 100, 300, 500, 700]), [space] = fightSpaces(input, plan, new Map([[0, 'Russia'], [1, 'Byzantium']]));
    for (const { dt, parts, labels, shares } of frames) {
      expect(parts.boat, `${name} at ${dt}`).toHaveLength(1);
      // The tips of its oars, its bow and its stern reach a little out of it. A winner who is struck back pushes his boat a little after the blow, so only the blow counts here.
      if (!dt) expect(covered(parts.boat![0]!, [space!.boxes[4]!]), name).toBeGreaterThan(0.85);
      if (dt) expect(labels.length, `${name} at ${dt}`).toBe(loss ? 2 : 1);
      for (const [part, share] of Object.entries(shares)) expect(share, `${name} at ${dt}: ${part}`).toBeLessThan(0.1);
    }
  }
});

it.each(['Artillery', 'Howitzer', 'Tank', 'EarlyTank', 'Archer', 'Crossbowman', 'Spearman'])('keeps the place where the weapon is drawn on a slope: %s', (kind) => {
  for (const scene of ['hills', 'hills beside us', 'hills beside them', 'hills marched']) for (const zoom of [1, 1.25]) for (const dir of NAMES) {
    const name = `${scene} ${dir} ${zoom}`, { input, plan, points, targets } = fight({ kind, what: 'hurt', scene, loss: 12, dir, zoom }, [-150, 0], false), spaces = fightSpaces(input, plan, new Map([[0, 'Russia'], [1, 'Byzantium']]));
    expect([points.length > 0, targets.length], name).toEqual([true, 1]);
    // The room for who is hit is about where he is drawn.
    const hit = worldToScreen(input.cam, W, H, targets[0]!.x, targets[0]!.y), them = spaces.find((s) => s.defender === 8)!.boxes[0]!;
    expect(Math.abs(them.x + them.w / 2 - hit.x), name).toBeLessThan(0.01);
    for (const p of points) expect(Math.min(...spaces.flatMap((s) => s.boxes).filter((b) => Math.abs(b.w - 20 * zoom) < 0.01 && Math.abs(b.h - 20 * zoom) < 0.01).map((b) => Math.hypot(b.x + b.w / 2 - p.x, b.y + b.h / 2 - p.y))), name).toBeLessThan(0.01);
  }
});

it('says Destroyed of a dying attacker only once the defender has struck him, for as long as of anyone', () => {
  for (const dir of NAMES) {
    const times = Array.from({ length: 160 }, (_, i) => i * 10), { frames, plan } = fight({ kind: 'Spearman', what: 'dies', loss: 100, dir, zoom: 1.25 }, times, false);
    const struck = plan.answers![0]!.t - plan.clashes[0]!.t, on = frames.filter((f) => f.labels.some((l) => l.text === 'Destroyed' && l.alpha > 0)).map((f) => f.dt);
    expect(struck).toBe(200);
    expect(on[0], dir).toBe(struck + 60);
    expect(on.at(-1)! - on[0]!, dir).toBeGreaterThanOrEqual(1180);
  }
});

it.each(NAMES)('keeps every label off the body, the attacker, his weapon and his flag, striking %s', (dir) => {
  for (const kind of ['Spearman', 'Cuirassier', 'Tank']) for (const loss of [0, 12]) for (const zoom of [1, 1.25]) {
    const name = `${kind} ${loss} ${zoom}`, { frames, input, plan } = fight({ kind, what: 'kill', loss, dir, zoom }, [100, 300, 500, 700, 900, 1100]);
    expect(fightSpaces(input, plan, new Map())[0]!.boxes, name).toHaveLength(4);
    for (const { dt, labels, shares } of frames) {
      expect(labels.map((l) => l.text).sort(), `${name} at ${dt}`).toEqual(loss ? ['Destroyed', '−12'] : ['Destroyed']);
      if (loss) expect(cut(labels[0]!, labels[1]!), `${name} at ${dt}`).toBe(0);
      for (const [part, share] of Object.entries(shares)) expect(share, `${name} at ${dt}: ${part}`).toBeLessThan(0.1);
    }
    expect(new Set(frames.map(({ labels }) => { const { x, y } = labels.find((l) => l.text === 'Destroyed')!; return `${x.toFixed(2)},${y.toFixed(2)}`; })).size, name).toBe(1);
    for (const part of ['body', 'attacker', 'weapon', 'flag'] as const) expect(frames.reduce((n, f) => n + f.shares[part], 0) / frames.length, `${name}: ${part}`).toBeLessThan(0.05);
  }
});

// #4491 gives a medallion its place back once the unit has left the hex. While a label shows, that would push the label aside.
it.each(['Spearman', 'Cuirassier', 'Tank'])('keeps every label in place among resources until it has faded, then lets the medallion back: %s', (kind) => {
  const times = [...Array.from({ length: 60 }, (_, i) => 70 + i * 50), 6000];
  for (const loss of [0, 12]) for (const zoom of [1, 1.25]) for (const dir of NAMES) {
    const name = `${kind} ${loss} ${zoom} ${dir}`, { frames } = fight({ kind, what: 'kill', scene: 'iron', loss, dir, zoom }, times, false), shown = (f: (typeof frames)[number]) => f.labels.filter((l) => l.alpha > 0);
    for (const [i, f] of frames.entries()) for (const l of shown(f)) {
      const was = i ? shown(frames[i - 1]!).find((p) => p.text === l.text) : undefined;
      // A number walks along with the winner. The word stays.
      if (was) expect(Math.hypot(l.x - was.x, l.y - was.y), `${name}: ${l.text} at ${f.dt}`).toBeLessThan(l.text === 'Destroyed' ? 0.01 : 12);
    }
    const lit = frames.filter((f) => shown(f).length), last = lit.at(-1)!;
    expect(last.dt, name).toBeGreaterThan(900);
    expect(last.medallions, name).toEqual(lit[0]!.medallions);
    const next = frames[frames.indexOf(last) + 1]!;
    expect(next.medallions, name).not.toEqual(last.medallions);
    expect(next.medallions, name).toEqual(frames.at(-1)!.medallions);
  }
});

// A rival that goes out of sight after its fight is not in the new view.
it.each([['iron', 'iron slips'], ['iron raid', 'iron raids']])('keeps the same places in sight for a rival that goes out of sight after the blow, and its labels stay put: %s', (stays, goes) => {
  const times = [...Array.from({ length: 60 }, (_, i) => 70 + i * 50), 6000];
  for (const what of ['hurt', ...goes === 'iron raids' ? ['kill'] as const : []] as const) for (const kind of ['Spearman', 'Cuirassier', 'Tank']) for (const zoom of [1, 1.25]) for (const dir of NAMES) {
    const name = `${what} ${kind} ${zoom} ${dir}`, [old, now] = [stays, goes].map((scene) => fight({ kind, what, scene, loss: 12, dir, zoom }, times, false)) as [ReturnType<typeof fight>, ReturnType<typeof fight>];
    const [was, is] = [old, now].map(({ input, plan }) => fightSpaces(input, plan, new Map())[0]!.boxes);
    expect(now.plan.crossings!.size, name).toBe(1);
    expect(is, name).toEqual(was);
    const { frames } = now, shown = (f: (typeof frames)[number]) => f.labels.filter((l) => l.alpha > 0), lit = frames.filter((f) => shown(f).length);
    expect(lit.at(-1)!.dt, name).toBeGreaterThan(900);
    if (goes === 'iron slips') {
      const has = lit.map((f) => shown(f).some((l) => l.text === '−38'));
      expect(has.slice(has.indexOf(true), has.lastIndexOf(true) + 1).every(Boolean), `${name}: −38 without a gap`).toBe(true);
      const own = lit.filter((_, i) => has[i]), faded = now.plan.moves.get(8)!.at(-1)!.leaves!.to - now.plan.clashes[0]!.t;
      expect(own[0]!.dt, name).toBeLessThan(200);
      expect(own.at(-1)!.dt, `${name}: −38 outlasts the unit`).toBeGreaterThan(faded);
    }
    for (const [i, f] of lit.entries()) for (const l of shown(f)) {
      const was = i ? shown(lit[i - 1]!).find((p) => p.text === l.text) : undefined;
      // A number walks along with its unit. The word stays, and so does the number of a unit that will be gone.
      if (was) expect(Math.hypot(l.x - was.x, l.y - was.y), `${name}: ${l.text} at ${f.dt}`).toBeLessThan(l.text === 'Destroyed' || goes === 'iron slips' && l.text === '−38' ? 0.01 : 12);
      expect(f.medallions, name).toEqual(lit[0]!.medallions);
    }
  }
});

// The rule counts the square round the point of the blow, and this the disc in it.
it.each(['iron slips', 'iron raids'])('covers no more than a tenth of anyone when the rival goes out of sight: %s', (scene) => {
  for (const kind of ['Spearman', 'Tank']) for (const zoom of [1, 1.25]) for (const dir of NAMES)
    for (const [part, share] of Object.entries(fight({ kind, what: 'hurt', scene, loss: 12, dir, zoom }, [300]).frames[0]!.shares)) expect(share, `${kind} ${zoom} ${dir}: ${part}`).toBeLessThan(part === 'weapon' ? 0.1 / (Math.PI / 4) : 0.1);
});

it('leaves the word of an attacker who falls where he fell', () => {
  for (const dir of NAMES) {
    const { frames, input, plan } = fight({ kind: 'Spearman', what: 'dies', loss: 100, dir, zoom: 1.25 }, [300, 500, 700, 900, 1100]), words = frames.flatMap((f) => f.labels.filter((l) => l.text === 'Destroyed'));
    expect(words, dir).toHaveLength(5);
    expect(new Set(words.map((l) => `${l.x.toFixed(2)},${l.y.toFixed(2)}`)).size, dir).toBe(1);
    expect(besideFight(fightSpaces(input, plan, new Map()), 7, true)).toMatchObject({ own: [{}, {}, {}, {}], from: null });
  }
});

it.each([['shot at before', true], ['struck in the same moment', false]])('ties a loss to the blow the unit fell to, not to one it survived as a defender: %s', (_, ranged) => {
  const { input } = fight({ kind: 'Spearman', what: 'hurt', loss: 12, dir: 'E', zoom: 1.25 }, [100]), [q, r] = DIRS.E, { view } = input;
  const hit = (attacker: number, unit: number, at: object, attacker_at: object, hurts: number, costs: number, left: number, ranged = false) => ({ type: 'Battle', attacker, attacker_owner: attacker === 7 ? 0 : 1, defender: { kind: 'Unit', unit, owner: unit === 7 ? 0 : 1, unit_kind: 'Spearman' }, at, attacker_at, damage_to_attacker: costs, damage_to_defender: hurts, attacker_hp_after: left, defender_hp_after: 60, ranged, meeting: false });
  const from = { q: AT.q - q, r: AT.r - r }, other = { q: AT.q - 2 * q, r: AT.r - 2 * r }, unit = view.units[0]!;
  // 9 strikes or shoots 7, who holds. Then 7 strikes 8 and dies.
  const before = { ...view, units: [{ ...unit, id: 7, pos: from }, { ...unit, id: 8, owner: 1, pos: AT }, { ...unit, id: 9, owner: 1, kind: ranged ? 'Archer' : 'Spearman', pos: other }] } as PlayerView, after = { ...before, units: before.units.slice(1) };
  const events = [hit(9, 7, from, other, 20, ranged ? 0 : 5, 95, ranged), hit(7, 8, AT, from, 10, 80, 0), { type: 'UnitDestroyed', unit: 7, owner: 0, unit_kind: 'Spearman', at: from }] as unknown as Event[];
  const plan = buildCombatPlan(events, before, after, { queue: true, pace: SOLID_PACE })!, spaces = fightSpaces({ ...input, view: after }, plan, new Map()), [held, fatal] = [9, 7].map((id) => spaces.find((s) => s.attacker === id)!);
  expect([held!.t < fatal!.t, fatal!.falls]).toEqual([ranged, [7]]);
  expect(besideFight(spaces, 7, true).own).toBe(fatal!.boxes);
  if (ranged) expect(held!.falls).toEqual([]);
  expect(besideFight(spaces, 7, false).own).toBe(held!.boxes);
});

const job = process.env.LABELS, part = /^(\d+)of(\d+)$/.exec(basename(job ?? ''));
interface Row extends Case { fight: boolean; labels: (string | number)[][]; path: string; share: Record<string, { mean: number; peak: number }> }
it.runIf(part)('measures its part of the 864 cases', () => {
  const cases: Case[] = [], both = [12, 0], add = (kinds: string[], whats: Case['what'][], scenes: string[]) => { for (const zoom of [1, 1.25]) for (const kind of kinds) for (const what of whats) for (const scene of scenes) for (const loss of scene || PACKS[kind] === 'archer' || PACKS[kind] === 'artillery' ? [12] : both) for (const dir of NAMES) cases.push({ kind, what, scene, loss, dir, zoom }); };
  add(Object.keys(PACKS), ['kill', 'hurt', 'city'], ['']);
  add(['Spearman', 'Archer', 'Tank'], ['kill', 'hurt'], ['crowd', 'two', 'three', 'hills', 'panel', 'left', 'right', 'foot']);
  expect(cases).toHaveLength(864);
  const rows: Row[] = [], times = Array.from({ length: 64 }, (_, i) => i * 1000 / 30 - 200);
  for (const c of cases.filter((_, i) => i % Number(part![2]) === Number(part![1]) - 1)) for (const on of [false, true]) {
    without.fight = !on;
    const { frames } = fight(c, times), early = frames.filter((f) => f.dt >= 0 && f.dt <= 600), at = frames.reduce((a, f) => Math.abs(f.dt - 300) < Math.abs(a.dt - 300) ? f : a), pct = (n: number) => Math.round(100 * n);
    const share = Object.fromEntries((['body', 'attacker', 'weapon', 'flag'] as const).map((k) => [k, { mean: pct(early.reduce((n, f) => n + f.shares[k], 0) / early.length), peak: pct(Math.max(...frames.map((f) => f.shares[k]))) }]));
    rows.push({ ...c, fight: on, labels: at.labels.filter((l) => l.alpha > 0.3).map((l) => [l.text, Math.round(l.x), Math.round(l.y)]), path: frames.map((f) => f.labels.filter((l) => l.alpha > 0.3).map((l) => `${l.text}@${l.x.toFixed(1)},${l.y.toFixed(1)}`).join(' ')).join('|'), share });
  }
  without.fight = false;
  mkdirSync(dirname(job!), { recursive: true });
  writeFileSync(`${job}.json`, JSON.stringify(rows));
}, 1_500_000);
it.runIf(job && basename(job) === 'table')('sums up the 864 cases', () => {
  const dir = dirname(job!), rows = readdirSync(dir).filter((f) => /^\d+of\d+\.json$/.test(f)).flatMap((f) => JSON.parse(readFileSync(`${dir}/${f}`, 'utf8')) as Row[]), old = rows.filter((r) => !r.fight), at = (r: Row) => rows.find((n) => n.fight && (['kind', 'what', 'scene', 'loss', 'dir', 'zoom'] as const).every((k) => n[k] === r[k]))!;
  const most = (r: Row, k: 'mean' | 'peak' = 'mean') => Math.max(...Object.values(r.share).map((s) => s[k])), moved = (r: Row) => JSON.stringify(r.labels) !== JSON.stringify(at(r).labels), fine = old.filter((r) => most(r) < 5), out = ['5 % or more covered, mean of the first 600 ms: cases, before, now'];
  expect(old).toHaveLength(864);
  for (const name of new Set(old.map((r) => r.scene || r.what))) { const of = old.filter((r) => (r.scene || r.what) === name); out.push([name, of.length, of.filter((r) => most(r) >= 5).length, of.filter((r) => most(at(r)) >= 5).length].join('\t')); }
  out.push(['all', old.length, old.filter((r) => most(r) >= 5).length, old.filter((r) => most(at(r)) >= 5).length].join('\t'), `fights with a moved label ${old.filter(moved).length} (${old.reduce((n, r) => n + r.labels.filter((l) => !at(r).labels.some((m) => JSON.stringify(m) === JSON.stringify(l))).length, 0)} labels), of them fine before ${fine.filter(moved).length} of ${fine.length} (by peak ${fine.filter((r) => moved(r) && most(r, 'peak') < 5).length})`,
    `worse by more than 1 point ${old.filter((r) => most(at(r)) >= 5 && most(at(r)) > most(r) + 1).length}`);
  writeFileSync(`${dir}/table.txt`, `${out.join('\n')}\n`);
});

// Use the same playback across draws. A new overlay can change every candidate score.
function siege(zoom: number, falls = false) {
  const { input } = fight({ kind: 'Spearman', what: 'city', scene: 'crowd', loss: 0, dir: 'E', zoom }, [600], false);
  const view = { ...input.view, units: [...input.view.units, ...falls ? [] : [{ ...input.view.units[0]!, id: 8, owner: 1, pos: AT }]] };
  const cues = battleCues([
    { type: 'Battle', at: AT, defender: { kind: 'City', city: 50, owner: 1 }, damage_to_defender: 33 },
    { type: 'Battle', at: AT, defender: { kind: 'Unit', unit: 8, owner: 1 }, damage_to_defender: 24 },
    ...falls ? [{ type: 'UnitDestroyed', at: AT, unit: 8, owner: 1, unit_kind: 'Spearman' }] : [],
  ] as Event[], view, '3d');
  return (z: number, panels: Box[] = [], pan = 0, delayCity = false) => {
    const cam = { ...input.cam, zoom: z, y: input.cam.y - pan / z };
    cam.table!.board.look(cam, W, H);
    const labels = new Map<string, Box>();
    const ctx = paper({ fillText(text: string, x: number, y: number) {
      if (text.startsWith('−')) labels.set(text, { x: x - 17.5, y: y - 9, w: 35, h: 18 });
    } });
    draw(ctx, { ...input, cam, view, fx: null, ended: null, panelFaces: panels, cues: cuesAt(cues.filter((c) => !delayCity || c.unit != null), 700, true) });
    return { city: labels.get('−33')!, unit: labels.get('−24')! };
  };
}

it.each([0.8, 1, 1.25, 1.5, 1.8])('draws the city result beside its garrison at %s and keeps both readable on zoom', (zoom) => {
  const show = siege(zoom), first = show(zoom);
  // Measure where the garrison alone would show its loss.
  const below = siege(zoom)(zoom, [], 0, true).unit;
  expect(below.x + below.w / 2).toBe(W / 2);
  expect(below.y).toBeGreaterThan(H / 2);
  expect(cut(first.city, below)).toBe(0);
  expect(cut(siege(zoom, true)(zoom).city, below)).toBe(0);
  expect(first.unit).toEqual(below);
  expect(cut(first.city, first.unit)).toBe(0);
  expect(show(zoom, [first.city, first.unit])).toEqual(first);
  for (const z of [1.8, 2.4, 3.4, 4.8]) {
    const { city, unit } = show(z);
    expect(cut(city, unit)).toBe(0);
  }
});

it('keeps the city number on screen at the bottom, then releases the edge when panning back', () => {
  const show = siege(1.25);
  const { city } = show(1.25, [], 340);
  expect(city.y).toBeGreaterThan(H - 90);
  expect(city.y + city.h).toBeLessThanOrEqual(H);
  const back = show(1.25).city;
  expect(Math.abs(back.y + back.h / 2 - H / 2)).toBeLessThan(30);
});

it('protects an earlier result when a city number appears after a zoom', () => {
  const show = siege(1);
  show(1, [{ x: 460, y: 310, w: 80, h: 80 }], 0, true);
  const { city, unit } = show(1.25);
  expect(cut(city, unit)).toBe(0);
});
