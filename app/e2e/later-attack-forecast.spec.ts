// The attack forecast claims no fight for a melee attack that lands only on a later turn (#1551).
import path from 'node:path';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { test, expect } from './fixtures';
import { seedGame } from './autosave';
import { coreFixture } from '../src/test/coreFixture';
import { laterAttackFixture } from '../src/test/laterAttackFixture';

type GameWindow = Window & { legatum: typeof useGame; legatumMap: { toScreen(hex: Hex): { x: number; y: number } } };
const setup = laterAttackFixture();
const shots = process.env.LEGATUM_SHOTS ?? path.resolve('test-results/later-attack-forecast');

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`a far attacker's card says no attack this turn; an adjacent one keeps the fight (${size.width})`, async ({ page }) => {
    await page.setViewportSize(size);
    await seedGame(page, coreFixture(setup.fixture), { turn: 18, names: ['Player 1'] });
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Continue/ }).click();
    await expect(page.getByTestId('turn-number')).toHaveText('18');
    const point = async (hex: Hex) => page.evaluate((h) => {
      const p = (window as unknown as GameWindow).legatumMap.toScreen(h);
      const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
      return { x: Math.round(p.x + b.left), y: Math.round(p.y + b.top) };
    }, hex);
    const hoverTarget = async (unit: number) => {
      await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), unit);
      await expect.poll(async () => {
        const at = await point(setup.target);
        await page.mouse.move(at.x, at.y);
        return page.locator('.forecast').isVisible();
      }).toBe(true);
    };
    await hoverTarget(setup.far);
    await expect(page.getByTestId('forecast-headline')).toHaveText('No attack this turn');
    await expect(page.getByTestId('forecast-outcome')).toHaveText('Your Spearman reaches the enemy Spearman next turn and attacks then. This turn it only moves.');
    await expect(page.locator('.forecast-sides')).toHaveCount(0);
    await page.screenshot({ path: path.join(shots, `far-${size.width}.png`) });
    await page.mouse.move(5, 5);
    await hoverTarget(setup.near);
    await expect(page.getByTestId('forecast-headline')).not.toHaveText('No attack this turn');
    await expect(page.locator('.forecast-sides')).toHaveCount(1);
    await page.screenshot({ path: path.join(shots, `near-${size.width}.png`) });
  });
}
