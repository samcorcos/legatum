// An enemy's Peace offer on the negotiating table, played on the real engine: a save laid over with a war fought to a
// standstill (limitedWarSave.ts), and an offer that asks for a city of yours nobody has occupied.
import { chooseMission } from './turnActions';
import type { Locator, Page } from '@playwright/test';
import type { useGame } from '../src/store';
import { openGame, readSaveFile } from './autosave';
import { test, expect } from './fixtures';
import { INDIA_SPARTA, withFront, withTrade } from './limitedWarSave';
import { SIZES } from './tour/helpers';
import { openDiplomacy } from './sections';

const SPARTA = 7, INDIA = 2, KASHI = 25, MATHURA = 9;
/** Sparta offers Peace for Kashi, which you hold, and for Mathura, which it occupies. Your two gains go back to it. */
const save = () => withFront((JSON.parse(readSaveFile('sidebar-mid-t119.current.legatum.gz')) as { game: string }).game, { ...INDIA_SPARTA, edit: (s) => {
  const { a, b } = s.diplomacy.relations.find((r) => r.a === INDIA && r.b === SPARTA)!;
  s.diplomacy.proposals = [{ id: 901, kind: 'Peace', from: b, to: a, proposer: SPARTA, created_turn: s.turn, respond_by: s.turn + 2,
    relation_version: (s.diplomacy.relations.find((r) => r.a === a && r.b === b) as unknown as { version?: number }).version ?? 0, consents: [b],
    settlement: { cities: [MATHURA, 10, 18, KASHI].sort((x, y) => x - y), claims: [
      { city: MATHURA, legal: INDIA, holder: SPARTA }, { city: 10, legal: SPARTA, holder: INDIA }, { city: 18, legal: SPARTA, holder: INDIA }, { city: KASHI, legal: INDIA, holder: INDIA },
    ] } }];
  s.diplomacy.next_proposal_id = 902;
} });

const middle = async (target: Locator) => { const r = (await target.boundingBox())!; return [r.x + r.width / 2, r.y + r.height / 2] as const; };

for (const { name, width, height } of SIZES) test(`an offer that asks for your city shows it, and Back never answers it (${name})`, async ({ page }) => {
  await page.setViewportSize({ width, height });
  await openGame(page, save(), { turn: 119 });
  await page.evaluate(() => (window as unknown as { legatum: typeof useGame }).legatum.setState({ diplomacyTakeover: { mode: 'offer', id: 901 } }));
  const table = page.locator('dialog.nt');
  const kashi = table.getByTestId(`settle-${KASHI}`);
  await expect(kashi).toBeInViewport({ ratio: 1 });
  // An offer you are reading says what becomes of the city; the switch comes with Change terms (#4611).
  const lost = kashi.getByText(/^They (get|keep) it$/);
  await expect(lost).toBeVisible();
  const accept = table.getByTestId('answer-accept');
  await expect(accept).toBeInViewport({ ratio: 1 });
  await page.waitForTimeout(500);

  // Take Kashi off the table, then go back: a double click there lands on the new Accept or Reject and must do nothing.
  await table.getByTestId('answer-change').click();
  await table.getByTestId(`settle-${KASHI}-no`).click();
  await expect(accept).toHaveCount(0);
  await page.waitForTimeout(500);
  const [x, y] = await middle(table.getByTestId('answer-back'));
  await page.mouse.dblclick(x, y);
  await expect(accept).toBeVisible();
  await expect(lost).toBeVisible();
  const orders = () => page.evaluate(() => { const s = (window as unknown as { legatum: typeof useGame }).legatum.getState(); return (s.orders[s.seat] ?? []).filter((o) => o.type === 'RespondToProposal' || o.type === 'ProposeSettlement'); });
  expect(await orders()).toEqual([]);

  // Read again, Accept takes exactly that offer.
  await page.waitForTimeout(500);
  await accept.click();
  expect(await orders()).toEqual([expect.objectContaining({ type: 'RespondToProposal', proposal: 901, accept: true })]);
});

