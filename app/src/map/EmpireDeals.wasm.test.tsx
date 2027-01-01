// @vitest-environment happy-dom
// The Trade and Diplomacy sections of the Empire view against the real engine.
import { relationWith } from '../diplomacy';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { renderHook } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { notePointerDown, noteTab } from '../lastInput';
import { goldNextTurn, materialRow, offersWaiting, uncounted } from '../empireOverview';
import { useDealDraft } from '../dealDraft';
import { goldToOffer } from '../deals';
import { freeNow, marketPrice, rulePurchases } from '../market';
import { buildResourceTradeRows, foodLeft } from '../quickTrade';
import { useGame } from '../store';
import { coreFixture } from '../test/coreFixture';
import { FixtureClient, spawnUnit } from '../test/fixtureEngine';
import { marketState } from '../test/marketState';
import type { Order, OrderError, PlayerView } from '../types';
import { destinations, searchDestinations } from '../ui/commandDestinations';
import { QuickTradeView } from '../ui/QuickTradeView';
import { claimTip } from '../ui/Tip';
import { stockpileChips } from '../ui/SupplyChips';
import { pendingSpend } from '../ui/productionPurchases';
import { freeStock } from '../stockpile';
import { fromOffset } from '../hex';
import { useAdvisor } from '../ui/advisorModel';
import { WorldMarket } from '../ui/WorldMarket';
import { imposedPeace, offerAtRisk, runningWith, sureTrades, waitingTrades } from './empireDeals';
import EmpireDiplomacy from './EmpireDiplomacy';
import { showEmpire, showGood, showTrade } from './empireOpen';
import { EmpirePanel } from './EmpirePanel';
import { resetPanel, useEmpirePanel } from './empirePanelShown';
import EmpireTrade from './EmpireTrade';

let host: HTMLDivElement, root: Root, client: FixtureClient;
const state = () => useGame.getState(), view = (): PlayerView => state().views![0]!, orders = (): Order[] => state().orders[0]!;
function Screen({ Body }: { Body: typeof EmpireTrade }) { return <Body view={useGame((s) => s.views![0]!)} />; }
const NONE: never[] = [];
/** The World market window, which stays until the switch is on for everyone. */
const Old: typeof EmpireTrade = ({ view }) => <WorldMarket view={view} orders={useGame((s) => s.orders[0]) ?? NONE} errors={useGame((s) => s.errors[0]) ?? NONE} />;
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
  notePointerDown();
});
afterEach(() => { act(() => root.unmount()); host.remove(); resetPanel(); vi.unstubAllGlobals(); });
const text = (at: Element | null = host) => at!.textContent!.replace(/\u00a0/g, ' ');
const at = (id: string) => host.querySelector(`[data-testid="${id}"]`);
const button = (name: RegExp, within: Element = host) => [...within.querySelectorAll('button')].find((b) => name.test(b.getAttribute('aria-label') ?? b.textContent!))!;
const click = (el: Element) => act(() => { (el as HTMLElement).click(); });
const submit = () => act(() => { host.querySelector('form')!.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })); });
const change = (edit: (v: PlayerView) => void) => act(() => { const v = structuredClone(view()); edit(v); useGame.setState({ views: [v] }); });

