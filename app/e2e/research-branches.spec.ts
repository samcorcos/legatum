import { mkdir } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { researchFixture } from '../src/test/researchFixture';
import { loadFixture } from './tour/helpers';
import { dismissInterstitials } from './turnActions';
import type { useGame } from '../src/store';
import type { TechId } from '../src/types';

type GameWindow = Window & { legatum: typeof useGame };
const out = fileURLToPath(new URL('../test-results/research-branches/', import.meta.url));
for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }, { width: 390, height: 844 }]) {
  test(`branching research contract at ${size.width}x${size.height}`, async ({ page }) => {
    await page.setViewportSize(size);
    const fixture = researchFixture('Switzerland');
    fixture.players[0].techs = [];
    fixture.players[0].research_queue = [];
    fixture.players[0].research = null;
    await loadFixture(page, coreFixture(fixture), 2);
    await dismissInterstitials(page);
    await page.locator('.topbar .research-chip').click();
    const research = page.getByRole('dialog', { name: 'Research', exact: true });
    const node = (id: TechId) => research.locator(`.tree-node[data-tech="${id}"]`);
    await expect(research).toBeVisible();
    const expectPlan = async (techs: TechId[]) => {
      const plan = await page.evaluate(() => {
        const { orders, errors, seat } = (window as unknown as GameWindow).legatum.getState();
        const queue = orders[seat].find((order) => order.type === 'SetResearchQueue');
        return { techs: queue?.techs ?? [], errors: errors[seat] };
      });
      expect(plan).toEqual({ techs, errors: [] });
    };
    // A click queues the technology behind what it needs (Writing), never an unrelated sibling.
    await node('Philosophy').click();
    await expectPlan(['Writing', 'Philosophy']);
    await expect(node('Philosophy').getByTestId('tree-order-badge')).toHaveText('2');
    await mkdir(`${out}${size.width}`, { recursive: true });
    await page.mouse.move(0, 0);
    await page.screenshot({ path: `${out}${size.width}/classical-rush.png` });
    // Two eras ahead: Shift+click appends every Ancient technology still missing and the path, cheapest first.
    await expect(node('Education')).toHaveAttribute('data-state', 'locked');
    await node('Education').click({ modifiers: ['Shift'] });
    await expectPlan(['Writing', 'Philosophy', 'Irrigation', 'BronzeWorking', 'Currency', 'Masonry', 'Sailing', 'Mathematics', 'Education']);
    await page.screenshot({ path: `${out}${size.width}/medieval-foundation.png` });
    await node('Writing').click();
    // A phone keeps the chosen technology in a peek: Remove from queue is in its details.
    if (size.width < 700 && await page.locator('.tree-inspector:not([data-open])').count()) await page.locator('.tree-peek-toggle').click();
    await research.getByRole('button', { name: 'Remove Writing from the queue' }).click();
    await expectPlan(['Irrigation', 'BronzeWorking', 'Currency', 'Masonry', 'Sailing']);
    await page.keyboard.press('Escape');
    await expect(research).toBeHidden();
  });
}
