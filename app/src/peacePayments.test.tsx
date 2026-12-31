// @vitest-environment happy-dom
// Payments for cities handed back (#4506): every report line for both sides and for others, the This Turn card on the first
// short payment only, and the Diplomacy row. The headlines are also in crates/client/tests/report_format_parity.rs.
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { formatEvents, type ReportContext } from './format';
import { runningPayments, shortPayments } from './peacePayments';
import { useGame } from './store';
import type { ConcessionRecord, Event, Faction, PlayerView } from './types';
import { PaymentAlerts, PaymentRows } from './ui/PeacePayments';

const NAMES = ['Rome', 'India', 'Mongols', 'Germany'];
const reader = (me: number, team: number[]): ReportContext => ({
  me, team, teamId: 0, turn: 119, teamPlayers: () => [], playerName: (id: number | null) => NAMES[id ?? 0]!, empireOf: (id: number) => NAMES[id]!, playerFaction: (id: number) => NAMES[id] as Faction,
  unitKind: () => null, cityName: () => 'A city', cityPos: () => null, place: () => null,
} as unknown as ReportContext);
const you = reader(0, [0, 1]), watcher = reader(-1, []);
const tell = (e: object, ctx = you) => { const [l] = formatEvents([e as Event], ctx); return [l!.text, l!.note, l!.tone]; };
const paid = (from: number, to: number, more: object = {}) => ({ type: 'ConcessionDelivered', proposal: 4, from, to, resource: 'Coal', due: 4, paid: 4, through: 148, ...more });
const ended = (from: number, to: number, more: object = {}) => ({ type: 'ConcessionCancelled', proposal: 4, from, to, resource: 'Coal', left: 18, ...more });
/** Without a resource, a payment each turn is Gold. */
const EACH = { resource: undefined, due: 5, paid: 5 };
const UNTIL = '4 Coal a turn through turn 148.';

