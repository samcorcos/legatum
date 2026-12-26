// Screen tour, the city upkeep forecast: the added Gold a turn for a 7th city, on the Settler build card,
// the Found City action and a city attack forecast. Run alone with `npx playwright test e2e/tour/city-upkeep`.
// Shots land in test-results/screen-tour/<size>/city-upkeep/.
import { test, expect } from '../fixtures';
import { endPlanning } from '../turnActions';
import { fromOffset, tileIndex, within } from '../../src/hex';
import { coreFixture } from '../../src/test/coreFixture';
import { citiesFixture } from '../../src/test/citiesFixture';
import { postGameSave } from '../../src/test/postGameFixture';
import { progressFixture } from '../../src/test/progressFixture';
import { FixtureClient, createState, makeStandardSetup, refreshVision, spawnUnit } from '../../src/test/fixtureEngine';
import { SIZES, aim, centred, closeReportIfOpen, dismissCelebrations, expectWhole, loadFixture, parkMouse, posOf, selectThing, shot } from './helpers';

/** Six cities of your own and one rival city at War, with a Settler on an open site and a Spearman beside the rival. */
function sixCities() {
  const setup = makeStandardSetup('99124', 'India', 'Byzantium', 'Explorer', 'Rival');
  setup.width = 30; setup.height = 14;
  setup.players = setup.players.slice(0, 2).map((p, i) => ({ ...p, team: i, is_human: i === 0, faction: (['India', 'Byzantium'] as const)[i] }));
  const s = createState(setup);
  s.units = []; s.cities = []; s.nextUnitId = 0; s.nextCityId = 0;
  s.terrain.fill('Ocean'); s.ruin.fill(0); s.wonder = undefined; s.owner.fill(-1); s.tileCity.fill(-1);
  for (let row = 1; row <= 12; row++) for (let col = 1; col <= 28; col++) s.terrain[row * s.width + col] = 'Plains';
  for (const p of s.players) { p.explored.fill(1); p.gold = 500; }
  const sites: [number, number, number][] = [[0, 3, 3], [0, 8, 3], [0, 13, 3], [0, 3, 8], [0, 8, 8], [0, 13, 8], [1, 22, 5]];
  for (const [owner, col, row] of sites) spawnUnit(s, owner, 'Settler', fromOffset(col, row), false);
  refreshVision(s);
  const client = new FixtureClient();
  client.load(JSON.stringify(s));
  client.endTurn(Object.fromEntries([0, 1].map((p) => [p, s.units.filter((u) => u.owner === p).map((u) => ({ type: 'FoundCity' as const, unit: u.id }))])));
  const f = client.debugState();
  for (const c of f.cities) c.population = 3;
  for (const r of f.diplomacy!.relations) r.state = 'War';
  const capital = f.cities.find((c) => c.owner === 0 && c.isCapital) ?? f.cities.find((c) => c.owner === 0)!;
  capital.producing = null;
  const rival = f.cities.find((c) => c.owner === 1)!;
  const settler = spawnUnit(f, 0, 'Settler', fromOffset(19, 11), false);
  const spear = spawnUnit(f, 0, 'Spearman', fromOffset(21, 5), false);
  refreshVision(f);
  return { fixture: f, capital: capital.id, rival: rival.id, settler: settler.id, spear: spear.id };
}

