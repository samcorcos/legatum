import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { coreFixture } from '../src/test/coreFixture';
import { marketState } from '../src/test/marketState';

for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
  test(`Karakorum and the Keshig in a Mongol city at ${width}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    const state = marketState({ faction: 'Mongols', techs: ['Horsemanship', 'IronWorking', 'Writing'] });
    state.cities[0]!.name = 'Karakorum';
    await openGame(page, coreFixture(state), { turn: 120, waitTurn: false });
    await page.evaluate(() => (window as unknown as { legatum: { getState(): { select(s: object, jump: boolean): void } } }).legatum.getState().select({ kind: 'city', id: 0 }, true));
    const guide = page.getByRole('dialog', { name: 'How to Play' });
    for (const name of ['Karakorum', 'the Keshig']) {
      if (name === 'the Keshig') await page.getByRole('button', { name: 'Details of Keshig', exact: true }).click();
      const title = 'History of ' + name;
      await page.getByRole('button', { name: title, exact: true }).click();
      const article = guide.getByRole('region', { name: title, exact: true });
      await expect(article.getByRole('heading')).toBeInViewport();
      await article.getByText('Read more', { exact: true }).click();
      if (process.env.LEGATUM_SHOTS) await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/${name}-${width}.png` });
      await page.keyboard.press('Escape');
      await expect(page.locator('.city-panel')).toBeVisible();
    }
  });
}

for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
  test(`Switzerland explains the military missions at ${width}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await openGame(page, coreFixture(marketState({ faction: 'Switzerland' })), { turn: 120, waitTurn: false });
    await page.keyboard.type('?');
    const guide = page.getByRole('dialog', { name: 'How to Play' });
    await guide.getByRole('button', { name: /The peoples/ }).click();
    await guide.getByRole('button', { name: 'History of Switzerland' }).click();
    const article = guide.getByRole('region', { name: 'History of Switzerland' });
    await article.getByText('Read more', { exact: true }).click();
    await article.getByText(/Why fight/).click();
    await expect(article.getByText(/Sell back the Vaud/)).toBeVisible();
    if (process.env.LEGATUM_SHOTS) await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/swiss-${width}.png` });
  });
}
