// The Cities overview and "where to build this" (user, 2026-10-17: "to find that now I have to click on every single city to
// see how many turns it would take"). Five cities of yours, each different on purpose (src/test/citiesFixture.ts).
// Shots go to test-results/cities-overview/<size>/ for the UI reviewer.
import { mkdir } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { auditLayout } from './layoutAudit';
import { beginGreatDeed, beginWonder } from '../src/test/fixtureEngine';
import { coreFixture } from '../src/test/coreFixture';
import { citiesFixture } from '../src/test/citiesFixture';
import type { useGame } from '../src/store';

type GameWindow = Window & { legatum: typeof useGame };
const SIZES = [{ width: 1000, height: 600 }, { width: 1024, height: 600 }, { width: 1440, height: 900 }];
const out = fileURLToPath(new URL('../test-results/cities-overview/', import.meta.url));

async function load(page: Page, mutate?: (f: ReturnType<typeof citiesFixture>) => void) {
  const f = citiesFixture();
  mutate?.(f);
  await openGame(page, coreFixture(f), { turn: 2, storage: { 'legatum.cities-sort.v1': null }, waitTurn: 2 });
}

interface CityFacts { id: number; name: string; pos: { q: number; r: number }; population: number; production: number; gl: number | null }
const facts = (page: Page) => page.evaluate((): CityFacts[] => {
  const s = (window as unknown as GameWindow).legatum.getState();
  const v = s.views![s.seat];
  return v.cities.filter((c) => c.owner === v.me && c.detail).map((c) => ({
    id: c.id, name: c.name, pos: c.pos, population: c.population, production: c.detail!.yields.total.production,
    gl: c.detail!.options.find((o) => o.item.kind === 'Wonder' && o.item.building === 'GreatLibrary')?.turns ?? null,
  }));
});
const orders = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.orders[s.seat]; });
const select = (page: Page, id: number) => page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true), id);

async function shot(page: Page, size: { width: number; height: number }, name: string, park = true) {
  if (park) await page.mouse.move(size.width - 2, size.height - 2);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  await page.waitForTimeout(400);
  await mkdir(`${out}${size.width}x${size.height}/`, { recursive: true });
  await page.screenshot({ path: `${out}${size.width}x${size.height}/${name}.png`, animations: 'disabled' });
}

/** Bern and Zurich get a Bank and 8 population: all a Stock Exchange needs but Oil. */
function bankCities(f: ReturnType<typeof citiesFixture>) {
  for (const c of f.cities) if (c.owner === 0 && c.buildings.includes('Library')) { c.buildings.push('Market', 'Bank'); c.population = 8; c.producing = { kind: 'Building', building: 'Granary' }; }
}
const zurichBuilds = (f: ReturnType<typeof citiesFixture>) => { f.cities.find((c) => c.name === 'Zurich')!.producing = { kind: 'Building', building: 'StockExchange' }; };

const names = (page: Page) => page.locator('[data-testid="city-row"] .co-city').allTextContents().then((t) => t.map((x) => x.trim()));
/** A numeric cell of every row, in order: td 1 is Food, 2 Production, 3 Gold, 4 Science (td 0 is population). */
const column = (page: Page, nth: number) => page.locator('[data-testid="city-row"]').evaluateAll((rows, nth) => rows.map((r) => parseInt(r.querySelectorAll('td:not(.co-select)')[nth].firstChild?.textContent ?? '', 10)), nth);

