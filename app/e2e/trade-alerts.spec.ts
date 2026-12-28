import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import type { PlayerView } from '../src/types';
import { openSaveFile } from './autosave';
import { test, expect } from './fixtures';

// Trade that doesn't arrive (#3695; user, 2026-12-28): "there needs to be a separate and obvious affordance for it".
// The core's fields are set on a late save's view, so the marker is seen among a real game's chips and cards.
type GameWindow = Window & { legatum: typeof useGame };
const shots = process.env.TRADE_SHOTS;

async function cutTrade(page: Page) {
  await page.evaluate(() => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = s.views![s.seat]!;
    const partner = v.players.find((p) => p.team !== v.team && p.alive && v.diplomacy.met?.includes(p.team))!;
    const at = v.supply!.find((x) => x.revealed && x.supplied.total > 0) ?? v.supply!.find((x) => x.revealed)!;
    const cut: PlayerView = {
      ...v,
      supply: v.supply!.map((x) => (x === at ? { ...x, undelivered: [{ from: partner.id, amount: 4, road_blocked: true }] } : x)),
      diplomacy: { ...v.diplomacy, blocked_partners: [partner.id], gpt_deals: [{ from: v.me, to: partner.id, gold_per_turn: 6, turns_left: 12 }] },
    };
    store.setState({ views: s.views!.map((x, i) => (i === s.seat ? cut : x)), selection: null, reportOpen: false });
  });
}

async function shot(page: Page, name: string) {
  if (!shots) return;
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${shots}/${name}.png`, animations: 'disabled' });
}

const inWindow = async (page: Page, testId: string) => {
  const box = (await page.getByTestId(testId).boundingBox())!, size = page.viewportSize()!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(size.width);
  expect(box.y + box.height).toBeLessThanOrEqual(size.height);
};

for (const [width, height] of [[1000, 600], [1440, 900]] as const) test(`desktop ${width}x${height}: a card says what isn't arriving`, async ({ page }) => {
  await page.setViewportSize({ width, height });
  await openSaveFile(page, 'p892-race-panel-t203.current.legatum.gz');
  await expect(page.getByTestId('trade-alerts')).toHaveCount(0);
  await cutTrade(page);
  await expect(page.getByTestId('trade-alerts').getByRole('heading')).toContainText('not arriving');
  await expect(page.getByTestId('trade-alerts')).toBeInViewport({ ratio: 1 });
  await shot(page, `desktop-${width}`);
  await page.locator('.supply-short').first().click();
  await expect(page.locator('.supply-cut-note')).toBeVisible();
  await shot(page, `desktop-${width}-tip`);
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'See the deal' }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().diplomacyOpen)).toBe(true);
});

for (const [width, height] of [[1000, 600], [1440, 900]] as const) test(`desktop frame ${width}x${height}: a chip in the console says so`, async ({ page }) => {
  await page.setViewportSize({ width, height });
  await page.addInitScript(() => { if (location.protocol.startsWith('http')) localStorage.setItem('legatum.desk-shell', '1'); });
  await openSaveFile(page, 'p892-race-panel-t203.current.legatum.gz');
  await cutTrade(page);
  const chip = page.getByTestId('desk-trade-alert');
  await expect(chip).toContainText('Not arriving');
  await expect(chip).toBeInViewport({ ratio: 1 });
  await shot(page, `desk-${width}`);
  await chip.click();
  await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().diplomacyOpen)).toBe(true);
});

for (const [width, height] of [[320, 568], [390, 664], [390, 844]] as const) test.describe(`phone ${width}x${height}`, () => {
  test.use({ viewport: { width, height }, hasTouch: true, isMobile: true });
  test('a pill says what is not arriving, and a tap says why', async ({ page }) => {
    await openSaveFile(page, 'p892-race-panel-t203.current.legatum.gz');
    await cutTrade(page);
    const pill = page.getByTestId('mobile-trade-alert');
    await expect(pill).toContainText('not arriving');
    await inWindow(page, 'mobile-trade-alert');
    await shot(page, `phone-${width}x${height}`);
    await page.locator('.m-trade-alert').tap();
    await expect(page.locator('.trade-alert-tip')).toContainText('is blocked');
    await shot(page, `phone-${width}x${height}-tip`);
    // The deal opens, and nothing of the tip is left over it.
    await page.locator('.trade-alert-tip').getByRole('button', { name: 'See the deal' }).first().tap();
    await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().diplomacyOpen)).toBe(true);
    await expect(page.locator('.trade-alert-tip')).toHaveCount(0);
    await expect(page.getByTestId('trade-road-missing')).toContainText('is blocked. Deliveries and payments pause');
    await shot(page, `phone-${width}x${height}-deal`);
  });
});
