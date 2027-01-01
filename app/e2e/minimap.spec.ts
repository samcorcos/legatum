import { expectRaceWhole, meetEveryone } from './tour/helpers';
import type { Browser, Page } from '@playwright/test';
import type { useGame } from '../src/store';
import { test, expect, skipPeopleIntro } from './fixtures';
import { auditOverlaySlots } from './layoutAudit';
import { setMapSeed } from './mapSeed';
import { openRivals } from './rivalsDrawer';

// Playtest 3, G5: a Civ-style minimap. Desktop and tablets get a corner panel under or beside the
// turn dock.

type Cam = { x: number; y: number; zoom: number };
type GameWindow = Window & { legatum: typeof useGame; legatumMap: { camera: Cam } };

type Watch = (context: import('@playwright/test').BrowserContext) => void;

async function start(browser: Browser, baseURL: string | undefined, watchErrors: Watch, size: { width: number; height: number }, touch = false) {
  const context = await browser.newContext({ baseURL, viewport: size, hasTouch: touch });
  watchErrors(context);
  // A context of its own: it needs the shared setup that skips the people's introduction, as the page fixture does.
  await context.addInitScript(skipPeopleIntro);
  await context.addInitScript(() => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  });
  const page = await context.newPage();
  await page.goto('/?client=wasm');
  const press = (name: RegExp) => touch ? page.getByRole('button', { name }).tap() : page.getByRole('button', { name }).click();
  await press(/^Single Player/);
  // A new lobby has 6 empires; these checks are about a full table of 8, so add the last two.
  for (let i = 0; i < 2; i++) await press(/^\+ Add an AI empire/);
  await setMapSeed(page, '424242');
  await press(/^Start game/);
  await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  return { context, page };
}

/** Overlay slots that intersect, ignoring the full-screen map canvas layers the HUD floats over on desktop and tablet. */
const overlaps = async (page: Page) => (await auditOverlaySlots(page))
  .filter((i) => !/^(map-viewport|counter-flight|map-compass)\b/.test(i.where) && !/^(map-viewport|counter-flight|map-compass):/.test(i.detail));

async function expectOwnRaceRow(page: Page, { allRows }: { allRows: boolean }) {
  await openRivals(page);
  if (allRows) {
    await meetEveryone(page);
    await expect(page.locator('.rv-row')).toHaveCount(8);
  }
  await expect(page.locator('.rv-row.mine')).toBeVisible();
  await expect(page.getByTestId('minimap-canvas')).toBeVisible();
  await expectRaceWhole(page);
}

const camera = (page: Page) => page.evaluate(() => ({ ...(window as unknown as GameWindow).legatumMap.camera }));

test('desktop minimap: visible in the corner, click and drag move the map, shortcuts still work, collapse is remembered', async ({ browser, baseURL, watchErrors }) => {
  const { context, page } = await start(browser, baseURL, watchErrors, { width: 1440, height: 900 });
  try {
    const panel = page.getByRole('region', { name: 'Minimap' });
    const canvas = panel.getByTestId('minimap-canvas');
    // A new game selects the capital, and an open city hides the minimap.
    await expect(page.locator('.city-panel')).toBeVisible();
    await expect(canvas).toBeHidden();
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await expect(page.locator('.city-panel')).toHaveCount(0);
    await expect(canvas).toBeVisible();
    // Bottom-left corner with docked lens controls along the top edge, clear of every other overlay.
    const box = (await panel.boundingBox())!;
    expect(box.x).toBeLessThanOrEqual(24);
    expect(box.y + box.height).toBeLessThanOrEqual(900 - 8);
    expect(await overlaps(page)).toEqual([]);
    await expect(canvas).toHaveCSS('cursor', 'pointer');
    await expect(panel.locator('.lens-bar button')).toHaveText(['Default', 'Settle', 'YieldsY', 'PinsN']);

    // Click: the main map jumps there.
    const c = (await canvas.boundingBox())!;
    const before = await camera(page);
    await canvas.click({ position: { x: c.width * 0.08, y: c.height * 0.5 } });
    await expect.poll(async () => (await camera(page)).x).toBeLessThan(before.x - 200);
    const left = await camera(page);

    // Drag: the map follows the pointer across the minimap.
    await page.mouse.move(c.x + c.width * 0.1, c.y + c.height * 0.5);
    await page.mouse.down();
    await page.mouse.move(c.x + c.width * 0.5, c.y + c.height * 0.5, { steps: 4 });
    const mid = await camera(page);
    await page.mouse.move(c.x + c.width * 0.9, c.y + c.height * 0.5, { steps: 4 });
    await page.mouse.up();
    const right = await camera(page);
    expect(mid.x).toBeGreaterThan(left.x + 100);
    expect(right.x).toBeGreaterThan(mid.x + 100);

    // The minimap never keeps the keyboard: the map has focus and the arrow keys still pan.
    await expect(page.locator('[data-game-map]')).toBeFocused();
    await page.keyboard.down('ArrowUp');
    await page.waitForTimeout(250);
    await page.keyboard.up('ArrowUp');
    expect((await camera(page)).y).toBeLessThan(right.y - 20);

    // Collapse is remembered on this device, and the docked Lens strip stays accessible while collapsed.
    await panel.getByRole('button', { name: 'Hide minimap' }).click();
    await expect(canvas).toHaveCount(0);
    await expect(panel.getByRole('button', { name: 'Show minimap' })).toBeVisible();
    await expect(panel.locator('.lens-bar button')).toHaveText(['Default', 'Settle', 'YieldsY', 'PinsN']);
    await page.reload();
    await page.getByRole('button', { name: /^Continue/ }).click();
    await expect(page.getByTestId('turn-number')).toHaveText('1');
    await expect(page.getByRole('button', { name: 'Show minimap' })).toBeVisible();
    await page.getByRole('button', { name: 'Show minimap' }).click();
    await expect(page.getByTestId('minimap-canvas')).toBeVisible();
  } finally {
    await context.close();
  }
});

