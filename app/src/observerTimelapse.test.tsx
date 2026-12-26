// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render } from '@testing-library/react';
import { fitWorldCamera, FIT_MIN_ZOOM, MAX_ZOOM, MIN_ZOOM, zoomCamera } from './map/gestures';
import { CUE_FADE_MS, CUE_HOLD_MS, cuesAt } from './map/cues';
import { createObserverState, INACTIVE_OBSERVER, isTimelapseSpeed, OBSERVER_SPEEDS, observerAnimElapsedMs, observerAnimRate, observerStepDelayMs, rebaseCueStart } from './observer';
import { timelapseFilename, startTimelapseRecording } from './timelapseRecorder';
import { ObserverBar } from './ui/ObserverBar';
import { handleGameKey } from './screens/gameKeyHandler';
import { returnFocusAfterPointer } from './gameplayKeys';
import { newLobby, setSlot } from './lobby';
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

  it('uses rate-scaled remaining renderer timeline and keeps base cadence when completed or motion is disabled', () => {
    expect(observerAnimRate(0.5)).toBe(0.65);
    expect(observerAnimRate(1)).toBe(1);
    expect(observerAnimRate(2)).toBe(2);
    expect(observerAnimRate(4)).toBe(4);
    expect(observerAnimRate(8)).toBe(1);

    const t0 = 10_000;
    // Quiet turn stays at the base interval (900ms at 1x).
    expect(observerStepDelayMs(1, null, t0, false)).toBe(900);
    expect(observerStepDelayMs(1, { start: t0, duration: 400, rate: 1, plan: null }, t0, false)).toBe(900);

    // Fresh two-phase combat turn trims dead smoke tail (2300 - 400 = 1900ms active) and scales by rate.
    const twoPhase1x = { start: t0, duration: 500, rate: 1, plan: { total: 2300 } };
    const twoPhase2x = { start: t0, duration: 500, rate: 2, plan: { total: 2300 } };
    const twoPhase4x = { start: t0, duration: 500, rate: 4, plan: { total: 2300 } };
    expect(observerStepDelayMs(1, twoPhase1x, t0, false)).toBe(1900 + 80);
    expect(observerStepDelayMs(2, twoPhase2x, t0, false)).toBe(950 + 30);
    expect(observerStepDelayMs(4, twoPhase4x, t0, false)).toBe(475 + 30);
    // Mid-animation at 2x (500ms wall = 1000ms anim elapsed -> 900ms anim left = 450ms wall left).
    expect(observerStepDelayMs(2, twoPhase2x, t0 + 500, false)).toBe(450 + 30);
    // Completed 10-second-old animation immediately uses base cadence (400ms at 2x, 900ms at 1x).
    expect(observerStepDelayMs(2, twoPhase2x, t0 + 10_000, false)).toBe(400);
    expect(observerStepDelayMs(1, twoPhase1x, t0 + 10_000, false)).toBe(900);
    // Motion disabled (Map animations Off or prefers-reduced-motion) always retains base cadence.
    expect(observerStepDelayMs(2, twoPhase2x, t0, true)).toBe(400);
    expect(observerStepDelayMs(1, twoPhase1x, t0, true)).toBe(900);
    // 8x timelapse skips animations and keeps 16ms cadence.
    expect(observerStepDelayMs(8, twoPhase1x, t0, false)).toBe(16);
  });

  it('resumes playback at normal 2x cadence (400ms) when the stored animation already finished', () => {
    vi.useFakeTimers();
    const stepSpy = vi.fn();
    const origStep = useGame.getState().observerStepForward;
    try {
      const staleStart = performance.now() - 10_000;
      useGame.setState({
        screen: 'game',
        views: [mockView(5)],
        seat: 0,
        observer: { ...createObserverState(5, '{}', 'h'), speed: 2, playing: false },
        anim: { start: staleStart, duration: 1200, paths: new Map(), plan: { total: 2300 } as never, moments: null },
        observerStepForward: stepSpy,
      });

      useGame.getState().observerPlay();
      vi.advanceTimersByTime(399);
      expect(stepSpy).not.toHaveBeenCalled();
      vi.advanceTimersByTime(1);
      expect(stepSpy).toHaveBeenCalledTimes(1);
    } finally {
      useGame.getState().observerPause();
      useGame.setState({ observerStepForward: origStep, anim: null });
      vi.useRealTimers();
    }
  });

  it('waits for a playback held on its sprite sheets and budgets the next step from the released clock', () => {
    vi.useFakeTimers();
    const stepSpy = vi.fn();
    const origStep = useGame.getState().observerStepForward;
    try {
      const plan = { total: 2300 } as never;
      const t0 = performance.now();
      useGame.setState({
        screen: 'game',
        views: [mockView(5)],
        seat: 0,
        observer: { ...createObserverState(5, '{}', 'h'), speed: 4, playing: false },
        anim: { start: t0, duration: 0, rate: observerAnimRate(4), paths: new Map(), plan, moments: null, hold: true },
        observerStepForward: stepSpy,
      });
      useGame.getState().observerPlay();
      // A cold sheet decode outlasts the original timer: the turn does not advance while held.
      vi.advanceTimersByTime(1500);
      expect(stepSpy).not.toHaveBeenCalled();
      // Speed changes while held keep the hold.
      useGame.getState().observerSetSpeed(2);
      expect(useGame.getState().anim?.hold).toBe(true);
      vi.advanceTimersByTime(3000);
      expect(stepSpy).not.toHaveBeenCalled();
      // Released: the whole battle still plays at 2x before the next step.
      useGame.getState().releaseHeldAnim(plan, performance.now());
      expect(useGame.getState().anim?.hold).toBeUndefined();
      vi.advanceTimersByTime(950);
      expect(stepSpy).not.toHaveBeenCalled();
      vi.advanceTimersByTime(40);
      expect(stepSpy).toHaveBeenCalledTimes(1);
      // A stale release (another plan) changes nothing.
      useGame.getState().releaseHeldAnim({ total: 1 } as never, performance.now());
    } finally {
      useGame.getState().observerPause();
      useGame.setState({ observerStepForward: origStep, anim: null });
      vi.useRealTimers();
    }
  });

  it('preserves animation progress without jumping or rewinding when switching speed mid-combat', () => {
    let now = 10_000;
    vi.spyOn(performance, 'now').mockImplementation(() => now);
    try {
      useGame.setState({
        screen: 'game',
        views: [mockView(6)],
        seat: 0,
        observer: { ...createObserverState(6, '{}', 'h'), speed: 1, playing: false },
        anim: { start: 10_000, duration: 500, rate: 1, paths: new Map(), plan: { total: 2300 } as never, moments: null },
      });

      // 500ms into 1x playback, speed up to 4x: elapsed must stay at 500ms (no jump to 2000ms).
      now = 10_500;
      useGame.getState().observerSetSpeed(4);
      const fastAnim = useGame.getState().anim!;
      expect(fastAnim.start).toBe(10_500);
      expect(fastAnim.offset).toBe(500);
      expect(fastAnim.rate).toBe(4);
      expect(observerAnimElapsedMs(fastAnim, 10_500)).toBe(500);
      // Remaining active timeline: 1900 - 500 = 1400ms anim -> 350ms wall + 30ms pad = 380ms.
      expect(observerStepDelayMs(4, fastAnim, 10_500, false)).toBe(380);

      // 100ms later at 4x (900ms anim elapsed), slow back down to 1x: elapsed must stay at 900ms (no rewind).
      now = 10_600;
      useGame.getState().observerSetSpeed(1);
      const slowAnim = useGame.getState().anim!;
      expect(slowAnim.start).toBe(10_600);
      expect(slowAnim.offset).toBe(900);
      expect(slowAnim.rate).toBe(1);
      expect(observerAnimElapsedMs(slowAnim, 10_600)).toBe(900);
      // Remaining active timeline: 1900 - 900 = 1000ms anim -> 1000ms wall + 80ms pad = 1080ms.
      expect(observerStepDelayMs(1, slowAnim, 10_600, false)).toBe(1080);

      // Switching to 8x timelapse clears active animations immediately.
      useGame.getState().observerSetSpeed(8);
      expect(useGame.getState().anim).toBeNull();
    } finally {
      useGame.setState({ anim: null });
    }
  });

  it('stops observer planAheadAsync immediately with no retries or stale completions after leaving for title', async () => {
    vi.useFakeTimers();
    const deferred: { resolve: ((left: number) => void) | null } = { resolve: null };
    const planAheadAsync = vi.fn(() => new Promise<number>((resolve) => { deferred.resolve = resolve; }));
    const mockClient = {
      kind: 'wasm',
      usesWorker: true,
      planAhead: vi.fn(() => 0),
      planAheadAsync,
    };
    try {
      useGame.setState({
        client: mockClient as never,
        screen: 'game',
        views: [mockView(8)],
        seat: 0,
        observer: { ...createObserverState(8, '{}', 'h'), speed: 2, playing: false },
      });

      useGame.getState().observerPlay();
      await vi.advanceTimersByTimeAsync(0);
      expect(planAheadAsync).toHaveBeenCalledTimes(1);

      // Leave Observer for Title while the worker planAheadAsync call is still in flight.
      useGame.getState().goto('title');
      expect(useGame.getState().screen).toBe('title');
      expect(useGame.getState().observer.playing).toBe(false);

      // Resolve the stale in-flight worker call with remaining empires and advance well past retry intervals.
      deferred.resolve?.(2);
      await vi.advanceTimersByTimeAsync(5_000);
      expect(planAheadAsync).toHaveBeenCalledTimes(1);
    } finally {
      useGame.setState({ client: null, screen: 'title' });
      vi.useRealTimers();
    }
  });

  it('scales battle cue impact timing with observerAnimElapsedMs at 4x speed through the turn boundary', () => {
    const hex = { q: 2, r: 3 };
    const cues = [{ hex, unit: null, text: '−24', tone: 'bad' as const, alpha: 1, rise: 0 }];
    const delay = () => 800;
    const anim = { start: 1_000, duration: 500, rate: 4, plan: { total: 1600 } };

    // Just before scaled impact (199ms wall = 796ms anim): cue has not popped yet.
    expect(cuesAt(cues, observerAnimElapsedMs(anim, 1_199), false, delay).map((c) => c.alpha)).toEqual([0]);
    // Exactly at scaled impact (200ms wall = 800ms anim): cue appears at full opacity.
    const onImpact = cuesAt(cues, observerAnimElapsedMs(anim, 1_200), false, delay);
    expect(onImpact).toHaveLength(1);
    expect(onImpact[0].alpha).toBe(1);
    // Remains visible right up to the 4x turn boundary (stepDelay = (1600 - 400) / 4 + 30 = 330ms wall).
    const stepDelay = observerStepDelayMs(4, anim, 1_000, false);
    expect(stepDelay).toBe(330);
    const atBoundary = cuesAt(cues, observerAnimElapsedMs(anim, 1_000 + stepDelay), false, delay);
    expect(atBoundary).toHaveLength(1);
    expect(atBoundary[0].alpha).toBe(1);
  });

  it('keeps an already-faded 4x battle cue gone when switching to 8x while paused on the same turn', () => {
    let now = 1_000;
    vi.spyOn(performance, 'now').mockImplementation(() => now);
    const hex = { q: 2, r: 3 };
    const cues = [{ hex, unit: null, text: '−24', tone: 'bad' as const, alpha: 1, rise: 0 }];
    const cueStart = 1_000;
    try {
      useGame.setState({
        screen: 'game',
        views: [mockView(9)],
        seat: 0,
        observer: { ...createObserverState(9, '{}', 'h'), speed: 4, playing: false },
        anim: { start: 1_000, duration: 500, rate: 4, paths: new Map(), plan: { total: 1600 } as never, moments: null },
      });

      // Wait 1,300ms wall time at 4x (5,200ms scaled > CUE_HOLD_MS + CUE_FADE_MS = 5,000ms): cue has faded.
      now = 2_300;
      const prevAnim = useGame.getState().anim!;
      const elapsedAt4x = observerAnimElapsedMs(prevAnim, now);
      expect(elapsedAt4x).toBeGreaterThan(CUE_HOLD_MS + CUE_FADE_MS);
      expect(cuesAt(cues, elapsedAt4x, false).map((c) => c.alpha)).toEqual([0]);

      // Switching to 8x while paused clears `anim`, so MapCanvas rebases `cues.start` before falling back to wall time.
      useGame.getState().observerSetSpeed(8);
      expect(useGame.getState().anim).toBeNull();
      const rebasedStart = rebaseCueStart(cueStart, prevAnim, now);
      expect(cuesAt(cues, now - rebasedStart, false).map((c) => c.alpha)).toEqual([0]);
      expect(cuesAt(cues, now + 500 - rebasedStart, false).map((c) => c.alpha)).toEqual([0]);
    } finally {
      useGame.setState({ anim: null });
    }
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

    // Pressing L in Clean mode must not open the Turn Report behind the scenes.
    useGame.setState({ report: { turn: 7, events: [[]], lines: [[]], moments: [[]] } as unknown as ReturnType<typeof useGame.getState>['report'], reportOpen: false });
    handleGameKey(keyEvent('l'));
    expect(useGame.getState().reportOpen).toBe(false);

    handleGameKey(keyEvent('Escape'));
    expect(useGame.getState().observer.cleanHud).toBe(false);
    // Leaving Clean restores L toggling the Turn Report.
    handleGameKey(keyEvent('l'));
    expect(useGame.getState().reportOpen).toBe(true);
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

  it('switching Seat 1 to AI in Single Player lobby automatically enables observer mode', () => {
    const solo = newLobby('solo', '42');
    expect(solo.observer).toBeFalsy();
    const allAi = setSlot(solo, 0, { kind: 'ai' });
    expect(allAi.observer).toBe(true);
    expect(allAi.liveFeedback).toBe(false);
    expect(allAi.slots[0].kind).toBe('ai');
    const back = setSlot(allAi, 0, { kind: 'you' });
    expect(back.observer).toBe(false);
    expect(back.slots[0].kind).toBe('you');
  });

  it('clicking 1x speed or God view select inside its label does not steal focus back to the map', () => {
    const map = document.createElement('canvas');
    map.setAttribute('data-game-map', '');
    map.tabIndex = 0;
    document.body.appendChild(map);

    useGame.setState({
      views: [mockView(4)],
      seat: 0,
      observer: createObserverState(4, '{}', 'h'),
    });
    const { getByTestId } = render(<ObserverBar />);
    const speedSel = getByTestId('obs-speed') as HTMLSelectElement;
    const perspSel = getByTestId('obs-perspective') as HTMLSelectElement;

    try {
      speedSel.focus();
      expect(document.activeElement).toBe(speedSel);
      const speedClick = new MouseEvent('click', { bubbles: true, detail: 1 });
      Object.defineProperty(speedClick, 'target', { value: speedSel });
      returnFocusAfterPointer(speedClick);
      expect(document.activeElement).toBe(speedSel);

      perspSel.focus();
      expect(document.activeElement).toBe(perspSel);
      const perspClick = new MouseEvent('click', { bubbles: true, detail: 1 });
      Object.defineProperty(perspClick, 'target', { value: perspSel });
      returnFocusAfterPointer(perspClick);
      expect(document.activeElement).toBe(perspSel);
    } finally {
      map.remove();
    }
  });
});

