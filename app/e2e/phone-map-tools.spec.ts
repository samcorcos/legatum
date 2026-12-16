// On a short phone an open sheet leaves no room for the map's corner tools, so they hide, except the Lens while the
// advisor's Yields lesson asks for it. Ping (games with a human teammate) stands above the world map button.
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import type { Page } from '@playwright/test';
import { devices } from '@playwright/test';
import type { useGame } from '../src/store';
import { test, expect } from './fixtures';
import { warPromptCoreSave } from '../src/test/warPromptFixture';

type GameWindow = Window & { legatum: typeof useGame };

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

// advisorDiscovery.ts's DISCOVERY_IDS (importing it here pulls the app's assets into the test runner).
const DISCOVERY_IDS = ['cityAutomation', 'autoExplore', 'tileImprovements', 'productionQueue', 'heal', 'autoFire', 'modernize', 'airOperations', 'teamPing', 'siege', 'projects', 'mapYields', 'cities', 'diplomacy', 'deals', 'quickTrade', 'egyptGrow', 'pillage', 'promotion', 'renameVeteran', 'rivers', 'breachWalls', 'harrying', 'coalition', 'waypoints'];
// A turn-20 game (e2e/saves) with the advisor on and every other one-time lesson learned, so its own city asks for Yields.
const late = () => gunzipSync(readFileSync(fileURLToPath(new URL('./saves/p892-alliance-loop-t20.current.legatum.gz', import.meta.url)))).toString('utf8');
async function openLate(page: Page) {
  await page.addInitScript(({ save, seen }) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', save);
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: true, seen }));
  }, { save: late(), seen: ['welcome', 'report', 'howToWin', ...DISCOVERY_IDS.filter((id) => id !== 'mapYields')] });
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).tap();
  await expect(page.getByTestId('turn-number')).toHaveText('20', { timeout: 90_000 });
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  await page.evaluate(() => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = s.views![s.seat];
    store.setState({ views: s.views!.map((x, i) => (i === s.seat ? { ...x, diplomacy: { ...x.diplomacy, proposals: [] } } : x)) });
    s.select({ kind: 'city', id: v.cities.find((c) => c.owner === v.me)!.id });
  });
}

const hit = (page: Page, selector: string) => page.evaluate((selector) => {
  const el = document.querySelector(selector)!, b = el.getBoundingClientRect();
  return el.contains(document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2));
}, selector);

