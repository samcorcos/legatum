// Screen tour, Inca Tambos and Grand Canal build cards (the Grand Canal's Gold is Food for the Inca): the Inca have no Gold, so the card says +1 Food and the Tambos range, and
// its More text describes only the Tambos. Run alone with `npx playwright test e2e/tour/inca-tambos`.
// Shots land in test-results/screen-tour/<size>/inca-tambos/.
import { devices } from '@playwright/test';
import { test, expect } from '../fixtures';
import { endPlanning } from '../turnActions';
import { fromOffset } from '../../src/hex';
import { coreFixture } from '../../src/test/coreFixture';
import { FixtureClient, createState, makeStandardSetup, newBarbarians, refreshVision, spawnUnit } from '../../src/test/fixtureEngine';
import { SIZES, dismissCelebrations, loadFixture, openReport, parkMouse, scrollWithinReport, selectThing, shot, type GameWindow } from './helpers';

test.describe.configure({ mode: 'parallel' });

/** One Inca city that knows Engineering and is building nothing, and one rival far away. */
function incaCity() {
  const setup = makeStandardSetup('99327', 'Inca', 'Byzantium', 'Explorer', 'Rival');
  setup.width = 24; setup.height = 12;
  setup.players = setup.players.slice(0, 2).map((p, i) => ({ ...p, team: i, is_human: i === 0, faction: (['Inca', 'Byzantium'] as const)[i] }));
  const s = createState(setup);
  s.units = []; s.cities = []; s.nextUnitId = 0; s.nextCityId = 0;
  s.terrain.fill('Ocean'); s.ruin.fill(0); s.wonder = undefined; s.owner.fill(-1); s.tileCity.fill(-1);
  for (let row = 1; row <= 10; row++) for (let col = 1; col <= 22; col++) s.terrain[row * s.width + col] = 'Plains';
  for (const p of s.players) p.explored.fill(1);
  for (const [owner, col, row] of [[0, 5, 5], [1, 19, 5]] as const) spawnUnit(s, owner, 'Settler', fromOffset(col, row), false);
  refreshVision(s);
  const client = new FixtureClient();
  client.load(JSON.stringify(s));
  client.endTurn(Object.fromEntries([0, 1].map((p) => [p, s.units.filter((u) => u.owner === p).map((u) => ({ type: 'FoundCity' as const, unit: u.id }))])));
  const f = client.debugState();
  f.players[0].techs = [...new Set([...(f.players[0].techs ?? []), 'BronzeWorking', 'Masonry', 'Mathematics', 'Engineering', 'Currency', 'Feudalism', 'Guilds'])] as typeof f.players[0]['techs'];
  const city = f.cities.find((c) => c.owner === 0)!;
  city.population = 3; city.producing = null; city.productionQueue = [];
  refreshVision(f);
  return { fixture: f, city: city.id };
}

async function tambosCard(page: import('@playwright/test').Page, size: { name: string; width: number; height: number }) {
  const setup = incaCity();
  await loadFixture(page, coreFixture(setup.fixture), 2);
  await selectThing(page, 'city', setup.city);
  const card = page.locator('.production-choice[data-item="b:Roadworks"]').first();
  await card.evaluate((el) => el.scrollIntoView({ block: 'center' }));
  await expect(card).toBeVisible();
  await expect(card).toContainText('Tambos');
  await expect(card).toContainText('+1 Food');
  await expect(card).toContainText('links cities within 10 tiles');
  await expect(card).not.toContainText('Gold');
  await parkMouse(page);
  await shot(page, size as never, '01-tambos-card');
  const more = card.getByText('More', { exact: false }).first();
  if (await more.count()) {
    await more.click();
    await page.waitForTimeout(300);
    await expect(card).not.toContainText("Warak'aq");
    await card.evaluate((el) => el.scrollIntoView({ block: 'center' }));
    await parkMouse(page);
    await shot(page, size as never, '02-tambos-card-more');
  }
}

/** The Grand Canal card: its +2 Gold is +2 Food for the Inca. */
async function canalCard(page: import('@playwright/test').Page, size: { name: string; width: number; height: number }) {
  const setup = incaCity();
  await loadFixture(page, coreFixture(setup.fixture), 2);
  await selectThing(page, 'city', setup.city);
  const card = page.locator('.production-choice[data-item^="w:GrandCanal"], .production-choice[data-item="b:GrandCanal"]').first();
  await card.evaluate((el) => el.scrollIntoView({ block: 'center' }));
  await expect(card).toContainText('Grand Canal');
  await expect(card).toContainText('+2 Food');
  await expect(card).not.toContainText('Gold');
  await parkMouse(page);
  await shot(page, size as never, '03-grand-canal-card');
}

