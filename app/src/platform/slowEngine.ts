// Lockdown Mode on iPhone, iPad and Mac turns the browser's fast JavaScript and WebAssembly compilers off. Letting
// the app skip Lockdown Mode's web restrictions brings WebAssembly back, but the game still runs in a slow
// interpreter there: a game takes many seconds to start and a turn can take 30. No API reports Lockdown Mode, so
// a short integer loop is timed instead: compiled code runs it in a few milliseconds, an interpreter in a hundred or more.
// Only Apple's WebKit has Lockdown Mode, so the check runs nowhere else: a slow Android phone must never be told
// to change an Apple setting.
import { useEffect, useState } from 'react';
import { nativeEngineAvailable } from './nativeEngine';

const ITERATIONS = 4_000_000;
/** Compiled code needs about 2-25 ms; an interpreter about six times that or more. The gap between FAST_MS and
 * SLOW_MS keeps a margin on both sides. */
const FAST_MS = 40;
const SLOW_MS = 80;

function spin(n: number): number {
  let x = 0;
  for (let i = 0; i < n; i++) {
    x = (x + Math.imul(i, 7)) | 0;
    x ^= x >>> 3;
  }
  return x;
}

let verdict: boolean | null = null;
let sink = 0;

/** Apple's WebKit: every browser on iPhone and iPad, and Safari on a Mac. */
export function isAppleWebKit(ua: string = navigator.userAgent): boolean {
  if (/iPhone|iPad|iPod/.test(ua)) return true;
  return /Macintosh/.test(ua) && /AppleWebKit/.test(ua) && !/Chrome|Chromium|Firefox|Edg\//.test(ua);
}

/** Whether this browser runs scripts without its compilers, measured once. A clearly fast or clearly slow run
 * decides at once; a run in between is timed again, up to three times, and the best counts. */
export function engineRunsSlow(now: () => number = () => performance.now()): boolean {
  if (verdict !== null) return verdict;
  let best = Infinity;
  for (let run = 0; run < 3; run++) {
    const t = now();
    sink ^= spin(ITERATIONS);
    best = Math.min(best, now() - t);
    if (best < FAST_MS || best >= 2 * SLOW_MS) break;
  }
  verdict = best >= SLOW_MS;
  if (verdict) performance.mark?.('legatum:slow-engine');
  return verdict;
}

/** For tests. */
export function resetEngineSpeedCheck() {
  verdict = null;
}

/** The slow-engine verdict, measured a moment after the screen first paints so it never delays it. */
export function useEngineRunsSlow(): boolean {
  const [slow, setSlow] = useState(() => verdict === true);
  useEffect(() => {
    // The iPhone app's engine is native code (platform/nativeEngine.ts): Lockdown Mode does not slow its turns.
    if (verdict !== null || !isAppleWebKit() || nativeEngineAvailable()) return;
    const t = window.setTimeout(() => setSlow(engineRunsSlow()), 600);
    return () => window.clearTimeout(t);
  }, []);
  return slow;
}

/** What the device calls its Settings app: System Settings on a Mac, Settings on iPhone and iPad. */
export function settingsAppName(ua: string = navigator.userAgent): string {
  const touch = typeof navigator !== 'undefined' && navigator.maxTouchPoints > 1;
  return /Macintosh/.test(ua) && !touch ? 'System Settings' : 'Settings';
}

/** The title screen's line when the engine runs slowly. */
export function slowEngineNotice(ua: string = navigator.userAgent): string {
  return `Turns may take longer on this device. If Lockdown Mode is on, turn it off in ${settingsAppName(ua)}\u00a0> Privacy & Security\u00a0> Lockdown Mode for full speed.`;
}