describe('the turn report', () => {
  it.each([
    ['first', { first: true, gold: 180 }, ['Germany paid 180 Gold and the first 4 Coal', UNTIL, 'good'], ['You paid Germany 180 Gold and the first 4 Coal', UNTIL, 'neutral']],
    ['first, no Gold', { first: true }, ['Germany paid the first 4 Coal', UNTIL, 'good'], ['You paid Germany the first 4 Coal', UNTIL, 'neutral']],
    ['first, short', { first: true, paid: 2 }, ['Germany paid 2 of the first 4 Coal', `They don’t owe you the missing 2 Coal. ${UNTIL}`, 'bad'],
      ['You paid Germany 2 of the first 4 Coal', `You don’t owe the missing 2 Coal. ${UNTIL}`, 'bad']],
    ['short', { paid: 2 }, ['Germany paid 2 of 4 Coal', 'They don’t owe you the missing 2 Coal.', 'bad'], ['You paid Germany 2 of 4 Coal', 'You don’t owe the missing 2 Coal.', 'bad']],
    ['full again', {}, ['Germany paid the full 4 Coal again', UNTIL, 'good'], ['You paid Germany the full 4 Coal again', UNTIL, 'neutral']],
    ['last', { total: 118 }, ['Germany made the last Coal payment', 'You received 118 Coal in all.', 'good'], ['You made the last Coal payment to Germany', 'You paid 118 Coal in all.', 'neutral']],
    ['last and short', { total: 116, paid: 2 }, ['Germany made the last Coal payment', 'You received 116 Coal in all.', 'good'], ['You made the last Coal payment to Germany', 'You paid 116 Coal in all.', 'neutral']],
    ['Gold only', { at_once: true, gold: 180, resource: undefined, due: undefined, paid: undefined, through: undefined }, ['Germany paid 180 Gold for Peace', undefined, 'good'], ['You paid Germany 180 Gold for Peace', undefined, 'neutral']],
    ['at once', { at_once: true, gold: 60, due: 40, paid: 40, through: undefined }, ['Germany paid 60 Gold and 40 Coal for Peace', undefined, 'good'], ['You paid Germany 60 Gold and 40 Coal for Peace', undefined, 'neutral']],
    ['imposed, short', { at_once: true, gold: 45, gold_due: 100, due: 40, paid: 15, through: undefined }, ['Germany paid 45 of 100 Gold and 15 of 40 Coal for Peace', 'They don’t owe you the missing 55 Gold and 25 Coal.', 'bad'],
      ['You paid Germany 45 of 100 Gold and 15 of 40 Coal for Peace', 'You don’t owe the missing 55 Gold and 25 Coal.', 'bad']],
    ['Gold a turn, first', { ...EACH, first: true }, ['Germany paid the first 5 Gold', '5 Gold a turn through turn 148.', 'good'], ['You paid Germany the first 5 Gold', '5 Gold a turn through turn 148.', 'neutral']],
    ['Gold a turn, short', { ...EACH, paid: 2 }, ['Germany paid 2 of 5 Gold', 'They don’t owe you the missing 3 Gold.', 'bad'], ['You paid Germany 2 of 5 Gold', 'You don’t owe the missing 3 Gold.', 'bad']],
    ['Gold a turn, last', { ...EACH, total: 147 }, ['Germany made the last Gold payment', 'You received 147 Gold in all.', 'good'], ['You made the last Gold payment to Germany', 'You paid 147 Gold in all.', 'neutral']],
  ])('%s', (_, more, winner, loser) => {
    expect(tell(paid(3, 0, more))).toEqual(winner);
    expect(tell(paid(0, 3, more))).toEqual(loser);
    for (const line of [tell(paid(3, 2, more), watcher), tell(paid(3, 1, more))]) {
      expect(line.slice(0, 2).join(' ')).not.toMatch(/\byou/i);
      expect(line[2]).toBe('neutral');
    }
    // The recipient's full store can be the reason too: nobody reads that the payer ran short.
    expect([...winner, ...loser].join(' ')).not.toContain('ran short');
  });

  it('a payment ended by War or by a fall', () => {
    const note = 'Payments lasted 12 of 30 turns. The other 18 are cancelled.';
    expect(tell(ended(3, 0))).toEqual(['War with Germany ended the Coal payments', note, 'bad']);
    expect(tell(ended(0, 3))).toEqual(['War with Germany ended the Coal payments', note, 'neutral']);
    expect(tell(ended(3, 2), watcher)[0]).toBe('War between the Mongols and Germany ended the Coal payments');
    expect(tell(ended(3, 0, { fallen: 3 }))[0]).toBe('Germany was eliminated, so the Coal payments ended');
    expect(tell(ended(0, 2, { fallen: 2 }))[0]).toBe('The Mongols were eliminated, so the Coal payments ended');
    expect(tell(ended(0, 3, { fallen: 0 }))[0]).toBe('You were eliminated, so the Coal payments to Germany ended');
    expect(tell(ended(3, 2, { fallen: 2 }), watcher)[0]).toBe('The Mongols were eliminated, so the Coal payments from Germany ended');
    expect(tell(ended(3, 0, { resource: undefined }))).toEqual(['War with Germany ended the Gold payments', note, 'bad']);
    expect(tell(ended(3, 0, { left: 1 }))[1]).toBe('Payments lasted 29 of 30 turns. The last one is cancelled.');
    expect(tell(ended(3, 0, { left: 30 }))[1]).toBe('All 30 payments are cancelled.');
  });

  it('tells the Gold once, and shows the goods or the other leader', () => {
    const gold = (amount: number) => ({ type: 'GoldGiven', from: 3, to: 0, amount }) as Event;
    const lines = formatEvents([gold(180), paid(3, 0, { first: true, gold: 180 }) as unknown as Event], you);
    expect(lines.map((l) => [l.text, l.goods])).toEqual([['Germany paid 180 Gold and the first 4 Coal', ['Gold', 'Coal']]]);
    expect(formatEvents([gold(25), paid(3, 0) as unknown as Event], you)).toHaveLength(2);
    expect(formatEvents([paid(3, 0, EACH) as unknown as Event], you)[0]!.goods).toEqual(['Gold']);
    expect(formatEvents([ended(0, 3) as Event], you)[0]!.face).toBe('Germany');
  });
});

/** Turn 120 of a payment signed on turn 119 - `paid.length` + 1. */
const view = (payer: number, recipient: number, amounts: number[], over: Partial<ConcessionRecord> = {}, at = 131): PlayerView => ({
  me: 0, team: 0, turn: at,
  players: NAMES.map((faction, id) => ({ id, team: id, faction, name: `AI ${id}`, alive: true })),
  diplomacy: { met: [1, 2, 3], relations: [{ a: 0, b: 3, state: 'Peace', guarantee_until: 130 }],
    concessions: [{ proposal: 4, payer, recipient, signed_turn: 119, resource: { resource: 'Coal', amount: 4 }, returned: [7], paid: amounts, ...over }] },
} as unknown as PlayerView);
const full = Array<number>(11).fill(4);

