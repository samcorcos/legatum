import { expect, test } from './devServer';

// The title decides whether to mount its account button on first render.
test.use({ accountsURL: 'https://account.invalid' });
for (const width of [1000, 1024, 1440]) {
  test.describe(`Account at ${width}px`, () => {
    test.use({ viewport: { width, height: width === 1440 ? 900 : 600 }, hasTouch: width === 1024 });

    test('only the synced list scrolls with a local game and the delete question', async ({ page }) => {
      const saves = Array.from({ length: 6 }, (_, i) => ({
        campaignId: `game-${i}`, turn: 20 - i, faction: 'Athens', savedAt: '2026-12-13T12:00:00Z',
      }));
      await page.route('https://account.invalid/**', route => {
        expect(route.request().method()).toBe('GET');
        expect(route.request().url()).toBe('https://account.invalid/v1/saves');
        return route.fulfill({ json: { saves } });
      });
      await page.goto('/');
      await page.evaluate(async () => {
        const platform = '/src/platform/';
        const accounts = await import(platform + 'accounts.ts');
        const { writeAutosave } = await import(platform + 'autosaveStore.ts');
        await writeAutosave({ campaign: 'local', turn: 7, savedAt: '2026-12-13T12:00:00Z', label: 'Player', faction: 'Rome', text: '{}' });
        localStorage.setItem('legatum.account.v1', JSON.stringify({ token: 'a'.repeat(64), account: { id: 'test', email: 'player@example.com' } }));
        accounts.resetAccountStateForTest();
      });
      await page.getByTestId('title-account-btn').click();
      const dialog = page.getByTestId('account-dialog');
      const list = page.getByTestId('cloud-saves-list');
      await expect(dialog.getByTestId('import-local-save')).toContainText('not synced');
      await expect(list.locator('.account-save-row')).toHaveCount(6);
      await dialog.evaluate(async el => {
        await document.fonts.ready;
        await Promise.all(el.getAnimations().map(a => a.finished));
      });
      const layout = () => dialog.evaluate(el => ({
        overflow: el.scrollHeight - el.clientHeight,
        header: el.querySelector('h2')!.getBoundingClientRect().top,
        list: el.querySelector('.account-saves-list')!.getBoundingClientRect().top,
        scroll: el.querySelector('.account-saves-list')!.scrollTop,
      }));
      await list.evaluate(el => { el.scrollTop = 60; });
      const before = await layout();
      expect(before.overflow).toBe(0);
      expect(before.scroll).toBe(60);
      for (const name of ['Sign out', 'Done']) {
        await expect(dialog.getByRole('button', { name })).toBeInViewport({ ratio: 1 });
      }
      await dialog.getByRole('button', { name: 'Delete account' }).click();
      expect(await layout()).toEqual(before);
      await dialog.getByRole('button', { name: 'Cancel' }).click();
      expect(await layout()).toEqual(before);
    });
  });
}
