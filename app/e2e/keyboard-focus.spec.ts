import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { postGameSave } from '../src/test/postGameFixture';
import { coreFixture } from '../src/test/coreFixture';
import { supplyCity } from '../src/test/supplyFixture';

const ink = 'rgb(43, 36, 25)';

test('keyboard focus follows the dark end plate and the paper report', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { game, turn } = postGameSave('swiss-win');
  await openGame(page, game, { turn, waitTurn: false });
  await expect(page.getByTestId('game-reveal')).toHaveAttribute('data-settled', 'true');
  await page.keyboard.press('Tab');
  const action = page.locator('.gr-actions .btn.primary');
  await action.focus();
  await expect(action).toHaveCSS('outline-color', 'rgb(243, 234, 214)');
  await action.press('Enter');
  const tab = page.locator('.pg-tab-btn').first();
  await tab.focus();
  await expect(tab).toHaveCSS('outline-color', ink);
  await expect(tab).toHaveCSS('outline-style', 'solid');
});

test('Esc restores an inset ink frame on the supply chip', async ({ page }) => {
  await openGame(page, coreFixture(supplyCity('short')), { turn: 12 });
  const chip = page.locator('.supply-stat.supply-iron');
  await chip.click();
  await expect(page.locator('.supply-tip')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(chip).toHaveAttribute('data-esc-focus');
  await expect(chip).toHaveCSS('outline-color', ink);
  await expect(chip).toHaveCSS('outline-offset', '-2px');
});

test('phone Back keeps the keyboard outline within the viewport', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 568 });
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^(Single Player|New game)/ }).click();
  await page.keyboard.press('Tab');
  const back = page.getByTestId('page-back');
  await back.focus();
  await expect(back).toHaveCSS('outline-color', ink);
  await expect(back).toHaveCSS('outline-style', 'solid');
  await expect(back).toHaveCSS('outline-offset', '0px');
  await page.emulateMedia({ forcedColors: 'active' });
  await expect(back).toHaveCSS('outline-style', 'solid');
});

for (const size of [{ width: 320, height: 568 }, { width: 390, height: 664 }]) {
  test(`the title's main button shows the keyboard outline at ${size.width}×${size.height}`, async ({ page }) => {
    await page.setViewportSize(size);
    await page.goto('/?client=wasm');
    const main = page.locator('.title-main .btn.big.primary');
    await expect(main).toHaveCSS('outline-style', 'none');
    await page.keyboard.press('Tab');
    await main.focus();
    await expect(main).toHaveCSS('outline-color', ink);
    await expect(main).toHaveCSS('outline-style', 'solid');
  });
}

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  for (const desk of [false, true]) {
    const controls = desk ? ['.d-turn', '.d-anyway'] : ['.topbar .research-chip'];
    test(`inset focus on ${controls.join(' and ')} at ${size.width}×${size.height}`, async ({ page }) => {
      await page.setViewportSize(size);
      await openGame(page, coreFixture(supplyCity('short')), { turn: 12, url: desk ? '/?client=wasm&desk=1' : '/?client=wasm' });
      await page.keyboard.press('Tab');
      const buttons = controls.map((selector) => page.locator(selector));
      if (!desk) {
        const leaders = page.locator('.lr-medallion');
        await expect(leaders).toHaveCount(2);
        buttons.push(leaders.first(), leaders.last());
      }
      for (const control of buttons) {
        await control.focus();
        await expect(control).toHaveCSS('outline-style', 'solid');
        await expect(control).toHaveCSS('outline-color', desk ? 'rgb(242, 234, 216)' : ink);
        await expect(control).toHaveCSS('outline-offset', '-3px');
      }
    });
  }
}
