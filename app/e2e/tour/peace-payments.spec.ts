// Payments for cities handed back (#4506), played on the real engine: a Peace five turns old, whose payer has spent its
// Iron, so the payment at the end of this turn falls short for the first time. The card in This Turn, the report's lines
// and the row on the other empire's Diplomacy page, for the side that is paid and the side that pays.
// Shots go to PAYMENT_SHOTS (a folder) when it is set.
import type { Page } from '@playwright/test';
import { contextFromViews, formatEvents } from '../../src/format';
import type { ConcessionRecord, Event, PlayerView } from '../../src/types';
import { openGame, readSaveFile } from '../autosave';
import { test, expect } from '../fixtures';
import { withFront } from '../limitedWarSave';
import { dismissInterstitials } from '../turnActions';
import { SIZES, type GameWindow } from './helpers';

const INDIA = 2, GERMANY = 4, TURN = 119, SIGNED = TURN - 5;
interface Extra { diplomacy: { concessions?: ConcessionRecord[] }; players: { stock: Record<string, number> }[] }

const save = (payer: number, recipient: number) => withFront((JSON.parse(readSaveFile('sidebar-mid-t119.current.legatum.gz')) as { game: string }).game, {
  me: INDIA, enemy: GERMANY, edit: (s) => {
    const extra = s as unknown as Extra & typeof s;
    s.setup.deals = true;
    Object.assign(s.diplomacy.relations.find((r) => r.a === INDIA && r.b === GERMANY)!, { state: 'Peace', war_id: null, declarers: [], effective_turn: SIGNED + 1, guarantee_until: SIGNED + 11 });
    s.diplomacy.limited = {};
    extra.diplomacy.concessions = [{ proposal: 0, payer, recipient, signed_turn: SIGNED, gold: 180, resource: { resource: 'Iron', amount: 6 }, returned: [recipient === INDIA ? 4 : 2], gold_paid: 180, paid: [6, 6, 6, 6, 6] }];
    s.diplomacy.next_proposal_id = Math.max(s.diplomacy.next_proposal_id, 1);
    extra.players[payer]!.stock = {};
  },
});

const shots = process.env.PAYMENT_SHOTS;
async function shot(page: Page, name: string) {
  if (!shots) return;
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  await page.mouse.move(4, 300);
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${shots}/12-later-notices-${name}.png`, animations: 'disabled' });
}
const state = (page: Page, change: Record<string, unknown>) => page.evaluate((c) => (window as unknown as GameWindow).legatum.getState().set(c), change);

for (const { name, width, height } of SIZES) for (const side of ['winner', 'loser'] as const) test(`${side}: the first short payment (${name})`, async ({ page }) => {
  const wins = side === 'winner';
  await page.setViewportSize({ width, height });
  await openGame(page, save(wins ? GERMANY : INDIA, wins ? INDIA : GERMANY), { turn: TURN });
  await expect(page.getByTestId('payment-alerts')).toHaveCount(0);
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().endTurnWithoutOrders());
  await expect.poll(() => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views?.[s.seat]?.turn; }), { timeout: 60_000 }).toBe(TURN + 1);
  await dismissInterstitials(page);
  const read = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return { view: s.views![s.seat]!, events: s.report!.events[s.seat]!, lines: s.report!.lines[s.seat]! }; });
  const view = read.view as PlayerView, paid = view.diplomacy.concessions![0]!.paid!.at(-1)!;
  expect(paid).toBeLessThan(6);
  const title = wins ? `Germany paid ${paid} of 6 Iron` : `You paid Germany ${paid} of 6 Iron`;
  expect(read.lines.filter((l) => l.text.includes('Iron') && l.note).map((l) => l.text)).toEqual([title]);

  // The card.
  await state(page, { reportOpen: false, selection: null });
  const card = page.getByTestId('payment-alerts');
  await expect(card.getByRole('heading')).toHaveText(title);
  await expect(card).toContainText(wins ? `They don’t owe you the missing ${6 - paid} Iron.` : `You ran short of Iron. You don’t owe the missing ${6 - paid}.`);
  await expect(card).toBeInViewport({ ratio: 1 });
  if (!wins) await expect(page.locator('body')).not.toContainText('They don’t owe you');
  await shot(page, `${side}-card-${width}`);
  const button = card.getByRole('button', { name: wins ? 'See peace terms' : 'Show Iron' });
  if (!wins) { await button.hover(); await expect(page.getByText('Peace payments come before construction.')).toBeVisible(); }
  await button.click();
  if (!wins) {
    await expect(page.locator('.supply-tip')).toBeVisible();
    await page.keyboard.press('Escape');
    await state(page, { diplomacyOpen: true, diplomacyTeam: GERMANY });
  }

  // The row on their page.
  const panel = page.getByRole('dialog', { name: 'Diplomacy', exact: true }), row = panel.getByTestId('peace-payment');
  await expect(row).toContainText(wins ? 'Germany pays you 6 Iron a turn' : 'You pay Germany 6 Iron a turn');
  await expect(row).toContainText(`6 of 30 turns · ${30 + paid} of the 36 Iron due so far · ends on turn ${SIGNED + 29}`);
  await expect(row).toContainText(`Truce until turn ${SIGNED + 11}.`);
  await expect(row).toBeInViewport({ ratio: 1 });
  await shot(page, `${side}-diplomacy-${width}`);

  // Every line of the report together.
  const [from, to] = wins ? [GERMANY, INDIA] : [INDIA, GERMANY], pay = { type: 'ConcessionDelivered', proposal: 0, from, to, resource: 'Iron', due: 6, paid: 6, through: SIGNED + 29 };
  const events = [{ type: 'GoldGiven', from, to, amount: 180 }, { ...pay, first: true, gold: 180 }, { ...pay, paid }, pay, { ...pay, total: 176 }, { type: 'ConcessionCancelled', proposal: 0, from, to, resource: 'Iron', left: 18 }] as Event[];
  const report = { turn: TURN, hash: '', events: [events], moments: [[]], alarms: [[]], lines: [formatEvents(events, contextFromViews(view, view))] };
  await state(page, { diplomacyOpen: false, report, alarmSeen: [], reportOpen: true });
  const drawer = page.getByRole('complementary', { name: 'Turn report' });
  await expect(drawer.locator('.rline-note')).toHaveCount(5);
  await expect(drawer).toContainText(wins ? 'War with Germany ended the Iron payments' : 'You made the last Iron payment to Germany');
  await drawer.locator('.rline').last().scrollIntoViewIfNeeded();
  await expect(drawer.locator('.rline').last()).toBeInViewport({ ratio: 1 });
  await shot(page, `${side}-report-${width}`);
});

for (const { name, width, height } of SIZES) test(`desktop frame: a chip in the console says a payment was short (${name})`, async ({ page }) => {
  await page.setViewportSize({ width, height });
  await openGame(page, save(GERMANY, INDIA), { turn: TURN, storage: { 'legatum.desk-shell': '1' } });
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().endTurnWithoutOrders());
  await expect.poll(() => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views?.[s.seat]?.turn; }), { timeout: 60_000 }).toBe(TURN + 1);
  await dismissInterstitials(page);
  await state(page, { reportOpen: false, selection: null });
  const chip = page.getByTestId('desk-payment-alert');
  await expect(chip).toContainText('Germany paid');
  await expect(chip).toBeInViewport({ ratio: 1 });
  await shot(page, `winner-desk-${width}`);
  await chip.click();
  await expect(page.getByTestId('peace-payment')).toBeVisible();
});
