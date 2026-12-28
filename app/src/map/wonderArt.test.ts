import { afterEach, expect, it, vi } from 'vitest';
import { tableStandIn } from './tableStandIn';
import { onWonderArtLoad, wonderBadgeAt, wonderImage } from './wonderArt';

afterEach(() => vi.unstubAllGlobals());

it('notifies the map when a natural-wonder image finishes loading or fails', () => {
  const created: { src: string; onload: null | (() => void); onerror: null | (() => void) }[] = [];
  vi.stubGlobal('Image', class {
    src = '';
    onload: null | (() => void) = null;
    onerror: null | (() => void) = null;
    complete = false;
    naturalWidth = 0;
    constructor() { created.push(this); }
  });
  const redraw = vi.fn();
  const off = onWonderArtLoad(redraw);
  wonderImage('MountFuji');
  expect(created).toHaveLength(1);
  expect(created[0].src).toContain('mount-fuji-b-512.png');
  created[0].onload?.();
  expect(redraw).toHaveBeenCalledTimes(1);
  off();
  wonderImage('VictoriaFalls');
  created[1].onerror?.();
  expect(redraw).toHaveBeenCalledTimes(1);
});

it('paints no wonder that has ground of its own on the 3D board', async () => {
  const { drawWonderArt } = await import('./wonderArt');
  vi.stubGlobal('Image', class { complete = true; naturalWidth = 512; src = ''; });
  const drawImage = vi.fn(), ctx = { save: vi.fn(), restore: vi.fn(), setTransform: vi.fn(), drawImage } as unknown as CanvasRenderingContext2D;
  const view = { tiles: ['GrandCanyon', 'Uluru'].map((wonder) => ({ explored: true, visible: true, terrain: 'Mountains', wonder })), cities: [], width: 2, height: 1 };
  const paint = (solid: number[]) => { drawImage.mockClear(); drawWonderArt(ctx, view as unknown as Parameters<typeof drawWonderArt>[1], { x: 40, y: 0, zoom: 1 }, 1440, 900, 1, undefined, false, undefined, new Set(solid)); return drawImage.mock.calls.length; };
  expect([paint([]), paint([1]), paint([0, 1])]).toEqual([2, 1, 0]);
});

// The 3D map stands the same painting in the same place, so it has no label rule of its own.
it.each([0.7, 1, 1.25, 1.8, 2.4])('keeps the bonus on the wonder and inside its own hex at %sx', async zoom => {
  const { drawWonderBadges } = await import('./wonderArt');
  const pills: number[][] = [];
  const ctx = {
    save:vi.fn(), restore:vi.fn(), setTransform:vi.fn(), beginPath:vi.fn(), fill:vi.fn(),
    stroke:vi.fn(), drawImage:vi.fn(), measureText:() => ({width:34}),
    roundRect:(...args:number[]) => pills.push(args), fillText:vi.fn(),
  };
  const view = {tiles:[{explored:true,visible:true,terrain:'Mountains',wonder:'MountFuji'}],width:1,height:1};
  drawWonderBadges(ctx as unknown as CanvasRenderingContext2D, view as unknown as Parameters<typeof drawWonderBadges>[1],
    {x:0,y:0,zoom}, 1440,900,1,false,[])();
  const [left, top, width, height] = pills[0], r = 36 * zoom, dx = left + width/2 - 720, dy = top + height/2 - 450;
  expect(dx).toBeCloseTo(0);
  expect(dy).toBeCloseTo(-0.38 * r);
  // Zoomed out the pill is as wide as the hex, so only its middle can be inside.
  if (zoom >= 1.25) expect(height/2 - dy + width/2/Math.sqrt(3)).toBeLessThan(r);
});

it('on the 3D table stands only over the wonder or at its foot, and at its foot while a piece is there', () => {
  const L = { font: 12, icon: 12, width: 52, height: 18, dy: -14 }, unit = { x: 85, y: 60, w: 30, h: 50 };
  expect(wonderBadgeAt(100, 100, 45, L, false, [], [unit], { over: -52, under: 52, pinned: 52, manned: true })).toEqual({ x: 100, y: 152, overUnit: false });
  const foot = { x: 60, y: 145, w: 80, h: 20 }, top = { x: 60, y: 40, w: 80, h: 20 };
  const y = (hard: typeof foot[], soft: typeof foot[], manned: boolean) => wonderBadgeAt(100, 100, 45, L, false, hard, soft, { over: -52, under: 52, pinned: 52, manned })!.y;
  expect(y([foot], [], true)).toBe(48);
  // A piece in front of the foot does not send it up again.
  expect(y([], [foot], true)).toBe(152);
  expect(y([], [top], false)).toBe(152);
  // Banners at both ends, and it still never lies on the wonder.
  for (const manned of [true, false]) expect([48, 152]).toContain(y([foot, top], [], manned));
});