it('buys a material at the market, shows it as certain, and takes it back', () => {
  open(EmpireTrade);
  act(() => useGame.setState({ marketDraft: { kind: 'Coal', side: 'buy' } }));
  submit();
  expect(orders()).toEqual([{ type: 'MarketBuy', kind: 'Coal', amount: 10 }]);
  expect(text()).toContain(`Buying 10 Coal for ${marketPrice(view(), 'Coal', 10)!.buy} Gold`);
  noteTab();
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

it('says while buying that the material is also sold every turn, and leads to that sale', () => {
  open(EmpireTrade);
  act(() => useGame.setState({ orders: [[{ type: 'SetSellAbove', kind: 'Iron', above: 150 }]], marketDraft: { kind: 'Iron', side: 'buy' } }));
  expect(text(at('buying-over-sale'))).toBe('You sell all Iron above 150 every turn. Change the sale');
  submit();
  // With the order given, the sale itself is below it.
  expect(at('buying-over-sale')).toBeNull();
  expect(text(at('market-sell'))).toContain('Paused this turn, because you are buying Iron.');
  click(button(/^Change$/));
  expect(text(at('buying-over-sale'))).toContain('every turn, but not this turn.');
  click(button(/^Change the sale$/));
  expect(at('buying-over-sale')).toBeNull();
  expect((at('market-standing')!.querySelector('[type="checkbox"]') as HTMLInputElement).checked).toBe(true);
});

it('with both rules on one material, says everywhere that only what is above the stock it keeps is sold', () => {
  open(EmpireTrade, { change: (s) => { s.players[0]!.stock = { Iron: 120 }; } });
  const both: Order[] = [{ type: 'SetSellAbove', kind: 'Iron', above: 50 }, { type: 'SetStandingBuy', kind: 'Iron', rule: { keep: 100, price: 9 } }];
  act(() => useGame.setState({ orders: [both] }));
  const free = freeNow(view(), both, [], 'Iron'), sold = free - 100;
  expect(sold).toBeGreaterThan(0);
  expect(text(at('trade-good-Iron'))).toContain('Keeps at least 100Sells above 100');
  expect(text(at('sure-trades'))).toMatch(new RegExp(`Selling ${sold} Iron for \\d+ GoldEvery turn, all above 100\\.`));
  act(() => useGame.setState({ marketDraft: { kind: 'Iron', side: 'buy' } }));
  expect(text(at('buying-over-sale'))).toBe('You sell all Iron above 100 every turn. Change the sale');
  click(button(/^Change the sale$/));
  expect(text(at('market-standing-forecast'))).toMatch(new RegExp(`^This turn: ${sold} Iron for \\d+ Gold\\. Sells only above 100, the amount you keep\\.$`));
  act(() => useGame.setState({ observer: { ...state().observer, active: true, perspective: 0 } }));
  expect(text()).toContain('Every turn, all Iron above 100 is sold.');
  expect(text()).not.toMatch(/above 50/);
});

it('counts a rule that keeps a stock wherever a standing sale counts, and every screen says the same', () => {
  open(EmpireTrade, { change: (s) => { s.players[0]!.stock = { Coal: 30, Iron: 160 }; } });
  act(() => useEmpirePanel.setState({ shown: true }));
  const keep: Order = { type: 'SetStandingBuy', kind: 'Coal', rule: { keep: 100, price: 9 } }, sell: Order = { type: 'SetSellAbove', kind: 'Iron', above: 150 };
  const goldBefore = goldNextTurn(view(), [], []).total, was = materialRow(view(), [], [], 'Coal');
  act(() => useGame.setState({ orders: [[keep, sell]] }));
  const { bought, gold } = rulePurchases(view(), orders(), []).get('Coal')!, sold = goldNextTurn(view(), [sell], []).total - goldBefore;
  expect(bought).toBe(50);
  // The list: the window's own mark, the trade among the certain ones, and a way to change the rule.
  expect(text(at('trade-good-Coal'))).toContain('Keeps at least 100');
  expect(text(at('sure-trades'))).toContain(`Buying 50 Coal for ${gold} GoldKeeps at least 100, for up to 9 Gold each.`);
  const row = materialRow(view(), orders(), [], 'Coal'), free = freeNow(view(), orders(), [], 'Coal'), next = goldNextTurn(view(), orders(), []);
  expect(row).toMatchObject({ now: was.now, trades: 50, later: 50, next: was.next + 50 });
  expect(next.total).toBe(goldBefore + sold - gold);
  // What is bought arrives next turn: the same is free in the section, in the top bar and in the window.
  const figures = [...at('trade-good-Coal')!.querySelectorAll('td')].map((d) => d.textContent);
  expect(figures.slice(0, 2)).toEqual([String(free), row.income ? `${row.income > 0 ? '+' : '−'}${Math.abs(row.income)}` : '0']);
  const chip = stockpileChips(view(), orders()).find((c) => c.kind === 'Coal')!;
  expect(chip.free).toBe(free);
  click(button(/^Change the rule that buys Coal/));
  expect(state().marketDraft).toEqual({ kind: 'Coal', side: 'buy' });
  const forecast = text(at('market-keep-forecast'));
  expect(forecast).toBe(`This turn: 50 Coal for ${gold} Gold.`);
  expect(at('market-sell')).toBeNull();
  act(() => root.render(<><WorldMarket view={view()} orders={orders()} errors={[]} /><div id="chip">{chip.tip}</div></>));
  expect(text(at('market-row-Coal'))).toContain('Keeps at least 100');
  expect(at('market-row-Coal')!.querySelector('td')!.textContent).toBe(String(free));
  expect(text(at('market-keep-forecast'))).toBe(forecast);
  expect(text(at('stockpile-rule-purchase'))).toBe('Your market rule will buy50');
  // Refused, the rule buys nothing anywhere.
  const errors: OrderError[] = [{ index: 0, message: 'Not now.' }];
  expect(sureTrades(view(), [keep], errors)).toMatchObject([{ text: 'Can’t keep at least 100 Coal', refused: errors[0]!.message }]);
  expect(materialRow(view(), [keep], errors, 'Coal')).toEqual(was);
  expect(goldNextTurn(view(), [keep], errors).total).toBe(goldBefore);
  // And the turn does what they say.
  client.endTurn({ 0: orders(), 1: [], 2: [] });
  expect(freeStock(client.view(0).stockpiles!.find((s) => s.kind === 'Coal')!)).toBe(row.next);
  expect(client.view(0).economy.gold).toBe(next.total);
});

it('offers a material to an empire at its price, apart from what is certain, or opens the table on those terms', () => {
  open(EmpireTrade);
  act(() => useGame.setState({ marketDraft: { kind: 'Machines', side: 'buy' } }));
  // Rome beats the market, so its offer stands first with the filled button, and the market's is quiet.
  const rome = at('best-offer')!, market = at('market-order')!;
  expect(text(rome)).toMatch(/Rome Peace asks \d+ Gold for 10 Machines.*Gold less than the market/);
  expect(rome.compareDocumentPosition(market) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect([...host.querySelectorAll('.btn.primary')].map((b) => b.getAttribute('aria-label'))).toEqual([expect.stringMatching(/^Offer Rome: buy 10 Machines/)]);
  expect(host.querySelector('[data-testid="empire-price"][data-team="1"]')).toBeNull();
  click(button(/^Change the terms/, rome));
  expect(state().diplomacyTakeover).toMatchObject({ mode: 'deal', team: 1, kind: 'Trade', resources: [{ resource: 'Machines', amount: -10 }] });
  button(/^Offer Rome/, rome).focus();
  click(button(/^Offer Rome/, rome));
  // Sent, it leaves the first place to what can still be done: the market's button. Its row has the Cancel, with the keyboard.
  expect(at('best-offer')).toBeNull();
  expect(at('market-order')!.className).toContain('primary');
  expect(text(host.querySelector('[data-testid="empire-price"][data-team="1"]'))).toContain('Offer Trade to Rome: sent when you end the turn.');
  expect(document.activeElement?.getAttribute('aria-label')).toBe('Cancel the offer to Rome');
  expect(orders()).toMatchObject([{ type: 'ProposeTreaty', to: 1, kind: 'Trade', resources: [{ resource: 'Machines', amount: -10 }] }]);
  click(button(/All materials/));
  expect(at('sure-trades')).toBeNull();
  expect(text(at('waiting-trades'))).toContain('Rome');
  click(button(/^Cancel the offer/));
  expect(orders()).toEqual([]);
});

it('leaves the market first and filled where no empire beats it', () => {
  open(EmpireTrade);
  act(() => useGame.setState({ marketDraft: { kind: 'Iron', side: 'buy' } }));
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
  expect(text()).not.toContain('Price');
  expect(host.querySelector('.ed-news-link')).toBeNull();
  click(at('trade-good-Iron')!);
  expect(host.querySelector('form')).toBeNull();
  expect(text(at('trade-empires'))).toContain('no Gold');
});

it('lists only met empires, with what runs and when it ends, and opens one on its page', () => {
  noteTab();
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

it('is opened from anywhere, and leaves the old windows closed', () => {
  open(EmpireTrade);
  act(() => { showGood('Iron', 'sell'); });
  expect([useEmpirePanel.getState().section, state().marketDraft]).toEqual(['Trade', { kind: 'Iron', side: 'sell' }]);
  act(() => { showEmpire(1); });
  expect([useEmpirePanel.getState().section, state().diplomacyTeam]).toEqual(['Diplomacy', 1]);
  const go = (label: string) => act(() => { destinations(state(), () => {}, () => {}).find((d) => d.label === label)!.go(); });
  go('Sell materials');
  expect([useEmpirePanel.getState().section, useEmpirePanel.getState().side]).toEqual(['Trade', 'sell']);
  click(at('trade-good-Iron')!);
  expect(text(host.querySelector('.trade-subtab[aria-pressed="true"]'))).toBe('Sell');
  go('Trade');
  expect(useEmpirePanel.getState().side).toBeUndefined();
  expect([useEmpirePanel.getState().section, state().marketDraft, state().diplomacyOpen]).toEqual(['Trade', null, false]);
  go('Diplomacy');
  expect([useEmpirePanel.getState().section, state().diplomacyTeam, state().diplomacyOpen]).toEqual(['Diplomacy', null, false]);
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

it.each(['Steel', 'Iron'] as const)('opens %s on the side asked for in the command bar, whoever pays well and whatever sells every turn', (kind) => {
  open(EmpireTrade);
  act(() => useGame.setState({ orders: [[{ type: 'SetSellAbove', kind: 'Iron', above: 150 }]] }));
  expect(text(at(`trade-good-${kind}`))).toMatch(kind === 'Steel' ? /Rome pays/ : /Sells above 150/);
  for (const side of ['buy', 'sell'] as const) {
    act(() => { showTrade(side); });
    click(at(`trade-good-${kind}`)!);
    expect(state().marketDraft).toMatchObject({ kind, side });
    expect(button(side === 'buy' ? /^Buy$/ : /^Sell$/).getAttribute('aria-pressed')).toBe('true');
  }
  // Nothing asked for: the row chooses.
  act(() => { showTrade(); });
  click(at(`trade-good-${kind}`)!);
  expect(state().marketDraft).toMatchObject({ kind, side: 'sell' });
});

it('finds the two rows of Trade by “resources” too', () => {
  open(EmpireTrade);
  const all = destinations(state(), () => {}, () => {});
  expect([searchDestinations(all, 'buy resources')[0]!.label, searchDestinations(all, 'sell resources')[0]!.label]).toEqual(['Buy materials', 'Sell materials']);
  expect(all.find((d) => d.label === 'Buy materials')!.detail).toBe('Trade');
});

it('says what the button for the largest amount does', () => {
  open(EmpireTrade);
  act(() => useGame.setState({ marketDraft: { kind: 'Coal', side: 'buy' } }));
  expect(button(/the most a turn/).textContent).toBe('Buy 50, the most a turn');
});

it('leaves the keyboard where it is for a player who uses the mouse', () => {
  open(EmpireTrade);
  click(at('trade-good-Coal')!);
  expect(document.activeElement).toBe(document.body);
  click(button(/All materials/));
  expect(document.activeElement).toBe(document.body);
});

it('opens a row that names a buyer on that sale', () => {
  open(EmpireTrade);
  // The price in the list is what buying costs, so the line says itself how it compares with selling to the market, in the page's words.
  const [, gold, more] = /Rome pays (\d+) Gold for 10, (\d+ Gold more than the market)/.exec(text(at('trade-good-Steel')))!;
  expect(Number.parseInt(more!, 10)).toBe(Number(gold) - marketPrice(view(), 'Steel', 10)!.sell);
  click(at('trade-good-Steel')!);
  expect(text(at('best-offer'))).toContain(more);
  expect(state().marketDraft).toEqual({ kind: 'Steel', side: 'sell', amount: 10 });
  expect(text(at('best-offer'))).toMatch(/Rome Peace pays/);
  // Each side has the rule that trades that way.
  expect([at('market-sell'), at('market-keep')].map(Boolean)).toEqual([true, false]);
  click(button(/^Buy$/));
  expect([at('market-sell'), at('market-keep')].map(Boolean)).toEqual([false, true]);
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
  // The engine does not know this offer, and its refusal is shown.
  expect(text(at('waiting-trades'))).toContain('No such proposal');
  act(() => useGame.setState({ errors: [[]] }));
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
    act(() => useGame.setState({ observer: { ...state().observer, active: true, perspective: 0 } }));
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

const TRADE_ACTIONS = (v: PlayerView, team: number) => v.diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.to === team && a.order.kind === 'Trade');
/** Every AI empire names this price, for each team. */
const priced = (gold: Record<number, number>) => act(() => useGame.setState({ client: Object.assign(Object.create(client) as FixtureClient, {
  suggestTradeGold: (_me: number, to: number) => ({ gold: gold[view().players[to]!.team]!, acceptable: true, affordable: true }),
}) as never }));
const prices = () => [...host.querySelectorAll('[data-testid="empire-price"]')].map((r) => [Number((r as HTMLElement).dataset.team), (r as HTMLElement).dataset.status]);

it('keeps the first place for the best offer that can still be made', () => {
  open(EmpireTrade, { change: (s) => { s.players[2]!.stock = { Machines: 300 }; } });
  act(() => useGame.setState({ marketDraft: { kind: 'Machines', side: 'buy' } }));
  const market = marketPrice(view(), 'Machines', 10)!.buy!;
  expect(TRADE_ACTIONS(view(), 2)?.blocked_reason ?? null).toBeNull();
  // Both beat the market: once the best is sent, the next best takes its place.
  priced({ 1: market - 20, 2: market - 50 });
  expect((at('best-offer') as HTMLElement).dataset.team).toBe('2');
  click(button(/^Offer Sparta/));
  expect((at('best-offer') as HTMLElement).dataset.team).toBe('1');
  expect(prices()).toEqual([[2, 'queued']]);
  // An offer worse than the market never stands above it, sent or not.
  act(() => useGame.setState({ orders: [[]] }));
  priced({ 1: market + 10, 2: market + 20 });
  expect(at('best-offer')).toBeNull();
  click(button(/^Offer Rome/));
  expect(at('best-offer')).toBeNull();
  expect(at('market-order')!.className).toContain('primary');
});

it('says War, Peace or Alliance beside each empire, and what Gold a turn comes to in all', () => {
  open(EmpireTrade, { change: (s) => { s.players[2]!.stock = { Machines: 300 }; } });
  act(() => useGame.setState({ marketDraft: { kind: 'Machines', side: 'buy' } }));
  // Each Gold a turn is worth 16 at once, so Rome wants 5 a turn.
  change((v) => { v.economy.gold_per_turn.total = 40; v.diplomacy.offer_gpt_cap = 40; });
  act(() => useGame.setState({ client: Object.assign(Object.create(client) as FixtureClient, {
    suggestTradeGold: (_me: number, to: number, _kind: string, gpt = 0) => ({ gold: (to === 1 ? 80 : 160) - 16 * gpt, acceptable: true, affordable: true }),
  }) as never }));
  click(button(/^Gold a turn/));
  const rows = [...host.querySelectorAll<HTMLElement>('[data-testid="empire-price"]')];
  expect(rows.length).toBeGreaterThan(1);
  for (const r of rows) {
    const state = relationWith(view(), Number(r.dataset.team))?.state ?? 'War';
    expect(r.querySelector('.empire-relation')!.textContent).toContain(state);
  }
  expect(text(rows[0]!)).toContain('Asks 5 Gold a turn, 150 Gold over 30 turns');
});

it('puts an empire first where the market can’t trade the amount, and says a price you can’t pay', () => {
  open(EmpireTrade, { change: (s) => { s.players[2]!.stock = { Machines: 300 }; } });
  change((v) => { v.market!.find((m) => m.kind === 'Machines')!.q = 1_000_000; });
  act(() => useGame.setState({ marketDraft: { kind: 'Machines', side: 'buy' } }));
  expect(marketPrice(view(), 'Machines', 10)!.buy).toBeNull();
  priced({ 1: 90, 2: 120 });
  expect(text(at('best-offer'))).toMatch(/Rome Peace asks 90 Gold for 10 Machines.*The market can’t trade this many now/);
  change((v) => { v.economy.gold = 80; });
  expect(at('best-offer')).toBeNull();
  expect(text(host.querySelector('[data-testid="empire-price"][data-team="1"]'))).toContain('Asks 90 Gold. Need 10 more Gold (you have 80).');
});

it('takes no press for a moment on what moves under the pointer, whatever its count, and takes keys', () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
  try {
    open(EmpireTrade);
    act(() => useGame.setState({ marketDraft: { kind: 'Machines', side: 'buy' } }));
    const press = (el: Element, detail: number, clientX = 40) => act(() => { el.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, detail, clientX, clientY: 40 })); }), made = () => orders().map((o) => o.type);
    const again = () => { act(() => { vi.advanceTimersByTime(1000); }); act(() => useGame.setState({ orders: [[]] })); press(button(/^Offer Rome/), 1); };
    press(button(/^Offer Rome/), 1);
    for (const detail of [1, 2]) press(at('market-order')!, detail);
    expect(made()).toEqual(['ProposeTreaty']);
    // A click somewhere else is meant, and so is a key.
    press(at('market-order')!, 1, 300);
    expect(made()).toEqual(['ProposeTreaty', 'MarketBuy']);
    again();
    press(at('market-order')!, 0);
    expect(made()).toEqual(['ProposeTreaty', 'MarketBuy']);
    // After the moment the same place works again.
    again();
    vi.advanceTimersByTime(401);
    press(at('market-order')!, 1);
    expect(made()).toEqual(['ProposeTreaty', 'MarketBuy']);
  } finally { vi.runAllTimers(); vi.useRealTimers(); }
});

it('takes no second press that begins in time and is held, either', () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
  try {
    open(EmpireTrade);
    act(() => useGame.setState({ marketDraft: { kind: 'Machines', side: 'buy' } }));
    const send = (el: Element, type: string, detail = 0) => act(() => { el.dispatchEvent(new MouseEvent(type, { bubbles: true, cancelable: true, detail, clientX: 40, clientY: 40 })); });
    send(button(/^Offer Rome/), 'click', 1);
    send(at('market-order')!, 'pointerdown');
    vi.advanceTimersByTime(2000);
    send(at('market-order')!, 'pointerup'); send(at('market-order')!, 'click', 2);
    expect(orders().map((o) => o.type)).toEqual(['ProposeTreaty']);
  } finally { vi.runAllTimers(); vi.useRealTimers(); }
});

/** A mouse's click at one spot. A browser submits the form once every handler of the click has run; happy-dom does it sooner, so that is held back until then. */
const mouse = (el: Element, detail = 1, x = 40) => act(() => {
  let form: EventTarget | null = null;
  const hold = (e: Event) => { form = e.target; e.preventDefault(); e.stopImmediatePropagation(); };
  window.addEventListener('submit', hold, true);
  el.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, detail, clientX: x, clientY: 40 }));
  window.removeEventListener('submit', hold, true);
  (form as EventTarget | null)?.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
});

