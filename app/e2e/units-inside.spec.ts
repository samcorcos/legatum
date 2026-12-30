// No War while your units are in their territory (rules 200, issue 4136): the War plate and the call to arms show the
// button off, the reason, and each unit with a way to it.
import type { Page } from '@playwright/test';
import { callToArmsCoreSave } from '../src/test/allianceFixture';
import { openGame } from './autosave';
import { expect, test } from './fixtures';
import type { GameWindow } from './tour/helpers';

const SHOTS = process.env.LEGATUM_SHOTS;
const SIZES = [{ width: 1000, height: 600 }, { width: 1440, height: 900 }];
const takeover = (page: Page, t: object | null) => page.evaluate((t) => (window as unknown as GameWindow).legatum.getState().set({ diplomacyTakeover: t as never }), t);

for (const { width, height } of SIZES) {
  test.describe(`${width}x${height}`, () => {
    test.use({ viewport: { width, height } });
    test('units inside hold up a declaration and a call to arms', async ({ page }) => {
      await openGame(page, callToArmsCoreSave(false, false, true), { turn: 16, waitTurn: false });
      const shot = async (name: string) => { if (SHOTS) { await page.waitForTimeout(700); await page.screenshot({ path: `${SHOTS}/${name}-${width}.png` }); } };
      const inside = (scope: ReturnType<Page['getByTestId']>) => scope.getByTestId('units-inside').getByRole('listitem');

      // The call to arms.
      await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().views?.[0]?.turn)).toBe(16);
      await page.waitForTimeout(500);
      await takeover(page, { mode: 'offer', id: 3 });
      const call = page.getByTestId('answer-call');
      await expect(call).toContainText("You can't join this War while you have units in their territory");
      await expect(inside(call)).toHaveCount(2);
      await expect(call.getByTestId('answer-accept')).toBeDisabled();
      await expect(call.getByTestId('answer-decline')).toBeEnabled();
      await shot('call');

      // The declaration.
      await takeover(page, { mode: 'war', team: 2 });
      const plate = page.getByTestId('war-takeover');
      await expect(plate).toContainText("You can't declare War while you have units in their territory");
      await expect(plate.getByRole('button', { name: 'Declare War' })).toBeDisabled();
      await expect(inside(plate)).toHaveText([/^Your Spearman/, /^Your Settler/]);
      const sideways = await page.evaluate(() => document.documentElement.scrollWidth > innerWidth);
      expect(sideways).toBe(false);
      await shot('war');

      // Show on map leaves the plate and centres on the unit.
      await plate.getByRole('button', { name: /^Show on map: Your Spearman/ }).click();
      await expect(plate).toHaveCount(0);
      const at = await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState();
        const hex = s.focus!.hex;
        return s.views![0].units.find((u) => u.owner === 0 && u.pos.q === hex.q && u.pos.r === hex.r)?.kind;
      });
      expect(at).toBe('Spearman');
      const selected = await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState();
        const sel = s.selection;
        return sel?.kind === 'unit' ? s.views![0].units.find((u) => u.id === sel.id)?.kind : null;
      });
      expect(selected).toBe('Spearman');
      await shot('map');
    });
  });
}
