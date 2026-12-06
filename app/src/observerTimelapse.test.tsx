// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render } from '@testing-library/react';
import { fitWorldCamera, FIT_MIN_ZOOM, MAX_ZOOM, MIN_ZOOM, zoomCamera } from './map/gestures';
import { createObserverState, INACTIVE_OBSERVER, isTimelapseSpeed, OBSERVER_SPEEDS } from './observer';
import { timelapseFilename, startTimelapseRecording } from './timelapseRecorder';
import { ObserverBar } from './ui/ObserverBar';
import { handleGameKey } from './screens/gameKeyHandler';
import { useGame, INACTIVE_SPECTATOR } from './store';
import type { PlayerView } from './types';

function mockView(turn = 12): PlayerView {
  return {
    turn,
    me: 0,
    width: 12,
    height: 10,
    tiles: [],
    units: [],
    cities: [],
    players: [
      { id: 0, name: 'Rome', faction: 'Rome', team: 0, alive: true, vp: 18, gold: 40, science: 10, era: 1, tech: null, techs: [], city_count: 3, unit_count: 5 },
      { id: 1, name: 'Sparta', faction: 'Sparta', team: 1, alive: true, vp: 24, gold: 50, science: 12, era: 1, tech: null, techs: [], city_count: 4, unit_count: 6 },
      { id: 2, name: 'Egypt', faction: 'Egypt', team: 2, alive: false, vp: 6, gold: 0, science: 0, era: 0, tech: null, techs: [], city_count: 0, unit_count: 0 },
    ],
    diplomacy: { relations: [], proposals: [], calls: [] },
    victory_target: 40,
    finished: false,
    winner: null,
  } as unknown as PlayerView;
}

function keyEvent(key: string): KeyboardEvent {
  const ev = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true });
  Object.defineProperty(ev, 'target', { value: document.body });
  return ev;
}

if (typeof window !== 'undefined' && typeof window.matchMedia !== 'function') {
  window.matchMedia = () => ({
    matches: false,
    media: '',
    onchange: null,
    addListener: () => {},
    removeListener: () => {},
    addEventListener: () => {},
    removeEventListener: () => {},
    dispatchEvent: () => false,
  }) as MediaQueryList;
}

afterEach(() => {
  cleanup();
  useGame.setState({
    observer: INACTIVE_OBSERVER,
    spectator: INACTIVE_SPECTATOR,
    views: null,
    seat: 0,
    report: null,
    reportOpen: false,
    error: null,
  });
  vi.restoreAllMocks();
});

describe('fitWorldCamera & dynamic minZoom', () => {
  it('centers the world and computes a zoom that fits wide maps inside the viewport', () => {
    const cam = fitWorldCamera({ minX: -1000, maxX: 1000, minY: -500, maxY: 500 }, { w: 1000, h: 600 }, 24);
    expect(cam.x).toBe(0);
    expect(cam.y).toBe(0);
    expect(cam.zoom).toBeCloseTo((1000 - 48) / 2000, 4);
    expect(cam.zoom).toBeGreaterThanOrEqual(FIT_MIN_ZOOM);
    expect(cam.zoom).toBeLessThanOrEqual(MAX_ZOOM);
  });

  it('respects a custom lower minZoom when zooming out on large maps', () => {
    const start = { x: 0, y: 0, zoom: 0.3 };
    const defaultClamped = zoomCamera(start, { w: 1000, h: 600 }, { x: 500, y: 300 }, { x: 500, y: 300 }, 0.5);
    expect(defaultClamped.zoom).toBe(MIN_ZOOM);
    const dynamicClamped = zoomCamera(start, { w: 1000, h: 600 }, { x: 500, y: 300 }, { x: 500, y: 300 }, 0.5, 0.16);
    expect(dynamicClamped.zoom).toBeCloseTo(0.16, 5);
  });
});

describe('Observer timelapse state & hotkeys', () => {
  it('includes 8x speed and flags timelapse speed only at 8x', () => {
    expect(OBSERVER_SPEEDS).toContain(8);
    const obs = createObserverState(1, '{}', 'h');
    expect(isTimelapseSpeed(obs)).toBe(false);
    expect(isTimelapseSpeed({ ...obs, speed: 4 })).toBe(false);
    expect(isTimelapseSpeed({ ...obs, speed: 8 })).toBe(true);
  });

  it('handles F (fit world), H (clean HUD), and Escape (restore HUD) in observer mode', () => {
    useGame.setState({
      views: [mockView(7)],
      seat: 0,
      observer: createObserverState(7, '{}', 'h'),
    });

    handleGameKey(keyEvent('f'));
    expect(useGame.getState().observer.fitWorldSeq).toBe(1);

    handleGameKey(keyEvent('h'));
    expect(useGame.getState().observer.cleanHud).toBe(true);

    handleGameKey(keyEvent('Escape'));
    expect(useGame.getState().observer.cleanHud).toBe(false);
  });
});

