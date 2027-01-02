// On a touch screen the advisor's second step leaves the unit, its orders, the map's buttons and an open site card in view (issue 5346).
import { test, expect } from '../fixtures';
import { SIZES, hexPoint, loadFixture, shot, type GameWindow } from './helpers';
import { MAP_ARGS, needsTheMap } from './empireMap';
import { coreFixture } from '../../src/test/coreFixture';
import { diplomacyState } from '../../src/test/diplomacyFixture';
import { refreshVision, spawnUnit } from '../../src/test/fixtureEngine';

test.use({ channel: 'chromium', launchOptions: { args: MAP_ARGS }, hasTouch: true });
needsTheMap();

for (const size of SIZES) for (const map of ['2d', '3d'] as const) for (const kind of ['Settler', 'Scout'] as const) test(`the ${kind}'s second step on the ${map} map ${size.name}`, async ({ page }) => {
  test.setTimeout(120_000);
  await page.setViewportSize({ width: size.width, height: size.height });
  await page.addInitScript((m) => localStorage.setItem('legatum.map-view.v1', m), map);
  const game = diplomacyState(3, { strangers: true });
  game.units = game.units.filter((u) => u.owner !== 0);
  const unit = spawnUnit(game, 0, kind, { q: 9, r: 8 }, false);
  game.cities[0].producing = { kind: 'Building', building: 'Granary' };
  game.players[0].research = 'Currency';
  refreshVision(game);
  await loadFixture(page, coreFixture(game), game.turn, true);
  if (map === '3d') {
    test.skip(!await page.evaluate(async () => !!await (navigator as unknown as { gpu?: { requestAdapter(): Promise<unknown> } }).gpu?.requestAdapter()), 'no graphics card');
    await expect(page.locator('canvas.map-canvas')).toHaveAttribute('data-map-mode', '3d', { timeout: 60_000 });
  }
  await page.evaluate((pos) => {
    const s = (window as unknown as GameWindow).legatum.getState();
    s.select(null);
    s.jumpTo(pos);
  }, unit.pos);
  const advisor = page.getByTestId('advisor'), site = page.locator('.map-touch-card');
  for (const lesson of ['report', 'howToWin', ...(map === '3d' ? ['tableView'] : [])]) {
    await expect(advisor).toHaveAttribute('data-advisor-id', lesson);
    await advisor.getByRole('button', { name: /^(Got it|Not now)/ }).click();
  }
  await expect(advisor).toContainText(`Tap your ${kind}.`);
  const at = await hexPoint(page, unit.pos);
  await page.touchscreen.tap(at.x, at.y);
  await expect(advisor).toContainText('Step 2 of 2');
  /** What the tip covers, by more than the 4 px that hide nothing. */
  const covered = async () => {
    const tip = (await advisor.boundingBox())!, tile = await hexPoint(page, unit.pos);
    const over = (r: { x: number; y: number; width: number; height: number }) => tip.x + 4 < r.x + r.width && tip.x + tip.width - 4 > r.x && tip.y + 4 < r.y + r.height && tip.y + tip.height - 4 > r.y;
    const found = over({ x: tile.x - 10, y: tile.y - 10, width: 20, height: 20 }) ? ['unit'] : [];
    for (const part of ['.left-dock > .unit-panel', '.empire-switch', '.minimap', '.turn-action-dock', '.map-touch-card'])
      for (const el of await page.locator(part).all()) if (await el.isVisible() && over((await el.boundingBox())!)) found.push(part);
    return found;
  };
  await shot(page, size, `${kind}-step-2-${map}`);
  await expect(advisor).toBeVisible();
  await expect.poll(covered).toEqual([]);
  if (kind === 'Scout') return;
  await page.getByRole('button', { name: 'Best spot' }).tap();
  await expect(site).toContainText('Place for a city');
  await shot(page, size, `site-card-${map}`);
  await expect(advisor).toBeVisible();
  await expect.poll(covered).toEqual([]);
  expect((await site.boundingBox())!.height).toBeGreaterThanOrEqual(160);
});
