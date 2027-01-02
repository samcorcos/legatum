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
import { connectForTrade } from '../src/test/fixtureEngine';
import { allianceCoreSave, callToArmsCoreSave, leaderAllianceOfferCoreSave } from '../src/test/allianceFixture';
import { setMapSeed } from './mapSeed';
import { SIZES, loadFixture } from './tour/helpers';
import { closePanel, openDiplomacy, panel } from './sections';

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
  const accept = talks.getByRole('button', { name: 'Accept' });
  await expect(accept).toHaveClass(/primary/);
  await expect(talks.getByRole('button', { name: 'Decline' })).not.toHaveClass(/primary/);
  await accept.click();
  // G17: answering the only offer closes the inbox and confirms it over the map.
  await expect(panel(page)).toBeHidden();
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
  const treaty = table.getByTestId(`deal-kind-${kind}`);
  if (await treaty.getAttribute('aria-pressed') !== 'true') await treaty.click();
  await table.getByTestId('deal-propose').click();
  await expect(table).toHaveCount(0);
}

for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
  test(`Diplomacy: an empire you haven't met is hidden, as in the rivals table (${width}×${height})`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await loadSave(page, diplomacyCoreSave(1, { strangers: true }), 1);
    await openDiplomacy(page);
    // No row, name or offers for it: the panel gives away nobody you haven't met.
    await expect(panel(page).getByTestId('met-empire')).toHaveCount(0);
    await expect(panel(page)).not.toContainText('Switzerland');
    await expect(panel(page).getByTestId('make-deal')).toHaveCount(0);
    await expect(panel(page).getByText('No empires met yet. Explore the map to meet them.')).toBeInViewport({ ratio: 1 });
    if (process.env.LEGATUM_SHOTS) await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/unmet-offer-${width}x${height}.png` });
  });
}

test('Diplomacy: an outgoing offer never counts in the inbox badge', async ({ page }) => {
  await loadSave(page, diplomacyCoreSave(), 1);
  await openDiplomacy(page, 1);
  await proposeDeal(page, 'Alliance');
  await closePanel(page);
  await expect(incomingOfferBadge(page)).toHaveCount(0);
  await endPlanning(page);
  await expect(page.getByTestId('turn-number')).toHaveText('2');
  const closeReport = page.getByRole('button', { name: 'Close report', exact: true });
  if (await closeReport.isVisible()) await closeReport.click();
  // Our Alliance offer is pending with the AI; nothing awaits our response.
  await openDiplomacy(page);
  await expect(panel(page)).toContainText('Alliance offered to');
  await closePanel(page);
  await expect(incomingOfferBadge(page)).toHaveCount(0);
  await expect(page.getByRole('button', { name: /^Answer offer/ })).toHaveCount(0);
});

test('Diplomacy: the advisor never stands over the panel (1280×800)', async ({ page }) => {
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
  // The advisor stays, clear of the panel, and is there when it closes.
  await expect.poll(async () => {
    const card = await hint.boundingBox(), side = (await panel(page).boundingBox())!;
    return !card || card.x + card.width <= side.x;
  }).toBe(true);
  await closePanel(page);
  await expect(hint).toBeVisible();
});

test('Diplomacy: a human offers an alliance and sees the AI decision and its reasons', async ({ page }) => {
  // Both AI turns resolve in the browser and can overlap other nightly workers.
  test.setTimeout(75_000);
  await loadSave(page, diplomacyCoreSave(16), 16);
  await openDiplomacy(page, 1);
  // Upkeep is itemised once in the deal table, before it is sent.
  await page.getByTestId('make-deal').click();
  const table = page.getByTestId('deal-table');
  await table.getByTestId('deal-kind-Alliance').click();
  // gate-allow: the upkeep's words, not the removed '+ Gold a turn' button
  await expect(table.getByTestId('deal-you-give')).toContainText(/Alliance \d+ Gold a turn/);
  await table.getByTestId('deal-propose').click();
  await expect(table).toHaveCount(0);
  await expect(page.getByTestId('leader-agree').locator('[data-status=queued]')).toContainText('Offer queued');
  await closePanel(page);
  for (const turn of [17, 18]) {
    await endPlanning(page);
    await expect(page.getByTestId('turn-number')).toHaveText(String(turn));
    const close = page.getByRole('button', { name: 'Close report', exact: true });
    if (await close.isVisible()) await close.click();
  }
  await openDiplomacy(page);
  await expect(panel(page)).toContainText(/(accepted|declined) your Alliance offer/);
});

// The button that removes the Alliance narrows its row: the note beside its name still shows whole (#4804).
for (const [width, height] of [[1440, 900], [1000, 600]] as const) test(`Diplomacy: an Alliance offer being written shows its waived upkeep whole (${width}×${height})`, async ({ page }, testInfo) => {
  await page.setViewportSize({ width, height });
  // Only an empire you can also trade with lets you take the Alliance off the table again.
  const state = diplomacyState(16, { met: true });
  state.setup.deals = true;
  connectForTrade(state);
  await loadSave(page, coreFixture(state), 16);
  await page.waitForFunction(() => !!(window as unknown as { legatum: typeof useGame }).legatum.getState().views);
  await page.evaluate(() => {
    const store = (window as unknown as { legatum: typeof useGame }).legatum, s = store.getState(), v = s.views![s.seat]!;
    s.set({ views: s.views!.map((x) => (x === v ? { ...v, diplomacy: { ...v.diplomacy, upkeep_waivers: [[1, 2]] } } : x)) });
  });
  await openDiplomacy(page, 1);
  await page.getByTestId('make-deal').click();
  const table = page.getByTestId('deal-table'), give = table.getByTestId('deal-you-give');
  await expect(table.getByTestId('deal-kind-Alliance')).toHaveAttribute('aria-pressed', 'true');
  await expect(give.getByRole('button', { name: /^Remove Alliance/ })).toBeVisible();
  const note = give.getByText('No upkeep for now');
  await expect(note).toBeVisible();
  await page.screenshot({ path: testInfo.outputPath('waived-offer.png') });
  expect(await note.evaluate((el) => el.getBoundingClientRect().right <= el.closest('.nt-what')!.getBoundingClientRect().right), 'the note fits its row').toBe(true);
});

// Playtest 3 (G19): "there should be a way to use keyboard to accept or decline instead of making me
// click each time." D declines, the inbox moves on (here: closes), the notice confirms; Z undoes.
test('Diplomacy: D declines the offer from the keyboard, and Z undoes it (G19)', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await loadSave(page, allianceOfferSave(), 16);
  const respond = page.getByRole('button', { name: /^Answer offer/ });
  await respond.click();
  const card = page.getByTestId('answer-table');
  // The keys are on the buttons.
  await expect(card.getByTestId('answer-accept').locator('.kbd')).toHaveText('A');
  await expect(card.getByTestId('answer-decline').locator('.kbd')).toHaveText('D');
  await expect(card.getByTestId('answer-decline')).toBeEnabled();
  await page.keyboard.press('d');
  await expect(card).toHaveCount(0);
  const notice = page.locator('.decision-notice');
  await expect(notice).toContainText('Alliance from Switzerland declined');
  await expect(respond).toHaveCount(0);
  await page.keyboard.press('z');
  await expect(notice).toHaveCount(0);
  await expect(card.getByTestId('answer-accept')).toHaveClass(/primary/);
  // Return never accepts a costly offer: it decides later (G15).
  await expect(card.getByRole('button', { name: 'Decide later' })).toBeEnabled();
  await page.keyboard.press('Enter');
  await expect(card).toHaveCount(0);
  await expect(respond).toBeVisible();
});

// Playtest G4: a first-time player must see who is offering, where they are, and the one decision.
for (const size of [{ width: 1440, height: 900 }, { width: 1000, height: 600 }]) test.describe(`alliance decision card ${size.width}×${size.height}`, () => {
  test.use({ viewport: size });
  test(`Diplomacy: an empty treasury can accept an Alliance (${size.width}×${size.height})`, async ({ page }, testInfo) => {
    await loadSave(page, allianceOfferSave(12), 16);
    await page.getByRole('button', { name: /Answer offer/ }).first().click();
    const card = page.getByTestId('answer-table');
    await expect(card.getByTestId('answer-accept')).toBeEnabled();
    await expect(card).toContainText('Upkeep 1 Gold a turn');
    await expect(card.getByTestId('answer-decline')).toBeEnabled();
    await page.screenshot({ path: testInfo.outputPath('alliance-no-signing-cost.png') });
  });

  test(`Diplomacy: an Alliance offer opens on its own card: who, what each side gives, its costs, and the answers (${size.width}×${size.height})`, async ({ page }) => {
    await loadSave(page, allianceOfferSave(), 16);
    await page.getByRole('button', { name: /Answer offer/ }).first().click();
    const card = page.getByTestId('answer-table');
    await expect(page.locator('.nt h1')).toHaveText('Switzerland offers an Alliance');
    await expect(page.getByTestId('peace-talks')).toContainText('Nearest city Harmonia about ');
    // G16: the upkeep, as a red cost (no net income line: designer, 2026-11-07).
    await expect(card.getByTestId('deal-you-give')).toContainText('Alliance 1 Gold a turn');
    await expect(card).not.toContainText('Net income');
    await expect(page.locator('.nt-portrait img')).toHaveCount(2);
    await expect(card.locator('.btn.primary')).toHaveCount(1);
    await expect(card).toContainText('Answer by turn 18');
    // Every answer is on screen without scrolling, and nothing covers it.
    const answers = ['answer-accept', 'answer-decline', 'answer-later'];
    const uncovered = async (id: string) => expect.poll(() => card.getByTestId(id).evaluate((el) => {
      const b = el.getBoundingClientRect();
      return b.top >= 0 && b.bottom <= innerHeight && b.right <= innerWidth && el.contains(document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2));
    })).toBe(true);
    for (const id of answers) await uncovered(id);
    await card.getByTestId('answer-accept').click();
    // G17: it closes; in Diplomacy the offer's row is a ready line with Cancel.
    await expect(card).toHaveCount(0);
    const row = (await openDiplomacy(page)).getByTestId('answer-row');
    await expect(row.getByTestId('diplomacy-queued')).toContainText('Accept Alliance: when you end the turn.');
    await row.getByRole('button', { name: 'Cancel' }).click();
    await expect(row.getByTestId('answer-open')).toHaveClass(/primary/);
  });

  test(`Diplomacy: an Alliance offer against the leader says its upkeep is waived, and an empty treasury can accept it (${size.width}×${size.height})`, async ({ page }, testInfo) => {
    await loadSave(page, leaderAllianceOfferCoreSave(), 16);
    await page.getByRole('button', { name: /Answer offer/ }).first().click();
    const card = page.getByTestId('answer-table');
    await expect(card.getByTestId('deal-you-give').getByText('No upkeep for now')).toBeVisible();
    const accept = card.getByTestId('answer-accept');
    await expect(accept).toBeEnabled();
    await expect(accept).toHaveClass(/primary/);
    for (const button of [accept, card.getByTestId('answer-decline')]) await expect(button).toBeInViewport({ ratio: 1 });
    await page.screenshot({ path: testInfo.outputPath('alliance-offer.png') });
  });

  // Playtest 3 (G17): "when i pressed 'decline' it switched to 'queued' but then the window was
  // still open so it felt like it didn't necessarily work?"
  test(`Diplomacy: Decline closes the offer with a notice, and its Undo opens it again (${size.width}×${size.height})`, async ({ page }) => {
    await loadSave(page, allianceOfferSave(), 16);
    await page.getByRole('button', { name: /Answer offer/ }).first().click();
    const card = page.getByTestId('answer-table');
    await card.getByTestId('answer-decline').click();
    await expect(card).toHaveCount(0);
    const notice = page.locator('.decision-notice');
    await expect(notice).toContainText('Alliance from Switzerland declined');
    await expect(page.getByRole('button', { name: /Answer offer/ })).toHaveCount(0);
    await notice.getByRole('button', { name: 'Undo', exact: true }).click();
    await expect(notice).toHaveCount(0);
    // The offer is back, unanswered, with Accept as the primary again.
    await expect(card.getByTestId('answer-accept')).toHaveClass(/primary/);
  });
});

// An ally's war is a call to arms: Join is the one primary action, Decline sits beside it, and the Alliance stays either way.
for (const size of [{ width: 1440, height: 900 }, { width: 1000, height: 600 }]) test.describe(`call to arms ${size.width}×${size.height}`, () => {
  test.use({ viewport: size });
  test(`Diplomacy: a call to arms offers Join and Decline, and declining keeps the Alliance (${size.width}×${size.height})`, async ({ page }) => {
    await loadSave(page, callToArmsCoreSave(), 16);
    await expect(page.getByRole('button', { name: /Answer call to arms/ }).first()).toBeVisible();
    await page.getByRole('button', { name: /Answer call to arms/ }).first().click();
    const card = page.getByTestId('answer-call');
    await expect(page.locator('.nt h1')).toContainText(/calls? you to war with .+/);
    await expect(card.locator('.btn.primary')).toHaveCount(1);
    const join = card.getByTestId('answer-accept'), decline = card.getByTestId('answer-decline');
    await expect(join).toHaveText(/^Join .+ war/);
    await expect(join).toHaveClass(/primary/);
    await expect(decline).not.toHaveClass(/primary/);
    for (const button of [join, decline]) {
      await expect(button).toBeVisible();
      await expect.poll(() => button.evaluate((el) => { const b = el.getBoundingClientRect(); return b.top >= 0 && b.bottom <= innerHeight; })).toBe(true);
    }
    await expect(card).toContainText('Declining keeps your Alliance');
    await decline.click();
    await expect(card).toHaveCount(0);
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
    // Answering the first opens the second, and keeps the first answer.
    const card = page.getByTestId('answer-call'), headline = page.locator('.nt h1');
    const first = await headline.textContent();
    // A double click answers only the call it was meant for: the second opens under the pointer and is left alone.
    await card.getByTestId('answer-decline').dblclick();
    await expect(headline).not.toHaveText(first!);
    const replies = () => page.evaluate(() => {
      const s = (window as unknown as { legatum: { getState(): { orders: { type: string }[][]; seat: number } } }).legatum.getState();
      return s.orders[s.seat].filter((o) => o.type === 'RespondToProposal').length;
    });
    await page.waitForTimeout(450);
    expect(await replies()).toBe(1);
    const join = card.getByTestId('answer-accept');
    await expect(join).toBeInViewport();
    await page.screenshot({ path: testInfo.outputPath('second-call.png') });
    await join.click();
    await expect(card).toHaveCount(0);
    await expect(answer).toHaveCount(0);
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
      // Empires list shows third-party Wars/Alliances inline on each empire row.
      await expect(panel(page).getByTestId('empire-third-party-ties').first()).toBeVisible();
      await page.evaluate(() => document.fonts.ready.then(() => undefined));
      if (process.env.LEGATUM_SHOTS) {
        await mkdir(process.env.LEGATUM_SHOTS, { recursive: true });
        await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/${size.name}-empires.png`, animations: 'disabled' });
      }
      // Opening Byzantium's page shows its third-party Alliances.
      await panel(page).locator('[data-testid="met-empire"][data-team="2"]').click();
      await expect(panel(page).getByTestId('empire-other-ties')).toContainText('Allied with');
      if (process.env.LEGATUM_SHOTS) await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/${size.name}-detail.png`, animations: 'disabled' });
      await panel(page).getByRole('button', { name: /All empires/ }).click();
      // Relations tab shows Active Wars & Alliances list plus the full matrix.
      await panel(page).getByRole('tab', { name: 'Relations' }).click();
      const tableRegion = panel(page).getByRole('region', { name: 'Relations table' });
      await expect(tableRegion).toBeVisible();
      await expect(tableRegion.locator('tbody tr')).toHaveCount(4);
      expect(await tableRegion.evaluate((el) => el.scrollWidth <= el.clientWidth + 1)).toBe(true);
      await expect(tableRegion.locator('.relations-cell.war')).not.toHaveCount(0);
      await expect(tableRegion.locator('.relations-cell.alliance')).not.toHaveCount(0);
      await mkdir(relShots, { recursive: true });
      await page.screenshot({ path: `${relShots}/${size.name}.png`, animations: 'disabled' });
      // Show names toggle widens the panel and displays full empire names cleanly.
      const showNames = panel(page).getByRole('button', { name: 'Show names' });
      if (size.width >= 1440) {
        await expect(showNames).toBeVisible();
        await showNames.click();
        await page.waitForTimeout(300);
        const panelWidth = await panel(page).evaluate((el) => el.getBoundingClientRect().width);
        expect(panelWidth).toBeGreaterThan(400);
        await expect(tableRegion.locator('tbody th').filter({ hasText: 'Byzantium' }).locator('span').last()).toBeVisible();
        expect(await tableRegion.evaluate((el) => el.scrollWidth <= el.clientWidth + 1)).toBe(true);
        if (process.env.LEGATUM_SHOTS) await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/${size.name}-wide.png`, animations: 'disabled' });
        await panel(page).getByRole('button', { name: 'Hide names' }).click();
      }
    });
  }

  test('relations tab: six empires and single-empire observer at 1000x600', async ({ page }) => {
    await page.setViewportSize({ width: 1000, height: 600 });
    await loadFixture(page, allianceCoreSave(), 50);
    // Stage a 6-empire view (5 met, 1 unmet) with third-party wars and alliances.
    await page.evaluate(() => {
      const store = (window as unknown as GameWindow).legatum;
      const base = structuredClone(store.getState().views![0]);
      const extra = (id: number, name: string, faction: 'Rome' | 'Egypt') => ({ ...base.players[1], id, team: id, name, faction, alive: true });
      base.players = [...base.players, extra(4, 'Rome', 'Rome'), extra(5, 'Egypt', 'Egypt')];
      base.standings = [0, 1, 2, 3, 4, 5].map((team) => ({ ...base.standings[0], team, vp: team, target: 10 }));
      base.diplomacy.met = [1, 2, 3, 4]; // Team 5 (Egypt) is unmet.
      base.diplomacy.relations = [
        ...base.diplomacy.relations,
        { a: 1, b: 4, state: 'War', effective_turn: 45, guarantee_until: 0, declarers: [4], version: 1, war_id: 9 },
        { a: 3, b: 4, state: 'Alliance', effective_turn: 38, guarantee_until: 0, declarers: [], version: 1, war_id: null },
        { a: 4, b: 5, state: 'War', effective_turn: 46, guarantee_until: 0, declarers: [5], version: 1, war_id: 10 },
      ];
      store.setState({ views: [base] });
    });
    await openDiplomacy(page);
    await panel(page).getByRole('tab', { name: 'Relations' }).click();
    const tableRegion = panel(page).getByRole('region', { name: 'Relations table' });
    await expect(tableRegion.locator('tbody tr')).toHaveCount(6);
    expect(await tableRegion.evaluate((el) => el.scrollWidth <= el.clientWidth + 1)).toBe(true);
    await expect(panel(page)).not.toContainText('Egypt');
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    if (process.env.LEGATUM_SHOTS) {
      await mkdir(process.env.LEGATUM_SHOTS, { recursive: true });
      await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/1000x600-six-empires.png`, animations: 'disabled' });
      // Also capture the Empires tab with a human teammate (Your team / TeamGifts spacing check).
      await page.evaluate(() => {
        const store = (window as unknown as GameWindow).legatum;
        const base = structuredClone(store.getState().views![0]);
        base.players = [...base.players, { ...base.players[0], id: 6, team: 0, name: 'Bo', faction: 'Athens', is_human: true, alive: true }];
        store.setState({ views: [base] });
      });
      await panel(page).getByRole('tab', { name: 'Empires' }).click();
      await expect(panel(page).getByText('Your team')).toBeVisible();
      await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/1000x600-teammate.png`, animations: 'disabled' });
      await panel(page).getByRole('tab', { name: 'Relations' }).click();
    }
    // Single-empire observer mode hides unmet empires and uses no "you"/"your".
    await page.evaluate(() => {
      const store = (window as unknown as GameWindow).legatum;
      store.setState({ observer: { ...store.getState().observer, active: true, perspective: 0 } });
    });
    const rel = panel(page).getByTestId('empire-relations');
    await expect(rel).not.toContainText('Egypt');
    await expect(rel).not.toContainText(/\byou(rs?)?\b/i);
    if (process.env.LEGATUM_SHOTS) await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/1000x600-observer.png`, animations: 'disabled' });
  });

  test('declining Switzerland’s Alliance, then declaring War and attacking, never brings the offer back or drops the attack', async ({ page }) => {
    const SPEARMAN = 3;
    const SWISS_SPEARMAN: Hex = { q: 29, r: 22 };
    const SWITZERLAND = 6;
    await openSaveFile(page, 'p892-alliance-loop-t20.current.legatum.gz', { waitTurn: 20, timeout: 90_000 });
    const orders = () => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.orders[s.seat]; });
    const cta = page.locator('.seatbar .cta').first();
    const incomingBadge = incomingOfferBadge(page);
    const inbox = panel(page);
    await expect(cta).toContainText('Answer offer');
    await expect(incomingBadge).toHaveText('1');

    await cta.click();
    await page.getByTestId('answer-decline').click();
    expect(await orders()).toEqual([{ type: 'RespondToProposal', proposal: 2, accept: false }]);
    await expect(cta).not.toContainText('Answer offer');

    await page.evaluate((id) => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      s.set({ techOpen: false });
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
    await openDiplomacy(page);
    await expect(inbox).toContainText('Ended by your War on');
    await expect(inbox.getByTestId('answer-open')).toHaveCount(0);
    await page.keyboard.press('d');
    expect(await orders()).toEqual(plan);
    await page.keyboard.press('Escape');
    await expect(inbox).toBeHidden();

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
        const card = page.getByTestId('answer-table');
        await expect(card).toBeVisible();
        await expect(card).toContainText('Upkeep 1 Gold a turn');
        await expect(card).not.toContainText('Net income');
        await allianceShot(page, size.name, '04-alliance-offer');
      });

      test('a betrayal is a visible record: when it happened and when they will ally again', async ({ page }) => {
        const s = allianceGame(12);
        s.diplomacy!.betrayals = [{ by: 1, against: 0, turn: 8, until: 28 }];
        await openGame(page, coreFixture(s), { turn: 12 });
        const inbox = await openDiplomacy(page, 1);
        await expect(inbox.locator('.betrayal-line').first()).toHaveText("Betrayal on turn 8: your team won't ally until turn 28");
        await allianceShot(page, size.name, '07-betrayal-record');
      });

      test("an empire you haven't met is hidden, with no offers", async ({ page }) => {
        const s = diplomacyState(12, { strangers: true });
        await openGame(page, coreFixture(s), { turn: 12 });
        const inbox = await openDiplomacy(page);
        await expect(inbox.getByTestId('met-empire')).toHaveCount(0);
        await expect(inbox).toContainText('No empires met yet.');
        await expect(inbox.getByTestId('make-deal')).toHaveCount(0);
        await allianceShot(page, size.name, '08-not-met');
      });

      test('economy: Gold breakdown includes treaty upkeep', async ({ page }) => {
        await openGame(page, coreFixture(allianceGame(12, true)), { turn: 12 });
        await page.locator('.topbar .gold-stat').click();
        await expect(page.locator('.tip-bubble:not([hidden])')).toContainText('Treaty upkeep: Alliance with');
        await allianceShot(page, size.name, '05-economy-gold');
        await page.keyboard.press('Escape');
        await openDiplomacy(page, 1);
        await expect(panel(page)).toContainText('Protected until turn 20');
        await allianceShot(page, size.name, '06-diplomacy-allied');
      });
    });
  }
});
