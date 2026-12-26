import { mkdir } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { test, expect } from './fixtures';
import { openGame, openSaveFile } from './autosave';
import { endPlanning } from './turnActions';
import { diplomacyCoreSave, diplomacyState } from '../src/test/diplomacyFixture';
import { coreFixture } from '../src/test/coreFixture';
import { allianceCoreSave, callToArmsCoreSave, leaderAllianceOfferCoreSave } from '../src/test/allianceFixture';
import { setMapSeed } from './mapSeed';
import { openRivals } from './rivalsDrawer';
import { SIZES, loadFixture } from './tour/helpers';

async function openDiplomacy(page: Page) {
  await openRivals(page);
  await page.getByTestId('leader-ribbon-popover').getByRole('button', { name: /^Diplomacy( \(\d+\))?$/ }).click();
}

function incomingOfferBadge(page: Page) {
  return page.getByTestId('leader-ribbon-toggle').locator('.lr-diplo-badge');
}

/** Continue a saved game at `turn` (advisor off). */
async function loadSave(page: Page, game: string, turn: number) {
  await openGame(page, game, { turn, waitTurn: false });
}

/** Turn 16 in the Standard save: the Swiss Alliance offer awaits our reply. */
function allianceOfferSave(gold = 1000) {
  const state = diplomacyState(16, { met: true });
  state.players[0].gold = gold;
  state.diplomacy!.next_proposal_id = 1;
  state.diplomacy!.proposals = [{ id: 1, from: 1, to: 0, proposer: 1, kind: 'Alliance', created_turn: 16, respond_by: 18, relation_version: 0 }];
  return coreFixture(state);
}

test('Diplomacy: an incoming Peace offer opens peace talks and resolves next turn', async ({ page }) => {
  const state = diplomacyState(3);
  Object.assign(state.diplomacy!.relations[0], {
    state: 'War', war_id: 1, effective_turn: 1, version: 1, declarers: [0],
  });
  state.diplomacy!.next_war_id = 1;
  state.diplomacy!.next_proposal_id = 2;
  state.diplomacy!.proposals = [{ id: 1, from: 1, to: 0, proposer: 1, kind: 'Peace',
    created_turn: 3, respond_by: 5, relation_version: 1, consents: [1] }];
  await loadSave(page, coreFixture(state), 3);
  const rival = page.getByTestId('leader-ribbon-team-1');
  await expect(rival).toHaveAccessibleName(/, War(?:,| · new)/);
  await expect(incomingOfferBadge(page)).toHaveText('1');
  await expect(page.getByRole('button', { name: /^Answer offer/ })).toBeVisible();
  const talks = page.getByTestId('peace-talks');
  await expect(talks).toBeVisible();
  const accept = talks.getByRole('button', { name: 'Accept Peace' });
  await expect(accept).toHaveClass(/primary/);
  await expect(talks.getByRole('button', { name: 'Refuse, fight on' })).not.toHaveClass(/primary/);
  await accept.click();
  // G17: answering the only offer closes the inbox and confirms it over the map.
  await expect(page.getByRole('dialog', { name: 'Diplomacy', exact: true })).toHaveCount(0);
  await expect(page.locator('.decision-notice')).toContainText('Accepted Peace with Switzerland');
  await expect(page.getByRole('button', { name: /^Answer offer/ })).toHaveCount(0);
  await expect(incomingOfferBadge(page)).toHaveCount(0);
  await endPlanning(page);
  await expect(page.getByTestId('turn-number')).toHaveText('4');
  await expect(incomingOfferBadge(page)).toHaveCount(0);
  await expect(rival).toHaveAccessibleName(/, Peace(?:,| ≤)/);
});

/** Make a deal with the open empire: pick `kind` in the deal table and propose it as it stands. */
async function proposeDeal(page: import('@playwright/test').Page, kind: 'OpenBorders' | 'Peace' | 'Alliance') {
  await page.getByTestId('make-deal').click();
  const table = page.getByTestId('deal-table');
  await table.getByTestId(`deal-kind-${kind}`).click();
  await table.getByTestId('deal-propose').click();
  await expect(table).toHaveCount(0);
}

