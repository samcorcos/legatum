// Screen tour, India's Revenue Office (rules 65): the faction sheet, the Guide, the Office's build card against
// the Market, and the Gold breakdown in an 8-city India game.
// Run alone with `npx playwright test e2e/tour/india-office`. Shots land in test-results/screen-tour/<size>/india-office/.
import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { INDIA_NETWORK_PERCENT_PER_CITY, INDIA_NETWORK_RADIUS } from '../../src/data';
import { fromOffset } from '../../src/hex';
import { coreFixture } from '../../src/test/coreFixture';
import { FixtureClient, createState, makeStandardSetup, refreshVision, spawnUnit } from '../../src/test/fixtureEngine';
import { openGame } from '../autosave';
import { SIZES, loadFixture, selectThing, shot, type GameWindow } from './helpers';

/** Rest the mouse on the bare stretch of the top bar: the usual corner opens the Gold tooltip over the city panel. */
async function parkMouse(page: Page) {
  await page.mouse.move(page.viewportSize()!.width * 0.63, 25);
  await expect(page.locator('.tip-bubble:visible')).toHaveCount(0);
}

test.describe.configure({ mode: 'parallel' });

/** Eight Indian cities, three of them with a Revenue Office, and one Byzantine rival far away. */
function eightCities() {
  const setup = makeStandardSetup('99327', 'India', 'Byzantium', 'Explorer', 'Rival');
  setup.width = 30; setup.height = 14;
  setup.players = setup.players.slice(0, 2).map((p, i) => ({ ...p, team: i, is_human: i === 0, faction: (['India', 'Byzantium'] as const)[i] }));
  const s = createState(setup);
  s.units = []; s.cities = []; s.nextUnitId = 0; s.nextCityId = 0;
  s.terrain.fill('Ocean'); s.ruin.fill(0); s.wonder = undefined; s.owner.fill(-1); s.tileCity.fill(-1);
  for (let row = 1; row <= 12; row++) for (let col = 1; col <= 28; col++) s.terrain[row * s.width + col] = 'Plains';
  for (const p of s.players) { p.explored.fill(1); p.gold = 300; }
  const sites: [number, number, number][] = [[0, 3, 3], [0, 7, 3], [0, 11, 3], [0, 15, 3], [0, 3, 8], [0, 7, 8], [0, 11, 8], [0, 15, 8], [1, 25, 5]];
  for (const [owner, col, row] of sites) spawnUnit(s, owner, 'Settler', fromOffset(col, row), false);
  refreshVision(s);
  const client = new FixtureClient();
  client.load(JSON.stringify(s));
  client.endTurn(Object.fromEntries([0, 1].map((p) => [p, s.units.filter((u) => u.owner === p).map((u) => ({ type: 'FoundCity' as const, unit: u.id }))])));
  const f = client.debugState();
  for (const c of f.cities) c.population = 4;
  f.players[0].techs = [...new Set([...(f.players[0].techs ?? []), 'BronzeWorking', 'Currency'])] as typeof f.players[0]['techs'];
  const mine = f.cities.filter((c) => c.owner === 0);
  const capital = mine.find((c) => c.isCapital) ?? mine[0];
  const others = mine.filter((c) => c !== capital);
  for (const c of [capital, others[0], others[1]]) c.buildings = [...(c.buildings ?? []), 'Market'];
  const noOffice = others[2];
  noOffice.producing = null; noOffice.productionQueue = [];
  refreshVision(f);
  return { fixture: f, noOffice: noOffice.id };
}

