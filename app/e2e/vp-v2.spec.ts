import { SIZES as TOUR_SIZES, loadFixture, stageHallReport } from './tour/helpers';
// The victory race, score ledger holdings and scroll, and the VP scored takeover.
import type { Locator, Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { disableHints, openGame } from './autosave';
import type { useGame } from '../src/store';
import { coreFixture } from '../src/test/coreFixture';
import { FixtureClient, createState, makeStandardSetup } from '../src/test/fixtureEngine';
import { progressFixture } from '../src/test/progressFixture';
import { stageHold, stageHoldings } from './vpStage';
import { choosePeople, setMapSeed } from './mapSeed';

type GameWindow = Window & { legatum: typeof useGame };

const SIZES = [{ width: 1000, height: 600 }, { width: 1440, height: 900 }];

async function startEightEmpires(page: Page, addAi = 0) {
  await disableHints(page);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  for (let i = 0; i < addAi; i++) await page.getByRole('button', { name: /^\+ Add an AI empire/ }).click();
  await setMapSeed(page, '424242');
  await choosePeople(page, 'Switzerland');
  await page.getByRole('button', { name: /^Start game/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
  await expect(page.locator('.loading-screen')).toHaveCount(0);
}

test.describe('race and ledger holdings', () => {

  async function twoEmpires(page: Page) {
    await openGame(page, coreFixture(progressFixture().fixture), { turn: 2 });
  }

  async function openLedgerFromRace(page: Page) {
    await page.locator('.vp .vhc-head button.link').click();
    const sheet = page.getByTestId('objective-sheet');
    await expect(sheet.locator('.sl-table')).toBeVisible();
    return sheet;
  }

  for (const size of SIZES) {
    for (const scenario of [{ name: '2 empires', start: twoEmpires, rows: 2 }, { name: '8 empires', start: (p: Page) => startEightEmpires(p, 2), rows: 8 }]) {
      test.describe(`ledger holdings, ${scenario.name} at ${size.width}x${size.height}`, () => {
        test.use({ viewport: size });

        test('each way to score shows its holder, an empty socket and the missions behind it', async ({ page }) => {
          await scenario.start(page);
          await stageHoldings(page);
          const sheet = await openLedgerFromRace(page);
          await expect(sheet.locator('.sl-col')).toHaveCount(scenario.rows);
          await expect(sheet.locator('.sl-col.mine')).toHaveCount(1);
          // gate-allow: the Score ledger still has rows
          const kept = sheet.locator('.sl-row[data-row="missions-kept"]'), held = sheet.locator('.sl-row[data-row="missions-held"]');
          await expect(kept.locator('.sl-token')).toHaveCount(2);
          await expect(kept.locator('.sl-socket')).toHaveCount(scenario.rows - 2);
          await expect(held.locator('td.mine .sl-token')).toHaveCount(1);
          await expect(held.locator('td:not(.mine) .sl-socket')).toHaveCount(scenario.rows - 1);
          await kept.locator('button').click();
          await expect(sheet.locator('#sl-detail-missions-kept li.me .sl-goal-state')).toHaveText('1 VP');
          await expect(sheet).not.toContainText(/fastest|recommend|suggest/i);
        });

        test('a team at its target shows both countdowns under the right VP totals', async ({ page }) => {
          await scenario.start(page);
          await stageHoldings(page);
          await stageHold(page, { mine: true });
          const chip = page.locator('.vp .vhc-head button.link');
          await expect(chip).toContainText('Score ledger');
          await expect(page.locator('.race-headline')).toContainText(/win(s)? in 1/);
          const sheet = await openLedgerFromRace(page);
          await expect(sheet.locator('.sl-col.mine .sl-hold')).toContainText('win in 1');
          await expect(sheet.locator('.sl-col:not(.mine) .sl-hold')).toContainText('Wins in 3');
          await expect(sheet.locator('.sl-col.mine .sl-col-vp')).toContainText('/10');
          await expect(sheet.locator('.sl-col:not(.mine) .sl-col-vp').first()).toContainText('/10');
          await page.keyboard.press('Escape');
          await expect(sheet).toHaveCount(0);
        });
      });
    }
  }
});

test.describe('score ledger scroll and VP scored takeover', () => {
  for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
    test(`the score ledger keeps its head whole while its body scrolls, and its scoring marks remain visible (${width}x${height})`, async ({ page }) => {
      await page.setViewportSize({ width, height });
      await openGame(page, coreFixture(progressFixture().fixture), { turn: 2 });
      await stageHoldings(page);
      await stageHold(page);
      const scroll = page.locator('.right-sidebar .sidebar-scroll');
      await scroll.evaluate((el) => { el.scrollTop = el.scrollHeight; });
      const headlineFit = await scroll.evaluate((el) => {
        const area = el.getBoundingClientRect(), headline = el.querySelector('.race-headline')!.getBoundingClientRect();
        return { top: headline.top - area.top, bottom: headline.bottom - area.bottom };
      });
      expect(headlineFit.top).toBeGreaterThanOrEqual(-1);
      expect(headlineFit.bottom).toBeLessThanOrEqual(1);
      await scroll.evaluate((el) => { el.scrollTop = 0; });
      await page.getByTestId('leader-ribbon-ledger').click();
      const sheet = page.getByTestId('objective-sheet');
      await expect(sheet).toBeVisible();
      const head = sheet.locator('.sl-head'), body = sheet.locator('.sl-body');
      for (const top of [0, 1e6]) {
        await body.evaluate((el, y) => { el.scrollTop = y; }, top);
        const [h, p] = await Promise.all([head.boundingBox(), sheet.boundingBox()]);
        expect(h!.y).toBeGreaterThanOrEqual(p!.y);
        expect(h!.height).toBeGreaterThan(24);
        expect(await head.evaluate((el) => { const r = el.getBoundingClientRect(); return el.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)); })).toBe(true);
      }
      await body.evaluate((el) => { el.scrollTop = 0; });
      await expect(sheet.locator('.sl-row.k-mission')).toHaveCount(2);
      await expect(sheet.locator('.sl-row.k-capital')).toHaveCount(1);
      await expect(sheet.locator('.sl-row.k-mission .sl-token').first()).toBeVisible();
      await expect(sheet.locator('.sl-row.k-capital .sl-socket').first()).toBeVisible();
      const last = sheet.locator('.sl-row').last();
      await last.scrollIntoViewIfNeeded();
      const bounds = await Promise.all([last.boundingBox(), body.boundingBox()]);
      expect(bounds[0]!.y + bounds[0]!.height).toBeLessThanOrEqual(bounds[1]!.y + bounds[1]!.height + 1);
      await expect(sheet.getByRole('button', { name: 'Close score ledger' })).toBeInViewport();
      await page.keyboard.press('Escape');
      await expect(sheet).toHaveCount(0);
    });
  }

  for (const size of TOUR_SIZES) {
    test.describe(`VP scored at ${size.name}`, () => {
      test.use({ viewport: { width: size.width, height: size.height } });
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
});

test.describe('crowded score track', () => {
  test.use({ viewport: { width: 1000, height: 600 }, reducedMotion: 'reduce' });

  for (const size of SIZES) for (const scene of ['three scores', 'a pair tied with six', 'a pair tied with one'] as const) test(`${scene} on one space keep their own tags (${size.width}x${size.height})`, async ({ page }, testInfo) => {
    await page.setViewportSize(size);
    const pairView = scene !== 'three scores', six = scene === 'a pair tied with six';
    const setup = makeStandardSetup('1801', 'Sparta', 'India', 'Ada', 'Rival');
    const teams = pairView ? [0, 0, 1, 2, 3, 4, 5, 6] : [0, 1, 2, 3, 4, 4, 5, 5];
    setup.players = teams.map((team, i) => ({ ...setup.players[i % setup.players.length]!, team, is_human: i === 0 }));
    const client = new FixtureClient();
    await client.newGame(setup);
    const view = client.view(0);
    await loadFixture(page, client.save(), view.turn, false);
    view.standings = view.standings.map((s) => ({ ...s, target: 10 * s.members.length, vp: pairView ? (s.members.length > 1 ? 12 : six || s.team === 1 ? 6 : s.team < 5 ? 4 : 0) : s.members.length < 2 ? 5 : s.team === 4 ? 10 : 11 }));
    await page.evaluate((v) => (window as unknown as GameWindow).legatum.getState().set({ views: [v], techOpen: false }), view);
    const whole = async (track: Locator, screen: Locator) => {
      const groups = track.locator(pairView ? 'li[data-vp="12"] .track-group' : '.track-group');
      await expect(groups).toHaveCount(pairView ? 2 : 3);
      expect(await groups.evaluateAll((els) => els.map((el) => [el.querySelectorAll('.track-piece').length, el.querySelector('.track-tag')?.textContent ?? '']))).toEqual(pairView ? [[2, ''], [six ? 6 : 1, '6/10']] : [[4, ''], [2, '10/20'], [2, '11/20']]);
      const boxes = await groups.evaluateAll((els) => els.map((el) => { const b = el.getBoundingClientRect(); return [b.top, b.bottom]; }));
      for (let i = 1; i < boxes.length; i++) expect(boxes[i]![1]).toBeLessThanOrEqual(boxes[i - 1]![0]! + 0.5);
      await expect(track).toBeInViewport({ ratio: 1 });
      await expect(screen.getByRole('button', { name: /^Continue/ })).toBeInViewport({ ratio: 1 });
    };
    await stageHallReport(page, [
      { type: 'CityCaptured', city: 9, from: 2, to: 0 },
      { type: 'CapitalTaken', captor: 0, capital: 9, name: 'Karakorum' },
    ]);
    const award = page.getByTestId('vp-takeover');
    await expect(award).toBeVisible();
    await page.screenshot({ path: testInfo.outputPath('takeover.png'), animations: 'disabled' });
    await whole(award.getByTestId('vp-track'), award);
  });
});
