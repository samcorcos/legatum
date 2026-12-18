import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { coreFixture } from '../src/test/coreFixture';
import { hallFixture } from '../src/test/hallFixture';
import { setMapSeed } from './mapSeed';
import { overlayBox } from './overlayHelpers';
import { testWithFailingRequests as test, expect, skipPeopleIntro } from './fixtures';

type GameWindow = Window & {
  legatum: typeof useGame;
  legatumMap: { camera: { x: number; y: number; zoom: number }; toScreen(hex: Hex): { x: number; y: number }; redraw(): void };
  beforeSettle?: Uint8ClampedArray;
};

const yieldLegend = 'One icon per point; 5 or more shows a number.';

async function startWithAdvisor(page: Page, seed?: string, touch = false) {
  await page.addInitScript(skipPeopleIntro);
  await page.goto(`/?client=${process.env.LEGATUM_LENS_CLIENT ?? 'wasm'}`);
  await page.getByRole('button', { name: /^Single Player/ }).click();
  if (seed) await setMapSeed(page, seed);
  await page.getByRole('button', { name: /^Start game/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('1');
  if (touch) {
    // A touch screen has no welcome card: the advisor opens on its first live step.
    await expect(page.getByTestId('advisor')).toBeVisible();
    await expect(page.getByTestId('advisor')).not.toContainText('Your advisor will guide you');
    return;
  }
  await expect(page.getByTestId('advisor')).toContainText('Your advisor will guide you');
  await page.getByTestId('advisor').getByRole('button', { name: /^Continue/ }).click();
  await expect(page.getByTestId('advisor')).toBeVisible();
}

const sizes = [
  { name: 'desktop', width: 1440, height: 900, touch: false },
  // This opening put the Scout's Advisor behind the docked Settle legend after zooming.
  { name: 'iPad', width: 1024, height: 768, touch: true, seed: '3111970916623229' },
];
for (const size of sizes) for (const look of ['atlas'] as const) test.describe(`${look} ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height }, hasTouch: size.touch, isMobile: size.touch });
  test('lenses stay reachable with the turn-one advisor', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    const errors: string[] = [];
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
    await startWithAdvisor(page, size.seed, size.touch);
    // Select the starting Scout to exercise reachable unit actions alongside the capital hint.
    await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      const u = v.units.find((u) => u.owner === v.me && u.kind === 'Scout')!;
      s.select({ kind: 'unit', id: u.id }); s.jumpTo(u.pos);
    });
    const phone = size.width < 700;
    const group = page.getByRole('radiogroup', { name: 'Map lens', exact: true });
    const toggle = page.getByRole('button', { name: /^Lens: / });
    const openLenses = async () => {
      if (await toggle.isVisible() && await toggle.getAttribute('aria-expanded') !== 'true') await toggle.click();
      await expect(group).toBeVisible();
    };
    // Poll measured layout (ResizeObserver and arrival animations settle asynchronously).
    const assertDockClear = async () => {
      await expect.poll(() => page.locator('.map-lenses').evaluate((panel) => {
        const a = panel.getBoundingClientRect();
        const visible = (el: Element) => el.getBoundingClientRect().height > 0 && getComputedStyle(el).visibility !== 'hidden';
        const intersects = (a: DOMRect, b: DOMRect) => a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
        const issues = [...document.querySelectorAll('.advisor-card, .topbar, .unit-panel, .vp, .seatbar, .phone-selection-slot, .phone-turn-dock, .phone-vp-strip')]
          .filter((el) => visible(el) && intersects(a, el.getBoundingClientRect())).map((el) => el.className);
        if (a.left < 0 || a.right > innerWidth || a.top < 0 || a.bottom > innerHeight) issues.push('offscreen');
        const unit = document.querySelector('.phone-selection-slot, .unit-panel')!.getBoundingClientRect();
        const turn = document.querySelector('.phone-turn-dock, .seatbar')!.getBoundingClientRect();
        if (intersects(unit, turn)) issues.push('unit actions covered by This Turn');
        for (const el of document.querySelectorAll('.settle-persistent-legend, .map-touch-card, .settlement-card')) {
          if (!visible(el)) continue;
          const b = el.getBoundingClientRect();
          if (b.left < 0 || b.right > innerWidth || b.top < 0 || b.bottom > innerHeight) issues.push(`${el.className} offscreen`);
          for (const other of document.querySelectorAll('.advisor-card, .topbar, .unit-panel, .vp, .seatbar, .phone-selection-slot, .phone-turn-dock, .phone-vp-strip, .map-lenses, .lens-content')) {
            if (!visible(other) || other.contains(el)) continue;
            if (intersects(b, other.getBoundingClientRect())) issues.push(`${el.className} overlaps ${other.className}`);
          }
        }
        if (innerWidth < 700) {
          if (Math.abs(a.height - 44) > 1) issues.push('lens dock must be 44px');
          const map = document.querySelector('.map-canvas')!, canvas = map.getBoundingClientRect();
          if (document.elementFromPoint(canvas.left + canvas.width / 2, canvas.top + canvas.height / 2) !== map) issues.push('map center covered');
          if (unit.top < canvas.bottom) issues.push('unit panel extends into the canvas');
          for (const el of document.querySelectorAll('.lens-content, .map-touch-card, .settle-persistent-legend')) {
            if (!visible(el)) continue;
            const b = el.getBoundingClientRect();
            if (b.bottom > canvas.top) issues.push('inspector extends into canvas');
          }
        }
        return issues;
      })).toEqual([]);
    };
    await openLenses();
    await group.getByRole('radio', { name: 'Settle', exact: true }).click();
    if (phone) await expect(toggle).toHaveText('Lens: Settle');
    const assertSettleLegend = async () => {
      const wasOpen = await group.isVisible();
      await openLenses();
      await expect(page.locator('.settle-legend')).toBeVisible();
      await expect(page.locator('.settle-legend p').first()).toHaveText(`Better places to found a city are darker green. ${size.touch ? 'Tap' : 'Hover'} a tile for why. No tint: not a site.`);
      await expect(page.locator('.settle-scale [data-settle-band]')).toHaveText([/^Poor/, /^Fair/, /^Good/, /^Great/, /^Exceptional/]);
      await expect(page.locator('.map-lenses')).not.toContainText(/scores in points|0–59|60–119|120\+/);
      if (!wasOpen) await toggle.click();
    };
    await assertSettleLegend(); // On a phone this is visible before opening the chooser.
    await openLenses();
    await expect(group.getByRole('radio', { name: 'Settle', exact: true })).toBeChecked();
    // A random opening may know zero to three safe sites. Every state
    // retains a useful explanation; the explored-map fixture below requires all three ranks.
    const ranks = await page.locator('[data-settle-rank]').count();
    if (ranks) {
      await expect(page.locator('[data-settle-rank]')).toHaveText(['Best spot', '#2', '#3'].slice(0, ranks));
    } else {
      await expect(page.getByText('No safe reachable recommendations. Explore more land or clear nearby threats.')).toBeVisible();
    }
    if (await toggle.isVisible()) await page.getByRole('button', { name: 'Close map options' }).click();
    // Every action, including Disband, is either in view or in a labelled scroller with
    // a persistent hint. Check real hit targets without issuing an irreversible order.
    if (phone) {
      await page.locator('.phone-sheet-handle').click();
      await page.locator('.phone-sheet-handle').click();
      await expect(page.locator('.phone-sheet')).toHaveAttribute('data-detent', 'full');
    }
    const actions = page.locator('.unit-panel .actions button.act');
    const scroll = page.getByRole('region', { name: 'Unit details and actions' });
    if (await scroll.evaluate((el) => el.scrollHeight > el.clientHeight + 1 && el.clientHeight > 0)) {
      await expect(page.locator('.unit-scroll-hint')).toBeVisible();
    }
    for (const action of await actions.all()) {
      await action.scrollIntoViewIfNeeded();
      await expect.poll(() => action.evaluate((el) => {
        const b = el.getBoundingClientRect();
        return el.contains(document.elementFromPoint(b.x + b.width / 2, b.y + b.height / 2));
      })).toBe(true);
    }
    if (phone) {
      await page.locator('.phone-sheet-handle').click();
      await expect(page.locator('.phone-sheet')).toHaveAttribute('data-detent', 'peek');
    }
    // Yields stays on over both lenses.
    await openLenses();
    const box = overlayBox(page, 'Yields');
    if (size.touch) await box.tap(); else await box.click();
    await expect(box).toBeChecked();
    await expect(box).toHaveAttribute('title', /One icon per point; 5 or more shows a number\./);
    if (size.touch) {
      await page.locator('.map-lenses .overlay-tip').getByRole('button', { name: 'Show explanation' }).tap();
      const explanation = page.getByRole('dialog').filter({ hasText: yieldLegend });
      await expect(explanation).toBeVisible();
      await explanation.getByRole('button', { name: 'Close breakdown' }).tap();
    } else {
      await page.mouse.move(1, 1);
      await box.hover();
      await expect(page.getByRole('tooltip')).toContainText(yieldLegend);
      await page.mouse.move(1, 1);
    }
    for (const lens of ['Settle', 'Default']) {
      await openLenses();
      await assertDockClear();
      const radio = group.getByRole('radio', { name: lens, exact: true });
      if (size.touch) await radio.tap(); else await radio.click();
      if (await toggle.isVisible()) {
        await expect(toggle).toHaveText(new RegExp(`^Lens: ${lens} · Yields$`));
        await expect(group).toBeHidden();
      } else await expect(radio).toBeChecked();
      if (lens === 'Settle') await assertSettleLegend();
      await expect(page.getByTestId('advisor')).toBeVisible();
      await page.mouse.move(1, 1);
      await assertDockClear();
      await page.screenshot({ path: testInfo.outputPath(`${look}-${size.width}-${lens.toLowerCase()}.png`) });
    }
    await openLenses();
    const defaultRadio = group.getByRole('radio', { name: 'Default', exact: true });
    await defaultRadio.focus();
    await page.keyboard.press('ArrowRight');
    await expect(group.getByRole('radio', { name: 'Settle', exact: true })).toBeChecked();
    await expect(group.getByRole('radio', { name: 'Settle', exact: true })).toBeFocused();
    await expect(overlayBox(page, 'Yields')).toBeChecked(); // Yields stayed on through both lenses
    if (phone) { await page.keyboard.press('Escape'); await expect(toggle).toBeFocused(); }
    await expect(page.getByTestId('turn-number')).toHaveText('1');
    for (const zoom of [0.28, 2.4, 0.9]) {
      await page.evaluate((z) => { const m = (window as unknown as GameWindow).legatumMap; m.camera.zoom = z; m.redraw(); }, zoom);
      await page.waitForTimeout(80);
    }
    await openLenses();
    await group.getByRole('radio', { name: 'Settle', exact: true }).click();
    await openLenses();
    if (size.name === 'iPad') {
      // Restore the Scout's position in the failing view after zoom clamping.
      await page.evaluate(async () => {
        const { legatum, legatumMap: map } = window as unknown as GameWindow;
        const s = legatum.getState();
        const scout = s.views![s.seat].units.find((unit) => unit.id === s.selection?.id)!;
        const canvas = document.querySelector('[data-game-map]')!;
        const at = map.toScreen(scout.pos);
        map.camera.x += (at.x - canvas.clientWidth / 2) / map.camera.zoom;
        map.camera.y += (at.y - canvas.clientHeight / 3) / map.camera.zoom;
        map.redraw();
        await new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done())));
      });
      const advisor = page.getByTestId('advisor');
      const legend = page.locator('.minimap .lens-legend');
      await expect(advisor).toHaveAttribute('data-advisor-id', /^unit:/);
      await expect(legend).toBeVisible();
      // The docked legend is positioned above the lens bar and has its own bounds.
      await expect.poll(() => legend.evaluate((el) => {
        const a = document.querySelector('.advisor-card')!.getBoundingClientRect(), b = el.getBoundingClientRect();
        return a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
      }), { message: 'The docked Settle legend must leave the Advisor card clear' }).toBe(false);
      await advisor.getByRole('button', { name: 'Not now', exact: true }).tap({ trial: true });
      await legend.getByRole('button', { name: 'Inspect best spot', exact: true }).tap({ trial: true });
      await page.screenshot({ path: testInfo.outputPath(`${look}-${size.width}-settle-after-zoom.png`) });
    }
    await assertDockClear();
    expect(errors).toEqual([]);
  });
});

test.describe('phone lens chooser', () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  test('shows the Yields note and remembers the overlay when switching lenses', async ({ page }) => {
    await startWithAdvisor(page, undefined, true);
    const group = page.getByRole('radiogroup', { name: 'Map lens', exact: true });
    const toggle = page.getByRole('button', { name: /^Lens: / });
    await toggle.tap();
    const box = overlayBox(page, 'Yields');
    await box.tap();
    await expect(box).toBeChecked();
    await expect(page.getByTestId('lens-note')).toHaveText(yieldLegend);
    await group.getByRole('radio', { name: 'Settle', exact: true }).tap();
    await expect(toggle).toHaveText('Lens: Settle · Yields');
    await expect(group).toBeHidden();
    await toggle.tap();
    await expect(box).toBeChecked();
    await expect(page.getByTestId('lens-note')).toHaveText(yieldLegend);
  });
});

// Playtest 8.4: "when i press the settle button it doesn't appear to do anything". With no Settler on the
// map the lens drew nothing; it now washes the explored land and ranks three sites from the capital.
for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) test.describe(`settle lens without a Settler ${size.width}x${size.height}`, () => {
  test.use({ viewport: size });
  test('washes the explored map and marks the best sites', async ({ page }, testInfo) => {
    const errors: string[] = [];
    page.on('pageerror', (e) => errors.push(e.message));
    // Mid-game fixture: the whole island explored, three cities of yours, no Settler anywhere.
    const game = coreFixture(hallFixture('buildable').fixture);
    await page.addInitScript((game) => {
      if (!location.protocol.startsWith('http')) return;
      localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 12, names: ['Ada'], savedAt: new Date().toISOString(), game }));
      localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
    }, game);
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Continue/ }).click();
    await expect(page.getByTestId('turn-number')).toHaveText('12');
    await expect(page.locator('.loading-screen')).toHaveCount(0);
    const hasSettler = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      s.select(null);
      return v.units.some((u) => u.owner === v.me && u.kind === 'Settler');
    });
    expect(hasSettler).toBe(false);
    // Dismiss any celebration and the hint so the map is bare.
    for (let i = 0; i < 4 && await page.locator('.moment-card:not(.losses-card)').first().isVisible(); i++) await page.keyboard.press('Escape');
    const group = page.getByRole('radiogroup', { name: 'Map lens', exact: true });
    await page.mouse.move(500, 20);
    await page.evaluate(() => {
      const c = document.querySelector<HTMLCanvasElement>('canvas[data-game-map]')!;
      (window as unknown as GameWindow).beforeSettle = c.getContext('2d')!.getImageData(0, 0, c.width, c.height).data;
    });
    await group.getByRole('radio', { name: 'Settle', exact: true }).click();
    await expect(page.locator('[data-settle-rank]')).toHaveText(['Best spot', '#2', '#3']);
    await page.mouse.move(500, 20);
    await page.waitForTimeout(500);
    // Candidates render: the wash changes a large share of the map's pixels, and visibly so.
    const changed = await page.evaluate(() => {
      const c = document.querySelector<HTMLCanvasElement>('canvas[data-game-map]')!;
      const before = (window as unknown as GameWindow).beforeSettle!;
      const after = c.getContext('2d')!.getImageData(0, 0, c.width, c.height).data;
      let n = 0;
      for (let i = 0; i < before.length; i += 4) if (Math.abs(before[i] - after[i]) + Math.abs(before[i + 1] - after[i + 1]) + Math.abs(before[i + 2] - after[i + 2]) > 30) n++;
      return n / (before.length / 4);
    });
    expect(changed).toBeGreaterThan(0.1);
    // Hovering still explains why, and the legend says where travel is counted from.
    await page.locator('[data-settle-rank="1"]').click();
    await expect(page.getByLabel('Settlement suitability').locator('[data-settle-band]')).toHaveText(/^(Poor|Fair|Good|Great|Exceptional) spot for a city: /);
    await expect(page.getByLabel('Settlement suitability').locator('[data-settle-route]')).toContainText('Best spot');
    await expect(page.locator('.settle-legend p').first()).toContainText('Better places to found a city are darker green');
    await expect(page.getByText('Travel is counted from your capital')).toBeVisible();
    await page.screenshot({ path: testInfo.outputPath(`settle-no-settler-${size.width}x${size.height}.png`) });
    expect(errors).toEqual([]);
  });
});
