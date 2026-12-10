// On a short phone an open sheet leaves no room for the map's corner tools, so they hide, except the Lens while the
// advisor's Yields lesson asks for it. Ping (games with a human teammate) stands above the world map button.
import type { Page } from '@playwright/test';
import { devices } from '@playwright/test';
import type { useGame } from '../src/store';
import { test, expect } from './fixtures';
import { warPromptCoreSave } from '../src/test/warPromptFixture';

type GameWindow = Window & { legatum: typeof useGame };
const { defaultBrowserType: _, ...phone } = devices['iPhone SE'];
test.use(phone);

async function start(page: Page) {
  await page.addInitScript((game) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 1, names: ['Ada'], savedAt: new Date().toISOString(), game }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, warPromptCoreSave(false, true));
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).tap();
  await expect(page.getByTestId('turn-number')).toHaveText('1');
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ techOpen: false }));
}

const hit = (page: Page, selector: string) => page.evaluate((selector) => {
  const el = document.querySelector(selector)!, b = el.getBoundingClientRect();
  return el.contains(document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2));
}, selector);

test('with a city sheet open, the Lens shows only while the Yields lesson asks for it, and its Yields option is tappable', async ({ page }) => {
  await start(page);
  await page.evaluate(() => {
    const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
    s.select({ kind: 'city', id: v.cities.find((c) => c.owner === v.me)!.id });
  });
  await expect(page.locator('.phone-sheet')).toBeVisible();
  await expect(page.locator('.map-lenses')).toBeHidden();
  // The advisor's card as the Yields lesson shows it (Advisor.tsx renders data-advisor-id on the card).
  await page.evaluate(() => {
    const card = document.createElement('aside');
    card.className = 'advisor-card'; card.dataset.advisorId = 'mapYields'; card.textContent = 'See what each tile yields';
    document.querySelector('.game')!.appendChild(card);
  });
  await expect(page.locator('.map-lenses')).toBeVisible();
  expect(await hit(page, '.map-lenses .lens-toggle')).toBe(true);
  await page.locator('.map-lenses .lens-toggle').tap();
  expect(await hit(page, '.map-lenses [data-overlay="yields"]')).toBe(true);
});

test('Ping stands above the world map button, on screen and uncovered', async ({ page }) => {
  await start(page);
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
  // PingControl renders only with a human teammate; its row, as rendered, in the sidebar it lives in.
  await page.evaluate(() => {
    const row = document.createElement('div');
    row.className = 'ping-row'; row.innerHTML = '<button type="button" class="btn ping-btn">Ping</button>';
    document.querySelector('.right-sidebar')!.appendChild(row);
  });
  const ping = (await page.locator('.ping-row').boundingBox())!, map = (await page.locator('.minimap-button').boundingBox())!;
  const vp = page.viewportSize()!;
  expect(ping.y + ping.height).toBeLessThanOrEqual(map.y);
  expect(ping.x + ping.width).toBeLessThanOrEqual(vp.width);
  expect(ping.y).toBeGreaterThan((await page.locator('.phone-vp-strip').boundingBox())!.y);
  expect(await hit(page, '.ping-row .ping-btn')).toBe(true);
});
