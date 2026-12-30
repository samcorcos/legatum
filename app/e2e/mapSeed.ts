import type { Page } from '@playwright/test';

/** Open the lobby's Advanced settings (closed by default) the way a player does. On the phone-native setup
 * (mobile/pregame/SoloSetup.tsx, every phone) the seed is under More options instead. */
export async function openAdvanced(page: Page): Promise<void> {
  const phone = page.getByTestId('solo-setup');
  await page.locator('details.lobby-advanced, [data-testid="solo-setup"]').first().waitFor();
  if (await phone.count()) {
    if (!(await page.getByTestId('setup-more-options').count())) await page.getByTestId('setup-more').click();
    return;
  }
  const details = page.locator('details.lobby-advanced');
  if (!(await details.evaluate((d) => (d as HTMLDetailsElement).open))) await details.locator('> summary').click();
}

/** Type a map seed in the lobby: it lives under Advanced. */
export async function setMapSeed(page: Page, seed: string): Promise<void> {
  await openAdvanced(page);
  await page.getByLabel('Map seed', { exact: true }).fill(seed);
}

/**
 * Choose your people in the desktop lobby. A test written for one opening names its people: where you start, and so what
 * you find first, depends on them. From seed 424242 Athens finds a natural wonder on turn 2, and its card covers the game.
 */
export async function choosePeople(page: Page, people: string): Promise<void> {
  await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
  await page.locator('dialog[data-testid="faction-stage"][open]').getByRole('option', { name: new RegExp(people) }).click();
  await page.keyboard.press('Escape');
}