it('keeps a purchase when the second click of a double click lands on the Cancel that took its place', () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
  try {
    open(EmpireTrade);
    act(() => useGame.setState({ marketDraft: { kind: 'Coal', side: 'buy' } }));
    const bought = [{ type: 'MarketBuy', kind: 'Coal', amount: 10 }], cancel = () => button(/^Cancel order/);
    // No empire asks less, so this is the form's own button.
    expect((at('market-order') as HTMLButtonElement).type).toBe('submit');
    mouse(at('market-order')!);
    expect(orders()).toEqual(bought);
    mouse(cancel(), 2);
    expect(orders()).toEqual(bought);
    // A key is meant at once, and a click is after the moment.
    mouse(cancel(), 0);
    expect(orders()).toEqual([]);
    act(() => { vi.advanceTimersByTime(1000); });
    mouse(at('market-order')!, 0);
    expect(orders()).toEqual(bought);
    mouse(cancel());
    expect(orders()).toEqual([]);
  } finally { vi.runAllTimers(); vi.useRealTimers(); }
});

it('shows what a turn brings as the Overview does: a dash for nothing', () => {
  open(EmpireTrade);
  change((v) => { for (const s of v.stockpiles!) s.income = { total: s.kind === 'Iron' ? 2 : 0, parts: [] }; });
  expect([...host.querySelectorAll('.ed-goods thead th')].map((h) => h.textContent)).toContain('A turn');
  const rate = (kind: string) => text(host.querySelectorAll(`[data-good="${kind}"] td`)[1]!);
  expect([rate('Iron'), rate('Coal')]).toEqual(['+2', '–']);
});

it('a sale starts at what is free when that is less than ten, and an amount the player gave stays', () => {
  open(EmpireTrade);
  change((v) => { v.market!.find((m) => m.kind === 'Iron')!.can_sell = 6; });
  act(() => useGame.setState({ marketDraft: { kind: 'Iron' } }));
  const amount = () => host.querySelector<HTMLInputElement>('.market-form .market-field input')!.value, sale = () => at('market-order') as HTMLButtonElement;
  expect(amount()).toBe('10');
  click(button(/^Sell$/));
  expect([amount(), sale().disabled, text(sale())]).toEqual(['6', false, expect.stringMatching(/^Sell 6 Iron for/)]);
  click(button(/^Buy$/));
  expect(amount()).toBe('10');
});

it.each(['with a market', 'without a market'])('an offer of all there is, sent without typing, keeps its amount and its Cancel, %s', (market) => {
  open(EmpireTrade, { change: (s) => { s.players[0]!.stock = { Iron: 6 }; } });
  if (market === 'without a market') change((v) => { v.market = []; });
  const amount = () => host.querySelector<HTMLInputElement>('.market-form .market-field input')!.value, cancel = () => button(/^Cancel the offer to Sparta/);
  act(() => useGame.setState({ marketDraft: { kind: 'Iron' } }));
  expect(amount()).toBe('10');
  click(button(/^Sell$/));
  expect(amount()).toBe('6');
  click(button(/^Change the terms with Sparta/));
  expect(state().diplomacyTakeover).toMatchObject({ resources: [expect.objectContaining({ amount: 6 })] });
  act(() => useGame.setState({ diplomacyTakeover: null }));
  click(button(/^Offer Sparta: sell 6 Iron/));
  expect(orders()).toMatchObject([{ type: 'ProposeTreaty', to: 2, kind: 'Trade' }]);
  expect([amount(), !!cancel(), !!button(/^Offer Sparta/)]).toEqual(['6', true, false]);
  click(cancel());
  expect([orders(), amount(), !!button(/^Offer Sparta: sell 6 Iron/)]).toEqual([[], '6', true]);
});

it('with a purchase ordered, Change and then Sell starts at what is free, and keeps an amount the player typed', () => {
  open(EmpireTrade, { change: (s) => { s.players[0]!.stock = { Iron: 6 }; } });
  act(() => useGame.setState({ marketDraft: { kind: 'Iron' } }));
  const amount = () => host.querySelector<HTMLInputElement>('.market-form .market-field input')!.value, sale = () => at('market-order') as HTMLButtonElement;
  click(at('market-order')!);
  expect(orders()).toEqual([{ type: 'MarketBuy', kind: 'Iron', amount: 10 }]);
  click(button(/^Change$/));
  expect(amount()).toBe('10');
  click(button(/^Sell$/));
  expect([amount(), sale().disabled]).toEqual(['6', false]);
  click(button(/^Buy$/));
  expect(amount()).toBe('10');
  click(button(/^10 Iron more/));
  click(button(/^Sell$/));
  expect(amount()).toBe('20');
});

it('with an order given, both rules for every turn are there, and setting one opens no form', () => {
  open(EmpireTrade);
  act(() => useGame.setState({ orders: [[{ type: 'MarketBuy', kind: 'Iron', amount: 1 }]], marketDraft: { kind: 'Iron' } }));
  expect([at('market-ordered'), at('market-keep'), at('market-sell')].every(Boolean)).toBe(true);
  click(at('market-sell')!.querySelector('input[type="checkbox"]')!);
  expect(orders().map((o) => o.type)).toEqual(['MarketBuy', 'SetSellAbove']);
  expect([at('market-form'), !!at('market-ordered'), at('buying-over-sale')]).toEqual([null, true, null]);
  expect(text(at('market-sell'))).toContain('Paused this turn, because you are buying Iron.');
  click(button(/^Change$/));
  expect([at('market-sell'), !!at('market-keep')]).toEqual([null, true]);
});

it('takes every quick click on a stepper, which stays where it was', () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
  try {
    open(EmpireTrade);
    act(() => useGame.setState({ marketDraft: { kind: 'Iron', side: 'sell' } }));
    click(host.querySelector('.market-standing input[type="checkbox"]')!);
    const above = () => (orders()[0] as { above: number }).above, first = above();
    const more = () => [...host.querySelectorAll('.market-standing .gold-step')].at(-1)!;
    for (let i = 1; i <= 6; i++) { mouse(more(), i); act(() => { vi.advanceTimersByTime(200); }); }
    expect(above()).toBe(first + 60);
  } finally { vi.runAllTimers(); vi.useRealTimers(); }
});

