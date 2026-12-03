// The user's turn-203 save (8.9.2, 2026-10-17: "This view is too scrunched at this point... I can't scroll or see anything"):
// Modern era scored, Sparta's side leading, 8 empires, a city under siege. A gzipped copy of the save in
// ~/LegatumRuns/bug-saves is committed beside this file; specs load it as the autosave, so nothing here writes a save.
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import type { Page } from '@playwright/test';
import { expect } from './fixtures';

const save = () => gunzipSync(readFileSync(fileURLToPath(new URL('./saves/p892-race-panel-t203.current.legatum.gz', import.meta.url)))).toString('utf8');

/** Continue from the late-game save (turn 203). */
export async function openLateRace(page: Page) {
  await page.addInitScript((save) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', save);
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, save());
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('203', { timeout: 90_000 });
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  await page.mouse.move(4, 300);
  await page.waitForTimeout(600);
}
