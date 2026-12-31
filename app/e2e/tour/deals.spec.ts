// Deals (rules 61, `GameSetup::deals`): the leader screen and the deal table with an empire at Peace
// (Gold either way, and Open Borders), an incoming Peace offer that asks for Gold, Give Gold to a met
// empire, Open Borders in force, and the turn report lines for a paid deal. Polish from live play: an empire
// not met stays hidden, a waiting offer says whose answer it waits for, a turned-down offer stays on its row,
// a new deal says which queued order it replaces, and the treaty-signing moment card.
// Run alone: `npx playwright test e2e/tour/deals`. Shots land in test-results/screen-tour/<size>/deals/.
import { test, expect } from '../fixtures';
import { openRivals } from '../rivalsDrawer';
import { connectForTrade } from '../../src/test/fixtureEngine';
import { coreFixture } from '../../src/test/coreFixture';
import { diplomacyState } from '../../src/test/diplomacyFixture';
import { contextFromViews, formatEvents } from '../../src/format';
import type { Event, PeaceProposal } from '../../src/types';
import { SIZES, loadFixture, shot, showMoment, type GameWindow } from './helpers';
import { momentsForTurn } from '../../src/celebrate/moments';

test.describe.configure({ mode: 'parallel' });

const TURN = 12;

/** Two met empires at Peace with deals on; `edit` stages the case. */
function dealsSave(edit: (s: ReturnType<typeof diplomacyState>) => void = () => {}, strangers = false) {
  const s = diplomacyState(TURN, strangers ? { strangers: true } : { met: true });
  s.setup.deals = true;
  if (!strangers) connectForTrade(s);
  s.players[0].gold = 120;
  s.players[1].gold = 300;
  edit(s);
  return coreFixture(s);
}

/** The middle of `el` is on screen without scrolling and nothing covers it (`toBeVisible` misses both). */
async function expectUncovered(el: import('@playwright/test').Locator) {
  expect(await el.evaluate((node) => {
    const r = node.getBoundingClientRect();
    const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
    return !!hit && (node === hit || node.contains(hit));
  }), 'nothing covers it').toBe(true);
}

async function openDiplomacy(page: import('@playwright/test').Page) {
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ diplomacyOpen: true, diplomacyTeam: 1 }));
  const panel = page.getByRole('dialog', { name: 'Diplomacy', exact: true });
  await expect(panel).toBeVisible();
  return panel;
}

/** The Swiss answers to two of our Alliance offers, with the scoring their AI saved. */
const answer = (id: number, score: number, reasons: string[]): PeaceProposal => ({ id, from: 0, to: 1, proposer: 0, kind: 'Alliance', created_turn: TURN - 3, respond_by: TURN - 1, relation_version: 0,
  explanation: { score, reasons: ['Proposer victory progress: 10%', ...reasons, `Final score ${score}; accept at zero or higher`] } });
const DECLINED = answer(1, -45, ['Base score: -10', 'Shared threat: +20', 'Wars we give up: -35', 'Upkeep cost: -6', 'Alliances held or committed: -14']);
const ACCEPTED = answer(0, 21, ['Base score: -10', 'Shared enemy: +25', 'We are in danger: +15', 'Upkeep cost: -9']);