// A real double click on every control that changes the terms, in every state a table can be in: the first click may put any
// button under the pointer, and the second must send nothing. One more click on purpose then sends one order.
const mid = () => (JSON.parse(readSaveFile('sidebar-mid-t119.current.legatum.gz')) as { game: string }).game;
const GERMANY = 4, MUNICH = 4, LEIPZIG = 12, TEGEA = 23;
interface State { game(): string; takeover: Record<string, unknown>; /** A click on each before the double click. */ prep?: string[]; /** The control this state is for. */ has: string }
const trade = () => withTrade(mid(), { me: INDIA, from: MATHURA, to: GERMANY, gold: 340 });
const munich = () => withFront(mid(), { me: INDIA, enemy: GERMANY, held: [MUNICH] });
/** Sparta asks 40 Gold for Peace; nobody has taken a city. */
const plain = () => withFront(mid(), { me: INDIA, enemy: SPARTA, names: INDIA_SPARTA.names, edit: (s) => {
  s.setup.deals = true; s.players[INDIA]!.gold = 340;
  const [a, b] = [INDIA, SPARTA], relation = s.diplomacy.relations.find((r) => r.a === a && r.b === b) as unknown as { version?: number };
  s.diplomacy.proposals = [{ id: 901, kind: 'Peace', from: b, to: a, proposer: SPARTA, gold: -40, created_turn: s.turn, respond_by: s.turn + 2, relation_version: relation.version ?? 0, consents: [b] }];
  s.diplomacy.next_proposal_id = 902;
} });
const STATES: Record<string, State> = {
  'their demands': { game: save, takeover: { mode: 'offer', id: 901 }, has: 'answer-accept' },
  'your counter to their demands': { game: save, takeover: { mode: 'offer', id: 901 }, prep: ['answer-change', `settle-${KASHI}-no`], has: 'answer-back' },
  'a city too many': { game: munich, takeover: { mode: 'deal', team: GERMANY, kind: 'Peace' }, prep: [`settle-${MUNICH}-yes`, `settle-${LEIPZIG}-yes`], has: 'settle-fix' },
  'an offer with Gold': { game: plain, takeover: { mode: 'offer', id: 901 }, has: 'answer-accept' },
  'a city asked for instead': { game: plain, takeover: { mode: 'offer', id: 901 }, prep: ['answer-change', `settle-${TEGEA}`], has: 'settle-fix' },
  'a treaty they refuse': { game: trade, takeover: { mode: 'deal', team: GERMANY, kind: 'OpenBorders', gold: 5, food: 2 }, has: 'deal-drop' },
  'an Alliance they refuse': { game: trade, takeover: { mode: 'deal', team: GERMANY, kind: 'Alliance', gold: 5 }, has: 'deal-drop' },
  'a trade at the wrong price': { game: trade, takeover: { mode: 'deal', team: GERMANY, kind: 'Trade', food: 1, gold: -7 }, has: 'deal-suggest' },
};
const SENDS = ['answer-accept', 'answer-decline', 'answer-later', 'deal-propose', 'settlement-propose'];
/** The game with one of those tables: the orders it has queued, and opening it afresh with none. */
async function atTable(page: Page, { width, height }: { width: number; height: number }, { game, takeover, prep = [], has }: State, beforeTable?: (page: Page) => Promise<void>) {
  await page.setViewportSize({ width, height });
  await openGame(page, game(), { turn: 119 });
  await beforeTable?.(page);
  const table = page.locator('dialog.nt');
  const orders = () => page.evaluate(() => { const s = (window as unknown as { legatum: typeof useGame }).legatum.getState(); return (s.orders[s.seat] ?? []).filter((o) => /^(RespondToProposal|Propose)/.test(o.type)); });
  const open = async () => {
    await page.evaluate((t) => {
      const g = (window as unknown as { legatum: typeof useGame }).legatum, s = g.getState();
      g.setState({ diplomacyTakeover: null, orders: s.orders.map((list, i) => (i === s.seat ? list.filter((o) => !/^(RespondToProposal|Propose)/.test(o.type)) : list)) });
      requestAnimationFrame(() => g.setState({ diplomacyTakeover: t as never }));
    }, takeover);
    for (const id of prep) await table.getByTestId(id).click();
    await expect(table.locator('.nt-foot')).not.toContainText('Asking');
    await expect(table.getByTestId(has)).toBeVisible();
    await expect(table.locator('.nt-foot [aria-disabled]')).toHaveCount(0);
  };
  await open();
  return { table, orders, open };
}
for (const size of SIZES) for (const [state, at] of Object.entries(STATES)) test(`a double click never sends: ${state} (${size.name})`, async ({ page }) => {
  test.slow();
  const { table, orders, open } = await atTable(page, size, at);
  const controls = table.locator(`button:enabled:not(.nt-close, ${SENDS.map((id) => `[data-testid="${id}"]`).join()})`);
  const count = await controls.count();
  let sent = 0;
  for (let i = 0; i < count; i++) {
    if (i) await open();
    const control = controls.nth(i);
    await control.scrollIntoViewIfNeeded();
    const what = (await control.getAttribute('aria-label')) ?? (await control.innerText());
    await page.mouse.dblclick(...(await middle(control)));
    await expect(table, what).toBeVisible();
    expect(await orders(), what).toEqual([]);
    const send = table.locator(SENDS.filter((id) => id !== 'answer-decline' && id !== 'answer-later').map((id) => `[data-testid="${id}"]:enabled`).join());
    await expect(table.locator('.nt-foot')).not.toContainText('Asking');
    if (!await send.count()) continue;
    await send.click();
    expect(await orders(), what).toHaveLength(1);
    sent++;
  }
  expect(sent).toBeGreaterThan(0);

  // The sending button itself: one order, and the second click never reaches the screen behind the closed table.
  await page.evaluate(() => (window as unknown as { legatum: typeof useGame }).legatum.setState({ diplomacyTakeover: null }));
  await expect(table).toHaveCount(0);
  await openDiplomacy(page);
  await open();
  await page.evaluate(() => { const w = window as unknown as { clicks: number }; w.clicks = 0; document.addEventListener('click', () => { w.clicks++; }); });
  await page.mouse.dblclick(...(await middle(table.locator('[data-testid="answer-accept"], [data-testid$="-propose"]'))));
  await expect(table).toHaveCount(0);
  expect(await orders()).toHaveLength(1);
  expect(await page.evaluate(() => (window as unknown as { clicks: number }).clicks)).toBe(1);
});

