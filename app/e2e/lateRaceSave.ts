// The user's turn-203 save (8.9.2, 2026-10-17: "This view is too scrunched at this point... I can't scroll or see anything"):
// Modern era scored, Sparta's side leading, 8 empires, a city under siege. A gzipped copy of the save in
// ~/LegatumRuns/bug-saves is committed beside this file; specs load it as the autosave, so nothing here writes a save.
import type { Page } from '@playwright/test';
import { openSaveFile } from './autosave';

/** Continue from the late-game save (turn 203). */
export async function openLateRace(page: Page) {
  await openSaveFile(page, 'p892-race-panel-t203.current.legatum.gz', { waitTurn: 203, timeout: 90_000 });
  await page.mouse.move(4, 300);
  await page.waitForTimeout(600);
}
