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
  click(at('trade-good-Iron')!);
  submit();
  expect(orders()).toEqual([{ type: 'MarketBuy', kind: 'Iron', amount: 10 }]);
  expect(text()).toContain(`Buying 10 Iron for ${marketPrice(view(), 'Iron', 10)!.buy} Gold`);
  click(button(/All materials/));
  expect(document.activeElement?.textContent).toBe('Iron');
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
  const rome = host.querySelector('[data-testid="empire-price"][data-team="1"]')!;
  expect(rome.getAttribute('data-status')).toBe('willing');
  expect(text(rome)).toMatch(/Asks \d+ Gold/);
  expect(text(rome)).toMatch(/than the market|same as the market/);
  click(button(/^Change the terms/, rome));
  expect(state().diplomacyTakeover).toMatchObject({ mode: 'deal', team: 1, kind: 'Trade', resources: [{ resource: 'Machines', amount: -10 }] });
  click(button(/^Offer Rome/, rome));
  expect(orders()).toMatchObject([{ type: 'ProposeTreaty', to: 1, kind: 'Trade', resources: [{ resource: 'Machines', amount: -10 }] }]);
  click(button(/All materials/));
  expect(at('sure-trades')).toBeNull();
  expect(text(at('waiting-trades'))).toContain('Rome');
  click(button(/^Cancel the offer/));
  expect(orders()).toEqual([]);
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
});
