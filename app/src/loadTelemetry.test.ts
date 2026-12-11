// @vitest-environment happy-dom
import { beforeEach, describe, expect, it } from 'vitest';
import { deviceClass, setBootPhase, startBootTracking, takePriorLoads, type DeviceProbe } from './loadTelemetry';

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
  beforeEach(() => localStorage.clear());

  it('counts nothing for visits that reached the title or the map', () => {
    startBootTracking(1_000);
    setBootPhase('title', 2_000);
    startBootTracking(10_000);
    setBootPhase('engine', 10_500);
    setBootPhase('title', 11_000);
    setBootPhase('starting', 12_000);
    setBootPhase('playing', 13_000);
    startBootTracking(20_000);
    expect(takePriorLoads()).toBeNull();
  });

  it('counts a visit that closed before the title and one that closed while starting a game', () => {
    startBootTracking(1_000);
    setBootPhase('engine', 1_500);
    startBootTracking(9_560); // closed 8.06 s after the engine loaded
    setBootPhase('title', 10_000);
    setBootPhase('starting', 11_000);
    startBootTracking(41_000);
    expect(takePriorLoads()).toEqual({ stuckLoads: 1, stuckStarts: 1, crashes: 0, lastPhase: 'starting', lastWaitMs: 30_000 });
    // Taken once: the next game starts clean.
    expect(takePriorLoads()).toBeNull();
  });

  it('counts the crash card the crash screen marks, without a stuck phase', () => {
    startBootTracking(1_000);
    localStorage.setItem('legatum.boot.v1', JSON.stringify({ phase: 'crashed', since: 2_000 }));
    startBootTracking(3_000);
    expect(takePriorLoads()).toEqual({ stuckLoads: 0, stuckStarts: 0, crashes: 1 });
  });

  it('ignores an unfinished visit older than a week and junk in storage', () => {
    startBootTracking(0);
    startBootTracking(8 * 86_400_000);
    expect(takePriorLoads()).toBeNull();
    localStorage.setItem('legatum.boot.v1', '{"phase":"nope","since":1}');
    localStorage.setItem('legatum.bootPrior.v1', '{"stuckLoads":-4,"crashes":"x","lastPhase":"evil"}');
    startBootTracking(10);
    expect(takePriorLoads()).toBeNull();
  });

  it('caps the counts and the wait', () => {
    localStorage.setItem('legatum.bootPrior.v1', JSON.stringify({ stuckLoads: 1e9, stuckStarts: 0, crashes: 0 }));
    localStorage.setItem('legatum.boot.v1', JSON.stringify({ phase: 'boot', since: 0 }));
    startBootTracking(5 * 86_400_000);
    expect(takePriorLoads()).toEqual({ stuckLoads: 99, stuckStarts: 0, crashes: 0, lastPhase: 'boot', lastWaitMs: 600_000 });
  });
});
