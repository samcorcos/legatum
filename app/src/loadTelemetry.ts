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
 * How far a visit got. `title` and `playing` are places a player may stop on purpose; a visit that ends at `boot` or
 * `engine` never reached the title screen, and one that ends at `starting` never saw its map. A start that fails
 * with a message goes back to `title` (the player was told), and the crash card writes `crashed`.
 */
export type BootPhase = 'boot' | 'engine' | 'title' | 'starting' | 'playing' | 'crashed';

/** Counts of earlier visits on this device, carried into an uploaded game. */
export interface PriorLoads {
  /** Visits that closed before the title screen appeared. */
  stuckLoads: number;
  /** Game starts or save loads that closed before the map was drawn. */
  stuckStarts: number;
  /** Visits that showed the crash card. */
  crashes: number;
  /** The phase the most recent unfinished visit stopped in. */
  lastPhase?: BootPhase;
}

/**
 * Each open tab is a visit with its own entry, so a second tab never counts the first one as stuck. A visit's
 * `beat` is refreshed while it is open; one whose beat stopped (the tab closed or was killed) is judged by the next
 * visit to boot and removed.
 */
export const BOOT_KEY = 'legatum.boot.v2';
const PENDING_KEY = 'legatum.bootPrior.v2';
const GAMES_KEY = 'legatum.bootPriorGames.v1';
/** Global the crash card reads to mark this visit (ui/CrashScreen.tsx imports nothing from the app). */
export const VISIT_GLOBAL = '__legatumVisit';
/** Global function the crash card calls to end this visit as crashed. */
export const CRASHED_GLOBAL = '__legatumBootCrashed';
/**
 * Visits that showed the crash card: id -> when, and whether a later boot has counted it. A crash is final for its
 * visit and is counted once by the very next boot, even an immediate reload (no wait for the beat to stop). Counted
 * entries stay a day so a crashed tab that is still open never writes its old phase back.
 */
export const CRASH_KEY = 'legatum.bootCrashes.v1';
const CRASH_KEEP_MS = 86_400_000;
const BEAT_MS = 5_000;
/** A visit whose beat is older than this is closed. */
const DEAD_MS = 20_000;
/** An unfinished visit older than this is not counted (the device was put away, not stuck). */
const STALE_MS = 7 * 86_400_000;
const MAX_VISITS = 8;
const MAX_GAMES = 20;
const MAX_COUNT = 99;

interface Visit { phase: BootPhase; since: number; beat: number }
type Visits = Record<string, Visit>;
interface Crash { at: number; counted: boolean }
type Crashes = Record<string, Crash>;

let visitId: string | null = null;
let phase: BootPhase | null = null;
let beatTimer: ReturnType<typeof setInterval> | null = null;

const readJson = <T,>(key: string): T | null => {
  try { const raw = localGet(key); return raw ? JSON.parse(raw) as T : null; } catch { return null; }
};

const isPhase = (x: unknown): x is BootPhase =>
  x === 'boot' || x === 'engine' || x === 'title' || x === 'starting' || x === 'playing' || x === 'crashed';

const count = (x: unknown) => (Number.isInteger(x) && (x as number) >= 0 ? Math.min(MAX_COUNT, x as number) : 0);

function cleanPrior(raw: unknown): PriorLoads {
  const r = (raw && typeof raw === 'object' ? raw : {}) as Partial<PriorLoads>;
  const out: PriorLoads = { stuckLoads: count(r.stuckLoads), stuckStarts: count(r.stuckStarts), crashes: count(r.crashes) };
  if (isPhase(r.lastPhase)) out.lastPhase = r.lastPhase;
  return out;
}

const hasCounts = (p: PriorLoads) => p.stuckLoads + p.stuckStarts + p.crashes > 0;

function readVisits(): Visits {
  const raw = readJson<Record<string, Partial<Visit>>>(BOOT_KEY);
  const out: Visits = {};
  if (!raw || typeof raw !== 'object') return out;
  for (const [id, v] of Object.entries(raw)) {
    if (VISIT_ID.test(id) && v && isPhase(v.phase) && Number.isFinite(v.since) && Number.isFinite(v.beat)) {
      out[id] = { phase: v.phase, since: v.since as number, beat: v.beat as number };
    }
  }
  return out;
}

const VISIT_ID = /^[0-9a-z]{1,16}$/;

function readCrashes(): Crashes {
  const raw = readJson<Record<string, Partial<Crash>>>(CRASH_KEY);
  const out: Crashes = {};
  if (!raw || typeof raw !== 'object') return out;
  for (const [id, c] of Object.entries(raw)) {
    if (VISIT_ID.test(id) && c && Number.isFinite(c.at)) out[id] = { at: c.at as number, counted: c.counted === true };
  }
  return out;
}

function stopBeat() {
  if (beatTimer !== null) clearInterval(beatTimer);
  beatTimer = null;
}

