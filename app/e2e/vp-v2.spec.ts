import { SIZES as TOUR_SIZES, expectRaceWhole, loadFixture, meetEveryone, stageHallReport } from './tour/helpers';
import { revealSidebar } from './sidebarAssertions';
// VP v2, score ledger holdings/scroll, VP scored takeover, and desktop score check.
import { join } from 'node:path';
import type { Locator, Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { disableHints, openGame } from './autosave';
import type { useGame } from '../src/store';
import { coreFixture } from '../src/test/coreFixture';
import { FixtureClient, createState, makeStandardSetup } from '../src/test/fixtureEngine';
import { progressFixture } from '../src/test/progressFixture';
import { withV2, withWorldAges, type V2Options } from '../src/test/vpV2Fixture';
import { decadencePercent } from '../src/data';
import { endPlanning } from './turnActions';
import { chooseCapitalProduction } from './opening';
import { stageCityDecadence, stageHold, stageHoldings } from './vpStage';
import type { PlayerView } from '../src/types';
import { setMapSeed } from './mapSeed';
import { openRivals } from './rivalsDrawer';

type GameWindow = Window & { legatum: typeof useGame };

const SIZES = [{ width: 1000, height: 600 }, { width: 1440, height: 900 }];
const shots = process.env.VP_V2_SHOTS;
const stagedDecadence = decadencePercent(60, { decadenceSlope: 45 });

async function startEightEmpires(page: Page, addAi = 0) {
  await disableHints(page);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  for (let i = 0; i < addAi; i++) await page.getByRole('button', { name: /^\+ Add an AI empire/ }).click();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
  await expect(page.locator('.loading-screen')).toHaveCount(0);
}

/** Stage v2 numbers on the live view (render only). */
async function stage(page: Page, options: V2Options = {}) {
  const base = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return structuredClone(s.views![s.seat]); });
  const view: PlayerView = withV2(base, options);
  await page.evaluate((v) => { const store = (window as unknown as GameWindow).legatum, s = store.getState(); store.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) }); }, view);
  await expect(page.getByRole('region', { name: 'Victory race', exact: true })).toBeVisible();
}

async function shot(page: Page, name: string, size: { width: number }) {
  await page.mouse.move(4, 300);
  // Let the sheet's fade-in finish.
  await page.waitForTimeout(350);
  if (shots) await page.screenshot({ path: join(shots, `${name}-${size.width}.png`) });
}

