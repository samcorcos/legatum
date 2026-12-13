import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { createState, makeStandardSetup } from '../src/test/fixtureEngine';
import { SIZES, loadFixture, stageHallReport, type GameWindow } from './tour/helpers';

// The first capture can stack seven rivals at zero. Continue must clear the race without a swipe.
for (const size of [{ name: '390x664', width: 390, height: 664 }, { name: '375x667', width: 375, height: 667 }, ...SIZES]) {
  test.describe(`VP scored at ${size.name}`, () => {
    test.use({ viewport: { width: size.width, height: size.height }, hasTouch: size.width < 700 });
    for (const seats of [6, 8]) test(`${seats} empires on the track`, async ({ page }, info) => {
      const setup = makeStandardSetup('1756', 'Sparta', 'Mongols', 'Ada', 'Rival');
      setup.rule_experiments = { start_met: true };
      setup.players = setup.players.slice(0, seats).map((p, team) => ({ ...p, team, is_human: team === 0 }));
      const state = createState(setup);
      state.turn = 24;
      await loadFixture(page, coreFixture(state), state.turn);
      await page.evaluate(() => {
        const game = (window as unknown as GameWindow).legatum.getState();
        const views = [...game.views!];
        const v = views[game.seat];
        views[game.seat] = { ...v, standings: v.standings.map((row) => ({ ...row, vp: row.members.includes(v.me) ? 1 : 0 })) };
        game.set({ views, techOpen: false });
      });
      await stageHallReport(page, [
        { type: 'CityCaptured', city: 9, from: 1, to: 0 },
        { type: 'CapitalTaken', captor: 0, capital: 9, name: 'Karakorum' },
      ]);
      const award = page.getByTestId('vp-takeover');
      await expect(award.getByTestId('vp-next')).toBeVisible();
      await expect(award.locator('[data-vp="0"] .vp-piece')).toHaveCount(seats - 1);
      await expect(award.locator('[data-vp="1"] .vp-piece.mine')).toHaveCount(1);
      await page.evaluate(() => document.fonts.ready.then(() => undefined));
      await page.screenshot({ path: info.outputPath(`karakorum-${seats}-${size.name}.png`), animations: 'disabled' });
      const go = award.getByRole('button', { name: /^Continue/ });
      await expect(go).toBeInViewport({ ratio: 1 });
      const track = award.getByTestId('vp-track');
      await expect(track.locator('.vp-space')).toHaveCount(11);
      await expect(track).toBeInViewport({ ratio: 1 });
      const bottom = await track.evaluate(el => el.getBoundingClientRect().bottom);
      expect(bottom).toBeLessThan(await go.evaluate(el => el.getBoundingClientRect().top));
      await go.click();
      await expect(award).toBeHidden();
    });
  });
}
