import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { gunzipSync } from 'node:zlib';
import { expect, type BrowserContext, type Page } from '@playwright/test';

/** What the tests read from a save file. */
export interface SavedGame { client: string; turn: number; game: string; savedAt: string; names: string[] }

export interface SeedStorageOptions {
  /** First-game hints flag (`false` disables them, `true` enables them, an object writes that JSON verbatim, `'keep'` leaves storage untouched). Default: `false`. */
  hints?: boolean | 'keep' | Record<string, unknown>;
  /** Hints marked seen when `hints` is a boolean. Default: `[]`. */
  seenHints?: string[];
  /** Extra localStorage entries to set (string) or remove (null) in the same init script. */
  storage?: Record<string, string | null>;
}

export interface SeedGameOptions extends SeedStorageOptions {
  turn: number;
  names?: string[];
  /** Fixed ISO timestamp; omit to date the save at load time so reloads keep it newest. */
  savedAt?: string;
}

export interface OpenOptions {
  /** Navigation URL (default `'/?client=wasm'`). */
  url?: string;
  /** Expected turn number or pattern in `[data-testid="turn-number"]` (or store turn when `phone: true`), or `false` to skip. */
  waitTurn?: number | RegExp | false;
  /** Timeout in ms for waiting on turn / loading-screen. */
  timeout?: number;
  /** Phone shell mode: taps Continue, waits for `.m-shell`, and reads turn from the store if `waitTurn` is a number. */
  phone?: boolean;
  /** Use `.tap()` on Continue instead of `.click()` (implied by `phone: true`). */
  tap?: boolean;
  /** Wait for `.loading-screen` to detach (default `true`). */
  waitLoaded?: boolean;
  /** Wait for `document.fonts.ready` after loading (default `false`). */
  fonts?: boolean;
}

const savesDir = new URL('./saves/', import.meta.url);
const saveCache = new Map<string, string>();

/** Read (and gunzip if `.gz`) a checked-in save fixture from `app/e2e/saves/`. */
export function readSaveFile(filename: string): string {
  const cached = saveCache.get(filename);
  if (cached !== undefined) return cached;
  const raw = readFileSync(fileURLToPath(new URL(filename, savesDir)));
  const text = filename.endsWith('.gz') ? gunzipSync(raw).toString('utf8') : raw.toString('utf8');
  saveCache.set(filename, text);
  return text;
}

/**
 * The newest autosave, as the game wrote it: the browser database (src/platform/autosaveStore.ts), or the old
 * localStorage slot when the browser has no database. Reads the persisted record; never the store.
 */
export async function newestAutosave(page: Page): Promise<SavedGame | null> {
  const text = await page.evaluate(() => new Promise<string | null>((resolve) => {
    const legacy = () => resolve(localStorage.getItem('legatum.autosave.v1'));
    try {
      const open = indexedDB.open('legatum-autosave-v1', 1);
      open.onupgradeneeded = () => {
        if (!open.result.objectStoreNames.contains('saves')) open.result.createObjectStore('saves', { keyPath: 'id' });
        if (!open.result.objectStoreNames.contains('orders')) open.result.createObjectStore('orders', { keyPath: 'key' });
      };
      open.onerror = legacy;
      open.onsuccess = () => {
        const db = open.result;
        const all = db.transaction('saves', 'readonly').objectStore('saves').getAll();
        all.onerror = () => { db.close(); legacy(); };
        all.onsuccess = () => {
          db.close();
          const plain = (all.result as { text?: string; savedAt: string; turn: number }[]).filter((r) => typeof r.text === 'string')
            .sort((a, b) => Date.parse(b.savedAt) - Date.parse(a.savedAt) || b.turn - a.turn);
          if (plain[0]) resolve(plain[0].text!);
          else legacy();
        };
      };
    } catch {
      legacy();
    }
  }));
  return text ? JSON.parse(text) as SavedGame : null;
}

/** The newest autosave's engine state, parsed. */
export async function newestGameState<T = Record<string, unknown>>(page: Page): Promise<T> {
  const save = await newestAutosave(page);
  if (!save) throw new Error('no autosave yet');
  return JSON.parse(save.game) as T;
}

