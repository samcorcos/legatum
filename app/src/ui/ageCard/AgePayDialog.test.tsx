// @vitest-environment happy-dom
// The Pay plate spells the trade out before an Age card is paid, and confirming queues the engine's Pay order.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { FixtureClient } from '../../test/fixtureEngine';
import { useGame } from '../../store';
import { withV2, withWorldAges } from '../../test/vpV2Fixture';
import { ageCards } from '../../ageCards';
import { describeOrder } from '../../orders';
import { AgePayDialog, PayPlate, payRows, vpAfter } from './AgePayDialog';
import { useAgePay } from './payDialog';
import type { PlayerView } from '../../types';

let host: HTMLElement, root: Root, base: PlayerView, client: FixtureClient;
beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
  useGame.setState(useGame.getInitialState(), true);
  useAgePay.setState({ era: null });
  client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  base = structuredClone(client.view(0));
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); });

const text = (sel: string) => host.querySelector(sel)?.textContent ?? null;
const rowsOf = (sel: string) => [...host.querySelectorAll(`${sel} dl > div`)].map((d) => [d.querySelector('dt')!.textContent, d.querySelector('dd')!.textContent]);

describe('the Pay plate', () => {
  it('shows what you pay and what you get side by side, the exposure and what waiting costs', () => {
    const view = withWorldAges(base);
    view.economy = { ...view.economy, gold_per_turn: { ...view.economy.gold_per_turn, total: 27 } };
    const card = ageCards(view)[0];
    const onConfirm = vi.fn(), onClose = vi.fn();
    act(() => root.render(<PayPlate view={view} card={card} onConfirm={onConfirm} onClose={onClose} />));
    expect(text('.agp-title')).toBe('Pay the Tribute?');
    expect(text('.agp-sub')).toBe('Classical Age card. You choose when. The VP is kept for good.');
    expect(text('[data-testid=age-pay-cost] .agp-label')).toBe('You pay');
    expect(text('[data-testid=age-pay-cost] .agp-big')).toBe('450 Gold');
    expect(rowsOf('[data-testid=age-pay-cost]')).toEqual([['Gold now', '468'], ['Gold after', '18'], ['Your income', '+27 a turn'], ['Turns to earn it back', '17']]);
    expect(text('[data-testid=age-pay-gain] .agp-label')).toBe('You get');
    expect(text('[data-testid=age-pay-gain] .agp-big')).toBe('+1 VP');
    const vp = vpAfter(view, card);
    expect(rowsOf('[data-testid=age-pay-gain]')).toEqual([['Your VP', `${vp.now} → ${vp.now + 1} of ${vp.target}`], ['Can it be lost?', 'No'], ['When', 'When the turn ends']]);
    expect(text('[data-testid=age-pay-risk]')).toBe('You will have 18 Gold left. Rivals will see this. Wait for the next Age and it costs 600 Gold.');
    const buttons = [...host.querySelectorAll('.agp-acts button')];
    expect(buttons.map((b) => b.textContent)).toEqual(['Not now Esc', 'Pay 450 Gold for 1 VP Return']);
    expect(buttons[1].className).toContain('primary');
    act(() => (buttons[1] as HTMLButtonElement).click());
    expect(onConfirm).toHaveBeenCalledWith([]);
    act(() => (buttons[0] as HTMLButtonElement).click());
    expect(onClose).toHaveBeenCalled();
  });

  it('groups thousands in every row, a slow payback included (#2459)', () => {
    const view = withWorldAges(base);
    const card = { ...ageCards(view)[0], price: { price: 'Gold' as const, amount: 1400 }, current: 2468 };
    const rows = (total: number) => payRows({ ...view, economy: { ...view.economy, gold_per_turn: { ...view.economy.gold_per_turn, total } } }, card).map((r) => r.value);
    expect(rows(1)).toEqual(['2,468', '1,068', '+1 a turn', '1,400']);
    expect(rows(1200)).toEqual(['2,468', '1,068', '+1,200 a turn', '2']);
  });

  it('a Triumph offers eligible ground units and aircraft, with the most promoted chosen first', () => {
    const ground = base.units.find((u) => u.owner === base.me)!;
    const city = base.cities.find((c) => c.owner === base.me)!;
    ground.level = 4;
    const bomber = { id: 900, owner: base.me, kind: 'Bomber', city: city.id, hp: 100, level: 3 } as const;
    const view = withV2(base, { era: 4, scored: [], progress: { '4:0': [2, 1] }, cards: { '4:0': { veterans: [ground.id, bomber.id] } } });
    view.aircraft = [bomber, { ...bomber, id: 901, kind: 'Fighter', level: 2 }];
    view.eras = view.eras.map((e) => (e.era === 4 ? { ...e, objectives: [{ ...e.objectives[1], slot: 0 }] } : e));
    const card = ageCards(view).find((c) => c.era === 4)!;
    const onConfirm = vi.fn();
    act(() => root.render(<PayPlate view={view} card={card} onConfirm={onConfirm} onClose={() => {}} />));
    const picks = () => [...host.querySelectorAll<HTMLInputElement>('[data-testid=age-pay-veterans] input')];
    expect(text('[data-testid=age-pay-veterans] legend')).toBe('Choose 1 unit to retire (1 of 1 chosen)');
    expect(text('[data-testid=age-pay-veterans] label:nth-of-type(2) span')).toBe(`Bomber in ${city.name}`);
    expect(text('[data-testid=age-pay-veterans] label:nth-of-type(2) small')).toBe('3 promotions');
    expect(picks().map((i) => i.checked)).toEqual([true, false]);
    act(() => picks()[1].click());
    expect(picks().map((i) => i.checked)).toEqual([false, true]);
    expect(text('[data-testid=age-pay-risk]')).toBe('The unit leaves your army for good. Rivals will see this. Wait for the next Age and it costs 2 veterans.');
    act(() => host.querySelector<HTMLButtonElement>('[data-testid=age-pay-confirm]')!.click());
    expect(onConfirm).toHaveBeenCalledWith([bomber.id]);
  });

  it('names what each other price takes from you', () => {
    const city = base.cities.find((c) => c.owner === base.me)!;
    const cardOf = (era: number, slot: number, extra: object) => {
      const view = withV2(base, { era: 7, scored: [], progress: { [`${era}:0`]: [1, 1] }, cards: { [`${era}:0`]: extra } });
      view.turn = 100;
      view.eras = view.eras.map((e) => (e.era === era ? { ...e, objectives: [{ ...e.objectives[slot], slot: 0 }] } : e));
      return { view, card: ageCards(view).find((c) => c.era === era)! };
    };
    const levy = cardOf(3, 0, { units_hit: 3 });
    expect(payRows(levy.view, levy.card)).toEqual([
      { label: 'Resource given up', value: 'Iron' }, { label: 'Your units that use it', value: '3' },
      { label: 'Their strength', value: '−25%', tone: 'neg' }, { label: 'Supply returns', value: 'turn 131' }]);
    const people = cardOf(2, 1, { cities: [[city.id, 3]] });
    expect(payRows(people.view, people.card)).toEqual([{ label: city.name, value: `${city.population} → ${city.population - 3} people`, tone: 'neg' }]);
    const treatise = cardOf(3, 1, {});
    expect(payRows(treatise.view, treatise.card).map((r) => r.label).slice(0, 3)).toEqual(['Science stored, paid at once', 'Still to pay', 'Your Science']);
  });
});