it('shows as free what the ticket lets you sell, after sales and open offers', () => {
  open(EmpireTrade);
  const free = () => Number(text(host.querySelector('[data-good="Iron"] td')).replace(',', '')), before = free();
  act(() => useGame.setState({ orders: [[{ type: 'MarketSell', kind: 'Iron', amount: 30 }]] }));
  expect(free()).toBe(before - 30);
  act(() => useGame.setState({ orders: [[]] }));
  change((v) => { v.market!.find((m) => m.kind === 'Iron')!.can_sell = 20; v.diplomacy.proposals = [{ ...OFFER, id: 902, from: 0, to: 1, proposer: 0, needs: [1], resources: [{ resource: 'Iron', amount: before - 20 }] }] as never; });
  expect(free()).toBe(20);
  act(() => useGame.setState({ marketDraft: { kind: 'Iron', side: 'sell', amount: 30 } }));
  expect(text(host.querySelector('.ed-title'))).toContain('Free 20');
  expect(text()).toContain('You have 20 Iron free to sell.');
});

it('says how little is free, not that nobody buys', () => {
  open(EmpireTrade);
  change((v) => { v.diplomacy.spare_supply![0]!.Iron = 5; });
  act(() => useGame.setState({ marketDraft: { kind: 'Iron', side: 'sell' } }));
  expect(text(at('trade-empires'))).toContain('You have only 5 Iron free.');
  expect(text(at('trade-empires'))).not.toMatch(/No empire|can’t trade this/);
});

it('lets the Inca open a good they know and do not hold', () => {
  open(EmpireTrade, { faction: 'Inca' });
  change((v) => { const s = v.stockpiles!.find((x) => x.kind === 'Steel')!; Object.assign(s, { held: 0, revealed: true, income: { total: 0, parts: [] } }); v.stockpiles!.find((x) => x.kind === 'Oil')!.revealed = false; });
  act(() => useGame.setState({ marketDraft: { kind: 'Steel', side: 'buy' } }));
  expect(text(host.querySelector('.ed-title'))).toContain('Steel');
  click(button(/All materials/));
  expect(at('trade-good-Steel')).not.toBeNull();
  expect(text(host.querySelector('.ed-closed'))).toMatch(/can’t trade yet/);
});

it('lists every trade the forecast counts, treaties and Peace included', () => {
  open(EmpireTrade);
  const pay = (payer: number, recipient: number) => ({ payer, recipient, gold: 70 });
  change((v) => { v.diplomacy.proposals = [
    { ...OFFER, kind: 'OpenBorders', id: 903, from: 1, to: 0, needs: [0], gold: 50 },
    { ...OFFER, kind: 'Peace', id: 904, from: 2, to: 0, needs: [0], settlement: { cities: [], claims: [], concession: pay(2, 0) } },
    { ...OFFER, kind: 'Alliance', id: 905, from: 1, to: 0, needs: [0] },
  ] as never; });
  const accept = (id: number): Order => ({ type: 'RespondToProposal', proposal: id, accept: true }), base = goldNextTurn(view(), [], []).total;
  expect(goldNextTurn(view(), [accept(903), accept(904)], []).total).toBe(base + 120);
  expect(sureTrades(view(), [accept(903), accept(904)], []).map((t) => [t.text, t.note])).toEqual([
    ['Accepting Open Borders with Rome', 'You get 50 Gold.'], ['Accepting Peace with Sparta', 'They pay you 70 Gold.']]);
  // A treaty alone moves no Gold or material.
  expect(sureTrades(view(), [accept(905)], [])).toEqual([]);
  const ask: Order[] = [{ type: 'ProposeSettlement', to: 2, cities: [], concession: pay(2, 0) }];
  expect(offersWaiting(ask, [])).toBe(true);
  expect(waitingTrades(view(), ask, [])).toMatchObject([{ team: 2, terms: 'They pay you 70 Gold.', when: 'Sent when you end the turn.' }]);
});

it('never shows a teammate’s tribute as a gain', () => {
  open(EmpireTrade);
  change((v) => {
    v.players[2]!.team = v.team;
    v.diplomacy.concessions = [{ proposal: 7, payer: 2, recipient: 1, gold_per_turn: 5, signed_turn: v.turn - 2, returned: [], gold_each: [5] }] as never;
  });
  const [row] = runningWith(view(), 1).filter((r) => r.goods);
  expect(row).toMatchObject({ gain: null, text: expect.stringMatching(/pays? Rome 5 Gold a turn/) });
  expect(at('running-deals')!.querySelector('.good')).toBeNull();
});

it('gives somebody who watches, and a finished game, nothing to press', () => {
  const offers = (v: PlayerView) => { v.diplomacy.proposals = [
    { ...OFFER, id: 901, from: 1, to: 0, needs: [0], gold: 40 }, { ...OFFER, id: 902, from: 0, to: 1, needs: [1], gold: -60, resources: [{ resource: 'Iron', amount: 20 }] },
  ] as never; };
  for (const end of ['watch', 'finish']) {
    for (const Body of [EmpireTrade, EmpireDiplomacy]) {
      open(Body);
      change((v) => { offers(v); v.players[2]!.team = 0; v.standings = v.standings.filter((x) => x.team !== 2);
        // A build of the empire on the screen lacks Iron: a red mark for its player only.
        const own = v.cities.find((c) => c.owner === 0)!.detail!; own.producing = null; own.production_queue = [own.options[0]!.item]; own.options[0]!.resource_blocker = 'Needs 500 Iron: you have 160.'; if (end === 'finish') v.finished = { winner: 0 } as never; });
      if (end === 'watch') act(() => useGame.setState({ observer: { ...state().observer, active: true } }));
      expect(at('answer-row')).toBeNull();
      expect([...host.querySelectorAll('.bad:not(.te), .strong, .btn, [role="alert"]')].map((e) => e.outerHTML)).toEqual([]);
      expect(text()).not.toMatch(/Your team|You can offer|pays \d+ Gold for 10/);
      if (end === 'watch') expect(text()).not.toMatch(/\byou(r|rs)?\b/i);
      act(() => useGame.setState({ diplomacyTeam: 1 }));
      expect(text()).not.toContain('Free to sell');
      act(() => root.unmount()); root = createRoot(host);
    }
  }
});

it('clears windows and pinned breakdowns off the panel it opens, and finds treaties in Diplomacy', () => {
  open(EmpireTrade);
  act(() => useEmpirePanel.setState({ shown: true }));
  const closed = vi.fn(), over = { diplomacyOpen: true, citiesOpen: true, vpExpanded: true, reportOpen: true, techOpen: true };
  for (const go of [() => showGood('Iron', 'buy'), () => showTrade(), () => showEmpire(1)]) {
    claimTip({ close: closed, mode: () => 'pinned' } as never);
    act(() => { useGame.setState(over); go(); });
    expect(state()).toMatchObject({ diplomacyOpen: false, citiesOpen: false, vpExpanded: false, reportOpen: false, techOpen: false });
  }
  expect(closed).toHaveBeenCalledTimes(3);
  const section = (label: string) => { act(() => { destinations(state(), () => {}, () => {}).find((d) => d.label === label)!.go(); }); return useEmpirePanel.getState().section; };
  expect(['Diplomacy', 'Trade', 'Buy materials', 'Sell materials'].map(section)).toEqual(['Diplomacy', 'Trade', 'Trade', 'Trade']);
});

it('has in God view what is true of every empire, and counts nothing for who only watches', async () => {
  open(EmpirePanel as never);
  change((v) => { v.diplomacy.proposals = [{ ...OFFER, id: 901, from: 1, to: 0, needs: [0], gold: 40 }] as never; });
  act(() => useEmpirePanel.setState({ shown: true, section: 'Trade' }));
  const tabs = () => [...host.querySelectorAll('.ep-nav button')].map((b) => b.textContent);
  expect(tabs()).toEqual(['Overview', expect.stringMatching(/^Cities/), expect.stringMatching(/^Army/), 'Trade', 'Diplomacy1']);
  act(() => useGame.setState({ observer: { ...state().observer, active: true, perspective: 0 } }));
  expect(tabs()).toEqual(['Overview', 'Cities', 'Army', 'Trade', 'Diplomacy']);
  act(() => useGame.setState({ observer: { ...state().observer, perspective: 'god' } }));
  expect(tabs()).toEqual(['Overview', 'Trade', 'Diplomacy']);
  await act(async () => { await import('./EmpireSections'); });
  await vi.waitFor(() => expect(at('empire-trade')).not.toBeNull());
  // Every material with its price, whatever one empire knows, and nothing of one empire's stock or orders.
  expect([...at('empire-trade')!.querySelectorAll('thead th')].map((t) => t.textContent!.trim())).toEqual(['Materials', 'Price']);
  expect(at('empire-trade')!.querySelectorAll('tbody')).toHaveLength(view().market!.length);
  expect([...at('empire-trade')!.querySelectorAll('button')].map((b) => b.textContent)).toEqual(['News']);
  act(() => { showGood('Iron', 'buy'); });
  expect(at('empire-trade')!.querySelectorAll('tbody')).toHaveLength(view().market!.length);
  act(() => { showEmpire(null); });
  await vi.waitFor(() => expect(at('empire-diplomacy')).not.toBeNull());
  change((v) => { v.diplomacy.met = [1, 2]; });
  const list = [...host.querySelectorAll('[data-testid="met-empire"]')];
  expect(list).toHaveLength(view().players.filter((p) => p.alive).length);
  expect(host.querySelectorAll('.relations-table tbody tr')).toHaveLength(list.length);
  expect(host.textContent).not.toMatch(/\byou(rs?)?\b/i);
  // The empire the view is taken from has its page too.
  change((v) => { v.diplomacy.relations = [{ a: 0, b: 1, state: 'Alliance', effective_turn: 9 }, { a: 0, b: 2, state: 'War', effective_turn: 30 }] as never; });
  act(() => { showEmpire(0); });
  expect([...host.querySelectorAll('.ed-stands p')].map((p) => p.textContent)).toEqual([expect.stringMatching(/^At War with .* since turn 30\.$/), expect.stringMatching(/^Allied with .* since turn 9\.$/)]);
  expect(host.textContent).not.toMatch(/\byou(rs?)?\b/i);
  expect([...host.querySelectorAll('.ep-body button')].map((b) => b.textContent)).toEqual(['‹ All empires', 'Show on map']);
});

