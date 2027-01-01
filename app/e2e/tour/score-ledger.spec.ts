// Release tour of the score ledger at the two supported review sizes.
import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { progressFixture } from '../../src/test/progressFixture';
import { withRace } from '../../src/test/raceFixture';
import { openLateRace } from '../lateRaceSave';
import { active, key } from '../missionSave';
import { openRace, SEAT, type RaceTurn } from '../raceHolds';
import { stageHoldings } from '../vpStage';
import type { Order } from '../../src/types';
import { SIZES, loadFixture, meetEveryone, shot, type GameWindow } from './helpers';

test.describe.configure({ mode: 'parallel' });

/** Whether this seat has met the empires holding their VP target. */
const setUnmet = (page: Page, unmet: boolean) => page.evaluate((unmet) => {
  const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = structuredClone(s.views![s.seat]);
  const rivals = v.standings.filter((r) => r.team !== v.team);
  const holders = unmet ? rivals.filter((r) => r.victory_hold).map((r) => r.team) : [];
  v.diplomacy!.met = rivals.map((r) => r.team).filter((t) => !holders.includes(t));
  // A War names an empire too, so nobody is at War with a holder this seat has not met.
  v.diplomacy!.relations = v.diplomacy!.relations.map((r) => holders.includes(r.a) || holders.includes(r.b) ? { ...r, state: 'Peace' as const, guarantee_until: 0 } : r);
  store.setState({ views: s.views!.map((x, i) => i === s.seat ? v : x) });
}, unmet);

/** The player's own two warnings: close to winning, it has not fought yet, and the coalition's War would betray a recent ally (never one it is already at War with). */
const setWarnings = (page: Page, on: boolean) => page.evaluate((on) => {
  const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = structuredClone(s.views![s.seat]);
  const own = v.standings.find((r) => r.team === v.team)!, pact = v.diplomacy!.pact;
  own.fought = !on;
  if (on) own.vp = own.target - 2;
  // An empire you were allied with is one you have met.
  if (pact) { if (on && v.diplomacy!.met?.includes(pact.target) && !v.diplomacy!.relations.some((r) => r.state === 'War' && [r.a, r.b].includes(v.team) && [r.a, r.b].includes(pact.target))) pact.betrayal_through = v.turn + 9; else delete pact.betrayal_through; }
  store.setState({ views: s.views!.map((x, i) => i === s.seat ? v : x) });
}, on);

async function openLedger(page: Page) {
  await page.getByTestId('leader-ribbon-ledger').click();
  const sheet = page.getByTestId('objective-sheet');
  await expect(sheet.locator('.sl-table')).toBeVisible();
  await expect(sheet.locator('.vh-card')).toHaveCount(0);
  return sheet;
}

async function fitLedger(page: Page) {
  const metrics = await page.locator('.sl-body').evaluate((el) => {
    const last = [...el.querySelectorAll('.sl-row')].at(-1)!;
    const body = el.getBoundingClientRect(), row = last.getBoundingClientRect();
    return { lastBottom: row.bottom, bodyBottom: body.bottom, sideways: el.scrollWidth - el.clientWidth, scroll: el.scrollHeight - el.clientHeight,
      bodyHeight: el.clientHeight, tableHeight: el.querySelector('table')!.getBoundingClientRect().height,
      dialogHeight: el.closest('dialog')!.getBoundingClientRect().height, headHeight: el.previousElementSibling!.getBoundingClientRect().height };
  });
  expect(metrics.sideways, 'no horizontal scroll').toBeLessThanOrEqual(1);
  expect(metrics.scroll, `ledger fits vertically: ${JSON.stringify(metrics)}`).toBeLessThanOrEqual(1);
  expect(metrics.lastBottom, 'last row above fold').toBeLessThanOrEqual(metrics.bodyBottom + 1);
}

