// @vitest-environment happy-dom
// The Trade and Diplomacy sections of the Empire view against the real engine.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { goldNextTurn } from '../empireOverview';
import { marketPrice } from '../market';
import { useGame } from '../store';
import { coreFixture } from '../test/coreFixture';
import { FixtureClient } from '../test/fixtureEngine';
import { marketState } from '../test/marketState';
import type { Order, PlayerView } from '../types';
import { destinations } from '../ui/commandDestinations';
import { sureTrades, waitingTrades } from './empireDeals';
import EmpireDiplomacy from './EmpireDiplomacy';
import { showEmpire, showGood } from './empireOpen';
import { useEmpirePanel } from './empirePanelShown';
import EmpireTrade from './EmpireTrade';

let host: HTMLDivElement, root: Root, client: FixtureClient;
const state = () => useGame.getState(), view = (): PlayerView => state().views![0]!, orders = (): Order[] => state().orders[0]!;
function Screen({ Body }: { Body: typeof EmpireTrade }) { return <Body view={useGame((s) => s.views![0]!)} />; }
function open(Body: typeof EmpireTrade, options: Parameters<typeof marketState>[0] = {}) {
  client = new FixtureClient();
  client.load(coreFixture(marketState(options)));
  useGame.setState({ ...useGame.getInitialState(), client, views: [client.view(0)], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0 });
  act(() => root.render(<Screen Body={Body} />));
}
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); useEmpirePanel.setState({ shown: false, section: 'Overview' }); vi.unstubAllGlobals(); });
const text = (at: Element | null = host) => at!.textContent!.replace(/\u00a0/g, ' ');
const at = (id: string) => host.querySelector(`[data-testid="${id}"]`);
const button = (name: RegExp, within: Element = host) => [...within.querySelectorAll('button')].find((b) => name.test(b.getAttribute('aria-label') ?? b.textContent!))!;
const click = (el: Element) => act(() => { (el as HTMLElement).click(); });
const submit = () => act(() => { host.querySelector('form')!.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })); });
const change = (edit: (v: PlayerView) => void) => act(() => { const v = structuredClone(view()); edit(v); useGame.setState({ views: [v] }); });

it('buys a material at the market, shows it as certain, and takes it back', () => {
  open(EmpireTrade);
  click(at('trade-good-Coal')!);
  submit();
  expect(orders()).toEqual([{ type: 'MarketBuy', kind: 'Coal', amount: 10 }]);
  expect(text()).toContain(`Buying 10 Coal for ${marketPrice(view(), 'Coal', 10)!.buy} Gold`);
  click(button(/All materials/));
  expect(document.activeElement?.textContent).toBe('Coal');
  expect(text(at('sure-trades'))).toContain('Arrives next turn.');
  expect(at('waiting-trades')).toBeNull();
  click(button(/^Cancel: Buying/));
  expect(orders()).toEqual([]);
});

it('counts a standing sale in the stock and Gold of next turn, and an offer in neither', () => {
  open(EmpireTrade);
  const before = goldNextTurn(view(), [], []).total;
  const sale: Order[] = [{ type: 'SetSellAbove', kind: 'Iron', above: 150 }];
  const gain = goldNextTurn(view(), sale, []).total - before;
  expect(gain).toBeGreaterThan(0);
  expect(sureTrades(view(), sale, [])).toMatchObject([{ kind: 'Iron', text: `Selling 10 Iron for ${gain} Gold` }]);
  const offer: Order[] = [{ type: 'ProposeTreaty', to: 1, kind: 'Trade', gold: -40, resources: [{ resource: 'Iron', amount: 10 }] }];
  expect(goldNextTurn(view(), offer, []).total).toBe(before);
  expect(sureTrades(view(), offer, [])).toEqual([]);
  expect(waitingTrades(view(), offer, [])).toMatchObject([{ team: 1, when: 'Sent when you end the turn.' }]);
});