// The two ways a second press can come late: the page stalls and the click waits its turn, or a key is held until the new
// buttons are ready. Neither was meant for them.
const send = '[data-testid="deal-propose"], [data-testid="settlement-propose"]';
for (const size of SIZES) for (const state of ['a city too many', 'a treaty they refuse', 'an Alliance they refuse', 'a trade at the wrong price']) {
  const at = STATES[state]!;
  test(`a double click on a stalled page never sends: ${state} (${size.name})`, async ({ page }) => {
    const { table, orders } = await atTable(page, size, at);
    // The page stops between the change and the first picture of it.
    await page.evaluate(() => document.addEventListener('click', () => queueMicrotask(() => { const until = performance.now() + 630; while (performance.now() < until); }), { once: true }));
    await page.mouse.dblclick(...(await middle(table.getByTestId(at.has))));
    await page.waitForTimeout(100);
    expect(await orders()).toEqual([]);
    await expect(table.locator('.nt-foot')).not.toContainText('Asking');
    await table.locator(send).click();
    expect(await orders()).toHaveLength(1);
  });
  test(`holding Return never sends: ${state} (${size.name})`, async ({ page }) => {
    const { table, orders } = await atTable(page, size, at);
    await table.getByTestId(at.has).focus();
    for (const press of ['the fix', 'the offer']) {
      await page.keyboard.down('Enter');
      for (let i = 0; i < 6; i++) { await page.waitForTimeout(i ? 40 : 540); await page.keyboard.down('Enter'); }
      await page.keyboard.up('Enter');
      expect(await orders(), press).toHaveLength(press === 'the fix' ? 0 : 1);
      if (press === 'the fix') { await expect(table.locator(send)).toBeEnabled(); await table.locator(send).focus(); }
      else await expect(table).toHaveCount(0);
    }
  });
}