it('on the 3D table slides further, and gets a pin at its foot, only for a town in its way', () => {
  const L = { font: 12, icon: 12, width: 48, height: 18, dy: -14 }, slots = { over: -40, under: 30, pinned: 34, manned: false }, compass = { x: 110, y: 50, w: 40, h: 20 };
  const at = (hard: typeof compass[], towns: typeof compass[], manned = false) => wonderBadgeAt(100, 100, 36, L, false, hard, [], { ...slots, manned, towns });
  // The compass alone sends it to the foot, as ever.
  expect(at([compass], [])).toEqual({ x: 100, y: 130, overUnit: false });
  // A town in the same place: it stays over the top, half its width aside.
  expect(at([], [compass])).toEqual({ x: 77, y: 60, overUnit: false });
  // A town right across it: the foot, a little lower and with a pin. For a piece it stands there without one.
  const across = { ...compass, x: 60, w: 80 };
  expect(at([], [across])).toEqual({ x: 100, y: 134, overUnit: false, pin: true });
  // A second town that only the lowered label would touch: it steps aside from that one as well.
  expect(at([], [across, { x: 120, y: 146, w: 60, h: 30 }])).toEqual({ x: 87, y: 134, overUnit: false, pin: true });
  expect(at([], [across], true)).toEqual({ x: 100, y: 130, overUnit: false });
  expect(at([], [{ ...compass, x: 300 }])).toEqual({ x: 100, y: 60, overUnit: false });
});

it.each([false, true])('on the 3D table its badge keeps its place while the view moves, and changes at most once, at rest (a piece on it: %s)', async (manned) => {
  const { drawWonderBadges } = await import('./wonderArt'), { Board } = await import('./view');
  const tiles = Array.from({ length: 100 }, (_, i) => ({ explored: true, visible: true, terrain: 'Plains', wonder: i === 55 ? 'Uluru' : undefined }));
  const view = { tiles, width: 10, height: 10, units: manned ? [{ pos: { q: 3, r: 5 } }] : [] } as unknown as Parameters<typeof drawWonderBadges>[1];
  type Rect = { x: number; y: number; w: number; h: number };
  const spots: NonNullable<Parameters<typeof drawWonderBadges>[10]> = new Map();
  // The table turned a little further with each frame, and what lies over the badge.
  const frame = (step: number, covers: Rect[], moves: boolean) => {
    const pills: Rect[] = [], ctx = new Proxy({ measureText: () => ({ width: 30 }), roundRect: (x: number, y: number, w: number, h: number) => pills.push({ x, y, w, h }) }, { get: (o, k) => (o as Record<PropertyKey, unknown>)[k] ?? (() => {}), set: () => true });
    drawWonderBadges(ctx as unknown as CanvasRenderingContext2D, view, { x: 350 + step, y: 290, zoom: 1.25, table: { lean: 50, turn: 0, board: new Board(tableStandIn(10, 10, 0)) } } as never, 1200, 800, 1, false, covers, [], new Set(), spots, moves)();
    return pills[0]!;
  };
  const start = frame(0, [], true), over = { x: start.x - 5, y: start.y - 5, w: start.w + 10, h: start.h + 10 };
  for (const [step, covers] of [[1, []], [2, [over]], [3, [{ ...over, x: over.x + 40 }]], [4, []]] as [number, Rect[]][]) {
    const at = frame(step, covers, true);
    expect(at.y).toBeCloseTo(start.y, 0);
    expect(Math.abs(at.x - start.x)).toBeLessThan(10);
  }
  // The view stops with the cover still there: now it makes way, and it does not come back in the next movement.
  const aside = frame(4, [over], false);
  expect(Math.abs(aside.y - start.y)).toBeGreaterThan(20);
  expect(frame(5, [], true).y).toBeCloseTo(aside.y, 0);
  expect(frame(5, [], false).y).toBeCloseTo(start.y, 0);
});
