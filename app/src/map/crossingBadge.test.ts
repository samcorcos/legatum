// @vitest-environment happy-dom
import { afterAll, beforeAll, expect, it, vi } from 'vitest';
import sizes from '../../../crates/render/unitScale.json';
import { hexAt, hexToPixel } from '../hex';
import type { PlayerView } from '../types';
import { HEX_SIZE } from './grid';
import type { CombatPlan, FxClash, FxShot } from './combatFx';
import { CUE_LEAVE_FADE_MS } from './cues';
import { CUE_MIN_MS, fallTimes, fxUnits } from './combatFx';
import { drawTableFx } from './combatFxTable';
import { draw, type RenderInput } from './render';
import { badgeRadius, badgeRect, pieceSpot } from './tableMarks';
import { STONE } from './gunKind';
import { tableStandIn } from './tableStandIn';
import { unitPoser } from './unitPoses';
import { drawUnitStandard } from './unitStandard';
import { Board, worldToScreen, type Camera } from './view';

// A unit on its way over a shore: `pos` is already where it is going, while the board draws it on the tile it is crossing. Its badge, the box
// that takes its clicks, the hole in a flat picture over it and the start of its shot go with what is drawn.

const wheat = vi.hoisted(() => ({ width: 20 }));
vi.mock('../icons', async (original) => ({ ...await original<object>(), resourceArtSprite: () => wheat }));
vi.mock('./unitStandard', async (original) => ({ ...await original<object>(), drawUnitStandard: vi.fn() }));
vi.mock('./combatFxTable', async (original) => ({ ...await original<object>(), drawTableFx: vi.fn() }));
const getContext = HTMLCanvasElement.prototype.getContext;
const transforms: number[][] = [];
const paper = (record = {}) => new Proxy({
  canvas: { width: 1000, height: 600 }, measureText: () => ({ width: 20 }), createLinearGradient: () => ({ addColorStop() {} }), createRadialGradient: () => ({ addColorStop() {} }),
  createPattern: () => ({ setTransform() {} }), getImageData: () => ({ data: new Uint8ClampedArray(16) }), createImageData: () => ({ data: new Uint8ClampedArray(16) }),
  setTransform: (...m: number[]) => { transforms.push(m); },
  ...record,
}, { get: (o, k) => (o as Record<PropertyKey, unknown>)[k] ?? (() => {}), set: () => true }) as unknown as CanvasRenderingContext2D;
beforeAll(() => {
  vi.stubGlobal('OffscreenCanvas', undefined);
  vi.stubGlobal('Path2D', class { moveTo() {} lineTo() {} closePath() {} arc() {} });
  HTMLCanvasElement.prototype.getContext = (() => paper()) as unknown as typeof getContext;
});
afterAll(() => { vi.unstubAllGlobals(); HTMLCanvasElement.prototype.getContext = getContext; });