for (const size of SIZES) for (const key of ['a', 'd']) test(`${key.toUpperCase()} waits for the answers, wherever the focus is (${size.name})`, async ({ page }) => {
  const { table, orders } = await atTable(page, size, STATES['an offer with Gold']!);
  const [less, more] = [table.locator('.nt-term button').filter({ hasText: /^−$/ }), table.locator('.nt-term button').filter({ hasText: /^\+$/ })];
  await table.getByTestId('answer-change').click();
  await less.click();
  await expect(table.getByTestId('answer-accept')).toHaveCount(0);
  await more.click();
  await page.keyboard.press(key);
  await expect(table.getByTestId('answer-accept')).toBeEnabled();
  expect(await orders()).toEqual([]);
  await expect(more).toBeFocused();
  await page.keyboard.press(key);
  expect(await orders()).toEqual([expect.objectContaining({ type: 'RespondToProposal', proposal: 901, accept: key === 'a' })]);
});

/** At 1000x600 the send button reaches over End turn, the one thing that can't be taken back: a spot on both, x to x + 14. */
async function overEndTurn(page: Page) {
  // Nothing else to decide this turn, so End turn needs no second look.
  const quiet = () => withFront(mid(), { me: INDIA, enemy: SPARTA, names: INDIA_SPARTA.names, edit: (s) => {
    s.setup.deals = true;
    s.players[INDIA]!.gold = 340;
    const mine = (list: object) => Object.values(list).filter((x) => x.owner === INDIA) as Record<string, unknown>[];
    for (const u of mine(s.units)) delete u.xp;
    for (const c of mine(s.cities)) c.producing = { kind: 'Unit', unit: 'Crossbowman' };
  } });
  const { table, orders } = await atTable(page, SIZES[0], { game: quiet, takeover: { mode: 'deal', team: SPARTA, kind: 'Peace' }, has: 'deal-propose' }, chooseMission);
  const turn = () => page.evaluate(() => { const s = (window as unknown as { legatum: typeof useGame }).legatum.getState(); return s.views![s.seat]!.turn; });
  await page.evaluate(() => { const s = (window as unknown as { legatum: typeof useGame }).legatum.getState(); s.editOrders((list) => [...list, { type: 'SetResearch', tech: s.views![s.seat]!.research.available.find((t) => t.researchable)!.tech }]); });
  const end = page.locator('.seatbar .cta');
  await expect(end).toContainText('End turn');
  const suggest = table.getByTestId('deal-suggest');
  if (await suggest.count()) await suggest.click();
  const offer = table.getByTestId('deal-propose');
  await expect(offer).toBeEnabled();
  const a = (await offer.boundingBox())!, b = (await end.boundingBox())!;
  const x = Math.max(a.x, b.x) + 6, y = (Math.max(a.y, b.y) + Math.min(a.y + a.height, b.y + b.height)) / 2;
  expect(x + 14).toBeLessThan(Math.min(a.x + a.width, b.x + b.width));
  expect(y, 'the two buttons share a strip of the screen').toBeLessThan(Math.min(a.y + a.height, b.y + b.height));
  return { table, orders, turn, end, x, y };
}
/** Two quick presses 14 px apart, and the milliseconds between them by the browser's own clock. */
async function pressTwice(page: Page, { x, y }: { x: number; y: number }) {
  await page.evaluate(() => { const w = window as unknown as { presses: number[] }; w.presses = []; window.addEventListener('pointerdown', (e) => w.presses.push(e.timeStamp), true); });
  // Straight to Chrome, with Node's own timer: `page.mouse` and `page.waitForTimeout` wait for a busy page, so the second press came late (#5310).
  const chrome = await page.context().newCDPSession(page);
  const click = (at: number) => (['mousePressed', 'mouseReleased'] as const).map((type) => chrome.send('Input.dispatchMouseEvent', { type, x: at, y, button: 'left', clickCount: 1 }));
  const first = click(x);
  await new Promise((done) => setTimeout(done, 150));
  await Promise.all([...first, ...click(x + 14)]);
  const presses = await page.evaluate(() => (window as unknown as { presses: number[] }).presses);
  expect(presses).toHaveLength(2);
  return presses[1]! - presses[0]!;
}
for (const second of ['a second click a little to the side', 'a double click']) test(`${second} on Offer Peace never ends the turn behind it`, async ({ page, browserName }) => {
  test.skip(second !== 'a double click' && browserName !== 'chromium', 'the quick presses go through Chrome');
  test.setTimeout(120_000);
  let at = await overEndTurn(page);
  if (second === 'a double click') await page.mouse.dblclick(at.x, at.y, { delay: 40 });
  // A press 250 ms after the table has gone may end the turn (`guard.ts`), so one that came late proves nothing: try again.
  else for (let tries = 1; await pressTwice(page, at) >= 250; tries++) {
    expect(tries, 'no second press came within 250 ms').toBeLessThan(4);
    // That press may have ended the turn, and its orders are saved.
    const { origin } = new URL(page.url());
    await page.goto('about:blank');
    await (await page.context().newCDPSession(page)).send('Storage.clearDataForOrigin', { origin, storageTypes: 'all' });
    at = await overEndTurn(page);
  }
  const { table, orders, turn, end } = at;
  await expect(table).toHaveCount(0);
  await page.waitForTimeout(400);
  expect(await orders()).toHaveLength(1);
  expect(await page.evaluate(() => { const s = (window as unknown as { legatum: typeof useGame }).legatum.getState(); return [s.busy, s.ready[s.seat]]; })).toEqual([null, false]);
  expect(await turn()).toBe(119);
  await end.click();
  await expect.poll(turn, { timeout: 30_000 }).toBe(120);
});

