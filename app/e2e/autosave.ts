import type { BrowserContext, Page } from '@playwright/test';

/** What the tests read from a save file. */
export interface SavedGame { client: string; turn: number; game: string; savedAt: string; names: string[] }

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

/** Opens every page on this game: Continue loads it, and the first-game hints stay off. `game` is the engine's own text. */
export async function seedGame(target: Page | BrowserContext, game: string, { turn, names = ['Ada'] }: { turn: number; names?: string[] }) {
  await target.addInitScript(({ game, turn, names }) => {
    // Init scripts also run in the first about:blank, where storage access throws.
    if (!location.protocol.startsWith('http')) return;
    // Dated in the page, on every load: after a reload this game is the newest save again.
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn, names, savedAt: new Date().toISOString(), game }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, { game, turn, names });
}

/** The same for a whole save file, as the app wrote it. */
export async function seedSave(target: Page | BrowserContext, save: string) {
  await target.addInitScript((save) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', save);
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, save);
}