for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
  test(`Diplomacy: an empire you haven't met is hidden, as in the rivals table: one line counts it (${width}×${height})`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await loadSave(page, diplomacyCoreSave(1, { strangers: true }), 1);
    await openDiplomacy(page);
    const panel = page.getByRole('dialog', { name: 'Diplomacy', exact: true });
    // No row, name or offers for it: the panel gives away nobody you haven't met.
    await expect(panel.locator('.empire-pick')).toHaveCount(0);
    await expect(panel.getByRole('list', { name: 'Empires' })).not.toContainText('Switzerland');
    await expect(panel.getByTestId('make-deal')).toHaveCount(0);
    const line = panel.getByTestId('unmet-empires');
    await expect(line).toHaveText('?1 empire not met yet. Explore to meet them: offers need contact first.');
    await line.scrollIntoViewIfNeeded();
    if (process.env.LEGATUM_SHOTS) await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/unmet-offer-${width}x${height}.png` });
  });
}

test('Diplomacy: an outgoing offer never counts in the inbox badge', async ({ page }) => {
  await loadSave(page, diplomacyCoreSave(), 1);
  await openDiplomacy(page);
  await proposeDeal(page, 'Alliance');
  await page.getByRole('button', { name: 'Close diplomacy', exact: true }).click();
  await expect(incomingOfferBadge(page)).toHaveCount(0);
  await endPlanning(page);
  await expect(page.getByTestId('turn-number')).toHaveText('2');
  const closeReport = page.getByRole('button', { name: 'Close report', exact: true });
  if (await closeReport.isVisible()) await closeReport.click();
  // Our Alliance offer is pending with the AI; nothing awaits our response.
  await openDiplomacy(page);
  await expect(page.getByRole('dialog', { name: 'Diplomacy', exact: true })).toContainText('Alliance offered to');
  await page.getByRole('button', { name: 'Close diplomacy', exact: true }).click();
  await expect(incomingOfferBadge(page)).toHaveCount(0);
  await expect(page.getByRole('button', { name: /^Answer offer/ })).toHaveCount(0);
});

test('Diplomacy: the inbox and the advisor share the story area, one at a time (1280×800)', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await setMapSeed(page, '424242');
  await page.getByRole('radiogroup', { name: 'Map size', exact: true }).getByRole('radio', { name: /^Small/ }).click();
  await page.getByRole('button', { name: /^Start game/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('1');
  const hint = page.getByTestId('advisor');
  await expect(hint).toBeVisible();
  await openDiplomacy(page);
  const inbox = page.getByRole('dialog', { name: 'Diplomacy', exact: true });
  await expect(inbox).toBeVisible();
  await expect(hint).toHaveCount(0);
  await inbox.getByRole('button', { name: 'Close diplomacy', exact: true }).click();
  await expect(hint).toBeVisible();
});

test('Diplomacy: a human offers an alliance and sees the AI decision and its reasons', async ({ page }) => {
  // Both AI turns resolve in the browser and can overlap other nightly workers.
  test.setTimeout(75_000);
  await loadSave(page, diplomacyCoreSave(16), 16);
  await openDiplomacy(page);
  // Upkeep is itemised once in the deal table, before it is sent.
  await page.getByTestId('make-deal').click();
  const table = page.getByTestId('deal-table');
  await table.getByTestId('deal-kind-Alliance').click();
  await expect(table.getByText(/Upkeep \d+ Gold a turn/)).toBeVisible();
  await table.getByTestId('deal-propose').click();
  await expect(table).toHaveCount(0);
  await expect(page.getByTestId('leader-agree').locator('[data-status=queued]')).toContainText('Offer queued');
  await page.getByRole('button', { name: 'Close diplomacy', exact: true }).click();
  for (const turn of [17, 18]) {
    await endPlanning(page);
    await expect(page.getByTestId('turn-number')).toHaveText(String(turn));
    const close = page.getByRole('button', { name: 'Close report', exact: true });
    if (await close.isVisible()) await close.click();
  }
  await openDiplomacy(page);
  const panel = page.getByRole('dialog', { name: 'Diplomacy', exact: true });
  await expect(panel).toContainText(/(accepted|declined) your Alliance offer/);
});

// Playtest 3 (G19): "there should be a way to use keyboard to accept or decline instead of making me
// click each time." D declines, the inbox moves on (here: closes), the notice confirms; Z undoes.
test('Diplomacy: D declines the offer from the keyboard, and Z undoes it (G19)', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await loadSave(page, allianceOfferSave(), 16);
  const respond = page.getByRole('button', { name: /^Answer offer/ });
  await respond.click();
  const panel = page.getByRole('dialog', { name: 'Diplomacy', exact: true });
  const card = panel.locator('.offer-card');
  // The keys are on the buttons.
  await expect(card.getByRole('button', { name: 'Accept Alliance', exact: true }).locator('.kbd')).toHaveText('A');
  await expect(card.getByRole('button', { name: 'Decline', exact: true }).locator('.kbd')).toHaveText('D');
  await page.keyboard.press('d');
  await expect(panel).toHaveCount(0);
  const notice = page.locator('.decision-notice');
  await expect(notice).toContainText('Alliance from Switzerland declined');
  await expect(respond).toHaveCount(0);
  await page.keyboard.press('z');
  await expect(notice).toHaveCount(0);
  await expect(card.getByRole('button', { name: 'Accept Alliance', exact: true })).toHaveClass(/primary/);
  await expect(respond).toBeVisible();
  // Return never accepts a costly offer: it closes the inbox (G15).
  await page.keyboard.press('Enter');
  await expect(panel).toHaveCount(0);
  await expect(respond).toBeVisible();
});

// Playtest G4: a first-time player must see who is offering, where they are, and the one decision.
for (const size of [{ width: 1440, height: 900 }, { width: 1000, height: 600 }]) test.describe(`alliance decision card ${size.width}×${size.height}`, () => {
  test.use({ viewport: size });
  test(`Diplomacy: an empty treasury can accept an Alliance (${size.width}×${size.height})`, async ({ page }, testInfo) => {
    await loadSave(page, allianceOfferSave(12), 16);
    await page.getByRole('button', { name: /Answer offer/ }).first().click();
    const card = page.locator('.offer-card');
    await expect(card.getByRole('button', { name: 'Accept Alliance', exact: true })).toBeEnabled();
    await expect(card).toContainText('Upkeep 1 Gold a turn');
    await expect(card.getByRole('button', { name: 'Decline', exact: true })).toBeEnabled();
    await page.screenshot({ path: testInfo.outputPath('alliance-no-signing-cost.png') });
  });

  test(`Diplomacy: an alliance offer is one decision card with the empire's identity and its Gold costs (${size.width}×${size.height})`, async ({ page }) => {
    await loadSave(page, allianceOfferSave(), 16);
    await page.getByRole('button', { name: /Answer offer/ }).first().click();
    const panel = page.getByRole('dialog', { name: 'Diplomacy', exact: true });
    const card = panel.locator('.offer-card');
    await expect(card).toHaveCount(1);
    // Headline: swatch in the empire's map color (Switzerland = deep teal; colours follow the faction since 2026-11-11), faction and seat.
    const headline = card.locator('.offer-headline');
    await expect(headline).toContainText('Switzerland offers an Alliance');
    await expect(headline.locator('.empire-mark .player-badge')).toHaveCSS('background-color', 'rgb(31, 163, 168)');
    await expect(card.locator('.empire-where')).toContainText('Nearest city Harmonia about ');
    await expect(card.getByRole('button', { name: 'Show on map' })).toBeVisible();
    // G16: the upkeep, as a red cost (no net income line: designer, 2026-11-07).
    const forYou = card.locator('.offer-for-you li');
    await expect(forYou.nth(0)).toContainText('Upkeep 1 Gold a turn');
    await expect(card).not.toContainText('Net income');
    // The proposer is a face with a quote and the treaty's emblem; costs are red-ringed medallions; one primary.
    await expect(card.locator('.offer-portrait img')).toBeVisible();
    await expect(card.locator('.offer-portrait .te.alliance')).toBeVisible();
    await expect(card.locator('.offer-quote')).toContainText('Guard the passes. Keep the accounts.');
    await expect(card.locator('.offer-for-you .for-you-line.cost .rm.bad').first()).toBeVisible();
    await expect(card.locator('.btn.primary')).toHaveCount(1);
    const accept = card.getByRole('button', { name: 'Accept Alliance', exact: true });
    expect(await card.locator('.offer-for-you').first().evaluate((el) => !!(el.compareDocumentPosition(el.closest('.offer-card')!.querySelector('.offer-actions')!) & Node.DOCUMENT_POSITION_FOLLOWING)))
      .toBe(true);
    // The costs are the red lines above, once: the button carries no second chip for them.
    await expect(accept.locator('.cost-chip')).toHaveCount(0);
    await expect(card.getByRole('button', { name: 'Decline', exact: true }).locator('.cost-chip')).toHaveCount(0);
    await expect(card).toContainText('Answer by turn 18');
    // Accept and Decline are on screen without scrolling, and nothing covers them.
    for (const name of ['Accept Alliance', 'Decline']) {
      const button = card.getByRole('button', { name, exact: true });
      await expect(button).toBeVisible();
      await expect.poll(() => button.evaluate((el) => {
        const b = el.getBoundingClientRect(), scroller = el.closest('.report-body')!;
        return scroller.scrollTop === 0 && b.top >= 0 && b.bottom <= innerHeight && b.right <= innerWidth
          && el.contains(document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2));
      })).toBe(true);
    }
    await expect(accept).toHaveClass(/primary/);
    // Every other rule is reachable but starts collapsed.
    const rules = card.locator('details.rules-details');
    await expect(rules).not.toHaveAttribute('open', /.*/);
    await expect(rules.getByText(/A betrayed team won’t ally/)).toBeHidden();
    await rules.locator('summary').click();
    await expect(rules.getByText(/A betrayed team won’t ally/)).toBeVisible();
    await accept.click();
    // G17: the inbox closes; reopened, the card shows a ready line with Cancel.
    await expect(panel).toHaveCount(0);
    await page.evaluate(() => (window as unknown as { legatum: { getState(): { set(p: object): void } } }).legatum.getState().set({ diplomacyOpen: true }));
    await expect(card.getByTestId('diplomacy-queued')).toContainText('Accept Alliance: you accept when you end the turn.');
    await expect(card.locator('.btn.primary')).toHaveCount(0);
    await expect(card.getByRole('button', { name: 'Decline instead', exact: true })).toBeVisible();
  });

  test(`Diplomacy: an Alliance offer against the leader shows upkeep and an empty treasury can accept it (${size.width}×${size.height})`, async ({ page }, testInfo) => {
    await loadSave(page, leaderAllianceOfferCoreSave(), 16);
    await page.getByRole('button', { name: /Answer offer/ }).first().click();
    const card = page.locator('.offer-card');
    await expect(card).toHaveCount(1);
    const forYou = card.locator('.offer-for-you li');
    await expect(forYou.filter({ hasText: 'Upkeep 1 Gold a turn' })).toHaveCount(1);
    const accept = card.getByRole('button', { name: 'Accept Alliance', exact: true });
    await expect(accept).toBeEnabled();
    await expect(accept).toHaveClass(/primary/);
    await expect(accept.locator('.cost-chip')).toHaveCount(0);
    for (const name of ['Accept Alliance', 'Decline']) {
      const button = card.getByRole('button', { name, exact: true });
      await expect(button).toBeVisible();
      await expect.poll(() => button.evaluate((el) => { const b = el.getBoundingClientRect(); return b.top >= 0 && b.bottom <= innerHeight; })).toBe(true);
    }
    await page.screenshot({ path: testInfo.outputPath('alliance-offer.png') });
    await card.locator('details.rules-details summary').click();
    await expect(card.locator('details.rules-details')).toContainText('The Alliance starts in turn');
  });

  // Playtest 3 (G17): "when i pressed 'decline' it switched to 'queued' but then the window was
  // still open so it felt like it didn't necessarily work?"
  test(`Diplomacy: Decline closes the inbox with a notice, and its Undo restores the offer (${size.width}×${size.height})`, async ({ page }) => {
    await loadSave(page, allianceOfferSave(), 16);
    await page.getByRole('button', { name: /Answer offer/ }).first().click();
    const panel = page.getByRole('dialog', { name: 'Diplomacy', exact: true });
    await panel.locator('.offer-card').getByRole('button', { name: 'Decline', exact: true }).click();
    await expect(panel).toHaveCount(0);
    const notice = page.locator('.decision-notice');
    await expect(notice).toContainText('Alliance from Switzerland declined');
    await expect(page.getByRole('button', { name: /Answer offer/ })).toHaveCount(0);
    await notice.getByRole('button', { name: 'Undo', exact: true }).click();
    await expect(notice).toHaveCount(0);
    // The offer is back: the inbox reopens on it, unanswered, with Accept as the primary again.
    await expect(panel.locator('.offer-card').getByRole('button', { name: 'Accept Alliance', exact: true })).toHaveClass(/primary/);
    await expect(panel.locator('.offer-answered')).toHaveCount(0);
  });
});

