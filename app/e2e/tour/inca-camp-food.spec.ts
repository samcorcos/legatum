// Screen tour, the Inca's camp and pillage rewards (rules 144): the Inca use no Gold, so clearing a barbarian camp pays
// 50 Food in their nearest city (never "+0 Gold"), and pillaging a Mine pays its Gold as Food. Played through the real
// engine: walk a Spearman into an empty camp and end the turn, then stand a Horseman on a rival's Mine at War.
// Run alone with `npx playwright test e2e/tour/inca-camp-food`. Shots land in test-results/screen-tour/<size>/inca-camp-food/.
import { test, expect } from '../fixtures';
import { endPlanning } from '../turnActions';
import { fromOffset } from '../../src/hex';
import { coreFixture } from '../../src/test/coreFixture';
import { FixtureClient, createState, makeStandardSetup, newBarbarians, refreshVision, spawnUnit } from '../../src/test/fixtureEngine';
import { SIZES, dismissCelebrations, loadFixture, openReport, parkMouse, scrollWithinReport, selectThing, shot, type GameWindow } from './helpers';

test.describe.configure({ mode: 'parallel' });

/** An Inca city at (5,5), a Byzantine city at (19,5), an unguarded camp at (9,5) with an Inca Spearman beside it, and an
 *  Inca Horseman on a Byzantine Mine at (18,5); `war` puts the two empires at War. */
function incaFixture(war: boolean) {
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
  f.players[0].techs = [...new Set([...(f.players[0].techs ?? []), 'BronzeWorking'])] as typeof f.players[0]['techs'];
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
  return { fixture: f, warrior: warrior.id, camp, horseman: horseman?.id, city: f.cities.find((c) => c.owner === 0)!.id };
}

for (const size of SIZES) test.describe(`inca camp food ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test.beforeEach(async ({ page }) => {
    await page.route(/cinematics\.playlegatum\.com/, (r) => r.fulfill({ status: 204, body: '' }));
  });

  test('clearing a camp: the card and the report say +50 Food in the city', async ({ page }) => {
    test.setTimeout(120_000);
    const setup = incaFixture(false);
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
    const setup = incaFixture(true);
    await loadFixture(page, coreFixture(setup.fixture), 2);
    await selectThing(page, 'unit', setup.horseman!);
    const button = page.getByRole('button', { name: /^Pillage Mine/ });
    await expect(button).toContainText('+25 Food');
    await button.hover();
    await page.waitForTimeout(600);
    await shot(page, size, '03-pillage-button');
  });
});