describe('timelapseRecorder', () => {
  it('formats filenames cleanly with extension matching the actual MIME type', () => {
    expect(timelapseFilename(1, 42)).toBe('legatum-timelapse-t1-t42.webm');
    expect(timelapseFilename(10, 5)).toBe('legatum-timelapse-t10-t10.webm');
    expect(timelapseFilename(1, 20, 'video/mp4;codecs=avc1')).toBe('legatum-timelapse-t1-t20.mp4');
  });

  it('captures canvas stream and downloads a file matching the recorder MIME type on stop', () => {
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
      static isTypeSupported = () => false;
      mimeType = 'video/mp4';
      state: 'inactive' | 'recording' = 'inactive';
      ondataavailable: ((e: BlobEvent) => void) | null = null;
      onstop: (() => void) | null = null;
      onerror: (() => void) | null = null;
      start() { this.state = 'recording'; }
      stop() {
        this.state = 'inactive';
        this.ondataavailable?.({ data: new Blob(['mp4-bytes!'], { type: 'video/mp4' }) } as BlobEvent);
        this.onstop?.();
      }
    }
    globalThis.MediaRecorder = FakeMediaRecorder as unknown as typeof MediaRecorder;
    const origClick = HTMLAnchorElement.prototype.click;
    HTMLAnchorElement.prototype.click = vi.fn();

    try {
      const onStop = vi.fn();
      canvas.setAttribute('data-game-map', '');
      const handle = startTimelapseRecording(canvas, 3, { onStop });
      expect(canvas.hasAttribute('data-map-recording')).toBe(true);
      expect(handle.isRecording()).toBe(true);
      handle.stop(25);
      expect(canvas.hasAttribute('data-map-recording')).toBe(false);
      expect(handle.isRecording()).toBe(false);
      expect(stopTrack).toHaveBeenCalledTimes(1);
      expect(onStop).toHaveBeenCalledWith('legatum-timelapse-t3-t25.mp4', 10);
      expect(HTMLAnchorElement.prototype.click).toHaveBeenCalledTimes(1);
    } finally {
      (HTMLCanvasElement.prototype as unknown as { captureStream?: (fps?: number) => MediaStream }).captureStream = origCapture;
      globalThis.MediaRecorder = origMR;
      URL.createObjectURL = origCreateUrl;
      URL.revokeObjectURL = origRevokeUrl;
      HTMLAnchorElement.prototype.click = origClick;
    }
  });

  it('stops stream tracks if MediaRecorder construction or start() throws', () => {
    const stopTrack = vi.fn();
    const fakeStream = { getTracks: () => [{ stop: stopTrack }] } as unknown as MediaStream;
    const canvas = document.createElement('canvas');
    const origCapture = (HTMLCanvasElement.prototype as unknown as { captureStream?: (fps?: number) => MediaStream }).captureStream;
    const origMR = globalThis.MediaRecorder;
    (HTMLCanvasElement.prototype as unknown as { captureStream: (fps?: number) => MediaStream }).captureStream = vi.fn(() => fakeStream);

    class ThrowingCtorRecorder {
      static isTypeSupported = () => true;
      constructor() { throw new Error('unsupported codec'); }
    }
    class ThrowingStartRecorder {
      static isTypeSupported = () => true;
      state = 'inactive';
      start() { throw new Error('start failed'); }
    }

    try {
      canvas.setAttribute('data-game-map', '');
      globalThis.MediaRecorder = ThrowingCtorRecorder as unknown as typeof MediaRecorder;
      expect(() => startTimelapseRecording(canvas, 1)).toThrow('unsupported codec');
      expect(stopTrack).toHaveBeenCalledTimes(1);

      globalThis.MediaRecorder = ThrowingStartRecorder as unknown as typeof MediaRecorder;
      expect(() => startTimelapseRecording(canvas, 1)).toThrow('start failed');
      expect(canvas.hasAttribute('data-map-recording')).toBe(false);
      expect(stopTrack).toHaveBeenCalledTimes(2);
    } finally {
      (HTMLCanvasElement.prototype as unknown as { captureStream?: (fps?: number) => MediaStream }).captureStream = origCapture;
      globalThis.MediaRecorder = origMR;
    }
  });

  it('ignores a second Rec/Stop click while async stop is still finalizing', () => {
    const stopTrack = vi.fn();
    const fakeStream = { getTracks: () => [{ stop: stopTrack }] } as unknown as MediaStream;
    const canvas = document.createElement('canvas');
    canvas.setAttribute('data-game-map', '');
    document.body.appendChild(canvas);

    const origCapture = (HTMLCanvasElement.prototype as unknown as { captureStream?: (fps?: number) => MediaStream }).captureStream;
    const origMR = globalThis.MediaRecorder;
    const origCreateUrl = URL.createObjectURL;
    const origRevokeUrl = URL.revokeObjectURL;
    const origClick = HTMLAnchorElement.prototype.click;
    (HTMLCanvasElement.prototype as unknown as { captureStream: (fps?: number) => MediaStream }).captureStream = vi.fn(() => fakeStream);
    URL.createObjectURL = vi.fn(() => 'blob:mock-async');
    URL.revokeObjectURL = vi.fn();
    HTMLAnchorElement.prototype.click = vi.fn();

    let created = 0;
    let pendingOnStop: (() => void) | null = null;
    class AsyncStopRecorder {
      static isTypeSupported = () => true;
      mimeType = 'video/webm';
      state: 'inactive' | 'recording' = 'inactive';
      ondataavailable: ((e: BlobEvent) => void) | null = null;
      onstop: (() => void) | null = null;
      onerror: (() => void) | null = null;
      constructor() { created += 1; }
      start() { this.state = 'recording'; }
      stop() {
        this.state = 'inactive';
        pendingOnStop = () => {
          this.ondataavailable?.({ data: new Blob(['ok'], { type: 'video/webm' }) } as BlobEvent);
          this.onstop?.();
        };
      }
    }
    globalThis.MediaRecorder = AsyncStopRecorder as unknown as typeof MediaRecorder;

    try {
      useGame.setState({
        views: [mockView(5)],
        seat: 0,
        observer: createObserverState(5, '{}', 'h'),
      });
      const { getByTestId } = render(<ObserverBar />);
      const recBtn = getByTestId('obs-record') as HTMLButtonElement;

      // Start recording
      fireEvent.click(recBtn);
      expect(created).toBe(1);
      expect(recBtn.textContent).toContain('Stop');

      // Click Stop (async — onstop has not fired yet)
      fireEvent.click(recBtn);
      expect(recBtn.disabled).toBe(true);

      // A second click while stopping must NOT start a second recorder
      fireEvent.click(recBtn);
      expect(created).toBe(1);

      // Complete async stop -> button unlocks and returns to Rec
      act(() => { pendingOnStop?.(); });
      expect(recBtn.disabled).toBe(false);
      expect(recBtn.textContent).toContain('Rec');
    } finally {
      canvas.remove();
      (HTMLCanvasElement.prototype as unknown as { captureStream?: (fps?: number) => MediaStream }).captureStream = origCapture;
      globalThis.MediaRecorder = origMR;
      URL.createObjectURL = origCreateUrl;
      URL.revokeObjectURL = origRevokeUrl;
      HTMLAnchorElement.prototype.click = origClick;
    }
  });

  it('recovers cleanly when MediaRecorder fires onerror or onstop synchronously during start() (#3256)', () => {
    const stopTrack = vi.fn();
    const fakeStream = { getTracks: () => [{ stop: stopTrack }] } as unknown as MediaStream;
    const canvas = document.createElement('canvas');
    canvas.setAttribute('data-game-map', '');
    document.body.appendChild(canvas);

    const origCapture = (HTMLCanvasElement.prototype as unknown as { captureStream?: (fps?: number) => MediaStream }).captureStream;
    const origMR = globalThis.MediaRecorder;
    const origCreateUrl = URL.createObjectURL;
    const origRevokeUrl = URL.revokeObjectURL;
    const origClick = HTMLAnchorElement.prototype.click;
    (HTMLCanvasElement.prototype as unknown as { captureStream: (fps?: number) => MediaStream }).captureStream = vi.fn(() => fakeStream);
    URL.createObjectURL = vi.fn(() => 'blob:mock-sync');
    URL.revokeObjectURL = vi.fn();
    HTMLAnchorElement.prototype.click = vi.fn();

    let mode: 'sync-error' | 'sync-stop' | 'normal' = 'sync-error';
    class SyncStartupRecorder {
      static isTypeSupported = () => true;
      mimeType = 'video/webm';
      state: 'inactive' | 'recording' = 'inactive';
      ondataavailable: ((e: BlobEvent) => void) | null = null;
      onstop: (() => void) | null = null;
      onerror: (() => void) | null = null;
      start() {
        this.state = 'recording';
        if (mode === 'sync-error') {
          this.state = 'inactive';
          this.onerror?.();
        } else if (mode === 'sync-stop') {
          this.ondataavailable?.({ data: new Blob(['ok'], { type: 'video/webm' }) } as BlobEvent);
          this.state = 'inactive';
          this.onstop?.();
        }
      }
      stop() {
        this.ondataavailable?.({ data: new Blob(['ok'], { type: 'video/webm' }) } as BlobEvent);
        this.state = 'inactive';
        this.onstop?.();
      }
    }
    globalThis.MediaRecorder = SyncStartupRecorder as unknown as typeof MediaRecorder;

    try {
      useGame.setState({
        views: [mockView(5)],
        seat: 0,
        observer: createObserverState(5, '{}', 'h'),
      });
      const { getByTestId } = render(<ObserverBar />);
      const recBtn = getByTestId('obs-record') as HTMLButtonElement;

      // Synchronous onerror during start() must NOT leave ObserverBar stuck in recording.
      mode = 'sync-error';
      fireEvent.click(recBtn);
      expect(recBtn.textContent).toContain('Rec');
      expect(recBtn.disabled).toBe(false);
      expect(recBtn.getAttribute('data-rec-phase')).toBe('error');
      expect(useGame.getState().error).toBe('Could not record the timelapse video.');

      // Synchronous onstop with non-empty data during start() completes cleanly.
      mode = 'sync-stop';
      fireEvent.click(recBtn);
      expect(recBtn.textContent).toContain('Rec');
      expect(recBtn.disabled).toBe(false);
      expect(recBtn.getAttribute('data-rec-phase')).toBe('done');
      expect(HTMLAnchorElement.prototype.click).toHaveBeenCalledTimes(1);

      // A subsequent normal click starts and stops cleanly.
      mode = 'normal';
      fireEvent.click(recBtn);
      expect(recBtn.textContent).toContain('Stop');
      expect(recBtn.getAttribute('data-rec-phase')).toBe('recording');
      fireEvent.click(recBtn);
      expect(recBtn.textContent).toContain('Rec');
      expect(recBtn.getAttribute('data-rec-phase')).toBe('done');
      expect(HTMLAnchorElement.prototype.click).toHaveBeenCalledTimes(2);
    } finally {
      canvas.remove();
      (HTMLCanvasElement.prototype as unknown as { captureStream?: (fps?: number) => MediaStream }).captureStream = origCapture;
      globalThis.MediaRecorder = origMR;
      URL.createObjectURL = origCreateUrl;
      URL.revokeObjectURL = origRevokeUrl;
      HTMLAnchorElement.prototype.click = origClick;
    }
  });

  it('treats a zero-byte recording stop as an error without downloading and keeps Rec usable (#3256)', () => {
    const stopTrack = vi.fn();
    const fakeStream = { getTracks: () => [{ stop: stopTrack }] } as unknown as MediaStream;
    const canvas = document.createElement('canvas');
    canvas.setAttribute('data-game-map', '');
    document.body.appendChild(canvas);

    const origCapture = (HTMLCanvasElement.prototype as unknown as { captureStream?: (fps?: number) => MediaStream }).captureStream;
    const origMR = globalThis.MediaRecorder;
    const origCreateUrl = URL.createObjectURL;
    const origRevokeUrl = URL.revokeObjectURL;
    const origClick = HTMLAnchorElement.prototype.click;
    (HTMLCanvasElement.prototype as unknown as { captureStream: (fps?: number) => MediaStream }).captureStream = vi.fn(() => fakeStream);
    URL.createObjectURL = vi.fn(() => 'blob:mock-empty');
    URL.revokeObjectURL = vi.fn();
    HTMLAnchorElement.prototype.click = vi.fn();

    let emitData = false;
    class MaybeEmptyRecorder {
      static isTypeSupported = () => true;
      mimeType = 'video/webm';
      state: 'inactive' | 'recording' = 'inactive';
      ondataavailable: ((e: BlobEvent) => void) | null = null;
      onstop: (() => void) | null = null;
      onerror: (() => void) | null = null;
      start() { this.state = 'recording'; }
      stop() {
        this.state = 'inactive';
        if (emitData) {
          this.ondataavailable?.({ data: new Blob(['frame-bytes'], { type: 'video/webm' }) } as BlobEvent);
        }
        this.onstop?.();
      }
    }
    globalThis.MediaRecorder = MaybeEmptyRecorder as unknown as typeof MediaRecorder;

    try {
      useGame.setState({
        views: [mockView(5)],
        seat: 0,
        observer: createObserverState(5, '{}', 'h'),
        error: null,
      });
      const { getByTestId } = render(<ObserverBar />);
      const recBtn = getByTestId('obs-record') as HTMLButtonElement;

      // Empty recording: no download, surfaces error, returns to unlocked Rec button.
      emitData = false;
      fireEvent.click(recBtn);
      expect(recBtn.getAttribute('data-rec-phase')).toBe('recording');
      fireEvent.click(recBtn);
      expect(HTMLAnchorElement.prototype.click).not.toHaveBeenCalled();
      expect(URL.createObjectURL).not.toHaveBeenCalled();
      expect(recBtn.disabled).toBe(false);
      expect(recBtn.textContent).toContain('Rec');
      expect(recBtn.getAttribute('data-rec-phase')).toBe('error');
      expect(useGame.getState().error).toBe('No video was saved. Try again.');

      // Rec still works cleanly afterwards when real bytes arrive.
      emitData = true;
      fireEvent.click(recBtn);
      expect(recBtn.getAttribute('data-rec-phase')).toBe('recording');
      expect(recBtn.textContent).toContain('Stop');
      fireEvent.click(recBtn);
      expect(HTMLAnchorElement.prototype.click).toHaveBeenCalledTimes(1);
      expect(recBtn.getAttribute('data-rec-phase')).toBe('done');
      expect(recBtn.textContent).toContain('Rec');
    } finally {
      canvas.remove();
      (HTMLCanvasElement.prototype as unknown as { captureStream?: (fps?: number) => MediaStream }).captureStream = origCapture;
      globalThis.MediaRecorder = origMR;
      URL.createObjectURL = origCreateUrl;
      URL.revokeObjectURL = origRevokeUrl;
      HTMLAnchorElement.prototype.click = origClick;
    }
  });

  it('cancelling timelapseRecorder during async stop suppresses download and onStop (#3256)', () => {
    const stopTrack = vi.fn();
    const fakeStream = { getTracks: () => [{ stop: stopTrack }] } as unknown as MediaStream;
    const canvas = document.createElement('canvas');

    const origCapture = (HTMLCanvasElement.prototype as unknown as { captureStream?: (fps?: number) => MediaStream }).captureStream;
    const origMR = globalThis.MediaRecorder;
    const origCreateUrl = URL.createObjectURL;
    const origRevokeUrl = URL.revokeObjectURL;
    const origClick = HTMLAnchorElement.prototype.click;
    (HTMLCanvasElement.prototype as unknown as { captureStream: (fps?: number) => MediaStream }).captureStream = vi.fn(() => fakeStream);
    URL.createObjectURL = vi.fn(() => 'blob:mock-cancel');
    URL.revokeObjectURL = vi.fn();
    HTMLAnchorElement.prototype.click = vi.fn();

    const flushStop: { fn: (() => void) | null } = { fn: null };
    class AsyncFinalizeRecorder {
      static isTypeSupported = () => true;
      mimeType = 'video/webm';
      state: 'inactive' | 'recording' = 'inactive';
      ondataavailable: ((e: BlobEvent) => void) | null = null;
      onstop: (() => void) | null = null;
      onerror: (() => void) | null = null;
      start() { this.state = 'recording'; }
      stop() {
        this.state = 'inactive';
        flushStop.fn = () => {
          this.ondataavailable?.({ data: new Blob(['bytes'], { type: 'video/webm' }) } as BlobEvent);
          this.onstop?.();
        };
      }
    }
    globalThis.MediaRecorder = AsyncFinalizeRecorder as unknown as typeof MediaRecorder;

    try {
      const onStop = vi.fn();
      const onCancel = vi.fn();
      const handle = startTimelapseRecording(canvas, 1, { onStop, onCancel });
      handle.stop(5);
      expect(handle.isRecording()).toBe(false);
      handle.cancel();
      expect(onCancel).toHaveBeenCalledOnce();
      flushStop.fn?.();
      expect(onStop).not.toHaveBeenCalled();
      expect(HTMLAnchorElement.prototype.click).not.toHaveBeenCalled();
      expect(onCancel).toHaveBeenCalledOnce();
    } finally {
      (HTMLCanvasElement.prototype as unknown as { captureStream?: (fps?: number) => MediaStream }).captureStream = origCapture;
      globalThis.MediaRecorder = origMR;
      URL.createObjectURL = origCreateUrl;
      URL.revokeObjectURL = origRevokeUrl;
      HTMLAnchorElement.prototype.click = origClick;
    }
  });
});