const boat = sizes['unit-ship'], sink = 2.772 * (boat - 1);
const W = 1000, H = 600, A = hexAt(14, 6), B = hexAt(15, 6), SHIP = 17 * boat - sink, ELEPHANT = 50, RIDER = 46;
/** The Marib Dam lifts a piece 14.5 units. */
const DAM = ELEPHANT + 14.5;
const ground = (name: string) => name === 'Dam' ? { terrain: 'Plains', landmark: { building: 'MaribDam', city: 1, of: 1 } } : { terrain: name };
/** Each share of the way from A to B, all from one cast, as the page draws it. */
function crossing(from: string, to: string, faction: string, met: boolean, shares: number[], kind = 'Knight', ms = 1000) {
  const view = {
    me: 0, team: 0, turn: 5, width: 6, height: 6, finished: false, diplomacy: { met: met ? [0, 1] : [0], strangers: met ? [] : [1], relations: [] },
    tiles: Array.from({ length: 36 }, (_, i) => ({ explored: true, visible: true, ...ground(i === 14 ? from : i === 15 ? to : 'Plains'), owner: null, resource: null, improvement: null, road: 0, river: 0, ruin: false, wonder: null })),
    players: [{ id: 0, name: 'Rome', faction: 'Rome', era: 3, team: 0, alive: true }, { id: 1, name: 'Other', faction, era: 3, team: 1, alive: true }],
    units: [{ id: 7, owner: 1, kind, military: true, siege: true, pos: B, hp: 100, moves_left: 2, max_moves: 2, strength: 10, level: 2, xp: 0 }],
    cities: [], barbarian_camps: [], research: { known: [] },
  } as unknown as PlayerView;
  const a = hexToPixel(A, HEX_SIZE), b = hexToPixel(B, HEX_SIZE), board = new Board(tableStandIn(6, 6, 0, undefined, true));
  const cam: Camera = { x: (a.x + b.x) / 2, y: a.y, zoom: 1.25, table: { board, lean: 50, turn: 0 } };
  board.look(cam, W, H);
  const poser = unitPoser(), shot = { kind: kind === 'CombatDrone' ? 'drone' : 'arrows', shooter: 7, from: b, to: { x: b.x + 200, y: b.y + 90 } } as FxShot;
  return shares.map((share, k) => {
    const at = { x: a.x + (b.x - a.x) * share, y: a.y };
    const input: RenderInput = {
      view, cam, width: W, height: H, dpr: 1, time: 1000 * k, hover: null, selectedUnit: null, selectedCity: null, path: null, pathAttack: false, pathUnreachable: null,
      pendingLines: [], pendingMarks: new Map(), rangedTiles: null, unitPos: new Map(share < 1 ? [[7, at]] : []), seatColor: '#8c3a32', reducedMotion: false,
      walks: new Map([[7, { path: [A, B], share, elapsed: share }]]),
    };
    expect(!!poser.cast(input)).toBe(k === 0);
    input.modeledUnits = poser.pose(input, ms * k).places;
    input.fx = { plan: { seat: 0, turn: 5, hp: new Map(), ghosts: [], deaths: [], shots: [shot] } as unknown as CombatPlan, t: 0 } as RenderInput['fx'];
    vi.mocked(drawUnitStandard).mockClear();
    vi.mocked(drawTableFx).mockClear();
    transforms.length = 0;
    const { unitHits } = draw(paper(), input), { home, ...place } = input.modeledUnits.get(7)!;
    const [, , badge] = vi.mocked(drawUnitStandard).mock.calls[0]!;
    // The same march in a turn with a shot on the way: he lets go at this share of it.
    const step = { t0: 0, t1: 1000, path: [a, b], from: a, to: b }, loose = { ...shot, target: null, launch: 1000 * share, flight: 680 } as FxShot;
    const plan = { seat: 0, turn: 5, stepMs: 1000, total: 3000, volley: 0, hp: new Map(), ghosts: new Map(), deaths: [], shots: [loose], clashes: [], moves: new Map([[7, [step]]]), captures: [], loots: [], intercepts: [], breaches: [], wallBars: new Map(), cueDelay: new Map() } as unknown as CombatPlan;
    const fires = unitPoser(), then = fxUnits(plan, loose.launch), firing: RenderInput = { ...input, walks: undefined, fx: { plan, t: loose.launch } as RenderInput['fx'], unitPos: then.pos, unitShift: then.shift, ghosts: then.ghosts };
    fires.cast(firing);
    const { rows, places } = fires.pose(firing, 0);
    firing.modeledUnits = places;
    vi.mocked(drawTableFx).mockClear();
    draw(paper(), firing);
    // The piece that shoots, as it is drawn (`Pose::read`): between the two its badge is already on the way to the boat.
    const stand = { x: rows[2]!, y: rows[3]! };
    return { home, badge, hit: unitHits.find((u) => u.id === 7)!.rect, unit: view.units[0]!, hole: transforms.find((m) => Math.abs(m[0]! - 1.7 * 12 * cam.zoom) < 1e-6)!, spot: (high: number) => pieceSpot(cam, W, H, place, high),
      muzzle: vi.mocked(drawTableFx).mock.calls[0]![3].muzzle!(loose)!,
      start: (reach: number, high: number, side: number) => {
        const at = board.stand(cam, W, H, stand), dx = shot.to.x - shot.from.x, dy = shot.to.y - shot.from.y, far = Math.hypot(dx, dy);
        return worldToScreen(cam, W, H, at.x + (dx * reach - dy * side) / far, at.y + (dy * reach + dx * side) / far, high - STONE);
      } };
  });
}

/** Whether it is drawn on the hex it goes to. A figure shows over the water until it is aboard, and from as far out as it comes ashore. */
const left = (from: string, to: string, share: number) => share >= (to === 'Coast' ? 0.72 : from === 'Coast' ? 0.28 : 0.5);

it.each([['Plains', 'Coast'], ['Coast', 'Plains']] as const)('never lets the badge or its clicks jump, from %s to %s', (from, to) => {
  for (const faction of ['Rome', 'India']) {
    const shares = Array.from({ length: 101 }, (_, k) => k / 100), all = crossing(from, to, faction, true, shares, 'Knight', 5);
    const steps = (of: (f: typeof all[number]) => number) => all.slice(1).map((f, k) => Math.abs(of(f) - of(all[k]!)));
    // The way is 78 px long, and the badge comes down by 25 px or so. An elephant also stands aside for its gear.
    expect(Math.max(...steps(f => f.badge.x)), `${faction} x`).toBeLessThan(3);
    expect(Math.max(...steps(f => f.badge.y)), `${faction} y`).toBeLessThan(3);
    expect(Math.max(...steps(f => f.hit.y)), `${faction} clicks`).toBeLessThan(3);
  }
});

