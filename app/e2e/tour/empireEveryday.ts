// What a player does in the side panel on an ordinary turn, step by step (#5068): on the 2D map in `empire-beside.spec.ts`, on the 3D map in `empire-beside-3d.spec.ts`.
import type { Page } from '@playwright/test';
import { expect } from '../fixtures';
import { changeView } from './empireMap';
import type { GameWindow } from './helpers';

/** From the `trade-t120` save, in the Classical or the Industrial Age: give Gold to a rival, buy Iron, compare cities and upgrade a unit. */
export async function everyday(page: Page, age: 'Classical' | 'Industrial', picture: (name: string) => Promise<unknown>) {
  const panel = page.locator('.empire-panel'), tab = (name: string) => page.locator(`.ep-nav > [data-section="${name}"]`).click();
  const orders = () => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.orders[s.seat]!.map((o) => o.type); });
  await changeView(page, age === 'Classical' ? (v) => { v.world_age = 2; } : (v) => { v.world_age = 5; });
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));

  await page.locator('.lr-medallion').nth(1).click();
  await panel.getByRole('button', { name: /Give Gold/ }).first().click();
  await panel.locator('.ep-body').getByRole('button', { name: /^(Give|Send)\b(?!.*…)/ }).last().click();
  await expect.poll(orders).toContain('GiveGold');
  await picture('gold-given');

  await tab('Trade');
  await page.getByTestId('trade-good-Iron').click();
  await panel.getByRole('button', { name: 'Buy', exact: true }).click();
  await page.getByTestId('market-order').click();
  await expect.poll(orders).toContain('MarketBuy');

  // Before the Industrial Age only two sections stand together, so Cities is opened from the top bar.
  if (age === 'Classical') {
    await panel.getByRole('button', { name: 'Close', exact: true }).click();
    await expect(panel).toBeHidden();
    await page.getByTestId('cities-button').click();
  } else await tab('Cities');
  await expect(page.locator('.ep-nav > [aria-current]')).toHaveAttribute('data-section', 'Cities');
  await picture('cities-compared');

  await tab('Army');
  await panel.locator('.ep-body').getByRole('button', { name: /^Upgrade/ }).first().click();
  await expect.poll(orders).toContain('UpgradeUnit');
  // None of it opened an old window.
  await expect(page.getByRole('dialog')).toHaveCount(0);
}
