// Proactive Trade opening for a high-value spare stockpile (#5401):
// - Both the `surplus` card and the auto-opened Trade panel stay visible with zero clipping or overlap at 1000×600 and 1440×900.
// - Opening Trade never steals keyboard focus (even after Tab) and Return still belongs to the Turn button.
// - One close action (× or Escape) closes both Trade and the surplus card; selecting a unit closes Trade.
// - Narrow windows (< 960 px) and "Only important tips" show the card with its ring without auto-opening Trade.
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { hasLinuxHardwareGpu, LINUX_HARDWARE_GPU_ARGS } from './chromiumGpu';
import { openGame } from './autosave';
import { coreFixture } from '../src/test/coreFixture';
import { marketState } from '../src/test/marketState';
import { panel as sections } from './sections';

test.use({
  surplusTrade: 'auto',
  ...(hasLinuxHardwareGpu() ? { launchOptions: { args: [...LINUX_HARDWARE_GPU_ARGS] } } : {}),
});

const SHOTS = process.env.LEGATUM_SHOTS;

const ALL_DISCOVERIES = [
  'welcome', 'report', 'howToWin', 'researchQueue',
  'provinceFocus', 'joinProvince', 'autoExplore', 'tileImprovements', 'productionQueue', 'heal',
  'autoFire', 'modernize', 'airOperations', 'airHeal', 'teamPing', 'siege', 'projects', 'mapYields', 'tableView',
  'printingPressMap', 'cities', 'diplomacy', 'deals', 'quickTrade', 'foodTrade', 'foodSharing', 'egyptGrow',
  'pillage', 'promotion', 'renameVeteran', 'rivers', 'alpinePasses', 'breachWalls', 'harrying', 'coalition',
  'waypoints', 'stockpiles', 'works', 'recursiveAiAgain', 'keepStock', 'marketNews', 'peacePayment',
];

function surplusState() {
  return marketState({
    faction: 'Switzerland',
    change: (s) => {
      // City already building something (no idle city decision) and 173 Niter (133 spare after offered builds, non-falling).
      s.cities[0]!.buildings = ['Workshop'];
      s.cities[0]!.producing = { kind: 'Building', building: 'Granary' };
      s.players[0]!.stock = { Niter: 173 };
    },
  });
}

async function openSurplusGame(page: Page, width: number, height: number) {
  await page.setViewportSize({ width, height });
  await openGame(page, coreFixture(surplusState()), {
    turn: 120,
    waitTurn: false,
    hints: { enabled: true, seen: ALL_DISCOVERIES, tips: { 'mission:begin': 115, '#mission': 1 } },
  });
  // Loading a save selects the first waiting unit; clear selection to enter the clean turn-start idle state.
  await page.evaluate(() => (window as unknown as { legatum: { getState(): { select(s: null): void } } }).legatum.getState().select(null));
}

