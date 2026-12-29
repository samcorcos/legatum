// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useGame } from '../store';
import type { PlayerView } from '../types';
import { prepareTurnView } from '../turnPrep';
import { Minimap } from './Minimap';

function makeVisibleCtx(canvas: HTMLCanvasElement) {
  return {
    canvas,
    setTransform: vi.fn(),
    clearRect: vi.fn(),
    fillRect: vi.fn(),
    drawImage: vi.fn(),
    beginPath: vi.fn(),
    moveTo: vi.fn(),
    lineTo: vi.fn(),
    closePath: vi.fn(),
    fill: vi.fn(),
    stroke: vi.fn(),
    arc: vi.fn(),
    rect: vi.fn(),
    save: vi.fn(),
    restore: vi.fn(),
    setLineDash: vi.fn(),
    isContextLost: () => false,
    fillStyle: '',
    strokeStyle: '',
    lineWidth: 1,
    lineCap: 'butt',
    lineJoin: 'miter',
    globalAlpha: 1,
  };
}

function minimalView(): PlayerView {
  const width = 4;
  const height = 4;
  const tiles = Array.from({ length: width * height }, () => ({
    explored: true,
    visible: true,
    terrain: 'Grassland' as const,
    owner: null,
    resource: null,
    improvement: null,
    road: false,
    riverEdges: 0,
    ruins: false,
    landmark: null,
    wonder: null,
    yields: { food: 2, prod: 0, gold: 0, sci: 0 },
  }));
  return {
    width,
    height,
    me: 0,
    turn: 1,
    tiles,
    cities: [],
    units: [],
    players: [{ id: 0, name: 'Test', alive: true, era: 'Ancient', score: 0 }],
    rivers: [],
    goals: [],
  } as unknown as PlayerView;
}

afterEach(() => {
  document.body.innerHTML = '';
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  useGame.setState({ views: null, seat: 0, pings: [] });
});