for (const { size, touch, allRows } of [
  { size: { width: 1440, height: 900 }, touch: false, allRows: true },
  { size: { width: 1024, height: 768 }, touch: true, allRows: false },
]) {
  test(`${size.width}×${size.height} with the minimap: your own race row is never clipped${allRows ? ', and all eight rows fit' : ''}`, async ({ browser, baseURL, watchErrors }) => {
    const { context, page } = await start(browser, baseURL, watchErrors, size, touch);
    try {
      await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null)); // An open city hides the minimap.
      await expectOwnRaceRow(page, { allRows });
      expect(await overlaps(page)).toEqual([]);
    } finally {
      await context.close();
    }
  });
}

test('desktop minimap: the viewport frame follows panning and zooming of the main map', async ({ browser, baseURL, watchErrors }) => {
  const { context, page } = await start(browser, baseURL, watchErrors, { width: 1440, height: 900 });
  try {
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    const canvas = page.getByTestId('minimap-canvas');
    await expect(canvas).toBeVisible();
    const pixels = () => canvas.evaluate((el: HTMLCanvasElement) => el.toDataURL());
    const first = await pixels();
    await page.locator('[data-game-map]').focus();
    await page.keyboard.down('ArrowRight');
    await page.waitForTimeout(300);
    await page.keyboard.up('ArrowRight');
    await expect.poll(pixels).not.toBe(first);
    const panned = await pixels();
    const map = (await page.locator('[data-game-map]').boundingBox())!;
    await page.mouse.move(map.x + map.width / 2, map.y + map.height / 2);
    await page.mouse.wheel(0, 400);
    await expect.poll(pixels).not.toBe(panned);
  } finally {
    await context.close();
  }
});

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`${size.width}x${size.height}: Whole map shows all the explored land clear of the panels, and a second press goes back`, async ({ browser, baseURL, watchErrors }) => {
    const { context, page } = await start(browser, baseURL, watchErrors, size);
    try {
      // A new game selects the capital, which hides the minimap and its button. A Scout keeps them.
      await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!;
        s.select({ kind: 'unit', id: v.units.find((u) => u.owner === v.me && u.kind === 'Scout')!.id });
      });
      const button = page.getByRole('region', { name: 'Minimap' }).getByTestId('whole-map');
      const settled = async () => { let last = ''; await expect.poll(async () => { const now = JSON.stringify(await camera(page)), same = now === last; last = now; return same; }, { intervals: [200] }).toBe(true); };
      // The map moves clear of an open panel a moment after it loads (#4892). Moving it yourself ends that.
      await page.locator('[data-game-map]').focus();
      await page.keyboard.down('ArrowRight');
      await page.waitForTimeout(250);
      await page.keyboard.up('ArrowRight');
      await settled();
      const left = await camera(page), selected = await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().selection);
      expect(selected).not.toBeNull();
      await button.click();
      await expect(button).toContainText('Go back');
      await settled();
      expect(await camera(page)).not.toEqual(left);
      expect(await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().selection)).toEqual(selected);
      expect(await overlaps(page)).toEqual([]);
      // The key goes back, to the exact place and zoom.
      await page.keyboard.press('m');
      await expect(button).toContainText('Whole map');
      await settled();
      expect(await camera(page)).toEqual(left);
    } finally {
      await context.close();
    }
  });
}