describe('ObserverBar timelapse controls & Clean HUD pill', () => {
  it('renders Fit, Clean, and 8x controls and shows sorted living standings in Clean HUD', () => {
    useGame.setState({
      views: [mockView(15)],
      seat: 0,
      observer: createObserverState(15, '{}', 'h'),
    });

    const { getByTestId, queryByTestId } = render(<ObserverBar />);
    expect(queryByTestId('obs-clean-pill')).toBeNull();

    fireEvent.click(getByTestId('obs-fit-world'));
    expect(useGame.getState().observer.fitWorldSeq).toBe(1);

    fireEvent.click(getByTestId('obs-clean-hud'));
    expect(useGame.getState().observer.cleanHud).toBe(true);

    const pill = getByTestId('obs-clean-pill');
    expect(pill.textContent).toContain('Turn 15');
    // Sparta (24 VP) leads Rome (18 VP); eliminated Egypt is excluded.
    const names = Array.from(pill.querySelectorAll('.obs-clean-name')).map((n) => n.textContent);
    expect(names).toEqual(['Sparta', 'Rome']);
  });
});

describe('timelapseRecorder', () => {
  it('formats filenames cleanly across turn ranges', () => {
    expect(timelapseFilename(1, 42)).toBe('legatum-timelapse-t1-t42.webm');
    expect(timelapseFilename(10, 5)).toBe('legatum-timelapse-t10-t10.webm');
  });

  it('captures canvas stream and downloads a webm blob on stop', () => {
    const stopTrack = vi.fn();
    const fakeStream = { getTracks: () => [{ stop: stopTrack }] } as unknown as MediaStream;
    const canvas = document.createElement('canvas');

    const origCapture = (HTMLCanvasElement.prototype as unknown as { captureStream?: (fps?: number) => MediaStream }).captureStream;
    const origMR = globalThis.MediaRecorder;
    const origCreateUrl = URL.createObjectURL;
    const origRevokeUrl = URL.revokeObjectURL;
    (HTMLCanvasElement.prototype as unknown as { captureStream: (fps?: number) => MediaStream }).captureStream = vi.fn(() => fakeStream);
    URL.createObjectURL = vi.fn(() => 'blob:mock-timelapse');
    URL.revokeObjectURL = vi.fn();

    class FakeMediaRecorder {
      static isTypeSupported = () => true;
      state: 'inactive' | 'recording' = 'inactive';
      ondataavailable: ((e: BlobEvent) => void) | null = null;
      onstop: (() => void) | null = null;
      onerror: (() => void) | null = null;
      start() { this.state = 'recording'; }
      stop() {
        this.state = 'inactive';
        this.ondataavailable?.({ data: new Blob(['webm-bytes'], { type: 'video/webm' }) } as BlobEvent);
        this.onstop?.();
      }
    }
    globalThis.MediaRecorder = FakeMediaRecorder as unknown as typeof MediaRecorder;
    const origClick = HTMLAnchorElement.prototype.click;
    HTMLAnchorElement.prototype.click = vi.fn();

    try {
      const onStop = vi.fn();
      const handle = startTimelapseRecording(canvas, 3, { onStop });
      expect(handle.isRecording()).toBe(true);
      handle.stop(25);
      expect(handle.isRecording()).toBe(false);
      expect(stopTrack).toHaveBeenCalledTimes(1);
      expect(onStop).toHaveBeenCalledWith('legatum-timelapse-t3-t25.webm', 10);
      expect(HTMLAnchorElement.prototype.click).toHaveBeenCalledTimes(1);
    } finally {
      (HTMLCanvasElement.prototype as unknown as { captureStream?: (fps?: number) => MediaStream }).captureStream = origCapture;
      globalThis.MediaRecorder = origMR;
      URL.createObjectURL = origCreateUrl;
      URL.revokeObjectURL = origRevokeUrl;
      HTMLAnchorElement.prototype.click = origClick;
    }
  });
});
