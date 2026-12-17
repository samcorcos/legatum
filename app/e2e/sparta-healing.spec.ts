import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { promotionFixture } from '../src/test/promotionFixture';

type GameWindow = Window & { legatum: typeof useGame; legatumMap: { toScreen(hex: Hex): { x: number; y: number } } };
const setup = promotionFixture();
setup.fixture.players[0].faction = 'Sparta';
setup.fixture.units.find((unit) => unit.id === setup.pikeman)!.hp = 40;
// A wounded enemy, so the attack is a certain lone kill and the card draws the exact heal (#2113 review).
setup.fixture.units.find((unit) => unit.id === setup.enemy)!.hp = 15;

async function select(page: Page, id: number) {
  await page.evaluate((id) => {
    const s = (window as unknown as GameWindow).legatum.getState(), view = s.views![s.seat];
    s.select({ kind: 'unit', id });
    s.jumpTo(view.units.find((u) => u.id === id)!.pos);
  }, id);
}

async function hexPoint(page: Page, id: number) {
  await expect.poll(() => page.evaluate((id) => {
    const s = (window as unknown as GameWindow).legatum.getState(), view = s.views![s.seat];
    const p = (window as unknown as GameWindow).legatumMap.toScreen(view.units.find((u) => u.id === id)!.pos);
    const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
    // Focus keeps the selected unit clear of panels, so it need not be at the canvas center.
    return Math.max(0, -p.x, p.x - b.width, -p.y, p.y - b.height);
  }, id)).toBe(0);
  return page.evaluate((id) => {
    const s = (window as unknown as GameWindow).legatum.getState(), view = s.views![s.seat];
    const p = (window as unknown as GameWindow).legatumMap.toScreen(view.units.find((u) => u.id === id)!.pos);
    const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
    return { x: p.x + b.left, y: p.y + b.top };
  }, id);
}

// The other side (#2098): your wounded Pikeman attacks a Spartan Hoplite, whose counterattack destroys it, so the Hoplite heals.
const victim = promotionFixture();
victim.fixture.players[1].faction = 'Sparta';
victim.fixture.units.find((unit) => unit.id === victim.pikeman)!.hp = 5;

async function boot(page: Page, fixture: typeof setup.fixture, mobile = false) {
  await page.addInitScript((game) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({
      format: 'legatum-save', version: 1, client: 'wasm', turn: 2,
      names: ['Explorer'], savedAt: new Date().toISOString(), game,
    }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, coreFixture(fixture));
  await page.goto(mobile ? '/?client=wasm&mobile=1' : '/?client=wasm');
  if (mobile) {
    await page.getByRole('button', { name: /^Continue/ }).tap();
    await expect(page.locator('.m-shell')).toBeAttached({ timeout: 90_000 });
    await expect(page.locator('.loading-screen')).toHaveCount(0);
  } else {
    await page.getByRole('button', { name: /^Continue/ }).click();
    await expect(page.getByTestId('turn-number')).toHaveText('2');
  }
}

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`Sparta Fortify heals at the normal rate and shows kill healing at ${size.width}x${size.height}`, async ({ page }, testInfo) => {
    await boot(page, setup.fixture);
    await page.setViewportSize(size);
    await select(page, setup.pikeman);
    const heal = page.locator('.unit-panel button.act', { hasText: /^Fortify/ });
    await expect(heal).toBeVisible();
    await expect(heal).toBeEnabled();
    await expect(page.locator('.unit-panel .act-reason', { hasText: 'No healing' })).toHaveCount(0);
    await expect(page.locator('.unit-panel .up-hints')).toContainText('heal up to 10 health');
    await page.screenshot({ path: testInfo.outputPath(`sparta-heal-${size.width}x${size.height}.png`), animations: 'disabled' });

    await page.mouse.move(5, size.height / 2);
    const at = await hexPoint(page, setup.enemy);
    await page.mouse.move(at.x, at.y);
    const card = page.locator('.forecast');
    await expect(card).toBeVisible();
    // The certain lone kill draws the heal on your own bar and in the headline, visible on the short laptop screen too
    // (toBeVisible: toContainText also reads text a short-screen rule hides; #2113 review).
    await expect(card.getByTestId('forecast-attacker-hp')).toBeVisible();
    await expect(card.getByTestId('forecast-attacker-hp')).toHaveText('Health 40 → 27 → 100');
    const outcome = card.getByTestId('forecast-outcome');
    await expect(outcome).toBeVisible();
    await expect(outcome).toHaveText('▲ Your Pikeman loses 13 health, then heals to full for the kill.');
    await expect(outcome).not.toContainText('You take more damage');
    await page.screenshot({ path: testInfo.outputPath(`sparta-forecast-${size.width}x${size.height}.png`), animations: 'disabled' });

    // Pressing F (the map hover is off the enemy now) queues Fortify, which heals at the normal rate.
    await page.mouse.move(5, size.height / 2);
    await select(page, setup.pikeman);
    await page.keyboard.press('f');
    await expect.poll(() => page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      return s.orders[s.seat].filter((o) => o.type === 'SleepUnit').length;
    })).toBe(1);
  });
}

