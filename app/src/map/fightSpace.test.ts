// @vitest-environment happy-dom
import { afterAll, beforeAll, expect, it, vi } from 'vitest';
import { hexAt, hexToPixel } from '../hex';
import type { Event, PlayerView } from '../types';
import { buildCombatPlan, fxUnits, SOLID_PACE } from './combatFx';
import { battleCues, cuesAt } from './cues';
import { drawTableFx } from './combatFxTable';
import { fightSpaces } from './fightSpace';
import { HEX_SIZE } from './grid';
import { draw, type RenderInput } from './render';
import { tableStandIn } from './tableStandIn';
import { unitPoser } from './unitPoses';
import { Board, type Camera } from './view';

// Where the words and numbers of a fight go on the 3D map, through the game's own plan, poses and drawing.

vi.mock('../icons', async (original) => ({ ...await original<object>(), resourceArtSprite: () => ({ width: 20 }) }));
vi.mock('./unitStandard', async (original) => ({ ...await original<object>(), drawUnitStandard: vi.fn() }));
vi.mock('./combatFxTable', async (original) => ({ ...await original<object>(), drawTableFx: vi.fn() }));
const getContext = HTMLCanvasElement.prototype.getContext;
const paper = (record = {}) => new Proxy({
  canvas: { width: 1000, height: 600 }, measureText: (s: string) => ({ width: s === 'Destroyed' ? 94 : 35 }), createLinearGradient: () => ({ addColorStop() {} }), createRadialGradient: () => ({ addColorStop() {} }),
  createPattern: () => ({ setTransform() {} }), getImageData: () => ({ data: new Uint8ClampedArray(16) }), createImageData: () => ({ data: new Uint8ClampedArray(16) }), ...record,
}, { get: (o, k) => (o as Record<PropertyKey, unknown>)[k] ?? (() => {}), set: () => true }) as unknown as CanvasRenderingContext2D;
beforeAll(() => {
  vi.stubGlobal('OffscreenCanvas', undefined);
  vi.stubGlobal('Path2D', class { moveTo() {} lineTo() {} closePath() {} arc() {} });
  HTMLCanvasElement.prototype.getContext = (() => paper()) as unknown as typeof getContext;
});
afterAll(() => { vi.unstubAllGlobals(); HTMLCanvasElement.prototype.getContext = getContext; });

const W = 1000, H = 600, SIZE = 24, AT = hexAt(12 * SIZE + 12, SIZE);
const DIRS = { E: [1, 0], SE: [0, 1], SW: [-1, 1], W: [-1, 0], NW: [0, -1], NE: [1, -1] } as const;
type Box = { x: number; y: number; w: number; h: number };
const covered = (label: Box, b: Box) => Math.max(0, Math.min(label.x + label.w, b.x + b.w) - Math.max(label.x, b.x)) * Math.max(0, Math.min(label.y + label.h, b.y + b.h) - Math.max(label.y, b.y)) / (b.w * b.h);

