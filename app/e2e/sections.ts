// The side panel with the Cities, Army, Trade and Diplomacy sections (issue 4798), opened as a player opens it.
import { expect, type Locator, type Page } from '@playwright/test';
import { openRivals } from './rivalsDrawer';

export type Section = 'Overview' | 'Cities' | 'Army' | 'Trade' | 'Diplomacy';
export const panel = (page: Page): Locator => page.locator('.empire-panel');
/** Another section of the open panel. Before the Industrial Age only the other one of the pair is there. */
export const section = (page: Page, name: Section) => panel(page).locator(`.ep-nav > [data-section="${name}"]`).click();
export async function closePanel(page: Page) {
  await panel(page).getByRole('button', { name: 'Close', exact: true }).click();
  await expect(panel(page)).toBeHidden();
}
/** Diplomacy on its list of empires, or on the page of one. */
export async function openDiplomacy(page: Page, team?: number): Promise<Locator> {
  const at = panel(page), diplomacy = at.getByTestId('empire-diplomacy');
  // One that closes is still sliding out.
  if (await at.getAttribute('aria-hidden') === 'true') await expect(at).toBeHidden();
  const tab = at.locator('.ep-nav > [data-section="Diplomacy"]');
  if (await tab.isVisible()) await tab.click();
  else if (!await diplomacy.isVisible()) {
    if (await at.isVisible()) await closePanel(page);
    await openRivals(page);
    await page.getByTestId('leader-ribbon-popover').getByRole('button', { name: /^Diplomacy( \(\d+\))?$/ }).click();
  }
  await expect(diplomacy).toBeVisible();
  const back = diplomacy.getByRole('button', { name: 'All empires' });
  if (await back.isVisible()) await back.click();
  if (team !== undefined) {
    await diplomacy.locator(`.ed-met [data-team="${team}"]`).click();
    await expect(back).toBeVisible();
  }
  return at;
}
