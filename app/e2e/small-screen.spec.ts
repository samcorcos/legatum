// Below the smallest window the game is laid out for, one card asks for a bigger screen (ui/SmallScreenNotice.tsx).
import { coreFixture } from '../src/test/coreFixture';
import { wallsFixture } from '../src/test/wallsFixture';
import type { useGame } from '../src/store';
import { openGame } from './autosave';
import { expect, test } from './fixtures';

test('a phone-sized window shows the card over the title', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/');
  const card = page.getByTestId('small-screen');
  await expect(card).toBeVisible();
  await expect(card).toContainText('Legatum needs a bigger screen');
  expect(await card.boundingBox()).toEqual({ x: 0, y: 0, width: 390, height: 844 });
  const title = page.getByRole('button', { name: /^Single Player/, includeHidden: true });
  await expect(title).toBeHidden();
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

test('a game made too small hides an open dialog and plays no keys, then comes back', async ({ page }) => {
  const { fixture } = wallsFixture();
  // One human seat, so Continue opens the game.
  for (const player of fixture.players.slice(1)) { player.isHuman = false; fixture.setup.players[player.id].is_human = false; }
  await openGame(page, coreFixture(fixture), { turn: 2, names: ['Explorer'] });
  const played = () => page.evaluate(() => {
    const s = (window as unknown as { legatum: typeof useGame }).legatum.getState();
    return JSON.stringify([s.views?.[s.seat]?.turn, s.orders, s.selection, s.techOpen]);
  });
  await page.getByRole('button', { name: 'Menu', exact: true }).click();
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Settings' });
  await expect(dialog).toBeVisible();
  const before = await played();
  await page.setViewportSize({ width: 600, height: 800 });
  await expect(page.getByTestId('small-screen')).toBeVisible();
  await expect(dialog).toBeHidden();
  for (const key of ['Enter', 'Space', 't', 'f', 'Escape']) await page.keyboard.press(key);
  expect(await played()).toBe(before);
  await page.setViewportSize({ width: 1000, height: 600 });
  await expect(page.getByTestId('small-screen')).toBeHidden();
  await expect(dialog).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  // The same keys play again once the window is wide enough.
  await page.setViewportSize({ width: 600, height: 800 });
  await page.keyboard.press('t');
  expect(await played()).toBe(before);
  await page.setViewportSize({ width: 1000, height: 600 });
  await page.keyboard.press('t');
  await expect.poll(played).not.toBe(before);
});
