import type { useGame } from '../src/store';
import { test, expect, skipPeopleIntro } from './fixtures';
import { setMapSeed } from './mapSeed';
import { openSaveFile } from './autosave';
import { hexPoint } from './tour/helpers';

type GameWindow = Window & { legatum: typeof useGame };

type Box = { x: number; y: number; width: number; height: number };

function rectsOverlap(a: Box, b: Box): boolean {
  return a.x < b.x + b.width && a.x + a.width > b.x && a.y < b.y + b.height && a.y + a.height > b.y;
}

test('720x600: a spectator\'s bar covers neither the minimap nor the turn dock', async ({ browser, baseURL, watchErrors }) => {
  const context = await browser.newContext({ baseURL, viewport: { width: 720, height: 600 } });
  watchErrors(context);
  await context.addInitScript(skipPeopleIntro);
  const page = await context.newPage();
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).click();
  // A new game selects the capital, and an open city hides the minimap.
  await expect(page.locator('.city-panel')).toBeVisible({ timeout: 60_000 });
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
  await expect(page.locator('.minimap')).toBeVisible();
  // The bar an eliminated player gets, without playing a game to elimination.
  await page.evaluate(() => {
    const store = (window as unknown as GameWindow).legatum;
    store.setState((s) => ({ spectator: { ...s.spectator, unlocked: true, perspective: 'god' } }));
  });
  await expect(page.getByTestId('spectator-bar')).toBeVisible();
  await expect.poll(async () => rectsOverlap((await page.locator('.minimap').boundingBox())!, (await page.getByTestId('spectator-bar').boundingBox())!)).toBe(false);
  expect(rectsOverlap((await page.getByTestId('turn-action-dock').boundingBox())!, (await page.getByTestId('spectator-bar').boundingBox())!)).toBe(false);
  // At 1000 px the bar takes the minimap's place under an open unit card: the minimap hides.
  await page.setViewportSize({ width: 1000, height: 600 });
  await page.evaluate(() => {
    const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!;
    s.select({ kind: 'unit', id: v.units.find((u) => u.owner === v.me)!.id });
  });
  await expect(page.locator('.unit-panel')).toBeVisible();
  await expect(page.locator('.minimap')).toBeHidden();
  expect(rectsOverlap((await page.locator('.unit-panel').boundingBox())!, (await page.getByTestId('spectator-bar').boundingBox())!)).toBe(false);
  await context.close();
});

test('a watcher\'s tile card leaves both the playback bar and turn dock clear', async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 600 });
  await openSaveFile(page, 'sidebar-mid-t117.current.legatum.gz', { waitTurn: 117, timeout: 60_000, hints: false });
  await page.evaluate(() => (window as unknown as GameWindow).legatum.setState((s) => ({ selection: null, spectator: { ...s.spectator, unlocked: true, perspective: 'god' } })));
  const bar = page.getByTestId('spectator-bar');
  await expect(bar).toBeVisible();
  const frameCity = async (city: number) => {
    const pos = await page.evaluate((city) => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!;
      const pos = v.cities.filter((c) => c.owner === v.me)[city].pos;
      s.jumpTo(pos);
      return pos;
    }, city);
    await hexPoint(page, pos); // Wait for the camera glide to settle before hovering.
  };
  // At 720px the card cleared the bar by landing on Promote veteran instead (#2535).
  await page.setViewportSize({ width: 720, height: 600 });
  const dock = page.getByTestId('turn-action-dock');
  await expect(dock).toBeVisible();
  await frameCity(0);
  for (const [x, y] of [[260, 230], [340, 230], [340, 360]]) {
    await page.mouse.move(x, y);
    const card = page.locator('.tilecard');
    await expect(card).toBeVisible();
    await expect.poll(async () => {
      const [tile, playback, turn] = await Promise.all([card.boundingBox(), bar.boundingBox(), dock.boundingBox()]);
      return { bar: rectsOverlap(tile!, playback!), dock: rectsOverlap(tile!, turn!) };
    }, { message: `720×600 tile card overlap at (${x}, ${y})` }).toEqual({ bar: false, dock: false });
    await page.mouse.move(5, 5);
    await expect(card).toBeHidden();
  }
  await page.setViewportSize({ width: 1000, height: 600 });
  // Each of these framed a city's tall card over the bar.
  for (const [city, x, y] of [[0, 427, 535], [1, 571, 500], [2, 679, 500]]) {
    await frameCity(city);
    await page.mouse.move(x, y);
    const card = page.locator('.tilecard');
    await expect(card).toBeVisible();
    await expect.poll(async () => rectsOverlap((await card.boundingBox())!, (await bar.boundingBox())!)).toBe(false);
    await page.mouse.move(5, 5);
  }
});

