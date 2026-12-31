// @vitest-environment happy-dom
import { afterAll, beforeAll, beforeEach, expect, it, vi } from 'vitest';
import { hexAt } from '../hex';
import type { Event, PlayerView, UnitView } from '../types';
import { buildCombatPlan, fxUnits } from './combatFx';
import { edgeNow, edgeOfPlan } from './edgeOfSight';
import { draw, type RenderInput } from './render';
import { drawToken, drawTokenHealth, drawVeteranName } from './sprites';
import { unitAnimFrame } from '../unitAnim';
import { tableStandIn } from './tableStandIn';
import { drawUnitStandard } from './unitStandard';
import { Board } from './view';

// A wounded unit that walks out of sight keeps all its marks while it fades, on both maps.
vi.mock('./unitStandard', async (original) => ({ ...await original<object>(), drawUnitStandard: vi.fn() }));
vi.mock('./sprites', async (original) => ({ ...await original<object>(), drawToken: vi.fn(), drawTokenHealth: vi.fn(), drawVeteranName: vi.fn() }));
vi.mock('../unitAnim', async (original) => ({ ...await original<object>(), unitAnimFrame: vi.fn(() => null) }));
const getContext = HTMLCanvasElement.prototype.getContext;
const paper = () => {
  const own: Record<PropertyKey, unknown> = {
    canvas: { width: 1000, height: 600 }, globalAlpha: 1, measureText: () => ({ width: 20 }), createLinearGradient: () => ({ addColorStop() {} }), createRadialGradient: () => ({ addColorStop() {} }),
    createPattern: () => ({ setTransform() {} }), getImageData: () => ({ data: new Uint8ClampedArray(16) }), createImageData: () => ({ data: new Uint8ClampedArray(16) }),
  }, kept: unknown[] = [];
  own.save = () => { kept.push(own.globalAlpha); };
  own.restore = () => { own.globalAlpha = kept.pop(); };
  return new Proxy(own, { get: (o, k) => o[k] ?? (() => {}), set: (o, k, v) => { if (k === 'globalAlpha') o[k] = v; return true; } }) as unknown as CanvasRenderingContext2D;
};
beforeAll(() => {
  vi.stubGlobal('OffscreenCanvas', undefined);
  vi.stubGlobal('Path2D', class { moveTo() {} lineTo() {} closePath() {} arc() {} });
  HTMLCanvasElement.prototype.getContext = (() => paper()) as unknown as typeof getContext;
});
beforeEach(() => { vi.clearAllMocks(); });
afterAll(() => { vi.unstubAllGlobals(); HTMLCanvasElement.prototype.getContext = getContext; });

