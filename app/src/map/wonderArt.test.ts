import { afterEach, expect, it, vi } from 'vitest';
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

it('tries the places it is given first, and leaves them for a banner', () => {
  const L = { font: 12, icon: 12, width: 52, height: 18, dy: -14 }, unit = { x: 85, y: 60, w: 30, h: 50 };
  expect(wonderBadgeAt(100, 100, 45, L, false, [], [unit], [52, -52])).toEqual({ x: 100, y: 152, overUnit: false });
  expect(wonderBadgeAt(100, 100, 45, L, false, [{ x: 60, y: 145, w: 80, h: 20 }], [], [52, -52])!.y).toBe(48);
});
