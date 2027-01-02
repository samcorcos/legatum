import { expect, test } from './fixtures';
import { active, key, openMissionGame } from './missionSave';

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) test.describe(`mission gift at ${size.width}`, () => {
  test.use({ viewport: size });
  test('choose a recipient, split a gift and cancel', async ({ page }) => {
    await openMissionGame(page, { deals: true, missions: { [key(3, 2)]: active(35, 'Basel', 2, [0, 0]) } });
    await page.getByTestId('open-missions').click();
    await page.getByTestId('mission-3-2').click();
    const card = page.getByTestId('mission-card'), who = card.getByLabel('Give Gold to'), amount = card.getByRole('spinbutton');
    await expect(who).toBeVisible();
    await who.selectOption({ index: 1 });
    await expect(amount).toHaveValue('100');
    await expect(card.getByTestId('gift-forecast')).toBeVisible();
    await card.getByTestId('gift-forecast').scrollIntoViewIfNeeded();
    if (process.env.LEGATUM_SHOTS) await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/3885-${size.width}.png` });
    expect(await card.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(0);
    await amount.fill('40');
    await card.getByTestId('give-gold').click();
    await expect(card.getByTestId('gift-queued')).toContainText('40');
    await who.selectOption({ index: 2 });
    await expect(amount).toHaveValue('60');
    await card.getByTestId('give-gold').click();
    await expect(card.getByTestId('gift-queued')).toContainText('60');
    await who.selectOption({ index: 3 });
    await expect(card.getByRole('status')).toContainText('queued at least 100 Gold');
    await expect(card.getByRole('alert')).toHaveCount(0);
    await expect(amount).toHaveCount(0);
    if (process.env.LEGATUM_SHOTS) await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/covered-${size.width}.png` });
    await who.selectOption({ index: 2 });
    await card.getByText('Cancel', { exact: true }).click();
    await who.selectOption({ index: 1 });
    await card.getByText('Cancel', { exact: true }).click();
    await expect(card.getByTestId('give-gold')).toBeEnabled();
  });

  test('a one-sided Trade explains how to give a mission gift without blocking the deal', async ({ page }) => {
    await openMissionGame(page, { deals: true, missions: { [key(3, 2)]: active(35, 'Basel', 2, [0, 0]) } });
    await page.evaluate(() => {
      const game = (window as unknown as { legatum: { getState(): { set(values: object): void } } }).legatum.getState();
      // This save has a road to the Mongols.
      game.set({ diplomacyTakeover: { mode: 'deal', team: 6, kind: 'Trade', gold: 100 } });
    });
    const table = page.getByTestId('deal-table'), hint = table.getByText(/Use Give Gold instead/);
    await expect(hint).toBeVisible();
    await hint.scrollIntoViewIfNeeded();
    await expect(hint).toBeInViewport();
    if (process.env.LEGATUM_SHOTS) await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/3885-deal-${size.width}.png` });
    await table.getByTestId('deal-they-give-add-gpt').click();
    await expect(hint).toHaveCount(0);
  });

  test('a war-subsidy mission annotates eligible recipients with who they are at War with', async ({ page }) => {
    await openMissionGame(page, { faction: 'Byzantium', deals: true, missions: { [key(1, 2)]: active(35, 'Basel', 2, [0, 0]) } });
    await page.getByTestId('open-missions').click();
    await page.getByTestId('mission-1-2').click();
    const card = page.getByTestId('mission-card'), who = card.getByLabel('Give Gold to');
    await expect(who).toBeVisible();
    const options = (await who.locator('option').allTextContents()).slice(1);
    expect(options).toEqual([
      'Byzantium · AI 4 (At War with the Mongols)',
      'Mongols (At War with Byzantium · AI 4)',
    ]);
    await who.selectOption({ index: 1 });
    const war = card.getByTestId('mission-gift-war');
    await expect(war).toHaveText('At War with the Mongols since turn 178.');
    await expect(card.getByTestId('gift-forecast')).toBeVisible();
    await card.getByTestId('gift-forecast').scrollIntoViewIfNeeded();
    if (process.env.LEGATUM_SHOTS) await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/subsidy-${size.width}x${size.height}.png` });
    expect(await card.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(0);
    expect(await war.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(0);
  });
});