it('offers a material to an empire at its price, apart from what is certain, or opens the table on those terms', () => {
  open(EmpireTrade);
  act(() => useGame.setState({ marketDraft: { kind: 'Machines', side: 'buy' } }));
  // Rome beats the market, so its offer stands first with the filled button, and the market's is quiet.
  const rome = at('best-offer')!, market = at('market-order')!;
  expect(text(rome)).toMatch(/Rome asks \d+ Gold for 10 Machines.*Gold less than the market/);
  expect(rome.compareDocumentPosition(market) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect([...host.querySelectorAll('.btn.primary')].map((b) => b.getAttribute('aria-label'))).toEqual([expect.stringMatching(/^Offer Rome: buy 10 Machines/)]);
  expect(host.querySelector('[data-testid="empire-price"][data-team="1"]')).toBeNull();
  click(button(/^Change the terms/, rome));
  expect(state().diplomacyTakeover).toMatchObject({ mode: 'deal', team: 1, kind: 'Trade', resources: [{ resource: 'Machines', amount: -10 }] });
  click(button(/^Offer Rome/, rome));
  expect(text(at('best-offer'))).toContain('Offer Trade to Rome: sent when you end the turn.');
  expect(orders()).toMatchObject([{ type: 'ProposeTreaty', to: 1, kind: 'Trade', resources: [{ resource: 'Machines', amount: -10 }] }]);
  click(button(/All materials/));
  expect(at('sure-trades')).toBeNull();
  expect(text(at('waiting-trades'))).toContain('Rome');
  click(button(/^Cancel the offer/));
  expect(orders()).toEqual([]);
});

it('leaves the market first and filled where no empire beats it', () => {
  open(EmpireTrade);
  act(() => useGame.setState({ marketDraft: { kind: 'Iron', side: 'sell' } }));
  expect(at('best-offer')).toBeNull();
  expect(at('market-order')!.className).toContain('primary');
});

it('puts empires at War first and says what each would take', () => {
  open(EmpireDiplomacy);
  change((v) => { v.diplomacy.relations = v.diplomacy.relations.map((r) => (r.a === 0 && r.b === 2 ? { ...r, state: 'War' } : r)); });
  const rows = [...host.querySelectorAll('[data-testid="met-empire"]')];
  expect(rows.map((r) => r.getAttribute('data-team'))).toEqual(['2', '1']);
  for (const r of rows) expect(r.querySelector('small')).not.toBeNull();
});

it('says why a material is closed, and gives the Inca their deals without a market', () => {
  open(EmpireTrade, { techs: ['BronzeWorking'] as never });
  expect(text(host.querySelector('.ed-closed'))).toMatch(/can’t trade yet.*You need .+ to trade /);
  expect(at('trade-good-Oil')).toBeNull();
  act(() => root.unmount()); root = createRoot(host);
  open(EmpireTrade, { faction: 'Inca' });
  expect(text()).not.toContain('Buy 10');
  click(at('trade-good-Iron')!);
  expect(host.querySelector('form')).toBeNull();
  expect(text(at('trade-empires'))).toContain('no Gold');
});

it('lists only met empires, with what runs and when it ends, and opens one on its page', () => {
  open(EmpireDiplomacy);
  change((v) => { v.diplomacy.met = [0, 1]; v.diplomacy.gpt_deals = [{ from: 1, to: 0, gold_per_turn: 6, turns_left: 22 } as never]; });
  const rows = [...host.querySelectorAll('[data-testid="met-empire"]')];
  expect(rows).toHaveLength(1);
  expect(text(rows[0]!)).toContain('+6 Gold a turn, 22 turns left');
  expect(text()).toContain('1 empire not met yet.');
  expect(text()).not.toMatch(/Sparta|Leonidas/);
  click(rows[0]!);
  expect(document.activeElement?.textContent).toContain('All empires');
  click(at('make-deal')!);
  expect(state().diplomacyTakeover).toMatchObject({ mode: 'deal', team: 1 });
  expect(host.querySelectorAll('.btn.primary')).toHaveLength(1);
  click(button(/Declare War/));
  expect(state().diplomacyTakeover).toMatchObject({ mode: 'war', team: 1 });
  click(button(/All empires/));
  expect((document.activeElement as HTMLElement).dataset.team).toBe('1');
});

it('tells two empires of one people apart', () => {
  open(EmpireDiplomacy);
  change((v) => { v.players[2]!.faction = 'Rome'; v.diplomacy.met = [0, 1, 2]; v.players.forEach((p) => { p.is_human = p.id === 0; }); });
  const names = [...host.querySelectorAll('.ed-who b')].map((b) => b.textContent);
  expect(names).toHaveLength(2);
  expect(new Set(names).size).toBe(2);
});

it('is opened from anywhere while the panel shows, and leaves the windows alone while it does not', () => {
  open(EmpireTrade);
  expect([showGood('Iron', 'buy'), showEmpire(1)]).toEqual([false, false]);
  expect([state().marketDraft, state().diplomacyTeam]).toEqual([null, null]);
  act(() => useEmpirePanel.setState({ shown: true }));
  act(() => { showGood('Iron', 'sell'); });
  expect([useEmpirePanel.getState().section, state().marketDraft]).toEqual(['Trade', { kind: 'Iron', side: 'sell' }]);
  act(() => { showEmpire(1); });
  expect([useEmpirePanel.getState().section, state().diplomacyTeam]).toEqual(['Diplomacy', 1]);
  const go = (label: string) => act(() => { destinations(state(), () => {}, () => {}).find((d) => d.label === label)!.go(); });
  go('World market');
  expect([useEmpirePanel.getState().section, state().marketDraft, state().diplomacyOpen]).toEqual(['Trade', null, false]);
  go('Diplomacy');
  expect([useEmpirePanel.getState().section, state().diplomacyTeam, state().diplomacyOpen]).toEqual(['Diplomacy', null, false]);
  act(() => useEmpirePanel.setState({ shown: false }));
  go('World market');
  expect([state().diplomacyOpen, state().diplomacyTab]).toEqual([true, 'market']);
});

it('gives no market order on Return while a better offer has the filled button, and still does on a click', () => {
  open(EmpireTrade);
  act(() => useGame.setState({ marketDraft: { kind: 'Machines', side: 'buy' } }));
  expect(at('best-offer')).not.toBeNull();
  expect(host.querySelector('form [type="submit"]')).toBeNull();
  submit();
  expect(orders()).toEqual([]);
  click(at('market-order')!);
  expect(orders()).toEqual([{ type: 'MarketBuy', kind: 'Machines', amount: 10 }]);
});

it('opens a row that names a buyer on that sale', () => {
  open(EmpireTrade);
  expect(text(at('trade-good-Steel'))).toMatch(/Rome pays \d+ Gold for 10/);
  click(at('trade-good-Steel')!);
  expect(state().marketDraft).toEqual({ kind: 'Steel', side: 'sell', amount: 10 });
  expect(text(at('best-offer'))).toMatch(/Rome pays/);
  expect(at('market-standing')).not.toBeNull();
  click(button(/^Buy$/));
  expect(at('market-standing')).toBeNull();
});

it('shows what an empire has free only while it can trade with you', () => {
  open(EmpireDiplomacy);
  act(() => useGame.setState({ diplomacyTeam: 1 }));
  expect(text()).toContain('Free to sell');
  change((v) => { v.diplomacy.relations.find((r) => r.a === 0 && r.b === 1)!.state = 'War'; });
  expect(text()).not.toContain('Free to sell');
});

it('says once that a rival is a human player, and where its terms are set', () => {
  open(EmpireDiplomacy, { rivalHuman: true });
  act(() => useGame.setState({ diplomacyTeam: 1 }));
  expect(text(at('human-rival'))).toBe('Rome is a human player. Make a deal to ask.');
  expect(at('leader-agree')).toBeNull();
  change((v) => { v.players[1]!.faction = 'Mongols'; });
  expect(text(at('human-rival'))).toBe('The Mongols are a human player. Make a deal to ask.');
  act(() => root.unmount()); root = createRoot(host);
  open(EmpireTrade, { rivalHuman: true });
  act(() => useGame.setState({ marketDraft: { kind: 'Iron', side: 'sell' } }));
  expect(text(host.querySelector('[data-testid="empire-price"][data-team="1"]'))).toContain('Human player. Change the terms to make an offer.');
});

it('names the button that is there when one side uses no Gold', () => {
  open(EmpireTrade, { faction: 'Inca' });
  act(() => useGame.setState({ marketDraft: { kind: 'Iron', side: 'sell' } }));
  expect(text(at('trade-empires'))).toContain('You use no Gold. Change the terms to trade goods instead.');
  expect(button(/^Change the terms with Rome/)).toBeTruthy();
  act(() => root.unmount()); root = createRoot(host);
  open(EmpireTrade, { change: (s) => { s.players[1]!.faction = 'Inca'; } });
  act(() => useGame.setState({ marketDraft: { kind: 'Iron', side: 'sell' } }));
  expect(text(at('trade-empires'))).toContain('They use no Gold. Change the terms to trade goods instead.');
  expect(text()).not.toContain('Customize');
});

const OFFER = { kind: 'Trade', gold_per_turn: 0, members: [0, 1], respond_by: 122 };
it('moves an offer out of Needs your decision once it is answered, and counts an accepted trade as certain', () => {
  const setup = (v: PlayerView) => {
    v.diplomacy.proposals = [{ ...OFFER, id: 901, from: 1, to: 0, needs: [0], gold: 40, resources: [{ resource: 'Coal', amount: -10 }] } as never];
    for (const accept of [true, false]) v.diplomacy.actions.push({ order: { type: 'RespondToProposal', proposal: 901, accept }, effective_turn: 121, cost: 0, blocked_reason: null } as never);
  };
  open(EmpireDiplomacy);
  change(setup);
  expect(text()).toContain('Needs your decision');
  // The card says it, so the empire's row does not.
  expect(text(host.querySelector('.ed-met'))).not.toContain('Needs your answer');
  act(() => useGame.setState({ orders: [[{ type: 'RespondToProposal', proposal: 901, accept: true }]] }));
  expect(text()).not.toContain('Needs your decision');
  expect(text(host.querySelector('[aria-label="Your answer"]'))).toContain('Accept');
  act(() => root.render(<Screen Body={EmpireTrade} />));
  expect(at('answer-row')).toBeNull();
  expect(text(at('sure-trades'))).toMatch(/Accepting the trade with Rome.*You give 10 Coal for 40 Gold\./);
  click(button(/^Cancel: Accepting/));
  expect(orders()).toEqual([]);
});

it('withdraws a sent offer from a small link, and takes that back', () => {
  open(EmpireTrade);
  change((v) => {
    v.diplomacy.proposals = [{ ...OFFER, id: 902, from: 0, to: 1, needs: [1], gold: -60, resources: [{ resource: 'Iron', amount: 20 }] } as never];
    v.diplomacy.actions.push({ order: { type: 'WithdrawProposal', proposal: 902 }, effective_turn: 121, cost: 0, blocked_reason: null } as never);
  });
  expect(text(at('waiting-trades'))).toContain('Trade offered to Rome');
  expect(text(at('waiting-trades'))).toContain('You give 20 Iron for 60 Gold. Answer due by turn 122.');
  click(button(/^Withdraw the offer to Rome/));
  expect(orders()).toEqual([{ type: 'WithdrawProposal', proposal: 902 }]);
  expect(text(at('waiting-trades'))).toContain('Withdrawn when you end the turn.');
  click(button(/^Keep the offer to Rome/));
  expect(orders()).toEqual([]);
});

it('opens every locked material’s reason when none can be traded', () => {
  open(EmpireTrade, { techs: [] as never });
  expect(host.querySelector('.ed-goods [data-good]:not([data-good="Food"])')).toBeNull();
  expect(host.querySelector<HTMLDetailsElement>('.ed-closed')!.open).toBe(true);
});

it('never says "you" to somebody who only watches', () => {
  const watch = (Body: typeof EmpireTrade) => {
    open(Body);
    change((v) => { v.diplomacy.gpt_deals = [{ from: 1, to: 0, gold_per_turn: 6, turns_left: 22 } as never]; });
    act(() => useGame.setState({ observer: { ...state().observer, active: true } }));
  };
  const clean = () => expect(text()).not.toMatch(/\byou(r|rs)?\b/i);
  watch(EmpireTrade);
  clean();
  act(() => useGame.setState({ marketDraft: { kind: 'Iron', side: 'sell' } }));
  clean();
  expect(at('market-standing')).toBeNull();
  act(() => root.unmount()); root = createRoot(host);
  watch(EmpireDiplomacy);
  clean();
  act(() => useGame.setState({ diplomacyTeam: 1 }));
  clean();
  expect(text()).toContain('+6 Gold a turn, 22 turns left');
});
