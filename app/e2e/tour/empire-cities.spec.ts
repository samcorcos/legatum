// The Cities section of the Empire view (issue 4798): a few cities and 25 in provinces, a build chosen without leaving, and every column.
// `EmpireCities.test.tsx` runs everywhere; this needs a graphics card.
import { test, expect } from '../fixtures';
import { changeView, MAP_ARGS, needsTheMap, openEmpire, share, zoom } from './empireMap';
import { shot, SIZES } from './helpers';

needsTheMap();
test.use({ channel: 'chromium', launchOptions: { args: MAP_ARGS } });

for (const size of SIZES) test.describe(`the Empire view's Cities ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  test.setTimeout(180_000);

  test('a few cities, a build chosen from the list, 25 cities in provinces, and every column', async ({ page }) => {
    await openEmpire(page, 'p892-race-panel-t203', 203);
    await page.keyboard.press('c');
    const rows = page.getByTestId('empire-city'), panel = page.locator('.ep-body');
    await expect(rows.first()).toBeVisible();
    await expect(page.getByTestId('cities-overview')).toHaveCount(0);
    await shot(page, size, 'empire-cities');

    // Two cities with nothing to build stand after the one under attack. A build in one opens the other, and the view stays.
    await changeView(page, (v) => {
      for (const c of v.cities.filter((c) => c.owner === v.me && c.name !== 'Lucerne').slice(0, 2)) Object.assign(c.detail!, { producing: null, production_queue: [], production_stall: null });
    });
    await expect(page.locator('.ec-table .needs')).toHaveCount(3);
    await rows.nth(1).click();
    const city = page.locator('.city-panel .cp-name'), first = await city.textContent();
    await shot(page, size, 'empire-cities-choose');
    await page.locator('.city-panel .production-choice:not(.unavailable) .prod-build, .city-panel .production-choice:not(.unavailable) button').filter({ hasText: 'Build' }).first().click();
    await expect(city).not.toHaveText(first!);
    await expect(page.locator('.ec-table .needs')).toHaveCount(2);
    expect(await share(page)).toBe(1);
    await page.keyboard.press('Escape');

    await changeView(page, (v) => {
      // Each on a tile of its own: the 3D map refuses two cities on one.
      const free = v.tiles.flatMap((t, i) => {
        const r = Math.floor(i / v.width), pos = { q: i % v.width - Math.floor(r / 2), r };
        return t.owner === v.me && t.terrain !== 'Ocean' && t.terrain !== 'Coast' && !v.cities.some((c) => c.pos.q === pos.q && c.pos.r === pos.r) ? [pos] : [];
      });
      const own = v.cities.filter((c) => c.owner === v.me), names = ['Lausanne', 'Winterthur', 'Schaffhausen', 'Fribourg', 'Solothurn', 'Bellinzona', 'Rapperswil', 'Chur', 'Sion', 'Aarau', 'Zug', 'Schwyz', 'Altdorf', 'Glarus', 'Herisau', 'Liestal', 'Arbon'];
      for (let i = 0; own.length + i < 25; i++) v.cities.push({ ...structuredClone(own[i % own.length]!), id: 9000 + i, pos: free[i * 2]!, name: names[i]!, is_capital: false });
      const all = v.cities.filter((c) => c.owner === v.me), of = (k: number) => all.slice(5 + 5 * k, 10 + 5 * k);
      v.provinces = { hand_run: all.slice(0, 5).map((c) => c.id), free_choice: true, next_name: null, replacements: [], offer: false,
        provinces: ['Thurgau', 'Engadin', 'Ticino', 'Graubünden'].map((name, k) => ({ id: k + 1, name, focus: (['Balanced', 'Industry', 'Gold', 'Science'] as const)[k]!, cities: of(k).map((c) => c.id) })) };
      for (let k = 0; k < 4; k++) for (const c of of(k)) c.detail!.province = k + 1;
    });
    await expect(rows).toHaveCount(25);
    expect(await panel.evaluate((b) => b.scrollWidth - b.clientWidth)).toBe(0);
    await page.locator('.ec-focus').first().click();
    await expect(page.getByTestId('province-focus')).toBeVisible();
    await shot(page, size, 'empire-cities-25');

    // The wide table takes room from the map, which still shows all the land and never starts to change back.
    const before = await zoom(page);
    const wider = page.getByRole('button', { name: 'All columns' });
    await expect(wider).toBeInViewport();
    await wider.evaluate((button: HTMLElement) => {
      const w = window as unknown as { leastShare: number; legatumMap: { camera: { table?: { empire?: number } } } };
      w.leastShare = 1;
      const watch = () => { w.leastShare = Math.min(w.leastShare, w.legatumMap.camera.table?.empire ?? 0); requestAnimationFrame(watch); };
      watch();
      button.click();
    });
    await expect.poll(async () => (await page.locator('.empire-panel').boundingBox())!.width).toBe(560);
    expect(await page.evaluate(() => (window as unknown as { leastShare: number }).leastShare)).toBe(1);
    expect(await zoom(page)).toBeLessThanOrEqual(before);
    await panel.evaluate((b) => b.scrollTo(0, 0));
    await shot(page, size, 'empire-cities-all-columns');
    await page.getByRole('button', { name: 'Fewer columns' }).click();
    await expect.poll(() => zoom(page)).toBeCloseTo(before, 5);
  });
});
