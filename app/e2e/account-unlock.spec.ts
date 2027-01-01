// Playing without an account, and signing up from the lobby at each place that asks for one.
import path from 'node:path';
import type { Page } from '@playwright/test';
import { expect, test } from './devServer';

test.use({ accountsURL: 'https://account.invalid' });

const shots = process.env.ACCOUNT_UNLOCK_SHOTS;
const snap = async (page: Page, name: string) => {
  if (!shots) return;
  await page.evaluate(() => document.fonts.ready);
  await page.screenshot({ path: path.join(shots, `${name}.png`), animations: 'disabled' });
};

async function lobby(page: Page) {
  await page.route('https://account.invalid/**', (route) => {
    const url = route.request().url();
    if (url.endsWith('/v1/auth/request-code')) return route.fulfill({ json: { ok: true } });
    if (url.endsWith('/v1/auth/verify-code')) return route.fulfill({ json: { token: 'a'.repeat(64), account: { id: 'me', email: 'player@example.com' } } });
    return route.fulfill({ json: { saves: [] } });
  });
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await expect(page.getByRole('heading', { name: 'Single Player', exact: true })).toBeVisible();
}

/** Return submits both steps, as most players will. */
async function signUp(page: Page) {
  const dialog = page.getByTestId('account-dialog');
  await expect(dialog.getByRole('heading', { name: 'Create a free account' })).toBeVisible();
  await dialog.getByLabel('Email address').fill('player@example.com');
  await page.keyboard.press('Enter');
  await dialog.getByLabel(/code/).fill('123456');
  await page.keyboard.press('Enter');
  await expect(dialog).toHaveCount(0);
}

for (const [width, height] of [[1000, 600], [1440, 900]] as const) test.describe(`${width}x${height}`, () => {
  test.use({ viewport: { width, height } });
  const at = `${width}x${height}`;

  test('a faction that needs an account can be read, then played after signing up', async ({ page }) => {
    await lobby(page);
    await snap(page, `${at}-lobby`);
    await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
    const stage = page.locator('dialog[data-testid="faction-stage"][open]');
    await expect(stage.locator('.fs-tile-lock')).toHaveCount(7);
    const gallery = stage.locator('.fs-gallery');
    expect(await gallery.evaluate((el) => el.scrollHeight - el.clientHeight), 'every faction shows without scrolling').toBeLessThanOrEqual(0);
    const head = stage.getByTestId('fs-advanced');
    expect(await head.evaluate((el) => el.scrollWidth - el.clientWidth), 'the Advanced heading and its button fit the column').toBeLessThanOrEqual(0);
    await snap(page, `${at}-picker`);
    await head.locator('.tip-trigger').hover();
    await expect(page.getByRole('tooltip').filter({ hasText: 'Advanced empires change a basic rule' })).toBeVisible();
    await snap(page, `${at}-advanced-tip`);
    await stage.locator('[data-faction="Rome"]').click();
    await expect(stage.getByTestId('fs-unlock')).toContainText('Playing as Rome needs a free account.');
    await expect(stage.getByTestId('faction-confirm')).toContainText('Play as Athens');
    await snap(page, `${at}-rome`);
    expect(await stage.getByTestId('faction-sheet').evaluate((el) => el.scrollHeight - el.clientHeight), 'the sheet shows without scrolling').toBeLessThanOrEqual(0);
    const unlock = stage.getByTestId('fs-unlock').getByRole('button');
    await unlock.click();
    await snap(page, `${at}-sign-up`);
    await page.keyboard.press('Escape');
    await expect(page.getByTestId('account-dialog')).toHaveCount(0);
    await expect(unlock).toBeFocused();
    await page.keyboard.press('Enter');
    await signUp(page);
    await expect(stage.getByTestId('faction-confirm')).toContainText('Play as Rome');
    await expect(stage.getByTestId('faction-confirm')).toBeFocused();
    await expect(stage.locator('.fs-tile-lock')).toHaveCount(0);
    await expect(head.getByTestId('fs-sign-up')).toHaveCount(0);
    expect(await gallery.evaluate((el) => el.scrollHeight - el.clientHeight), 'every faction still shows without scrolling').toBeLessThanOrEqual(0);
    await snap(page, `${at}-unlocked`);
    await page.keyboard.press('Enter');
    await expect(stage).toHaveCount(0);
    await expect(page.getByRole('button', { name: /^Start game/ })).toBeEnabled();
  });

  test('a Large map is chosen after signing up, and signing out asks again', async ({ page }) => {
    await lobby(page);
    const sizes = page.getByRole('radiogroup', { name: 'Map size', exact: true });
    await expect(sizes.getByRole('radio', { name: /^Large/ })).toContainText('Free account');
    await sizes.getByRole('radio', { name: /^Large/ }).click();
    await page.keyboard.press('Escape');
    await expect(page.getByTestId('account-dialog')).toHaveCount(0);
    await expect(sizes.getByRole('radio', { name: /^Standard/ })).toBeChecked();
    await sizes.getByRole('radio', { name: /^Large/ }).click();
    await signUp(page);
    await expect(sizes.getByRole('radio', { name: /^Large/ })).toBeChecked();
    await expect(page.locator('.seat-row:not(.head)')).toHaveCount(8);
    await expect(page.getByRole('button', { name: /^Start game/ })).toBeEnabled();
    // Signed out in another tab, which ends the stored session. A bare page of this site is enough to do that.
    const other = await page.context().newPage();
    await other.route('**/other-tab', (route) => route.fulfill({ contentType: 'text/html', body: '<!doctype html>' }));
    await other.goto('/other-tab');
    await other.evaluate(() => localStorage.removeItem('legatum.account.v1'));
    await other.close();
    await expect(page.locator('.lobby-dock-status')).toContainText('Large maps need a free account.');
    await expect(page.getByRole('button', { name: /^Start game/ })).toBeDisabled();
    await snap(page, `${at}-signed-out`);
  });

  test('a seventh empire joins after signing up', async ({ page }) => {
    await lobby(page);
    await page.getByRole('button', { name: 'Add empire 7 with a free account' }).click();
    await signUp(page);
    await expect(page.locator('.seat-row:not(.head)')).toHaveCount(7);
    await page.getByRole('button', { name: '+ Add an AI empire' }).click();
    await expect(page.locator('.seat-row:not(.head)')).toHaveCount(8);
  });
});
