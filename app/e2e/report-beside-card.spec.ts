import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { createState, makeStandardSetup } from '../src/test/fixtureEngine';
import { loadFixture, stageHallReport, type GameWindow } from './tour/helpers';

// The first story card of a turn holds the turn report back; a later one shares a tall window with it. Up to 800 px tall
// that left the report a heading and no whole line to read (#2535), so there the report opens once the cards end.
for (const [width, height] of [[1000, 600], [1280, 800], [1440, 900]]) test.describe(`Turn report beside a later card at ${width}×${height}`, () => {
  test.use({ viewport: { width, height } });
  test('the report shows its lines or waits for the card', async ({ page }, info) => {
    const setup = makeStandardSetup('1768', 'Sparta', 'Mongols', 'Ada', 'Rival');
    setup.rule_experiments = { start_met: true };
    setup.players = setup.players.slice(0, 6).map((p, team) => ({ ...p, team, is_human: team === 0 }));
    const state = createState(setup);
    state.turn = 32;
    const [first, second] = state.cities;
    for (const [city, name] of [[first, 'Sarai'], [second, 'Karakorum']] as const) Object.assign(city, { name, founder: 1, owner: 0, resistance: 3 });
    await loadFixture(page, coreFixture(state), state.turn);
    await page.evaluate(() => {
      const game = (window as unknown as GameWindow).legatum.getState();
      game.select(null);
      game.set({ techOpen: false });
    });
    const taken = [first, second].map((city) => ({ type: 'CityCaptured' as const, city: city.id, from: 1, to: 0 }));
    const story = async () => {
      await stageHallReport(page, taken);
      await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ reportOpen: true, focus: null }));
    };
    await story();
    const card = page.locator('.moment-card'), report = page.locator('.report');
    await expect(card).toContainText('Sarai');
    // Said on the card at every size: a short window hides the lines below the quote.
    await expect(card.getByText('In resistance for 3 turns')).toBeInViewport({ ratio: 1 });
    await expect(report).toHaveCount(0);
    // Closing the first card brings the second, and frees the report.
    await card.getByRole('button', { name: 'Dismiss celebration' }).click();
    await expect(card).toContainText('Karakorum');
    await page.screenshot({ path: info.outputPath('second-card.png'), animations: 'disabled' });
    const line = report.locator('.rline', { hasText: 'You captured Karakorum' });
    if (height <= 800) await expect(report).toHaveCount(0);
    else await expect(line).toBeInViewport({ ratio: 1 });
    await card.getByRole('button', { name: 'Dismiss celebration' }).click();
    await expect(card).toHaveCount(0);
    await expect(line).toBeInViewport({ ratio: 1 });
    // Pressing Turn report while a card holds the report back opens it, rather than cancelling it with the card.
    await story();
    await expect(card).toContainText('Sarai');
    await expect(report).toHaveCount(0);
    await page.locator('.last-turn').click();
    await expect(card).toHaveCount(0);
    await expect(line).toBeInViewport({ ratio: 1 });
    // Show on map on the last card opens the report with the same press: the place stays clear of it.
    // With another city's panel open too, a small window has the least room left.
    for (const panel of [false, true]) {
      await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select(id === null ? null : { kind: 'city', id }), panel ? second.id : null);
      await expect(page.locator('.city-panel')).toHaveCount(panel ? 1 : 0);
      await stageHallReport(page, taken.slice(0, 1));
      await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ reportOpen: true, focus: null }));
      await expect(report).toHaveCount(0);
      await card.getByRole('button', { name: /Show on map/ }).click();
      await expect(report).toBeVisible();
      await page.waitForTimeout(600);
      await page.screenshot({ path: info.outputPath(`show-on-map${panel ? '-city-panel' : ''}.png`), animations: 'disabled' });
      // The whole banner is clear, not only the tile: its name and meters say which city this is.
      const banner = await page.evaluate((id) => {
        const map = (window as unknown as { legatumMap: { banners: { city: number; cover: { x: number; y: number; w: number; h: number } }[] } }).legatumMap;
        const { cover } = map.banners.find((x) => x.city === id)!, b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
        return { x: cover.x + b.left, y: cover.y + b.top, w: cover.w, h: cover.h };
      }, first.id);
      const box = (await report.boundingBox())!;
      const gap = Math.max(box.x - banner.x - banner.w, banner.x - box.x - box.width, box.y - banner.y - banner.h, banner.y - box.y - box.height);
      expect(gap, `the city and its banner are clear of the report${panel ? ' beside a city panel' : ''}`).toBeGreaterThan(4);
    }
  });
});
