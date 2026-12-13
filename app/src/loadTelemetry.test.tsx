// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { IDBFactory } from 'fake-indexeddb';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { CrashCard } from './ui/CrashScreen';
import { BOOT_KEY, CRASH_KEY, VISIT_GLOBAL, deviceClass, priorLoadsFor, resetBootTrackingForTests, setBootPhase, startBootTracking, type DeviceProbe } from './loadTelemetry';

const probe = (over: Partial<DeviceProbe>): DeviceProbe => ({
  userAgent: '', maxTouchPoints: 0, coarsePointer: false, shortSide: 900, standalone: false, nativePlatform: null, ...over,
});

const IPHONE_SAFARI = 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1';
const IPHONE_APP = 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148';
const IPAD_DESKTOP_UA = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Safari/605.1.15';
const ANDROID_PHONE = 'Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36';
const ANDROID_TABLET = 'Mozilla/5.0 (Linux; Android 14; SM-X710) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36';
const WINDOWS_EDGE = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0';
const MAC_CHROME = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36';
const LINUX_FIREFOX = 'Mozilla/5.0 (X11; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0';
const CHROMEBOOK = 'Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36';

describe('deviceClass', () => {
  it.each([
    ['iPhone Safari', probe({ userAgent: IPHONE_SAFARI, maxTouchPoints: 5, coarsePointer: true, shortSide: 390 }), { form: 'phone', os: 'ios', browser: 'safari', shell: 'web' }],
    ['iPhone app shell', probe({ userAgent: IPHONE_APP, maxTouchPoints: 5, coarsePointer: true, shortSide: 390, nativePlatform: 'ios' }), { form: 'phone', os: 'ios', browser: 'safari', shell: 'ios-app' }],
    ['iPad (desktop-class UA)', probe({ userAgent: IPAD_DESKTOP_UA, maxTouchPoints: 5, coarsePointer: true, shortSide: 820 }), { form: 'tablet', os: 'ios', browser: 'safari', shell: 'web' }],
    ['Android phone', probe({ userAgent: ANDROID_PHONE, coarsePointer: true, shortSide: 412 }), { form: 'phone', os: 'android', browser: 'chrome', shell: 'web' }],
    ['Android tablet, installed', probe({ userAgent: ANDROID_TABLET, coarsePointer: true, shortSide: 800, standalone: true }), { form: 'tablet', os: 'android', browser: 'chrome', shell: 'installed' }],
    ['Windows Edge', probe({ userAgent: WINDOWS_EDGE }), { form: 'desktop', os: 'windows', browser: 'edge', shell: 'web' }],
    ['Mac Chrome', probe({ userAgent: MAC_CHROME }), { form: 'desktop', os: 'mac', browser: 'chrome', shell: 'web' }],
    ['Linux Firefox', probe({ userAgent: LINUX_FIREFOX }), { form: 'desktop', os: 'linux', browser: 'firefox', shell: 'web' }],
    ['Chromebook with touch', probe({ userAgent: CHROMEBOOK, maxTouchPoints: 10, coarsePointer: true, shortSide: 768 }), { form: 'desktop', os: 'chromeos', browser: 'chrome', shell: 'web' }],
    ['unknown', probe({ userAgent: 'curl/8' }), { form: 'desktop', os: 'other', browser: 'other', shell: 'web' }],
  ])('%s', (_name, p, want) => {
    expect(deviceClass(p)).toEqual(want);
  });

  it('returns only the four category fields', () => {
    expect(Object.keys(deviceClass(probe({ userAgent: IPHONE_SAFARI }))).sort()).toEqual(['browser', 'form', 'os', 'shell']);
  });
});