for (const size of SIZES) test.describe(`Cities overview ${size.width}x${size.height}`, () => {
  test.use({ viewport: size });

  test('opens from the top bar and from C; lists every city; sorts by any column; a row goes to the city', async ({ page }) => {
    await load(page);
    const sheet = page.getByTestId('cities-overview');
    await expect(sheet).toHaveCount(0);
    const citiesButton = page.getByTestId('cities-button');
    await expect(citiesButton).toBeVisible();
    await expect(citiesButton.locator('.icon')).toBeVisible();
    await expect(citiesButton).toHaveAttribute('title', /Every city of yours/);

    // Opens from the top bar, and C opens and closes it.
    await citiesButton.click();
    await expect(sheet).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(sheet).toHaveCount(0);
    await page.locator('[data-game-map]').focus();
    await page.keyboard.press('c');
    await expect(sheet).toBeVisible();
    await page.keyboard.press('c');
    await expect(sheet).toHaveCount(0);
    await citiesButton.click();
    await expect(sheet).toBeVisible();

    await expect(page.getByTestId('cities-count')).toHaveText('5 cities · 1 idle');
    await expect(page.getByTestId('city-row')).toHaveCount(5);
    for (const heading of ['City', 'Population', 'Food', 'Production', 'Gold', 'Science', 'Strength', 'Building']) await expect(sheet.getByRole('columnheader', { name: heading })).toBeVisible();

    // It fits: inside the window, no sideways scroll, no layout problem, the primary in view.
    const box = (await sheet.boundingBox())!;
    expect(box.x).toBeGreaterThanOrEqual(0); expect(box.y).toBeGreaterThanOrEqual(0);
    expect(box.x + box.width).toBeLessThanOrEqual(size.width); expect(box.y + box.height).toBeLessThanOrEqual(size.height);
    const fit = await page.locator('.co-scroll').evaluate((el) => ({ scrollWidth: el.scrollWidth, clientWidth: el.clientWidth, columns: [...el.querySelectorAll('thead th')].map((th) => Math.round(th.getBoundingClientRect().width)) }));
    expect(fit.scrollWidth <= fit.clientWidth + 1, `no sideways scroll: ${JSON.stringify(fit)}`).toBe(true);
    await expect(sheet.getByRole('button', { name: 'Close cities' })).toBeInViewport();
    const issues = (await auditLayout(page, { minTarget: 24 })).filter((i) => i.kind !== 'overlap');
    expect(issues).toEqual([]);

    // Opens sorted by Production, highest first; the numbers are the view's own.
    const f = await facts(page);
    await expect(sheet.getByRole('columnheader', { name: 'Production' })).toHaveAttribute('aria-sort', 'descending');
    const prod = await column(page, 2);
    expect(prod).toEqual([...prod].sort((a, b) => b - a));
    expect([...prod].sort()).toEqual(f.map((c) => c.production).sort());
    await shot(page, size, '01-overview-by-production');

    // Population, highest first; a second click flips it.
    await sheet.locator('[data-sort="population"]').click();
    expect(await names(page)).toEqual(['Basel', 'Bern', 'Zurich', 'Lugano', 'Geneva']);
    await sheet.locator('[data-sort="population"]').click();
    expect(await names(page)).toEqual(['Geneva', 'Lugano', 'Zurich', 'Bern', 'Basel']);
    await expect(sheet.getByRole('columnheader', { name: 'Population' })).toHaveAttribute('aria-sort', 'ascending');
    // Every other column sorts too: each one orders its own numbers.
    for (const [key, nth] of [['food', 1], ['gold', 3], ['science', 4], ['defence', 5]] as const) {
      await sheet.locator(`[data-sort="${key}"]`).click();
      const values = key === 'defence'
        ? await page.locator('[data-testid="city-row"] .co-def b').allTextContents().then((t) => t.map(Number))
        : await column(page, nth);
      expect(values, key).toEqual([...values].sort((a, b) => b - a));
    }
    await sheet.locator('[data-sort="name"]').click();
    expect(await names(page)).toEqual(['Basel', 'Bern', 'Geneva', 'Lugano', 'Zurich']);
    // The idle city is flagged, and "Building" puts it first.
    await expect(page.locator('[data-testid="city-row"] [data-testid="city-idle"]')).toHaveCount(1);
    await sheet.locator('[data-sort="build"]').click();
    expect((await names(page))[0]).toBe('Geneva');
    expect(await page.evaluate(() => localStorage.getItem('legatum.cities-sort.v1'))).toBe('{"key":"build","dir":"asc"}');
    await shot(page, size, '02-sorted-by-building');

    // A row goes to the city: the overview closes, the map centres on it and its panel opens.
    await sheet.locator('[data-sort="production"]').click();
    const bern = f.find((c) => c.name === 'Bern')!;
    await page.locator('[data-testid="city-row"]', { hasText: 'Bern' }).locator('td.co-buildcell').click();
    await expect(sheet).toHaveCount(0);
    await expect(page.locator('.city-panel .cp-name')).toHaveText('Bern');
    const state = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return { selection: s.selection, focus: s.focus?.hex }; });
    expect(state.selection).toEqual({ kind: 'city', id: bern.id });
    expect(state.focus).toEqual(bern.pos);
    await shot(page, size, '03-after-going-to-bern');
  });

  test('a damaged city keeps the table inside the window', async ({ page }) => {
    await load(page, (f) => { f.cities.find((c) => c.name === 'Zurich')!.hp = 100; });
    await page.getByTestId('cities-button').click();
    const sheet = page.getByTestId('cities-overview');
    await expect(sheet.locator('.co-hurt')).toHaveCount(1);
    expect(await sheet.locator('.co-scroll').evaluate((el) => el.scrollWidth - el.clientWidth), 'no sideways scroll').toBeLessThanOrEqual(1);
    await shot(page, size, '05-damaged-city');
  });

  test('the header stays put while many cities scroll', async ({ page }) => {
    await load(page);
    await page.evaluate(() => {
      const store = (window as unknown as GameWindow).legatum;
      const s = store.getState(), v = structuredClone(s.views![s.seat]);
      const base = v.cities.find((c) => c.owner === v.me && c.detail)!;
      for (let i = 0; i < 14; i++) v.cities.push({ ...structuredClone(base), id: 800 + i, name: `Newtown ${i + 1}`, is_capital: false });
      store.setState({ views: [v] });
    });
    await page.keyboard.press('c');
    await expect(page.getByTestId('city-row')).toHaveCount(19);
    const scroller = page.locator('.co-scroll');
    expect(await scroller.evaluate((el) => el.scrollHeight > el.clientHeight)).toBe(true);
    await scroller.evaluate((el) => { el.scrollTop = el.scrollHeight; });
    const head = (await page.locator('.co-table thead th').first().boundingBox())!;
    const area = (await scroller.boundingBox())!;
    expect(Math.abs(head.y - area.y)).toBeLessThan(1.5);
    await expect(page.locator('[data-testid="city-row"]').last()).toBeInViewport();
    await shot(page, size, '04-many-cities-scrolled');
    // Return closes it (the primary), and the map has the keys again.
    await page.keyboard.press('Enter');
    await expect(page.getByTestId('cities-overview')).toHaveCount(0);
  });

  /** A tile-chosen build's placement is open: pick its first lit tile, as a click on the map would. */
  const pickFirstLit = (page: Page) => page.evaluate(() => {
    const w = window as unknown as { legatum: { getState(): { place: object | null; set(p: object): void } }; legatumMap: { place: { candidates: { q: number; r: number }[] } | null } };
    const s = w.legatum.getState();
    s.set({ place: { ...s.place, pick: w.legatumMap.place!.candidates[0] } });
  });

  test('a Great Work is one card; Build lights its tiles on the map, and the pick records the chosen site', async ({ page }) => {
    await load(page, (f) => beginWonder(f, 0, f.cities.find((c) => c.name === 'Zurich')!.id));
    const data = await facts(page);
    const ready = data.filter((c) => c.gl !== null && c.gl > 0);
    // Bern has a Library too, but only Zurich has the mission.
    expect(ready.map((c) => c.name)).toEqual(['Zurich']);
    const zurich = data.find((c) => c.name === 'Zurich')!;
    await select(page, zurich.id);
    const sites = page.locator('.cp-great-works .production-choice[data-item^="w:GreatLibrary:"]');
    await expect(sites).toHaveCount(1);
    const chosen = sites.first();
    await expect(chosen).toContainText('Library of Alexandria');
    await chosen.scrollIntoViewIfNeeded();
    await chosen.locator('button.prod').click();
    await expect(page.getByTestId('city-placement')).toBeVisible();
    await shot(page, size, '05-great-library-tile-picker');
    await pickFirstLit(page);
    expect(await orders(page)).toEqual([{ type: 'SetProductionQueue', city: zurich.id, queue: [{ kind: 'Wonder', building: 'GreatLibrary', tile: expect.objectContaining({ q: expect.any(Number), r: expect.any(Number) }) }] }]);
    await select(page, zurich.id);
    await expect(chosen).toContainText('Chosen');
    await expect(chosen).toContainText('gives up');
    await shot(page, size, '06-great-library-site-chosen');
  });

  test('Shift+click queues a chosen wonder tile behind current production; a costly building keeps its city comparison', async ({ page }) => {
    await load(page, (f) => {
      beginWonder(f, 0, f.cities.find((c) => c.name === 'Bern')!.id);
      f.players[0].techs.push('IronWorking');
      f.players[0].stock = { Iron: 10 };
    });
    const data = await facts(page);
    const bern = data.find((c) => c.name === 'Bern')!;
    await select(page, bern.id);
    const site = page.locator('.cp-great-works .production-choice[data-item^="w:GreatLibrary:"]').first();
    await site.locator('button.prod').click({ modifiers: ['Shift'] });
    await pickFirstLit(page);
    const queue = (await orders(page)).find((o) => o.type === 'SetProductionQueue' && o.city === bern.id);
    expect(queue && queue.type === 'SetProductionQueue' ? queue.queue.map((i) => i.kind === 'Building' || i.kind === 'Wonder' ? i.building : i.kind) : []).toEqual(['Market', 'GreatLibrary']);
    await expect(site).toContainText('Queued');

    // The Forge costs more than 150 Production: its own card says where it is fastest.
    const card = page.locator('.production-choice[data-item="b:Forge"]');
    await card.scrollIntoViewIfNeeded();
    const line = card.getByTestId('where-line');
    await expect(line).toHaveText(/^Best city for this: (here|\w+), done in \d+ turns?\./);
    await card.locator('[data-testid="where-to-build"] > summary').click();
    await expect(card.getByTestId('wtb-row')).toHaveCount(5);
    await card.scrollIntoViewIfNeeded();
    await shot(page, size, '07-costly-building-card');
    // A cheap building has no such line (the Market is Bern's own current build, a card in the list).
    await expect(page.locator('.production-choice[data-item="b:Market"]')).toHaveCount(1);
    await expect(page.locator('.production-choice[data-item="b:Market"] [data-testid="where-to-build"]')).toHaveCount(0);
  });

  test('two queued wonders never take the same tile: the second is not offered the first one\'s', async ({ page }) => {
    await load(page, (f) => {
      beginWonder(f, 0, f.cities.find((c) => c.name === 'Bern')!.id);
      f.players[0].techs.push('Guilds');
    });
    const bern = (await facts(page)).find((c) => c.name === 'Bern')!;
    const card = (building: string) => page.locator(`.cp-great-works .production-choice[data-item^="w:${building}:"]`).first().locator('button.prod');
    const lit = () => page.evaluate(() => (window as unknown as { legatumMap: { place: { candidates: { q: number; r: number }[] } | null } }).legatumMap.place!.candidates.map(({ q, r }) => ({ q, r })));
    /** A real click on a tile of the map. */
    const click = async (h: { q: number; r: number }) => {
      const at = await page.evaluate((h) => {
        const p = (window as unknown as { legatumMap: { toScreen(h: { q: number; r: number }): { x: number; y: number } } }).legatumMap.toScreen(h);
        const box = document.querySelector('[data-game-map]')!.getBoundingClientRect(), x = box.x + p.x, y = box.y + p.y;
        return { x, y, clear: !!document.elementFromPoint(x, y)?.matches('[data-game-map]') };
      }, h);
      if (at.clear) await page.mouse.click(at.x, at.y);
      return at.clear;
    };
    const wonders = async () => (await orders(page)).flatMap((o) => (o.type === 'SetProductionQueue' && o.city === bern.id ? o.queue : [])).flatMap((i) => (i.kind === 'Wonder' ? [{ building: i.building, tile: i.tile }] : []));

    await select(page, bern.id);
    await card('MaribDam').click({ modifiers: ['Shift'] });
    await expect(page.getByTestId('city-placement')).toBeVisible();
    await page.waitForTimeout(500); // the camera settles on the city
    const before = await lit();
    let taken: { q: number; r: number } | undefined;
    for (const h of before) if (await click(h)) { taken = h; break; }
    expect(taken).toBeDefined();
    await expect.poll(wonders).toEqual([{ building: 'MaribDam', tile: taken }]);

    await select(page, bern.id);
    await card('GrandCanal').click({ modifiers: ['Shift'] });
    await expect(page.getByTestId('city-placement')).toBeVisible();
    await page.waitForTimeout(500);
    const after = await lit();
    expect(after).toEqual(before.filter((h) => h.q !== taken!.q || h.r !== taken!.r));
    await shot(page, size, '08-second-wonder-tile-picker');
    // A click on the first wonder's tile chooses nothing.
    expect(await click(taken!)).toBe(true);
    expect((await wonders()).map((w) => w.building)).toEqual(['MaribDam']);
    // Any lit tile still works, and the engine accepts the queue.
    if (!await page.getByTestId('city-placement').isVisible()) { await select(page, bern.id); await card('GrandCanal').click({ modifiers: ['Shift'] }); await page.waitForTimeout(500); }
    let second: { q: number; r: number } | undefined;
    for (const h of after) if (await click(h)) { second = h; break; }
    await expect.poll(wonders).toEqual([{ building: 'MaribDam', tile: taken }, { building: 'GrandCanal', tile: second }]);
    expect(await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return Object.values(s.errors[s.seat] ?? {}).filter(Boolean); })).toEqual([]);
  });

  test('while the Royal Tomb is ordered, where to build and the technology detail say what the cities wait for', async ({ page }) => {
    await load(page, (f) => {
      f.players[0].faction = 'Egypt'; bankCities(f);
      beginGreatDeed(f, 0, f.cities.find((c) => c.name === 'Zurich')!.id);
      beginWonder(f, 0, f.cities.find((c) => c.name === 'Bern')!.id);
      f.players[0].techs.push('Combustion');
      f.players[0].stock = { Oil: 10 };
    });
    // With Oil too, Bern and Zurich could both build a Stock Exchange.
    const bern = (await facts(page)).find((c) => c.name === 'Bern')!;
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().editOrders((o) => [...o, { type: 'Action', action: { action: 'Tomb', build: true } }]));
    await select(page, bern.id);
    const card = page.locator('.production-choice[data-item="b:StockExchange"]');
    await card.scrollIntoViewIfNeeded();
    await expect(card.getByTestId('where-line')).toHaveText('Your cities build nothing while you work on the Royal Tomb');
    await card.locator('[data-testid="where-to-build"] > summary').click();
    await expect(card.getByRole('button', { name: /^Build here/ })).toHaveCount(0);
    await expect(card.getByRole('button', { name: /^Queue here/ }).first()).toBeVisible();
    await card.scrollIntoViewIfNeeded();
    await shot(page, size, '10-tomb-where-to-build');
    await page.keyboard.press('Escape');
    await page.keyboard.press('t');
    const d = page.locator('dialog.tech-modal');
    // Egypt’s wonder mission asks for the Suez Canal, which Steam Power unlocks.
    await d.locator('.tree-node[data-tech="SteamPower"]').click();
    await d.getByText('Build and upgrade forecasts', { exact: true }).click();
    const cities = d.locator('.research-unlock details').filter({ hasText: 'City forecasts' }).first();
    await cities.locator('summary').click();
    await cities.scrollIntoViewIfNeeded();
    await expect(d.locator('.research-detail')).not.toContainText('—');
    await shot(page, size, '11-tomb-technology-detail');
  });

  test('the technology detail says what its city figures mean once, and words a missing building as Where to build does', async ({ page }) => {
    // Bern and Zurich stand at 8 population with a Market and a Bank. Only Basel has the Granary a Mill replaces.
    await load(page, (f) => {
      beginWonder(f, 0);
      bankCities(f);
      for (const c of f.cities) if (c.name === 'Basel') { c.buildings.push('Granary'); c.population = 5; }
    });
    await page.keyboard.press('t');
    const d = page.locator('dialog.tech-modal');
    for (const tech of ['Feudalism', 'Banking', 'Guilds']) {
      await d.locator(`.tree-node[data-tech="${tech}"]`).click();
      const forecasts = d.locator('.research-detail');
      if (await forecasts.getAttribute('open') === null) await forecasts.locator('summary').first().click();
      const cities = d.locator('.research-unlock details:not(.wtb)').filter({ hasText: 'City forecasts' }).first();
      await cities.locator('summary').click();
      await expect(cities).not.toContainText(/Requires|already stands|\b1 turns|\b0 turns/);
      if (tech === 'Banking') await expect(cities.getByText('Already built')).toHaveCount(2);
      // The Grand Canal has a Where to build list, which gives each city's turns: its forecasts are only what the cities make.
      if (tech === 'Guilds') await expect(cities).not.toContainText(/to build|Waits|Needs|Already/);
      expect((await cities.innerText()).split('once this is built').length).toBeLessThanOrEqual(2);
      // Said by Where to build (the Grand Canal has it) or by the forecast, never both.
      expect((await forecasts.innerText()).split(/No city can build it|can't build it (?:now|yet)/).length).toBeLessThanOrEqual(2);
      await cities.locator('li').last().scrollIntoViewIfNeeded();
      await shot(page, size, `13-forecasts-${tech}`);
    }
  });

  test('the technology detail lists its city figures in the order of Compare all cities, and only where they change', async ({ page }) => {
    await load(page, (f) => { bankCities(f); f.cities.find((c) => c.name === 'Bern')!.buildings.push('Workshop'); f.cities.find((c) => c.name === 'Zurich')!.buildings.push('Workshop'); f.cities.find((c) => c.name === 'Basel')!.producing = { kind: 'Project', project: 'Gold' }; });
    expect(await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); const d = s.views![s.seat]!.cities.find((c) => c.name === 'Basel')!.detail!; return d.yields.total.gold - d.idle_yields!.total.gold; })).toBeGreaterThan(0);
    await page.keyboard.press('t');
    const d = page.locator('dialog.tech-modal');
    const detailOf = async (item: string) => {
      const tech = await page.evaluate((item) => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat]!.research.unlocks.find((u) => u.item.kind === 'Building' && u.item.building === item)!.tech; }, item);
      await d.locator(`.tree-node[data-tech="${tech}"]`).click();
      const all = d.locator('.research-detail');
      if (await all.getAttribute('open') === null) await all.locator('summary').first().click();
      return d.locator('.research-unlock').filter({ has: page.locator(`[data-item="b:${item}"]`) });
    };
    const forge = await detailOf('Forge');
    const needs = forge.getByText('Needs a Workshop first.', { exact: true });
    await expect(needs).toBeVisible();
    await expect(forge.locator('.wtb-toggle')).toHaveText('Compare all 5 cities');
    await forge.locator('.wtb > summary').click();
    await expect(forge.locator('.wtb-toggle')).toHaveText('Hide the list');
    await expect(needs).toBeHidden();
    const figures = forge.locator('details:not(.wtb)');
    await figures.locator('summary').click();
    const listed = await forge.locator('.wtb-row[data-state="later"] .wtb-city, .wtb-row[data-state="ready"] .wtb-city').allTextContents();
    expect(listed.length).toBeGreaterThan(1);
    expect(await figures.locator('li > b').allTextContents()).toEqual(listed);
    await expect(figures.locator('li').first()).toContainText('(+3)');
    await figures.scrollIntoViewIfNeeded();
    await shot(page, size, '14-forge-figures-in-order');
    // The core's figures with an Air Defence are the city's own with nothing in production, so there is nothing to list.
    // Basel is on a Gold project, which moves its yields of today.
    const air = await detailOf('AirDefence');
    await expect(air.locator('.wtb')).toBeVisible();
    await expect(air).toContainText('Stops one enemy air strike on this city each turn.');
    await expect(air.getByText('City forecasts')).toHaveCount(0);
    await air.scrollIntoViewIfNeeded();
    await shot(page, size, '15-air-defence-no-figures');
    // Egypt's build takes surplus Food, so today's yields differ from the forecast of every city that is building.
    await load(page, (f) => { f.players[0].faction = 'Egypt'; bankCities(f); });
    await page.keyboard.press('t');
    const egypt = await detailOf('AirDefence');
    await expect(egypt.locator('.wtb')).toBeVisible();
    await expect(egypt.getByText('City forecasts')).toHaveCount(0);
  });

  test('short of Oil, no city is named the best, and the city already building it is the answer', async ({ page }) => {
    // Bern and Zurich could build a Stock Exchange, but the empire has no Oil: the greyed card says so, once.
    await load(page, bankCities);
    const bern = (await facts(page)).find((c) => c.name === 'Bern')!;
    await select(page, bern.id);
    const card = page.locator('.production-choice[data-item="b:StockExchange"]');
    await card.scrollIntoViewIfNeeded();
    await expect(card).toContainText('Oil');
    await expect(card.getByTestId('where-to-build')).toHaveCount(0);
    await shot(page, size, '12-no-oil-card');
    // Zurich is already making one and has the only 10 Oil set aside.
    await load(page, (f) => { bankCities(f); zurichBuilds(f); f.players[0].stock = { Oil: 10 }; });
    await select(page, bern.id);
    await card.scrollIntoViewIfNeeded();
    await expect(card.getByTestId('where-line')).toHaveText(/^Best city for this: Zurich, done in \d+ turns?\.$/);
    await card.locator('[data-testid="where-to-build"] > summary').click();
    const row = card.locator(`[data-testid="wtb-row"][data-city="${bern.id}"]`);
    await expect(row).toContainText('Needs 10 Oil');
    await expect(card.getByRole('button', { name: /^Build here/ })).toHaveCount(0);
    await card.scrollIntoViewIfNeeded();
    await shot(page, size, '13-no-oil-where-to-build');
    await row.getByRole('button', { name: /^Queue here/ }).click();
    await expect(row).toContainText('queued #2');
    await expect(row.getByRole('button', { name: /here/ })).toHaveCount(0);
    await shot(page, size, '14-no-oil-queued');
  });

  test('before the technology is researched, its card and hovercard say where it will be fastest, with no buttons', async ({ page }) => {
    await load(page, (f) => {
      beginWonder(f, 0, f.cities.find((c) => c.name === 'Zurich')!.id);
      f.players[0].techs = f.players[0].techs.filter((t) => t !== 'Philosophy');
    });
    await page.keyboard.press('t');
    const d = page.locator('dialog.tech-modal');
    await expect(d).toBeVisible();
    await d.locator('.tree-node[data-tech="Philosophy"]').click();
    const card = d.locator('.tree-inspector');
    await card.scrollIntoViewIfNeeded();
    await card.locator('li[data-unlock-hover="building"]').first().hover();
    const hover = page.getByTestId('unlock-card');
    await expect(hover).toBeVisible();
    await expect(hover.getByTestId('uc-where')).toContainText(/Best city for this once researched: \w+, done in \d+ turns?/);
    await shot(page, size, '08-unlock-hovercard', false);
    await page.mouse.move(size.width / 2, 4);
    await card.getByText('Build and upgrade forecasts', { exact: true }).click();
    const where = d.locator('.research-detail [data-testid="where-to-build"][data-item="b:GreatLibrary"]');
    await where.scrollIntoViewIfNeeded();
    await expect(where.getByTestId('where-line')).toHaveText(/^Best city for this once researched: \w+, done in \d+ turns?\./);
    await where.locator('summary').click();
    await expect(where.getByTestId('wtb-row')).toHaveCount(5);
    await expect(where.getByRole('button', { name: /^(Build|Queue) here/ })).toHaveCount(0);
    await shot(page, size, '09-research-details');
  });
});