/** A unit of `kind` destroys a Spearman to its `dir`, at a `loss` to itself: the word's box at times after the blow, and what the fight shows. */
function kill(kind: string, dir: keyof typeof DIRS, loss: number, zoom = 1.25) {
  const [q, r] = DIRS[dir], from = { q: AT.q - q, r: AT.r - r };
  const unit = (id: number, owner: number, kind: string, pos: object, hp = 100) => ({ id, owner, kind, military: true, siege: false, pos, hp, moves_left: 2, max_moves: 2, strength: 20, level: 0, xp: 0 });
  const view = (units: object[]) => ({
    me: 0, team: 0, turn: 5, width: SIZE, height: SIZE, finished: false, diplomacy: { met: [0, 1], strangers: [], relations: [] },
    tiles: Array.from({ length: SIZE * SIZE }, () => ({ explored: true, visible: true, terrain: 'Plains', owner: null, resource: null, improvement: null, road: 0, river: 0, ruin: false, wonder: null })),
    players: [{ id: 0, name: 'Rome', faction: 'Rome', era: 3, team: 0, alive: true }, { id: 1, name: 'Greece', faction: 'Greece', era: 3, team: 1, alive: true }],
    units, cities: [], barbarian_camps: [], research: { known: [] }, aircraft: [],
  }) as unknown as PlayerView;
  const before = view([unit(7, 0, kind, from), unit(8, 1, 'Spearman', AT)]), after = view([unit(7, 0, kind, AT, 100 - loss)]);
  const events = [
    { type: 'Battle', attacker: 7, attacker_owner: 0, defender: { kind: 'Unit', unit: 8, owner: 1, unit_kind: 'Spearman' }, at: AT, attacker_at: from, damage_to_attacker: loss, damage_to_defender: 100, attacker_hp_after: 100 - loss, defender_hp_after: 0, ranged: false, meeting: false },
    { type: 'UnitDestroyed', unit: 8, owner: 1, unit_kind: 'Spearman', at: AT }, { type: 'UnitMoved', unit: 7, owner: 0, from, to: AT },
  ] as unknown as Event[];
  const plan = buildCombatPlan(events, before, after, { queue: true, pace: SOLID_PACE })!, c = plan.clashes[0]!;
  const mid = hexToPixel(AT, HEX_SIZE), board = new Board(tableStandIn(SIZE, SIZE, 0, undefined, true)), cam: Camera = { x: mid.x, y: mid.y, zoom, table: { board, lean: 50, turn: 0 } };
  board.look(cam, W, H);
  const poser = unitPoser(), cues = battleCues(events, after, '3d');
  let input!: RenderInput;
  const words = [100, 400, 700, 900].map((dt) => {
    const t = c.t + dt, u = fxUnits(plan, t);
    input = { view: after, cam, width: W, height: H, dpr: 1, time: t, hover: null, selectedUnit: null, selectedCity: null, path: null, pathAttack: false, pathUnreachable: null, pendingLines: [], pendingMarks: new Map(), rangedTiles: null,
      seatColor: '#8c3a32', reducedMotion: false, unitPos: u.pos, unitShift: u.shift, ghosts: u.ghosts, fx: { plan, t }, cues: cuesAt(cues, t, false, (h) => plan.cueDelay.get(`${h.q},${h.r}`) ?? 0) };
    poser.cast(input);
    input.modeledUnits = poser.pose(input, t).places;
    vi.mocked(drawTableFx).mockClear();
    draw(paper(), input);
    // The word is placed last, after every number.
    const b = vi.mocked(drawTableFx).mock.calls[0]![3].figures!.at(-1)!, high = (b.h - 6) * 0.84;
    // The word itself, without the room kept round it.
    return { x: b.x + 3, y: b.y + (b.h - high) / 2, w: b.w - 6, h: high };
  });
  return { words, fight: fightSpaces(input, plan, new Map())[0]!.boxes };
}

it.each(Object.keys(DIRS) as (keyof typeof DIRS)[])('keeps "Destroyed" off the body, the attacker, his weapon and his flag, in one place, striking %s', (dir) => {
  for (const kind of ['Spearman', 'Cuirassier', 'Tank']) for (const loss of [0, 12]) for (const zoom of [1, 1.25]) {
    const { words, fight } = kill(kind, dir, loss, zoom);
    expect(new Set(words.map((b) => `${b.x.toFixed(2)},${b.y.toFixed(2)}`)).size, `${kind} ${loss} ${zoom}`).toBe(1);
    expect(fight).toHaveLength(4);
    for (const [i, b] of fight.entries()) expect(covered(words[0]!, b), `${kind} ${loss} ${zoom}: ${['body', 'attacker', 'weapon', 'flag'][i]}`).toBeLessThanOrEqual(i === 3 ? 0.05 : 0.1);
  }
});