describe('boot tracking', () => {
  beforeEach(() => { localStorage.clear(); resetBootTrackingForTests(); });
  afterEach(() => resetBootTrackingForTests());

  const MIN = 60_000;

  it('counts nothing for visits that reached the title or the map', () => {
    startBootTracking(0);
    setBootPhase('title', 1_000);
    resetBootTrackingForTests();
    startBootTracking(10 * MIN);
    setBootPhase('engine', 10 * MIN + 500);
    setBootPhase('title', 10 * MIN + 1_000);
    setBootPhase('starting', 10 * MIN + 2_000);
    setBootPhase('playing', 10 * MIN + 3_000);
    resetBootTrackingForTests();
    startBootTracking(20 * MIN);
    expect(priorLoadsFor('web-a')).toBeNull();
  });

  it('counts a visit that closed before the title and one that closed while starting a game', () => {
    startBootTracking(0);
    setBootPhase('engine', 500);
    resetBootTrackingForTests(); // the tab closed
    startBootTracking(10 * MIN);
    setBootPhase('title', 10 * MIN + 500);
    setBootPhase('starting', 10 * MIN + 1_000);
    resetBootTrackingForTests();
    startBootTracking(20 * MIN);
    expect(priorLoadsFor('web-a')).toEqual({ stuckLoads: 1, stuckStarts: 1, crashes: 0, lastPhase: 'starting' });
  });

  it('never counts another tab that is still open', () => {
    startBootTracking(0);
    setBootPhase('starting', 1_000);
    resetBootTrackingForTests(); // a second tab opens while the first is still starting (its beat is fresh)
    startBootTracking(5_000);
    expect(priorLoadsFor('web-a')).toBeNull();
    expect(Object.keys(JSON.parse(localStorage.getItem(BOOT_KEY) ?? '{}'))).toHaveLength(2);
  });

  // The real crash card, with the beat timer and the clock faked: the crash survives later beats and is counted
  // exactly once, by an immediate reload as well as a later one.
  const showCrashCard = async () => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    vi.stubGlobal('indexedDB', new IDBFactory());
    const host = document.body.appendChild(document.createElement('div'));
    const root = createRoot(host);
    await act(async () => root.render(<CrashCard error={new Error('boom')} />));
    return () => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); };
  };

  it.each([
    ['while playing, reloaded at once', 'playing' as const, 1_000],
    ['while booting, reopened later', 'engine' as const, 10 * MIN],
  ])('counts the crash card once: %s', async (_name, before, reloadAfter) => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval', 'Date'] });
    try {
      vi.setSystemTime(0);
      startBootTracking();
      setBootPhase(before);
      vi.advanceTimersByTime(5_000); // one beat before the crash
      const unmount = await showCrashCard();
      const id = (globalThis as Record<string, unknown>)[VISIT_GLOBAL] as string;
      expect(JSON.parse(localStorage.getItem(BOOT_KEY) ?? '{}')[id].phase).toBe('crashed');
      vi.advanceTimersByTime(5_000); // one beat after: the crash stays
      setBootPhase('playing'); // nothing moves a crashed visit on
      expect(JSON.parse(localStorage.getItem(BOOT_KEY) ?? '{}')[id].phase).toBe('crashed');
      expect(JSON.parse(localStorage.getItem(CRASH_KEY) ?? '{}')[id].counted).toBe(false);
      unmount();
      resetBootTrackingForTests();
      vi.advanceTimersByTime(reloadAfter);
      startBootTracking(); // the reload
      expect(priorLoadsFor('web-a')).toEqual({ stuckLoads: 0, stuckStarts: 0, crashes: 1 });
      setBootPhase('title');
      resetBootTrackingForTests();
      vi.advanceTimersByTime(10 * MIN);
      startBootTracking(); // and the visit after counts nothing more
      expect(priorLoadsFor('web-b')).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it('counts a crash written by the card without boot tracking, and stops the old beat writing over it', () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval', 'Date'] });
    try {
      vi.setSystemTime(0);
      startBootTracking();
      setBootPhase('playing');
      const id = (globalThis as Record<string, unknown>)[VISIT_GLOBAL] as string;
      localStorage.setItem(CRASH_KEY, JSON.stringify({ [id]: { at: 100, counted: false } }));
      vi.advanceTimersByTime(5_000);
      expect(JSON.parse(localStorage.getItem(BOOT_KEY) ?? '{}')[id].phase).toBe('crashed');
      resetBootTrackingForTests();
      startBootTracking();
      expect(priorLoadsFor('web-a')).toEqual({ stuckLoads: 0, stuckStarts: 0, crashes: 1 });
    } finally {
      vi.useRealTimers();
    }
  });

  it('keeps the counts with the first game they were given to, across checkpoints and resumes', () => {
    startBootTracking(0);
    resetBootTrackingForTests();
    startBootTracking(MIN);
    const first = priorLoadsFor('web-a');
    expect(first).toEqual({ stuckLoads: 1, stuckStarts: 0, crashes: 0, lastPhase: 'boot' });
    expect(priorLoadsFor('web-a')).toEqual(first); // a later checkpoint
    expect(priorLoadsFor('web-b')).toBeNull(); // the next game starts clean
    resetBootTrackingForTests();
    startBootTracking(MIN + 1_000); // the previous visit is still beating: not counted
    expect(priorLoadsFor('web-a')).toEqual(first); // resumed in a new visit
  });

  it('ignores visits older than a week and junk in storage', () => {
    startBootTracking(0);
    resetBootTrackingForTests();
    startBootTracking(8 * 86_400_000);
    expect(priorLoadsFor('web-a')).toBeNull();
    localStorage.setItem(BOOT_KEY, '{"x":{"phase":"nope","since":1,"beat":1},"BAD ID":{"phase":"boot","since":1,"beat":1}}');
    localStorage.setItem('legatum.bootPrior.v2', '{"stuckLoads":-4,"crashes":"x","lastPhase":"evil"}');
    resetBootTrackingForTests();
    startBootTracking(9 * 86_400_000);
    expect(priorLoadsFor('web-a')).toBeNull();
  });

  it('caps the counts', () => {
    localStorage.setItem('legatum.bootPrior.v2', JSON.stringify({ stuckLoads: 1e9, stuckStarts: 0, crashes: 0 }));
    localStorage.setItem(BOOT_KEY, JSON.stringify({ old1: { phase: 'boot', since: 0, beat: 0 } }));
    startBootTracking(MIN);
    expect(priorLoadsFor('web-a')).toEqual({ stuckLoads: 99, stuckStarts: 0, crashes: 0, lastPhase: 'boot' });
  });
});
