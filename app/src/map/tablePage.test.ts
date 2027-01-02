// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { PlayerView } from '../types';
import * as empire from './empire';
import * as render from './render';
import type { RenderInput } from './render';
import { landInView, TablePage } from './tablePage';
import { tableStandIn } from './tableStandIn';
import { Board } from './view';

const W = 60, H = 40, middle = { x: 1900, y: 1080 };
const view = { me: 0, width: W, height: H, units: [{ id: 5, kind: 'Settler', pos: { q: 3, r: 3 } }], cities: [], tiles: [] } as unknown as PlayerView;
const board = new Board(tableStandIn(W, H));
const input = (more: Partial<RenderInput> = {}, cam = {}): RenderInput => ({
  view, cam: { ...middle, zoom: 1, table: { lean: 50, turn: 0, board }, ...cam }, width: 1440, height: 900, dpr: 2,
  selectedUnit: null, selectedCity: null, hover: null, path: null, unitPos: new Map(), pendingMarks: new Map(), ...more,
} as unknown as RenderInput);
const host = { install_page: vi.fn() };
let page: TablePage;

afterEach(() => { vi.unstubAllGlobals(); });

beforeEach(() => {
  vi.restoreAllMocks(); host.install_page.mockReset();
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue({} as never);
  vi.spyOn(render, 'drawTablePage').mockImplementation(() => {});
  page = new TablePage(document.createElement('canvas'));
  page.update(input(), host);
});

