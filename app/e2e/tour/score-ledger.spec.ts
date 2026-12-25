// Release tour of the score ledger at the two supported review sizes.
import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { progressFixture } from '../../src/test/progressFixture';
import { withV2 } from '../../src/test/vpV2Fixture';
import { openLateRace } from '../lateRaceSave';
import { stageHoldings } from '../vpStage';
import { SIZES, loadFixture, meetEveryone, shot, type GameWindow } from './helpers';

test.describe.configure({ mode: 'parallel' });

async function openLedger(page: Page) {
  await page.getByTestId('leader-ribbon-ledger').click();
  const sheet = page.getByTestId('objective-sheet');
  await expect(sheet.locator('.sl-table')).toBeVisible();
  await expect(sheet.locator('.vh-card')).toHaveCount(0);
  return sheet;
}

async function fitLedger(page: Page, height: number) {
  const metrics = await page.locator('.sl-body').evaluate((el) => {
    const last = el.querySelector('.sl-row.k-era:last-of-type') ?? [...el.querySelectorAll('.sl-row.k-era')].at(-1)!;
    const body = el.getBoundingClientRect(), row = last.getBoundingClientRect();
    return { lastBottom: row.bottom, bodyBottom: body.bottom, sideways: el.scrollWidth - el.clientWidth, scroll: el.scrollHeight - el.clientHeight,
      bodyHeight: el.clientHeight, tableHeight: el.querySelector('table')!.getBoundingClientRect().height,
      dialogHeight: el.closest('dialog')!.getBoundingClientRect().height, headHeight: el.previousElementSibling!.getBoundingClientRect().height };
  });
  expect(metrics.sideways, 'no horizontal scroll').toBeLessThanOrEqual(1);
  if (height === 600) {
    expect(metrics.scroll, `closed ledger fits vertically: ${JSON.stringify(metrics)}`).toBeLessThanOrEqual(1);
    expect(metrics.lastBottom, 'last era row above fold').toBeLessThanOrEqual(metrics.bodyBottom + 1);
  }
}

