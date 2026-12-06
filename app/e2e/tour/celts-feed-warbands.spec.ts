// UI review of PR #946 (Feed the warbands): the Celts pay Gold for every barbarian camp within reach of their cities.
// Shots: the Celts' faction sheet (the new price on "Barbarians don't attack the Celts."), the Guide's Celts section
// ("Feeding the warbands"), the Gold breakdown with the new upkeep line, the goal's ledger line and its confirm.
// Run alone: `npx playwright test e2e/tour/celts-feed-warbands`. Shots land in test-results/screen-tour/<size>/celts-feed-warbands/.
import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { wildCalledState, wildCoreSave } from '../../src/test/goalActionsFixture';
import { SIZES, ledgerGoal, loadFixture, parkMouse, shot } from './helpers';

for (const size of SIZES) test.describe(`celts feed the warbands ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('the Celts sheet shows the price, and the Guide explains it', async ({ page }) => {
    test.setTimeout(120_000);
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
    const stage = page.locator('dialog[data-testid="faction-stage"][open]');
    await stage.locator('[role=option][data-faction="Celts"]').click();
    await parkMouse(page);
    await shot(page, size, '01-celts-sheet');
    const price = stage.getByText(/Each barbarian camp within/).first();
    await expect(price).toBeVisible();
    await price.scrollIntoViewIfNeeded();
    await parkMouse(page);
    await shot(page, size, '02-celts-sheet-price-row');
    await price.hover();
    await page.waitForTimeout(600);
    await shot(page, size, '03-celts-sheet-price-hover');
    console.log(`[${size.name}] sheet text: ${(await stage.innerText()).replace(/\s+/g, ' ')}`);
    // The sheet's own "Full rules" link is not in the lobby picker: open How to Play from the title screen.
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^How to Play/ }).click();
    const guide = page.getByRole('dialog', { name: 'How to Play', exact: true });
    for (const [chapter, text, name] of [[/Simultaneous combat/, /^Feeding the warbands\./, '05-guide-feeding-the-warbands'], [/The victory race/, /^Raise the Warbands \(Celts\)/, '06-guide-race-raise-the-warbands']] as const) {
      await guide.getByRole('button', { name: chapter }).click();
      const para = guide.locator('.guide-page p', { hasText: text }).first();
      await para.scrollIntoViewIfNeeded();
      await expect(para).toBeVisible();
      await parkMouse(page);
      await shot(page, size, name);
    }
  });

  test('a Celtic Gold breakdown lists the warbands', async ({ page }) => {
    test.setTimeout(120_000);
    const s = wildCalledState();
    await loadFixture(page, coreFixture(s), s.turn);
    const gold = page.locator('.gold-stat').first();
    await gold.click();
    await page.waitForTimeout(700);
    // The PR adds "Feeding the warbands" to the upkeep breakdown; the top bar's Gold breakdown is what the player sees.
    await expect(page.locator('.tip-pinned, .tip-card, [role=dialog], [role=tooltip]').filter({ hasText: 'Gold per turn' }).first()).toBeVisible();
    expect.soft(await page.getByText(/Feeding the warbands/).count(), 'the Gold breakdown names the warband upkeep').toBeGreaterThan(0);
    await shot(page, size, '07-gold-breakdown-warbands');
    console.log(`[${size.name}] gold tip: ${(await page.locator('[role=tooltip], .tip-pop, .tip-content').last().innerText().catch(() => '')).replace(/\s+/g, ' ')}`);
    await page.keyboard.press('Escape');
    await parkMouse(page);
    const line = await ledgerGoal(page, { mine: true });
    await line.hover();
    await page.waitForTimeout(600);
    await shot(page, size, '08-ledger-goal-line');
    console.log(`[${size.name}] ledger line: ${(await line.innerText()).replace(/\s+/g, ' ')}`);
  });

  test('the Raise the Warbands confirm', async ({ page }) => {
    test.setTimeout(120_000);
    await loadFixture(page, wildCoreSave(), 100);
    const row = page.locator('[data-goal-action="CallTheWild"]');
    await row.scrollIntoViewIfNeeded();
    await row.getByRole('button', { name: /^Raise the Warbands/ }).click();
    const d = page.locator('dialog[data-goal-dialog="CallTheWild"][open]');
    await expect(d).toBeVisible();
    await parkMouse(page);
    await shot(page, size, '09-raise-confirm');
    console.log(`[${size.name}] confirm: ${(await d.innerText()).replace(/\s+/g, ' ')}`);
  });
});