for (const name of ['iPhone SE', 'iPhone 13'] as const) test.describe(name, () => {
const { defaultBrowserType: _, ...phone } = devices[name];
test.use(phone);

test('the real Yields lesson on an open city sheet: tap Lens, turn on Yields, and the next card shows', async ({ page }) => {
  test.setTimeout(120_000);
  await openLate(page);
  const card = page.getByTestId('advisor');
  await expect(card).toHaveAttribute('data-advisor-id', 'mapYields', { timeout: 15_000 });
  await expect(page.locator('.phone-sheet')).toBeVisible();
  const overlap = (a: string, b: string) => page.evaluate(([a, b]) => {
    const r = document.querySelector(a)?.getBoundingClientRect(), q = document.querySelector(b)?.getBoundingClientRect();
    return !!r && !!q && r.width > 0 && q.width > 0 && r.left < q.right && q.left < r.right && r.top < q.bottom && q.top < r.bottom;
  }, [a, b] as const);
  await expect(page.locator('.map-lenses')).toBeVisible();
  expect(await overlap('.advisor-card', '.map-lenses')).toBe(false);
  expect(await hit(page, '.map-lenses .lens-toggle')).toBe(true);
  await page.locator('.map-lenses .lens-toggle').tap();
  await expect(page.locator('.map-lenses')).toHaveAttribute('data-open', 'true');
  // Open, the Lens never draws over the card or the race strip; the option the lesson names is uncovered.
  expect(await overlap('.advisor-card', '.map-lenses')).toBe(false);
  expect(await overlap('.phone-vp-strip', '.map-lenses')).toBe(false);
  expect(await hit(page, '.map-lenses [data-overlay="yields"]')).toBe(true);
  await page.locator('.map-lenses [data-overlay="yields"]').tap();
  // Yields on ends the lesson; whatever the advisor says next is on screen, not hidden behind the Lens.
  await expect(card).not.toHaveAttribute('data-advisor-id', 'mapYields');
  if (await card.count()) {
    await expect(card).toBeVisible();
    expect(await overlap('.advisor-card', '.map-lenses')).toBe(false);
  }
});

test('opening All builds defers the Yields lesson while the full sheet hides Lens', async ({ page }) => {
  test.setTimeout(120_000);
  await openLate(page);
  const lesson = page.locator('[data-advisor-id="mapYields"]');
  await expect(lesson).toBeVisible({ timeout: 15_000 });
  const sheet = page.locator('.phone-sheet');
  await sheet.getByRole('button', { name: /^All builds/ }).tap();
  await expect(sheet).toHaveAttribute('data-tall', 'true');
  await expect(page.locator('.map-lenses')).toBeHidden();
  await expect(lesson).toHaveCount(0);
  await expect(sheet.locator('.city-panel .cp-head')).toBeVisible();
});

test('during the Yields lesson the city sheet stays short, and nothing jumps when the lesson ends', async ({ page }) => {
  test.setTimeout(120_000);
  await openLate(page);
  await expect(page.getByTestId('advisor')).toHaveAttribute('data-advisor-id', 'mapYields', { timeout: 15_000 });
  const sheet = page.locator('.phone-sheet');
  await expect(sheet).toHaveAttribute('data-held', 'true');
  // The handle is put away: a tap where it stands does not grow the sheet.
  await expect(sheet.locator('.phone-sheet-grip')).toBeHidden();
  const top = (await sheet.boundingBox())!.y;
  await page.locator('.map-lenses .lens-toggle').tap();
  await page.locator('.map-lenses [data-overlay="yields"]').tap();
  await expect(page.getByTestId('advisor')).not.toHaveAttribute('data-advisor-id', 'mapYields');
  await expect(sheet).not.toHaveAttribute('data-tall', 'true');
  expect(Math.abs((await sheet.boundingBox())!.y - top)).toBeLessThan(2);
  // Back to normal: All builds grows the sheet again.
  await sheet.getByRole('button', { name: 'All builds & Buy' }).tap();
  await expect(sheet).toHaveAttribute('data-tall', 'true');
});

test('Ping stands above the world map button, on screen and uncovered', async ({ page }) => {
  await start(page);
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
  // PingControl renders only with a human teammate (the online game in e2e/team-ping.spec.ts checks it there);
  // here its row, as rendered, in the sidebar it lives in, on two phone sizes.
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
});

test.describe('phone spectator toolbar', () => {
  test.use({ hasTouch: true, isMobile: true });
  test('map tools stay above the spectator controls after elimination', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 664 });
    await start(page);
    // Stage the eliminated seat with a report so Events occupies its full share of the bar.
    await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      const view = structuredClone(s.views![s.seat]);
      view.players.find((p) => p.id === view.me)!.alive = false;
      s.set({
        views: [view], selection: null, defeatDismissed: [view.me],
        spectator: { unlocked: true, watching: true, perspective: 'god', seatPlayer: view.me },
        report: { turn: view.turn, hash: 'spectator', lines: [[]], events: [[]] },
      });
    });
    const bar = page.getByTestId('spectator-bar');
    await expect(bar).toBeVisible();
    await page.getByTestId('spectator-events').tap();
    await expect(page.locator('.phone-sheet .report')).toBeVisible();
    await expect(bar).toBeHidden();
    await page.locator('.phone-sheet-close').tap();
    await expect(bar).toBeVisible();
    await expect(page.locator('.loading-screen')).toHaveCount(0);
    for (const [width, height] of [[390, 664], [375, 667], [320, 568]]) {
      await page.setViewportSize({ width, height });
      // Reserve an additional 34px for the home indicator on the smallest screen.
      if (width === 320) await page.locator('.game').evaluate((el) => el.style.setProperty('--phone-dock-h', '94px'));
      await page.evaluate(() => document.fonts.ready.then(() => undefined));
      const bounds = (await bar.boundingBox())!;
      expect(bounds.y + bounds.height).toBeLessThanOrEqual((await page.getByTestId('phone-spectator-dock').boundingBox())!.y);
      for (const selector of ['.lens-toggle', '.minimap-button']) {
        const tool = (await page.locator(selector).boundingBox())!;
        expect(tool.y + tool.height).toBeLessThanOrEqual(bounds.y);
        expect(await hit(page, selector)).toBe(true);
      }
      expect(await hit(page, '.spec-perspective')).toBe(true);
      expect(await hit(page, '[data-testid="spectator-events"]')).toBe(true);
    }
    await page.locator('.lens-toggle').tap();
    await page.locator('.lens-sheet-close').tap();
    await page.locator('.minimap-button').tap();
    await expect(page.locator('.minimap-overview')).toBeVisible();
  });
});

test.describe('Settle on a short phone', () => {
  test.use({ viewport: { width: 320, height: 568 }, hasTouch: true, reducedMotion: 'reduce' });
  test('the Settle scale leaves the advisor controls tappable', async ({ page }) => {
    await openLate(page);
    await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      const views = s.views!.slice(), v = views[s.seat];
      views[s.seat] = { ...v, supply: v.supply!.map((x) => ({ ...x, revealed: x.resource === 'Iron' })) };
      s.set({ views, selection: null, techOpen: false });
    });
    await page.locator('.lens-toggle').tap();
    await page.getByRole('radio', { name: 'Settle', exact: true }).tap();
    const lens = page.locator('.map-lenses');
    const card = page.getByTestId('advisor');
    const dismiss = card.getByRole('button', { name: 'Not now' });
    await expect(lens).toHaveAttribute('data-open', 'false');
    await expect(dismiss).toBeVisible();
    const box = (await card.boundingBox())!;
    expect(box.y + box.height).toBeLessThan((await lens.boundingBox())!.y);
    // Measure the text itself, since the five swatches share edges.
    const gaps = await lens.locator('.settle-scale em').evaluateAll((labels) => {
      const edges = labels.map((label) => {
        const range = document.createRange();
        range.selectNodeContents(label);
        return range.getBoundingClientRect();
      });
      return edges.slice(1).map((r, i) => r.left - edges[i].right);
    });
    expect(gaps).toHaveLength(4);
    expect(Math.min(...gaps)).toBeGreaterThanOrEqual(3);
    await dismiss.tap();
  });
});
