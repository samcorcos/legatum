// What kind of device the game runs on, and whether earlier visits on this device ever finished loading, for the
// upload perf summary (perfTelemetry.ts). Everything here is a coarse category or a count: nothing names or tells
// apart a player or a device (no user-agent string, model, screen size, language or time zone leaves the page).
import { localGet, localSet, safeRemoveItem } from './platform/storage';

export type FormFactor = 'phone' | 'tablet' | 'desktop';
export type OsFamily = 'ios' | 'android' | 'mac' | 'windows' | 'linux' | 'chromeos' | 'other';
export type BrowserFamily = 'chrome' | 'safari' | 'firefox' | 'edge' | 'other';
/** Where the page runs: a browser tab, the browser's installed web app, or the iPhone/Android app shell. */
export type AppShell = 'web' | 'installed' | 'ios-app' | 'android-app';

export interface DeviceClass { form: FormFactor; os: OsFamily; browser: BrowserFamily; shell: AppShell }

/** What deviceClass reads; tests pass their own. */
export interface DeviceProbe {
  userAgent: string;
  maxTouchPoints: number;
  coarsePointer: boolean;
  /** The shorter side of the screen in CSS pixels; only compared with 600 here, never stored. */
  shortSide: number;
  standalone: boolean;
  nativePlatform: string | null;
}

export function probeDevice(): DeviceProbe | null {
  if (typeof navigator === 'undefined' || typeof window === 'undefined') return null;
  const cap = (window as unknown as { Capacitor?: { isNativePlatform?: () => boolean; getPlatform?: () => string } }).Capacitor;
  let nativePlatform: string | null = null;
  try { if (cap?.isNativePlatform?.()) nativePlatform = cap.getPlatform?.() ?? 'other'; } catch { nativePlatform = null; }
  const media = (q: string) => { try { return window.matchMedia?.(q).matches ?? false; } catch { return false; } };
  const screenSide = typeof screen !== 'undefined' ? Math.min(screen.width || 0, screen.height || 0) : 0;
  return {
    userAgent: navigator.userAgent || '',
    maxTouchPoints: navigator.maxTouchPoints || 0,
    coarsePointer: media('(pointer: coarse)'),
    shortSide: screenSide || Math.min(window.innerWidth, window.innerHeight),
    standalone: media('(display-mode: standalone)') || (navigator as { standalone?: boolean }).standalone === true,
    nativePlatform,
  };
}

