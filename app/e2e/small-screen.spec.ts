// Below the smallest window the game is laid out for, one card asks for a bigger screen (ui/SmallScreenNotice.tsx).
import { expect, test } from './fixtures';

test('a phone-sized window shows the card over the title', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/');
  const card = page.getByTestId('small-screen');
  await expect(card).toBeVisible();
  await expect(card).toContainText('Legatum needs a bigger screen');
  expect(await card.boundingBox()).toEqual({ x: 0, y: 0, width: 390, height: 844 });
  const title = page.getByRole('button', { name: /^Single Player/ });
  await expect(title).toBeAttached();
  // Whatever is under the middle and the corners of the screen, the player reaches the card.
  expect(await card.evaluate((el) => [[195, 422], [1, 1], [389, 843]].every(([x, y]) => el.contains(document.elementFromPoint(x, y))))).toBe(true);
});

test('a laptop window does not', async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 600 });
  await page.goto('/');
  await expect(page.getByRole('button', { name: /^Single Player/ })).toBeVisible();
  await expect(page.getByTestId('small-screen')).toBeHidden();
});
