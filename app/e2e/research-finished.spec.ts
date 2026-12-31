import { RULES, treeTechs } from '../src/data';
import { coreFixture } from '../src/test/coreFixture';
import { researchFixture } from '../src/test/researchFixture';
import { openGame } from './autosave';
import { expect, test } from './fixtures';
import { dismissInterstitials } from './turnActions';

const PRICE = RULES.industry.recursiveAiMicrochips;

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  for (const [industry, chips] of [[false, 0], [true, PRICE], [true, 0]] as const) test(`${industry ? `Industry, ${chips} Microchips: ` : ''}finished Research fits all five rows with Science choices at ${size.width}x${size.height}`, async ({ page }) => {
    await page.setViewportSize(size);
    const game = researchFixture('Switzerland');
    game.players[0].techs = treeTechs(industry);
    if (industry) {
      game.setup.rule_experiments = { ...game.setup.rule_experiments, industry: true };
      game.players[0].stock = { Microchips: chips };
    }
    await openGame(page, coreFixture(game), { turn: 2, waitTurn: false });
    await dismissInterstitials(page);
    await page.locator('.topbar .research-chip').click();
    await expect(page.locator('.tree-inspector')).toBeVisible();
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    const choices = page.locator('.science-choice');
    await expect(choices).toHaveCount(industry ? 4 : 3);
    for (const choice of await choices.all()) await expect(choice).toBeInViewport({ ratio: 1 });

    const production = page.locator('[data-conversion="Production"]');
    await production.click();
    await expect(production).toHaveAttribute('aria-pressed', 'true');

    const again = page.getByTestId('recursive-ai-again');
    if (industry && !chips) {
      // Short of chips, the choice says where to get them, and all of it can be read.
      await expect(again).toBeDisabled();
      await expect(again).toContainText(`Needs ${PRICE} Microchips: you have 0.`);
      await expect(again).toContainText('Or buy Microchips at the world market.');
      expect(await again.evaluate((el) => [el.scrollWidth <= el.clientWidth, el.scrollHeight <= el.clientHeight])).toEqual([true, true]);
      if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/again-${size.width}.png` });
    } else if (industry) {
      await again.click();
      await expect(again).toHaveAttribute('aria-pressed', 'true');
      await expect(again).toBeInViewport({ ratio: 1 });
    }

    // Pan horizontally only. Clicking a card would scroll it into view and mask a clipped row.
    const tree = page.locator('.tree-scroll');
    await tree.evaluate(el => { el.scrollLeft = el.scrollWidth; });
    await expect(tree.locator('[data-tech="RecursiveAi"]')).toBeInViewport({ ratio: 1 });
    await expect.poll(() => tree.evaluate(el => el.scrollHeight - el.clientHeight)).toBe(0);
  });
}