test('Undo works at once after Decline', async ({ page }) => {
  const { table, orders } = await atTable(page, SIZES[0], STATES['an offer with Gold']!);
  // The first frame it can be seen, as fast as a pointer already there.
  await table.getByTestId('answer-decline').click();
  await page.locator('.decision-notice').getByRole('button', { name: /Undo/ }).click();
  expect(await orders()).toEqual([]);
  await expect(table.getByTestId('answer-accept')).toBeVisible();
});

for (const { name, width, height } of SIZES) test(`an occupied city's button opens the Peace table on that city (${name})`, async ({ page }) => {
  const AMYCLAE = 10;
  await page.setViewportSize({ width, height });
  await openGame(page, withFront(mid(), INDIA_SPARTA), { turn: 119 });
  await page.evaluate((id) => (window as unknown as { legatum: typeof useGame }).legatum.getState().select({ kind: 'city', id }, true), AMYCLAE);
  await page.getByTestId('occupied-peace').click();
  const table = page.locator('dialog.nt');
  await expect(table.getByTestId(`settle-${AMYCLAE}`)).toBeInViewport({ ratio: 1 });
  // That city starts as yours; every other one goes back.
  await expect(table.locator('.pt-city[data-on]')).toHaveCount(1);
  await expect(table.getByTestId(`settle-${AMYCLAE}-yes`)).toHaveAttribute('aria-pressed', 'true');
  await expect(table.getByTestId('settlement-propose')).toBeInViewport({ ratio: 1 });
});
