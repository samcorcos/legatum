// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from 'vitest';
import { cityBannerRise } from './cityArt';
import { HEX_SIZE } from './grid';
import { bannerOffScreen } from './render';
import { drawToken } from './sprites';

const tinted = vi.hoisted(() => vi.fn((_name: string, _color: string, _px: number) => null));
vi.mock('../icons', async (load) => ({ ...(await load<typeof import('../icons')>()), tintedIcon: tinted }));

afterEach(() => vi.restoreAllMocks());

it('keeps a city banner while any of it is on screen, at every zoom', () => {
  const w = 390, h = 844;
  for (const zoom of [0.62, 1, 2.4]) for (const scale of [0.5, 1]) {
    const hexPx = HEX_SIZE * zoom;
    // The banner's lower edge is just inside the screen's.
    const y = h + cityBannerRise(scale) * zoom - 1;
    expect(bannerOffScreen({ x: 200, y }, w, h, hexPx, scale), `${zoom} ${scale}`).toBe(false);
    expect(bannerOffScreen({ x: 200, y: y + 200 }, w, h, hexPx, scale), `${zoom} ${scale}`).toBe(true);
  }
  // Where a fixed 120 px dropped it.
  expect(cityBannerRise(1) * 2.4).toBeGreaterThan(120);
});

it("paints a unit's faction mark at the screen's density", () => {
  const ctx = new Proxy({}, { get: (_t, k) => (k === 'measureText' ? () => ({ width: 6 }) : k === 'createRadialGradient' || k === 'createLinearGradient' ? () => ({ addColorStop() {} }) : () => undefined), set: () => true }) as CanvasRenderingContext2D;
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(ctx as never);
  for (const dpr of [1, 2, 3]) {
    tinted.mockClear();
    drawToken(ctx, 'atlas', 'Spearman', '#a33', true, 50, 50, 18, dpr, 0, 1, 'Rome');
    const mark = tinted.mock.calls.find(([name]) => name === 'faction-rome');
    expect(mark?.[2]).toBe(12 * dpr);
  }
});
