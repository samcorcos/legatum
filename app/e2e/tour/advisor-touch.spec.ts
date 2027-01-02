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
  await page.evaluate(() => {
    const places = new Set<string>();
    Object.assign(window, { shortTipPlaces: places });
    const look = () => {
      const tip = document.querySelector('.advisor-card.brief:not(.settling)')?.getBoundingClientRect();
      if (tip) places.add(`${Math.round(tip.x)},${Math.round(tip.y)}`);
      requestAnimationFrame(look);
    };
    look();
  });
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
  await expect(advisor).toBeVisible();
  await shot(page, size, `${kind}-step-2-${map}`);
  await expect.poll(covered).toEqual([]);
  if (size.width === 1000 && map === '3d') {
    await expect(advisor).toHaveClass(/ brief/);
    await expect(advisor.getByRole('button', { name: 'Ask your advisor' })).toBeVisible();
    // It opens in its final place, once the map has made room for the unit.
    await page.waitForTimeout(700);
    expect(await page.evaluate(() => [...(window as unknown as { shortTipPlaces: Set<string> }).shortTipPlaces])).toHaveLength(1);
  }
  if (kind === 'Scout') return;
  await page.getByRole('button', { name: 'Best spot' }).tap();
  await expect(site).toContainText('Place for a city');
  await expect(advisor).toBeVisible();
  await shot(page, size, `site-card-${map}`);
  await expect.poll(covered).toEqual([]);
  expect((await site.boundingBox())!.height).toBeGreaterThanOrEqual(160);
});

for (const size of SIZES) test(`a lesson that starts at its second step still says why ${size.name}`, async ({ page }) => {
  test.setTimeout(120_000);
  await page.setViewportSize({ width: size.width, height: size.height });
  await page.addInitScript(() => localStorage.setItem('legatum.map-view.v1', '3d'));
  const game = diplomacyState(3, { strangers: true });
  game.units = game.units.filter((u) => u.owner !== 0);
  const scout = spawnUnit(game, 0, 'Scout', { q: 9, r: 8 }, false);
  scout.hp = 50;
  game.cities[0].producing = { kind: 'Building', building: 'Granary' };
  game.players[0].research = 'Currency';
  refreshVision(game);
  await loadFixture(page, coreFixture(game), game.turn, true);
  test.skip(!await page.evaluate(async () => !!await (navigator as unknown as { gpu?: { requestAdapter(): Promise<unknown> } }).gpu?.requestAdapter()), 'no graphics card');
  await expect(page.locator('canvas.map-canvas')).toHaveAttribute('data-map-mode', '3d', { timeout: 60_000 });
  const advisor = page.getByTestId('advisor');
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
  for (const lesson of ['report', 'howToWin']) {
    await expect(advisor).toHaveAttribute('data-advisor-id', lesson);
    await advisor.getByRole('button', { name: /^(Got it|Not now)/ }).click();
  }
  await page.evaluate((u) => {
    const s = (window as unknown as GameWindow).legatum.getState();
    s.jumpTo(u.pos);
    s.select({ kind: 'unit', id: u.id });
  }, { id: scout.id, pos: scout.pos });
  await expect(advisor).toHaveAttribute('data-advisor-id', 'heal');
  await expect(advisor).toContainText('Step 2 of 2');
  await expect(advisor).toBeVisible();
  await shot(page, size, 'heal-step-2');
  const why = advisor.getByRole('button', { name: 'Why?' }), reason = advisor.getByText('This unit asks for orders at full health');
  if (size.width === 1000) {
    await expect(reason).toBeHidden();
    await why.tap();
  }
  await expect(reason).toBeVisible();
  await page.waitForTimeout(400);
  await page.screenshot({ path: test.info().outputPath('heal-why.png') });
});