// The phone's forecast strip is its own model (forecastStrip): it shows the heal the same way, on both sides (#2113 review).
test.describe('Sparta kill heal on the phone forecast strip at 390x664', () => {
  test.use({ viewport: { width: 390, height: 664 }, hasTouch: true, isMobile: true });

  async function strip(page: Page, game: typeof setup, name: string, testInfo: { outputPath(name: string): string }) {
    await boot(page, game.fixture, true);
    await select(page, game.pikeman);
    // A unit with a perk waiting opens on its promotion tray: put the choice off for the turn.
    const promo = page.getByTestId('promo-tray-close');
    if (await promo.isVisible()) await promo.tap();
    const at = await hexPoint(page, game.enemy);
    await page.touchscreen.tap(at.x, at.y);
    const tray = page.getByTestId('forecast-strip');
    await expect(tray).toBeVisible();
    await page.screenshot({ path: testInfo.outputPath(`sparta-strip-${name}-390x664.png`), animations: 'disabled' });
    return tray;
  }

  test('your Spartan that kills alone ends on 100 in the strip', async ({ page }, testInfo) => {
    const tray = await strip(page, setup, 'own', testInfo);
    const you = tray.getByTestId('strip-you-hp');
    await expect(you).toBeVisible();
    await expect(you.locator('.m-num')).toHaveText('40 → 27 → 100');
    // No loss figure after a heal: the chain already shows it (#2174).
    await expect(you.locator('.m-neg')).toHaveCount(0);
    // The strip says why health jumps to 100 (#2160).
    await expect(tray.getByTestId('strip-why-note')).toBeVisible();
    await expect(tray.getByTestId('strip-why-note')).toHaveText('Your Pikeman heals to full.');
  });

  test('a Spartan Hoplite that destroys your attacker ends on 100 in the strip', async ({ page }, testInfo) => {
    const tray = await strip(page, victim, 'victim', testInfo);
    const them = tray.getByTestId('strip-them-hp');
    await expect(them).toBeVisible();
    await expect(them.locator('.m-num')).toHaveText('100 → 65 → 100');
    await expect(them.locator('.m-neg')).toHaveCount(0);
    // It names the healer, so it never reads as your dying unit healing (UI review of #2170).
    await expect(tray.getByTestId('strip-why-note')).toHaveText('Spartan Hoplite heals to full.');
    await expect(tray.getByTestId('strip-headline')).toBeVisible();
  });
});

// The smallest phone: the named heal note, "Why?" and the strengths still fit beside Attack (UI review of #2170).
test.describe('Sparta kill heal on the phone forecast strip at 320x568', () => {
  test.use({ viewport: { width: 320, height: 568 }, hasTouch: true, isMobile: true });

  test('the heal note names the Spartan Hoplite and fits on the strip', async ({ page }, testInfo) => {
    await boot(page, victim.fixture, true);
    await select(page, victim.pikeman);
    const promo = page.getByTestId('promo-tray-close');
    if (await promo.isVisible()) await promo.tap();
    const at = await hexPoint(page, victim.enemy);
    await page.touchscreen.tap(at.x, at.y);
    const tray = page.getByTestId('forecast-strip');
    await expect(tray).toBeVisible();
    await expect(tray.getByTestId('strip-why-note')).toHaveText('Spartan Hoplite heals to full.');
    const why = tray.getByTestId('strip-why');
    await expect(why).toContainText('Strength');
    // Nothing clipped: the button grows to its text, and the strip and Attack stay on screen.
    expect(await why.evaluate((el) => el.scrollHeight <= el.clientHeight + 1)).toBe(true);
    await expect(tray.getByTestId('strip-order')).toBeInViewport({ ratio: 1 });
    // The rival's health chain stays inside the tray: no "−35" running off its right edge (#2174).
    const them = tray.getByTestId('strip-them-hp');
    await expect(them.locator('.m-num')).toHaveText('100 → 65 → 100');
    await expect(them.locator('.m-neg')).toHaveCount(0);
    const edge = await tray.evaluate((el) => el.getBoundingClientRect().right);
    for (const el of await them.locator('span').all()) expect((await el.boundingBox())!.x + (await el.boundingBox())!.width).toBeLessThanOrEqual(edge + 0.5);
    expect(await them.evaluate((el) => el.scrollWidth <= el.clientWidth + 1)).toBe(true);
    await page.screenshot({ path: testInfo.outputPath('sparta-strip-victim-320x568.png'), animations: 'disabled' });
  });
});
