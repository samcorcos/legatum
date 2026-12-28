// @vitest-environment happy-dom
// The 3D map's own fog of war lies under the canvas: the 2D map's veil and vignette are not laid over it.
import { afterEach, expect, it, vi } from 'vitest';
import type { PlayerView, UnitView } from '../types';
import { draw, type RenderInput } from './render';
import * as sprites from './sprites';
import { NORMAL } from './stance';
import { MAP_STYLES } from './style';
import { tableStandIn } from './tableStandIn';
import { Board } from './view';

afterEach(() => { vi.restoreAllMocks(); vi.unstubAllGlobals(); });

const size = 4;

/** A map of 4 by 4 with one hex remembered and one unexplored, and what `draw` puts on it. */
function scene(units: Partial<UnitView>[] = []) {
  const tile = { explored: true, visible: true, terrain: 'Grassland', river: 0, owner: null, resource: null, improvement: null, road: 0, ruin: false, wonder: null };
  const view = {
    me: 0, turn: 1, team: 0, width: size, height: size, tiles: Array.from({ length: size * size }, (_, i) => ({ ...tile, visible: i !== 5 && i !== 10, explored: i !== 10 })), cities: [], units,
    players: [{ id: 0, faction: 'Rome', team: 0, era: 1, alive: true }], diplomacy: { relations: [], actions: [] }, barbarian_camps: [], aircraft: [], finished: false,
  } as unknown as PlayerView;
  // Every fill, by the colour or the stops of the gradient it was made with, and every line's colour, the land's painted
  // chunks included.
  const lines: string[] = [];
  const picture = () => {
    const fills: string[] = [];
    const own: Record<string, unknown> = {
      canvas: { width: 800, height: 600 }, fillStyle: '',
      measureText: () => ({ width: 20 }), createPattern: () => ({ setTransform() {} }), getTransform: () => ({ a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 }),
      createImageData: (w: number, h: number) => ({ data: new Uint8ClampedArray(w * h * 4), width: w, height: h }),
      getImageData: (_x: number, _y: number, w: number, h: number) => ({ data: new Uint8ClampedArray(w * h * 4), width: w, height: h }),
    };
    const gradient = () => { const stops: string[] = []; return { addColorStop: (_: number, c: string) => stops.push(c), toString: () => `gradient ${stops.join(' ')}` }; };
    own.createRadialGradient = own.createLinearGradient = gradient;
    own.stroke = () => lines.push(String(own.strokeStyle));
    own.fill = own.fillRect = () => fills.push(String(own.fillStyle));
    const ctx = new Proxy(own, { get: (o, k) => k in o ? o[k as string] : () => {}, set: (o, k, v) => { o[k as string] = v; return true; } });
    return { ctx: ctx as unknown as CanvasRenderingContext2D, fills };
  };
  vi.stubGlobal('OffscreenCanvas', undefined);
  vi.stubGlobal('Path2D', class { moveTo() {} lineTo() {} closePath() {} arc() {} ellipse() {} rect() {} addPath() {} });
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(picture().ctx as never);
  const style = MAP_STYLES.atlas;
  const seen = (table?: RenderInput['cam']['table']) => {
    lines.length = 0;
    // The land is painted a stage a frame.
    for (let n = 0; n < 60; n++) frame(table);
    const fills = frame(table);
    const dark = fills.filter((f) => f.startsWith('gradient') && f.trimEnd().endsWith(`${style.vignette})`)).length;
    return { veil: fills.includes(style.unexplored), vignette: dark, sight: lines.includes(style.fog.edge), known: lines.includes(style.unexploredEdge) };
  };
  const frame = (table?: RenderInput['cam']['table'], pieces: Partial<RenderInput> = {}) => {
    const { ctx, fills } = picture();
    draw(ctx, {
      view, cam: { x: 80, y: 60, zoom: 1, table }, width: 800, height: 600, dpr: 1, time: 0, hover: null, selectedUnit: null, selectedCity: null, path: null, pathAttack: false,
      pathUnreachable: null, pendingLines: [], pendingMarks: new Map(), rangedTiles: null, unitPos: new Map(), seatColor: '#9a3322', reducedMotion: false,
      ...pieces, fogReveals: [{ hex: { q: 1, r: 1 }, ms: 0 }],
    });
    return fills;
  };
  return { frame, flat: () => seen(), table: () => seen({ ...NORMAL, board: new Board(tableStandIn(size, size, 0)) }) };
}

it('lays no parchment veil and no vignette over the 3D map, nor lines along the edges of sight and of known land, and keeps them all in 2D', () => {
  const { flat, table } = scene();
  expect(flat()).toEqual({ veil: true, vignette: 1, sight: true, known: true });
  expect(table()).toEqual({ veil: false, vignette: 0, sight: false, known: false });
});

it('paints a revealed Archer on remembered ground and stops once a solid piece stands there', () => {
  const pos = { q: 1, r: 1 }; // tile 5
  const { frame } = scene([{ id: 7, owner: 1, kind: 'Archer', pos, military: true, hp: 100, level: 1 }]);
  const table = { ...NORMAL, board: new Board(tableStandIn(size, size, 0)) };
  const token = vi.spyOn(sprites, 'drawToken');
  frame(table, { modeledUnits: new Map() });
  expect(token).toHaveBeenCalledOnce();
  expect(token.mock.calls[0]![2]).toBe('Archer');
  frame(table, { modeledUnits: new Map([[7, { x: 80, y: 60 }]]) });
  expect(token).toHaveBeenCalledOnce();
});