for (const size of SIZES) test.describe(`deals ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('an empire at Peace: the leader screen, the deal table, Give Gold', async ({ page }) => {
    await loadFixture(page, dealsSave(), TURN);
    const panel = await openDiplomacy(page);
    await expect(panel.getByTestId('leader-agree')).toBeVisible();
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, 'd0-leader-screen');
    await panel.getByTestId('make-deal').click();
    const table = page.getByTestId('deal-table');
    await expect(table.getByTestId('deal-kind-OpenBorders')).toHaveAttribute('aria-pressed', 'true');
    await shot(page, size, 'd0-make-a-deal');
    const you = table.getByTestId('deal-you-give'), they = table.getByTestId('deal-they-give');
    await table.getByTestId('deal-you-give-add-gold').click();
    await you.getByRole('button', { name: '10 Gold less' }).click();
    await expect(table.getByTestId('deal-forecast')).toHaveText('You pay 40 Gold when they accept.');
    await expect(table.getByTestId('deal-verdict')).toBeVisible();
    await expectUncovered(table.getByTestId('deal-verdict'));
    await expectUncovered(table.getByTestId('deal-they-give-add-gpt'));
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, 'd1-deal-table-you-pay');

    // More Gold than the treasury holds: Propose is disabled with the reason in place.
    await you.getByRole('spinbutton').fill('200');
    await expect(table.getByTestId('deal-forecast')).toHaveText('You have 120 Gold, so offer at most 120.');
    await expectUncovered(table.getByTestId('deal-forecast'));
    await expect(table.getByTestId('deal-propose')).toBeDisabled();
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, 'd1c-offer-cant-pay');
    await you.getByRole('button', { name: 'Remove You give: Gold', exact: true }).click();

    // Asking them for Gold instead.
    await table.getByTestId('deal-they-give-add-gold').click();
    await they.getByRole('button', { name: '10 Gold less' }).click();
    await expect(table.getByTestId('deal-forecast')).toHaveText('They pay you 40 Gold when they accept.');
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, 'd1d-you-ask');
    await table.getByTestId('deal-propose').click();
    await expect(table).toHaveCount(0);
    await expect(panel.getByTestId('leader-agree').locator('[data-status=queued]')).toContainText('Offer queued');
    const errors = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return { orders: s.orders[s.seat], errors: s.errors[s.seat] }; });
    expect(errors.orders).toEqual([{ type: 'ProposeTreaty', to: 1, kind: 'OpenBorders', gold: -40 }]);
    expect.soft(errors.errors, 'the offer validates').toEqual([]);
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, 'd2-open-borders-offer-queued');

    await panel.getByRole('tab', { name: 'Quick deals' }).click();
    await expect(panel.getByTestId('quick-trade')).toBeVisible();
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, 'd2b-quick-deals');
    await panel.getByRole('tab', { name: 'Empires' }).click();
    await panel.getByTestId('give-gold-open').click();
    const gift = panel.getByTestId('rival-gift');
    await gift.scrollIntoViewIfNeeded();
    await expect(gift.getByTestId('gift-forecast')).toContainText('You keep');
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, 'd3-give-gold');
    await gift.getByTestId('give-gold').click();
    await expect(gift.getByTestId('gift-queued')).toHaveText(/Gift: you give \d+ Gold to .+ when you end the turn\. Cancel/);
    const giftErrors = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.errors[s.seat]; });
    expect.soft(giftErrors, 'the gift validates').toEqual([]);
    await shot(page, size, 'd3b-give-gold-queued');
  });

  test('an incoming Peace offer that asks for Gold', async ({ page }) => {
    await loadFixture(page, dealsSave((s) => {
      const d = s.diplomacy!;
      d.relations = d.relations.map((r) => ({ ...r, state: 'War', war_id: 1, declarers: [1], effective_turn: TURN - 4, guarantee_until: 0, version: 1 }));
      d.next_war_id = 2;
      d.next_proposal_id = 2;
      const offer: PeaceProposal = { id: 1, from: 1, to: 0, proposer: 1, kind: 'Peace', created_turn: TURN, respond_by: TURN + 1, relation_version: 1, gold: -40, consents: [1] };
      d.proposals = [offer];
    }), TURN);
    const card = page.getByTestId('peace-talks');
    await expect(card).toBeVisible();
    await expect(card).toContainText('asks 40 Gold for Peace');
    await expect(card.getByTestId('deal-you-give').locator('.nt-amount')).toHaveText('40');
    await expect(card).not.toContainText('You have 120 Gold');
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, 'd4-incoming-peace-asks-gold');
  });

  // Playtest, 2026-12-31 (#4611): Gold either side could add read as part of a plain Peace.
  test('a plain Peace offer shows no Gold until you change the terms', async ({ page }) => {
    await loadFixture(page, dealsSave((s) => {
      const d = s.diplomacy!;
      d.relations = d.relations.map((r) => ({ ...r, state: 'War', war_id: 1, declarers: [1], effective_turn: TURN - 4, guarantee_until: 0, version: 1 }));
      d.next_war_id = 2;
      d.next_proposal_id = 2;
      d.proposals = [{ id: 1, from: 1, to: 0, proposer: 1, kind: 'Peace', created_turn: TURN, respond_by: TURN + 1, relation_version: 1, gold: 0, consents: [1] } as PeaceProposal];
    }), TURN);
    const card = page.getByTestId('peace-talks'), deal = card.locator('.nt-halves');
    await expect(card).toBeVisible();
    await expect(deal).not.toContainText(/Gold|You could/);
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, 'd5-plain-peace');
    await card.getByTestId('answer-change').click();
    await expect(deal).toContainText('You could add');
    await shot(page, size, 'd6-plain-peace-change-terms');
  });

  // Their offer, countered: read it, change the terms, see their answer, send it, and its row in Diplomacy.
  for (const kase of ['borders', 'trade', 'peace', 'alliance'] as const) test(`countering an offer: ${kase}`, async ({ page }) => {
    const war = kase === 'peace', kind = { borders: 'OpenBorders', trade: 'Trade', peace: 'Peace', alliance: 'Alliance' }[kase];
    await loadFixture(page, dealsSave((s) => {
      const d = s.diplomacy!;
      if (war) { d.relations = d.relations.map((r) => ({ ...r, state: 'War', war_id: 1, declarers: [1], effective_turn: TURN - 4, guarantee_until: 0, version: 1 })); d.next_war_id = 2; }
      d.next_proposal_id = 2;
      d.proposals = [{ id: 1, from: 1, to: 0, proposer: 1, kind, created_turn: TURN, respond_by: TURN + 2, relation_version: war ? 1 : 0, consents: [1], gold: war ? -40 : kase === 'trade' ? -60 : 0, ...(kase === 'trade' ? { gold_per_turn: 4 } : {}) } as PeaceProposal];
    }), TURN);
    const t = page.getByTestId('answer-table');
    if (war) { await expect(t).toBeVisible(); await t.getByTestId('answer-later').click(); }
    // The staged empire's own planner refuses these offers: price them as most real ones are.
    await page.evaluate(() => {
      const c = (window as unknown as GameWindow).legatum.getState().client as unknown as Record<string, unknown>;
      const price = (kind: string) => ({ acceptable: true, gold: kind === 'Peace' ? 20 : kind === 'Trade' ? 50 : 0, affordable: true });
      c.suggestDealGold = (_from: number, _to: number, kind: string) => price(kind);
      c.suggestTradeGold = (_from: number, _to: number, kind: string) => price(kind);
    });
    const panel = await openDiplomacy(page);
    await expect(panel.locator('.btn.primary')).toHaveCount(1);
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, `e1-${kase}-row`);
    await panel.getByTestId('answer-open').click();
    await expect(t).toBeVisible();
    for (const id of ['answer-accept', 'answer-decline', 'answer-later']) await expectUncovered(t.getByTestId(id));
    await shot(page, size, `e2-${kase}-offer`);
    // Their offer is read-only until you ask to change it; then changing any term makes it a counter-offer.
    await expect(t.locator('.nt-halves :is(button, input)')).toHaveCount(0);
    await expectUncovered(t.getByTestId('answer-change'));
    await t.getByTestId('answer-change').click();
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, `e3-${kase}-change-terms`);
    const you = t.getByTestId('deal-you-give');
    if (kase === 'borders') await t.getByTestId('deal-they-give-add-gold').click();
    else if (kase === 'alliance') await t.getByTestId('deal-kind-OpenBorders').click();
    else for (let i = 0; i < 3; i++) await you.getByRole('button', { name: '10 Gold less' }).click();
    await expectUncovered(t.getByTestId('answer-back'));
    await expect(t.locator('.btn.primary')).toHaveCount(1);
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, `e4-${kase}-countering`);
    if (kase === 'peace' || kase === 'trade') {
      await t.getByTestId('deal-suggest').click();
      await shot(page, size, `e5-${kase}-would-accept`);
    }
    await expect(t.getByTestId('deal-verdict')).toBeVisible();
    await t.getByTestId('deal-propose').click();
    await expect(t).toHaveCount(0);
    expect(await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.errors[s.seat]; }), 'the counter-offer validates').toEqual([]);
    await openDiplomacy(page);
    await expect(panel.getByTestId('answer-row')).toContainText('Their offer then ends.');
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, `e6-${kase}-queued`);
  });

  test('Open Borders in force, and the report lines for a paid deal', async ({ page }) => {
    await loadFixture(page, dealsSave((s) => { (s.diplomacy as { open_borders?: [number, number][] }).open_borders = [[0, 1]]; }), TURN);
    await openRivals(page);
    const rivals = page.getByTestId('leader-ribbon-popover');
    await expect(rivals.getByTestId('rivals-open-borders').getByRole('img', { name: 'Open Borders emblem' })).toBeVisible();
    await rivals.getByRole('button', { name: 'Close Rivals table' }).click();

    const panel = await openDiplomacy(page);
    await expect(panel.locator('.empire-relation.open-borders')).toHaveText('Open Borders');
    await expect(panel.getByRole('button', { name: 'Close borders', exact: true })).toBeVisible();
    await panel.locator('.empire-row.open').evaluate((el) => el.scrollIntoView({ block: 'start' }));
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, 'd5-open-borders-active');

    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ diplomacyOpen: false }));
    const view = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat]; });
    const proposal: PeaceProposal = { id: 3, from: 1, to: 0, proposer: 1, kind: 'OpenBorders', created_turn: TURN - 2, respond_by: TURN, relation_version: 0, gold: 40 };
    const events: Event[] = [
      { type: 'ProposalAccepted', proposal, effective_turn: TURN },
      { type: 'GoldGiven', from: 1, to: 0, amount: 40 },
      { type: 'BordersOpened', a: 0, b: 1, effective_turn: TURN },
      { type: 'BordersClosed', a: 0, b: 1, effective_turn: TURN, reason: 'Switzerland closed the borders' },
    ];
    const report = { turn: TURN, hash: '', events: [events], moments: [[]], alarms: [[]], lines: [formatEvents(events, contextFromViews(view, view))] };
    await page.evaluate((report) => (window as unknown as GameWindow).legatum.getState().set({ report, alarmSeen: [], reportOpen: true }), report);
    const turnReport = page.getByRole('complementary', { name: 'Turn report' });
    await expect(turnReport).toContainText('40 Gold for Open Borders');
    await expect(turnReport).toContainText('Open Borders with Switzerland begin.');
    await expect(turnReport).toContainText('Switzerland closed the borders.');
    await expect(turnReport.locator('.rline-tone .te.openborders')).toHaveCount(2);
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, 'd6-report-deal-lines');
  });

  test('polish: an empire not met is hidden, as in the rivals table', async ({ page }) => {
    await loadFixture(page, dealsSave(() => {}, true), TURN);
    await openRivals(page);
    const rivals = page.getByTestId('leader-ribbon-popover');
    await expect(rivals.locator('.rv-row.unmet')).toContainText('Not met yet');
    await rivals.getByRole('button', { name: 'Close Rivals table' }).click();

    const panel = await openDiplomacy(page);
    await expect(panel.locator('.empire-pick')).toHaveCount(0);
    await expect(panel.getByTestId('unmet-empires')).toHaveText('?1 empire not met yet. Explore to meet them: offers need contact first.');
    await panel.getByTestId('unmet-empires').scrollIntoViewIfNeeded();
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, 'd7-unmet-hidden');
  });

  test('polish: our offer waits for an answer; a rejected offer stays on the row', async ({ page }) => {
    await loadFixture(page, dealsSave((s) => {
      s.diplomacy!.next_proposal_id = 2;
      s.diplomacy!.proposals = [{ id: 1, from: 0, to: 1, proposer: 0, kind: 'OpenBorders', created_turn: TURN - 1, respond_by: TURN + 1, relation_version: 0 }];
    }), TURN);
    // Last turn the Swiss turned down our Alliance offer (the session's turn reports keep it).
    const history = [{ turn: TURN - 1, hash: '', lines: [[]], events: [[{ type: 'ProposalRejected', proposal: DECLINED, effective_turn: TURN - 1 } as Event]] }];
    await page.evaluate((reportHistory) => (window as unknown as GameWindow).legatum.getState().set({ reportHistory }), history);
    const panel = await openDiplomacy(page);
    const row = panel.locator('.empire-row.open');
    await expect(row.getByTestId('offer-outcome')).toHaveText(`Declined your Alliance offer · turn ${TURN - 1}They want to stay free to attack you.`);
    await expect(panel.locator('.empire-detail .diplomacy-unavailable')).toHaveText(`Not now: Alliance, Open Borders. Waiting for Switzerland’s answer to your Open Borders offer, due turn\u00a0${TURN + 1}.`);
    await row.evaluate((el) => el.scrollIntoView({ block: 'start' }));
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, 'd8-offer-waits-rejected-row');
  });

  test('Recent diplomatic replies: each answer, its reason and the score behind it', async ({ page }) => {
    await loadFixture(page, dealsSave((s) => {
      s.diplomacy!.replies = [{ proposal: ACCEPTED, accepted: true, effective_turn: TURN - 6 }, { proposal: DECLINED, accepted: false, effective_turn: TURN - 1 }];
    }), TURN);
    const panel = await openDiplomacy(page);
    const replies = panel.locator('.diplomatic-replies');
    await replies.locator(':scope > summary').click();
    // Opening it brings the newest reply into view, above the fold.
    await expect(replies.locator('article').first()).toBeInViewport({ ratio: 1 });
    for (const why of await replies.getByText('How they decided').all()) await why.click();
    await expect(replies.locator('article').first()).toContainText('declined your Alliance offer');
    await expect(replies.locator('.bd-total').first()).toHaveText('Total−45');
    await replies.evaluate((el) => el.scrollIntoView({ block: 'start' }));
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, 'd9-replies-open');
  });

  test('polish: with an offer queued, the other offers say they replace it', async ({ page }) => {
    await loadFixture(page, dealsSave(), TURN);
    const panel = await openDiplomacy(page);
    await panel.getByTestId('make-deal').click();
    const table = page.getByTestId('deal-table');
    await table.getByTestId('deal-propose').click();
    await expect(table).toHaveCount(0);
    await expect(panel.locator('.diplomacy-hostile').getByTestId('diplomacy-replaces')).toHaveText('Replaces your Open Borders offer');
    await panel.getByTestId('make-deal').click();
    await table.getByTestId('deal-kind-Alliance').click();
    await expect(table.getByTestId('deal-replaces')).toHaveText('Replaces your Open Borders offer');
    await page.mouse.move(4, size.height / 2);
    await shot(page, size, 'd9-replaces-queued-offer');
  });

  for (const [kind, gold, name] of [['OpenBorders', 40, 'd10-treaty-moment-gold'], ['Peace', -60, 'd10b-treaty-moment-peace-paid'], ['Alliance', 0, 'd10c-treaty-moment-alliance']] as const) {
    test(`polish: the treaty-signing moment (${kind}${gold ? `, ${gold} Gold` : ''})`, async ({ page }) => {
      await loadFixture(page, dealsSave(), TURN);
      const v = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat]; });
      if (kind === 'Alliance') v.diplomacy.upkeep_waivers = [[1, 2]];
      const proposal: PeaceProposal = { id: 3, from: 0, to: 1, proposer: 0, kind, created_turn: TURN - 2, respond_by: TURN - 1, relation_version: 0, ...(gold ? { gold: -gold } : {}) };
      const relation = { ...v.diplomacy.relations[0], state: kind === 'Alliance' ? 'Alliance' as const : 'Peace' as const, effective_turn: TURN, guarantee_until: TURN + 10 };
      const events: Event[] = [
        { type: 'ProposalAccepted', proposal, effective_turn: TURN },
        ...(gold ? [{ type: 'GoldGiven' as const, from: gold > 0 ? 1 : 0, to: gold > 0 ? 0 : 1, amount: Math.abs(gold) }] : []),
        kind === 'OpenBorders' ? { type: 'BordersOpened', a: 0, b: 1, effective_turn: TURN } : kind === 'Alliance' ? { type: 'TreatyActivated', relation } : { type: 'PeaceEstablished', relation },
      ];
      const report = { turn: TURN - 1, hash: '', events: [events], moments: [momentsForTurn(events, v.me, null, v)], alarms: [[]], lines: [formatEvents(events, contextFromViews(v, v))] };
      await page.evaluate((report) => (window as unknown as GameWindow).legatum.getState().set({ report, alarmSeen: [], reportOpen: false }), report);
      const title = `${kind === 'OpenBorders' ? 'Open Borders' : kind} with Switzerland`;
      await showMoment(page, title);
      const card = page.locator('.moment-card', { hasText: title });
      await expect(card.getByTestId('moment-treaty').locator('.medallion')).toHaveCount(2);
      if (gold) await expect(card.getByTestId('moment-treaty-gold')).toHaveText(gold > 0 ? '+40 Gold from Switzerland' : '−60 Gold to Switzerland');
      await page.mouse.move(4, size.height / 2);
      await page.waitForTimeout(700); // let the emblem's seal settle
      if (kind === 'Alliance') {
        await expect(card.getByTestId('moment-treaty-upkeep')).toHaveText('No upkeep for now');
        const body = await card.locator('.moment-body').evaluate((el) => [el.scrollHeight, el.clientHeight]);
        expect(body[0], 'nothing on the card is cut off').toBeLessThanOrEqual(body[1]);
      }
      await shot(page, size, name);
    });
  }
});
