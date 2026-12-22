// End-to-end tour for Blitz mode (#2235): lobby (with Blitz Victory card row icons),
// turn 1, turn 26 with the race popover/page open, a turn-10 Age card, the finished end screen
// after a loss and One more turn, at 1000×600, 1440×900, 390×664 and 320×568.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import type { Page } from '@playwright/test';
import { Game, initSync } from '../src/wasm-pkg/legatum.js';
import { RULES } from '../src/data';
import { buildSetup, newLobby, setBlitz } from '../src/lobby';
import { test, expect } from './fixtures';

const SHOTS = process.env.LEGATUM_SHOTS;
const shot = async (page: Page, name: string) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}.png` }); };

const VIEWPORTS = [
  { name: '1000x600', width: 1000, height: 600, phone: false },
  { name: '1440x900', width: 1440, height: 900, phone: false },
  { name: '390x664', width: 390, height: 664, phone: true },
  { name: '320x568', width: 320, height: 568, phone: true },
] as const;

const LAST = RULES.blitz.turnLimit;
const LATE = LAST - 4;
let lateSave = '';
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
  await page.addInitScript((save) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', save);
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, saveJson);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.locator('.loading-screen')).toHaveCount(0, { timeout: 90_000 });
}

/** The whole phone top row stays on the screen. */
async function topRowFits(page: Page, width: number) {
  const right = await page.locator('.m-top > *').evaluateAll((els) => els.map((e) => e.getBoundingClientRect()).filter((r) => r.width > 0).map((r) => r.right));
  expect(Math.max(...right)).toBeLessThanOrEqual(width);
}

test.beforeAll(() => {
  initSync({ module: readFileSync(resolve(process.cwd(), 'src/wasm-pkg/legatum_bg.wasm')) });
  const lobby = setBlitz(newLobby('solo', '42'), true);
  // Easy AIs keep the deterministic tour fast and reproducible.
  lobby.slots = lobby.slots.map((s) => (s.kind === 'ai' ? { ...s, level: 'Easy' } : s));
  const setup = buildSetup(lobby);
  const g = new Game(JSON.stringify(setup));
  while (g.turn() < LATE) g.end_turn('{"0":[]}');
  lateSave = wrapSave(g.save(), g.turn());
  while (g.turn() <= LAST) {
    const res = JSON.parse(g.end_turn('{"0":[]}')) as { finished?: boolean };
    if (res.finished) break;
  }
  endSave = wrapSave(g.save(), g.turn());
});

for (const vp of VIEWPORTS) {
  test.describe(`Blitz tour at ${vp.name}`, () => {
    test.use({ viewport: { width: vp.width, height: vp.height }, hasTouch: vp.phone, isMobile: vp.phone });

    test('lobby and turn 1', async ({ page }) => {
      test.setTimeout(120_000);
      await page.addInitScript(() => {
        if (!location.protocol.startsWith('http')) return;
        localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
      });
      await page.goto('/?client=wasm');
      await page.getByRole('button', { name: vp.phone ? 'New game' : 'Single Player' }).click();

      if (vp.phone) {
        await page.getByRole('radio', { name: /^Blitz/ }).click();
        await page.getByTestId('setup-how-blitz').click();
        await expect(page.locator('.m-hint').first()).toContainText('rival city');
        await shot(page, `blitz-lobby-${vp.name}`);
        await page.getByRole('button', { name: /Start game/i }).click();
        await expect(page.locator('.loading-screen')).toHaveCount(0, { timeout: 90_000 });
        await expect(page.locator('.m-race')).toBeVisible({ timeout: 30_000 });
        await expect(page.getByRole('img', { name: `Turn 1 of ${LAST}` })).toBeVisible();
      } else {
        await page.getByRole('radio', { name: 'Blitz' }).click();
        await expect(page.locator('.lobby-blitz-row')).toHaveCount(3);
        await expect(page.locator('.lobby-blitz-icon')).toHaveCount(3);
        await shot(page, `blitz-lobby-${vp.name}`);
        await page.getByRole('button', { name: /Start game/i }).click();
        await expect(page.locator('.loading-screen')).toHaveCount(0, { timeout: 90_000 });
        await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 30_000 });
        await expect(page.getByRole('region', { name: 'Victory race' })).toBeVisible();
      }
      await shot(page, `blitz-turn1-${vp.name}`);
    });

    test('five turns left, with race open', async ({ page }) => {
      test.setTimeout(120_000);
      await openSave(page, lateSave);

      if (vp.phone) {
        await expect(page.getByRole('img', { name: `Turn ${LATE} of ${LAST}` })).toBeVisible({ timeout: 30_000 });
        await topRowFits(page, vp.width);
        await page.locator('.m-race').click();
        const race = page.getByTestId('race-page');
        await expect(race).toBeVisible();
        await expect(race).toContainText(/VP/);
      } else {
        await expect(page.getByTestId('turn-number')).toHaveText(String(LATE), { timeout: 30_000 });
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
      }
      await shot(page, `blitz-late-race-${vp.name}`);
    });

    test('end screen after a loss, then One more turn', async ({ page }) => {
      test.setTimeout(120_000);
      await openSave(page, endSave);
      const dialog = page.getByRole('dialog', { name: /Victory|Defeat|wins/i });
      await expect(dialog).toBeVisible({ timeout: 30_000 });
      const skip = dialog.getByRole('button', { name: /^Skip/ });
      if (await skip.isVisible().catch(() => false)) await skip.click();
      await expect(dialog).toContainText(/most VP|the tie on|VP first/i, { timeout: 15_000 });
      await shot(page, `blitz-end-${vp.name}`);

      // The report ranks empires by VP.
      await dialog.getByRole('button', { name: /game report/i }).click();
      const numbers = async (cells: string) => (await page.locator(cells).allInnerTexts()).map((t) => Number(t.replace(/\D/g, '')));
      if (vp.phone) {
        await expect(page.getByTestId('report-standings')).toBeVisible();
        const vps = await numbers('[data-testid="report-standings"] .m-gr-vp');
        expect(vps).toEqual([...vps].sort((a, b) => b - a));
        await shot(page, `blitz-report-summary-${vp.name}`);
        await page.locator('[data-part="time"]').click();
        await shot(page, `blitz-report-time-${vp.name}`);
      } else {
        await expect(page.getByTestId('postgame-report')).toBeVisible();
        await shot(page, `blitz-report-race-${vp.name}`);
        await page.locator('[role="tab"][data-tab="stats"]').click();
        await shot(page, `blitz-report-stats-${vp.name}`);
      }
    });

    test('One more turn plays on after a loss', async ({ page }) => {
      test.setTimeout(120_000);
      await openSave(page, endSave);
      const dialog = page.getByRole('dialog', { name: /Victory|Defeat|wins/i });
      await expect(dialog).toBeVisible({ timeout: 30_000 });
      const skip = dialog.getByRole('button', { name: /^Skip/ });
      if (await skip.isVisible().catch(() => false)) await skip.click();
      await dialog.getByRole('button', { name: 'One more turn' }).click();
      await expect(dialog).toHaveCount(0);
      if (vp.phone) {
        await topRowFits(page, vp.width);
      }
      await shot(page, `blitz-playing-on-${vp.name}`);
    });
  });
}
