import { TECHS } from '../src/data';
import { coreFixture } from '../src/test/coreFixture';
import { researchFixture } from '../src/test/researchFixture';
import { openGame } from './autosave';
import { expect, test } from './fixtures';
import { dismissInterstitials } from './turnActions';

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`finished Research fits all five rows with Science choices at ${size.width}x${size.height}`, async ({ page }) => {
    await page.setViewportSize(size);
    const game = researchFixture('Switzerland');
    game.players[0].techs = [...TECHS];
    await openGame(page, coreFixture(game), { turn: 2, waitTurn: false });
    await dismissInterstitials(page);
    await page.locator('.topbar .research-chip').click();
    await expect(page.locator('.tree-inspector')).toBeVisible();
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    const choices = page.locator('.science-choice');
    await expect(choices).toHaveCount(3);
    for (const choice of await choices.all()) await expect(choice).toBeInViewport({ ratio: 1 });

    const production = page.locator('[data-conversion="Production"]');
    await production.click();
    await expect(production).toHaveAttribute('aria-pressed', 'true');

    // Pan horizontally only. Clicking a card would scroll it into view and mask a clipped row.
    const tree = page.locator('.tree-scroll');
    await tree.evaluate(el => { el.scrollLeft = el.scrollWidth; });
    await expect(tree.locator('[data-tech="RecursiveAi"]')).toBeInViewport({ ratio: 1 });
    await expect.poll(() => tree.evaluate(el => el.scrollHeight - el.clientHeight)).toBe(0);
  });
}