test.describe('VP v2 and ledger holdings', () => {
test.beforeEach(async ({ page }) => { await page.addInitScript(() => { try { localStorage.setItem('legatum.dev.no-era-hud', '1'); } catch { /* storage blocked */ } }); });

for (const size of SIZES) {
  test.describe(`VP v2 at ${size.width}x${size.height}`, () => {
    test.use({ viewport: size });

    test('the ledger lists each begun Age’s card, scorers and your progress', async ({ page }) => {
      await startEightEmpires(page);
      await page.getByTestId('leader-ribbon-ledger').click();
      const sheet = page.getByTestId('objective-sheet');
      await expect(sheet.locator('.sl-row.k-work')).toHaveCount(1);
      // No Age has begun on turn 1: its card stays hidden until the first empire enters the era.
      await expect(sheet.locator('.sl-row.k-era')).toHaveCount(0);
      await expect(sheet).not.toContainText(/Developed Empire|Six Technologies|Twenty Population|Most Populous|Most Territory/);
      await page.keyboard.press('Escape');
      await stage(page, { era: 2, scored: [] });
      await page.getByTestId('leader-ribbon-ledger').click();
      const era2 = sheet.locator('.sl-row[data-row="era-2"]');
      await expect(era2.locator('.sl-status')).toContainText('open to every empire');
      if (await era2.locator('button').getAttribute('aria-expanded') === 'false') await era2.locator('button').click();
      await expect(sheet.locator('#sl-detail-era-2')).toContainText('300 of 450 Gold');
      await expect(sheet.locator('#sl-detail-era-2 .vh-marker')).toHaveCount(1);
      await expect(sheet).not.toContainText(/fastest|recommend|suggest/i);
      const fit = await sheet.evaluate((el) => {
        const r = el.getBoundingClientRect(), body = el.querySelector('.sl-body')!;
        return { inside: r.left >= -1 && r.top >= -1 && r.right <= innerWidth + 1 && r.bottom <= innerHeight + 1, noHorizontal: body.scrollWidth - body.clientWidth <= 1 };
      });
      expect(fit).toEqual({ inside: true, noHorizontal: true });
      await shot(page, 'objectives-sheet', size);
      await page.keyboard.press('Escape');
      await stage(page, { era: 3, scored: [2] });
      await page.getByTestId('leader-ribbon-ledger').click();
      await expect(sheet.locator('.sl-row[data-row="era-2"] .sl-status')).toContainText('scored');
      await expect(sheet.locator('.sl-row[data-row="era-2"] td.mine .sl-token')).toHaveCount(1);
      await page.keyboard.press('Escape');
      await stage(page, { era: 7, scored: [2, 3, 4] });
      await page.getByTestId('leader-ribbon-ledger').click();
      // Six Ages have begun in the staged view.
      await expect(sheet.locator('.sl-row.k-era')).toHaveCount(6);
      const future = sheet.locator('.sl-row[data-row="era-7"]');
      await expect(future.locator('.sl-name')).toContainText('World War');
      const futureButton = future.locator('button');
      if (await futureButton.getAttribute('aria-expanded') === 'false') await futureButton.click();
      await expect(sheet.locator('#sl-detail-era-7 .vh-obj')).toHaveCount(3);
      const reach = await sheet.locator('.sl-body').evaluate((body) => {
        const lastRow = body.querySelector('.sl-row[data-row="era-7"]')!;
        lastRow.scrollIntoView({ block: 'end' });
        const r = body.getBoundingClientRect(), last = lastRow.getBoundingClientRect();
        return last.bottom <= r.bottom + 1 && last.top >= r.top - 1 && body.scrollWidth - body.clientWidth <= 1;
      });
      expect(reach).toBe(true);
      await shot(page, 'objectives-sheet-six-eras', size);
    });

    test('a held VP adds no Gold line', async ({ page }) => {
      await startEightEmpires(page);
      await stage(page, { era: 2, scored: [] });
      await expect(page.getByTestId('objective-progress')).toHaveCount(0);
      // Holding live VP does not add a Gold breakdown line.
      await page.locator('.gold-stat').click();
      await expect(page.locator('.tip-bubble .bd-row').filter({ hasText: /^Overreach:/ })).toHaveCount(0);
      await page.waitForTimeout(450);
      if (shots) await page.screenshot({ path: join(shots, `gold-breakdown-${size.width}.png`) });
    });

    test('a lead over the average empire shows as a lead chip and a decadence chip in the race, a note in the Gold breakdown and a list in the sheet', async ({ page }) => {
      await startEightEmpires(page);
      await stage(page, { era: 2, scored: [], lead: 60, rivalLead: 120 });
      // A new game has met nobody; a rival's chips show only in a met rival's row.
      await meetEveryone(page);
      const race = page.getByRole('region', { name: 'Victory race', exact: true });
      await openRivals(page);
      await expect(race.locator('.rv-row.mine').getByTestId('lead-chip')).toHaveText('+60%');
      await expect(race.getByTestId('lead-chip')).toHaveCount(2);
      // One rate on every yield: its own red chip with an arrow, in the same two rows.
      await expect(race.locator('.rv-row.mine').getByTestId('decadence-chip')).toHaveText(`${stagedDecadence}%`);
      await expect(race.getByTestId('decadence-chip')).toHaveCount(2);
      await expect(race.locator('.rv-row.mine').getByTestId('decadence-chip').locator('.icon')).toHaveCount(1);
      await expectRaceWhole(page);
      await race.locator('.rv-row.mine').getByTestId('lead-chip').hover();
      await shot(page, 'v3-race-panel-lead', size);
      await page.locator('.gold-stat').click();
      const tip = page.locator('.tip-bubble').filter({ hasText: 'Decadence:' }).first();
      await expect(tip.getByTestId('decadence-note')).toContainText(`your Power is 60% above the average empire’s, so your Production, Gold and Science are cut by ${stagedDecadence}% and your cities grow ${stagedDecadence}% slower`);
      await expect(tip.getByTestId('decadence-note')).toContainText('Food itself is never cut');
      await page.waitForTimeout(400);
      if (shots) await page.screenshot({ path: join(shots, `v3-gold-hover-decadence-${size.width}.png`) });
      await page.keyboard.press('Escape');
      await page.getByTestId('leader-ribbon-ledger').click();
      const sheet = page.getByTestId('objective-sheet');
      await expect(sheet.locator('.sl-col.mine .sl-decadence')).toContainText(`decadence −${stagedDecadence}%`);
      await expect(sheet.locator('.sl-col .sl-decadence')).toHaveCount(2);
      await expect(sheet.locator('.sl-col.mine .sl-decadence')).toHaveAttribute('title', /Power .*60% above the average empire/);
      await shot(page, 'v3-objectives-sheet-overreach', size);
    });

    test('a city’s breakdowns show each Decadence line with its reason, the growth bar carries the Food part, and one note explains the rate', async ({ page }) => {
      await startEightEmpires(page);
      await chooseCapitalProduction(page);
      await revealSidebar(page, 'turn-more');
      await expect(page.getByRole('button', { name: /^Pending orders/ })).toContainText('1');
      await endPlanning(page);
      await expect(page.getByTestId('turn-number')).toHaveText('2', { timeout: 30_000 });
      if (await page.locator('.moment-card, [data-celebrate-delta]').count()) await page.keyboard.press('Escape');
      await stage(page, { era: 2, lead: 60 });
      await stageCityDecadence(page, stagedDecadence);
      await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
        s.set({ techOpen: false });
        s.select({ kind: 'city', id: v.cities.find((c) => c.owner === v.me)!.id }, true);
      });
      const panel = page.locator('.city-panel');
      // The yields sit in the economy details, closed until you open them.
      if (!(await panel.locator('details.cp-economy').evaluate((d) => (d as HTMLDetailsElement).open))) await panel.locator('details.cp-economy > summary').click();
      await expect(panel.locator('.cp-yield').first()).toBeVisible();
      const reasons = { production: 'of Production: sloth', gold: 'of Gold: luxury', science: 'of Science: complacency' } as const;
      // Food has no line: its hover points to the growth bar, whose breakdown carries the Food part.
      await panel.locator('.cp-yield').nth(0).click();
      const food = page.locator('.tip-bubble:not([hidden])').filter({ hasText: 'Decadence also slows growth: see the city’s growth bar.' }).first();
      await expect(food).toBeVisible();
      await expect(food).not.toContainText('Decadence −');
      await page.keyboard.press('Escape');
      await panel.getByTestId('city-growth').click();
      const growth = page.locator('.tip-bubble:not([hidden])').filter({ hasText: 'Decadence: growth needs +' }).first();
      await expect(growth).toBeVisible();
      await expect(growth.getByTestId('decadence-note')).toContainText(`your cities grow ${stagedDecadence}% slower`);
      expect(await growth.evaluate((el) => { const r = el.getBoundingClientRect(); return r.top >= -1 && r.bottom <= innerHeight + 1 && r.right <= innerWidth + 1; })).toBe(true);
      // The pinned popover scrolls inside past its cap: the decadence note must not be cut off.
      expect(await growth.evaluate((el) => el.scrollHeight <= el.clientHeight + 1)).toBe(true);
      await shot(page, 'v3-city-growth-decadence', size);
      await page.keyboard.press('Escape');
      let n = 0;
      for (const [i, reason] of Object.values(reasons).entries()) {
        await panel.locator('.cp-yield').nth(i + 1).click();
        const tip = page.locator('.tip-bubble:not([hidden])').filter({ hasText: `Decadence −${stagedDecadence}% ${reason}` }).first();
        await expect(tip).toBeVisible();
        await expect(tip.getByTestId('decadence-note')).toContainText(`are cut by ${stagedDecadence}%`);
        await expect(tip.getByTestId('decadence-note')).toContainText('no city starves');
        // The note sits inside the viewport under the table.
        const inside = await tip.evaluate((el) => { const r = el.getBoundingClientRect(); return r.top >= -1 && r.bottom <= innerHeight + 1 && r.left >= -1 && r.right <= innerWidth + 1; });
        expect(inside).toBe(true);
        if (i === 0 || i === 2) await shot(page, `v3-city-breakdown-${['production', 'gold', 'science'][i]}`, size);
        await page.keyboard.press('Escape');
        n++;
      }
      expect(n).toBe(3);
    });
  });
}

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
    for (const scenario of [{ name: '2 empires', start: twoEmpires, rows: 2, oneStepGoal: true }, { name: '8 empires', start: (p: Page) => startEightEmpires(p, 2), rows: 8, oneStepGoal: false }]) {
      test.describe(`ledger holdings, ${scenario.name} at ${size.width}x${size.height}`, () => {
        test.use({ viewport: size });

        test('each way to score shows its holder, empty socket and your goal progress', async ({ page }) => {
          await scenario.start(page);
          await stageHoldings(page);
          const sheet = await openLedgerFromRace(page);
          await expect(sheet.locator('.sl-col')).toHaveCount(scenario.rows);
          await expect(sheet.locator('.sl-col.mine')).toHaveCount(1);
          const work = sheet.locator('.sl-row[data-row="GreatWork"]');
          await expect(work.locator('td.mine .sl-token')).toHaveCount(1);
          await expect(work.locator('td:not(.mine) .sl-socket')).toHaveCount(scenario.rows - 1);
          // One-step goals (Athens's Share the Learning in progressFixture) show plain words, never a 0/1 bar (#2428 / #3158).
          const myGoalCell = sheet.locator('.sl-row[data-row="goal"] td.mine, .sl-row[data-row="held-goal"] td.mine');
          if (scenario.oneStepGoal) {
            await expect(myGoalCell.locator('.sl-public')).toBeVisible();
            await expect(myGoalCell.locator('.sl-public')).toHaveText('The Learning is not shared yet');
            await expect(myGoalCell.locator('[role="progressbar"]')).toHaveCount(0);
          } else {
            await expect(myGoalCell.locator('[role="progressbar"]')).toBeVisible();
          }
          await expect(sheet.locator('.sl-row.k-era .sl-token').first()).toBeVisible();
          await expect(sheet.locator('.sl-row.k-era .sl-socket').first()).toBeVisible();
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
      await expect(sheet.locator('.sl-row.k-goal')).toHaveCount(1);
      await expect(sheet.locator('.sl-row.k-heldGoal')).toHaveCount(1);
      await expect(sheet.locator('.sl-row.k-capital')).toHaveCount(1);
      await expect(sheet.locator('.sl-row.k-work')).toHaveCount(1);
      await expect(sheet.locator('.sl-row.k-era')).toHaveCount(2);
      await expect(sheet.locator('.sl-row.k-work .sl-socket').first()).toBeVisible();
      await expect(sheet.locator('.sl-row.k-era .sl-socket').first()).toBeVisible();
      const last = sheet.locator('.sl-row.k-era').last();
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

test.describe('desktop score check', () => {
  test.use({ viewport: { width: 1000, height: 600 }, reducedMotion: 'reduce' });

  for (const advisor of [true, false]) test(`six tied empires leave the score sheet clear with the advisor ${advisor ? 'on' : 'off'}`, async ({ page }) => {
    const setup = makeStandardSetup('1801', 'Sparta', 'India', 'Ada', 'Rival');
    setup.players = setup.players.slice(0, 6).map((p, team) => ({ ...p, team, is_human: team === 0 }));
    const client = new FixtureClient();
    await client.newGame(setup);
    const view = client.view(0);
    await loadFixture(page, client.save(), view.turn, advisor);
    const ages = withWorldAges(view);
    view.eras = ages.eras.map((era) => ({ ...era, scored_by: [] }));
    view.objective_progress = ages.objective_progress;
    await page.evaluate((v) => (window as unknown as GameWindow).legatum.getState().set({ views: [v], techOpen: false }), view);
    await stageHallReport(page, [{ type: 'AgeBegan', era: 3, first: view.me }]);

    const check = page.getByTestId('score-check');
    const go = check.getByRole('button', { name: /Continue/ });
    await expect(check.locator('[data-vp="0"] .sc-piece')).toHaveCount(6);
    await expect(check.getByTestId('score-coach')).toHaveCount(advisor ? 1 : 0);
    await page.evaluate(() => document.fonts.ready);
    await expect(go).toBeInViewport({ ratio: 1 });
    const sheet = check.getByTestId('score-sheet');
    const footer = (await check.locator('.sc-foot').boundingBox())!;
    const box = (await sheet.boundingBox())!;
    expect(box.y + box.height).toBeLessThanOrEqual(footer.y);
    const rows = sheet.locator('[data-line]');
    await expect(rows).toHaveCount(3);
    for (const row of await rows.all()) {
      await expect(row).toBeInViewport({ ratio: 1 });
      await expect(row.locator('.sc-open')).toBeInViewport({ ratio: 1 });
      const bounds = (await row.boundingBox())!;
      expect(bounds.y + bounds.height).toBeLessThanOrEqual(footer.y);
    }
    await go.click();
    await expect(check).toHaveCount(0);
  });

  for (const size of SIZES) for (const stage of ['early', 'race'] as const) test(`a pair against six solo rivals, ${stage}: its own target on the check, and the whole sheet in view (${size.width}x${size.height})`, async ({ page }, testInfo) => {
    await page.setViewportSize(size);
    const setup = makeStandardSetup('1801', 'Sparta', 'India', 'Ada', 'Rival');
    setup.players = Array.from({ length: 8 }, (_, i) => ({ ...setup.players[i % setup.players.length]!, team: Math.max(0, i - 1), is_human: i === 0 }));
    const client = new FixtureClient();
    await client.newGame(setup);
    const view = client.view(0);
    const advisor = stage === 'early';
    await loadFixture(page, client.save(), view.turn, advisor);
    const ages = withWorldAges(view);
    view.eras = ages.eras.map((era) => ({ ...era, scored_by: [] }));
    view.objective_progress = ages.objective_progress;
    view.standings = view.standings.map((s, i) => ({ ...s, target: 10 * s.members.length, vp: stage === 'early' ? 0 : s.members.length > 1 ? 11 : i < 5 ? 6 : 3 }));
    await page.evaluate((v) => (window as unknown as GameWindow).legatum.getState().set({ views: [v], techOpen: false }), view);
    await stageHallReport(page, [{ type: 'AgeBegan', era: 3, first: view.me }]);

    const check = page.getByTestId('score-check');
    if (!advisor) await expect(check.locator('.sc-rule')).toContainText('Hold 20 VP for 10 turns to win.');
    if (stage === 'early') await expect(check.locator('[data-vp="0"] .sc-piece')).toHaveCount(8);
    else {
      await expect(check.locator('li[data-vp="11"] .sc-piece')).toHaveCount(2);
      await expect(check.locator('li[data-vp="12"] .sc-piece')).toHaveCount(4);
      await expect(check.locator('li[data-vp="12"] .track-tag')).toHaveText('6/10');
      await expect(check.locator('li[data-vp="6"] .track-tag')).toHaveText('3/10');
      await expect(check.locator('.sc-standing')).toContainText('Your team: 11 VP, 5th of 7.');
    }
    await page.evaluate(() => document.fonts.ready);
    await page.screenshot({ path: testInfo.outputPath('pair-score-check.png') });
    expect(await check.getByTestId('score-sheet').evaluate((el) => el.scrollHeight - el.clientHeight)).toBeLessThanOrEqual(0);
    const footer = (await check.locator('.sc-foot').boundingBox())!;
    for (const row of await check.getByTestId('score-sheet').locator('[data-line]').all()) {
      await expect(row).toBeInViewport({ ratio: 1 });
      const bounds = (await row.boundingBox())!;
      expect(bounds.y + bounds.height).toBeLessThanOrEqual(footer.y);
    }
  });

  for (const size of SIZES) for (const scene of ['three scores', 'a pair tied with six', 'a pair tied with one'] as const) test(`${scene} on one space keep their own tags and the sheet in view (${size.width}x${size.height})`, async ({ page }, testInfo) => {
    await page.setViewportSize(size);
    const pairView = scene !== 'three scores', six = scene === 'a pair tied with six';
    const setup = makeStandardSetup('1801', 'Sparta', 'India', 'Ada', 'Rival');
    const teams = pairView ? [0, 0, 1, 2, 3, 4, 5, 6] : [0, 1, 2, 3, 4, 4, 5, 5];
    setup.players = teams.map((team, i) => ({ ...setup.players[i % setup.players.length]!, team, is_human: i === 0 }));
    const client = new FixtureClient();
    await client.newGame(setup);
    const view = client.view(0);
    await loadFixture(page, client.save(), view.turn, false);
    const ages = withWorldAges(view);
    view.eras = ages.eras.map((era) => ({ ...era, scored_by: [] }));
    view.objective_progress = ages.objective_progress;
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
    await stageHallReport(page, [{ type: 'AgeBegan', era: 3, first: view.me }]);
    const check = page.getByTestId('score-check');
    await expect(check).toBeVisible();
    await page.evaluate(() => document.fonts.ready);
    await page.screenshot({ path: testInfo.outputPath('check.png') });
    await whole(check.getByTestId('score-track'), check);
    const sheet = check.getByTestId('score-sheet');
    expect(await sheet.evaluate((el) => el.scrollHeight - el.clientHeight)).toBeLessThanOrEqual(0);
    await check.getByRole('button', { name: /Continue/ }).click();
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