for (const size of SIZES) test.describe(`city upkeep ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('the 7th city quotes its upkeep in all three places', async ({ page }) => {
    const setup = sixCities();
    await loadFixture(page, coreFixture(setup.fixture), 2);

    await selectThing(page, 'city', setup.capital);
    const card = page.getByTestId('settler-city-upkeep').first();
    await expect(card).toContainText(/City upkeep: −8\s*Gold a turn \(7th city\)/);
    await card.scrollIntoViewIfNeeded();
    await parkMouse(page);
    await shot(page, size, 'settler-card');
    await card.hover();
    await page.locator('.production-choice', { has: card }).locator('.tip-trigger, button').first().hover();
    await page.waitForTimeout(500);
    await shot(page, size, 'settler-card-hover');

    await selectThing(page, 'unit', setup.settler);
    await expect(page.getByTestId('found-city-upkeep')).toContainText(/City upkeep: −8\s*Gold a turn \(7th city\)/);
    await parkMouse(page);
    await shot(page, size, 'found-city');

    const forecast = page.locator('.forecast');
    await selectThing(page, 'unit', setup.spear);
    await centred(page, setup.spear);
    await aim(page, await posOf(page, 'city', setup.rival), forecast);
    await expectWhole(forecast);
    await shot(page, size, 'capture-forecast');
  });

  test('one economic toggle, manual queue, and bulk automation', async ({ page }) => {
    test.setTimeout(180_000);
    const fixture = citiesFixture();
    const mine = fixture.cities.filter((c) => c.owner === 0).sort((a, b) => a.id - b.id);
    await loadFixture(page, coreFixture(fixture), 2);
    await selectThing(page, 'city', mine[3].id);
    const toggle = page.getByRole('button', { name: /^Automate / });
    await expect(toggle).toHaveAttribute('aria-pressed', 'false');
    await expect(page.getByRole('combobox', { name: /^Automate / })).toHaveCount(0);
    await shot(page, size, '01-idle-manual');
    await toggle.click();
    await expect(toggle).toHaveAttribute('aria-pressed', 'true');
    await shot(page, size, '02-idle-automated');
    await page.keyboard.press('i');
    await expect(toggle).toHaveAttribute('aria-pressed', 'false');
    await page.keyboard.press('i');
    await expect(toggle).toHaveAttribute('aria-pressed', 'true');
    await selectThing(page, 'city', mine[0].id);
    await toggle.click();
    await expect(page.getByText('Your queue goes first.', { exact: false })).toBeVisible();
    await shot(page, size, '03-busy-automated');
    await page.keyboard.press('Escape');
    await page.evaluate(() => (window as unknown as { legatum: { getState(): { set(p: object): void } } }).legatum.getState().set({ citiesOpen: true }));
    const sheet = page.getByTestId('cities-overview');
    await expect(sheet).toBeVisible();
    await expect(sheet.getByRole('combobox', { name: 'Building focus for selected cities' })).toHaveCount(0);
    await sheet.getByRole('checkbox', { name: 'Select all cities' }).check();
    await sheet.getByRole('button', { name: 'Automate', exact: true }).click();
    await shot(page, size, '04-cities-automated');
    await page.keyboard.press('Escape');
    await endPlanning(page);
    await expect(page.getByTestId('turn-number')).toHaveText('3', { timeout: 60_000 });
    await dismissCelebrations(page);
    await closeReportIfOpen(page);
    await selectThing(page, 'city', mine[3].id);
    await expect(toggle).toHaveAttribute('aria-pressed', 'true');
    await shot(page, size, '05-after-turn');
  });

  test('city growth and starvation explanations, and Hills tile card', async ({ page }) => {
    const setup = progressFixture();
    await loadFixture(page, coreFixture(setup.fixture), 2);
    await selectThing(page, 'city', setup.capital);
    await page.getByTestId('city-growth').click();
    await expect(page.locator('.tip-bubble').filter({ hasText: 'The first growth costs' })).toBeVisible();
    await shot(page, size, 'city-growth-rule');
    await page.keyboard.press('Escape');

    await selectThing(page, 'city', setup.second);
    await page.getByTestId('city-growth').click();
    await expect(page.locator('.tip-bubble').filter({ hasText: 'Build a Farm or a Granary' })).toBeVisible();
    await shot(page, size, 'city-starvation-advice');
    await page.keyboard.press('Escape');

    const city = setup.fixture.cities.find((c) => c.id === setup.second)!;
    const hill = within(city.pos, 2).find((h) => setup.fixture.terrain[tileIndex(h, setup.fixture.width, setup.fixture.height)] === 'Hills'
      && !setup.fixture.units.some((u) => u.pos.q === h.q && u.pos.r === h.r));
    expect(hill).toBeDefined();
    await aim(page, hill!, page.locator('.tilecard'));
    await expect(page.locator('.tilecard')).toContainText('defence');
    await shot(page, size, 'hills-tile-defence');
  });

  test('post-game army column', async ({ page }) => {
    const { game, turn } = postGameSave('swiss-win');
    await loadFixture(page, game, turn);
    const reveal = page.getByTestId('game-reveal');
    await reveal.click({ position: { x: 6, y: 6 } });
    await expect(reveal).toHaveAttribute('data-settled', 'true');
    await page.locator('.gr-actions .btn.primary').click();
    await page.locator('[role="tab"][data-tab="stats"]').click();
    await expect(page.getByTestId('postgame-report')).toContainText('Army: highest army points reached');
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, 'postgame-army-points');
  });
});