/** Sends offers to human rivals, who don't answer at once, so they wait over a turn end. */
const sent = (offers: Order[], options: Parameters<typeof marketState>[0] = {}) => {
  open(EmpireTrade, { rivalHuman: true, ...options });
  expect(client.validate(0, offers)).toEqual([]);
  client.endTurn({ 0: offers, 1: [], 2: [] });
  act(() => useGame.setState({ views: [client.view(0)], orders: [[]] }));
  expect(view().diplomacy.proposals).toHaveLength(offers.length);
};

it('counts a market trade, a signed Peace, an open offer and an upgrade once each, as the engine does', () => {
  // A Peace from last turn takes 4 Oil a turn, and nothing brings any in.
  sent([{ type: 'ProposeTreaty', to: 1, kind: 'Trade', gold: -60, resources: [{ resource: 'Oil', amount: 5 }] }], { change: (s) => {
    s.players[0]!.stock = { Oil: 64, Machines: 60 };
    spawnUnit(s, 0, 'Cavalry', fromOffset(5, 9), false);
    Object.assign(s.diplomacy, { concessions: [{ proposal: 0, signed_turn: 119, payer: 0, recipient: 1, resource: { resource: 'Oil', amount: 4 }, returned: [0], paid: [4] }] });
  } });
  const unit = view().units.find((u) => u.kind === 'Cavalry')!, upgrade = { type: 'UpgradeUnit' as const, unit: unit.id };
  const oil = (rows = view().stockpiles!) => rows.find((s) => s.kind === 'Oil')!;
  expect([oil().held, oil().peace_reserve]).toEqual([60, 4]);
  const takes = unit.upgrade_supply_needs!.find((c) => c.kind === 'Oil')!.amount, save = client.save();
  expect(takes).toBeGreaterThan(0);
  const sale: Order = { type: 'MarketSell', kind: 'Oil', amount: 6 }, buy: Order = { type: 'MarketBuy', kind: 'Oil', amount: 7 };
  const other: Order = { type: 'ProposeTreaty', to: 2, kind: 'Trade', resources: [{ resource: 'Oil', amount: 3 }] };
  for (const [list, sold, bought, gives] of [[[], 0, 0, 0], [[sale], 6, 0, 0], [[buy], 0, 7, 0], [[other], 0, 0, 3], [[sale, other], 6, 0, 3]] as const) {
    const all = [...list, upgrade] as Order[];
    client.load(save);
    expect(client.validate(0, all)).toEqual([]);
    // Free: the stock less the Peace, the sale, the upgrade and both offers. What is bought comes next turn.
    const free = 60 - 4 - sold - 5 - gives;
    expect(freeNow(view(), [...list], [], 'Oil')).toBe(free);
    expect(freeNow(view(), all, [], 'Oil')).toBe(free - takes);
    // The upgrade's own card starts from the same number, with or without its order.
    for (const now of [pendingSpend(view(), [...list]).available(upgrade), pendingSpend(view(), all).available(upgrade, list.length)]) {
      const row = oil(now.stock);
      expect(freeStock(row) - (row.in_offers ?? 0)).toBe(free);
    }
    const m = materialRow(view(), all, [], 'Oil');
    expect([m.trades, m.later]).toEqual([bought - sold, bought]);
    const gold = goldNextTurn(view(), all, []).total;
    client.endTurn({ 0: all, 1: [], 2: [] });
    expect(freeStock(oil(client.view(0).stockpiles!))).toBe(m.next);
    expect(client.view(0).economy.gold).toBe(gold);
    expect(m.next).toBe(60 - 4 - 4 - sold + bought - takes);
    // And over the next turns: what the top bar's stock, and the card's without the upgrade, say will be free then.
    const bar = oil(pendingSpend(view(), all).forecast()), card = oil(pendingSpend(view(), [...list]).available(upgrade).stock);
    const ahead = (played: Order[]) => { client.load(save); return [0, 1, 2, 3].map((turn) => { client.endTurn({ 0: turn ? [] : played, 1: [], 2: [] }); return freeStock(oil(client.view(0).stockpiles!)); }); };
    expect(ahead(all).map((n, i) => n - bar.coming[i]!)).toEqual(Array(4).fill(freeStock(bar)));
    // The older offer is kept back from what is free, but it has not gone: the stock to come still has it.
    expect(ahead([...list]).map((n, i) => n - gives - card.coming[i]!)).toEqual(Array(4).fill(freeStock(card)));
  }
});

it('frees what an open offer kept on the turn after its last one to be answered', () => {
  sent([{ type: 'ProposeTreaty', to: 1, kind: 'Trade', gold: -60, resources: [{ resource: 'Oil', amount: 5 }] }]);
  const last = view().diplomacy.proposals[0]!.respond_by, stock = () => freeStock(view().stockpiles!.find((s) => s.kind === 'Oil')!);
  expect(last).toBeGreaterThan(view().turn);
  const kept: number[] = [];
  while (view().turn <= last + 1) {
    kept.push(stock() - freeNow(view(), [], [], 'Oil'));
    expect(view().diplomacy.proposals).toHaveLength(view().turn <= last ? 1 : 0);
    const next = materialRow(view(), [], [], 'Oil').next;
    client.endTurn({ 0: [], 1: [], 2: [] });
    act(() => useGame.setState({ views: [client.view(0)], orders: [[]] }));
    // The offer running out moves no stock.
    expect(stock()).toBe(next);
  }
  expect(kept).toEqual([...Array(kept.length - 1).fill(5), 0]);
});

it('says the same number is free in Trade, the top bar, the Overview and the World market, and it adds up', () => {
  sent([{ type: 'ProposeTreaty', to: 1, kind: 'Trade', gold: -60, resources: [{ resource: 'Iron', amount: 30 }] }]);
  const held = view().stockpiles!.find((s) => s.kind === 'Iron')!.held, sale: Order[] = [{ type: 'MarketSell', kind: 'Iron', amount: 20 }];
  for (const [list, free] of [[[], held - 30], [sale, held - 50]] as const) {
    act(() => useGame.setState({ orders: [[...list]] }));
    const chip = stockpileChips(view(), list)[0]!;
    expect([chip.kind, chip.free, freeNow(view(), list, [], 'Iron')]).toEqual(['Iron', free, free]);
    expect(chip.label).toContain(`${free} free`);
    const trade = text(host.querySelector('[data-good="Iron"] td'));
    act(() => root.render(<WorldMarket view={view()} orders={orders()} errors={[]} />));
    const market = text(host.querySelector('[data-testid="market-row-Iron"] td'));
    act(() => { useEmpirePanel.setState({ shown: true, section: 'Overview' }); root.render(<Screen Body={EmpirePanel as never} />); });
    const row = [...host.querySelectorAll('[data-material="Iron"] td')].map((c) => text(c));
    act(() => root.render(<div>{chip.tip}</div>));
    const lines = [...host.querySelectorAll('.bd-row')].slice(0, list.length + 3).map((l) => text(l));
    act(() => root.render(<Screen Body={EmpireTrade} />));
    expect([trade, market, row[0]]).toEqual([`${free}`, `${free}`, `${free}`]);
    expect(lines).toEqual([`You have${held}`, ...(list.length ? ['Selling this turn−20'] : []), 'Promised in offers−30', `Free to spend${free}`]);
    // The forecast starts from the whole stock: an offer that waits takes nothing off, and a sale only once.
    const next = materialRow(view(), list, [], 'Iron');
    expect(next.next).toBe(held + next.income - (list.length ? 20 : 0));
    expect(row[2]).toBe('–');
  }
});

it('lets earlier offers’ Gold be offered again where the engine does, and says that one may lapse', () => {
  const poor = (s: ReturnType<typeof marketState>) => { s.players[0]!.gold = 1_000; s.players[2]!.stock = { Machines: 300 }; };
  sent([{ type: 'ProposeTreaty', to: 1, kind: 'Trade', gold: 900, resources: [{ resource: 'Iron', amount: -5 }] }], { change: poor });
  const again: Order = { type: 'ProposeTreaty', to: 2, kind: 'Trade', gold: 500, resources: [{ resource: 'Machines', amount: -10 }] };
  expect(client.validate(0, [again])).toEqual([]);
  expect(goldToOffer(view(), [])).toBe(view().economy.gold);
  // Beside a Peace that pays for cities the engine counts them.
  expect(goldToOffer(view(), [{ type: 'ProposeSettlement', to: 2, cities: [], concession: { payer: 0, recipient: 2, gold: 0 } } as Order])).toBe(view().economy.gold - 900);
  // At the market it is paid first. Beside an offer, either can be the one that lapses: it depends on who accepts first.
  act(() => useGame.setState({ marketDraft: { kind: 'Machines', side: 'buy' } }));
  expect(marketPrice(view(), 'Machines', 10)!.buy!).toBeGreaterThan(view().economy.gold - 900);
  expect(text(host.querySelector('[aria-label="Trade"]'))).toContain('This may leave too little Gold for an offer you made. An offer lapses if you can’t pay when it is accepted.');
  expect(offerAtRisk(view(), [], 500)).toBe('You may not have enough Gold for all your offers. An offer lapses if you can’t pay when it is accepted.');
  // One you take back this turn is no longer promised.
  expect(offerAtRisk(view(), [{ type: 'WithdrawProposal', proposal: view().diplomacy.proposals[0]!.id } as Order], 500)).toBeNull();
  change((v) => { v.economy.gold = 5_000; });
  expect(text()).not.toContain('lapses if you can’t pay');
});