for (const size of SIZES) test.describe(`india office ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('faction sheet and Guide', async ({ page }) => {
    test.setTimeout(120_000);
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
    const stage = page.locator('dialog[data-testid="faction-stage"][open]');
    await expect(stage).toBeVisible();
    await stage.getByRole('option', { name: /India/ }).click();
    const sheet = stage.getByTestId('faction-sheet');
    await expect(sheet).toContainText('Revenue Office');
    const pairs = sheet.locator('.fs-pairs');
    await expect(pairs).toContainText('Your cities can be just 3 tiles apart.');
    await expect(pairs).toContainText('Each of your cities gets +1 Food.');
    await expect(pairs).toContainText(`A city gains ${INDIA_NETWORK_PERCENT_PER_CITY}% Food and Production for every other Indian city within ${INDIA_NETWORK_RADIUS} tiles.`);
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '01-india-sheet');
    const piece = sheet.getByText('Revenue Office', { exact: false }).last();
    await piece.scrollIntoViewIfNeeded();
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '02-india-sheet-office');
    await sheet.evaluate((el) => { const s = el.closest('[class*=scroll], .fs-sheet, dialog') as HTMLElement | null; (s ?? el).scrollTop = 99999; el.scrollTop = 99999; });
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '03-india-sheet-bottom');
    await page.keyboard.press('Escape');

    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^How to Play/ }).click();
    const guide = page.getByRole('dialog', { name: 'How to Play', exact: true });
    await expect(guide).toBeVisible();
    for (const [chapter, text, name] of [
      [/The victory race/, 'The Imperial Diwan (India)', '05-guide-diwan'],
      [/The peoples/, 'Imperial Diwan', '06-guide-peoples-india'],
    ] as const) {
      await guide.getByRole('button', { name: chapter }).click(); // gate-allow: `chapter` is this loop’s variable, not text on screen
      const p = guide.locator('.guide-page p', { hasText: text }).first();
      if (await p.count()) {
        await p.scrollIntoViewIfNeeded();
        await p.evaluate((el) => el.scrollIntoView({ block: 'center' }));
      }
      await page.mouse.move(5, 5);
      await shot(page, size, name);
    }
    const vs = guide.locator('.guide-piece-vs', { hasText: 'Revenue Office' });
    for (const chapter of [/The peoples/, /Cities & research/, /The victory race/]) {
      await guide.getByRole('button', { name: chapter }).click(); // gate-allow: `chapter` is this loop’s variable, not text on screen
      if (await vs.count()) { await vs.first().evaluate((el) => el.scrollIntoView({ block: 'center' })); await page.mouse.move(5, 5); await shot(page, size, '07-guide-piece-vs'); break; }
    }
  });

  test('Office build card and Gold breakdown in an 8-city game', async ({ page }) => {
    const setup = eightCities();
    await loadFixture(page, coreFixture(setup.fixture), 2);
    await page.locator('.gold-stat').click();
    const tip = page.locator('.tip-bubble').filter({ hasText: 'Gold per turn' }).first();
    await expect(tip).toBeVisible();
    await page.waitForTimeout(450);
    await shot(page, size, '08-gold-breakdown');
    await page.keyboard.press('Escape');
    await parkMouse(page);

    await selectThing(page, 'city', setup.noOffice);
    const card = page.locator('.city-panel .production-choice[data-item="b:Market"]');
    await card.scrollIntoViewIfNeeded();
    await expect(card).toBeVisible();
    await parkMouse(page);
    await shot(page, size, '09-office-build-card');
    await card.locator('.tip-trigger, .prod-name, button').first().hover();
    await page.waitForTimeout(600);
    await shot(page, size, '10-office-build-card-hover');
    await parkMouse(page);
    await card.locator('.tip-info').click();
    await expect(page.locator('.tip-bubble:not([hidden])')).toBeVisible();
    await shot(page, size, '11-office-build-card-details');
  });

  test('what corruption takes, and what an Office wins back', async ({ page }) => {
    const { fixture, noOffice } = eightCities();
    await loadFixture(page, coreFixture(fixture), 2);
    await selectThing(page, 'city', noOffice);
    const panel = page.locator('.city-panel');
    const office = panel.locator('.production-choice[data-item="b:Market"]');
    await expect(panel.getByTestId('city-corruption')).toHaveText(/ is \d+ tiles from the capital, so corruption takes .+ a turn\.$/);
    // An idle city opens scrolled to its build list: the line must still be on screen.
    await expect(panel.getByTestId('city-corruption')).toBeInViewport({ ratio: 1 });
    await expect(panel.locator('.production-choice').first()).toBeInViewport({ ratio: 1 });
    await parkMouse(page);
    await shot(page, size, '12-corruption-line');
    await panel.getByTestId('city-corruption').hover();
    await expect(page.locator('.tip-bubble:visible')).toContainText('Corruption takes 10% per tile beyond 4 from the capital, leaving at least 3 Production. A Revenue Office halves that rate.');
    await shot(page, size, '13-corruption-tip');
    await parkMouse(page);
    await office.scrollIntoViewIfNeeded();
    await expect(office.locator('.prod-effect')).toContainText('wins back');
    // Every other building that makes yields says what it adds here, too.
    for (const item of ['b:Workshop', 'b:Granary']) await expect(panel.locator(`.production-choice[data-item="${item}"] .prod-effect`)).toContainText(/ here\b/);
    await shot(page, size, '14-office-wins-back');
    // The city starves: the growth tooltip and the advisor name the Office, never a Farm or a Granary that adds nothing.
    await panel.getByTestId('city-growth').scrollIntoViewIfNeeded();
    await panel.getByTestId('city-growth').hover();
    await expect(page.locator('.tip-bubble:visible')).toContainText('Build a Revenue Office to add Food.');
    await shot(page, size, '16-starving-tooltip');
  });

  test('the advisor helps a starving city far from the capital', async ({ page }) => {
    const { fixture, noOffice } = eightCities();
    const hints = { enabled: true, seen: ['welcome', 'report', 'howToWin'], practice: { move: 3, fortify: 3, skip: 3, explore: 3, endTurn: 3, closeResearch: 3 } };
    await openGame(page, coreFixture(fixture), { turn: 2, hints });
    // Only this city starves, on a turn when tips may show. `office` false: the city can't build one yet.
    const starve = (office: boolean) => page.evaluate(({ id, office }) => {
      const g = (window as unknown as GameWindow).legatum, s = g.getState(), v = structuredClone(s.views![s.seat]);
      v.turn = 30;
      v.economy = { ...v.economy, gold: 20 };
      for (const c of v.cities) if (c.id !== id && c.detail) c.detail.yields.total.food = Math.max(c.detail.yields.total.food, 2 * c.population);
      for (const c of v.cities) if (c.id !== id && c.detail?.idle_yields) c.detail.idle_yields.total.food = c.detail.yields.total.food;
      if (!office) {
        const d = v.cities.find((c) => c.id === id)!.detail!;
        d.options = d.options.filter((o) => !(o.item.kind === 'Building' && o.item.building === 'Market'));
        v.research.known = v.research.known.filter((t) => t !== 'Currency');
      }
      g.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
      s.select(null);
    }, { id: noOffice, office });
    await starve(true);
    const card = page.locator(`[data-testid="advisor"][data-advisor-id="tip:food:${noOffice}"]`);
    await expect(card).toBeVisible();
    await selectThing(page, 'city', noOffice);
    await expect(card).toContainText('Build Revenue Office.');
    await parkMouse(page);
    await shot(page, size, '17-advisor-starving');
    await starve(false);
    await expect(card).toContainText('No building it can make now adds Food. Research Currency for a Revenue Office');
    await parkMouse(page);
    await shot(page, size, '18-advisor-nothing-helps');
  });

  test('an Office close to the capital has no corruption to halve', async ({ page }) => {
    const { fixture } = eightCities();
    const near = fixture.cities.find((c) => c.owner === 0 && !c.isCapital && c.buildings.includes('Market'))!;
    near.buildings = near.buildings.filter((b) => b !== 'Market');
    near.producing = null;
    await loadFixture(page, coreFixture(fixture), 2);
    await selectThing(page, 'city', near.id);
    const office = page.locator('.city-panel .production-choice[data-item="b:Market"]');
    await office.scrollIntoViewIfNeeded();
    await expect(office.locator('.prod-effect')).toContainText('+3 Gold. No corruption here to halve');
    await expect(page.getByTestId('city-corruption')).toHaveCount(0);
    await parkMouse(page);
    await shot(page, size, '15-office-no-corruption');
  });
});