for (const size of SIZES) test.describe(`score ledger ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('2 empires: all sources, rank order and every row closed', async ({ page }) => {
    await loadFixture(page, coreFixture(progressFixture().fixture), 2);
    await stageHoldings(page);
    const sheet = await openLedger(page);
    await expect(sheet.getByRole('button', { name: 'Close score ledger' })).toHaveClass(/\bbtn\b/);
    await expect(sheet.locator('.sl-col')).toHaveCount(2);
    await expect(sheet.locator('.sl-section')).toContainText(['Kept for good', 'Held']);
    await expect(sheet.locator('.sl-row .sl-name')).toContainText(['Missions', 'Missions', 'Rival capitals']);
    for (const seal of await sheet.locator('.sl-row .sl-seal').all()) {
      const box = (await seal.boundingBox())!, dialog = (await sheet.boundingBox())!;
      expect(box.x, 'VP seal stays inside the ledger').toBeGreaterThanOrEqual(dialog.x);
      expect(box.x + box.width, 'VP seal stays inside the ledger').toBeLessThanOrEqual(dialog.x + dialog.width);
    }
    await expect(sheet.locator('.sl-row-detail')).toHaveCount(0);
    await fitLedger(page);
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, '80a-score-ledger-2-empires');
  });

  test('8 empires: compact head and a whole final row', async ({ page }) => {
    await openLateRace(page);
    const sheet = await openLedger(page);
    await expect(sheet.locator('.sl-col')).toHaveCount(8);
    await fitLedger(page);
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, '80b-score-ledger-8-empires');
    for (const index of [1, 2]) {
      await sheet.locator('.sl-row-btn').nth(index).click();
      await expect(sheet.locator('.sl-row-detail')).toBeVisible();
      await fitLedger(page);
    }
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
    await fitLedger(page);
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

  test('two teams holding: both countdowns whole in the race panel and in the ledger', async ({ page }) => {
    await openRace(page, 285, SEAT.athens);
    await meetEveryone(page);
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
    if (size.height === 600) {
      await setUnmet(page, true);
      await expect(strips.locator('.vhc-hold-text b')).toHaveText([/^An unknown empire wins in/, /^An unknown empire wins in/]);
      for (const strip of await strips.all()) expect((await strip.boundingBox())!.height, 'one line for an unmet empire').toBeLessThan(36);
      // A city is under attack in this save, and the race column still fits beside the alert.
      await expect(page.getByTestId('siege-alerts')).toBeVisible();
      expect(await page.locator('.right-sidebar .sidebar-scroll').evaluate((el) => el.scrollHeight - el.clientHeight), 'the race panel is not cut').toBeLessThanOrEqual(1);
      await setUnmet(page, false);
    } else {
      // The heights either side of the one-line layout: the second countdown, two lines long for an unmet empire, is never cut.
      await setUnmet(page, true);
      for (const height of [701, 801, 899, 900]) {
        await page.setViewportSize({ width: size.width, height });
        await expect.poll(async () => {
          const box = (await page.locator('.right-sidebar .sidebar-scroll').boundingBox())!, last = (await strips.last().boundingBox())!;
          return last.y + last.height - (box.y + box.height);
        }, { message: `the second countdown is whole at ${height}px` }).toBeLessThanOrEqual(0);
      }
      await page.setViewportSize({ width: size.width, height: size.height });
      await setUnmet(page, false);
    }
    const sheet = await openLedger(page);
    await expect(sheet.locator('.sl-countdown')).toHaveCount(2);
    // Byzantium and the Mongols can each lose six things, missions and captured capitals, every one with its place, and the whole table still shows below.
    const places = sheet.locator('.sl-countdown').getByRole('button', { name: /Show on map/ });
    await expect(places).toHaveCount(12);
    for (const place of await places.all()) await expect(place).toBeInViewport({ ratio: 1 });
    await fitLedger(page);
    await shot(page, size, '80g-score-ledger-two-holds');
  });

  // A city is under attack in this save. Whoever holds the VP target, the race panel and This Turn show whole without a scroll (#2462).
  // Every height is tried before and after the orders, so these cases need longer than the default.
  const wholeBesideAlert = async (page: Page, who: string) => {
    test.setTimeout(120_000);
    for (const height of size.height === 600 ? [600] : [701, 720, 800, 801, 880, 881, 900, 1080, 1081, 1180, 1200, 1400, 1401]) {
      await page.setViewportSize({ width: size.width, height });
      await expect.poll(() => page.locator('.right-sidebar').evaluate((bar) => {
        const box = (sel: string) => bar.querySelector(sel)!.getBoundingClientRect();
        const race = bar.querySelector('.sidebar-scroll')!, turn = bar.querySelector('.turn-details')!;
        return {
          raceScroll: Math.max(0, race.scrollHeight - race.clientHeight - 1),
          turnScroll: Math.max(0, turn.scrollHeight - turn.clientHeight - 1),
          goCut: Math.max(0, Math.ceil(box('.siege-go').bottom - box('.turn-details').bottom)),
          detailsCut: Math.max(0, Math.ceil(box('.sidebar-turn-more > summary').bottom - box('.turn-details').bottom)),
          endTurnCut: Math.max(0, Math.ceil(box('.turn-action-dock .cta').bottom - innerHeight)),
        };
      }), { message: `${who} holding at ${size.width}x${height}` }).toEqual({ raceScroll: 0, turnScroll: 0, goCut: 0, detailsCut: 0, endTurnCut: 0 });
    }
    await page.setViewportSize({ width: size.width, height: size.height });
  };
  test('a city under attack: the race column, the city alert and Turn details are whole beside the countdowns', async ({ page }) => {
    await openLateRace(page);
    await meetEveryone(page);
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    const base = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return structuredClone(s.views![s.seat]); });
    // The first two are the player's allies.
    for (const holders of [0, 1, 2]) {
      const view = structuredClone(base);
      view.standings.filter((r) => r.team !== view.team).slice(0, holders).forEach((r, i) => { r.vp = r.target; r.victory_hold = { turns_held: i ? 8 : 3, turns_needed: 10 }; });
      await page.evaluate((v) => { const store = (window as unknown as GameWindow).legatum, s = store.getState(); store.setState({ views: s.views!.map((x, i) => i === s.seat ? v : x) }); }, view);
      await expect(page.locator('.race-headline .vhc-hold')).toHaveCount(holders);
      await wholeBesideAlert(page, `${holders} allies`);
    }
  });
  if (size.height === 600) test('every city in danger at once: two are named beside the count, and the list reaches them all', async ({ page }) => {
    await openRace(page, 283, SEAT.mongols);
    const danger = await page.evaluate(() => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = structuredClone(s.views![s.seat]);
      const enemy = v.units.find((u) => u.owner === 0)!, own = v.cities.filter((c) => c.owner === v.me);
      v.units.push(...own.flatMap((c, i) => [1, -1].map((dq, k) => ({ ...enemy, id: 90_000 + 2 * i + k, pos: { q: c.pos.q + dq, r: c.pos.r } }))));
      store.setState({ views: s.views!.map((x, i) => i === s.seat ? v : x) });
      return own.length;
    });
    const alerts = page.getByTestId('siege-alerts'), rows = alerts.locator('.siege-row:visible'), more = alerts.getByTestId('siege-more');
    await expect(more).toHaveText(`${danger - 3} more cities`);
    await expect(rows).toHaveCount(2);
    for (const name of await rows.locator('b').all()) expect((await name.boundingBox())!.width, 'a readable name').toBeGreaterThan(30);
    await wholeBesideAlert(page, 'an enemy, with every city in danger,');
    await shot(page, size, '80l-race-every-city-in-danger');
    await more.click();
    await expect(rows).toHaveCount(danger - 1);
    for (const row of await rows.all()) {
      await row.click({ trial: true });
      expect(await row.locator('.siege-row-text').evaluate((el) => el.scrollWidth - el.clientWidth), 'the row is whole').toBeLessThanOrEqual(1);
    }
    await shot(page, size, '80m-race-every-city-listed');
    await more.click();
    await expect(rows).toHaveCount(2);
  });
  /** Takes the coalition card's own act, if it has one, and returns how many orders that gave. Each stays one step from its Cancel. */
  const actOnCoalition = async (page: Page) => {
    const strip = page.locator('.lr-coalition-card').getByTestId('coalition-strip');
    const act = strip.locator('.rv-coalition-actions .btn:visible');
    if (!await act.count()) return 0;
    const orders = () => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return (s.orders[s.seat] ?? []).filter((o) => ['DeclareWar', 'ProposeTreaty', 'Coalition'].includes(o.type)).length; });
    const before = await orders();
    await act.click();
    const confirm = page.getByRole('button', { name: /^Declare War( and offer (an Alliance|Alliances))?$/ });
    if (await confirm.isVisible()) await confirm.click();
    await expect.poll(orders).toBeGreaterThan(before);
    await page.mouse.move(4, 300);
    return await orders() - before;
  };
  const cancelsInDetails = async (page: Page, given: number) => {
    // A War that starts is taken back from the card itself, however many orders are folded (#5029). A refused one starts nothing: See or cancel leads to its Cancel War.
    const war = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(), i = s.orders[s.seat].findIndex((o) => o.type === 'DeclareWar'); return i < 0 ? null : s.errors[s.seat]?.some((e) => e.index === i) ? 'refused' : 'starts'; });
    const onCard = page.locator('.lr-coalition-card').getByRole('button', { name: 'Cancel War', exact: true });
    if (war === 'starts') await onCard.click({ trial: true }); else await expect(onCard).toHaveCount(0);
    await page.locator('.lr-coalition-card').getByTestId('coalition-details').click();
    const cancels = page.getByTestId('leader-ribbon-popover').getByTestId('coalition-strip').getByRole('button', { name: /^Cancel( War)?$/ });
    await expect(cancels).toHaveCount(given);
    await expect(cancels.filter({ hasText: 'Cancel War' })).toHaveCount(war ? 1 : 0);
    for (const cancel of await cancels.all()) await cancel.click({ trial: true });
    await page.keyboard.press('Escape');
    await expect(page.getByTestId('leader-ribbon-popover')).toHaveCount(0);
  };
  // Anyone but an ally at or near the target brings up the coalition card too (#4234). Byzantium is the one, but for the last, when it is Sparta.
  const cases: [who: string, turn: RaceTurn, seat: number, holders: number][] = [['an enemy', 283, SEAT.mongols, 1], ['an empire at Peace', 283, SEAT.india, 1], ['an empire you can declare War on', 283, SEAT.athens, 1],
    ['an unmet empire', 283, SEAT.athens, 1], ['an enemy and an empire at Peace', 285, SEAT.sparta, 2], ['two empires at Peace', 285, SEAT.athens, 2], ['nobody yet, one close', 276, SEAT.celts, 0]];
  for (const [who, turn, seat, holders] of cases) test(`a city under attack and the coalition card: the race column is whole with ${who} holding`, async ({ page }) => {
    await openRace(page, turn, seat);
    if (who === 'an unmet empire') await setUnmet(page, true);
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    await expect(page.getByTestId('siege-alerts')).toBeVisible();
    await expect(page.locator('.race-headline .vhc-hold')).toHaveCount(holders);
    const strip = page.locator('.lr-coalition-card').getByTestId('coalition-strip');
    await expect(strip).toBeVisible();
    await expect(page.getByTestId('open-missions')).toBeVisible();
    if (who === 'an empire you can declare War on') await expect(strip.getByTestId('join-coalition')).toBeVisible();
    await wholeBesideAlert(page, who);
    if (who === 'an enemy and an empire at Peace') await shot(page, size, '80h-race-hold-coalition-city-alert');
    if (who === 'nobody yet, one close') {
      // Nobody close to winning, and one empire with enough conquests to unite the others against it.
      await page.evaluate(() => {
        const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = structuredClone(s.views![s.seat]);
        v.standings = v.standings.map((r) => ({ ...r, vp: Math.min(r.vp, r.target - 3) }));
        v.diplomacy!.pact!.conquest = 1275;
        store.setState({ views: s.views!.map((x, i) => i === s.seat ? v : x) });
      });
      await expect(strip).toContainText(/12\.75 conquest points from the last \d+ turns/);
      await wholeBesideAlert(page, 'an empire with many conquests, nobody');
    }
    // A short window leaves out why War can't be declared, and the card says where it is.
    if (size.height === 600 && who === 'an empire at Peace') {
      await expect(strip.getByTestId('rival-declare-blocked')).toBeHidden();
      await strip.getByTestId('coalition-details').click();
      const full = page.getByTestId('leader-ribbon-popover').getByTestId('coalition-strip');
      // Whole, and not under the table's sticky footer.
      expect(await full.getByTestId('rival-declare-blocked').evaluate((el) => { const box = el.getBoundingClientRect(); return [box.top + 2, box.bottom - 2].every((y) => el.contains(document.elementFromPoint(box.left + 4, y))); })).toBe(true);
      await expect(full.getByTestId('coalition-details')).toHaveCount(0);
      await shot(page, size, '80j-race-coalition-full-details');
      await page.keyboard.press('Escape');
      await expect(page.getByTestId('leader-ribbon-popover')).toHaveCount(0);
      // An offer and what it costs are there together, so the card shows neither.
      await expect(strip.locator('.rival-offer:visible, .rival-waiver:visible')).toHaveCount(0);
    }
    await setWarnings(page, true);
    await expect(page.locator('.race-fight')).toBeVisible();
    await wholeBesideAlert(page, `${who}, with both warnings,`);
    await setWarnings(page, false);
    // The card is taller again once its orders are given.
    const given = await actOnCoalition(page);
    if (!given) return;
    await wholeBesideAlert(page, `${who}, with ${given} orders given,`);
    await cancelsInDetails(page, given);
  });

  // The tallest cards keep every control the advisor names: two missions under way and the people's own act (#4234).
  // The player's people and missions are staged; the race is the real one.
  // Each mission is in a city that meets its rules: Athens is the capital, Piraeus is on the coast, Eleusis is neither.
  const ATHENS = [7, 'Athens'] as const, PIRAEUS = [9, 'Piraeus'] as const, ELEUSIS = [15, 'Eleusis'] as const;
  type Act = { faction: string; chapter: number; cities: (readonly [id: number, name: string])[]; turn: RaceTurn; name: string; wildCalled?: number };
  const celts = { faction: 'Celts', chapter: 4, cities: [ELEUSIS, PIRAEUS] }, acts: Act[] = [{ ...celts, turn: 283, name: 'one-hold' }, { ...celts, turn: 285, name: 'two-holds' },
    { ...celts, cities: [ELEUSIS], turn: 285, name: 'two-holds-one-ready' }, { ...celts, turn: 285, name: 'cooldown', wildCalled: 284 },
    { faction: 'Athens', chapter: 4, cities: [ELEUSIS, ATHENS], turn: 285, name: 'athens' }, { faction: 'Sparta', chapter: 7, cities: [ELEUSIS, PIRAEUS], turn: 285, name: 'sparta' }];
  for (const { faction, chapter, cities, turn, name, wildCalled } of acts) test(`a city under attack, rivals holding and missions under way: every mission control stays (${name})`, async ({ page }) => {
    const past = (c: number) => ({ city: PIRAEUS[0], city_name: PIRAEUS[1], started: 30 * c + 10, base_population: 2, done: 30 * c + 35, scoring: true as const, counts: [] });
    const missions = Object.fromEntries([...Array.from({ length: chapter - 1 }, (_, i) => [key(i + 1, 1), past(i + 1)] as const),
      ...cities.map(([id, city], i) => [key(chapter, i + 1), { ...active(id, city, 2, [0, 0, 0]), started: 270 }] as const)]);
    await openRace(page, turn, SEAT.athens, { faction, missions, ...(wildCalled && { wildCalled }) });
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    await expect(page.locator('.lr-coalition-card')).toBeVisible();
    const card = page.getByTestId('sidebar-missions');
    // The progress bars stay beside every warning (#5028): one for each mission, each part of it drawn.
    const bars = async () => {
      await expect(card.locator('.ms-side-row')).toHaveCount(cities.length);
      for (const row of await card.locator('.ms-side-row').all()) {
        await expect(row.locator('.ms-pips')).toBeInViewport({ ratio: 1 });
        expect(await row.locator('small').evaluate((el) => el.scrollWidth - el.clientWidth), 'its city is whole').toBeLessThanOrEqual(0);
        const parts = await row.locator('.ms-pips > i').evaluateAll((all) => all.map((i) => i.getBoundingClientRect()).map((b) => [b.width, b.height]));
        expect(parts.length).toBeGreaterThan(0);
        for (const [width, height] of parts) { expect(width).toBeGreaterThan(20); expect(height).toBeGreaterThanOrEqual(4); }
      }
    };
    await bars();
    const controls = async () => { for (const control of [card.getByTestId('open-missions'), card.getByTestId(`side-mission-${chapter}-1`), card.getByTestId(cities.length < 2 ? 'mission-ready' : `side-mission-${chapter}-2`)]) await control.click({ trial: true }); };
    await controls();
    // An act that can't be done yet gives its button's place to the reason, which has the button's hover.
    const act = card.locator('.goal-action-btn'), why = card.locator('.goal-action-why');
    if (faction !== 'Sparta' && !wildCalled) await act.click({ trial: true });
    else {
      await expect(act).toBeHidden();
      await expect(why).toBeInViewport({ ratio: 1 });
      await why.hover();
      await expect(page.locator('.tip-bubble:visible')).toContainText(wildCalled ? /cities have a wild camp in their territory/ : /of 3 veterans retired/);
      await page.mouse.move(4, 300);
    }
    await wholeBesideAlert(page, name);
    await page.mouse.move(4, 300);
    await shot(page, size, `80i-race-${name}-mission-controls`);
    // Declaring War, offering Alliances and joining leaves every one of them in reach.
    const given = await actOnCoalition(page);
    expect(given).toBeGreaterThan(1);
    await setWarnings(page, true);
    await expect(page.locator('.race-fight')).toBeVisible();
    await controls();
    await bars();
    if (await act.isVisible()) await act.click({ trial: true });
    await wholeBesideAlert(page, `${name}, with ${given} orders given,`);
    await cancelsInDetails(page, given);
    await shot(page, size, `80k-race-${name}-orders-given`);
  });

  // A refused order comes with its reason, so the card folds even a single one (#4798).
  for (const given of ['War', 'an Alliance, already at War'] as const) test(`a city under attack and a refused offer of ${given}: every mission control stays`, async ({ page }) => {
    const missions = { ...Object.fromEntries([1, 2, 3].map((c) => [key(c, 1), { city: PIRAEUS[0], city_name: PIRAEUS[1], started: 30 * c + 10, base_population: 2, done: 30 * c + 35, scoring: true as const, counts: [] }])),
      ...Object.fromEntries(celts.cities.map(([id, city], i) => [key(4, i + 1), { ...active(id, city, 2, [0, 0, 0]), started: 270 }])) };
    await openRace(page, 285, SEAT.athens, { faction: 'Celts', missions });
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    await page.evaluate((war) => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = structuredClone(s.views![s.seat]), d = v.diplomacy!, leader = d.pact!.target;
      const pair = (r: { a: number; b: number }, team: number) => r.a === team ? r.b : r.b === team ? r.a : null, declares = (o: Order) => o.type === 'DeclareWar' && o.against === leader;
      const order = d.actions.filter((x) => !x.blocked_reason).map((x) => x.order).find((o) => war ? declares(o) : o.type === 'ProposeTreaty' && o.kind === 'Alliance' && d.relations.some((r) => r.state === 'War' && pair(r, leader) === o.to))!;
      if (!war) { d.relations = d.relations.map((r) => pair(r, leader) === v.team ? { ...r, state: 'War' as const } : r); d.actions = d.actions.filter((x) => !declares(x.order)); }
      store.setState({ views: s.views!.map((x, i) => i === s.seat ? v : x), orders: s.orders.map((x, i) => i === s.seat ? [order] : x), errors: s.errors.map((x, i) => i === s.seat ? [{ index: 0, message: 'This Alliance would start a War that can’t begin yet.' }] : x) });
    }, given === 'War');
    const strip = page.locator('.lr-coalition-card').getByTestId('coalition-strip'), card = page.getByTestId('sidebar-missions');
    await expect(strip).toContainText('1 order not possible.');
    await expect(strip.locator('.diplomacy-queued:visible')).toHaveCount(0);
    await wholeBesideAlert(page, `a refused offer of ${given}`);
    for (const id of ['open-missions', 'side-mission-4-1', 'side-mission-4-2']) await card.getByTestId(id).click({ trial: true });
    await page.mouse.move(4, 300);
    await shot(page, size, `80q-race-refused-${given === 'War' ? 'war' : 'alliance'}`);
    await cancelsInDetails(page, 1);
  });

  // The longest pact line (#4683): the leader is known, one member is not.
  for (const [who, seat] of [['an empire at Peace', SEAT.india], ['an empire you can declare War on', SEAT.athens]] as const) test(`a city under attack and a coalition with an unmet member: the race column is whole with ${who} holding`, async ({ page }) => {
    await openRace(page, 283, seat);
    const strip = page.locator('.lr-coalition-card').getByTestId('coalition-strip');
    await expect(strip).toBeVisible();
    await page.evaluate(() => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = structuredClone(s.views![s.seat]), d = v.diplomacy!;
      const leader = v.standings.find((r) => r.team !== v.team && r.victory_hold)!.team;
      const [known, hidden] = v.standings.map((r) => r.team).filter((t) => t !== v.team && t !== leader);
      d.met = v.standings.map((r) => r.team).filter((t) => t !== v.team && t !== hidden);
      d.relations = d.relations.filter((r) => r.a !== hidden && r.b !== hidden);
      const parts = [known!, hidden!].map((team) => ({ team, army: 7776, reach: 50, counted: true, points: 3888, distance: 12 }));
      d.pact = { target: leader, members: parts.map((x) => x.team), strength: 7776, target_strength: 8888, launch_percent: 100, parts };
      store.setState({ views: s.views!.map((x, i) => i === s.seat ? v : x) });
    });
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    await expect(strip.getByTestId('coalition-pact')).toContainText("at least 3,888\u00a0of\u00a08,888. You haven't met every member.");
    await wholeBesideAlert(page, `${who}, a coalition with an unmet member,`);
    await setWarnings(page, true);
    await wholeBesideAlert(page, `${who}, a coalition with an unmet member, with both warnings,`);
    await shot(page, size, `80p-race-unmet-member-${seat === SEAT.india ? 'peace' : 'declare'}`);
    if (seat !== SEAT.athens) return;
    // Join the coalition stays on the card. A short window leaves declaring War alone to the race table.
    await expect(strip.getByTestId('pledge-coalition')).toBeVisible();
    await expect(strip.getByTestId('join-coalition')).toBeVisible({ visible: size.height !== 600 });
    await strip.getByTestId('coalition-details').click();
    await page.getByTestId('leader-ribbon-popover').getByTestId('coalition-strip').getByTestId('join-coalition').click({ trial: true });
    await page.keyboard.press('Escape');
    await expect(page.getByTestId('leader-ribbon-popover')).toHaveCount(0);
    expect(await actOnCoalition(page)).toBe(1);
    await wholeBesideAlert(page, `${who}, a coalition with an unmet member just joined,`);
  });

  // A Byzantine capital in danger adds a line to the alert (#4129). The second hold is staged: none holds beside Byzantium that early.
  for (const danger of ['under attack', 'with an army closing on it'] as const) test(`a Byzantine capital ${danger}: its warning, two countdowns and the missions are whole`, async ({ page }) => {
    const missions = { [key(2, 1)]: { ...active(...ATHENS, 2, [0, 0, 0]), started: 270 }, [key(2, 2)]: { ...active(...ELEUSIS, 2, [0, 0, 0]), started: 270 },
      [key(1, 1)]: { city: ATHENS[0], city_name: ATHENS[1], started: 40, base_population: 2, done: 65, scoring: true as const, counts: [] } };
    await openRace(page, 283, SEAT.athens, { faction: 'Byzantium', missions });
    const closing = danger !== 'under attack';
    await page.evaluate(({ team, closing, capital }) => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = structuredClone(s.views![s.seat]);
      v.standings = v.standings.map((r) => r.team === team ? { ...r, vp: r.target, victory_hold: { turns_held: 1, turns_needed: 10 } } : r);
      if (closing) {
        // Three kinds of unit three tiles away: named in full, they take more than one line.
        const { pos } = v.cities.find((c) => c.id === capital)!, war = v.diplomacy!.relations.find((r) => r.state === 'War' && (r.a === v.team || r.b === v.team) && v.units.some((u) => v.players.find((p) => p.id === u.owner)?.team === (r.a === v.team ? r.b : r.a)))!;
        const foe = war.a === v.team ? war.b : war.a, enemy = v.units.find((u) => v.players.find((p) => p.id === u.owner)?.team === foe)!;
        const army = (['Musketman', 'Cavalry', 'Pikeman'] as const).map((kind, i) => ({ ...enemy, id: 90_000 + i, kind, pos: { q: pos.q + 3, r: pos.r - i } }));
        v.units = [...v.units.filter((u) => u.owner === v.me), ...army];
      }
      v.cities = v.cities.map((c) => c.detail ? { ...c, detail: { ...c.detail, attacked_last_turn: !closing && (c.id === capital || c.detail.attacked_last_turn) } } : c);
      store.setState({ views: s.views!.map((x, i) => i === s.seat ? v : x) });
    }, { team: SEAT.mongols, closing, capital: ATHENS[0] });
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    await expect(page.locator('.race-headline .vhc-hold')).toHaveCount(2);
    await expect(page.locator('.lr-coalition-card')).toBeVisible();
    await expect(page.locator('.siege-title')).toHaveText(closing ? 'Army closing on Athens' : /Athens (is under|was) attack/);
    await expect(page.getByTestId('siege-stake')).toHaveText('Lose this city and your empire falls.');
    const facts = page.locator('.siege-compact-facts');
    if (size.height === 600) {
      const words = (sel: string) => page.locator(sel).evaluate((el) => { const r = document.createRange(); r.selectNodeContents(el); return r.getBoundingClientRect().toJSON() as DOMRect; });
      const [stake, go, line] = [await words('.siege-stake'), (await page.locator('.siege-go').boundingBox())!, await words('.siege-compact-facts')];
      expect(stake.x + stake.width, 'the warning ends before the Go button').toBeLessThanOrEqual(go.x);
      expect(line.y, 'the facts start below the Go button').toBeGreaterThanOrEqual(go.y + go.height - 1);
      expect(line.height, 'one line of facts').toBeLessThan(20);
      if (closing) await expect(page.locator('.siege-compact-army')).toHaveText('3 units from Sparta');
    }
    // The short card leaves out last turn's loss and the army's units, so its hover has them.
    await facts.hover();
    await expect(page.locator('.tip-bubble:visible')).toContainText(closing ? 'Musketman' : 'last turn');
    await page.mouse.move(4, 300);
    await wholeBesideAlert(page, `two, a Byzantine capital ${danger},`);
    const given = await actOnCoalition(page);
    expect(given).toBeGreaterThan(1);
    await setWarnings(page, true);
    await wholeBesideAlert(page, `two, a Byzantine capital ${danger}, with ${given} orders given,`);
    await shot(page, size, closing ? '80o-race-byzantine-capital-army-closing' : '80n-race-byzantine-capital');
  });

  test('a hold in progress: turns left under the holder VP', async ({ page }) => {
    await loadFixture(page, coreFixture(progressFixture().fixture), 2);
    const base = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return structuredClone(s.views![s.seat]); });
    const v = withRace(base, { era: 4 });
    v.players = v.players.map((p) => {
      if (p.id !== v.me) return p;
      const vp_sources = ([[1, 1], [1, 2], [2, 1], [2, 2], [3, 1], [3, 2], [4, 1]] as const).map(([chapter, route], i): typeof p.vp_sources[number] => [{ kind: 'Mission', chapter, route }, i < 3 ? 2 : 1]);
      return { ...p, vp: 10, vp_sources };
    });
    const own = v.standings.find((r) => r.team === v.team)!;
    own.vp = 10; own.victory_hold = { turns_held: 7, turns_needed: 10 };
    await page.evaluate((view) => { const store = (window as unknown as GameWindow).legatum, s = store.getState(); store.setState({ views: s.views!.map((x, i) => i === s.seat ? view : x) }); }, v);
    const sheet = await openLedger(page);
    await expect(sheet.locator('.sl-col.mine .sl-hold')).toContainText('win in 3');
    await expect(sheet.locator('.sl-col:not(.mine) .sl-hold')).toHaveCount(0);
    await fitLedger(page);
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, '80d-score-ledger-hold');
  });
});
