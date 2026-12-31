// Screen tour, the victory race, holdings and objective cards. One of the domain slices of the old e2e/screen-tour.spec.ts; run it alone with
// `npx playwright test e2e/tour/victory-race`. Shots land in test-results/screen-tour/<size>/victory-race/.
import { test, expect } from '../fixtures';
import type { Page } from '@playwright/test';
import { openRivals } from '../rivalsDrawer';
import { coreFixture } from '../../src/test/coreFixture';
import { progressFixture } from '../../src/test/progressFixture';
import { stageHold, stageHoldings } from '../vpStage';
import { ALARM_TURN, alarmCoreSave } from '../../src/test/alarmFixture';
import { eliminatedCoreSave, ELIMINATED_TURN } from '../../src/test/eliminatedFixture';
import { holdBroken, holdStarted, stageHoldReport } from '../holdFixture';
import { gameOverCoreSave } from '../../src/test/gameOverFixture';
import { SIZES, loadFixture, shot, type GameWindow } from './helpers';
import { setMapSeed } from '../mapSeed';

// Each test starts from its own save, so tests can run on separate workers.
test.describe.configure({ mode: 'parallel' });

async function openLedgerFromRivals(page: Page) {
  await page.getByTestId('leader-ribbon-popover').getByRole('button', { name: 'Score ledger', exact: true }).click();
  const sheet = page.getByTestId('objective-sheet');
  await expect(sheet).toBeVisible();
  return sheet;
}