function writeVisit(now: number) {
  if (!visitId || !phase) return;
  // The crash card may have marked this visit without going through markCrashed: the crash is final.
  if (phase !== 'crashed' && readCrashes()[visitId]) { phase = 'crashed'; stopBeat(); }
  const visits = readVisits();
  const mine = visits[visitId];
  visits[visitId] = { phase, since: mine && mine.phase === phase ? mine.since : now, beat: now };
  const kept = Object.entries(visits).sort((a, b) => b[1].beat - a[1].beat).slice(0, MAX_VISITS);
  localSet(BOOT_KEY, JSON.stringify(Object.fromEntries(kept)));
}

/**
 * Call once, first thing on page load: count every earlier visit that closed while loading or starting a game, or
 * at the crash card, then register this visit as booting. `now` is wall-clock ms.
 */
export function startBootTracking(now: number = Date.now()) {
  const visits = readVisits();
  const crashes = readCrashes();
  const pending = cleanPrior(readJson(PENDING_KEY));
  let changed = false;
  for (const [id, c] of Object.entries(crashes)) {
    delete visits[id]; // judged by its crash, never as an unfinished load
    if (now - c.at >= CRASH_KEEP_MS) { delete crashes[id]; continue; }
    if (c.counted) continue;
    c.counted = true;
    pending.crashes = Math.min(MAX_COUNT, pending.crashes + 1);
    changed = true;
  }
  for (const [id, v] of Object.entries(visits)) {
    if (now - v.beat < DEAD_MS) continue; // another tab, still open
    delete visits[id];
    if (now - v.beat >= STALE_MS) continue;
    if (v.phase === 'boot' || v.phase === 'engine') pending.stuckLoads = Math.min(MAX_COUNT, pending.stuckLoads + 1);
    else if (v.phase === 'starting') pending.stuckStarts = Math.min(MAX_COUNT, pending.stuckStarts + 1);
    else continue;
    pending.lastPhase = v.phase;
    changed = true;
  }
  if (changed) localSet(PENDING_KEY, JSON.stringify(pending));
  localSet(CRASH_KEY, JSON.stringify(crashes));
  localSet(BOOT_KEY, JSON.stringify(visits));
  visitId = Math.floor(Math.random() * 36 ** 8).toString(36);
  try {
    (globalThis as Record<string, unknown>)[VISIT_GLOBAL] = visitId;
    (globalThis as Record<string, unknown>)[CRASHED_GLOBAL] = () => markBootCrashed();
  } catch { /* frozen global */ }
  phase = 'boot';
  writeVisit(now);
  if (beatTimer === null && typeof setInterval === 'function') {
    beatTimer = setInterval(() => { if (phase !== 'crashed') writeVisit(Date.now()); }, BEAT_MS);
  }
}

/** The crash card is showing: end this visit as crashed (final; no later phase or beat overwrites it). */
export function markBootCrashed(now: number = Date.now()) {
  if (!visitId || phase === null) return;
  stopBeat();
  const crashes = readCrashes();
  if (!crashes[visitId]) crashes[visitId] = { at: now, counted: false };
  localSet(CRASH_KEY, JSON.stringify(crashes));
  phase = 'crashed';
  writeVisit(now);
}

/** Move this visit to another phase. Cheap to call repeatedly: writes only when the phase changes. */
export function setBootPhase(next: BootPhase, now: number = Date.now()) {
  if (phase === next || phase === null || phase === 'crashed') return;
  phase = next;
  writeVisit(now);
}

/**
 * The counts that belong to the uploaded game `gameId`. The first game uploaded after unfinished visits takes the
 * pending counts and keeps them in every later checkpoint, in this visit or after a resume, so a replaced record
 * never loses them. Null when the game has none.
 */
export function priorLoadsFor(gameId: string): PriorLoads | null {
  const games = readJson<[string, unknown][]>(GAMES_KEY);
  const list = Array.isArray(games) ? games.filter((g) => Array.isArray(g) && typeof g[0] === 'string') : [];
  const found = list.find(([id]) => id === gameId);
  if (found) { const p = cleanPrior(found[1]); return hasCounts(p) ? p : null; }
  const pending = cleanPrior(readJson(PENDING_KEY));
  if (!hasCounts(pending)) return null;
  const written = localSet(GAMES_KEY, JSON.stringify([...list, [gameId, pending]].slice(-MAX_GAMES)));
  if (written.ok) safeRemoveItem('local', PENDING_KEY);
  return pending;
}

export const currentBootPhase = () => phase;

/** Tests only: forget this visit. */
export function resetBootTrackingForTests() {
  stopBeat();
  visitId = null; phase = null;
  try { delete (globalThis as Record<string, unknown>)[CRASHED_GLOBAL]; } catch { /* frozen global */ }
}
