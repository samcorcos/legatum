import { hasLinuxHardwareGpu, LINUX_HARDWARE_GPU_ARGS } from './chromiumGpu';
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { active, key, missionSave, objectAt } from './missionSave';
import { seedSave } from './autosave';
import type { Order } from '../src/types';
if (hasLinuxHardwareGpu()) test.use({ launchOptions: { args: [...LINUX_HARDWARE_GPU_ARGS] } });

async function openMissions(page: Page, save: string, fromQueue = false) {
  await seedSave(page, save);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).first().click();
  await page.waitForFunction(() => !!(window as unknown as { legatum?: { getState(): { views: unknown[] | null } } }).legatum?.getState().views && !document.querySelector('.loading-screen'));
  await page.keyboard.press('Escape');
  if (fromQueue) {
    await page.locator('[data-game-map]').focus();
    await page.keyboard.press('Shift+Enter');
    await page.locator('dialog.end-turn-confirmation').getByRole('button', { name: 'Choose a mission' }).click();
    await expect(page.getByTestId('mission-3-2')).toHaveAttribute('aria-pressed', 'true');
  } else await page.getByTestId('open-missions').click();
}

for (const width of [1000, 1440]) {
  test(`Mongol missions and one Forge target at ${width}`, async ({ page }, testInfo) => {
    await page.setViewportSize({ width, height: width === 1000 ? 600 : 900 });
    const done = { city: 1, city_name: 'Thun', started: 80, base_population: 5, done: 100, scoring: true as const, counts: [] };
    const save = JSON.parse(missionSave({ faction: 'Mongols', missions: { [key(2, 1)]: done } }));
    // Open the Renaissance pair with only the capital able to start a mission.
    save.game = save.game.replace(/"world_age":\d+/, '"world_age":4');
    const cities = objectAt(save.game, save.game.indexOf('"cities":{') + 9);
    const towns = JSON.parse(cities);
    for (const c of Object.values(towns) as { owner: number; is_capital: boolean; resistance: number }[]) {
      if (c.owner === 0 && !c.is_capital) c.resistance = 1;
    }
    save.game = save.game.replace(cities, JSON.stringify(towns));
    // The old fixture predates public Forge sightings. Supply sightings without
    // converting the game's large integers to JavaScript numbers.
    save.game = save.game.replaceAll('"city":{', '"city":{"has_forge":true,');
    await openMissions(page, JSON.stringify(save), true);
    await expect(page.locator('.ms-card-text')).toContainText('Seize the craftsmen');
    await page.screenshot({ path: testInfo.outputPath(`forge-${width}.png`) });
    await page.getByTestId('mission-choose').click();
    const targets = page.locator('[data-testid^="choose-target-"]');
    await expect(targets.first()).toBeVisible();
    await expect(targets.first().locator('small')).toHaveText(/^(India|Germany|Mongols|Sparta|Celts|Byzantium|Switzerland) · /);
    await page.screenshot({ path: testInfo.outputPath(`pick-${width}.png`) });
    const target = Number((await targets.last().getAttribute('data-testid'))!.split('-').at(-1));
    await targets.last().click();
    const orders = await page.evaluate(() => {
      const s = (window as unknown as { legatum: { getState(): { orders: Order[][]; seat: number } } }).legatum.getState();
      return s.orders[s.seat]?.filter((o) => o.type === 'PursueMission');
    });
    expect(orders).toMatchObject([{ chapter: 3, route: 2, target }]);
    await page.getByTestId('open-missions').click();
    await page.getByTestId('mission-3-2').click();
    await expect(page.getByTestId('mission-targets').locator('li')).toHaveCount(1);
    await expect(page.getByTestId(`mission-target-${target}`)).toBeVisible();
    await page.getByTestId('mission-2-2').click();
    await expect(page.locator('.ms-card-text')).toContainText('Avenge the envoys');
    await page.screenshot({ path: testInfo.outputPath(`raze-${width}.png`) });
  });

  test(`Mongol missions wait for a Forge at ${width}`, async ({ page }, testInfo) => {
    await page.setViewportSize({ width, height: width === 1000 ? 600 : 900 });
    await openMissions(page, missionSave({ faction: 'Mongols', missions: {} }));
    await page.getByTestId('mission-3-2').click();
    await expect(page.getByText('Find a rival city with a Forge that your army can reach.', { exact: true })).toBeVisible();
    await page.getByTestId('mission-choose').click();
    await expect(page.locator('[data-testid^="choose-target-"]')).toHaveCount(0);
    const city = page.getByTestId('mission-city-1');
    await city.click({ force: true });
    await expect(city.locator('..')).toHaveClass(/on/);
    await page.screenshot({ path: testInfo.outputPath(`blocked-${width}.png`) });
  });

  test(`An unfinished fire on the mission and city at ${width}`, async ({ page }, testInfo) => {
    await page.setViewportSize({ width, height: width === 1000 ? 600 : 900 });
    const mission = { ...active(1, 'Thun', 15, [2]), fires: { 35: 1 } };
    const save = JSON.parse(missionSave({ faction: 'Mongols', missions: { [key(2, 2)]: mission } }));
    const city = objectAt(save.game, save.game.indexOf('"35":{', save.game.indexOf('"cities":{')) + 5);
    const unit = objectAt(save.game, save.game.indexOf('"82":{', save.game.indexOf('"units":{')) + 5);
    const basel = { ...JSON.parse(city), occupied_from: 7, founder: 7, razing: true };
    save.game = save.game.replace(city, JSON.stringify(basel)).replace(unit, JSON.stringify({ ...JSON.parse(unit), pos: basel.pos }));
    await openMissions(page, JSON.stringify(save));
    await page.getByTestId('mission-2-2').click();
    await expect(page.locator('.ms-card-text')).toContainText('5 more population when Basel is gone');
    await page.screenshot({ path: testInfo.outputPath(`pending-${width}.png`) });
    await page.keyboard.press('Escape');
    await page.evaluate(() => (window as unknown as { legatum: { getState(): { select(s: object, jump: boolean): void } } }).legatum.getState().select({ kind: 'city', id: 35 }, true));
    const raze = page.getByTestId('city-raze');
    await expect(page.getByTestId('occupied-city-card')).toContainText('Peace before the fire ends costs you credit for 5 population.');
    await expect(raze).toContainText('Basel adds 5 population to Avenge the envoys');
    await raze.scrollIntoViewIfNeeded();
    await page.screenshot({ path: testInfo.outputPath(`fire-${width}.png`) });
  });
}
