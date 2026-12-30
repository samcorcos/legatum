// The Iron stockpile in the real WASM engine: its top-bar chip and tooltip, the builds that cost 10 Iron, and the core's
// reason when there is too little.
import type { Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { expect, test } from './fixtures';
import { openGame } from './autosave';
import { coreFixture } from '../src/test/coreFixture';
import { supplyCity } from '../src/test/supplyFixture';
import type { GameWindow } from './tour/helpers';

const SHOTS = process.env.LEGATUM_SHOTS_DIR;

/** A capital with a Workshop and an Iron deposit (+2 Iron a turn), holding `iron` Iron, with its panel open. */
async function open(page: Page, iron: number) {
  const s = supplyCity(iron);
  s.players[0].gold = 600;
  await openGame(page, coreFixture(s), { turn: 12 });
  await showCity(page, s.cities[0].id);
  return s.cities[0].id;
}

async function showCity(page: Page, city: number) {
  await page.evaluate((id) => {
    const g = (window as unknown as GameWindow).legatum.getState();
    g.set({ techOpen: false });
    g.select({ kind: 'city', id }, true);
  }, city);
  await expect(page.locator('.city-panel')).toBeVisible();
}

async function shot(page: Page, name: string) {
  if (!SHOTS) return;
  // Let entrance animations (tooltips, sheets) finish before capturing.
  await page.waitForFunction(() => document.getAnimations().every((a) => a.playState !== 'running' || a.effect?.getTiming().iterations === Infinity));
  mkdirSync(SHOTS, { recursive: true });
  await page.screenshot({ path: `${SHOTS}/${name}.png` });
}

for (const size of [{ name: '1000', width: 1000, height: 600 }, { name: '1440', width: 1440, height: 900 }]) test.describe(size.name, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('the Iron chip counts down as builds and buys are chosen this turn (#3347)', async ({ page }) => {
    test.setTimeout(90_000);
    const city = await open(page, 25);
    const chip = page.locator('.supply-stat.supply-iron'), free = page.getByTestId('supply-Iron');
    await expect(free).toHaveText('25');
    const cards = page.locator('.city-panel .production-choice').filter({ has: page.locator('.prod-supply-need', { hasText: '10 Iron' }) });
    for (const card of await cards.all()) await expect(card.getByRole('button', { name: /^Build / })).toBeEnabled();
    await cards.first().getByRole('button', { name: /^Build / }).click();
    await expect(free).toHaveText('15');
    await shot(page, `iron-build-${size.name}`);
    // Choosing the build moved on to the next decision.
    await expect(page.locator('.city-panel')).toHaveCount(0);
    await showCity(page, city);
    await cards.filter({ has: page.locator('.btn-buy:not(.active):enabled') }).last().getByRole('button', { name: /^Buy / }).click();
    await expect(free).toHaveText('5');
    expect(await page.locator('.topbar').evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(0);
    await chip.click();
    const tip = page.locator('.supply-tip');
    await expect(tip).toContainText('Set aside for builds−10');
    await expect(tip).toContainText('+2 a turn');
    await shot(page, `iron-tip-${size.name}`);
  });

  test('with no Iron, each better unit is one line under the unit the city can build, saying it needs Iron', async ({ page }) => {
    test.setTimeout(90_000);
    await open(page, 0);
    await expect(page.getByTestId('supply-Iron')).toHaveText('0');
    // A unit line leads with the newest unit the city can start; the newer one short of Iron is one quiet line beneath it
    // ("Pikeman needs Iron"), never a full card of its own, and the city never shows it as buildable.
    const better = page.locator('.city-panel .unit-better').filter({ hasText: /needs (?:10 )?Iron/ });
    await expect(better.first()).toBeVisible();
    for (const line of await better.all()) {
      const item = (await line.getAttribute('data-better'))!;
      await expect(page.locator(`.city-panel .production-choice[data-item="${item}"]`)).toHaveCount(0);
      await expect(line.locator('xpath=preceding-sibling::*[1]')).toHaveClass(/production-choice/);
      await expect(line.locator('xpath=preceding-sibling::*[1]')).not.toHaveClass(/supply-blocked/);
      // Nothing is queued in this city, so there is nothing for it to wait behind: Queue is off.
      await expect(line.getByRole('button', { name: /^Queue / })).toBeDisabled();
    }
    const first = better.first();
    await first.scrollIntoViewIfNeeded();
    // The core's reason is one hover away.
    await first.locator('.upgrade-detail').hover();
    // gate-allow: the core's stockpile wording
    await expect(page.locator('.tip-bubble:visible').first()).toContainText('Needs 10 Iron: you have 0. +2 a turn, ready in 5 turns.');
    await page.mouse.move(2, 2);
    // "Iron" opens the Iron chip, which says where it comes from.
    await first.getByRole('button', { name: 'Open Iron stockpile' }).click();
    await expect(page.locator('.supply-tip')).toContainText('You have0');
    await page.keyboard.press('Escape');
    await shot(page, `iron-short-${size.name}`);
  });
});
