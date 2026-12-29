// The phone shell's menu (docs/design/phone-native/02-spec.md, section 13; issue 2047): the menu medallion opens a
// sheet over a dimmed map, never the desktop popover. Your people and the turn at its head, one 44 px or taller row per
// place to go, no filled button, and it takes the one bottom surface: whatever was selected is put away.
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { setMapSeed } from './mapSeed';
import type { GameWindow } from './tour/helpers';

const SIZES = [{ width: 390, height: 664 }, { width: 320, height: 568 }] as const;
const turn = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views?.[s.seat]?.turn ?? 0; });

async function startTurnOne(page: Page) {
  await page.addInitScript(() => localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] })));
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^(Single Player|New game)/ }).tap();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 60_000 });
  await expect.poll(() => turn(page)).toBe(1);
}

test.describe.configure({ mode: 'parallel' });
for (const size of SIZES) test.describe(`Menu sheet at ${size.width}×${size.height}`, () => {
  test.use({ viewport: size, hasTouch: true, isMobile: true });

  test('the menu medallion opens a sheet of rows that takes the bottom surface, and its rows open what they name', async ({ page }) => {
    test.setTimeout(150_000);
    await startTurnOne(page);
    // The new game opens on the capital's tray; the menu must put it away rather than stack on it.
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    const capital = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat]!.cities[0]!.id; });
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }), capital);
    await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'city');

    await page.getByTestId('menu-medallion').tap();
    const sheet = page.getByTestId('menu-sheet');
    await expect(sheet).toBeVisible();
    // No desktop popover, no selection left behind it: one bottom surface.
    await expect(page.locator('.menu-pop')).toHaveCount(0);
    await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'menu');
    expect(await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().selection)).toBeNull();
    await expect(page.locator('.m-tray, .m-turn')).toHaveCount(0);

    // Head: your people, the turn and year, how the game is kept.
    await expect(sheet.locator('h2')).not.toBeEmpty();
    await expect(sheet).toContainText(/Turn 1 · /);
    await expect(sheet.getByTestId('menu-kept')).toHaveText(/^Saved/);
    // The spec's rows (turn 1 has no earlier turn to load), then End game, and Exit to title last.
    for (const id of ['menu-settings', 'menu-guide', 'menu-cities', 'menu-save', 'menu-more', 'menu-end', 'menu-exit']) await expect(sheet.getByTestId(id)).toBeVisible();
    await expect(sheet.getByTestId('menu-earlier')).toHaveCount(0);
    await expect(sheet.locator('.m-rows .m-row').last()).toHaveAttribute('data-testid', 'menu-exit');
    // Nothing in the menu is the next action: no filled button, no tracked capitals.
    await expect(sheet.locator('.m-btn.pri, [data-primary-action]')).toHaveCount(0);
    expect(await sheet.evaluate((el) => [...el.querySelectorAll('*')].filter((e) => getComputedStyle(e).textTransform === 'uppercase').length)).toBe(0);

    // More opens in place: Load from file and the game history are still one tap away.
    await sheet.getByTestId('menu-more').tap();
    await expect(sheet.getByTestId('menu-load')).toBeVisible();
    await expect(sheet.getByTestId('menu-history')).toBeVisible();
    // Every row is a 44 px or taller tap target, and nothing spills sideways.
    const rows = sheet.locator('.m-row');
    for (let i = 0; i < await rows.count(); i++) expect((await rows.nth(i).boundingBox())!.height).toBeGreaterThanOrEqual(44);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    expect(await sheet.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);

    // Settings puts the sheet away and opens the Settings page (mobile/pages/SettingsPage.tsx).
    await sheet.getByTestId('menu-settings').tap();
    await expect(sheet).toHaveCount(0);
    const settings = page.locator('dialog[data-testid="settings-page"][open]');
    await expect(settings).toBeVisible();
    await settings.getByRole('button', { name: 'Close settings' }).tap();
    await expect(settings).toHaveCount(0);
    await expect(page.locator('.m-turn')).toBeVisible();

    // Cities opens the cities list.
    await page.getByTestId('menu-medallion').tap();
    await sheet.getByTestId('menu-cities').tap();
    await expect(sheet).toHaveCount(0);
    await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().citiesOpen)).toBe(true);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ citiesOpen: false }));

    // The × closes it, and so does a tap on the dim; the command cluster comes back.
    await page.getByTestId('menu-medallion').tap();
    await sheet.getByRole('button', { name: 'Close menu' }).tap();
    await expect(sheet).toHaveCount(0);
    await expect(page.locator('.m-turn')).toBeVisible();
    await page.getByTestId('menu-medallion').tap();
    await expect(sheet).toBeVisible();
    // Just above the sheet: the top row stands over the dim since #2150 (one tap reaches the race pill or a medallion).
    await page.locator('.m-dim').tap({ position: { x: size.width / 2, y: (await sheet.boundingBox())!.y - 12 } });
    await expect(sheet).toHaveCount(0);
  });

  test('Load from file asks before it replaces the game', async ({ page }) => {
    test.setTimeout(150_000);
    await startTurnOne(page);
    const game = await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().client!.save());
    const file = { format: 'legatum-save', version: 1, client: 'wasm', savedAt: new Date().toISOString(), turn: 1, names: ['Ada'], game };
    const pick = async () => {
      await page.getByTestId('menu-medallion').tap();
      await page.getByTestId('menu-more').tap();
      const chooser = page.waitForEvent('filechooser');
      await page.getByTestId('menu-load').tap();
      await (await chooser).setFiles({ name: 'game.legatum', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(file)) });
    };
    const question = page.getByTestId('replace-game');
    const sameClient = () => page.evaluate(() => { const w = window as unknown as GameWindow & { before?: unknown }; return w.before === w.legatum.getState().client; });
    await page.evaluate(() => { const w = window as unknown as GameWindow & { before?: unknown }; w.before = w.legatum.getState().client; });

    await pick();
    await expect(question).toContainText('Replace this game?');
    // The whole question fits the screen once it has slid in.
    await expect.poll(async () => {
      const box = (await question.boundingBox())!;
      return box.x >= 0 && box.y >= 0 && box.x + box.width <= size.width && box.y + box.height <= size.height;
    }).toBe(true);
    await question.getByRole('button', { name: 'Go back' }).tap();
    await expect(question).toHaveCount(0);
    expect(await sameClient()).toBe(true);

    await pick();
    await question.getByRole('button', { name: 'Load the file' }).tap();
    await expect(question).toHaveCount(0);
    await expect.poll(sameClient).toBe(false);
    await expect.poll(() => turn(page)).toBe(1);
  });
});