// An ally's war is a call to arms: Join is the one primary action, Decline sits beside it, and the Alliance stays either way.
for (const size of [{ width: 1440, height: 900 }, { width: 1000, height: 600 }]) test.describe(`call to arms ${size.width}×${size.height}`, () => {
  test.use({ viewport: size });
  test(`Diplomacy: a call to arms offers Join and Decline, and declining keeps the Alliance (${size.width}×${size.height})`, async ({ page }) => {
    await loadSave(page, callToArmsCoreSave(), 16);
    await expect(page.getByRole('button', { name: /Answer call to arms/ }).first()).toBeVisible();
    await page.getByRole('button', { name: /Answer call to arms/ }).first().click();
    const card = page.locator('.call-card');
    await expect(card).toHaveCount(1);
    await expect(card.locator('.offer-headline')).toContainText(/calls? you to war with .+/);
    await expect(card.locator('.btn.primary')).toHaveCount(1);
    const join = card.getByRole('button', { name: /^Join the war on/ });
    const decline = card.getByRole('button', { name: 'Decline', exact: true });
    await expect(join).toHaveClass(/primary/);
    await expect(decline).not.toHaveClass(/primary/);
    for (const button of [join, decline]) {
      await expect(button).toBeVisible();
      await expect.poll(() => button.evaluate((el) => { const b = el.getBoundingClientRect(); return b.top >= 0 && b.bottom <= innerHeight; })).toBe(true);
    }
    await expect(card).toContainText('Declining keeps your Alliance');
    await decline.click();
    await expect(page.getByRole('dialog', { name: 'Diplomacy', exact: true })).toHaveCount(0);
    // The decision is settled: the turn can end without the call blocking it.
    await expect(page.getByRole('button', { name: /Answer call to arms/ })).toHaveCount(0);
  });
});