for (const touch of [false, true]) test(`${touch ? 'touch' : 'mouse'}: a long report and the minimap never overlap, nor does the spectator bar with either`, async ({ browser, baseURL, watchErrors }, info) => {
  test.setTimeout(120_000);
  const context = await browser.newContext({ baseURL, viewport: { width: 1000, height: 600 }, hasTouch: touch, isMobile: touch });
  watchErrors(context);
  await context.addInitScript(skipPeopleIntro);
  const page = await context.newPage();
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).click();
  // A new game selects the capital, and an open city hides the minimap.
  await expect(page.locator('.city-panel')).toBeVisible({ timeout: 60_000 });
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
  await expect(page.locator('.minimap')).toBeVisible();
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  const clash = () => page.evaluate(() => {
    const box = (q: string) => { const e = document.querySelector(q); return e && getComputedStyle(e).visibility !== 'hidden' ? e.getBoundingClientRect() : null; };
    const parts = { report: box('.report'), minimap: box('.minimap'), bar: box('.spectator-bar') };
    const names = Object.keys(parts) as (keyof typeof parts)[];
    return names.flatMap((a, i) => names.slice(i + 1).filter((b) => {
      const p = parts[a], q = parts[b];
      return p && q && p.left < q.right && p.right > q.left && p.top < q.bottom && p.bottom > q.top;
    }).map((b) => `${a} over ${b}`));
  });
  for (const spectating of [false, true]) for (const kind of ['unit', 'city'] as const) {
    await page.evaluate(({ spectating, kind }) => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = s.views![s.seat]!;
      const line = (i: number) => ({ category: 'cities' as const, text: `City ${i} grew`, details: [], at: null, players: [v.me], weight: 1 as const, tone: 'neutral' as const });
      store.setState({ spectator: { ...s.spectator, unlocked: spectating, perspective: 'god' }, reportOpen: true,
        report: { turn: 1, hash: '', events: s.views!.map(() => []), lines: s.views!.map(() => Array.from({ length: 30 }, (_, i) => line(i))) } });
      s.select({ kind, id: (kind === 'unit' ? v.units.filter((u) => u.kind === 'Scout') : v.cities).find((o) => o.owner === v.me)!.id });
    }, { spectating, kind });
    for (const [width, height] of touch ? [[768, 1024], [1024, 768]] : [[720, 600], [980, 600], [1000, 600], [1181, 700], [1240, 800], [1280, 800], [1400, 1000], [1411, 800], [1412, 1000], [1440, 900]]) {
      await page.setViewportSize({ width: width!, height: height! });
      await expect.poll(clash, { message: `${width}x${height}, ${kind} open${spectating ? ', spectating' : ''}` }).toEqual([]);
      if (width === 1000 || touch) await page.screenshot({ path: info.outputPath(`${width}-${kind}${spectating ? '-spectating' : ''}.png`) });
    }
    // The Settle legend moves the minimap beside a unit panel on every screen, touch ones too.
    if (kind === 'unit') {
      if (!touch) await page.setViewportSize({ width: 1000, height: 600 });
      await page.evaluate(() => (window as unknown as GameWindow).legatum.setState({ reportOpen: false }));
      // The bar and a unit together hide the lens buttons: turn Settle on first, then select the unit again.
      const scout = await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().selection);
      await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
      await page.getByRole('radio', { name: 'Settle', exact: true }).click();
      await page.evaluate((was) => (window as unknown as GameWindow).legatum.getState().select(was), scout);
      await expect(page.locator('.lens-legend')).toBeVisible();
      await page.evaluate(() => (window as unknown as GameWindow).legatum.setState({ reportOpen: true }));
      await expect(page.locator('.report')).toBeVisible();
      await expect.poll(clash, { message: 'unit open with the Settle legend' }).toEqual([]);
      await page.evaluate(() => (window as unknown as GameWindow).legatum.setState({ reportOpen: false }));
      await page.getByRole('radio', { name: 'Default', exact: true }).click();
    }
    // With the report closed the minimap is back under a Scout's card. The bar and an open city hide it.
    const { width, height } = page.viewportSize()!;
    await page.evaluate(() => (window as unknown as GameWindow).legatum.setState({ reportOpen: false }));
    await expect(page.locator('.minimap')).toBeVisible({ visible: kind === 'unit' && (!spectating || height > 1120 || width < 961) });
    await expect.poll(clash, { message: `${kind} open, report closed` }).toEqual([]);
  }
  await context.close();
});