it.each([
  ['Plains', 'Coast', 'India', true, ELEPHANT, SHIP], ['Coast', 'Plains', 'India', true, SHIP, ELEPHANT],
  ['Plains', 'Coast', 'Rome', true, RIDER, SHIP], ['Coast', 'Plains', 'Rome', true, SHIP, RIDER],
  ['Plains', 'Coast', 'India', false, RIDER, SHIP], ['Coast', 'Plains', 'India', false, SHIP, RIDER],
  ['Plains', 'Dam', 'India', true, ELEPHANT, DAM], ['Dam', 'Plains', 'India', true, DAM, ELEPHANT],
] as const)('goes with the piece drawn, from %s to %s, of %s, met: %s', (from, to, faction, met, before, after) => {
  const shares = [0, 0.25, 0.49, 0.51, 0.75, 1];
  crossing(from, to, faction, met, shares).forEach(({ home, badge, hit, unit, hole, spot }, k) => {
    const share = shares[k]!, first = spot(before), last = spot(after), gone = left(from, to, share);
    // Between land and water the badge comes down from over the figure to over the boat, all of it after the water's edge.
    const out = to === 'Coast' ? share : 1 - share, low = Math.max(0, 2 * out - 1), down = low * low * (3 - 2 * low);
    const k1 = from === 'Coast' ? 1 - down : to === 'Coast' ? down : Number(share >= 0.5);
    const want = { front: first.front, badge: { x: first.badge.x + (last.badge.x - first.badge.x) * k1, y: first.badge.y + (last.badge.y - first.badge.y) * k1 } };
    expect(home, `${share}`).toBe(gone ? 15 : 14);
    expect(Math.abs(first.badge.y - last.badge.y)).toBeGreaterThan(10);
    expect([badge.x, badge.y], `badge at ${share}`).toEqual([expect.closeTo(want.badge.x, 4), expect.closeTo(want.badge.y, 4)]);
    const box = badgeRect(want.badge, badgeRadius(HEX_SIZE * 1.25), unit, met ? faction : undefined, false, false);
    for (const side of ['x', 'y', 'w', 'h'] as const) expect(hit[side], `clicks at ${share}, ${side}`).toBeCloseTo(box[side], 4);
    expect(hole[5], `hole at ${share}`).toBeCloseTo((want.front.y + want.badge.y) / 2, 4);
  });
});

/** Where a shot starts: how far ahead of the piece, how high in its pack (a drone hangs higher, `lowered`), whether by the arrow's feathers, and how far to the right. */
const ARCHER = [15.1, 34.8, false, 0.4], USUAL = [14, RIDER * 0.6, false, 0], DECK = [14 * boat, 17 * 0.6 * boat - sink, false, 0], KESHIG = [15, 38.5, true, -3];
const drone = sizes['unit-drones'];
it.each([
  ['Plains', 'Coast', 'CombatDrone', 'Rome', true, [14 * drone, 24.6 * drone - 2.772 * (drone - 1) + STONE, false, 0], DECK],
  ['Plains', 'Coast', 'Archer', 'Rome', true, ARCHER, DECK], ['Coast', 'Plains', 'Archer', 'Rome', true, DECK, ARCHER],
  ['Plains', 'Coast', 'Cataphract', 'Rome', true, USUAL, DECK], ['Coast', 'Plains', 'Cataphract', 'Rome', true, DECK, USUAL],
  ['Plains', 'Coast', 'Cataphract', 'Mongols', true, KESHIG, DECK], ['Coast', 'Plains', 'Cataphract', 'Mongols', true, DECK, KESHIG],
  // Not met yet, he shows as a plain Cataphract and shoots as one.
  ['Plains', 'Coast', 'Cataphract', 'Mongols', false, USUAL, DECK], ['Coast', 'Plains', 'Cataphract', 'Mongols', false, DECK, USUAL],
] as const)('shoots from the piece drawn, from %s to %s, a %s of %s, met: %s', (from, to, kind, faction, met, before, after) => {
  const shares = [0, 0.25, 0.49, 0.51, 0.75, 1];
  crossing(from, to, faction, met, shares, kind).forEach(({ muzzle, start }, k) => {
    const share = shares[k]!, shown = left(from, to, share) ? after : before, [reach, high, tail, side] = shown as [number, number, boolean, number], want = start(reach, high, side);
    const rear = shown === ARCHER ? start(-0.5, 34.3, 1.82) : undefined;
    expect(muzzle, `${share}`).toEqual({ x: expect.closeTo(want.x, 4), y: expect.closeTo(want.y, 4), tail,
      rear: rear && { x: expect.closeTo(rear.x, 4), y: expect.closeTo(rear.y, 4) } });
  });
});