afterEach(cleanup);
beforeEach(() => useGame.setState({ diplomacyOpen: false, diplomacyTeam: null }));

describe('This Turn', () => {
  it('tells the winner on the first short payment, and opens the peace terms', () => {
    render(<PaymentAlerts view={view(3, 0, [...full, 2])} />);
    expect(screen.getByRole('heading').textContent).toBe('Germany paid 2 of 4 Coal');
    expect(screen.getByText('They don’t owe you the missing 2 Coal.')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'See peace terms' }));
    expect(useGame.getState()).toMatchObject({ diplomacyOpen: true, diplomacyTeam: 3 });
  });

  it('tells the loser, and shows the stock', () => {
    render(<><div className="topbar"><button className="supply-coal" onClick={() => useGame.setState({ diplomacyTeam: 99 })}>stock</button></div><PaymentAlerts view={view(0, 3, [...full, 2])} /></>);
    expect(screen.getByRole('heading').textContent).toBe('You paid Germany 2 of 4 Coal');
    expect(screen.getByText('You don’t owe the missing 2 Coal.')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Show Coal' }));
    expect(useGame.getState().diplomacyTeam).toBe(99);
  });

  it('tells of Gold a turn, which starts a turn later than a resource', () => {
    const gold = (gold_each: number[], at: number, payer = 3) => view(payer, 3 - payer, [], { resource: null, gold_per_turn: 5, gold_each }, at);
    expect(shortPayments(gold([5, 1], 122))).toMatchObject([{ title: 'Germany paid 1 of 5 Gold', text: 'They don’t owe you the missing 4 Gold.' }]);
    expect(shortPayments(gold([5, 1], 121))).toEqual([]);
    render(<PaymentAlerts view={gold([0], 121, 0)} />);
    // Gold has no stock to open.
    fireEvent.click(screen.getByRole('button', { name: 'See peace terms' }));
    expect(useGame.getState()).toMatchObject({ diplomacyOpen: true, diplomacyTeam: 3 });
  });

  it('shows on that one turn only', () => {
    const none = (v: PlayerView) => expect(shortPayments(v)).toEqual([]);
    none(view(3, 0, [...full, 4]));
    none(view(3, 0, [...full.slice(1), 2, 0]));
    none(view(3, 0, [2, ...full.slice(1), 1]));
    none(view(3, 0, [...full, 2], {}, 132));
    none(view(3, 0, [2], { at_once: true }, 120));
    none(view(3, 2, [...full, 2]));
    none(view(3, 0, [], {}, 119));
  });
});

describe("the other empire's Diplomacy page", () => {
  it('says what is paid, how far along it is and what ends it', () => {
    const v = view(3, 0, [...full, 2], {}, 129);
    render(<PaymentRows view={v} team={3} />);
    const row = screen.getByTestId('peace-payment');
    expect(row.textContent).toBe('Germany pays you 4 Coal a turn12 of 30 turns · 46 of the 48 Coal due so far · ends on turn 148Stops if War returns.Truce until turn 130.');
    expect(screen.getByRole('progressbar').getAttribute('aria-valuenow')).toBe('12');
  });

  it('lists Gold a turn beside a resource', () => {
    const rows = runningPayments(view(3, 0, [4, 4], { gold_per_turn: 5, gold_each: [5] }, 121), 3);
    expect(rows.map((r) => [r.title, r.progress])).toEqual([
      ['Germany pays you 5 Gold a turn', '1 of 30 turns · 5 of the 5 Gold due so far · ends on turn 149'],
      ['Germany pays you 4 Coal a turn', '2 of 30 turns · 8 of the 8 Coal due so far · ends on turn 148']]);
    // The resource is paid out a turn before the Gold.
    expect(runningPayments(view(3, 0, Array<number>(30).fill(4), { gold_per_turn: 5, gold_each: [5] }), 3).map((r) => r.good)).toEqual(['Gold']);
  });

  it('reads right for the payer and a plural people, and drops the truce once it is over', () => {
    expect(runningPayments(view(0, 3, full), 3)[0]).toMatchObject({ title: 'You pay Germany 4 Coal a turn', truce: null });
    expect(runningPayments(view(2, 0, full), 2)[0]!.title).toBe('The Mongols pay you 4 Coal a turn');
    expect(runningPayments(view(3, 0, full), 2)).toEqual([]);
    expect(runningPayments(view(3, 0, full, { ended: 130 }), 3)).toEqual([]);
    expect(runningPayments(view(3, 0, [40], { at_once: true, ended: 119 }), 3)).toEqual([]);
  });
});