for (const size of SIZES) test.describe(`screen tour ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('victory reveal is already settled with Map animations Off', async ({ page }) => {
    await page.addInitScript(() => localStorage.setItem('legatum.combat-fx', JSON.stringify({ enabled: false })));
    await loadFixture(page, gameOverCoreSave('victory'), 164);
    const reveal = page.getByTestId('game-reveal');
    await expect(reveal).toHaveAttribute('data-settled', 'true');
    await expect(page.locator('.go-row b').first()).not.toHaveText(/^0\/10$/);
    await shot(page, size, '44d-victory-animations-off');
  });

  test('victory hold: the alarm for a rival, for you and for an ally, and the broken-hold notice', async ({ page }) => {
    await loadFixture(page, alarmCoreSave(), ALARM_TURN);
    const alarm = page.getByTestId('alarm-screen');
    for (const [team, name] of [[3, '44-alarm-hold-rival'], [0, '44b-alarm-hold-self'], [1, '44c-alarm-hold-ally']] as const) {
      await stageHoldReport(page, [holdStarted(team)], { holding: { team, held: 1, needed: 10 } });
      await expect(alarm).toHaveAttribute('data-alarm', 'victoryHold');
      await expect(alarm).toHaveAttribute('data-armed', '');
      await page.mouse.move(5, size.height / 2);
      await shot(page, size, name);
      if (team === 3) {
        // A rival's alarm leads with Declare war while it is legal; Esc dismisses it.
        await expect(alarm.locator('.alarm-primary')).toHaveAccessibleName(/^(Declare War on|Declare War and join|Join the coalition)/);
        await page.keyboard.press('Escape');
      } else await alarm.getByRole('button', { name: /^See the race/ }).click();
      await expect(alarm).toHaveCount(0);
      await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ vpExpanded: false }));
    }
    await stageHoldReport(page, [holdBroken(3)], { reportOpen: true });
    await expect(page.getByRole('complementary', { name: 'Turn report' }).locator('.rline', { hasText: /was broken after 6\sof\s10 turns/ })).toBeVisible();
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '45-hold-broken-report');
  });

  test('an eliminated empire leaves the race and the diplomacy list (it stays only in history)', async ({ page }) => {
    await loadFixture(page, eliminatedCoreSave(), ELIMINATED_TURN);
    await openRivals(page);
    const rivals = page.getByTestId('leader-ribbon-popover');
    // Six empires, one knocked out: five rows, the fallen Athens among none of them.
    await expect(rivals.locator('.rv-row')).toHaveCount(5);
    await expect(rivals).not.toContainText('Athens');
    await shot(page, size, '76-eliminated-race');
    const sheet = await openLedgerFromRivals(page);
    await expect(sheet).not.toContainText('Athens');
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '77-eliminated-race-expanded');
    await page.keyboard.press('Escape');
    await expect(page.getByTestId('objective-sheet')).toHaveCount(0);
    await openRivals(page);
    await rivals.getByRole('button', { name: /^Diplomacy( \(\d+\))?$/ }).click();
    const empires = page.getByRole('list', { name: 'Empires' });
    await expect(empires.locator('.empire-row')).toHaveCount(4);
    await expect(empires.locator('.empire-pick-name').filter({ hasText: 'Athens' })).toHaveCount(0);
    // Its betrayer still answers for it: other AI empires remember, so Switzerland's row says so (#4503).
    await expect(page.locator('.betrayal-line')).toHaveText([/^\s*Betrayed Athens on turn 30\. Other AI empires remember until turn 50\.\s*$/]);
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '78-eliminated-diplomacy');
  });

  // The victory race with holdings: the rivals table in the sidebar, and every way to score in the Score ledger.
  test('victory race holdings with 2 empires, and a token card', async ({ page }) => {
    await loadFixture(page, coreFixture(progressFixture().fixture), 2);
    await stageHoldings(page);
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '79a-vp-holdings-2-empires');
    // Your scored missions are tokens in your column of the ledger.
    const sheet = await openLedgerFromRivals(page);
    await expect(sheet.locator('.sl-row.k-mission td.mine .sl-token').first()).toBeVisible();
    await shot(page, size, '79b-vp-token-card-title-2-empires');
  });

  test('victory race holdings with 8 empires, and a token card', async ({ page }) => {
    await page.addInitScript(() => {
      if (location.protocol.startsWith('http')) localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
    });
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await setMapSeed(page, '424242');
    await page.getByRole('button', { name: /^Start game/ }).click();
    await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
    await expect(page.locator('.loading-screen')).toHaveCount(0);
    await stageHoldings(page);
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '79d-vp-holdings-8-empires');
    await stageHold(page, { mine: true });
    await shot(page, size, '79g-vp-hold-countdown-8-empires');
    // The rival's scored mission is a token in its column of the ledger.
    const sheet = await openLedgerFromRivals(page);
    await expect(sheet.locator('.sl-row.k-mission td:not(.mine) .sl-token').first()).toBeVisible();
    await page.mouse.move(5, size.height - 5);
    await shot(page, size, '79e-vp-token-card-rival-8-empires');
  });

  // The score ledger opens from the Victory race's Score ledger link, in both scenarios.
  test('score ledger with 2 empires, from the Victory race', async ({ page }) => {
    await loadFixture(page, coreFixture(progressFixture().fixture), 2);
    await stageHoldings(page);
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '80a-vp-chip-2-empires');
    await page.locator('.vp .vhc-head button.link').click();
    await expect(page.getByTestId('objective-sheet')).toBeVisible();
    await page.mouse.move(5, size.height - 5);
    await expect(page.locator('.sl-col')).toHaveCount(2);
    await shot(page, size, '80b-score-ledger-2-empires');
  });

  test('score ledger with 8 empires, from the Victory race', async ({ page }) => {
    await page.addInitScript(() => {
      if (location.protocol.startsWith('http')) localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
    });
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    // A new lobby has 6 empires; this shot is the full table of 8, so add the last two.
    for (let i = 0; i < 2; i++) await page.getByRole('button', { name: /^\+ Add an AI empire/ }).click();
    await setMapSeed(page, '424242');
    await page.getByRole('button', { name: /^Start game/ }).click();
    await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
    await expect(page.locator('.loading-screen')).toHaveCount(0);
    await stageHoldings(page);
    await page.locator('.vp .vhc-head button.link').click();
    await expect(page.getByTestId('objective-sheet')).toBeVisible();
    await page.mouse.move(5, size.height - 5);
    await expect(page.locator('.sl-col')).toHaveCount(8);
    await shot(page, size, '80c-score-ledger-8-empires');
  });
});