const shotScene = (visible: boolean, met = true, over: { seat?: number; turn?: number } = {}) => {
  const at = hexToPixel(A, HEX_SIZE), cam: Camera = { x: at.x, y: at.y, zoom: 1.25, table: { board: new Board(tableStandIn(6, 6, 0, undefined, true)), lean: 50, turn: 0 } };
  cam.table!.board.look(cam, W, H);
  const archer = { id: 7, owner: 1, kind: 'Archer', military: true, siege: false, pos: A, hp: 40, moves_left: 2, max_moves: 2, strength: 10, level: 0, xp: 0 };
  const shot = { kind: 'arrows', shooter: 7, target: null, from: at, to: { x: at.x + 124.7, y: at.y }, launch: 400, flight: 680, hit: true, city: false, atCity: false, seed: 1 } as unknown as FxShot;
  const view = {
    me: 0, team: 0, turn: 5, width: 6, height: 6, finished: false, diplomacy: { met: met ? [0, 1] : [0], strangers: met ? [] : [1], relations: [] },
    tiles: Array.from({ length: 36 }, (_, i) => ({ explored: true, visible: visible || i !== 14, terrain: 'Plains', owner: null, resource: null, improvement: null, road: 0, river: 0, ruin: false, wonder: null })),
    players: [{ id: 0, name: 'Rome', faction: 'Rome', era: 3, team: 0, alive: true }, { id: 1, name: 'Other', faction: 'Egypt', era: 3, team: 1, alive: true }],
    units: [], cities: [], barbarian_camps: [], research: { known: [] },
  } as unknown as PlayerView;
  const death = { unit: archer, t: 1300, seed: 1 }, ghost = { unit: archer, ...at, alpha: 1, sink: 0, tilt: 0 };
  const plan = { seat: 0, turn: 5, ...over, stepMs: 280, total: 3000, volley: 1500, hp: new Map(), ghosts: new Map([[7, archer]]), deaths: [death], shots: [shot], clashes: [], moves: new Map(), captures: [], loots: [], intercepts: [], breaches: [], wallBars: new Map(), cueDelay: new Map() } as unknown as CombatPlan;
  const input = { view, cam, width: W, height: H, dpr: 1, time: 0, hover: null, selectedUnit: null, selectedCity: null, path: null, pathAttack: false, pathUnreachable: null,
    pendingLines: [], pendingMarks: new Map(), rangedTiles: null, seatColor: '#8c3a32', reducedMotion: false, unitPos: new Map(), ghosts: [ghost], fx: { plan, t: 400 } } as unknown as RenderInput, poser = unitPoser();
  poser.cast(input);
  input.modeledUnits = poser.pose(input, 1000).places;
  return { input, at, cam, shot };
};

it('shoots from the weapon of one who falls later in the turn, and of no one this seat may not see', () => {
  const shoot = (...args: Parameters<typeof shotScene>) => {
    const { input, at, cam, shot } = shotScene(...args);
    vi.mocked(drawTableFx).mockClear();
    draw(paper(), input);
    if (!vi.mocked(drawTableFx).mock.calls.length) return null;
    const muzzle = vi.mocked(drawTableFx).mock.calls[0]![3].muzzle!(shot), spot = (reach: number, side: number, high: number) => worldToScreen(cam, W, H, at.x + reach, at.y + side, high - STONE);
    return { muzzle, visible: vi.mocked(drawTableFx).mock.calls[0]![3].visibleShooter!(7), bow: spot(-1, 2, 27), plain: spot(15.1, 0.4, 34.8), rear: spot(-0.5, 1.82, 34.3) };
  };
  const seen = shoot(true)!;
  expect(seen.muzzle).toEqual({ x: expect.closeTo(seen.bow.x, 4), y: expect.closeTo(seen.bow.y, 4), tail: true });
  expect(seen.visible).toBe(true);
  expect(shoot(false)).toMatchObject({ muzzle: null, visible: false });
  // Not met yet, he shoots as a plain Archer.
  const stranger = shoot(true, false)!;
  expect(stranger.muzzle).toEqual({ x: expect.closeTo(stranger.plain.x, 4), y: expect.closeTo(stranger.plain.y, 4), tail: false, rear: stranger.rear });
  // Nothing is drawn of a fight of another seat or turn.
  expect(shoot(true, true, { seat: 1 })).toBeNull();
  expect(shoot(true, true, { turn: 4 })).toBeNull();
});

it.each([true, false])('keeps a fallen archer’s last place for his arrows only on a visible tile (visible %s)', visible => {
  const { input, at, shot } = shotScene(visible, false);
  const death = { ...input.fx!.plan.deaths[0]!, t: 450 };
  const plan = { ...input.fx!.plan, solid: true, deaths: [death] };
  input.fx = { plan, t: 0 };
  if (visible) input.view.units.push({ ...death.unit, id: 8, kind: 'Settler', military: false });
  const poser = unitPoser(), gone = death.t + fallTimes(plan).gone;
  poser.cast(input);
  const frame = (t: number) => {
    input.fx!.t = t;
    input.ghosts = fxUnits(plan, t).ghosts;
    input.modeledUnits = poser.pose(input, t).places;
    vi.mocked(drawTableFx).mockClear();
    draw(paper(), input);
    const v = vi.mocked(drawTableFx).mock.calls[0]![3];
    return { seen: v.visibleShooter!(7), muzzle: v.muzzle!(shot) };
  };
  const last = frame(gone - 1);
  expect(last.seen).toBe(visible);
  if (visible) {
    expect(last.muzzle?.rear).toBeDefined();
    expect(input.modeledUnits!.get(7)!.x).not.toBe(at.x);
  } else expect(last.muzzle).toBeNull();
  expect(frame(gone)).toEqual(last);
  expect(input.modeledUnits!.has(7)).toBe(false);
  expect(frame(gone + 100)).toEqual(last);
});

