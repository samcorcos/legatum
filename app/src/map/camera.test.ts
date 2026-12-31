// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { centerOnWorld, createCameraDriver, registerMapCamera, slideMap } from './camera';

let frames: Map<number, FrameRequestCallback>;
let nextFrameId: number;

beforeEach(() => {
  vi.useFakeTimers();
  frames = new Map();
  nextFrameId = 0;
  vi.stubGlobal('requestAnimationFrame', (cb: FrameRequestCallback) => {
    const id = ++nextFrameId;
    frames.set(id, cb);
    return id;
  });
  vi.stubGlobal('cancelAnimationFrame', (id: number) => {
    frames.delete(id);
  });
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('CameraDriver arbitration', () => {
  it('cancels a prior glide rAF when zoom, keyboard, pointer, or another glide enters', () => {
    const driver = createCameraDriver();
    const glide1Step = vi.fn();
    driver.enterGlide('focus', (_tok, setRaf) => setRaf(requestAnimationFrame(glide1Step)));
    expect(driver.state.kind).toBe('glide');
    expect(frames.size).toBe(1);

    const zoomStep = vi.fn();
    const cam = { x: 0, y: 0, zoom: 1 };
    driver.enterZoom(cam, { x: 10, y: 20, zoom: 1.5 }, 0, (_tok, setRaf) => setRaf(requestAnimationFrame(zoomStep)));
    expect(driver.state.kind).toBe('zoom');
    expect(driver.zoomTarget()).toEqual({ x: 10, y: 20, zoom: 1.5 });
    expect(frames.size).toBe(1);

    const stopKeys = vi.fn();
    const keyStep = vi.fn();
    driver.enterKeyboard(stopKeys, (_tok, setRaf) => setRaf(requestAnimationFrame(keyStep)));
    expect(driver.state.kind).toBe('keyboard');
    expect(driver.zoomTarget()).toBeNull();
    expect(frames.size).toBe(1);

    driver.enterPointer();
    expect(driver.state.kind).toBe('pointer');
    expect(stopKeys).toHaveBeenCalledTimes(1);
    expect(frames.size).toBe(0);

    // Flush any remaining callbacks — none of the cancelled drivers should ever run.
    for (const cb of [...frames.values()]) cb(100);
    expect(glide1Step).not.toHaveBeenCalled();
    expect(zoomStep).not.toHaveBeenCalled();
    expect(keyStep).not.toHaveBeenCalled();
  });

  it('cancels a pending 420ms selection reveal timer whenever any explicit camera driver or snap runs', () => {
    const driver = createCameraDriver();
    const reveal = vi.fn();
    driver.scheduleReveal(420, reveal);
    vi.advanceTimersByTime(200);
    driver.cancel();
    vi.advanceTimersByTime(500);
    expect(reveal).not.toHaveBeenCalled();

    // Pointer, keyboard, zoom, and glide also cancel pending reveal timers.
    for (const interrupt of [
      () => driver.enterPointer(),
      () => driver.enterKeyboard(() => {}, (_tok, setRaf) => setRaf(requestAnimationFrame(() => {}))),
      () => driver.enterZoom({ x: 0, y: 0, zoom: 1 }, { x: 1, y: 1, zoom: 1.2 }, 0, (_tok, setRaf) => setRaf(requestAnimationFrame(() => {}))),
      () => driver.enterGlide('center', (_tok, setRaf) => setRaf(requestAnimationFrame(() => {}))),
    ]) {
      const fn = vi.fn();
      driver.scheduleReveal(420, fn);
      vi.advanceTimersByTime(100);
      interrupt();
      vi.advanceTimersByTime(500);
      expect(fn).not.toHaveBeenCalled();
    }
  });

  it('allows scheduleReveal to coexist with a concurrent focus glide and fire once idle after movingUntil', () => {
    const driver = createCameraDriver();
    let finishFocus!: () => void;
    driver.enterGlide('focus', (_tok, setRaf, done) => {
      finishFocus = done;
      setRaf(requestAnimationFrame(() => {}));
    }, 400);
    const reveal = vi.fn();
    driver.scheduleReveal(420, reveal);
    expect(driver.state.kind).toBe('glide');

    // Focus finishes at 380ms -> driver returns to idle -> reveal fires at 420ms.
    vi.advanceTimersByTime(380);
    finishFocus();
    expect(driver.state.kind).toBe('idle');
    vi.advanceTimersByTime(40);
    expect(reveal).toHaveBeenCalledTimes(1);
  });

  it('cancelIf only cancels the matching token and never clobbers a newer driver', () => {
    const driver = createCameraDriver();
    const t1 = driver.enterGlide('reveal', (_tok, setRaf) => setRaf(requestAnimationFrame(() => {})));
    const t2 = driver.enterGlide('focus', (_tok, setRaf) => setRaf(requestAnimationFrame(() => {})));
    driver.cancelIf(t1);
    expect(driver.is(t2)).toBe(true);
    expect(frames.size).toBe(1);
    driver.cancelIf(t2);
    expect(driver.state.kind).toBe('idle');
    expect(frames.size).toBe(0);
  });

  it('invokes pointer stop on takeover or cancel, but not on normal complete()', () => {
    const driver = createCameraDriver();
    const stopNormal = vi.fn();
    const t1 = driver.enterPointer(stopNormal);
    driver.complete(t1);
    expect(driver.state.kind).toBe('idle');
    expect(stopNormal).not.toHaveBeenCalled();

    const stopInterrupted = vi.fn();
    driver.enterPointer(stopInterrupted);
    driver.enterKeyboard(() => {}, (_tok, setRaf) => setRaf(requestAnimationFrame(() => {})));
    expect(stopInterrupted).toHaveBeenCalledTimes(1);

    const stopSnapped = vi.fn();
    driver.enterPointer(stopSnapped);
    driver.cancel();
    expect(stopSnapped).toHaveBeenCalledTimes(1);
    expect(driver.state.kind).toBe('idle');
  });

  it('advances generation on every navigation entry and snap, but not on token completion or cancelIf', () => {
    const driver = createCameraDriver();
    const g0 = driver.generation;
    const t1 = driver.enterGlide('focus', (_tok, setRaf) => setRaf(requestAnimationFrame(() => {})));
    expect(driver.generation).toBe(g0 + 1);
    driver.complete(t1);
    expect(driver.generation).toBe(g0 + 1);
    const t2 = driver.enterPointer();
    expect(driver.generation).toBe(g0 + 2);
    driver.cancelIf(t2);
    expect(driver.generation).toBe(g0 + 2);
    driver.cancel();
    expect(driver.generation).toBe(g0 + 3);
  });
});

it('tells the advisor making room from a move of the player\'s (#4452)', () => {
  const center = vi.fn(), unregister = registerMapCamera({ viewport: () => ({ x: 0, y: 0, zoom: 1, w: 100, h: 100 }), center, wholeMap: () => {} });
  slideMap({ x: 50, y: 50 }, { x: 70, y: 50 });
  expect(center.mock.lastCall![3]).toBe(true);
  centerOnWorld(5, 5, true);
  expect(center.mock.lastCall![3]).toBeFalsy();
  unregister();
});
