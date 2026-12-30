// An enemy's Peace offer on the negotiating table, played on the real engine: a save laid over with a war fought to a
// standstill (limitedWarSave.ts), and an offer that asks for a city of yours nobody has occupied.
import type { Locator, Page } from '@playwright/test';
import type { useGame } from '../src/store';
import { openGame, readSaveFile } from './autosave';
import { test, expect } from './fixtures';
import { INDIA_SPARTA, withFront, withTrade } from './limitedWarSave';
import { SIZES } from './tour/helpers';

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
  await expect(kashi).toContainText('They get it');
  const accept = table.getByTestId('answer-accept');
  await expect(accept).toBeInViewport({ ratio: 1 });
  await page.waitForTimeout(500);

  // Take Kashi off the table, then go back: a double click there lands on the new Accept or Reject and must do nothing.
  await kashi.click();
  await expect(accept).toHaveCount(0);
  await page.waitForTimeout(500);
  const [x, y] = await middle(table.getByTestId('answer-back'));
  await page.mouse.dblclick(x, y);
  await expect(accept).toBeVisible();
  await expect(kashi).toContainText('They get it');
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
  'your counter to their demands': { game: save, takeover: { mode: 'offer', id: 901 }, prep: [`settle-${KASHI}`], has: 'answer-back' },
  'a city too many': { game: munich, takeover: { mode: 'deal', team: GERMANY, kind: 'Peace' }, prep: [`settle-${LEIPZIG}`], has: 'settle-fix' },
  'an offer with Gold': { game: plain, takeover: { mode: 'offer', id: 901 }, has: 'answer-accept' },
  'a city asked for instead': { game: plain, takeover: { mode: 'offer', id: 901 }, prep: [`settle-${TEGEA}`], has: 'settle-fix' },
  'a treaty they refuse': { game: trade, takeover: { mode: 'deal', team: GERMANY, kind: 'OpenBorders', gold: 5, food: 2 }, has: 'deal-drop' },
  'an Alliance they refuse': { game: trade, takeover: { mode: 'deal', team: GERMANY, kind: 'Alliance', gold: 5 }, has: 'deal-drop' },
  'a trade at the wrong price': { game: trade, takeover: { mode: 'deal', team: GERMANY, kind: 'Trade', food: 1, gold: -7 }, has: 'deal-suggest' },
};
const SENDS = ['answer-accept', 'answer-decline', 'answer-later', 'deal-propose', 'settlement-propose'];
for (const { name: size, width, height } of SIZES) for (const [state, { game, takeover, prep = [], has }] of Object.entries(STATES)) test(`a double click never sends: ${state} (${size})`, async ({ page }) => {
  test.slow();
  await page.setViewportSize({ width, height });
  await openGame(page, game(), { turn: 119 });
  const table = page.locator('dialog.nt');
  const orders = () => page.evaluate(() => { const s = (window as unknown as { legatum: typeof useGame }).legatum.getState(); return (s.orders[s.seat] ?? []).filter((o) => /^(RespondToProposal|Propose)/.test(o.type)); });
  const open = async (p: Page) => {
    await p.evaluate((t) => {
      const g = (window as unknown as { legatum: typeof useGame }).legatum, s = g.getState();
      g.setState({ diplomacyTakeover: null, orders: s.orders.map((list, i) => (i === s.seat ? list.filter((o) => !/^(RespondToProposal|Propose)/.test(o.type)) : list)) });
      requestAnimationFrame(() => g.setState({ diplomacyTakeover: t as never }));
    }, takeover);
    for (const id of prep) await table.getByTestId(id).click();
    await expect(table.locator('.nt-foot')).not.toContainText('Asking');
    await expect(table.getByTestId(has)).toBeVisible();
    await expect(table.locator('.nt-foot [aria-disabled]')).toHaveCount(0);
  };
  await open(page);
  const controls = table.locator(`button:enabled:not(.nt-close, ${SENDS.map((id) => `[data-testid="${id}"]`).join()})`);
  const count = await controls.count();
  let sent = 0;
  for (let i = 0; i < count; i++) {
    if (i) await open(page);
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
  await page.evaluate(() => (window as unknown as { legatum: typeof useGame }).legatum.setState({ diplomacyTakeover: null, diplomacyOpen: true }));
  await expect(table).toHaveCount(0);
  // Its code loads on first use: opened any later, it would stand over the table.
  await expect(page.locator('dialog.diplomacy-takeover')).toBeVisible();
  await open(page);
  await page.evaluate(() => { const w = window as unknown as { clicks: number }; w.clicks = 0; document.addEventListener('click', () => { w.clicks++; }); });
  await page.mouse.dblclick(...(await middle(table.locator('[data-testid="answer-accept"], [data-testid$="-propose"]'))));
  await expect(table).toHaveCount(0);
  expect(await orders()).toHaveLength(1);
  expect(await page.evaluate(() => (window as unknown as { clicks: number }).clicks)).toBe(1);
});
