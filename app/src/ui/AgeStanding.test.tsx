// @vitest-environment happy-dom
// The Age cards sit on the table in the sidebar: each open Age is a card with its price and your own numbers, one gilt
// Pay button when the price can be paid, the reason when it cannot, and a quiet line for the Ages already scored.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { useGame } from '../store';
import { withV2, withWorldAges } from '../test/vpV2Fixture';
import { payAgeCard } from '../ageCards';
import { AgeCardStack } from './EraObjectives';
import type { PlayerView } from '../types';

let host: HTMLElement, root: Root, base: PlayerView;
beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  useGame.setState(useGame.getInitialState(), true);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  base = structuredClone(client.view(0));
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); });

const twoAges = () => withWorldAges(base);
const face = () => host.querySelector<HTMLElement>('[data-testid=age-card]')!;
const text = (sel: string, el: ParentNode = host) => el.querySelector(sel)?.textContent ?? null;

describe('the Age cards in the sidebar', () => {
  it('leads with the card you can pay: Age, name, worth, price, your Gold, one Pay button and the next price', () => {
    const onPay = vi.fn();
    act(() => root.render(<AgeCardStack view={twoAges()} onPay={onPay} />));
    const card = face();
    expect(card.dataset).toMatchObject({ era: '2', status: 'ready' });
    expect(text('.agc-age', card)).toBe('Classical Age · 1 VPReady to pay');
    expect(text('.agc-name', card)).toBe('Tribute');
    expect(text('.agc-rule', card)).toBe('Pay 450 Gold.');
    expect(text('.agc-fact', card)).toBe('You have 468 Gold.');
    expect(text('[data-testid=age-card-next]', card)).toBe('Next Age: 600 Gold');
    const pay = host.querySelectorAll<HTMLButtonElement>('[data-testid=age-card-pay]');
    expect(pay).toHaveLength(1);
    expect(pay[0].textContent).toBe('+1Pay 450 Gold');
    act(() => pay[0].click());
    expect(onPay).toHaveBeenCalledWith(2);
    // The advisor rings the card and its Pay button by these marks.
    expect(card.getAttribute('data-advisor')).toBe('age-card');
    expect(pay[0].getAttribute('data-advisor')).toBe('age-card-pay');
  });

  it('with no room, folds every open Age to a tab, but keeps up a card you can pay or have ordered', () => {
    const broke = twoAges();
    broke.objective_progress = broke.objective_progress.map((p) => (p.era === 2 ? { ...p, current: 300, ready: false } : p));
    const draw = (view: PlayerView, folded: boolean, orders = [] as ReturnType<typeof payAgeCard>) => act(() => root.render(<AgeCardStack view={view} orders={orders} onPay={() => {}} folded={folded} />));
    const tabs = () => [...host.querySelectorAll<HTMLButtonElement>('[data-testid=age-card-tab]')];
    draw(broke, false);
    act(() => tabs()[0].click());
    expect(face()).not.toBeNull();
    // A card opened while there was room folds with the rest.
    draw(broke, true);
    expect(face()).toBeNull();
    expect(tabs()).toHaveLength(2);
    // The count stays in view.
    expect(tabs().map((t) => t.textContent).join()).toContain('300 of 450 Gold');
    // It is still one press from its rule.
    act(() => tabs()[0].click());
    expect(text('.agc-rule', face())).not.toBe('');
    expect(tabs()).toHaveLength(1);
    // The focus follows the card up, and back down when its top line folds it.
    expect(document.activeElement).toBe(face());
    const era = face().dataset.era;
    act(() => face().querySelector<HTMLButtonElement>('[data-testid=age-card-fold]')!.click());
    expect(face()).toBeNull();
    expect(tabs()).toHaveLength(2);
    expect(document.activeElement).toBe(tabs().find((t) => t.dataset.era === era));
    act(() => tabs()[0].click());
    // It folds again with the next turn.
    draw({ ...broke, turn: broke.turn + 1 }, true);
    expect(tabs()).toHaveLength(2);
    act(() => root.unmount());
    root = createRoot(host);
    draw(twoAges(), true);
    expect(face().dataset.status).toBe('ready');
    expect(host.querySelectorAll('[data-testid=age-card-pay]')).toHaveLength(1);
    draw(twoAges(), true, payAgeCard([], 2));
    expect(face().dataset.status).toBe('queued');
    // A card that is up without a press has nothing to fold back to.
    expect(host.querySelector('[data-testid=age-card-fold]')).toBeNull();
  });

  it('keeps the other open Age as a tab that turns its card up: no Pay button, the reason instead', () => {
    act(() => root.render(<AgeCardStack view={twoAges()} onPay={() => {}} />));
    const tab = host.querySelector<HTMLButtonElement>('[data-testid=age-card-tab]')!;
    expect(tab.dataset).toMatchObject({ era: '3', status: 'open' });
    expect(tab.textContent).toContain('Medieval Age · 1 VP');
    expect(tab.textContent).toContain('Triumph');
    act(() => tab.click());
    const card = face();
    expect(card.dataset).toMatchObject({ era: '3', status: 'open' });
    expect(text('.agc-rule', card)).toBe('Retire a unit with 3 promotions.');
    expect(text('.agc-fact', card)).toBe('You have 0 of 1 unit with 3 promotions.');
    expect(card.querySelector('[data-testid=age-card-blocker]')).toBeNull();
    expect(text('[data-testid=age-card-next]', card)).toBe('Next Age: 2 veterans');
    expect(card.querySelector('[data-testid=age-card-pay]')).toBeNull();
    // The payable card is now the tab, still marked ready.
    expect(host.querySelector<HTMLElement>('[data-testid=age-card-tab]')!.dataset).toMatchObject({ era: '2', status: 'ready' });
  });

  it('a Tribute you cannot afford shows how far your Gold is, once', () => {
    const view = twoAges();
    view.eras = view.eras.filter((e) => e.era === 2);
    view.objective_progress = [{ era: 2, slot: 0, current: 300, target: 450, entered: true, era_scored: false, ready: false, blocker: 'The Tribute costs 450 Gold; you have 300' }];
    act(() => root.render(<AgeCardStack view={view} onPay={() => {}} />));
    expect(face().dataset.status).toBe('open');
    expect(text('.agc-count small')).toBe('300 of 450 Gold');
    expect(host.querySelector('[role=progressbar]')?.getAttribute('aria-valuenow')).toBe('300');
    expect(host.querySelector('[data-testid=age-card-blocker]')).toBeNull();
    expect(host.querySelector('[data-testid=age-card-pay]')).toBeNull();
  });

  it('the Inca read the Tribute in Food: ready to pay, no Gold meter, and the Food a turn it takes', () => {
    const view = twoAges();
    view.players = view.players.map((p) => (p.id === view.me ? { ...p, faction: 'Inca' } : p));
    view.eras = view.eras.filter((e) => e.era === 2).map((e) => ({ ...e, objectives: [{ ...e.objectives[0], text: "Tribute: pay 450 Food. Your cities don't grow until it is paid", price: { price: 'Food' as const, amount: 450 }, next_price: { price: 'Food' as const, amount: 600 } }] }));
    view.objective_progress = [{ era: 2, slot: 0, current: 0, target: 450, entered: true, era_scored: false, ready: true }];
    act(() => root.render(<AgeCardStack view={view} onPay={() => {}} />));
    expect(face().dataset.status).toBe('ready');
    expect(text('.agc-rule')).toBe("Pay 450 Food. Your cities don't grow until it is paid.");
    expect(text('[data-testid=age-card-blocker]')).toBeNull();
    expect(text('[data-testid=age-card-next]')).toBe('Next Age: 600 Food');
    expect(host.querySelector('[data-testid=age-card-pay]')?.textContent).toContain('450 Food');
  });

  it('an Inca Tribute being paid counts the Food paid', () => {
    const view = twoAges();
    view.players = view.players.map((p) => (p.id === view.me ? { ...p, faction: 'Inca', food_tribute: { era: 2, price: 450, paid: 120 } } : p));
    view.eras = view.eras.filter((e) => e.era === 2).map((e) => ({ ...e, objectives: [{ ...e.objectives[0], text: "Tribute: pay 450 Food. Your cities don't grow until it is paid", price: { price: 'Food' as const, amount: 450 }, next_price: null }] }));
    view.objective_progress = [{ era: 2, slot: 0, current: 120, target: 450, entered: true, era_scored: false, ready: false, blocker: 'You are already paying a Tribute' }];
    act(() => root.render(<AgeCardStack view={view} onPay={() => {}} />));
    expect(face().dataset.status).toBe('paying');
    expect(text('.agc-count small')).toBe('120 of 450 Food');
  });

  it('a card blocked for a reason its count does not show says the reason', () => {
    const view = twoAges();
    view.eras = view.eras.filter((e) => e.era === 3).map((e) => ({ ...e, objectives: [{ ...e.objectives[0], name: 'Levy', text: 'Levy: give up all your Iron for 30 turns', target: 2, price: { price: 'Supply' as const, resources: ['Iron' as const], turns: 30 }, next_price: null, objective: { kind: 'Levy' as const } }] }));
    view.objective_progress = [{ era: 3, slot: 0, current: 0, target: 2, entered: true, era_scored: false, ready: false, blocker: 'The Levy needs a deposit of Iron in your land' }];
    act(() => root.render(<AgeCardStack view={view} onPay={() => {}} />));
    expect(text('[data-testid=age-card-blocker]')).toBe('The Levy needs a deposit of Iron in your land.');
    expect(host.querySelector('[data-testid=age-card-pay]')).toBeNull();
  });

  it('a capture card has no Pay button: it counts captures', () => {
    const view = withV2(base, { era: 2, scored: [], progress: { '2:0': [0, 1] } });
    view.eras = view.eras.filter((e) => e.era === 2).map((e) => ({ ...e, objectives: [{ ...e.objectives[2], slot: 0 }] }));
    view.objective_progress = view.objective_progress.filter((p) => p.era === 2 && p.slot === 0);
    act(() => root.render(<AgeCardStack view={view} onPay={() => {}} />));
    expect(text('.agc-name')).toBe('Breach');
    expect(text('.agc-count small')).toBe('0 of 1 capture');
    expect(text('.agc-fact')).toBe('Captures count after the Age begins. Capitals and wonder cities do not count.');
    expect(host.querySelector('[data-testid=age-card-pay]')).toBeNull();
  });

  it('a payment ordered this turn reads as ordered, with Cancel, and an engine refusal is shown on its card', () => {
    const onCancel = vi.fn();
    act(() => root.render(<AgeCardStack view={twoAges()} orders={payAgeCard([], 2)} onPay={() => {}} onCancel={onCancel} />));
    expect(face().dataset.status).toBe('queued');
    expect(text('[data-testid=age-card-queued] b')).toBe('Paid when the turn ends');
    expect(host.querySelector('[data-testid=age-card-pay]')).toBeNull();
    act(() => host.querySelector<HTMLButtonElement>('[data-testid=age-card-queued] button')!.click());
    expect(onCancel).toHaveBeenCalled();
    act(() => root.render(<AgeCardStack view={twoAges()} orders={payAgeCard([], 2)} errors={[{ index: 0, message: 'You have already scored an Age this turn' }]} onPay={() => {}} />));
    expect(text('.agc-refusal')).toBe('You have already scored an Age this turn');
    expect(host.querySelector('.agc-refusal')?.getAttribute('role')).toBe('alert');
  });

  it('a Treatise being paid shows its Science and that research waits; a Levy shows its turns left', () => {
    const view = withV2(base, { era: 3, scored: [] });
    view.turn = 120;
    view.eras = view.eras.filter((e) => e.era === 3).map((e) => ({ ...e, objectives: [{ ...e.objectives[1], slot: 0 }] }));
    view.objective_progress = [{ era: 3, slot: 0, current: 200, target: 360, entered: true, era_scored: false, ready: false, blocker: 'You are already paying a Treatise' }];
    view.players = view.players.map((p) => (p.id === view.me ? { ...p, treatise: { era: 3, price: 360, paid: 200 }, levy: { until: 143, resources: ['Iron'] } } : p));
    act(() => root.render(<AgeCardStack view={view} onPay={() => {}} />));
    expect(face().dataset.status).toBe('paying');
    expect(text('.agc-count small')).toBe('200 of 360 Science');
    expect(text('.agc-fact')).toMatch(/^Your research waits until it is paid/);
    expect(host.querySelector('[data-testid=age-card-pay]')).toBeNull();
    expect(host.querySelector('[data-testid=age-card-blocker]')).toBeNull();
    expect([...host.querySelectorAll('.agc-effect')].map((e) => e.textContent)).toEqual(['Levy24 turns left']);
  });

  it('scored Ages fold to one quiet line, and the next open Age takes the lead', () => {
    const view = twoAges();
    view.eras = view.eras.map((e) => (e.era === 2 ? { ...e, scored_by: [...e.scored_by, { player: view.me, slot: 0, turn: 50 }] } : e));
    act(() => root.render(<AgeCardStack view={view} onPay={() => {}} />));
    expect(face().dataset.era).toBe('3');
    expect(host.querySelectorAll('[data-testid=age-card], [data-testid=age-card-tab]')).toHaveLength(1);
    expect(text('[data-testid=age-cards-scored]')).toBe('Scored: Classical · 1 VP');
  });

  it('goes away once every Age card is scored, and stays while a Levy still runs (#2184)', () => {
    const view = twoAges();
    view.eras = view.eras.map((e) => ({ ...e, scored_by: [...e.scored_by, { player: view.me, slot: 0, turn: 50 }] }));
    act(() => root.render(<AgeCardStack view={view} onPay={() => {}} />));
    expect(host.querySelector('[data-testid=era-hud]')).toBeNull();
    const levied = { ...view, players: view.players.map((p) => (p.id === view.me ? { ...p, levy: { until: view.turn + 5, resources: ['Iron' as const] } } : p)) };
    act(() => root.render(<AgeCardStack view={levied} onPay={() => {}} />));
    expect(host.querySelector('.agc-effect b')?.textContent).toBe('Levy');
    expect(text('[data-testid=age-cards-scored]')).toMatch(/^Scored: /);
    expect(host.querySelector('[data-testid=age-card], [data-testid=age-card-tab]')).toBeNull();
  });

  it('stays hidden before any Age begins (no Turn-1 empty-state prose)', () => {
    const view = { ...twoAges(), eras: [], objective_progress: [] };
    act(() => root.render(<AgeCardStack view={view} />));
    expect(host.querySelector('[data-testid=era-hud]')).toBeNull();
    expect(host.querySelector('[data-testid=age-card]')).toBeNull();
  });
});