it.each([[1, 2], [2, 1]])('pays the offer that is accepted first, whichever was made first: empire %i, then %i', (first, then) => {
  const offers: Record<number, Order> = {
    1: { type: 'ProposeTreaty', to: 1, kind: 'Trade', gold: 900, resources: [{ resource: 'Iron', amount: -5 }] },
    2: { type: 'ProposeTreaty', to: 2, kind: 'Trade', gold: 500, resources: [{ resource: 'Machines', amount: -10 }] },
  };
  sent([offers[1]!], { change: (s) => { s.players[0]!.gold = 1_000; s.players[2]!.stock = { Machines: 300 }; } });
  expect(client.validate(0, [offers[2]!])).toEqual([]);
  client.endTurn({ 0: [offers[2]!], 1: [], 2: [] });
  const accept = (by: number) => {
    const p = client.view(0).diplomacy.proposals.find((x) => x.to === by), before = client.view(0).economy.gold;
    client.endTurn({ 0: [], 1: [], 2: [], ...(p ? { [by]: [{ type: 'RespondToProposal', proposal: p.id, accept: true }] } : {}) });
    return before - client.view(0).economy.gold;
  };
  const gold = (offers[first] as { gold: number }).gold;
  expect(client.view(0).diplomacy.proposals).toHaveLength(2);
  expect(accept(first)).toBeGreaterThan(gold - 50);
  // Its turn comes too late: nothing is paid.
  expect(accept(then)).toBeLessThanOrEqual(0);
});

it('warns about the whole price of a purchase made larger, or made of a sale, and keeps the warning once it is ordered', () => {
  sent([{ type: 'ProposeTreaty', to: 1, kind: 'Trade', gold: 700, resources: [{ resource: 'Iron', amount: -5 }] }], { change: (s) => { s.players[0]!.gold = 1_000; } });
  const warned = () => text(host.querySelector('[aria-label="Trade"]')).includes('This may leave too little Gold for an offer you made.'), left = view().economy.gold - 700;
  const price = (n: number) => marketPrice(view(), 'Machines', n)!.buy!;
  expect([price(1) <= left, price(20) > left, price(20) <= view().economy.gold]).toEqual([true, true, true]);
  const ask = (order: Order, amount: number) => act(() => useGame.setState({ orders: [[order]], marketDraft: { kind: 'Machines', side: 'buy', amount } }));
  ask({ type: 'MarketBuy', kind: 'Machines', amount: 1 }, 1);
  expect(warned()).toBe(false);
  ask({ type: 'MarketBuy', kind: 'Machines', amount: 1 }, 20);
  expect(warned()).toBe(true);
  ask({ type: 'MarketSell', kind: 'Machines', amount: 1 }, 20);
  expect(warned()).toBe(true);
  submit();
  expect(orders()).toEqual([{ type: 'MarketBuy', kind: 'Machines', amount: 20 }]);
  expect(at('market-ordered')).not.toBeNull();
  expect(warned()).toBe(true);
});

it('says only why an offer is refused once the host’s answer arrives, here and in the old window', () => {
  open(EmpireTrade);
  priced({ 1: -9, 2: -9 });
  const food = (to: number, n: number): Order => ({ type: 'ProposeTreaty', to, kind: 'Trade', food_per_turn: n }), most = view().diplomacy.exportable_food!.find(([id]) => id === 2)![1];
  const queued = [food(1, most - 1), food(2, 2)], why = client.validate(0, queued);
  expect(why).toMatchObject([{ index: 1 }]);
  // A guest's own engine says nothing until the host does.
  const guest = (errors: OrderError[]) => act(() => useGame.setState({ orders: [queued], errors: [errors], client: Object.assign(Object.create(useGame.getState().client!), { validate: () => [] }), marketDraft: { kind: 'Food', side: 'sell', amount: 2 } }));
  guest([]);
  const sparta = () => host.querySelector('[data-testid="empire-price"][data-team="2"]')!;
  expect(text(sparta())).toMatch(/Your offer is ready\..*You can send up to \d+ Food a turn.*sent when you end the turn/);
  guest(why);
  expect(text(sparta())).toMatch(new RegExp(`Sparta Peace${why[0]!.message}Cancel$`));
  // The same offer for another amount: that one can still be made, and the refused one is named.
  act(() => useGame.setState({ marketDraft: { kind: 'Food', side: 'sell', amount: 1 } }));
  expect(text(sparta())).toContain(`Offer Trade to Sparta: ${why[0]!.message}`);
  expect(text(sparta())).not.toMatch(/sent when you end the turn|You can send up to/);
  act(() => root.render(<Screen Body={EmpireDiplomacy} />));
  expect(text(host.querySelector('[data-testid="met-empire"][data-team="2"]'))).toContain('Can’t be sent: Offer Trade to Sparta');
  act(() => { useGame.setState({ dealsTab: 'sell' }); root.render(<QuickTradeView view={view()} orders={orders()} unmetCount={0} onOpenDeal={() => undefined} />); });
  click(at('trade-res-food')!);
  const old = () => text(host.querySelector('[data-testid="trade-res-row"][data-team="2"]'));
  expect(old()).toContain(why[0]!.message);
  expect(old()).not.toMatch(/✓|Queued|You can send up to/);
});

it('says nothing arrives of a purchase that is refused', () => {
  open(EmpireTrade);
  const order: Order = { type: 'MarketBuy', kind: 'Coal', amount: 10 };
  act(() => useGame.setState({ orders: [[order]], errors: [[{ index: 0, message: 'Not enough Gold' }]] }));
  expect(text(at('trade-good-Coal'))).toContain('Can’t buy 10');
  act(() => useGame.setState({ marketDraft: { kind: 'Coal' } }));
  expect(text(at('market-ordered'))).toContain('Not enough Gold');
  expect(text(at('market-ordered'))).not.toContain('Arrives next turn.');
});

it('lets a refused order neither take Gold or stock nor pause a standing sale', () => {
  open(EmpireTrade, { change: (s) => { s.players[2]!.stock = { Machines: 300 }; } });
  const rule: Order = { type: 'SetSellAbove', kind: 'Iron', above: 100 }, buy: Order = { type: 'MarketBuy', kind: 'Iron', amount: 10 };
  const sell: Order = { type: 'MarketSell', kind: 'Iron', amount: 30 }, refuse = (...list: Order[]) => act(() => useGame.setState({ orders: [list], errors: [[{ index: 0, message: 'Not now.' }]] }));
  act(() => useGame.setState({ orders: [[rule]], marketDraft: { kind: 'Iron', side: 'sell' } }));
  const forecast = text(at('market-standing-forecast'));
  for (const [order, words] of [[buy, 'Can’t buy 10 Iron'], [sell, 'Can’t sell 30 Iron']] as const) {
    act(() => useGame.setState({ marketDraft: null }));
    refuse(order, rule);
    act(() => useGame.setState({ marketDraft: { kind: 'Iron' } }));
    if (order === sell) expect(text(at('market-standing-forecast'))).toBe(forecast);
    expect(text(at('market-ordered'))).toContain(words);
    expect(sureTrades(view(), orders(), state().errors[0]!).map((t) => t.text)).toEqual([expect.stringContaining(words), expect.stringMatching(/^Selling/)]);
  }
  // What a refused offer promises is still free to offer.
  const offer: Order = { type: 'ProposeTreaty', to: 1, kind: 'Trade', gold: view().economy.gold, resources: [{ resource: 'Iron', amount: 10 }] }, why: OrderError[] = [{ index: 0, message: 'Not now.' }];
  const row = (errors: OrderError[]) => buildResourceTradeRows(view(), [offer], client, 'buy', 'Machines', 'lump', undefined, 10, errors).find((r) => r.team === 2)!;
  expect(row([]).canQuickOffer).toBe(false);
  expect(row(why).canQuickOffer).toBe(buildResourceTradeRows(view(), [], client, 'buy', 'Machines', 'lump', undefined, 10).find((r) => r.team === 2)!.canQuickOffer);
  expect(row(why).canQuickOffer).toBe(true);
  act(() => useGame.setState({ orders: [[offer]], errors: [why] }));
  const { result, unmount } = renderHook(() => useDealDraft(view(), 2, { kind: 'Trade', gold: 50 }));
  expect(result.current.blocked ?? '').not.toMatch(/Gold/);
  unmount();
});

it('says once, beside the agreement, why an offer can’t be sent', () => {
  open(EmpireDiplomacy);
  const offer: Order = { type: 'ProposeTreaty', to: 1, kind: 'Alliance' };
  act(() => { useGame.setState({ orders: [[offer]], errors: [[{ index: 0, message: 'Not now.' }]] }); });
  // The list of empires has no cell for it, so the reason stands under the list.
  expect(text().split('Not now.').length - 1).toBe(1);
  click(host.querySelector('[data-testid="met-empire"][data-team="1"]')!);
  const cell = host.querySelector('[data-testid="trade-cell"][data-status="queued"]')!;
  expect(cell.classList).toContain('refused');
  expect(text(cell)).toMatch(/Can’t be sent.*Not now\.$/);
  expect(text().split('Not now.').length - 1).toBe(1);
});