for (const size of SIZES) for (const map of ['2d', '3d'] as const) test(`How to win waits while a unit is selected on touch and returns unclipped on the ${map} map ${size.name} (#5428)`, async ({ page }) => {
  test.setTimeout(120_000);
  await page.setViewportSize({ width: size.width, height: size.height });
  await page.addInitScript((m) => localStorage.setItem('legatum.map-view.v1', m), map);
  const game = diplomacyState(3, { strangers: true });
  game.units = game.units.filter((u) => u.owner !== 0);
  const scout = spawnUnit(game, 0, 'Scout', { q: 9, r: 8 }, false);
  const settler = spawnUnit(game, 0, 'Settler', { q: 10, r: 8 }, false);
  game.cities[0].producing = { kind: 'Building', building: 'Granary' };
  game.players[0].research = 'Currency';
  refreshVision(game);
  await loadFixture(page, coreFixture(game), game.turn, { seen: ['welcome', 'report'] });
  if (map === '3d') {
    test.skip(!await page.evaluate(async () => !!await (navigator as unknown as { gpu?: { requestAdapter(): Promise<unknown> } }).gpu?.requestAdapter()), 'no graphics card');
    await expect(page.locator('canvas.map-canvas')).toHaveAttribute('data-map-mode', '3d', { timeout: 60_000 });
  }
  const advisor = page.getByTestId('advisor');
  const assertHowToWinUnclipped = async (label: string) => {
    await expect(advisor).toHaveAttribute('data-advisor-id', 'howToWin');
    await expect(advisor).toBeVisible();
    await shot(page, size, label);
    const metrics = await advisor.evaluate((el) => {
      const card = el.getBoundingClientRect();
      const gotIt = [...el.querySelectorAll<HTMLElement>('button')].find((b) => b.textContent?.trim() === 'Got it')!;
      const fewer = el.querySelector<HTMLElement>('.advisor-fewer')!;
      const gr = gotIt.getBoundingClientRect(), fr = fewer.getBoundingClientRect();
      const hit = document.elementFromPoint(gr.left + gr.width / 2, gr.top + gr.height / 2);
      return {
        overflow: el.scrollHeight - el.clientHeight,
        gotItInside: gr.top >= card.top - 1 && gr.bottom <= card.bottom + 1 && gr.bottom <= window.innerHeight,
        fewerInside: fr.top >= card.top - 1 && fr.bottom <= card.bottom + 1 && fr.bottom <= window.innerHeight,
        gotItHittable: !!hit && (hit === gotIt || gotIt.contains(hit)),
      };
    });
    expect(metrics).toEqual({ overflow: 0, gotItInside: true, fewerInside: true, gotItHittable: true });
  };

  // Unselected: How to win shows cleanly with Got it and Only important tips unclipped.
  await page.evaluate((pos) => {
    const s = (window as unknown as GameWindow).legatum.getState();
    s.select(null);
    s.jumpTo(pos);
  }, scout.pos);
  await assertHowToWinUnclipped(`how-to-win-unselected-${map}`);

  // Selected Scout and Settler: How to win defers so the card never covers the unit panel or Found City.
  for (const [name, unit] of [['scout', scout], ['settler', settler]] as const) {
    await page.evaluate((u) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      s.jumpTo(u.pos);
      s.select({ kind: 'unit', id: u.id });
    }, { id: unit.id, pos: unit.pos });
    await expect(advisor).not.toHaveAttribute('data-advisor-id', 'howToWin');
    await expect(page.locator('.unit-panel')).toBeVisible();
    await shot(page, size, `how-to-win-deferred-${name}-${map}`);
    await expect.poll(async () => {
      const tip = await advisor.boundingBox(), panel = await page.locator('.unit-panel').boundingBox();
      if (!tip || !panel) return false;
      return tip.x + 4 < panel.x + panel.width && tip.x + tip.width - 4 > panel.x && tip.y + 4 < panel.y + panel.height && tip.y + tip.height - 4 > panel.y;
    }).toBe(false);
    if (name === 'settler') {
      const foundBtn = page.locator('.unit-panel button', { hasText: /Found City/i }).first();
      await expect(foundBtn).toBeVisible();
      expect(await foundBtn.evaluate((el) => {
        const r = el.getBoundingClientRect();
        const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
        return !!hit && (hit === el || el.contains(hit));
      })).toBe(true);
    }
  }

  // Closing selection restores How to win, and tapping Got it dismisses it.
  await page.getByRole('button', { name: 'Close selection' }).tap();
  await assertHowToWinUnclipped(`how-to-win-restored-${map}`);
  await advisor.getByRole('button', { name: 'Got it' }).tap();
  await expect(advisor).not.toHaveAttribute('data-advisor-id', 'howToWin');
});