describe('paying from the plate', () => {
  const mount = (view: PlayerView) => {
    useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0 });
    act(() => root.render(<AgePayDialog />));
  };

  it('opens for the card asked for, and Confirm queues the Pay order with an undoable notice', () => {
    mount(withWorldAges(base));
    expect(host.querySelector('[data-testid=age-pay]')).toBeNull();
    act(() => useAgePay.getState().open(2));
    const dialog = host.querySelector<HTMLDialogElement>('[data-testid=age-pay]')!;
    expect(dialog.open).toBe(true);
    expect(dialog.dataset.era).toBe('2');
    expect(dialog.querySelector('.agp-close')?.getAttribute('aria-label')).toBe('Close');
    act(() => dialog.querySelector<HTMLButtonElement>('[data-testid=age-pay-confirm]')!.click());
    const s = useGame.getState();
    expect(s.orders[0]).toEqual([{ type: 'Action', action: { action: 'PayAgeCard', era: 2 } }]);
    expect(s.notice?.text).toBe('Classical Age: pay the Tribute (450 Gold) for 1 VP: it happens when the turn ends');
    expect(describeOrder(s.orders[0][0], s.views![0])).toBe('Classical Age: pay the Tribute (450 Gold) for 1 VP · when the turn ends');
    expect(useAgePay.getState().era).toBeNull();
    expect(host.querySelector('[data-testid=age-pay]')).toBeNull();
    // The engine checks the order like any other: this game has not begun the Classical Age, and it says so.
    expect(s.errors[0]).toEqual([{ index: 0, message: 'That Age has not begun' }]);
  });

  it('Not now and Esc close it with nothing ordered', () => {
    mount(withWorldAges(base));
    act(() => useAgePay.getState().open(2));
    act(() => [...host.querySelectorAll<HTMLButtonElement>('.agp-acts button')][0].click());
    expect(host.querySelector('[data-testid=age-pay]')).toBeNull();
    act(() => useAgePay.getState().open(2));
    act(() => { host.querySelector('[data-testid=age-pay]')!.dispatchEvent(new Event('cancel', { cancelable: true })); });
    expect(host.querySelector('[data-testid=age-pay]')).toBeNull();
    expect(useGame.getState().orders[0]).toEqual([]);
  });

  it('never opens for a capture card or an Age that is scored', () => {
    const view = withWorldAges(base);
    view.eras = view.eras.map((e) => (e.era === 2 ? { ...e, scored_by: [...e.scored_by, { player: view.me, slot: 0, turn: 50 }] } : e));
    mount(view);
    act(() => useAgePay.getState().open(2));
    expect(host.querySelector('[data-testid=age-pay]')).toBeNull();
    expect(useAgePay.getState().era).toBeNull();
  });
});