test('touch tablet: the city numbers, turn buttons, research and unit orders keep their labels inside', async ({ browser, baseURL, watchErrors }) => {
  const context = await browser.newContext({ baseURL, viewport: { width: 1024, height: 768 }, hasTouch: true, isMobile: true });
  watchErrors(context);
  await context.addInitScript(skipPeopleIntro);
  const page = await context.newPage();
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).click();
  // A new game selects the capital, and an open city hides the minimap.
  await expect(page.locator('.city-panel')).toBeVisible({ timeout: 60_000 });
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
  await expect(page.locator('.minimap')).toBeVisible();
  await page.evaluate(() => {
    const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!;
    s.select({ kind: 'city', id: v.cities.find((c) => c.owner === v.me)!.id });
  });
  for (const [width, height] of [[1024, 768], [768, 1024]]) {
    await page.setViewportSize({ width: width!, height: height! });
    await expect(page.locator('.cp-meta')).toBeVisible();
    await expect.poll(() => page.locator('.cp-meta, .cp-meta .tip-trigger, .touch-turn-controls .btn').evaluateAll((all) =>
      all.filter((e) => e.scrollWidth > e.clientWidth).map((e) => e.textContent)), { message: `${width}x${height}` }).toEqual([]);
  }
  // The research cell stays on one row inside the bar, and a unit's paired orders stay inside their buttons and panel (#2535).
  await page.evaluate(() => {
    const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!;
    s.editOrders((orders) => [...orders, { type: 'SetResearchQueue', techs: v.research.available.slice(0, 3).map((t) => t.tech) }]);
    s.select({ kind: 'unit', id: v.units.find((u) => u.owner === v.me)!.id });
  });
  for (const [width, height] of [[1024, 768], [768, 1024]]) {
    await page.setViewportSize({ width: width!, height: height! });
    await expect(page.locator('.act-pair')).toBeVisible();
    await expect(page.locator('.research-chip-plan > span')).toHaveCount(2);
    // The year stands in the middle of its cell.
    await expect.poll(() => page.evaluate(() => {
      const mid = (s: string) => { const r = document.querySelector(s)!.getBoundingClientRect(); return r.top + r.height / 2; };
      return Math.abs(mid('.topbar .turn-year') - mid('.topbar'));
    })).toBeLessThan(2);
    await expect.poll(() => page.evaluate(() => {
      const spills = (inner: string, outer: string, scrolls = false) => [...document.querySelectorAll(inner)].filter((e) => {
        const a = e.getBoundingClientRect(), b = e.closest(outer)!.getBoundingClientRect();
        return a.width > 0 && (a.left < b.left || a.right > b.right || (!scrolls && (a.top < b.top || a.bottom > b.bottom)));
      }).map((e) => `${e.className} "${e.textContent}"`);
      return [...spills('.research-chip > *', '.topbar'), ...spills('.act-pair .act > *', '.act'), ...spills('.act-pair button', '.unit-panel-body', true)];
    }), { message: `${width}x${height}` }).toEqual([]);
  }
  await context.close();
});