/** Reduce the probe to four coarse categories. */
export function deviceClass(p: DeviceProbe): DeviceClass {
  const ua = p.userAgent;
  const iPadAsMac = /Macintosh/.test(ua) && p.maxTouchPoints > 1;
  let os: OsFamily = 'other';
  if (/iPhone|iPad|iPod/.test(ua) || iPadAsMac || p.nativePlatform === 'ios') os = 'ios';
  else if (/Android/.test(ua) || p.nativePlatform === 'android') os = 'android';
  else if (/CrOS/.test(ua)) os = 'chromeos';
  else if (/Windows/.test(ua)) os = 'windows';
  else if (/Macintosh|Mac OS X/.test(ua)) os = 'mac';
  else if (/Linux/.test(ua)) os = 'linux';

  let browser: BrowserFamily = 'other';
  if (/Edg(e|A|iOS)?\//.test(ua)) browser = 'edge';
  else if (/Firefox|FxiOS/.test(ua)) browser = 'firefox';
  else if (/Chrome\/|CriOS|Chromium/.test(ua)) browser = 'chrome';
  else if (/Safari\//.test(ua)) browser = 'safari';
  // The app shells' web views are Safari's engine on iOS and Chrome's on Android.
  else if (p.nativePlatform === 'ios') browser = 'safari';
  else if (p.nativePlatform === 'android') browser = 'chrome';

  let form: FormFactor;
  if (/iPhone|iPod/.test(ua)) form = 'phone';
  else if (/iPad/.test(ua) || iPadAsMac) form = 'tablet';
  else if (os === 'android') form = /Mobile/.test(ua) ? 'phone' : 'tablet';
  else if (p.coarsePointer && (os === 'ios' || os === 'other' || os === 'linux')) form = p.shortSide > 0 && p.shortSide < 600 ? 'phone' : 'tablet';
  else form = 'desktop';

  const shell: AppShell = p.nativePlatform === 'ios' ? 'ios-app'
    : p.nativePlatform === 'android' ? 'android-app'
      : p.standalone ? 'installed' : 'web';
  return { form, os, browser, shell };
}

// ---- Loads that never finished --------------------------------------------------------------------------------

/**
 * How far this visit got. `title` and `playing` are places a player may stop on purpose; a visit that ends at
 * `boot` or `engine` never reached the title screen, and one that ends at `starting` never saw its map.
 */
export type BootPhase = 'boot' | 'engine' | 'title' | 'starting' | 'playing' | 'crashed';

/** Counts carried from earlier visits on this device into the next uploaded game. */
export interface PriorLoads {
  /** Visits that closed before the title screen appeared. */
  stuckLoads: number;
  /** Game starts or save loads that closed before the map was drawn. */
  stuckStarts: number;
  /** Visits that showed the crash card. */
  crashes: number;
  /** The phase the most recent unfinished visit stopped in, and how long it had waited there (rounded to 100 ms). */
  lastPhase?: BootPhase;
  lastWaitMs?: number;
}

const BOOT_KEY = 'legatum.boot.v1';
const PRIOR_KEY = 'legatum.bootPrior.v1';
/** An unfinished visit older than this is not counted (the device was put away, not stuck). */
const STALE_MS = 7 * 86_400_000;
const MAX_COUNT = 99;
const MAX_WAIT_MS = 600_000;

interface BootState { phase: BootPhase; since: number }

let phase: BootPhase | null = null;

const readJson = <T,>(key: string): T | null => {
  try { const raw = localGet(key); return raw ? JSON.parse(raw) as T : null; } catch { return null; }
};

const isPhase = (x: unknown): x is BootPhase =>
  x === 'boot' || x === 'engine' || x === 'title' || x === 'starting' || x === 'playing' || x === 'crashed';

const count = (x: unknown) => (Number.isInteger(x) && (x as number) >= 0 ? Math.min(MAX_COUNT, x as number) : 0);

function readPrior(): PriorLoads {
  const raw = readJson<Partial<PriorLoads>>(PRIOR_KEY) ?? {};
  const out: PriorLoads = { stuckLoads: count(raw.stuckLoads), stuckStarts: count(raw.stuckStarts), crashes: count(raw.crashes) };
  if (isPhase(raw.lastPhase)) out.lastPhase = raw.lastPhase;
  if (Number.isFinite(raw.lastWaitMs)) out.lastWaitMs = Math.min(MAX_WAIT_MS, Math.max(0, Math.round((raw.lastWaitMs as number) / 100) * 100));
  return out;
}

const writePrior = (p: PriorLoads) => { localSet(PRIOR_KEY, JSON.stringify(p)); };

/**
 * Call once, first thing on page load: count the previous visit if it stopped while loading or starting a game,
 * then mark this one as booting. `now` is wall-clock ms (only differences are ever kept).
 */
export function startBootTracking(now: number = Date.now()) {
  const previous = readJson<Partial<BootState>>(BOOT_KEY);
  if (previous && isPhase(previous.phase) && Number.isFinite(previous.since) && now - (previous.since as number) < STALE_MS) {
    const stuckLoad = previous.phase === 'boot' || previous.phase === 'engine';
    const stuckStart = previous.phase === 'starting';
    // The crash card writes 'crashed' itself (ui/CrashScreen.tsx, which imports nothing from the app).
    const crashed = previous.phase === 'crashed';
    if (stuckLoad || stuckStart || crashed) {
      const prior = readPrior();
      if (crashed) prior.crashes = Math.min(MAX_COUNT, prior.crashes + 1);
      else {
        if (stuckLoad) prior.stuckLoads = Math.min(MAX_COUNT, prior.stuckLoads + 1);
        else prior.stuckStarts = Math.min(MAX_COUNT, prior.stuckStarts + 1);
        prior.lastPhase = previous.phase;
        prior.lastWaitMs = Math.min(MAX_WAIT_MS, Math.max(0, Math.round((now - (previous.since as number)) / 100) * 100));
      }
      writePrior(prior);
    }
  }
  phase = null;
  setBootPhase('boot', now);
}

/** Move this visit to a later phase. Cheap to call repeatedly: writes only when the phase changes. */
export function setBootPhase(next: BootPhase, now: number = Date.now()) {
  if (phase === next) return;
  phase = next;
  localSet(BOOT_KEY, JSON.stringify({ phase: next, since: now } satisfies BootState));
}

/** Take the counts for the game starting now (they then belong to its record) and clear them. Null when none. */
export function takePriorLoads(): PriorLoads | null {
  const prior = readPrior();
  if (!prior.stuckLoads && !prior.stuckStarts && !prior.crashes) return null;
  safeRemoveItem('local', PRIOR_KEY);
  return prior;
}

export const currentBootPhase = () => phase;