const A = hexAt(14, 6), B = hexAt(15, 6), MINE = hexAt(32, 6);
function turn(dark: number[], to = B) {
  const unit = (id: number, owner: number, pos: typeof A) => ({ id, owner, kind: 'Spearman', military: true, pos, hp: 100, moves_left: 2, max_moves: 2, strength: 10, level: 0, xp: 0 }) as unknown as UnitView;
  const view = (units: UnitView[], dark: number[] = []) => ({
    me: 0, team: 0, turn: 5, width: 6, height: 6, finished: false, diplomacy: { met: [0, 1], strangers: [], relations: [] },
    tiles: Array.from({ length: 36 }, (_, i) => ({ explored: true, visible: !dark.includes(i), terrain: 'Plains', owner: null, resource: null, improvement: null, road: 0, river: 0, ruin: false, wonder: null })),
    players: [{ id: 0, name: 'Rome', faction: 'Rome', era: 1, team: 0, alive: true }, { id: 1, name: 'Athens', faction: 'Athens', era: 1, team: 1, alive: true }],
    units, cities: [], barbarian_camps: [], research: { known: [] },
  }) as unknown as PlayerView;
  const shot = { type: 'Battle', ranged: true, attacker: 1, attacker_owner: 0, defender: { kind: 'Unit', unit: 9, owner: 1, unit_kind: 'Spearman' }, at: A, attacker_at: MINE, damage_to_attacker: 0, damage_to_defender: 60, attacker_hp_after: 100, defender_hp_after: 40, meeting: false } as unknown as Event;
  const events = [shot, { type: 'UnitMoved', unit: 9, owner: 1, from: A, to }, { type: 'UnitMoved', unit: 9, owner: 1, from: to, to: null }] as Event[];
  const after = view([unit(1, 0, MINE)], dark), plan = buildCombatPlan(events, view([unit(1, 0, MINE), { ...unit(9, 1, A), name: 'Shield of Athens' }]), after, { queue: true })!;
  const edge = edgeOfPlan(plan)!, { leaves } = edge.units.get(9)!.steps[0]!;
  return (table: boolean, share: number) => {
    const t = leaves!.from + (leaves!.to - leaves!.from) * share, u = fxUnits(plan, t, true), board = new Board(tableStandIn(6, 6, 0, undefined, true));
    const cam = { x: u.pos.get(9)!.x, y: u.pos.get(9)!.y, zoom: 1.25, ...(table && { table: { board, lean: 50, turn: 0 } }) };
    if (table) board.look(cam as Parameters<Board['look']>[0], 1000, 600);
    const input = { view: after, cam, width: 1000, height: 600, dpr: 1, time: 0, hover: null, selectedUnit: null, selectedCity: null, path: null, pathAttack: false, pathUnreachable: null, pendingLines: [], pendingMarks: new Map(),
      rangedTiles: null, unitPos: u.pos, unitShift: u.shift, ghosts: u.ghosts, unitMotion: u.motion, spriteMode: 'painterly', seatColor: '#8c3a32', reducedMotion: false, fx: { plan, t }, edge, edgeUnits: edgeNow(edge, after, t) } as unknown as RenderInput;
    const alphas: number[] = [], rec = (ctx: CanvasRenderingContext2D) => { alphas.push(ctx.globalAlpha); };
    vi.mocked(drawTokenHealth).mockImplementation(rec);
    return { ...draw(paper(), input), alphas };
  };
}

it('keeps its health bar and its name on the 2D map, as faded as its token', () => {
  const at = turn([]), token: number[] = [];
  vi.mocked(drawToken).mockImplementation((ctx, _look, _kind, _color, _military, _x, _y, _w, _dpr, owner) => { if (owner === 1) token.push(ctx.globalAlpha); });
  const name: number[] = [];
  vi.mocked(drawVeteranName).mockImplementation((ctx) => { name.push(ctx.globalAlpha); });
  const { alphas } = at(false, 0.5);
  expect(name).toEqual([0.5]);
  expect(token).toEqual([0.5]);
  expect(alphas).toEqual([0.5]);
  expect(vi.mocked(drawTokenHealth).mock.calls[0]![2]).toBe(40);
  token.length = 0;
  at(false, 1);
  expect(token).toEqual([]);
});

it('has the health of now on its badge on the 3D map, takes no click, and has no badge where no figure can stand', () => {
  const rival = () => vi.mocked(drawUnitStandard).mock.calls.filter(([, look]) => look.hp === 40);
  const { unitHits } = turn([])(true, 0.5);
  expect(rival()).toHaveLength(1);
  expect(unitHits.map((u) => u.id)).toEqual([1]);
  vi.mocked(drawUnitStandard).mockClear();
  turn([14, 15])(true, 0.5);
  expect(rival()).toHaveLength(0);
});

it('keeps the way it walked on the 2D map while it fades', () => {
  const facing = (to: typeof A) => { vi.mocked(unitAnimFrame).mockClear(); turn([], to)(false, 0.5); return vi.mocked(unitAnimFrame).mock.calls.map(([, , s]) => [s.cycle, s.facing]); };
  expect(facing(hexAt(13, 6))).toEqual([['idle', 'sw']]);
  // Its painting faces this way already.
  expect(facing(B)).toEqual([]);
});