it('says it may leave too little Gold once on a page', () => {
  sent([{ type: 'ProposeTreaty', to: 1, kind: 'Trade', gold: 900, resources: [{ resource: 'Iron', amount: -5 }] }], { change: (s) => { s.players[0]!.gold = 1_000; s.players[2]!.stock = { Machines: 300 }; } });
  // 100 Gold is left, so Sparta's price and the market's are both too much.
  change((v) => { v.economy.gold = 1_000; for (const p of v.players) if (p.id !== 0) p.is_human = false; });
  priced({ 1: 150, 2: 150 });
  act(() => useGame.setState({ marketDraft: { kind: 'Machines', side: 'buy' } }));
  const warnings = () => (text().match(/may leave too little Gold|may not have enough Gold for all/g) ?? []).length;
  expect(marketPrice(view(), 'Machines', 10)!.buy!).toBeGreaterThan(100);
  expect(text(at('best-offer'))).toMatch(/Sparta (War|Peace) asks 150 Gold/);
  expect(warnings()).toBe(1);
  // A purchase the engine refuses takes no Gold.
  act(() => useGame.setState({ orders: [[{ type: 'MarketBuy', kind: 'Machines', amount: 10 }]], errors: [[{ index: 0, message: 'Not now.' }]] }));
  act(() => useGame.setState({ marketDraft: null }));
  act(() => useGame.setState({ marketDraft: { kind: 'Machines' } }));
  expect(text(at('market-ordered'))).toContain('Can’t buy 10 Machines');
  priced({ 1: 2_000, 2: 2_000 });
  // Only Sparta's price still does, in its row.
  expect(at('best-offer')).toBeNull();
  expect(text()).not.toContain('This may leave too little Gold');
  expect(warnings()).toBe(1);
});

it('warns about a purchase that can be made after a sale of the same amount was refused', () => {
  sent([{ type: 'ProposeTreaty', to: 1, kind: 'Trade', gold: 900, resources: [{ resource: 'Iron', amount: -5 }] }], { change: (s) => { s.players[0]!.gold = 1_000; s.players[0]!.stock = { ...s.players[0]!.stock, Machines: 4 }; } });
  change((v) => { v.economy.gold = 1_000; });
  const sale: Order = { type: 'MarketSell', kind: 'Machines', amount: 10 }, errors = client.validate(0, [sale]);
  expect(errors).toMatchObject([{ index: 0 }]);
  expect(client.validate(0, [{ ...sale, type: 'MarketBuy' }])).toEqual([]);
  act(() => useGame.setState({ orders: [[sale]], errors: [errors], marketDraft: { kind: 'Machines', side: 'buy', amount: 10 } }));
  expect(text()).toContain('This may leave too little Gold for an offer you made.');
});

it('keeps an offer waiting, and its answer to cancel, when accepting it is refused', () => {
  open(EmpireDiplomacy);
  change((v) => {
    v.diplomacy.proposals = [{ ...OFFER, id: 901, from: 1, to: 0, needs: [0], gold: 40, resources: [{ resource: 'Coal', amount: -10 }] } as never];
    for (const accept of [true, false]) v.diplomacy.actions.push({ order: { type: 'RespondToProposal', proposal: 901, accept }, effective_turn: 121, cost: 0, blocked_reason: null } as never);
  });
  act(() => useGame.setState({ orders: [[{ type: 'RespondToProposal', proposal: 901, accept: true }]], errors: [[{ index: 0, message: 'You have no Coal to give.' }]] }));
  const line = at('diplomacy-queued')!;
  expect(text(line)).toBe(' Accept Trade: not possible. You have no Coal to give. Cancel');
  expect(line.querySelector('.diplomacy-queued-check')).toBeNull();
  expect(line.classList.contains('bad')).toBe(true);
  click(button(/^Cancel$/, line));
  expect(orders()).toEqual([]);
  expect(at('diplomacy-queued')).toBeNull();
  expect(text()).toContain('Needs your decision');
  expect(at('answer-open')).not.toBeNull();
});

it('names the order a refusal is about, and keeps it off the page of another empire', () => {
  open(EmpireDiplomacy);
  const why = 'An offer can carry at most 999 Gold.', war = view().diplomacy.actions.find((a) => a.order.type === 'DeclareWar' && a.order.against === 2)!.order;
  act(() => useGame.setState({ orders: [[{ type: 'ProposeTreaty', to: 2, kind: 'Trade', gold: 1_000 }, war]], errors: [[{ index: 0, message: why }, { index: 1, message: 'Not now.' }]] }));
  const red = () => [...host.querySelectorAll('.order-error')].map((e) => text(e));
  expect(red()).toEqual([`Offer Trade to Sparta: ${why} Cancel`, 'Declare War on Sparta: Not now. Cancel']);
  act(() => useGame.setState({ diplomacyTeam: 1 }));
  expect(red()).toEqual([]);
  // On its own page the reason needs no name, and the War says its own beside its Cancel.
  act(() => useGame.setState({ diplomacyTeam: 2 }));
  expect(red()).toEqual([`${why} Cancel`]);
  expect(text(at('diplomacy-queued')).trim()).toBe('Declare War: not possible. Not now. Cancel');
});

it('lets a Peace carry the Food the engine takes, beside Food for another empire', () => {
  open(EmpireTrade);
  client.endTurn({ 0: [{ type: 'DeclareWar', against: 2 }], 1: [], 2: [] });
  for (let i = 0; i < 12 && client.view(0).diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.kind === 'Peace' && a.order.to === 2)?.blocked_reason !== null; i++) client.endTurn({ 0: [], 1: [], 2: [] });
  const v = client.view(0), queued: Order[] = [{ type: 'ProposeTreaty', to: 1, kind: 'Trade', food_per_turn: 1 }], peace = (n: number): Order => ({ type: 'ProposeTreaty', to: 2, kind: 'Peace', food_per_turn: n });
  expect(client.validate(0, [...queued, peace(1)])).toEqual([]);
  act(() => useGame.setState({ views: [v], orders: [queued], errors: [[]] }));
  const { result, unmount } = renderHook(() => useDealDraft(v, 2, { kind: 'Peace', food: 1 }));
  expect(result.current.kind).toBe('Peace');
  expect(result.current.blocked).toBeNull();
  // And no more than it takes.
  const spare = result.current.ourFood!.spare!;
  expect([client.validate(0, [...queued, peace(spare)]).length, client.validate(0, [...queued, peace(spare + 1)]).length]).toEqual([0, 1]);
  unmount();
});

it('offers only the Food the engine lets go beside this turn’s other offers', () => {
  open(EmpireTrade);
  priced({ 1: -9, 2: -9 });
  const most = view().diplomacy.exportable_food!.find(([id]) => id === 2)![1], food = (to: number, n: number): Order => ({ type: 'ProposeTreaty', to, kind: 'Trade', food_per_turn: n });
  expect(most).toBeGreaterThan(3);
  const queued = [food(1, most - 2)];
  // One road network, one harvest.
  expect([client.validate(0, [...queued, food(2, 2)]).length, client.validate(0, [...queued, food(2, 3)]).length]).toEqual([0, 1]);
  expect(foodLeft(view(), queued, client, 2, [{ id: 2 }])).toBe(2);
  // A new offer to the same empire replaces its own.
  expect(foodLeft(view(), queued, client, 1, [{ id: 1 }])).toBe(most);
  // Another network has its own harvest: whatever the engine takes stays on offer.
  expect(foodLeft(view(), queued, { validate: () => [] }, 2, [{ id: 2 }])).toBe(most);
  expect(foodLeft(view(), [food(1, most)], client, 2, [{ id: 2 }])).toBe(0);
  act(() => useGame.setState({ orders: [queued], marketDraft: { kind: 'Food', side: 'sell', amount: 3 } }));
  const sparta = () => host.querySelector('[data-testid="empire-price"][data-team="2"]')!;
  expect(text(sparta())).toContain('You can supply up to 2 Food a turn.');
  expect(button(/^Offer/, sparta())).toBeUndefined();
  act(() => useGame.setState({ marketDraft: { kind: 'Food', side: 'sell', amount: 2 } }));
  expect(text(sparta())).toContain('You can send up to 2 Food a turn');
  click(button(/^Offer/, sparta()));
  expect(client.validate(0, orders())).toEqual([]);
});

it('opens the side it is asked for, every time it is asked', () => {
  open(EmpireTrade);
  const side = () => [...host.querySelectorAll('.trade-subtab')].find((b) => b.getAttribute('aria-pressed') === 'true')!.textContent;
  for (const good of ['Iron', 'Food'] as const) {
    act(() => { showGood(good, 'buy'); });
    click(button(/^Sell$/));
    expect(side()).toBe('Sell');
    act(() => { showGood(good, 'buy'); });
    expect(side()).toBe('Buy');
  }
});

it('takes the best price among the answers that are in', () => {
  open(EmpireTrade, { change: (s) => { s.players[2]!.stock = { Machines: 300 }; } });
  const gold: Record<number, number> = { 1: 120, 2: 90 };
  act(() => useGame.setState({ client: Object.assign(Object.create(client) as FixtureClient, {
    suggestTradeGold: (_me: number, to: number) => (gold[to] === undefined ? undefined : { gold: gold[to], acceptable: true, affordable: true }),
  }) as never }));
  // A third rival, whose price has not come yet.
  change((v) => {
    v.players.push({ ...v.players[2]!, id: 3, team: 3, name: 'Xerxes' });
    v.standings.push({ ...v.standings.find((x) => x.team === 2)!, team: 3 });
    v.diplomacy.met?.push(3);
    v.diplomacy.commercial_partners?.push(3);
    v.diplomacy.relations.push({ ...v.diplomacy.relations.find((r) => r.a === 0 && r.b === 2)!, b: 3 });
    v.diplomacy.spare_supply![3] = { ...v.diplomacy.spare_supply![2]! };
    v.market!.find((m) => m.kind === 'Machines')!.q = 1_000_000;
  });
  act(() => useGame.setState({ marketDraft: { kind: 'Machines', side: 'buy' } }));
  expect(buildResourceTradeRows(view(), [], state().client, 'buy', 'Machines', 'lump').map((r) => [r.team, r.status])).toEqual([[1, 'willing'], [2, 'willing'], [3, 'no_quotes']]);
  expect((at('best-offer') as HTMLElement).dataset.team).toBe('2');
});