for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
  test(`auto-opens Trade beside the surplus card with zero overlap or clipping (${width}×${height})`, async ({ page }) => {
    await openSurplusGame(page, width, height);
    const card = page.getByTestId('advisor');
    const panel = sections(page);

    await expect(card).toHaveAttribute('data-advisor-id', 'tip:surplus:Niter');
    await expect(card).toContainText('You have 133 spare Niter. Selling 50 now pays 243 Gold.');
    await expect(card).toContainText('Sell extra');
    await expect(panel).toBeVisible({ timeout: 5_000 });
    await expect(panel.getByRole('heading', { name: 'Niter', exact: true })).toBeVisible();
    const sellBtn = panel.getByTestId('market-order');
    await expect(sellBtn).toBeVisible();
    await expect(sellBtn).toContainText('Sell 50 Niter for 243 Gold');
    await expect(card).toContainText('Click Sell 50 Niter.');

    // Wait for card placement to settle and verify zero clipping or overlap with the Trade panel.
    await expect(card).not.toHaveClass(/settling/);
    await expect(page.getByTestId('advisor-ring')).toBeVisible();
    const layout = await page.evaluate(() => {
      const cardEl = document.querySelector<HTMLElement>('[data-testid="advisor"]')!;
      const panelEl = document.querySelector<HTMLElement>('.empire-panel')!;
      const sellEl = document.querySelector<HTMLElement>('[data-testid="empire-trade"] [data-testid="market-order"]')!;
      const topEl = document.querySelector<HTMLElement>('.topbar')!;
      const c = cardEl.getBoundingClientRect();
      const p = panelEl.getBoundingClientRect();
      const s = sellEl.getBoundingClientRect();
      const t = topEl.getBoundingClientRect();
      const overlaps = (a: DOMRect, b: DOMRect) => a.left < b.right - 1 && a.right > b.left + 1 && a.top < b.bottom - 1 && a.bottom > b.top + 1;
      return {
        cardInViewport: c.left >= 0 && c.top >= t.bottom - 1 && c.right <= window.innerWidth && c.bottom <= window.innerHeight,
        cardScrollClips: cardEl.scrollHeight > cardEl.clientHeight + 1 || cardEl.scrollWidth > cardEl.clientWidth + 1,
        panelInViewport: p.left >= 0 && p.right <= window.innerWidth + 1 && p.bottom <= window.innerHeight + 1,
        sellInViewport: s.top >= t.bottom && s.bottom <= window.innerHeight && s.left >= p.left - 1 && s.right <= p.right + 1,
        cardOverlapsPanel: overlaps(c, p),
        cardOverlapsSell: overlaps(c, s),
      };
    });
    expect(layout).toEqual({
      cardInViewport: true,
      cardScrollClips: false,
      panelInViewport: true,
      sellInViewport: true,
      cardOverlapsPanel: false,
      cardOverlapsSell: false,
    });
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/surplus-trade-${width}x${height}.png`, animations: 'disabled' });
  });
}

test('keeps keyboard focus and Return on the Turn button, and selecting a unit closes Trade', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 760 });
  await openGame(page, coreFixture(surplusState()), {
    turn: 120,
    waitTurn: false,
    hints: { enabled: true, seen: ALL_DISCOVERIES, tips: { 'mission:begin': 115, '#mission': 1 } },
  });
  const card = page.getByTestId('advisor');
  const panel = sections(page);

  // While the opening unit is still selected, Trade has not auto-opened yet. Put Tab focus on the Cities button in the top bar.
  await expect(panel).not.toBeVisible();
  await page.getByTestId('cities-button').focus();
  await page.keyboard.press('Tab');
  const focusedBefore = await page.evaluate(() => {
    const el = document.activeElement as HTMLElement | null;
    return el ? `${el.tagName}:${el.getAttribute('aria-label') ?? el.textContent?.trim() ?? ''}` : null;
  });
  expect(focusedBefore).toBeTruthy();

  // Clear selection so the surplus card appears and auto-opens Trade after 700 ms.
  await page.evaluate(() => (window as unknown as { legatum: { getState(): { select(s: null): void } } }).legatum.getState().select(null));
  await expect(card).toHaveAttribute('data-advisor-id', 'tip:surplus:Niter');
  await expect(panel).toBeVisible({ timeout: 5_000 });
  await expect(panel.getByTestId('market-order')).toBeVisible();
  // Focus must not have moved into the auto-opened Trade panel even with Tab input active.
  const focusedAfter = await page.evaluate(() => {
    const el = document.activeElement as HTMLElement | null;
    return {
      inPanel: !!el?.closest('.empire-panel'),
      desc: el ? `${el.tagName}:${el.getAttribute('aria-label') ?? el.textContent?.trim() ?? ''}` : null,
    };
  });
  expect(focusedAfter.inPanel).toBe(false);
  expect(focusedAfter.desc).toBe(focusedBefore);

  // With focus on the map, Return still belongs to the Turn button (selects the waiting unit and closes Trade).
  await page.locator('[data-game-map]').focus();
  await page.keyboard.press('Enter');
  await expect(page.locator('.unit-panel')).toBeVisible();
  await expect(panel).not.toBeVisible();
});

test('one close action closes both Trade and the surplus card', async ({ page }) => {
  await openSurplusGame(page, 1280, 760);
  const card = page.getByTestId('advisor');
  const panel = sections(page);

  await expect(panel).toBeVisible({ timeout: 5_000 });
  await expect(card).toHaveAttribute('data-advisor-id', 'tip:surplus:Niter');

  // Click Close (×) on the Trade panel: both panel and surplus card disappear in one action.
  await panel.getByRole('button', { name: 'Close' }).click();
  await expect(panel).not.toBeVisible();
  await expect(page.locator('[data-advisor-id="tip:surplus:Niter"]')).toHaveCount(0);
});

test('narrow windows (< 960 px) and Only important tips show the surplus card without auto-opening Trade', async ({ page }) => {
  await openSurplusGame(page, 900, 600);
  const card = page.getByTestId('advisor');
  const panel = sections(page);

  await expect(card).toHaveAttribute('data-advisor-id', 'tip:surplus:Niter');
  await page.waitForTimeout(1_100);
  await expect(panel).not.toBeVisible();
  await expect(card).toContainText('Click Niter.');

  // Switching to "Only important tips" and widening to 1280 px still keeps the card and suppresses auto-open.
  await card.getByRole('button', { name: 'Only important tips' }).click();
  await page.setViewportSize({ width: 1280, height: 760 });
  await expect(card).toHaveAttribute('data-advisor-id', 'tip:surplus:Niter');
  await page.waitForTimeout(1_100);
  await expect(panel).not.toBeVisible();
});