describe('Minimap canvas context-loss & allocation-failure recovery', () => {
  it('bounds retries and falls back to direct rendering when offscreen base getContext("2d") is persistently null', () => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {}, removeEventListener: () => {} }));
    useGame.setState({ views: [minimalView()], seat: 0, pings: [] });

    let offscreenAttempts = 0;
    let visibleCtx: ReturnType<typeof makeVisibleCtx> | null = null;
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (this: HTMLCanvasElement, kind: string) {
      if (kind !== '2d') return null;
      if (this.dataset?.testid === 'minimap-canvas') {
        visibleCtx ??= makeVisibleCtx(this);
        return visibleCtx as unknown as CanvasRenderingContext2D;
      }
      offscreenAttempts += 1;
      return null;
    });

    const host = document.body.appendChild(document.createElement('div'));
    const root = createRoot(host);
    act(() => root.render(<Minimap />));

    // Retries are strictly bounded (initial + MAX_BASE_RETRIES = 3 offscreen allocations, no infinite update loop).
    expect(offscreenAttempts).toBeGreaterThan(0);
    expect(offscreenAttempts).toBeLessThanOrEqual(8);
    // Fallback painted terrain directly onto the visible minimap context without drawImage(base).
    expect(visibleCtx).not.toBeNull();
    expect(visibleCtx!.fillRect).toHaveBeenCalled();
    expect(visibleCtx!.drawImage).not.toHaveBeenCalled();

    act(() => root.unmount());
  });

  it('bounds retries and falls back to direct rendering when offscreen base context is non-null but persistently lost', () => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {}, removeEventListener: () => {} }));
    useGame.setState({ views: [minimalView()], seat: 0, pings: [] });

    const offscreenBases = new Set<HTMLCanvasElement>();
    let visibleCtx: ReturnType<typeof makeVisibleCtx> | null = null;
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (this: HTMLCanvasElement, kind: string) {
      if (kind !== '2d') return null;
      if (this.dataset?.testid === 'minimap-canvas') {
        visibleCtx ??= makeVisibleCtx(this);
        return visibleCtx as unknown as CanvasRenderingContext2D;
      }
      offscreenBases.add(this);
      const lostCtx = makeVisibleCtx(this);
      lostCtx.isContextLost = () => true;
      return lostCtx as unknown as CanvasRenderingContext2D;
    });

    const host = document.body.appendChild(document.createElement('div'));
    const root = createRoot(host);
    act(() => root.render(<Minimap />));

    // Retries stay bounded (initial + MAX_BASE_RETRIES = 3 bases) even when getContext('2d') returns a non-null lost context.
    expect(offscreenBases.size).toBe(3);
    expect(visibleCtx).not.toBeNull();
    expect(visibleCtx!.fillRect).toHaveBeenCalled();
    expect(visibleCtx!.drawImage).not.toHaveBeenCalled();

    act(() => root.unmount());
  });

  it('rebuilds the cached base canvas when only the detached offscreen base fires contextrestored', () => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {}, removeEventListener: () => {} }));
    useGame.setState({ views: [minimalView()], seat: 0, pings: [] });

    const offscreenBases: HTMLCanvasElement[] = [];
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (this: HTMLCanvasElement, kind: string) {
      if (kind !== '2d') return null;
      if (this.dataset?.testid !== 'minimap-canvas' && !offscreenBases.includes(this)) {
        offscreenBases.push(this);
      }
      return makeVisibleCtx(this) as unknown as CanvasRenderingContext2D;
    });

    const host = document.body.appendChild(document.createElement('div'));
    const root = createRoot(host);
    act(() => root.render(<Minimap />));

    expect(offscreenBases.length).toBeGreaterThanOrEqual(1);
    const activeBase = offscreenBases[offscreenBases.length - 1];
    const countBefore = offscreenBases.length;

    // Only the detached offscreen base restores (the visible canvas never fires contextrestored).
    act(() => { activeBase.dispatchEvent(new Event('contextrestored')); });

    expect(offscreenBases.length).toBeGreaterThan(countBefore);
    // The replaced base canvas was disposed and its listener cleaned up (dispatching again does nothing).
    expect(activeBase.width).toBe(0);
    const countAfter = offscreenBases.length;
    act(() => { activeBase.dispatchEvent(new Event('contextrestored')); });
    expect(offscreenBases.length).toBe(countAfter);

    act(() => root.unmount());
  });

  it('takes the base drawn before the turn landed, and draws its own when the players changed', () => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {}, removeEventListener: () => {} }));
    const shown = minimalView();
    shown.tiles.slice(1).forEach((t) => { t.explored = false; t.visible = false; });
    useGame.setState({ views: [shown], seat: 0, pings: [] });
    const bases = new Set<HTMLCanvasElement>();
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (this: HTMLCanvasElement, kind: string) {
      if (kind !== '2d') return null;
      if (this.dataset?.testid !== 'minimap-canvas') bases.add(this);
      return makeVisibleCtx(this) as unknown as CanvasRenderingContext2D;
    });
    const host = document.body.appendChild(document.createElement('div'));
    const root = createRoot(host);
    act(() => root.render(<Minimap />));
    const first = bases.size;

    const next = minimalView();
    prepareTurnView(next, shown);
    expect(bases.size).toBe(first + 1);
    act(() => useGame.setState({ views: [next] }));
    expect(bases.size).toBe(first + 1);
    expect([...bases].at(-1)!.width).toBeGreaterThan(0);

    // A newly met empire changes the colours: nothing is drawn early, and the landing draws the base itself.
    const met = minimalView();
    met.players = [...met.players, { ...met.players[0], id: 1 }];
    prepareTurnView(met, next);
    expect(bases.size).toBe(first + 1);
    act(() => useGame.setState({ views: [met] }));
    expect(bases.size).toBe(first + 2);
    act(() => root.unmount());
  });

  it('does not cancel the Canvas 2D contextlost event so the browser can restore the context automatically', () => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {}, removeEventListener: () => {} }));
    useGame.setState({ views: [minimalView()], seat: 0, pings: [] });

    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (this: HTMLCanvasElement, kind: string) {
      if (kind !== '2d') return null;
      return makeVisibleCtx(this) as unknown as CanvasRenderingContext2D;
    });

    const host = document.body.appendChild(document.createElement('div'));
    const root = createRoot(host);
    act(() => root.render(<Minimap />));

    const canvas = host.querySelector<HTMLCanvasElement>('[data-testid="minimap-canvas"]')!;
    expect(canvas).not.toBeNull();
    const lostEvent = new Event('contextlost', { cancelable: true });
    act(() => { canvas.dispatchEvent(lostEvent); });
    expect(lostEvent.defaultPrevented).toBe(false);

    act(() => root.unmount());
  });
});