for (const size of SIZES) test.describe(`inca tambos ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  test('Tambos build card says Food', async ({ page }) => { test.setTimeout(120_000); await tambosCard(page, size); });
  test('Grand Canal build card says Food', async ({ page }) => { test.setTimeout(120_000); await canalCard(page, size); });
});

/** On a phone the city tray's strip card opens its build detail: the same Food, never Gold. */
async function phoneCard(page: import('@playwright/test').Page, items: string[], name: string, food: string, shotName: string) {
  const setup = incaCity();
  await loadFixture(page, coreFixture(setup.fixture), 2);
  await selectThing(page, 'city', setup.city);
  await expect(page.getByTestId('city-tray')).toBeVisible();
  const card = page.locator(items.map((item) => `[data-testid="build-card"][data-item${item.endsWith('*') ? '^' : ''}="${item.replace('*', '')}"]`).join(', ')).first();
  await card.evaluate((el) => el.scrollIntoView({ inline: 'center', block: 'nearest' }));
  await card.tap();
  const detail = page.getByTestId('build-detail');
  await expect(detail).toContainText(name);
  await expect(detail).toContainText(food);
  await expect(detail).not.toContainText('Gold');
  await page.screenshot({ path: `test-results/screen-tour/iphone13/inca-tambos/${shotName}.png` });
}

// A phone gets the shell (2026-12-17, #2178): the build card is the city tray's strip card and its detail.
test.describe('inca tambos iPhone 13', () => {
  const { defaultBrowserType: _, ...device } = devices['iPhone 13'];
  test.use(device);
  test('Tambos build detail says Food', async ({ page }) => {
    test.setTimeout(120_000);
    await phoneCard(page, ['b:Roadworks'], 'Tambos', '+1 Food', '01-tambos-detail');
  });
  test('Grand Canal build detail says Food', async ({ page }) => {
    test.setTimeout(120_000);
    await phoneCard(page, ['w:GrandCanal*', 'b:GrandCanal'], 'Grand Canal', '+2 Food', '03-grand-canal-detail');
  });
});

function incaCampFixture(war: boolean) {
  const { fixture: f, city } = incaCity();
  const camp = fromOffset(9, 5);
  f.barbarians = f.barbarians ?? newBarbarians();
  f.barbarians.camps.push({ id: 0, pos: camp, founded_turn: 1, guard: null, scout: null, next_spawn_turn: 99 } as never);
  f.barbarians.next_camp_id = 1;
  const warrior = spawnUnit(f, 0, 'Spearman', fromOffset(8, 5), false);
  const tile = fromOffset(18, 5);
  const ti = 5 * f.width + 18;
  f.terrain[ti] = 'Hills';
  f.improved![ti] = 1;
  const horseman = war ? spawnUnit(f, 0, 'Horseman', tile, false) : undefined;
  if (war) for (const r of f.diplomacy!.relations) r.state = 'War';
  refreshVision(f);
  return { fixture: f, warrior: warrior.id, camp, horseman: horseman?.id, city };
}

for (const size of SIZES) test.describe(`inca camp food ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test.beforeEach(async ({ page }) => {
    await page.route(/cinematics\.playlegatum\.com/, (r) => r.fulfill({ status: 204, body: '' }));
  });

  test('clearing a camp: the card and the report say +50 Food in the city', async ({ page }) => {
    test.setTimeout(120_000);
    const setup = incaCampFixture(false);
    await loadFixture(page, coreFixture(setup.fixture), 2);
    await page.evaluate(({ unit, to }) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      s.editOrders((o) => [...o, { type: 'MoveUnit', unit, to }]);
    }, { unit: setup.warrior, to: setup.camp });
    await endPlanning(page);
    const card = page.locator('.moment-card', { hasText: 'The raiders’ camp falls' });
    await expect(card).toBeVisible({ timeout: 20_000 });
    await expect(card).toContainText(/\+50 Food in \w+/);
    await expect(card).not.toContainText('Gold');
    await parkMouse(page);
    await shot(page, size, '01-camp-card');
    await dismissCelebrations(page);
    const report = await openReport(page);
    const line = report.getByText(/cleared a barbarian camp/).first();
    await scrollWithinReport(line);
    await expect(line).toContainText(/\+50 Food in \w+/);
    await shot(page, size, '02-camp-report');
  });

  test('pillaging a Mine: the button says +25 Food and the tip names the city', async ({ page }) => {
    test.setTimeout(120_000);
    const setup = incaCampFixture(true);
    await loadFixture(page, coreFixture(setup.fixture), 2);
    await selectThing(page, 'unit', setup.horseman!);
    const button = page.getByRole('button', { name: /^Pillage Mine/ });
    await expect(button).toContainText('+25 Food');
    await button.hover();
    await page.waitForTimeout(600);
    await shot(page, size, '03-pillage-button');
  });
});