it('projects a melee gun muzzle at contact with stack and lunge offsets, keeps it fixed as the attacker withdraws, and falls back when unmodeled', () => {
  const from = hexToPixel(A, HEX_SIZE), to = hexToPixel(B, HEX_SIZE);
  const board = new Board(tableStandIn(6, 6, 0, undefined, true));
  const cam: Camera = { x: (from.x + to.x) / 2, y: from.y, zoom: 1.25, table: { board, lean: 50, turn: 0 } };
  board.look(cam, W, H);
  const musket = { id: 7, owner: 0, kind: 'Musketman', military: true, siege: false, pos: A, hp: 100, moves_left: 2, max_moves: 2, strength: 16, level: 0, xp: 0 };
  const partner = { id: 9, owner: 0, kind: 'Settler', military: false, siege: false, pos: A, hp: 100, moves_left: 2, max_moves: 2, strength: 0, level: 0, xp: 0 };
  const clash: FxClash = { attacker: 7, defender: null, from, to, t: 203, stepMs: 400, lunge: true, mounted: false, guns: true, atCity: false, hit: true, seed: 3 };
  const baseView = {
    me: 0, team: 0, turn: 5, width: 6, height: 6, finished: false, diplomacy: { met: [0, 1], strangers: [], relations: [] },
    tiles: Array.from({ length: 36 }, () => ({ explored: true, visible: true, terrain: 'Plains', owner: null, resource: null, improvement: null, road: 0, river: 0, ruin: false, wonder: null })),
    players: [{ id: 0, name: 'Rome', faction: 'Rome', era: 3, team: 0, alive: true }, { id: 1, name: 'Other', faction: 'Egypt', era: 3, team: 1, alive: true }],
    units: [musket, partner], cities: [], barbarian_camps: [], research: { known: [] },
  } as unknown as PlayerView;
  const plan = { seat: 0, turn: 5, stepMs: 400, total: 3000, volley: 0, hp: new Map(), ghosts: new Map(), deaths: [], shots: [], clashes: [clash], moves: new Map(), captures: [], loots: [], intercepts: [], breaches: [], wallBars: new Map(), cueDelay: new Map() } as unknown as CombatPlan;
  const poser = unitPoser();
  const sample = (t: number, modeled = true, viewOverride = baseView, planOverride = plan) => {
    const fxu = fxUnits(planOverride, t);
    const input = {
      view: viewOverride, cam, width: W, height: H, dpr: 1, time: t, hover: null, selectedUnit: null, selectedCity: null, path: null, pathAttack: false, pathUnreachable: null,
      pendingLines: [], pendingMarks: new Map(), rangedTiles: null, seatColor: '#8c3a32', reducedMotion: false,
      unitPos: fxu.pos, unitShift: fxu.shift, ghosts: fxu.ghosts, fx: { plan: planOverride, t },
    } as unknown as RenderInput;
    poser.cast(input);
    const places = poser.pose(input, t).places;
    input.modeledUnits = modeled ? places : new Map();
    vi.mocked(drawTableFx).mockClear();
    draw(paper(), input);
    return { muzzle: vi.mocked(drawTableFx).mock.calls[0]![3].muzzle!(clash), place: places.get(7) };
  };
  const atContact = sample(203), pullingBack = sample(480), missing = sample(203, false);
  // At 203 ms the Musketman is stacked and at peak lunge; at 480 ms he has withdrawn significantly.
  expect(atContact.place!.x - pullingBack.place!.x).toBeGreaterThan(10);
  // Muzzle is projected at contact (including stack + lunge + barrel) and stays fixed in world space as he withdraws!
  const want = worldToScreen(cam, W, H, atContact.place!.x + 31, atContact.place!.y - 0.3, 31.5 - STONE);
  expect(atContact.muzzle).toEqual({ x: expect.closeTo(want.x, 2), y: expect.closeTo(want.y, 2), tail: false });
  expect(pullingBack.muzzle).toEqual({ x: expect.closeTo(atContact.muzzle!.x, 2), y: expect.closeTo(atContact.muzzle!.y, 2), tail: false });
  // Missing 3D model falls back to null.
  expect(missing.muzzle).toBeNull();
  // Charge (!lunge): muzzle stays fixed at mid-step contact even after the attacker arrives on B.
  const chargeClash: FxClash = { ...clash, lunge: false };
  const chargeStep = { t0: 203 - 200, t1: 203 + 176, path: [from, to], from, to };
  const chargePlan = { ...plan, clashes: [chargeClash], moves: new Map([[7, [chargeStep]]]) };
  const chargeView = { ...baseView, units: [{ ...musket, pos: B }, partner] } as unknown as PlayerView;
  const p2 = unitPoser();
  const sampleCharge = (t: number) => {
    const fxu = fxUnits(chargePlan, t);
    const input = {
      view: chargeView, cam, width: W, height: H, dpr: 1, time: t, hover: null, selectedUnit: null, selectedCity: null, path: null, pathAttack: false, pathUnreachable: null,
      pendingLines: [], pendingMarks: new Map(), rangedTiles: null, seatColor: '#8c3a32', reducedMotion: false,
      unitPos: fxu.pos, unitShift: fxu.shift, ghosts: fxu.ghosts, fx: { plan: chargePlan, t },
    } as unknown as RenderInput;
    p2.cast(input);
    const places = p2.pose(input, t).places;
    input.modeledUnits = places;
    vi.mocked(drawTableFx).mockClear();
    draw(paper(), input);
    return { muzzle: vi.mocked(drawTableFx).mock.calls[0]![3].muzzle!(chargeClash), place: places.get(7) };
  };
  const chContact = sampleCharge(203), chArrived = sampleCharge(500);
  expect(chArrived.place!.x - chContact.place!.x).toBeGreaterThan(20);
  expect(chArrived.muzzle).toEqual({ x: expect.closeTo(chContact.muzzle!.x, 2), y: expect.closeTo(chContact.muzzle!.y, 2), tail: false });
  // Ghost attacker (falls right after firing): muzzle works at contact and stays fixed while falling and after the ghost fades.
  const ghostPlan = { ...plan, deaths: [{ unit: musket, t: 263, seed: 1 }], ghosts: new Map([[7, musket]]) } as unknown as CombatPlan;
  const ghostView = { ...baseView, units: [partner] } as unknown as PlayerView;
  const p3 = unitPoser();
  const sampleGhost = (t: number, modeled = true) => {
    const fxu = fxUnits(ghostPlan, t);
    const input = {
      view: ghostView, cam, width: W, height: H, dpr: 1, time: t, hover: null, selectedUnit: null, selectedCity: null, path: null, pathAttack: false, pathUnreachable: null,
      pendingLines: [], pendingMarks: new Map(), rangedTiles: null, seatColor: '#8c3a32', reducedMotion: false,
      unitPos: fxu.pos, unitShift: fxu.shift, ghosts: fxu.ghosts, fx: { plan: ghostPlan, t },
    } as unknown as RenderInput;
    p3.cast(input);
    const places = p3.pose(input, t).places;
    input.modeledUnits = modeled ? places : new Map();
    vi.mocked(drawTableFx).mockClear();
    draw(paper(), input);
    return vi.mocked(drawTableFx).mock.calls[0]![3].muzzle!(clash);
  };
  const ghContact = sampleGhost(203), ghFalling = sampleGhost(500), ghGone = sampleGhost(1100);
  expect(ghContact).toEqual({ x: expect.closeTo(atContact.muzzle!.x, 2), y: expect.closeTo(atContact.muzzle!.y, 2), tail: false });
  expect(ghFalling).toEqual({ x: expect.closeTo(atContact.muzzle!.x, 2), y: expect.closeTo(atContact.muzzle!.y, 2), tail: false });
  expect(ghGone).toEqual({ x: expect.closeTo(atContact.muzzle!.x, 2), y: expect.closeTo(atContact.muzzle!.y, 2), tail: false });
  expect(sampleGhost(203, false)).toBeNull();
});