describe('MinimapCanvas pointer state machine', () => {
  it('fires a single smooth pick on click without double-gliding, and snaps on drag', async () => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {}, removeEventListener: () => {} }));
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (this: HTMLCanvasElement, kind: string) {
      return kind === '2d' ? makeVisibleCtx(this) as unknown as CanvasRenderingContext2D : null;
    });
    const { MinimapCanvas } = await import('./Minimap');
    const onPick = vi.fn();
    const host = document.body.appendChild(document.createElement('div'));
    const root = createRoot(host);
    act(() => root.render(<MinimapCanvas view={minimalView()} maxW={200} maxH={120} onPick={onPick} label="Minimap" />));

    const canvas = host.querySelector<HTMLCanvasElement>('[data-testid="minimap-canvas"]')!;
    vi.spyOn(canvas, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 0, 200, 120));

    // Single click: pointerdown + pointerup within 3px -> exactly ONE smooth pick (no double glide).
    act(() => { canvas.dispatchEvent(new PointerEvent('pointerdown', { pointerId: 1, button: 0, clientX: 50, clientY: 40, bubbles: true })); });
    expect(onPick).not.toHaveBeenCalled();
    expect(canvas.dataset.dragging).toBe('true');
    act(() => { canvas.dispatchEvent(new PointerEvent('pointerup', { pointerId: 1, button: 0, clientX: 51, clientY: 41, bubbles: true })); });
    expect(onPick).toHaveBeenCalledTimes(1);
    expect(onPick.mock.calls[0].slice(2)).toEqual([true, true]);
    expect(canvas.dataset.dragging).toBeUndefined();

    // Drag > 3px: snaps 1:1 on move and on release without smooth glide.
    onPick.mockClear();
    act(() => { canvas.dispatchEvent(new PointerEvent('pointerdown', { pointerId: 2, button: 0, clientX: 50, clientY: 40, bubbles: true })); });
    act(() => { canvas.dispatchEvent(new PointerEvent('pointermove', { pointerId: 2, clientX: 70, clientY: 40, bubbles: true })); });
    act(() => { canvas.dispatchEvent(new PointerEvent('pointerup', { pointerId: 2, button: 0, clientX: 80, clientY: 40, bubbles: true })); });
    expect(onPick).toHaveBeenCalledTimes(2);
    expect(onPick.mock.calls[0].slice(2)).toEqual([false, false]);
    expect(onPick.mock.calls[1].slice(2)).toEqual([true, false]);

    act(() => root.unmount());
  });

  it('cleans up drag state on lostpointercapture and window blur', async () => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {}, removeEventListener: () => {} }));
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (this: HTMLCanvasElement, kind: string) {
      return kind === '2d' ? makeVisibleCtx(this) as unknown as CanvasRenderingContext2D : null;
    });
    const { MinimapCanvas } = await import('./Minimap');
    const onPick = vi.fn();
    const host = document.body.appendChild(document.createElement('div'));
    const root = createRoot(host);
    act(() => root.render(<MinimapCanvas view={minimalView()} maxW={200} maxH={120} onPick={onPick} label="Minimap" />));

    const canvas = host.querySelector<HTMLCanvasElement>('[data-testid="minimap-canvas"]')!;
    vi.spyOn(canvas, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 0, 200, 120));

    // Lost pointer capture aborts active drag.
    act(() => { canvas.dispatchEvent(new PointerEvent('pointerdown', { pointerId: 3, button: 0, clientX: 50, clientY: 40, bubbles: true })); });
    expect(canvas.dataset.dragging).toBe('true');
    act(() => { canvas.dispatchEvent(new PointerEvent('lostpointercapture', { pointerId: 3, bubbles: true })); });
    expect(canvas.dataset.dragging).toBeUndefined();
    act(() => { canvas.dispatchEvent(new PointerEvent('pointermove', { pointerId: 3, clientX: 90, clientY: 40, bubbles: true })); });
    act(() => { canvas.dispatchEvent(new PointerEvent('pointerup', { pointerId: 3, button: 0, clientX: 90, clientY: 40, bubbles: true })); });
    expect(onPick).not.toHaveBeenCalled();

    // Window blur aborts active drag.
    act(() => { canvas.dispatchEvent(new PointerEvent('pointerdown', { pointerId: 4, button: 0, clientX: 50, clientY: 40, bubbles: true })); });
    expect(canvas.dataset.dragging).toBe('true');
    act(() => { window.dispatchEvent(new Event('blur')); });
    expect(canvas.dataset.dragging).toBeUndefined();
    act(() => { canvas.dispatchEvent(new PointerEvent('pointerup', { pointerId: 4, button: 0, clientX: 50, clientY: 40, bubbles: true })); });
    expect(onPick).not.toHaveBeenCalled();

    act(() => root.unmount());
  });
});