it('lists a Peace nobody can refuse apart from the offers that wait', () => {
  open(EmpireTrade);
  const peace = { type: 'ProposeSettlement', to: 2, cities: [], concession: { payer: 2, recipient: 0, gold: 70 }, impose: true } as Order;
  expect(waitingTrades(view(), [peace], [])).toEqual([]);
  expect(imposedPeace(view(), [peace], [])).toMatchObject([{ team: 2, when: 'Happens when you end the turn.' }]);
  expect(uncounted([peace], [])).toBe('What a Peace you impose brings or costs is not counted.');
  act(() => useGame.setState({ orders: [[peace]] }));
  expect(at('waiting-trades')).toBeNull();
  expect(text(at('imposed-peace'))).toMatch(/^Peace you imposeIt can’t be refused\. Not counted in next turn’s figures\./);
  click(button(/^Cancel: /));
  expect(orders()).toEqual([]);
});

it('lets an order use what an offer promises, and the offer then lapses', () => {
  sent([{ type: 'ProposeTreaty', to: 1, kind: 'Trade', gold: -60, resources: [{ resource: 'Steel', amount: 10 }] }], { change: (s) => { s.players[0]!.stock = { Steel: 10 }; } });
  act(() => useGame.setState({ marketDraft: { kind: 'Steel', side: 'sell' } }));
  expect(text(at('empire-trade'))).toContain('10 promised in offers.');
  act(() => root.render(<div>{stockpileChips(view(), [], []).find((c) => c.kind === 'Steel')!.tip}</div>));
  expect(text()).toContain('A build can still use what you promised. An offer lapses if you don’t have enough when it is accepted.');
  const siege: Order[] = [{ type: 'UpgradeSiege', unit: view().units.find((u) => u.owner === 0)!.id }, { type: 'MarketBuy', kind: 'Coal', amount: 1 }], id = view().diplomacy.proposals[0]!.id;
  expect(client.validate(0, siege)).toEqual([]);
  client.endTurn({ 0: siege, 1: [], 2: [] });
  expect(client.view(0).diplomacy.proposals).toHaveLength(1);
  const { events } = client.endTurn({ 0: [], 1: [{ type: 'RespondToProposal', proposal: id, accept: true }], 2: [] });
  expect(JSON.stringify(events)).toContain('did not have 10 Steel');
});

it('gives somebody who only watches plain rows where a page would say nothing more', () => {
  open(EmpireTrade);
  act(() => useGame.setState({ observer: { ...state().observer, active: true, perspective: 0 }, orders: [[{ type: 'SetSellAbove', kind: 'Iron', above: 150 }]] }));
  const shown = (good: string) => !!at(`trade-good-${good}`)!.querySelector('button');
  // Iron has a standing sale to show.
  expect([shown('Iron'), shown('Oil'), shown('Food')]).toEqual([true, false, false]);
  click(at('trade-good-Oil')!);
  expect(state().marketDraft).toBeNull();
  click(at('trade-good-Iron')!);
  expect(text()).toContain('Every turn, all Iron above 150 is sold.');
});

it('marks a refused rule like a refused order, and every rule in force, in both lists', () => {
  const keep = (n: number): Order => ({ type: 'SetStandingBuy', kind: 'Coal', rule: { keep: n, price: 9 } }), above = (n: number | null): Order => ({ type: 'SetSellAbove', kind: 'Coal', above: n });
  const cases: [Order[], number[], [string, boolean][]][] = [
    [[keep(100), above(150)], [], [['Keeps at least 100', false], ['Sells above 150', false]]],
    [[keep(100), above(150)], [0], [['Can’t keep at least 100', true], ['Sells above 150', false]]],
    [[keep(100), above(150)], [1], [['Keeps at least 100', false], ['Can’t sell above 150', true]]],
    [[{ type: 'MarketBuy', kind: 'Coal', amount: 10 }, keep(100)], [0, 1], [['Can’t buy 10', true], ['Can’t keep at least 100', true]]],
  ];
  for (const Body of [EmpireTrade, Old]) {
    open(Body);
    for (const [list, bad, marks] of cases) {
      act(() => useGame.setState({ orders: [list], errors: [bad.map((index) => ({ index, message: 'Not now.' }))] }));
      const seen = [...host.querySelectorAll(Body === Old ? '[data-testid="market-row-Coal"] small' : '[data-testid="trade-good-Coal"] .ed-notes td > span')].filter((e) => !e.classList.contains('good'));
      expect(seen.map((e) => [text(e), e.classList.contains('bad')])).toEqual(marks);
    }
    act(() => root.unmount()); root = createRoot(host);
  }
  // Its reason and its Cancel are in Trades this turn, and nothing is traded by it.
  open(EmpireTrade);
  act(() => useGame.setState({ orders: [cases[1]![0]], errors: [[{ index: 0, message: 'Not now.' }]] }));
  const line = [...at('sure-trades')!.querySelectorAll('li.refused')];
  expect(line.map((l) => text(l).trim())).toEqual(['Can’t keep at least 100 CoalNot now.Cancel']);
  click(line[0]!.querySelector('button')!);
  expect(orders()).toEqual([above(150)]);
  // A rule that can't be changed stays in force, and both are said.
  open(EmpireTrade);
  change((v) => { v.market!.find((m) => m.kind === 'Coal')!.standing = { above: 50 } as never; });
  act(() => useGame.setState({ orders: [[above(null)]], errors: [[{ index: 0, message: 'Not now.' }]] }));
  expect(text(at('trade-good-Coal'))).toContain('Can’t stop selling extra');
  expect(text(at('trade-good-Coal'))).toContain('Sells above 50');
});

it('tells who traded what: News beside the list, and a material’s last turns on its page', () => {
  noteTab();
  open(EmpireTrade);
  const news = [5, 4, 3, 2].map((ago) => ({ turn: view().turn - 6 + ago, from: 460, to: 490, trades: [[0, -20], [1, 50], [null, 5]] as [number | null, number][] }));
  change((v) => { v.market!.find((m) => m.kind === 'Iron')!.news = news; });
  expect(at('trade-good-Iron')!.querySelector('.market-moved')!.getAttribute('aria-label')).toBe('Rose last turn');
  click(button(/^News$/));
  expect(useAdvisor.getState().seen).toContain('marketNews');
  expect(at('trade-good-Iron')).toBeNull();
  expect(text(at('market-news')!.querySelector('li'))).toMatch(/^Iron rose from 4\.6 to 4\.9 Gold\..+ bought 50\. You sold 20\. An empire you have not met bought 5\.$/);
  click(button(/All materials/));
  // The keyboard is back on the link it left from.
  expect(document.activeElement).toBe(button(/^News$/));
  click(at('trade-good-Iron')!);
  expect([...at('market-latest')!.querySelectorAll('b')].map((b) => b.textContent)).toEqual(['Last turn.', `Turn ${view().turn - 2}.`, `Turn ${view().turn - 3}.`]);
  // Nobody is "you" to somebody who only watches.
  act(() => useGame.setState({ marketDraft: null, observer: { ...state().observer, active: true, perspective: 0 } }));
  click(button(/^News$/));
  expect(text(at('market-news'))).toContain('An empire not met yet bought 5.');
  expect(text()).not.toMatch(/\byou(rs?)?\b/i);
  // God view has it too, and another section closes it.
  act(() => useGame.setState({ observer: { ...state().observer, perspective: 'god' } }));
  expect(at('market-news')).not.toBeNull();
  act(() => { showTrade(); });
  expect(at('market-news')).toBeNull();
});

it('has the whole market in God view when the empire it is seen from uses no Gold', () => {
  const news = [{ turn: 1, from: 460, to: 490, trades: [[1, 50], [2, -20]] as [number | null, number][] }];
  const inca = () => { open(EmpireTrade, { faction: 'Inca' }); change((v) => { v.market!.find((m) => m.kind === 'Iron')!.news = news; }); };
  inca();
  // Playing the Inca, or watching through their eyes, there is none.
  expect(button(/^News$/)).toBeUndefined();
  act(() => useGame.setState({ observer: { ...state().observer, active: true, perspective: 0 } }));
  expect(button(/^News$/)).toBeUndefined();
  act(() => useGame.setState({ observer: { ...state().observer, perspective: 'god' } }));
  expect(host.querySelectorAll('tbody')).toHaveLength(view().market!.length);
  click(button(/^News$/));
  expect(text(at('market-news')!.querySelector('li'))).toMatch(/Rome bought 50\. Sparta sold 20\.$/);
  // Nothing to order: only the way back.
  expect([...host.querySelectorAll('button, input')].map((b) => b.textContent)).toEqual(['‹ All materials']);
  // A game without a market still says so.
  click(button(/All materials/));
  change((v) => { v.market = []; });
  expect(text()).toBe('This game has no world market.');
});

it('says what waiting builds will take of a material, and which build a sale makes wait (#5136)', () => {
  const change = (s: Parameters<NonNullable<NonNullable<Parameters<typeof marketState>[0]>['change']>>[0]) => { s.players[0]!.stock = { Munitions: 10 }; s.cities[0]!.productionQueue = [{ kind: 'Unit', unit: 'Musketman' }]; };
  open(EmpireTrade, { change });
  act(() => useGame.setState({ marketDraft: { kind: 'Munitions', side: 'sell' } }));
  expect(text(at('builds-take'))).toBe('Waiting builds will take 10.');
  expect(text(at('market-stops'))).toBe('If you sell 10 Munitions, Berlin can’t start its Musketman this turn.');
  // An empire pays more here, so the market's button is not the form's own.
  click(at('market-order')!);
  expect(orders()).toEqual([{ type: 'MarketSell', kind: 'Munitions', amount: 10 }]);
  expect(at('builds-take')).toBeNull();
});
