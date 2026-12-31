// Screen tour, running cities and the postgame army column: the Automate toggle beside the queue, the growth and
// starvation explanations, the Hills tile card and the postgame army points. Run alone with
// `npx playwright test e2e/tour/city-running`. Shots land in test-results/screen-tour/<size>/city-running/.
import { test, expect } from '../fixtures';
import { endPlanning } from '../turnActions';
import { tileIndex, within } from '../../src/hex';
import { coreFixture } from '../../src/test/coreFixture';
import { citiesFixture } from '../../src/test/citiesFixture';
import { postGameSave } from '../../src/test/postGameFixture';
import { progressFixture } from '../../src/test/progressFixture';
import { SIZES, aim, closeReportIfOpen, dismissCelebrations, loadFixture, selectThing, shot } from './helpers';

for (const size of SIZES) test.describe(`city running ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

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