for (const size of [{ width: 1024, height: 768 }, { width: 1366, height: 1024 }]) {
  test(`tablet ${size.width}×${size.height}: the minimap sits beside the turn dock without overlapping anything`, async ({ browser, baseURL, watchErrors }) => {
    const { context, page } = await start(browser, baseURL, watchErrors, size, true);
    try {
      const panel = page.getByRole('region', { name: 'Minimap' });
      await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
      await expect(panel.getByTestId('minimap-canvas')).toBeVisible();
      const box = (await panel.boundingBox())!;
      expect(box.y + box.height).toBeLessThanOrEqual(size.height - 8);
      expect(await overlaps(page)).toEqual([]);
      // The end-turn action is untouched in the corner.
      await expect(page.locator('.seatbar .cta').first()).toBeInViewport();
      const before = await camera(page);
      const c = (await panel.getByTestId('minimap-canvas').boundingBox())!;
      // Bottom-left: the hide toggle sits in the top lens strip.
      await page.touchscreen.tap(c.x + c.width * 0.1, c.y + c.height * 0.85);
      await expect.poll(async () => { const now = await camera(page); return Math.hypot(now.x - before.x, now.y - before.y); }).toBeGreaterThan(100);
    } finally {
      await context.close();
    }
  });
}

for (const size of [{ width: 720, height: 600 }, { width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`${size.width}×${size.height}: an open city shows its panel, the race and the turn button, and nothing else over the map`, async ({ browser, baseURL, watchErrors }) => {
    const { context, page } = await start(browser, baseURL, watchErrors, size);
    try {
      const city = page.locator('.city-panel'), missions = page.getByTestId('sidebar-missions'), minimap = page.locator('.minimap'), turn = page.locator('.turn-details');
      const select = (open: boolean) => page.evaluate((open) => {
        const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
        s.select(open ? { kind: 'city', id: v.cities.find((c) => c.owner === v.me)!.id } : null);
      }, open);
      // An order, so This Turn has something routine to list.
      await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
        const scout = v.units.find((u) => u.owner === v.me && u.kind === 'Scout')!;
        s.editOrders((orders) => [...orders, { type: 'SetAutomation', unit: scout.id, automation: 'Explore' }]);
      });
      await select(false);
      for (const part of [minimap, missions, turn]) await expect(part).toBeVisible();
      await select(true);
      await expect(city).toBeVisible();
      for (const part of [minimap, missions, turn]) await expect(part).toBeHidden();
      await expect(page.locator('.leader-ribbon')).toBeVisible();
      await expect(page.locator('.seatbar .cta')).toBeVisible();
      // The panel may use the whole height of the window.
      const dock = (await page.locator('.left-dock').boundingBox())!;
      expect(dock.y + dock.height).toBeGreaterThanOrEqual(size.height - 20);
      expect(await overlaps(page)).toEqual([]);
      // A list the player opened stays, and Y still shows the yields.
      await page.locator('.sidebar-turn-more').evaluate((el: HTMLDetailsElement) => { el.open = true; });
      await expect(turn).toBeVisible();
      await page.locator('[data-game-map]').focus();
      await page.keyboard.press('y');
      await select(false);
      for (const part of [minimap, missions, turn]) await expect(part).toBeVisible();
      await expect(minimap.getByRole('checkbox', { name: /^Yields/ })).toBeChecked();
    } finally {
      await context.close();
    }
  });
}

