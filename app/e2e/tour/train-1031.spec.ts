// Screen tour, the train-1031 surfaces (UI review 2026-10-31): nested upgrade rows, the German Ruhr Foundry and aircraft Oil cards, Artillery's indirect fire,
// the Mongol Siege reason, the relations tab and a viewer eliminated mid-game.
// Run alone with `npx playwright test e2e/tour/train-1031`; shots land in test-results/screen-tour/<size>/train-1031/.
import type { Page } from '@playwright/test';
import { test, expect, soloContext } from '../fixtures';
import { TECHS } from '../../src/data';
import { fromOffset } from '../../src/hex';
import { coreFixture } from '../../src/test/coreFixture';
import { citiesFixture } from '../../src/test/citiesFixture';
import { spawnUnit, refreshVision } from '../../src/test/fixtureEngine';
import { allianceCoreSave } from '../../src/test/allianceFixture';
import { eliminatedState, ELIMINATED_TURN } from '../../src/test/eliminatedFixture';
import { SIZES, loadFixture, selectThing, shot } from './helpers';

test.describe.configure({ mode: 'parallel' });

const park = (page: Page) => page.mouse.move(2, page.viewportSize()!.height - 2);

for (const size of SIZES) test.describe(`train-1031 ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('build list: nested upgrades early, then a German city with every technology (Ruhr Foundry, aircraft Oil, Artillery)', async ({ page, browser, baseURL }) => {
    test.setTimeout(180_000);
    const early = citiesFixture();
    const geneva = early.cities.filter((c) => c.owner === 0).sort((a, b) => a.id - b.id)[3];
    early.players[0].techs.push('IronWorking', 'Mathematics', 'Engineering', 'Feudalism', 'Machinery');
    await loadFixture(page, coreFixture(early), 2);
    await selectThing(page, 'city', geneva.id);
    const nest = page.locator('.city-panel .upgrade-nest').first();
    await nest.scrollIntoViewIfNeeded();
    const upgradeArt = nest.locator('.upgrade-detail .item-art').first();
    await expect(upgradeArt).toBeVisible();
    expect(await upgradeArt.evaluate((image) => image.getBoundingClientRect().width)).toBeGreaterThanOrEqual(24);
    await park(page);
    await shot(page, size, '10-nested-upgrades');
    await nest.locator('.upgrade-detail').first().hover();
    await page.waitForTimeout(500);
    await shot(page, size, '11-nested-upgrade-hover');

    const ctx = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
    try {
      const p = await ctx.newPage();
      const g = citiesFixture('Germany');
      g.players[0].techs = [...TECHS];
      const bern = g.cities.filter((c) => c.owner === 0).sort((a, b) => a.id - b.id)[0];
      bern.population = 8; bern.buildings = ['Library', 'Workshop'];
      const art = spawnUnit(g, 0, 'Artillery', fromOffset(5, 5), false);
      refreshVision(g);
      await loadFixture(p, coreFixture(g), 2);
      await selectThing(p, 'city', bern.id);
      for (const [key, name] of [['b:Forge', '12-germany-ruhr-foundry'], ['u:Fighter', '13-aircraft-oil'], ['u:Artillery', '14-artillery-card']] as const) {
        const card = p.locator(`.city-panel .production-choice[data-item="${key}"]`).first();
        if (!await card.count()) { test.info().annotations.push({ type: 'missing', description: key }); continue; }
        await card.scrollIntoViewIfNeeded();
        await park(p);
        await shot(p, size, name);
      }
      await p.keyboard.press('Escape');
      await selectThing(p, 'unit', art.id);
      await park(p);
      await shot(p, size, '15-artillery-unit-panel');
    } finally { await ctx.close(); }
  });

  test('Mongol Siege before Medieval, the relations tab, and a viewer eliminated mid-game', async ({ page, browser, baseURL }) => {
    test.setTimeout(180_000);
    const m = citiesFixture('Mongols');
    m.players[0].techs.push('Mathematics');
    const spearman = spawnUnit(m, 0, 'Spearman', fromOffset(5, 5), false);
    refreshVision(m);
    await loadFixture(page, coreFixture(m), 2);
    await selectThing(page, 'unit', spearman.id);
    await park(page);
    await shot(page, size, '16-mongol-siege-reason');

    const ctx = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
    try {
      const p = await ctx.newPage();
      await loadFixture(p, allianceCoreSave(), 50);
      await p.getByTestId('leader-ribbon-toggle').click();
      const rivals = p.getByRole('region', { name: 'Rivals ledger' });
      await rivals.getByRole('button', { name: /^Diplomacy( \(\d+\))?$/ }).click();
      const panel = p.getByRole('dialog', { name: 'Diplomacy', exact: true });
      await park(p);
      await shot(p, size, '17-diplomacy-inbox-tab');
      await panel.getByRole('tab', { name: 'Relations' }).click();
      await park(p);
      await shot(p, size, '18-diplomacy-relations-tab');
      await panel.locator('.relations-cell').first().hover();
      await p.waitForTimeout(400);
      await shot(p, size, '19-diplomacy-relations-hover');
    } finally { await ctx.close(); }

    const ctx2 = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
    try {
      const p = await ctx2.newPage();
      const s = eliminatedState();
      const gone = new Set(s.cities.filter((c) => c.owner === 0).map((c) => c.id));
      s.cities = s.cities.filter((c) => c.owner !== 0);
      for (let i = 0; i < s.tileCity.length; i++) if (gone.has(s.tileCity[i])) { s.tileCity[i] = -1; s.owner[i] = -1; }
      s.units = s.units.filter((u) => u.owner !== 0);
      s.players[0].alive = false;
      await loadFixture(p, coreFixture(s), ELIMINATED_TURN);
      await p.waitForTimeout(1500);
      await park(p);
      await shot(p, size, '20-viewer-eliminated-midgame');
      const reveal = p.getByTestId('game-reveal');
      if (await reveal.isVisible()) {
        await reveal.click({ position: { x: 6, y: 6 } });
        await park(p);
        await shot(p, size, '21-viewer-eliminated-settled');
      }
    } finally { await ctx2.close(); }
  });
});