for (const size of SIZES) test.describe(`score ledger ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  // A card's count in the ledger: Gold short of a Tribute's price, and a capture card met, which scores by itself at turn end.
  for (const aboutToScore of [false, true]) test(`card count ${aboutToScore ? 'about to score' : 'midway'}`, async ({ page }) => {
    await loadFixture(page, coreFixture(progressFixture().fixture), 2);
    const base = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return structuredClone(s.views![s.seat]); });
    const era = aboutToScore ? 3 : 2;
    const view = withV2(base, { era, scored: [], progress: aboutToScore ? { '3:2': [1, 1] } : { '2:0': [300, 450] } });
    if (aboutToScore) {
      // The seat's own card is the Age's first one (a real game draws one card per Age): make it the capture card, met.
      view.eras = view.eras.map((e) => e.era === 3 ? { ...e, objectives: [{ ...e.objectives[2], slot: 0 }] } : e);
      view.objective_progress = [...view.objective_progress.filter((p) => p.era !== 3), { era: 3, slot: 0, current: 1, target: 1, entered: true, era_scored: false, ready: true }];
    }
    await page.evaluate((v) => { const store = (window as unknown as GameWindow).legatum, s = store.getState(); store.setState({ views: s.views!.map((x, i) => i === s.seat ? v : x) }); }, view);
    const sheet = await openLedger(page);
    const detail = sheet.locator(`#sl-detail-era-${era}`);
    const row = sheet.locator(`.sl-row[data-row="era-${era}"] button`);
    if (await row.getAttribute('aria-expanded') === 'false') await row.click();
    const meter = detail.getByText(aboutToScore ? '1 of 1 capture' : '300 of 450 Gold', { exact: true });
    if (aboutToScore) await expect(detail.locator('.vh-obj[data-status="met"]')).toContainText('Met: scores when the turn ends');
    if (aboutToScore) await expect(detail.locator('.vh-obj-text')).toContainText('Capture a city from a rival ahead of you on VP. If first or tied for first, target your top rival.');
    await meter.scrollIntoViewIfNeeded();
    await expect(meter).toBeInViewport();
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, aboutToScore ? '80j-objectives-count-about-to-score' : '80i-objectives-count-midway');
  });

  test('2 empires: all sources, rank order and default expansion', async ({ page }) => {
    await loadFixture(page, coreFixture(progressFixture().fixture), 2);
    await stageHoldings(page, { oneCardPerAge: true });
    const sheet = await openLedger(page);
    await expect(sheet.getByRole('button', { name: 'Close score ledger' })).toHaveClass(/\bbtn\b/);
    await expect(sheet.locator('.sl-col')).toHaveCount(2);
    // The two Ages that have begun in the staged view.
    await expect(sheet.locator('.sl-row.k-era')).toHaveCount(2);
    await expect(sheet.locator('.sl-section')).toContainText(['Kept for good', 'Held', 'Ages']);
    await expect(sheet.locator('.sl-row.k-heldGoal')).toHaveCount(1);
    for (const seal of await sheet.locator('.sl-row .sl-seal').all()) {
      const box = (await seal.boundingBox())!, dialog = (await sheet.boundingBox())!;
      expect(box.x, 'VP seal stays inside the ledger').toBeGreaterThanOrEqual(dialog.x);
      expect(box.x + box.width, 'VP seal stays inside the ledger').toBeLessThanOrEqual(dialog.x + dialog.width);
    }
    // The newest Age you have not scored opens with the ledger, at every window size.
    await expect(sheet.locator('.sl-row-detail')).toHaveCount(1);
    await fitLedger(page, size.height);
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, '80a-score-ledger-2-empires');
  });

  test('8 empires: compact head and a whole final era row', async ({ page }) => {
    await openLateRace(page);
    const sheet = await openLedger(page);
    await expect(sheet.locator('.sl-col')).toHaveCount(8);
    // At most the newest Age you have not scored is open.
    expect(await sheet.locator('.sl-row-detail').count()).toBeLessThanOrEqual(1);
    await fitLedger(page, size.height);
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, '80b-score-ledger-8-empires');
  });

  test('team: 20 VP shown for both partners, and a hold whose turns are not cut off', async ({ page }) => {
    await openLateRace(page);
    await page.evaluate(() => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = structuredClone(s.views![s.seat]);
      const me = v.players.find((p) => p.id === v.me)!, mate = v.players.find((p) => p.id !== v.me && p.alive)!;
      const former = v.standings.find((r) => r.members.includes(mate.id))!;
      mate.team = me.team;
      const own = v.standings.find((r) => r.team === me.team)!;
      own.members.push(mate.id); own.vp += former.vp; own.target = 20;
      v.standings = v.standings.filter((r) => r !== former);
      store.setState({ views: s.views!.map((x, i) => i === s.seat ? v : x) });
    });
    const sheet = await openLedger(page);
    const mine = sheet.locator('.sl-col.own-team');
    await expect(mine).toHaveCount(2);
    await expect(sheet.locator('.sl-col.mine')).toHaveCount(1);
    await expect(mine.first().locator('.sl-col-vp')).toContainText('/20');
    await expect(mine.nth(1).locator('.sl-col-vp')).toContainText('/20 VP');
    await fitLedger(page, size.height);
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, '80c-score-ledger-team');
    await page.evaluate(() => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = structuredClone(s.views![s.seat]);
      const own = v.standings.find((r) => r.team === v.team)!;
      own.vp = own.target; own.victory_hold = { turns_held: 3, turns_needed: 10 };
      store.setState({ views: s.views!.map((x, i) => i === s.seat ? v : x) });
    });
    const tag = mine.first().locator('.sl-hold');
    await expect(tag).toHaveText('Wins in 7');
    const [tagBox, column] = [(await tag.boundingBox())!, (await mine.first().boundingBox())!];
    expect(tagBox.x, 'hold tag stays in its column').toBeGreaterThanOrEqual(column.x);
    expect(tagBox.x + tagBox.width, 'hold tag stays in its column').toBeLessThanOrEqual(column.x + column.width);
    await shot(page, size, '80e-score-ledger-team-hold');
  });

  test('two teams holding: both countdowns whole in the race panel, and the Ages in view in the ledger', async ({ page }) => {
    await openLateRace(page);
    await meetEveryone(page);
    await page.evaluate(() => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = structuredClone(s.views![s.seat]);
      const rivals = v.standings.filter((r) => r.team !== v.team).slice(0, 2);
      rivals.forEach((r, i) => {
        r.vp = r.target; r.victory_hold = { turns_held: i ? 8 : 3, turns_needed: 10 };
        const holder = v.players.find((p) => p.id === r.members[0])!;
        holder.faction = i ? 'Byzantium' : 'Mongols';
        const taken = v.cities.filter((c) => c.owner !== v.me)[i]!;
        taken.owner = holder.id;
        holder.vp_sources = [[{ kind: 'CapitalTaken', capital: taken.id }, 1], [{ kind: 'EraObjective', era: 2 }, r.target - 1]];
        holder.capitals_taken = [[taken.id, taken.name]];
      });
      store.setState({ views: s.views!.map((x, i) => i === s.seat ? v : x) });
    });
    const strips = page.locator('.race-headline .vhc-hold');
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    await expect(strips).toHaveCount(2);
    const panel = (await page.locator('.right-sidebar .sidebar-scroll').boundingBox())!;
    for (const strip of await strips.all()) {
      const words = (await strip.locator('.vhc-hold-text b').boundingBox())!, link = (await strip.getByRole('button', { name: /See points/ }).boundingBox())!;
      expect(words.y + words.height, 'the countdown shows without a scroll').toBeLessThanOrEqual(panel.y + panel.height);
      expect(link.y + link.height, 'its link shows without a scroll').toBeLessThanOrEqual(panel.y + panel.height);
    }
    if (size.height === 600) for (const strip of await strips.all()) expect((await strip.boundingBox())!.height, 'one line').toBeLessThan(36);
    await shot(page, size, '80f-race-two-holds');
    // A long one-empire line, "An unknown empire wins in 7 turns", keeps to one line too.
    const setUnmet = (unmet: boolean) => page.evaluate((unmet) => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = structuredClone(s.views![s.seat]);
      const rivals = v.standings.filter((r) => r.team !== v.team).map((r) => r.team);
      v.diplomacy!.met = unmet ? [] : rivals;
      v.diplomacy!.strangers = unmet ? rivals : [];
      store.setState({ views: s.views!.map((x, i) => i === s.seat ? v : x) });
    }, unmet);
    if (size.height === 600) {
      await setUnmet(true);
      await expect(strips.locator('.vhc-hold-text b')).toHaveText([/^An unknown empire wins in/, /^An unknown empire wins in/]);
      for (const strip of await strips.all()) expect((await strip.boundingBox())!.height, 'one line for an unmet empire').toBeLessThan(36);
      // Lucerne is under attack in this save, and the Age cards below the countdowns still show their last line whole.
      await expect(page.getByTestId('siege-alerts')).toBeVisible();
      expect(await page.locator('.right-sidebar .sidebar-scroll').evaluate((el) => el.scrollHeight - el.clientHeight), 'the race panel is not cut').toBeLessThanOrEqual(1);
      await setUnmet(false);
    } else {
      // The heights either side of the one-line layout: the second countdown, two lines long for an unmet empire, is never cut.
      await setUnmet(true);
      for (const height of [701, 781, 899, 900]) {
        await page.setViewportSize({ width: size.width, height });
        await expect.poll(async () => {
          const box = (await page.locator('.right-sidebar .sidebar-scroll').boundingBox())!, last = (await strips.last().boundingBox())!;
          return last.y + last.height - (box.y + box.height);
        }, { message: `the second countdown is whole at ${height}px` }).toBeLessThanOrEqual(0);
      }
      await page.setViewportSize({ width: size.width, height: size.height });
      await setUnmet(false);
    }
    const sheet = await openLedger(page);
    await expect(sheet.locator('.sl-countdown')).toHaveCount(2);
    await expect(sheet.locator('.sl-countdown').first().getByRole('button', { name: /Show on map/ })).toBeInViewport();
    if (size.height === 600) for (const banner of await sheet.locator('.sl-countdown').all()) expect((await banner.boundingBox())!.height, 'one line').toBeLessThan(40);
    await shot(page, size, '80g-score-ledger-two-holds');
  });

  // Lucerne is under attack in this save. Whoever holds the VP target, the race panel and This Turn show whole without a scroll (#2462).
  test('a city under attack: the Scored line, the city alert and Turn details are whole beside the countdowns', async ({ page }) => {
    await openLateRace(page);
    await meetEveryone(page);
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    const base = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return structuredClone(s.views![s.seat]); });
    for (const holders of [0, 1, 2]) {
      const view = structuredClone(base);
      view.standings.filter((r) => r.team !== view.team).slice(0, holders).forEach((r, i) => { r.vp = r.target; r.victory_hold = { turns_held: i ? 8 : 3, turns_needed: 10 }; });
      await page.evaluate((v) => { const store = (window as unknown as GameWindow).legatum, s = store.getState(); store.setState({ views: s.views!.map((x, i) => i === s.seat ? v : x) }); }, view);
      await expect(page.locator('.race-headline .vhc-hold')).toHaveCount(holders);
      for (const height of size.height === 600 ? [600] : [701, 720, 780, 781, 900]) {
        await page.setViewportSize({ width: size.width, height });
        await expect.poll(() => page.locator('.right-sidebar').evaluate((bar) => {
          const box = (sel: string) => bar.querySelector(sel)!.getBoundingClientRect();
          const race = bar.querySelector('.sidebar-scroll')!, turn = bar.querySelector('.turn-details')!;
          return {
            raceScroll: Math.max(0, race.scrollHeight - race.clientHeight - 1),
            scoredCut: Math.max(0, Math.ceil(box('.agc-scored').bottom - box('.sidebar-scroll').bottom)),
            turnScroll: Math.max(0, turn.scrollHeight - turn.clientHeight - 1),
            goCut: Math.max(0, Math.ceil(box('.siege-go').bottom - box('.turn-details').bottom)),
            detailsCut: Math.max(0, Math.ceil(box('.sidebar-turn-more > summary').bottom - box('.turn-details').bottom)),
            endTurnCut: Math.max(0, Math.ceil(box('.turn-action-dock .cta').bottom - innerHeight)),
          };
        }), { message: `${holders} holding at ${size.width}x${height}` }).toEqual({ raceScroll: 0, scoredCut: 0, turnScroll: 0, goCut: 0, detailsCut: 0, endTurnCut: 0 });
      }
      await page.setViewportSize({ width: size.width, height: size.height });
    }
  });

  // The same with one or two Age cards still open, and with three cities under attack: the cards, "Scored: ..." and "Turn details" stay whole (#2462).
  if (size.height > 600) test('a city under attack: an open Age card is whole beside the countdowns, and three alerts keep Turn details', async ({ page }) => {
    await openLateRace(page);
    await meetEveryone(page);
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    const base = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return structuredClone(s.views![s.seat]); });
    const eras = base.eras.filter((e) => e.scored_by.some((x) => x.player === base.me)).map((e) => e.era).sort((a, b) => b - a);
    const show = (v: typeof base) => page.evaluate((v) => { const store = (window as unknown as GameWindow).legatum, s = store.getState(); store.setState({ views: s.views!.map((x, i) => i === s.seat ? v : x) }); }, v);
    // With no city under attack there is room: two countdowns keep their meters at 899 px.
    const calm = structuredClone(base);
    calm.standings.filter((r) => r.team !== calm.team).slice(0, 2).forEach((r) => { r.vp = r.target; r.victory_hold = { turns_held: 3, turns_needed: 10 }; });
    calm.units = calm.units.filter((u) => u.owner === calm.me);
    for (const c of calm.cities) if (c.detail) c.detail.attacked_last_turn = false;
    await show(calm);
    await page.setViewportSize({ width: size.width, height: 899 });
    await expect(page.getByTestId('siege-alerts')).toHaveCount(0);
    await expect(page.locator('.race-headline .vhc-hold-meter').filter({ visible: true })).toHaveCount(2);
    for (const [cities, open] of [[1, 1], [1, 2], [3, 0], [3, 1]]) for (const holders of [0, 1, 2]) {
      const view = structuredClone(base);
      view.standings.filter((r) => r.team !== view.team).slice(0, holders).forEach((r, i) => { r.vp = r.target; r.victory_hold = { turns_held: i ? 8 : 3, turns_needed: 10 }; });
      for (const e of view.eras) if (eras.slice(0, open).includes(e.era)) e.scored_by = e.scored_by.filter((x) => x.player !== view.me);
      view.cities.filter((c) => c.owner === view.me && c.detail && !c.detail.attacked_last_turn).slice(0, cities - 1).forEach((c) => { c.detail!.attacked_last_turn = true; });
      await show(view);
      await expect(page.locator('.right-sidebar :is(.agc, .agc-tab)')).toHaveCount(open);
      await expect(page.locator('.siege-row')).toHaveCount(cities - 1);
      // Two open cards, or one with three alerts, don't fit under a countdown much below 899 px: the column scrolls.
      for (const height of open === 2 || (open && cities > 1) ? [899, 900, 960, 961, 1000, 1080] : [781, 821, 899, 900, 961, 1199, 1200]) {
        await page.setViewportSize({ width: size.width, height });
        await expect.poll(() => page.locator('.right-sidebar').evaluate((bar) => {
          const cut = (sel: string) => { const el = bar.querySelector(sel)!; return Math.max(0, el.scrollHeight - el.clientHeight - 1); };
          return { race: cut('.sidebar-scroll'), turn: cut('.turn-details') };
        }), { message: `${cities} attacked, ${open} open, ${holders} holding at ${size.width}x${height}` }).toEqual({ race: 0, turn: 0 });
      }
      await page.setViewportSize({ width: size.width, height: size.height });
      if (open === 1 && holders === 1) await shot(page, size, '80h-open-age-card-under-attack');
      if (open === 2 && holders === 2) await shot(page, size, '80n-two-open-age-cards-under-attack');
    }
  });

  // On a short window no face-up Age card fits beside the city alert: open cards are tabs, and one you can pay keeps its Pay button in view (#2462).
  if (size.height === 600) test('a city under attack at 1000x600: open Age cards fold to tabs, and Pay stays in view', async ({ page }) => {
    await openLateRace(page);
    await meetEveryone(page);
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    const base = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return structuredClone(s.views![s.seat]); });
    const show = (v: typeof base) => page.evaluate((v) => { const store = (window as unknown as GameWindow).legatum, s = store.getState(); store.setState({ views: s.views!.map((x, i) => i === s.seat ? v : x) }); }, v);
    // The save's newest Age drew a capture card; the one before it a card that is paid.
    const [capture, paid] = base.eras.filter((e) => e.scored_by.some((x) => x.player === base.me)).map((e) => e.era).sort((a, b) => b - a);
    const race = page.locator('.right-sidebar .sidebar-scroll');
    for (const kind of ['ready', 'open'] as const) for (const holders of [0, 2, 1]) {
      const view = structuredClone(base);
      view.standings.filter((r) => r.team !== view.team).slice(0, holders).forEach((r, i) => { r.vp = r.target; r.victory_hold = { turns_held: i ? 8 : 3, turns_needed: 10 }; });
      const era = kind === 'ready' ? paid : capture;
      for (const e of view.eras) if (e.era === era) e.scored_by = e.scored_by.filter((x) => x.player !== view.me);
      view.objective_progress = [...view.objective_progress.filter((x) => x.era !== era), { era, slot: 0, current: Number(kind === 'ready'), target: 1, entered: true, era_scored: false, ready: kind === 'ready' }];
      await show(view);
      await expect(page.getByTestId('siege-alerts')).toBeVisible();
      await expect(page.locator('.race-headline .vhc-hold')).toHaveCount(holders);
      await page.mouse.move(4, 300);
      if (holders === 1) await shot(page, size, `80k-age-card-${kind}-folded`);
      await expect.poll(() => race.evaluate((el) => el.scrollHeight - el.clientHeight), { message: `${kind}, ${holders} holding` }).toBeLessThanOrEqual(1);
      if (kind === 'ready') await expect(page.getByTestId('age-card-pay')).toBeInViewport({ ratio: 1 });
      else {
        await expect(page.locator('.right-sidebar .agc')).toHaveCount(0);
        await expect(page.getByTestId('age-card-tab')).toContainText('0 of 1 capture');
        if (holders !== 1) continue;
        await page.getByTestId('age-card-tab').click();
        await expect(page.locator('.right-sidebar .agc-rule')).toBeVisible();
        // The column scrolls to the card, and the countdown stays pinned above it.
        await expect(page.locator('.right-sidebar .agc')).toBeInViewport({ ratio: 1 });
        expect(await page.locator('.right-sidebar').evaluate((bar) => {
          const box = (sel: string) => bar.querySelector(sel)!.getBoundingClientRect();
          return { above: box('.race-headline').top >= box('.sidebar-scroll').top, clear: box('.race-headline').bottom <= box('.agc').top };
        }), 'the countdown is whole above the card').toEqual({ above: true, clear: true });
        await shot(page, size, '80l-age-card-opened');
        // By keyboard: its top line folds it, and the focus stays with the card both ways.
        await page.getByTestId('age-card-fold').press('Enter');
        await expect(page.locator('.right-sidebar .agc')).toHaveCount(0);
        await expect(page.getByTestId('age-card-tab')).toBeFocused();
        await page.keyboard.press('Enter');
        await expect(page.locator('.right-sidebar .agc')).toBeFocused();
        await shot(page, size, '80m-age-card-opened-by-keyboard');
        // The pinned countdown never covers the focused control, or, with more cities under attack and less room, the opened card's top.
        const uncovered = (sel: string) => page.locator(sel).evaluate((el) => { const b = el.getBoundingClientRect(); return [3, b.height / 2].every((y) => el.contains(document.elementFromPoint(b.x + b.width / 2, b.y + y))); });
        for (const cities of [1, 2, 3]) for (const strips of [1, 2]) for (const cards of [1, 2]) {
          const crowded = structuredClone(view);
          crowded.standings.filter((r) => r.team !== crowded.team).slice(0, strips).forEach((r) => { r.vp = r.target; r.victory_hold = { turns_held: 3, turns_needed: 10 }; });
          crowded.cities.filter((c) => c.owner === crowded.me && c.detail && !c.detail.attacked_last_turn).slice(0, cities - 1).forEach((c) => { c.detail!.attacked_last_turn = true; });
          if (cards === 2) {
            for (const e of crowded.eras) if (e.era === paid) e.scored_by = e.scored_by.filter((x) => x.player !== crowded.me);
            crowded.objective_progress = [...crowded.objective_progress.filter((x) => x.era !== paid), { era: paid, slot: 0, current: 0, target: 1, entered: true, era_scored: false, ready: false }];
          }
          await show(crowded);
          await expect(page.locator('.siege-row')).toHaveCount(cities - 1);
          await expect(page.locator('.race-headline .vhc-hold')).toHaveCount(strips);
          if (await page.getByTestId('age-card-fold').count()) await page.getByTestId('age-card-fold').click();
          await expect(page.getByTestId('age-card-tab')).toHaveCount(cards);
          await page.getByTestId('age-card-tab').first().click();
          const at = `${cities} attacked, ${strips} holding, ${cards} open`;
          for (const part of ['.agc-fold', '.agc-name']) expect(await uncovered(`.right-sidebar ${part}`), `${part}: ${at}`).toBe(true);
          if (cards === 2) {
            await page.getByTestId('age-card-tab').focus();
            await page.keyboard.press('Shift+Tab');
            await expect(page.getByTestId('age-card-fold')).toBeFocused();
            expect(await uncovered(':focus'), `the focused fold line: ${at}`).toBe(true);
          }
          await page.getByTestId('age-card-fold').focus();
          await page.keyboard.press('Shift+Tab');
          await expect(page.locator('.sidebar-goal:focus, .sidebar-goal :focus')).toHaveCount(1);
          expect(await uncovered(':focus'), `the focused goal chip: ${at}`).toBe(true);
        }
        // With the attack over there is room again, and the card is up without a click.
        const calm = structuredClone(view);
        calm.units = calm.units.filter((u) => u.owner === calm.me);
        for (const c of calm.cities) if (c.detail) c.detail.attacked_last_turn = false;
        await show(calm);
        await expect(page.getByTestId('siege-alerts')).toHaveCount(0);
        await expect(page.locator('.right-sidebar .agc')).toHaveCount(1);
      }
    }
  });

  test('a hold in progress: turns left under the holder VP', async ({ page }) => {
    await loadFixture(page, coreFixture(progressFixture().fixture), 2);
    const base = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return structuredClone(s.views![s.seat]); });
    const v = withV2(base, { era: 4, scored: [2, 3, 4] });
    v.great_works = (v.great_works ?? []).map((work) => work.player === v.me ? { ...work, completed: 'GreatLibrary' } : work);
    v.players = v.players.map((p) => {
      if (p.id !== v.me) return p;
      const vp_sources: typeof p.vp_sources = [
        [{ kind: 'GreatWork', of: v.me }, 2], [{ kind: 'FactionGoal', of: v.me }, 2],
        ...([2, 3, 4] as const).map((era): typeof p.vp_sources[number] => [{ kind: 'EraObjective', era }, 1]),
      ];
      return { ...p, vp: 10, faction_goal_done: true, vp_sources };
    });
    const own = v.standings.find((r) => r.team === v.team)!;
    own.vp = 10; own.victory_hold = { turns_held: 7, turns_needed: 10 };
    await page.evaluate((view) => { const store = (window as unknown as GameWindow).legatum, s = store.getState(); store.setState({ views: s.views!.map((x, i) => i === s.seat ? view : x) }); }, v);
    const sheet = await openLedger(page);
    await expect(sheet.locator('.sl-col.mine .sl-hold')).toContainText('win in 3');
    await expect(sheet.locator('.sl-col:not(.mine) .sl-hold')).toHaveCount(0);
    await fitLedger(page, size.height);
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, '80d-score-ledger-hold');
  });
});