for (const size of [
  { width: 700, height: 600 },
  { width: 800, height: 600 },
  { width: 1000, height: 600 },
]) {
  test(`desktop ${size.width}x${size.height} with city selected + active Settle: city panel controls remain visible, clickable, and clear of Settle legend`, async ({ browser, baseURL, watchErrors }) => {
    test.setTimeout(90_000);
    const { context, page } = await start(browser, baseURL, watchErrors, size, false);
    try {
      const minimap = page.getByRole('region', { name: 'Minimap' });
      await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
      await minimap.getByRole('radio', { name: 'Settle' }).click();
      await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState();
        const v = s.views![s.seat];
        const c = v.cities.find((x) => x.owner === v.me)!;
        s.select({ kind: 'city', id: c.id });
      });
      const cityPanel = page.locator('.city-panel');
      await expect(cityPanel).toBeVisible();
      // The legend is the key to the colours on the map: it stays, without the minimap under it.
      const legend = minimap.locator('.lens-legend');
      await expect(legend).toBeVisible();
      await expect(minimap.getByTestId('minimap-canvas')).toBeHidden();

      const cityBox = (await cityPanel.boundingBox())!;
      const legendBox = (await legend.boundingBox())!;
      const sidebarBox = (await page.locator('.right-sidebar').boundingBox())!;
      // Zero overlap between .city-panel and .lens-legend.
      const legendOverlapsCity =
        cityBox.x < legendBox.x + legendBox.width &&
        cityBox.x + cityBox.width > legendBox.x &&
        cityBox.y < legendBox.y + legendBox.height &&
        cityBox.y + cityBox.height > legendBox.y;
      expect(legendOverlapsCity, `.lens-legend must not overlap .city-panel at ${size.width}x${size.height}`).toBe(false);
      // Zero overlap between .lens-legend and .right-sidebar.
      const legendOverlapsSidebar =
        sidebarBox.x < legendBox.x + legendBox.width &&
        sidebarBox.x + sidebarBox.width > legendBox.x &&
        sidebarBox.y < legendBox.y + legendBox.height &&
        sidebarBox.y + sidebarBox.height > legendBox.y;
      expect(legendOverlapsSidebar, `.lens-legend must not overlap .right-sidebar at ${size.width}x${size.height}`).toBe(false);

      // A production control inside .city-panel is visible below the sticky header and receives direct pointer hits.
      const prodBtn = cityPanel.locator('.production-choice:not(.unavailable) button.prod').first();
      await prodBtn.evaluate((el) => el.scrollIntoView({ block: 'end' }));
      await expect(prodBtn).toBeVisible();
      const hitCityControl = await prodBtn.evaluate((el) => {
        const b = el.getBoundingClientRect();
        const hit = document.elementFromPoint(b.x + b.width / 2, b.y + b.height / 2);
        return Boolean(hit && (hit === el || el.contains(hit)));
      });
      expect(hitCityControl, `city production button receives direct pointer hits at ${size.width}x${size.height}`).toBe(true);
      if (size.width >= 800) expect(await overlaps(page)).toEqual([]);
      await prodBtn.click();
      // Choosing Turn 1 production can auto-open the next required prompt (e.g. Research); close it before checking Default lens.
      const researchClose = page.locator('dialog[open]').getByRole('button', { name: /^Close/i });
      await researchClose.waitFor({ state: 'visible', timeout: 3_000 }).then(() => researchClose.click(), () => {});

      // Closing the city and switching back to the Default lens restores the minimap canvas cleanly.
      await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
      await minimap.getByRole('radio', { name: 'Default' }).click();
      await expect(legend).toHaveCount(0);
      await expect(minimap.getByTestId('minimap-canvas')).toBeVisible();
    } finally {
      await context.close();
    }
  });

  test(`desktop ${size.width}x${size.height} with unit selected + active Settle: unit panel actions remain visible and clear of Settle legend (#1189)`, async ({ browser, baseURL, watchErrors }) => {
    test.setTimeout(90_000);
    const { context, page } = await start(browser, baseURL, watchErrors, size, false);
    try {
      await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState();
        const v = s.views![s.seat];
        const u = v.units.find((x) => x.owner === v.me && x.kind === 'Scout')!; // The one unit whose short card keeps the minimap at 1000x600.
        s.select({ kind: 'unit', id: u.id });
      });
      const unitPanel = page.locator('.unit-panel');
      await expect(unitPanel).toBeVisible();
      const minimap = page.getByRole('region', { name: 'Minimap' });
      await minimap.getByRole('radio', { name: 'Settle' }).click();
      const legend = minimap.locator('.lens-legend');
      await expect(legend).toBeVisible();

      const unitBox = (await unitPanel.boundingBox())!;
      const legendBox = (await legend.boundingBox())!;
      const sidebarBox = (await page.locator('.right-sidebar').boundingBox())!;
      const legendOverlapsUnit =
        unitBox.x < legendBox.x + legendBox.width &&
        unitBox.x + unitBox.width > legendBox.x &&
        unitBox.y < legendBox.y + legendBox.height &&
        unitBox.y + unitBox.height > legendBox.y;
      expect(legendOverlapsUnit, `.lens-legend must not overlap .unit-panel at ${size.width}x${size.height}`).toBe(false);
      const legendOverlapsSidebar =
        sidebarBox.x < legendBox.x + legendBox.width &&
        sidebarBox.x + sidebarBox.width > legendBox.x &&
        sidebarBox.y < legendBox.y + legendBox.height &&
        sidebarBox.y + sidebarBox.height > legendBox.y;
      expect(legendOverlapsSidebar, `.lens-legend must not overlap .right-sidebar at ${size.width}x${size.height}`).toBe(false);
      if (size.width >= 800) expect(await overlaps(page)).toEqual([]);

      await minimap.getByRole('radio', { name: 'Default' }).click();
      await expect(legend).toHaveCount(0);
      await expect(minimap.getByTestId('minimap-canvas')).toBeVisible();
    } finally {
      await context.close();
    }
  });
}