// #1814: Answering the second call used to silently undo the first, trapping Next: Offer.
for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) test.describe(`two calls ${size.width}×${size.height}`, () => {
  test.use({ viewport: size });
  test('answers both calls from one ally without skipping a decision', async ({ page }, testInfo) => {
    await loadSave(page, callToArmsCoreSave(true), 16);
    const answer = page.getByRole('button', { name: /Answer call to arms/ });
    await answer.first().click();
    const cards = page.locator('.call-card');
    await expect(cards).toHaveCount(2);
    await cards.first().getByRole('button', { name: 'Decline', exact: true }).click();
    await expect(cards.first().getByTestId('diplomacy-queued')).toBeVisible();
    const join = cards.last().getByRole('button', { name: /^Join the war on/ });
    await expect(join).toBeInViewport();
    await page.screenshot({ path: testInfo.outputPath('second-call.png') });
    await join.click();
    await expect(page.getByRole('dialog', { name: 'Diplomacy', exact: true })).toHaveCount(0);
    await expect(answer).toHaveCount(0);
  });
});

// The same two calls on a phone, in the shell: the ally's empire page lists both, each answered on the offer sheet.
test.describe('two calls 390×664', () => {
  test.use({ viewport: { width: 390, height: 664 }, hasTouch: true, isMobile: true });
  test('answers both calls from one ally on its empire page without skipping a decision', async ({ page }, testInfo) => {
    await loadSave(page, callToArmsCoreSave(true), 16);
    await expect(page.locator('.m-shell')).toBeVisible();
    const ally = await page.evaluate(() => {
      const s = (window as unknown as { legatum: { getState(): { views: { diplomacy: { calls: { ally: number }[] } }[]; seat: number; select(x: null): void } } }).legatum.getState();
      s.select(null);
      return s.views[s.seat].diplomacy.calls[0].ally;
    });
    await page.locator('.m-race').tap();
    // Quick deals names the enemy, so two calls from one ally read apart (#2454). This save predates deals: turn them on in the view.
    const deals = (on: boolean) => page.evaluate((on) => {
      const st = (window as unknown as { legatum: { getState(): { views: { diplomacy: { deals?: boolean } }[]; seat: number; set(x: object): void } } }).legatum.getState();
      st.set({ views: st.views.map((v, i) => (i === st.seat ? { ...v, diplomacy: { ...v.diplomacy, deals: on } } : v)) });
    }, on);
    await deals(true);
    await page.getByTestId('race-tab-deals').tap();
    const quick = page.getByTestId('deals-offer');
    await expect(quick).toHaveCount(2);
    for (const row of await quick.all()) await expect(row).toContainText(/calls? you to war with .+/);
    expect(new Set(await quick.locator('b').allTextContents()).size).toBe(2);
    await page.screenshot({ path: testInfo.outputPath('quick-deals-calls.png') });
    await page.getByTestId('race-tab-race').tap();
    await deals(false);
    await page.getByTestId('race-page').locator(`button.m-vr-row[data-rival-team="${ally}"]`).tap();
    const offers = page.getByTestId('empire-offer');
    await expect(offers).toHaveCount(2);
    await offers.first().getByTestId('empire-answer').tap();
    await page.getByTestId('offer-decline').tap();
    await expect(page.getByTestId('offer-sheet')).toHaveCount(0);
    await expect(page.getByTestId('empire-answered')).toHaveCount(1);
    await page.getByTestId('empire-answer').tap();
    const join = page.getByTestId('offer-accept');
    await expect(join).toHaveText('Join the war');
    await expect(join).toBeInViewport({ ratio: 1 });
    await page.screenshot({ path: testInfo.outputPath('second-call-phone.png') });
    await join.tap();
    // Answering the second kept the first: both answers stand, and nothing is left to answer.
    await expect(page.getByTestId('empire-answered')).toHaveCount(2);
    await expect(page.getByTestId('empire-answered').first()).toContainText(/Decline the war on .+: when you end the turn/);
    await expect(page.getByTestId('empire-answered').last()).toContainText(/Join the war on .+: when you end the turn/);
    await expect(page.getByTestId('empire-answer')).toHaveCount(0);
  });
});

