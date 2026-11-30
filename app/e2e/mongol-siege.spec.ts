import { test, expect } from './fixtures';

test('the Mongol faction sheet reflects the horse discount and no Medieval Siege restriction', async ({ page }) => {
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
  const stage = page.locator('dialog[data-testid="faction-stage"][open]');
  await page.getByRole('option', { name: 'Mongols' }).click();
  const sheet = stage.getByTestId('faction-sheet');
  await expect(sheet).not.toContainText('buy no Siege before the Medieval era');
  await expect(sheet).not.toContainText('capture a city with a Workshop');
  await expect(sheet).toContainText('Horse-mounted units cost 33% less Production and Gold.');
  await expect(sheet).toContainText('You never build or upgrade Walls');
  await expect(sheet.locator('.pc').first()).toContainText('109');
});