test.describe('AI-vs-AI observer timelapse & layout at 1000x600', () => {
  test('a selected city hides the minimap and stays clear of the observer bar, and Clean hides minimap/report until Escape', async ({ browser, baseURL, watchErrors }) => {
    const context = await browser.newContext({ baseURL, viewport: { width: 1000, height: 600 } });
    watchErrors(context);
    await context.addInitScript(skipPeopleIntro);
    const page = await context.newPage();

    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await setMapSeed(page, '424242');
    await page.getByLabel('Seat 1 type').selectOption('ai');
    await page.getByRole('button', { name: /Watch AI vs AI/i }).click();

    await expect(page.getByTestId('observer-bar')).toBeVisible({ timeout: 60_000 });
    await expect(page.locator('.loading-screen')).toHaveCount(0);

    // An observer's Turn report control stands alone over the map, so it carries its own backing (#2535).
    const reopen = page.locator('.turn-action-dock > .last-turn');
    const backing = () => reopen.evaluate((e) => getComputedStyle(e).backgroundColor);
    expect(await backing()).not.toMatch(/rgba\(0, 0, 0, 0\)|transparent/);
    await reopen.hover();
    expect(await backing(), 'the backing stays under the pointer').not.toMatch(/rgba\(0, 0, 0, 0\)|transparent/);
    await page.mouse.move(0, 0);

    // 0. Clicking 1x speed select keeps focus on the select (regression: returnFocusAfterPointer used to steal focus)
    const speedSel = page.getByTestId('obs-speed');
    await speedSel.click();
    await expect(speedSel).toBeFocused();
    await speedSel.selectOption('4');
    await expect(speedSel).toHaveValue('4');

    // ArrowRight pans the map instead of stepping the turn forward.
    await page.locator('[data-game-map]').focus();
    await page.keyboard.press('ArrowRight');
    await expect(page.getByTestId('turn-number')).toHaveText('1');

    // An observer owns nothing: a unit's panel names its empire.
    await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      s.select({ kind: 'unit', id: s.views![s.seat]!.units[0]!.id });
    });
    await expect(page.locator('.unit-panel .up-owner')).toBeVisible();
    await expect(page.locator('.unit-panel')).not.toContainText(/\bYou\b|teammate|Commanded by/);

    // 1. Select a visible city in ordinary Observer mode: the minimap hides, and the panel ends above the toolbar where it reaches that corner.
    const selectedCityId = await page.evaluate(() => {
      const store = (window as unknown as GameWindow).legatum;
      const s = store.getState();
      const city = s.views?.[s.seat]?.cities[0];
      if (!city) return null;
      s.select({ kind: 'city', id: city.id });
      return city.id;
    });
    expect(selectedCityId).not.toBeNull();
    await expect(page.locator('.city-panel')).toBeVisible();
    await expect(page.locator('.minimap')).toBeHidden();

    // At 1000 px and in narrower windows; up to 980 px the bar sits under the panel, on one row and clear of the window's edge (#2535).
    for (const width of [1000, 970, 860, 720]) {
      await page.setViewportSize({ width, height: 600 });
      await expect.poll(async () => {
        const bar = (await page.locator('.observer-bar').boundingBox())!;
        return bar.height < 50 && bar.x >= 12 && bar.x + bar.width <= width - 12;
      }, { message: `${width}: the observer bar is one row, inside the window` }).toBe(true);
      // Pinned at both ends it cut Rec off at 720 px and left blank paper after it in wider windows.
      const spare = await page.locator('.observer-bar').evaluate((e) => e.getBoundingClientRect().right - e.lastElementChild!.getBoundingClientRect().right);
      expect(spare, `${width}: the bar ends just after its last control`).toBeGreaterThan(0);
      expect(spare, `${width}: the bar ends just after its last control`).toBeLessThan(14);
      await expect.poll(async () => {
        const [city, bar] = await Promise.all(['.city-panel', '.observer-bar'].map((q) => page.locator(q).boundingBox()));
        return rectsOverlap(city!, bar!);
      }, { message: `${width}: the city panel is clear of the bar` }).toBe(false);
      // A report long enough to fill its height stops above the bar's controls.
      await page.evaluate(() => {
        const store = (window as unknown as GameWindow).legatum, s = store.getState();
        const line = (i: number) => ({ category: 'cities' as const, text: `City ${i} grew`, details: [], at: null, players: [0], weight: 1 as const, tone: 'neutral' as const });
        const lines = s.views!.map(() => Array.from({ length: 30 }, (_, i) => line(i)));
        store.setState({ report: { turn: 1, hash: '', events: s.views!.map(() => []), lines }, reportOpen: true });
      });
      await expect(page.locator('.report')).toBeVisible();
      await expect.poll(async () => rectsOverlap((await page.locator('.report').boundingBox())!, (await page.locator('.observer-bar').boundingBox())!),
        { message: `${width}: a long report is clear of the observer bar` }).toBe(false);
      await expect(page.locator('.minimap'), `${width}: no strip of minimap shows under the report`).toBeHidden();
      await page.evaluate(() => (window as unknown as GameWindow).legatum.setState({ report: null, reportOpen: false }));
      expect(await page.locator('.lr-track').evaluate((e) => e.scrollWidth - e.clientWidth), `${width}: every portrait is whole`).toBeLessThanOrEqual(0);
    }
    await page.setViewportSize({ width: 1000, height: 600 });

    // 2. Clean mode hides the minimap, city panel, and turn report even if L is pressed after a turn step.
    await page.getByTestId('obs-clean-hud').click();
    await expect(page.getByTestId('obs-clean-pill')).toBeVisible();
    await page.getByTestId('obs-step-forward').click();
    await expect(page.getByTestId('obs-clean-pill')).toContainText('Turn 2');
    await page.keyboard.press('l');
    await expect(page.locator('.minimap')).toBeHidden();
    await expect(page.locator('.report')).toBeHidden();

    // 3. Escape exits Clean mode and, with no city open, restores both minimap and L turn-report toggling.
    await page.keyboard.press('Escape');
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await expect(page.locator('.minimap')).toBeVisible();
    await page.keyboard.press('l');
    await expect(page.locator('.report')).toBeVisible();

    await context.close();
  });
});
