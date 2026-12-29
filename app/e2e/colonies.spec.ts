import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { dismissInterstitials } from './turnActions';
import type { useGame } from '../src/store';
import { coreFixture } from '../src/test/coreFixture';
import { researchFixture } from '../src/test/researchFixture';

type GameWindow = Window & { legatum: typeof useGame };

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`Colonies beta opens the eastern frontier and keeps production automatic at ${size.width}`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await page.locator('details.lobby-advanced summary').click();
    const toggle = page.getByTestId('beta-toggle-colonies').locator('input');
    await expect(toggle).not.toBeChecked();
    await toggle.check();
    await expect(toggle).toBeChecked();
    await page.screenshot({ path: info.outputPath('setup.png') });
    await page.getByRole('button', { name: /^Start game/ }).click();
    await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().views?.[0]?.research.ocean_tech)).toBe('Banking');
    await dismissInterstitials(page);
    await page.screenshot({ path: info.outputPath('home.png') });

    // A compact inspection save with a second owned city in the eastern band.
    const f = researchFixture('Germany');
    f.setup.rule_experiments = { colonies: true };
    const town = f.cities.filter((c) => c.owner === 0)[1]!;
    await openGame(page, coreFixture(f), { turn: 2, waitTurn: false });
    await dismissInterstitials(page);
    await page.evaluate((id) => {
      const game = (window as unknown as GameWindow).legatum.getState();
      game.set({ techOpen: false });
      game.select({ kind: 'city', id }, true);
    }, town.id);
    await expect(page.getByTestId('colony-status')).toContainText('Automatic development');
    await expect(page.getByTestId('production-queue')).toHaveCount(0);
    await page.screenshot({ path: info.outputPath('colony.png') });
    await page.locator('.topbar .research-chip').click();
    const card = page.locator('.tree-node[data-tech="Banking"]');
    await card.scrollIntoViewIfNeeded();
    await card.click();
    await expect(page.locator('.tree-inspector')).toContainText('cross Ocean');
    await page.screenshot({ path: info.outputPath('research.png') });
  });
}