it('draws the blow and the landing at the fallen defender’s stand beside a partner', () => {
  const { input, at } = shotScene(true);
  const death = { ...input.fx!.plan.deaths[0]!, atContact: true as const };
  const clash: FxClash = { attacker: null, defender: death.unit.id, from: hexToPixel(B, HEX_SIZE), to: at, t: death.t, lunge: false, mounted: false, guns: false, atCity: false, hit: true, seed: 3 };
  const plan = { ...input.fx!.plan, solid: true, shots: [], clashes: [clash], deaths: [death] };
  input.fx = { plan, t: death.t };
  input.view.units.push({ ...death.unit, id: 8, kind: 'Settler', military: false });
  const poser = unitPoser();
  const sample = (dt: number) => {
    input.fx!.t = death.t + dt;
    input.ghosts = fxUnits(plan, input.fx!.t).ghosts;
    poser.cast(input);
    input.modeledUnits = poser.pose(input, input.fx!.t).places;
    vi.mocked(drawTableFx).mockClear();
    draw(paper(), input);
    const [, , , table, fell] = vi.mocked(drawTableFx).mock.calls[0]!;
    return { hit: table.defender!(clash), landing: fell(death) };
  };
  const blow = sample(0), { x, y } = input.modeledUnits!.get(death.unit.id)!;
  expect(Math.abs(x - at.x)).toBeGreaterThan(16);
  expect(blow.hit).toEqual({ x, y, kind: death.unit.kind, owner: death.unit.owner });
  expect(sample(340).landing).toEqual(blow.hit);
  expect(sample(744).hit).toEqual(blow.hit);
  // Smoke from a machine can last longer than its model.
  expect(sample(fallTimes(plan).gone).landing).toEqual(blow.hit);
});