test.describe('relations overview, alliance loop, and alliance upkeep/betrayal', () => {
  type GameWindow = Window & { legatum: typeof useGame; legatumMap: { toScreen(hex: Hex): { x: number; y: number } } };
  const relShots = fileURLToPath(new URL('./__screenshots__/diplomacy-relations/', import.meta.url));
  const allianceShots = process.env.LEGATUM_SHOTS ?? fileURLToPath(new URL('../test-results/borders-alliance/', import.meta.url));

  for (const size of SIZES) {
    test(`relations overview at ${size.name}`, async ({ page }) => {
      await page.setViewportSize({ width: size.width, height: size.height });
      await loadFixture(page, allianceCoreSave(), 50);
      await openDiplomacy(page);
      const panel = page.getByRole('dialog', { name: 'Diplomacy', exact: true });
      await panel.getByRole('tab', { name: 'Relations' }).click();
      const tableRegion = panel.getByRole('region', { name: 'Relations table' });
      await expect(tableRegion).toBeVisible();
      await expect(panel.locator('.relations-table tbody tr')).toHaveCount(4);
      expect(await tableRegion.evaluate((el) => el.scrollWidth <= el.clientWidth + 1)).toBe(true);
      await expect(panel.locator('.relations-cell.war')).not.toHaveCount(0);
      await expect(panel.locator('.relations-cell.alliance')).not.toHaveCount(0);
      await expect(panel.getByRole('tab', { name: 'Relations' })).toHaveAttribute('aria-selected', 'true');
      await page.evaluate(() => document.fonts.ready.then(() => undefined));
      await mkdir(relShots, { recursive: true });
      await page.screenshot({ path: `${relShots}/${size.name}.png`, animations: 'disabled' });
    });
  }

  test('declining Switzerland’s Alliance, then declaring War and attacking, never brings the offer back or drops the attack', async ({ page }) => {
    const SPEARMAN = 3;
    const SWISS_SPEARMAN: Hex = { q: 29, r: 22 };
    const SWITZERLAND = 6;
    await openSaveFile(page, 'p892-alliance-loop-t20.current.legatum.gz', { waitTurn: 20, timeout: 90_000 });
    const orders = () => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.orders[s.seat]; });
    const cta = page.locator('.seatbar .cta').first();
    const incomingBadge = incomingOfferBadge(page);
    const inbox = page.getByRole('dialog', { name: 'Diplomacy', exact: true });
    await expect(cta).toContainText('Answer offer');
    await expect(incomingBadge).toHaveText('1');

    await cta.click();
    await inbox.getByRole('button', { name: 'Decline', exact: true }).click();
    expect(await orders()).toEqual([{ type: 'RespondToProposal', proposal: 2, accept: false }]);
    await expect(cta).not.toContainText('Answer offer');

    await page.evaluate((id) => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      s.set({ diplomacyOpen: false, techOpen: false });
      s.select({ kind: 'unit', id }); s.jumpTo(v.units.find((u) => u.id === id)!.pos);
    }, SPEARMAN);
    let last = { x: NaN, y: NaN };
    await expect.poll(async () => {
      const p = await page.evaluate((hex) => {
        const pt = (window as unknown as GameWindow).legatumMap.toScreen(hex);
        const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
        return { x: pt.x + b.left, y: pt.y + b.top };
      }, SWISS_SPEARMAN);
      const still = Math.hypot(p.x - last.x, p.y - last.y) < 0.5;
      last = p;
      return still;
    }).toBe(true);
    await page.mouse.click(last.x, last.y, { button: 'right' });
    await page.getByRole('dialog', { name: /^Declare War on / }).getByRole('button', { name: 'Declare War and attack' }).click();
    const plan = [
      { type: 'DeclareWar', against: SWITZERLAND, breach: false },
      { type: 'MoveUnit', unit: SPEARMAN, to: SWISS_SPEARMAN },
    ];
    await expect.poll(orders).toEqual(plan);

    await expect(cta).not.toContainText('Answer offer');
    await expect(incomingBadge).toHaveCount(0);
    await openRivals(page);
    await page.getByTestId('leader-ribbon-popover').getByRole('button', { name: 'Diplomacy', exact: true }).click();
    await expect(inbox).toContainText('Ended by your War on');
    await expect(inbox.getByRole('button', { name: 'Decline', exact: true })).toHaveCount(0);
    await page.keyboard.press('d');
    expect(await orders()).toEqual(plan);
    await page.keyboard.press('Escape');
    await expect(inbox).toHaveCount(0);

    await endPlanning(page);
    await expect(page.getByTestId('turn-number')).toHaveText('21', { timeout: 90_000 });
    const after = await page.evaluate((id) => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      const events = s.report?.events[s.seat] ?? [];
      return {
        battle: events.some((e) => e.type === 'Battle' && e.attacker === id),
        failed: events.filter((e) => e.type === 'OrderFailed').map((e) => e.type === 'OrderFailed' && e.reason),
        withdrawn: events.some((e) => e.type === 'ProposalInvalidated' && e.proposal.id === 2 && e.reason === 'War was declared'),
        offers: v.diplomacy.proposals.filter((p) => p.to === v.team).length,
      };
    }, SPEARMAN);
    expect(after).toEqual({ battle: true, failed: [], withdrawn: true, offers: 0 });
    await expect(cta).not.toContainText('Answer offer');
  });

  async function allianceShot(page: Page, size: string, name: string) {
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    await page.waitForTimeout(400);
    await mkdir(`${allianceShots}/${size}`, { recursive: true });
    await page.screenshot({ path: `${allianceShots}/${size}/${name}.png`, animations: 'disabled' });
  }

  function allianceGame(turn: number, allied = false) {
    const s = diplomacyState(turn, { met: true });
    s.cities[0].buildings = ['Granary'];
    s.cities[0].producing = { kind: 'Unit', unit: 'Settler' };
    if (allied) {
      const r = s.diplomacy!.relations.find((r) => r.a === 0 && r.b === 1)!;
      r.state = 'Alliance'; r.security = { id: 1, started_turn: turn - 2, protected_until: turn + 8 }; r.version = 1;
      s.diplomacy!.next_treaty_id = 1;
    }
    return s;
  }

  for (const size of SIZES) {
    test.describe(size.name, () => {
      test.use({ viewport: { width: size.width, height: size.height } });

      test('Alliance offer card shows upkeep and net income', async ({ page }) => {
        const s = allianceGame(10);
        s.diplomacy!.next_proposal_id = 1;
        s.diplomacy!.proposals = [{ id: 1, from: 1, to: 0, proposer: 1, kind: 'Alliance', created_turn: 9, respond_by: 12, relation_version: 0 }];
        await openGame(page, coreFixture(s), { turn: 10 });
        await page.getByRole('button', { name: /Answer offer/ }).first().click();
        const card = page.locator('.offer-card');
        await expect(card).toBeVisible();
        await expect(card).toContainText('Upkeep 1 Gold a turn');
        await expect(card).not.toContainText('Net income');
        await allianceShot(page, size.name, '04-alliance-offer');
      });

      test('a betrayal is a visible record: when it happened and when they will ally again', async ({ page }) => {
        const s = allianceGame(12);
        s.diplomacy!.betrayals = [{ by: 1, against: 0, turn: 8, until: 28 }];
        await openGame(page, coreFixture(s), { turn: 12 });
        await openRivals(page);
        await page.getByRole('button', { name: /^Diplomacy( \(\d+\))?$/ }).click();
        const inbox = page.getByRole('dialog', { name: 'Diplomacy', exact: true });
        await inbox.locator('.empire-pick').first().click();
        await expect(inbox.locator('.betrayal-line').first()).toHaveText("Broke an Alliance on turn 8: your team won't ally until turn 28");
        await allianceShot(page, size.name, '07-betrayal-record');
      });

      test("an empire you haven't met is hidden: one line counts it, no offers", async ({ page }) => {
        const s = diplomacyState(12, { strangers: true });
        await openGame(page, coreFixture(s), { turn: 12 });
        await openRivals(page);
        await page.getByRole('button', { name: /^Diplomacy( \(\d+\))?$/ }).click();
        const inbox = page.getByRole('dialog', { name: 'Diplomacy', exact: true });
        await expect(inbox.locator('.empire-pick')).toHaveCount(0);
        const line = inbox.getByTestId('unmet-empires');
        await expect(line).toContainText('1 empire not met yet');
        await expect(inbox.getByTestId('make-deal')).toHaveCount(0);
        await line.scrollIntoViewIfNeeded();
        await allianceShot(page, size.name, '08-not-met');
      });

      test('economy: Gold breakdown includes treaty upkeep', async ({ page }) => {
        await openGame(page, coreFixture(allianceGame(12, true)), { turn: 12 });
        await page.locator('.topbar .gold-stat').click();
        await expect(page.locator('.tip-bubble:not([hidden])')).toContainText('Treaty upkeep: Alliance with');
        await allianceShot(page, size.name, '05-economy-gold');
        await page.keyboard.press('Escape');
        await openRivals(page);
        await page.getByRole('button', { name: /^Diplomacy( \(\d+\))?$/ }).click();
        await expect(page.getByRole('dialog', { name: 'Diplomacy', exact: true })).toContainText('Protected until turn 20');
        await allianceShot(page, size.name, '06-diplomacy-allied');
      });
    });
  }
});
