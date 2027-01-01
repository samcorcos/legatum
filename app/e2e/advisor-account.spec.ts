import { test, expect } from './devServer';
import { skipPeopleIntro, flatMap } from './fixtures';
import { setMapSeed } from './mapSeed';

test.use({ accountsURL: 'https://account.invalid' });

for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
  test(`only Settings can save an advisor default for future games (${width}×${height})`, async ({ page }) => {
    test.setTimeout(120_000);
    await page.setViewportSize({ width, height });
    await page.addInitScript(skipPeopleIntro);
    await page.addInitScript(flatMap);
    let advisorEnabled = true, fail = true;
    const writes: boolean[] = [];
    await page.route('https://account.invalid/**', (route) => {
      const url = route.request().url();
      const account = { id: 'me', email: 'player@example.invalid', advisorEnabled };
      if (url.endsWith('/v1/auth/request-code')) return route.fulfill({ json: { ok: true } });
      if (url.endsWith('/v1/auth/verify-code')) return route.fulfill({ json: { token: 'test', account } });
      if (url.endsWith('/v1/account')) return route.fulfill({ json: { account } });
      if (url.endsWith('/v1/account/preferences')) {
        expect(route.request().method()).toBe('PUT');
        if (fail) return route.fulfill({ status: 503, json: {} });
        advisorEnabled = route.request().postDataJSON().advisorEnabled;
        writes.push(advisorEnabled);
        return route.fulfill({ json: { advisorEnabled } });
      }
      return route.fulfill({ json: { saves: [], revision: 1 } });
    });
    const shot = async (name: string) => {
      if (process.env.ADVISOR_SHOTS) await page.screenshot({ path: `${process.env.ADVISOR_SHOTS}/${width}-${name}.png`, animations: 'disabled' });
    };
    const settings = page.getByRole('button', { name: 'Settings', exact: true });
    const current = page.getByLabel('Show the advisor in this game');
    const future = page.getByLabel('Show the advisor in new games');
    const start = async (replace = false) => {
      await page.goto('/?client=wasm');
      await page.getByRole('button', { name: /^Single Player/ }).click();
      await setMapSeed(page, '424242');
      await page.getByRole('radiogroup', { name: 'Map size', exact: true }).getByRole('radio', { name: /^Small/ }).click();
      await page.getByRole('button', { name: /^Start game/ }).click();
      if (replace) await page.getByTestId('replace-game').getByRole('button', { name: 'Start new game' }).click();
      await expect(page.getByTestId('turn-number')).toHaveText('1');
    };
    await page.goto('/?client=wasm');
    await settings.click();
    await expect(current).toHaveCount(0);
    await expect(future).toHaveCount(0);
    await shot('guest');
    // Nothing in Settings invites a guest to hide him in new games (#5279).
    await expect(page.locator('.hint-settings')).not.toContainText(/sign in|account/i);
    await page.keyboard.press('Escape');
    await page.getByTestId('title-account-btn').click();
    const dialog = page.getByTestId('account-dialog');
    await dialog.getByLabel('Email address').fill('player@example.invalid');
    await page.keyboard.press('Enter');
    await dialog.getByLabel(/code/).fill('123456');
    await page.keyboard.press('Enter');
    await expect(page.getByTestId('title-account-btn')).toContainText('player@example.invalid');
    await page.keyboard.press('Escape');
    await expect(dialog).toHaveCount(0);
    await settings.click();
    await expect(future).toBeChecked();
    await shot('signed-in');
    await future.focus();
    await page.keyboard.press('Space');
    await expect(page.getByRole('alert')).toContainText('Couldn’t save');
    await expect(future).toBeChecked();
    await shot('failed');
    fail = false;
    await expect(future).toBeFocused();
    await page.keyboard.press('Space');
    await expect(future).not.toBeChecked();
    await expect(future).toBeFocused();
    await page.keyboard.press('Escape');
    await start();
    await page.getByRole('button', { name: 'Menu', exact: true }).click();
    await settings.click();
    await expect(current).not.toBeChecked();
    await expect(future).not.toBeChecked();
    await current.check();
    await expect(future).not.toBeChecked();
    await shot('game');
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: 'Menu', exact: true }).click();
    await settings.click();
    await current.uncheck();
    expect(writes).toEqual([false]);
    await future.click();
    await expect(future).toBeChecked();
    await expect(current).not.toBeChecked();
    await page.keyboard.press('Escape');
    await start(true);
    await expect(page.getByRole('button', { name: 'Only important tips' })).toBeVisible();
    expect(writes).toEqual([false, true]);
  });
}