it('keeps the resource aside through the fall and times the word to the dying unit alone', () => {
  const { input, at } = shotScene(true);
  input.view.tiles[14].resource = 'Wheat';
  input.cues = [{ unit: 7, fallen: { type: 'UnitDestroyed', unit: 7, owner: 1, unit_kind: 'Archer', at: A }, text: 'Destroyed', tone: 'good', hex: A, alpha: 1, rise: 10 }];
  const death = input.fx!.plan.deaths[0], ghost = input.ghosts![0];
  const sample = (t: number, alpha?: number) => {
    input.fx!.t = t;
    input.ghosts = alpha == null ? [] : [{ ...ghost, alpha }];
    const fillText = vi.fn(), drawImage = vi.fn();
    draw(paper({ fillText, drawImage }), input);
    return { word: fillText.mock.calls.find(([text]) => text === 'Destroyed'), marker: drawImage.mock.calls.find(([img]) => img === wheat)?.slice(1) };
  };
  const waiting = sample(death.t - 1, 1), falling = sample(death.t, 1), fading = sample(death.t + 1, 0.5);
  const front = pieceSpot(input.cam, W, H, at, 40).front;
  expect(waiting.word).toBeUndefined();
  expect(Math.abs(falling.word![1] - front.x)).toBeLessThan(60);
  expect(falling.word![2]).toBeGreaterThan(front.y);
  expect(fading.word).toEqual(falling.word);
  expect(waiting.marker).toBeDefined();
  expect(falling.marker).toEqual(waiting.marker);
  expect(fading.marker).toEqual(waiting.marker);
  // A casualty crossing another tile does not move the marker on its destination.
  input.modeledUnits = new Map();
  input.ghosts = [{ ...ghost, ...hexToPixel(B, HEX_SIZE) }];
  const drawImage = vi.fn();
  draw(paper({ drawImage }), input);
  expect(drawImage.mock.calls.find(([img]) => img === wheat)?.slice(1)).toEqual(waiting.marker);
  const gone = sample(death.t + CUE_MIN_MS);
  expect(gone.word).toEqual(falling.word);
  expect(gone.marker).toEqual(waiting.marker);
  const cleared = sample(death.t + CUE_MIN_MS + CUE_LEAVE_FADE_MS);
  expect(cleared.word).toBeUndefined();
  expect(cleared.marker).not.toEqual(waiting.marker);
  // With animations off the winner is already standing on the tile.
  input.view.units = [{ ...death.unit, id: 8, owner: 0 }];
  input.reducedMotion = true;
  input.fx = null;
  const fillText = vi.fn();
  draw(paper({ fillText }), input);
  expect(fillText.mock.calls.some(([text]) => text === 'Destroyed')).toBe(true);
});

it('holds the loss still as the winner and its damage number cross onto that hex', () => {
  const { input, at } = shotScene(true);
  const win = { ...input.fx!.plan.deaths[0].unit, id: 8, owner: 0 };
  input.view.units = [win];
  input.modeledUnits = new Map();
  input.cues = [
    { unit: 7, fallen: { type: 'UnitDestroyed', unit: 7, owner: 1, unit_kind: 'Archer', at: A }, text: 'Destroyed', tone: 'good', hex: A, alpha: 1, rise: 0 },
    { unit: 8, text: '−25', tone: 'bad', hex: B, alpha: 1, rise: 0 },
  ];
  const sample = (share: number) => {
    input.fx!.t = input.fx!.plan.deaths[0].t + share * CUE_MIN_MS;
    if (share === 1) input.ghosts = [];
    const from = hexToPixel(B, HEX_SIZE), pos = { x: from.x + share * (at.x - from.x), y: at.y };
    input.unitPos.set(8, pos);
    const fillText = vi.fn();
    draw(paper({ fillText, measureText: (s: string) => ({ width: s.length * 10 }) }), input);
    const number = fillText.mock.calls.find(([text]) => text === '−25')!;
    const front = pieceSpot(input.cam, W, H, pos, 40).front;
    return { loss: fillText.mock.calls.find(([text]) => text === 'Destroyed'), dx: number[1] - front.x, dy: number[2] - front.y };
  };
  const first = sample(0);
  expect(first.loss).toBeDefined();
  for (const share of [0.25, 0.5, 0.75, 1]) {
    const next = sample(share);
    expect(next.loss).toEqual(first.loss);
    expect(next.dx).toBeCloseTo(first.dx);
    expect(next.dy).toBeCloseTo(first.dy);
  }
});

it('keeps the survivor’s number still when the last fight ends before the number fades', () => {
  const { input } = shotScene(true);
  input.cam.zoom = 0.9;
  input.cam.table!.board.look(input.cam, W, H);
  const pos = { q: A.q, r: A.r - 1 };
  input.view.units = [{ ...input.fx!.plan.deaths[0].unit, id: 8, owner: 0, pos }];
  input.modeledUnits = new Map();
  input.ghosts = [];
  input.cues = [
    { unit: 7, fallen: { type: 'UnitDestroyed', unit: 7, owner: 1, unit_kind: 'Archer', at: A }, text: 'Destroyed', tone: 'good', hex: A, alpha: 1, rise: 0 },
    { unit: 8, text: '−25', tone: 'bad', hex: pos, alpha: 1, rise: 0 },
  ];
  const sample = () => {
    const fillText = vi.fn();
    draw(paper({ fillText, measureText: (s: string) => ({ width: s.length * 10 }) }), input);
    expect(fillText.mock.calls.some(([s]) => s === 'Destroyed')).toBe(false);
    return fillText.mock.calls.find(([s]) => s === '−25');
  };
  input.fx!.t = 2900;
  const before = sample();
  expect(before).toBeDefined();
  input.fx = null;
  expect(sample()).toEqual(before);
});