/** Turn off first-game hints before navigation without seeding a save. */
export async function disableHints(target: Page | BrowserContext, seen: string[] = []) {
  await target.addInitScript((seen) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen }));
  }, seen);
}

/** Opens every page on this game: Continue loads it, and the first-game hints stay off unless overridden. `game` is the engine's own text. */
export async function seedGame(
  target: Page | BrowserContext,
  game: string,
  { turn, names = ['Ada'], hints = false, seenHints = [], savedAt, storage }: SeedGameOptions,
) {
  await target.addInitScript(({ game, turn, names, hints, seenHints, savedAt, storage }) => {
    // Init scripts also run in the first about:blank, where storage access throws.
    if (!location.protocol.startsWith('http')) return;
    // Dated in the page, on every load unless a fixed savedAt is supplied: after a reload this game is the newest save again.
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({
      format: 'legatum-save', version: 1, client: 'wasm', turn, names, savedAt: savedAt ?? new Date().toISOString(), game,
    }));
    if (hints !== 'keep') {
      const value = typeof hints === 'object' ? hints : { enabled: hints, seen: seenHints };
      localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify(value));
    }
    if (storage) {
      for (const [k, v] of Object.entries(storage)) {
        if (v === null) localStorage.removeItem(k);
        else localStorage.setItem(k, v);
      }
    }
  }, { game, turn, names, hints, seenHints, savedAt, storage });
}

/** The same for a whole save file, as the app wrote it. */
export async function seedSave(
  target: Page | BrowserContext,
  save: string,
  { hints = false, seenHints = [], storage }: SeedStorageOptions = {},
) {
  await target.addInitScript(({ save, hints, seenHints, storage }) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', save);
    if (hints !== 'keep') {
      const value = typeof hints === 'object' ? hints : { enabled: hints, seen: seenHints };
      localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify(value));
    }
    if (storage) {
      for (const [k, v] of Object.entries(storage)) {
        if (v === null) localStorage.removeItem(k);
        else localStorage.setItem(k, v);
      }
    }
  }, { save, hints, seenHints, storage });
}

async function continueSeeded(
  page: Page,
  { url = '/?client=wasm', waitTurn, timeout, phone = false, tap = phone, waitLoaded = true, fonts = false }: OpenOptions,
) {
  await page.goto(url);
  const btn = page.getByRole('button', { name: /^Continue/ });
  if (tap) await btn.tap(); else await btn.click();
  const waitOpt = timeout !== undefined ? { timeout } : (phone ? { timeout: 90_000 } : undefined);
  if (phone) await expect(page.locator('.m-shell')).toBeAttached(waitOpt);
  if (waitTurn !== false && waitTurn !== undefined) {
    if (phone && typeof waitTurn === 'number') {
      await expect.poll(() => page.evaluate(() => {
        const s = (window as unknown as { legatum?: { getState(): { seat: number; views?: { turn: number }[] } } }).legatum?.getState();
        return s?.views?.[s.seat]?.turn ?? null;
      }), waitOpt).toBe(waitTurn);
    } else {
      await expect(page.getByTestId('turn-number')).toHaveText(typeof waitTurn === 'number' ? String(waitTurn) : waitTurn, waitOpt);
    }
  }
  if (waitLoaded) await expect(page.locator('.loading-screen')).toHaveCount(0, waitOpt);
  if (fonts) await page.evaluate(() => document.fonts.ready.then(() => undefined));
}

/** Seed an engine state as the autosave, navigate to the app, click Continue, and wait until the turn loads. */
export async function openGame(page: Page, game: string, opts: SeedGameOptions & OpenOptions) {
  await seedGame(page, game, opts);
  await continueSeeded(page, { ...opts, waitTurn: opts.waitTurn === undefined ? opts.turn : opts.waitTurn });
}

/** Seed a whole save JSON string as the autosave, navigate to the app, and click Continue. */
export async function openSave(page: Page, save: string, opts: SeedStorageOptions & OpenOptions = {}) {
  await seedSave(page, save, opts);
  await continueSeeded(page, opts);
}

/** Read a save file from `app/e2e/saves/`, seed it as the autosave, navigate, and click Continue. */
export async function openSaveFile(page: Page, filename: string, opts: SeedStorageOptions & OpenOptions = {}) {
  await openSave(page, readSaveFile(filename), opts);
}
