// The Victory race's Rivals table lives in a drawer under the leader ribbon, closed by default.
import { expect, type Page } from '@playwright/test';

/** Open the Rivals drawer (no-op when it is already open) and wait for its table. */
export async function openRivals(page: Page) {
  const toggle = page.getByTestId('leader-ribbon-toggle').first();
  if ((await toggle.getAttribute('aria-expanded')) !== 'true') await toggle.click();
  await expect(page.getByTestId('leader-ribbon-popover')).toBeVisible();
}
