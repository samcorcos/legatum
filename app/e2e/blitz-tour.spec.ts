// End-to-end tour for Blitz mode (#2235): lobby (with Blitz Victory card row icons),
// turn 1, turn 36 with the race popover open, and the finished end screen at
// 1000×600 and 1440×900.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import type { Page } from '@playwright/test';
import { Game, initSync } from '../src/wasm-pkg/legatum.js';
import { buildSetup, newLobby, setBlitz } from '../src/lobby';
import { loadWasmModule } from '../src/wasmClient';
import { test, expect } from './fixtures';
import { seedSave } from './autosave';

const SHOTS = process.env.LEGATUM_SHOTS;
const shot = async (page: Page, name: string) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}.png` }); };

const VIEWPORTS = [
  { name: '1000x600', width: 1000, height: 600 },
  { name: '1440x900', width: 1440, height: 900 },
] as const;

let turn36Save = '';
let endSave = '';

function wrapSave(game: string, turn: number): string {
  return JSON.stringify({
    format: 'legatum-save',
    version: 1,
    client: 'wasm',
    turn,
    names: ['Player 1'],
    savedAt: new Date().toISOString(),
    game,
  });
}

async function openSave(page: Page, saveJson: string) {
  await seedSave(page, saveJson);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.locator('.loading-screen')).toHaveCount(0, { timeout: 90_000 });
}

test.beforeAll(async () => {
  initSync({ module: readFileSync(resolve(process.cwd(), 'src/wasm-pkg/legatum_bg.wasm')) });
  await loadWasmModule();
  const lobby = setBlitz(newLobby('solo', '42'), true);
  // Easy AIs keep the deterministic tour fast and reproducible.
  lobby.slots = lobby.slots.map((s) => (s.kind === 'ai' ? { ...s, level: 'Easy' } : s));
  const setup = buildSetup(lobby);
  const g = new Game(JSON.stringify(setup));
  while (g.turn() < 36) g.end_turn('{"0":[]}');
  turn36Save = wrapSave(g.save(), g.turn());
  while (g.turn() <= 40) {
    const res = JSON.parse(g.end_turn('{"0":[]}')) as { finished?: boolean };
    if (res.finished) break;
  }
  endSave = wrapSave(g.save(), g.turn());
});

for (const vp of VIEWPORTS) {
  test.describe(`Blitz tour at ${vp.name}`, () => {
    test.use({ viewport: { width: vp.width, height: vp.height } });

    test('lobby and turn 1', async ({ page }) => {
      test.setTimeout(120_000);
      await page.addInitScript(() => {
        if (!location.protocol.startsWith('http')) return;
        localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
      });
      await page.goto('/?client=wasm');
      await page.getByRole('button', { name: 'Single Player' }).click();

      await page.getByRole('radio', { name: 'Blitz' }).click();
      await expect(page.locator('.lobby-blitz-row')).toHaveCount(2);
      await expect(page.locator('.lobby-blitz-icon')).toHaveCount(2);
      await shot(page, `blitz-lobby-${vp.name}`);
      await page.getByRole('button', { name: /Start game/i }).click();
      await expect(page.locator('.loading-screen')).toHaveCount(0, { timeout: 90_000 });
      await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 30_000 });
      await expect(page.getByRole('region', { name: 'Victory race' })).toBeVisible();
      await shot(page, `blitz-turn1-${vp.name}`);
    });

    test('turn 36 with race open', async ({ page }) => {
      test.setTimeout(120_000);
      await openSave(page, turn36Save);

      await expect(page.getByTestId('turn-number')).toHaveText('36', { timeout: 30_000 });
      // Dismiss any turn-start alertdialog (e.g. Athens free-tech gift) once mounted.
      const alert = page.locator('[role="alertdialog"]');
      await alert.first().waitFor({ state: 'visible', timeout: 1_500 }).catch(() => {});
      for (let i = 0; i < 3 && (await alert.first().isVisible().catch(() => false)); i++) {
        await page.keyboard.press('Escape');
        await alert.first().waitFor({ state: 'hidden', timeout: 2_000 }).catch(() => {});
      }
      await page.getByRole('button', { name: /Toggle Rivals ledger/ }).first().click();
      const pop = page.getByTestId('leader-ribbon-popover');
      await expect(pop).toBeVisible();
      const footer = pop.locator('.vp-foot');
      if (await footer.count()) {
        const popBox = await pop.boundingBox();
        const footBox = await footer.boundingBox();
        expect(popBox && footBox && footBox.y + footBox.height <= popBox.y + popBox.height + 1).toBe(true);
      }
      await shot(page, `blitz-t36-race-${vp.name}`);
    });

    test('end screen', async ({ page }) => {
      test.setTimeout(120_000);
      await openSave(page, endSave);
      const dialog = page.getByRole('dialog', { name: /Victory|Defeat|wins/i });
      await expect(dialog).toBeVisible({ timeout: 30_000 });
      const skip = dialog.getByRole('button', { name: /^Skip/ });
      if (await skip.isVisible().catch(() => false)) await skip.click();
      await expect(dialog).toContainText(/highest score after turn 40/i, { timeout: 15_000 });
      await shot(page, `blitz-end-${vp.name}`);

      // The report ranks empires by the score that decided the game, and draws no VP target.
      await dialog.getByRole('button', { name: /game report/i }).click();
      const numbers = async (cells: string) => (await page.locator(cells).allInnerTexts()).map((t) => Number(t.replace(/\D/g, '')));
      await expect(page.getByTestId('postgame-report')).toBeVisible();
      await expect(page.locator('.hc-target')).toHaveCount(0);
      const chart = page.getByRole('img', { name: 'Score of every empire over the game' });
      await shot(page, `blitz-report-race-${vp.name}`);
      const box = (await chart.boundingBox())!;
      await page.mouse.move(box.x + box.width * 0.55, box.y + box.height * 0.4);
      await expect(page.locator('.hc-readout-unit')).toHaveText('Score');
      await shot(page, `blitz-report-race-hover-${vp.name}`);
      // At the last turn the chart says each empire's final score, as the legend does.
      await chart.press('End');
      expect((await numbers('.hc-readout-row b')).sort((a, b) => b - a)).toEqual((await numbers('.pg-legend .pg-key b')).sort((a, b) => b - a));
      await page.locator('[role="tab"][data-tab="stats"]').click();
      await expect(page.locator('.pg-table thead')).toContainText('Score');
      const scores = await numbers('.pg-table tbody td:nth-of-type(1)');
      expect(scores[0]).toBeGreaterThan(100);
      expect(scores).toEqual([...scores].sort((a, b) => b - a));
      await shot(page, `blitz-report-stats-${vp.name}`);
    });
  });
}