describe('the page of flat marks', () => {
  it('requests frequent reads only on the current map’s Intel device on Linux', () => {
    vi.stubGlobal('navigator', { userAgent: 'Mozilla/5.0 (X11; Linux x86_64)' });
    const map = document.createElement('canvas');
    const getContext = vi.mocked(HTMLCanvasElement.prototype.getContext);
    for (const vendor of ['intel', 'apple', '', 'amd', undefined]) {
      // A replacement map can have a different device, or no adapter information.
      getContext.mockClear().mockReturnValueOnce({ getConfiguration: () => ({ device: { adapterInfo: { vendor } } }) } as never);
      const next = new TablePage(map);
      next.update(input(), host);
      expect(getContext.mock.calls).toEqual([
        ['webgpu'], vendor === 'intel' ? ['2d', { willReadFrequently: true }] : ['2d'],
      ]);
      next.dispose();
    }
  });
  it.each(['Windows NT 10.0; Win64; x64', 'Macintosh; Intel Mac OS X 10_15_7'])('keeps the default canvas on Intel on %s', (platform) => {
    vi.stubGlobal('navigator', { userAgent: `Mozilla/5.0 (${platform})` });
    const map = document.createElement('canvas');
    vi.spyOn(map, 'getContext').mockReturnValue({ getConfiguration: () => ({ device: { adapterInfo: { vendor: 'intel' } } }) } as never);
    const getContext = vi.mocked(HTMLCanvasElement.prototype.getContext).mockClear();
    const next = new TablePage(map);
    next.update(input(), host);
    expect(getContext.mock.calls).toEqual([['2d']]);
    next.dispose();
  });
  it('gives its canvas back when 3D is left', () => {
    const canvas = host.install_page.mock.lastCall![0] as HTMLCanvasElement;
    expect(canvas.width * canvas.height).toBeGreaterThan(0);
    page.dispose();
    expect([canvas.width, canvas.height]).toEqual([0, 0]);
  });
  it('covers the land in view with some to spare, flat and north up', () => {
    const [canvas, left, top, width, height] = host.install_page.mock.lastCall!, need = landInView(input());
    expect(left).toBeLessThan(need.left); expect(top).toBeLessThan(need.top);
    expect(left + width).toBeGreaterThan(need.right); expect(top + height).toBeGreaterThan(need.bottom);
    const [, drawn] = vi.mocked(render.drawTablePage).mock.lastCall!;
    expect(drawn.cam.table).toBeUndefined();
    expect(drawn.cam.x).toBeCloseTo(left + width / 2); expect(drawn.cam.y).toBeCloseTo(top + height / 2);
    expect(canvas.width / canvas.height).toBeCloseTo(width / height, 2);
    expect(canvas.width * canvas.height).toBeLessThanOrEqual(4096 * 4096 * 1.001);
  });
  it('is sent again only for a changed mark or a view it does not cover', () => {
    const sent = (i: RenderInput) => page.update(i, host);
    expect(sent(input())).toBe(false);
    // The pointer, the clock, a short pan, a small zoom, a lean towards the land already painted.
    expect(sent(input({ hover: { q: 4, r: 4 }, time: 900 } as never, { x: middle.x + 60, zoom: 1.1 }))).toBe(false);
    expect(sent(input({}, { table: { lean: 60, turn: 0, board } }))).toBe(false);
    expect(sent(input({ selectedUnit: 5 }))).toBe(true);
    expect(sent(input({ selectedUnit: 5 }))).toBe(false);
    // A Settler's proposed city follows the route.
    expect(sent(input({ selectedUnit: 5, path: [{ hex: { q: 6, r: 6 } }] } as never))).toBe(true);
    expect(sent(input({ selectedUnit: 5, path: [{ hex: { q: 6, r: 6 } }] } as never, { x: middle.x + 900 }))).toBe(true);
    expect(sent(input({ selectedUnit: 5, path: [{ hex: { q: 6, r: 6 } }] } as never, { x: middle.x + 900, zoom: 1.6 }))).toBe(true);
    expect(sent(input({ view: { ...view } }, { zoom: 1.6 }))).toBe(true);
    // A natural wonder gets ground of its own, and its painting leaves the page.
    page.update(input(), host);
    expect(sent(input({ modeledWonders: new Set([7]) }))).toBe(true);
    expect(sent(input({ modeledWonders: new Set([7]) }))).toBe(false);
  });
  it('paints zoom-only repaints in parts only on Linux Intel, without keeping slots, and repaints changed marks at once', () => {
    vi.useFakeTimers();
    try {
      vi.spyOn(empire, 'empireZoomOn').mockReturnValue(false);
      const linuxIntel = () => {
        vi.stubGlobal('navigator', { userAgent: 'Mozilla/5.0 (X11; Linux x86_64)' });
        const map = document.createElement('canvas');
        vi.spyOn(map, 'getContext').mockReturnValue({ getConfiguration: () => ({ device: { adapterInfo: { vendor: 'intel' } } }) } as never);
        return map;
      };
      let fakeNow = 0;
      vi.spyOn(performance, 'now').mockImplementation(() => fakeNow);
      const parts = {
        install_page: vi.fn(),
        begin_page: vi.fn(),
        page_part: vi.fn(() => { fakeNow += 1; }),
        finish_page: vi.fn(),
        take_page: vi.fn(),
        keep_page: vi.fn(),
        show_page: vi.fn(),
      };
      const redraw = vi.fn();
      const paged = new TablePage(linuxIntel(), redraw);
      expect(paged.update(input({ dpr: 1 }, { zoom: 1.25 }), parts)).toBe(true);
      expect(parts.install_page).toHaveBeenCalledTimes(1);
      expect(parts.keep_page).not.toHaveBeenCalled();
      // Within LOOSE (1.6x) stretch, Linux Intel builds the sharper page in parts and hands it over via take_page (unkept).
      fakeNow += 33;
      expect(paged.update(input({ dpr: 1 }, { zoom: 1.7 }), parts)).toBe(false);
      expect(parts.install_page).toHaveBeenCalledTimes(1);
      expect(parts.begin_page).toHaveBeenCalledTimes(1);
      expect(parts.take_page).not.toHaveBeenCalled();
      vi.advanceTimersByTime(1000);
      expect(parts.take_page).toHaveBeenCalledTimes(1);
      expect(parts.keep_page).not.toHaveBeenCalled();
      expect(parts.finish_page).not.toHaveBeenCalled();
      expect(redraw).toHaveBeenCalled();
      // A changed mark still repaints synchronously at once and cancels any in-flight zoom job.
      fakeNow += 33;
      expect(paged.update(input({ dpr: 1 }, { zoom: 2.6 }), parts)).toBe(false);
      expect(parts.begin_page).toHaveBeenCalledTimes(2);
      expect(parts.take_page).toHaveBeenCalledTimes(1);
      expect(paged.update(input({ dpr: 1, selectedUnit: 5 }, { zoom: 2.6 }), parts)).toBe(true);
      expect(parts.install_page).toHaveBeenCalledTimes(2);
      expect(parts.keep_page).not.toHaveBeenCalled();
      vi.advanceTimersByTime(1000);
      expect(parts.take_page).toHaveBeenCalledTimes(1);
      paged.dispose();

      // On macOS (direct GPU copy, frequentReads = false), zoom repaints stay synchronous and never touch tiled methods.
      vi.stubGlobal('navigator', { userAgent: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)' });
      const macParts = { install_page: vi.fn(), begin_page: vi.fn(), page_part: vi.fn(), finish_page: vi.fn(), take_page: vi.fn(), keep_page: vi.fn(), show_page: vi.fn() };
      const macMap = document.createElement('canvas');
      vi.spyOn(macMap, 'getContext').mockReturnValue({ getConfiguration: () => ({ device: { adapterInfo: { vendor: 'apple' } } }) } as never);
      const macPage = new TablePage(macMap, redraw);
      expect(macPage.update(input({ dpr: 2 }, { zoom: 1.25 }), macParts)).toBe(true);
      expect(macPage.update(input({ dpr: 2 }, { zoom: 1.7 }), macParts)).toBe(true);
      expect(macParts.install_page).toHaveBeenCalledTimes(2);
      expect(macParts.begin_page).not.toHaveBeenCalled();
      expect(macParts.take_page).not.toHaveBeenCalled();
      macPage.dispose();
    } finally {
      vi.useRealTimers();
    }
  });
  it.each([1, 2])('keeps marks stretch within 1.6x during continuous zoom and sharpens quickly after stopping at %dx density', (dpr) => {
    vi.useFakeTimers();
    try {
      vi.spyOn(empire, 'empireZoomOn').mockReturnValue(false);
      vi.stubGlobal('navigator', { userAgent: 'Mozilla/5.0 (X11; Linux x86_64)' });
      const map = document.createElement('canvas');
      vi.spyOn(map, 'getContext').mockReturnValue({ getConfiguration: () => ({ device: { adapterInfo: { vendor: 'intel' } } }) } as never);
      // Simulate realistic 1 ms per 448x448 tile cost so the 4 ms per-frame time budget governs pacing.
      let fakeNow = 0;
      vi.spyOn(performance, 'now').mockImplementation(() => fakeNow);
      let lastDrawnZoom = 1.25;
      vi.mocked(render.drawTablePage).mockImplementation((_ctx, drawn) => { lastDrawnZoom = drawn.cam.zoom; });
      let shownZoom = 1.25;
      let jobZoom = 1.25;
      const parts = {
        install_page: vi.fn(() => { shownZoom = lastDrawnZoom; }),
        begin_page: vi.fn(),
        page_part: vi.fn(() => { fakeNow += 1; jobZoom = lastDrawnZoom; }),
        finish_page: vi.fn(),
        take_page: vi.fn(() => { shownZoom = jobZoom; }),
        keep_page: vi.fn(),
        show_page: vi.fn(),
      };
      const paged = new TablePage(map, () => {});
      paged.update(input({ dpr }, { zoom: 1.25 }), parts);
      expect(shownZoom).toBeCloseTo(1.25, 2);

      // Simulate a continuous 2-second zoom from 1.25x to 4.8x at ~33 ms/frame.
      let maxStretch = 1;
      for (let t = 33; t <= 2000; t += 33) {
        fakeNow = t;
        const zoom = 1.25 * Math.pow(4.8 / 1.25, Math.min(1, t / 2000));
        paged.update(input({ dpr }, { zoom }), parts);
        const stretch = Math.max(zoom / shownZoom, shownZoom / zoom);
        maxStretch = Math.max(maxStretch, stretch);
        vi.advanceTimersByTime(33);
      }
      expect(maxStretch).toBeLessThanOrEqual(1.6 + 1e-6);
      expect(parts.keep_page).not.toHaveBeenCalled();

      // After stopping at 4.8x, marks must become sharp (within 1.25x) quickly without finishing an outdated zoom first.
      let waitMs = 0;
      while (Math.max(4.8 / shownZoom, shownZoom / 4.8) > 1.25 && waitMs < 2000) {
        fakeNow += 16;
        waitMs += 16;
        vi.advanceTimersByTime(16);
      }
      expect(Math.max(4.8 / shownZoom, shownZoom / 4.8)).toBeLessThanOrEqual(1.25);
      expect(waitMs).toBeLessThanOrEqual(450);
      if (dpr === 1) expect(parts.install_page).toHaveBeenCalledTimes(1);
      paged.dispose();
    } finally {
      vi.useRealTimers();
    }
  });
});

describe('pages painted ahead for the way to the Empire map', () => {
  const parts = { ...host, begin_page: vi.fn(), page_part: vi.fn(), finish_page: vi.fn(), keep_page: vi.fn(), show_page: vi.fn() };
  const NEAR = 0, WHOLE = 1;
  beforeEach(() => { vi.useFakeTimers(); vi.spyOn(empire, 'empireZoomOn').mockReturnValue(true); for (const f of Object.values(parts)) f.mockReset(); });
  afterEach(() => { page.dispose(); vi.useRealTimers(); });
  const rest = () => { const redraw = vi.fn(); page = new TablePage(document.createElement('canvas'), redraw); page.update(input(), parts); vi.advanceTimersByTime(500); page.update(input(), parts); vi.advanceTimersByTime(5000); return redraw; };
  const at = (zoom: number, share = 0) => input({}, { zoom, table: { lean: 50, turn: 0, board, ...share && { empire: share } } });

  it('paints the page of the whole map in parts while nothing moves, and none during the change', () => {
    rest();
    expect(parts.install_page).toHaveBeenCalledTimes(1);
    expect(parts.finish_page.mock.lastCall![0]).toBe(WHOLE);
    const [w, h] = parts.begin_page.mock.lastCall!, covered = parts.page_part.mock.calls.length;
    expect(covered).toBe(Math.ceil(w / 448) * Math.ceil(h / 448));
    for (const [zoom, share] of [[0.9, 0], [0.72, 0], [0.6, 0.3], [0.5, 0.8], [0.6, 0.3], [0.72, 0], [1, 0]]) page.update(at(zoom!, share), parts);
    expect(parts.install_page).toHaveBeenCalledTimes(1);
    expect(parts.show_page.mock.calls.map((c) => c[0])).toContain(WHOLE);
    expect(parts.show_page.mock.lastCall![0]).toBe(NEAR);
  });
  it('shows a changed mark at once, and lets go of a page begun before it', () => {
    page = new TablePage(document.createElement('canvas')); page.update(input(), parts); vi.advanceTimersByTime(500); page.update(input(), parts);
    expect(parts.begin_page).toHaveBeenCalledTimes(1);
    expect(page.update(input({ selectedUnit: 5 }), parts)).toBe(true);
    vi.advanceTimersByTime(300);
    expect(parts.finish_page).not.toHaveBeenCalled();
  });
  it('starts afresh when the view opens in the middle of a game', () => {
    vi.mocked(empire.empireZoomOn).mockReturnValue(false);
    page = new TablePage(document.createElement('canvas')); page.update(input(), parts);
    vi.mocked(empire.empireZoomOn).mockReturnValue(true);
    expect(page.update(input(), parts)).toBe(true);
    expect(parts.keep_page.mock.lastCall![0]).toBe(NEAR);
    vi.mocked(empire.empireZoomOn).mockReturnValue(false);
    expect(page.update(input(), parts)).toBe(true);
  });
  it('keeps the page for the change in the background: the one for the view stays up and no frame is asked for', () => {
    const redraw = rest();
    expect(parts.finish_page.mock.lastCall).toEqual([WHOLE, ...parts.finish_page.mock.lastCall!.slice(1, 5), false]);
    redraw.mockClear(); parts.show_page.mockClear();
    vi.advanceTimersByTime(5000);
    expect(redraw).not.toHaveBeenCalled();
    page.update(input(), parts);
    expect(parts.show_page).not.toHaveBeenCalled();
  });
  it('hands on an error from a part painted between frames, once', () => {
    const failed = vi.fn(), why = new Error('No page');
    parts.page_part.mockImplementation(() => { throw why; });
    page = new TablePage(document.createElement('canvas'), () => {}, failed); page.update(input(), parts); vi.advanceTimersByTime(500); page.update(input(), parts);
    expect(() => vi.advanceTimersByTime(5000)).not.toThrow();
    expect(failed.mock.calls).toEqual([[why]]);
  });
  it('paints every page anew once the board has let go of them', () => {
    rest();
    parts.install_page.mockClear(); parts.show_page.mockClear();
    page.forget();
    vi.advanceTimersByTime(5000);
    page.update(input(), parts);
    expect(parts.install_page).toHaveBeenCalledTimes(1);
    expect(parts.show_page).not.toHaveBeenCalled();
  });
});