it('uses the gap below the leader ribbon for a diagonal charge at 1000×600', () => {
  const { input } = shotScene(true);
  const death = input.fx!.plan.deaths[0];
  // The recorded base is at (500, 308). The flat test board has no terrain height.
  input.cam.y += 4;
  input.cam.table!.board.look(input.cam, W, H);
  death.unit.kind = 'Spearman';
  death.unit.owner = 0;
  input.view.units = [14, 3, 19, 20].map((tile, i) => ({ ...death.unit, owner: 1, id: 8 + i, pos: hexAt(tile, 6) }));
  input.modeledUnits = new Map();
  input.fx!.t = death.t + 700;
  input.ghosts = [];
  input.cues = [
    { unit: 7, fallen: { type: 'UnitDestroyed', unit: 7, owner: 0, unit_kind: 'Spearman', at: A }, text: 'Destroyed', tone: 'bad', hex: A, alpha: 1, rise: 0 },
    { unit: 8, text: '−25', tone: 'good', hex: hexAt(8, 6), alpha: 1, rise: 0 },
  ];
  // The sidebar and its dock both enclose the empty space left of Missions.
  const sidebar = { x: 486, y: 62, w: 498, h: 144 };
  input.lensAvoid = [sidebar, sidebar];
  input.panelFaces = [{ ...sidebar, h: 64 }, { x: 672, y: 132, w: 312, h: 74 }];
  const fillText = vi.fn();
  draw(paper({ fillText, measureText: (s: string) => ({ width: s === 'Destroyed' ? 94 : 35 }) }), input);
  const [, nx, ny] = fillText.mock.calls.find(([text]) => text === '−25')!;
  const [, lx, ly] = fillText.mock.calls.find(([text]) => text === 'Destroyed')!;
  expect(nx).toBeCloseTo(500, 0);
  expect(ny + 12).toBeLessThan(226);
  expect(ny - 12).toBeGreaterThan(126);
  expect(lx - 11).toBeCloseTo(500, 0);
  expect(ly - 12).toBeGreaterThan(305);
});

it('keeps the whole loss including its symbol beside the open sidebar', () => {
  const { input } = shotScene(true);
  input.cam.x -= 100;
  input.cam.table!.board.look(input.cam, W, H);
  input.fx!.t = input.fx!.plan.deaths[0].t + 150;
  input.cues = [{ unit: 7, fallen: { type: 'UnitDestroyed', unit: 7, owner: 1, unit_kind: 'Archer', at: A }, text: 'Destroyed', tone: 'good', hex: A, alpha: 1, rise: 0 }];
  const panel = { x: 672, y: 132, w: 312, h: 248 };
  const sample = () => {
    const fillText = vi.fn();
    draw(paper({ fillText, measureText: () => ({ width: 94 }) }), input);
    return fillText.mock.calls.find(([text]) => text === 'Destroyed')!;
  };
  expect(sample()[1] + 47).toBeGreaterThan(panel.x);
  input.panelFaces = [panel];
  const [, x, y] = sample();
  expect(x + 47 + 3).toBeLessThan(panel.x);
  expect(x - 47 - 22 - 3).toBeGreaterThan(0);
  expect(y).toBeGreaterThan(panel.y);
  expect(y).toBeLessThan(panel.y + panel.h);
});

it.each(['fight', 'glide'])('keeps the resource aside until the unit has left its tile, in a %s', (how) => {
  const { input } = shotScene(false), a = hexToPixel(A, HEX_SIZE), b = hexToPixel(B, HEX_SIZE);
  const unit = { id: 9, owner: 0, kind: 'Archer', military: true, pos: B, hp: 100, moves_left: 2, max_moves: 2, strength: 10, level: 0, xp: 0 } as unknown as PlayerView['units'][number];
  input.view.tiles[14].resource = 'Wheat';
  const marker = (share: number, moving = true, at = A, t = share * 1000) => {
    const p = { x: a.x + (b.x - a.x) * share, y: a.y };
    // A new view, as after an order: where units rest is kept by view.
    input.view = { ...input.view, units: [{ ...unit, pos: at }] };
    input.unitPos = moving && t < 1000 ? new Map([[9, p]]) : new Map();
    input.modeledUnits = new Map([[9, moving ? p : hexToPixel(at, HEX_SIZE)]]);
    input.walks = moving && how === 'glide' ? new Map([[9, { path: [A, B], share, elapsed: share }]]) : undefined;
    input.fx = moving && how === 'fight' ? { plan: { seat: 0, turn: 5, hp: new Map(), ghosts: [], deaths: [], shots: [], clashes: [], moves: new Map([[9, [{ t0: 0, t1: 1000, path: [a, b], from: a, to: b }]]]) } as unknown as CombatPlan, t } as RenderInput['fx'] : null;
    const drawImage = vi.fn();
    draw(paper({ drawImage }), input);
    return drawImage.mock.calls.find(([img]) => img === wheat)!.slice(1);
  };
  const standing = marker(0, false), empty = marker(0, false, B);
  expect(standing).not.toEqual(empty);
  expect(marker(0, true, B)).toEqual(standing);
  expect(marker(0.4, true, B)).toEqual(standing);
  expect(marker(0.6, true, B)).toEqual(empty);
  if (how === 'glide') return;
  // A tank fires from home first, and drives when its step in the plan is over.
  expect(marker(0.1, true, B, 1300)).toEqual(standing);
  expect(marker(0.6, true, B, 1600)).toEqual(empty);
});
