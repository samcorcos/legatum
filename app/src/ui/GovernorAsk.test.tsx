// @vitest-environment happy-dom
// The governor's question about a Forge: a stop in the turn's queue, answered on the city's build list (#4859).
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useGame } from '../store';
import { FORGE } from '../provinces';
import { FixtureClient } from '../test/fixtureEngine';
import { stockRow } from '../test/stockFixture';
import { turnFlowFixture } from '../test/turnFlowFixture';
import type { CityView, PlayerView, ProductionItem } from '../types';
import { handleGameKey } from '../screens/gameKeyHandler';
import { undoNotice } from '../notice';
import { newForgeAsks } from '../governorAsk';
import { nextStep, pendingDecisions } from '../turnFlow';
import { nextWords } from '../decisionWords';
import { CityPanel } from './CityPanel';
import { ASK_PAUSE_MS } from '../governorAnswer';

const LIBRARY: ProductionItem = { kind: 'Building', building: 'Library' };
let host: HTMLDivElement, root: Root, rowTop = 0;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  useGame.setState(useGame.getInitialState(), true);
  vi.useFakeTimers({ toFake: ['performance'] });
  window.addEventListener('keydown', handleGameKey);
  // The panel is 400 px tall under a 100 px heading; the question's row stands at `rowTop`.
  rowTop = 150;
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
    return this.matches('.cp-ask .prod') ? new DOMRect(0, rowTop, 300, 60) : this.matches('.city-panel') ? new DOMRect(0, 0, 300, 400) : this.matches('.cp-head') ? new DOMRect(0, 0, 300, 100) : new DOMRect();
  });
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); vi.useRealTimers(); vi.restoreAllMocks(); window.removeEventListener('keydown', handleGameKey); });

/** The city panel as the game shows it: the selected city's, over a map that holds the keys. */
function Panel() {
  const view = useGame((s) => s.views![s.seat]!), id = useGame((s) => s.selection?.kind === 'city' ? s.selection.id : null);
  const city = view.cities.find((c) => c.id === id);
  return <><canvas data-game-map="" tabIndex={0} />{city && <CityPanel key={city.id} city={city} view={view} />}</>;
}

/** Two province cities that each ask for a Forge, with Iron for `forges` of them; every other decision is made. */
async function show(forges = 2, change: (view: PlayerView, a: CityView, b: CityView) => void = () => {}) {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Rome', 'India', 'Ada', 'Bo'));
  const view = structuredClone(client.view(0));
  const base = view.cities.find((c) => c.owner === view.me)!;
  const option = { ...structuredClone(base.detail!.options[0]!), item: FORGE, turns: 12, supply_need: 'Iron' as const, supply_needs: [{ kind: 'Iron' as const, amount: 50 }], resource_blocker: null };
  const make = (id: number, name: string): CityView => ({ ...structuredClone(base), id, name, is_capital: false,
    detail: { ...structuredClone(base.detail!), producing: LIBRARY, production_queue: [], governed: true, province: 1, asks_forge: true, options: [option] } });
  const a = make(501, 'Lugdunum'), b = make(502, 'Vienna');
  view.cities.push(a, b);
  view.stockpiles = [stockRow('Iron', 50 * forges)];
  view.provinces = { hand_run: [base.id], provinces: [{ id: 1, name: 'Gallia Narbonensis', focus: 'Balanced', cities: [501, 502] }], next_name: null, replacements: [], offer: false };
  // The player's own city, its units and research want nothing more.
  base.detail!.producing = LIBRARY; view.units = []; view.research = { ...view.research, available: [] };
  change(view, a, b);
  // No engine behind the store: these cities are not in its game, so it would refuse their orders.
  useGame.setState({ client: null, views: [view], humans: [view.me], seat: 0, orders: [[]], errors: [[]], screen: 'game' });
  act(() => root.render(<Panel />));
  return view;
}
const orders = () => useGame.getState().orders[0];
const selected = () => useGame.getState().selection;
const waiting = () => { const s = useGame.getState(); return pendingDecisions(s.views![0]!, s.orders[0]!, s.errors[0]!, s); };
const wait = (ms: number) => vi.advanceTimersByTime(ms);
const press = (options: KeyboardEventInit = {}) => act(() => { host.querySelector('canvas')!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true, ...options })); });
const ask = () => host.querySelector('[data-testid="forge-ask"]');
const click = (name: RegExp) => act(() => [...ask()!.querySelectorAll('button')].find((b) => name.test(b.getAttribute('aria-label') ?? b.textContent!))!.click());

it('each asking city is a stop: Return opens it, a press after a pause says yes and goes on', async () => {
  const view = await show();
  expect(waiting()).toMatchObject([{ kind: 'city', id: 501, asks: true, label: 'Lugdunum: the governor asks to build a Forge' }, { id: 502, asks: true }]);
  expect(nextWords(view, nextStep(waiting(), null, view).next!, undefined).kicker).toBe('Governor asks');
  press();
  expect(selected()).toEqual({ kind: 'city', id: 501 });
  expect(ask()!.textContent).toContain('The governor asks: build a Forge?');
  wait(ASK_PAUSE_MS); press();
  expect(orders()).toEqual([{ type: 'SetProductionQueue', city: 501, queue: [FORGE] }]);
  expect(selected()).toEqual({ kind: 'city', id: 502 });
  wait(ASK_PAUSE_MS); press();
  expect(orders()).toHaveLength(2);
  expect(selected()).toBeNull();
  expect(waiting()).toEqual([]);
});

it('running through the queue with quick or held presses never builds one', async () => {
  await show();
  for (let i = 0; i < 20; i++) { press(); wait(ASK_PAUSE_MS - 1); }
  press({ repeat: true }); wait(ASK_PAUSE_MS); press({ repeat: true });
  expect(orders()).toEqual([]);
  expect(selected()).toEqual({ kind: 'city', id: 501 });
  expect(useGame.getState().ready[0]).toBeFalsy();
});

it('a second click on the same spot does not answer for the next city', async () => {
  await show();
  press(); wait(ASK_PAUSE_MS);
  click(/^Build Forge/);
  expect(selected()).toEqual({ kind: 'city', id: 502 });
  click(/^Build Forge/);
  expect(orders()).toHaveLength(1);
  wait(ASK_PAUSE_MS); click(/^No Forge here/);
  expect(orders()[1]).toEqual({ type: 'DeclineForge', city: 502 });
});

it('Iron for one Forge makes one stop once it is spoken for', async () => {
  await show(1);
  expect(waiting()).toHaveLength(2);
  press(); wait(ASK_PAUSE_MS); press();
  expect(orders()).toHaveLength(1);
  expect(waiting()).toEqual([]);
});

it('a city you take over this turn has no governor to ask', async () => {
  await show();
  press();
  expect(ask()).not.toBeNull();
  act(() => useGame.setState({ orders: [[{ type: 'RunByHand', city: 501 }]] }));
  expect(ask()).toBeNull();
  expect(waiting()).toMatchObject([{ id: 502, asks: true }]);
});

it('a Forge goes behind a build the player chose', async () => {
  await show(2, (_, a) => { a.detail!.governed = false; });
  press(); wait(ASK_PAUSE_MS); press();
  expect(orders()).toEqual([{ type: 'SetProductionQueue', city: 501, queue: [LIBRARY, FORGE] }]);
});

it('an opened question holds the turn once, stays on the build list, and comes back when its answer is undone', async () => {
  const view = await show();
  press();
  act(() => useGame.getState().nextDecision());
  act(() => useGame.getState().select(null));
  expect(waiting()).toEqual([]);
  // The next turn does not ask again.
  expect(newForgeAsks({ ...view, turn: view.turn + 1 }, [], [], useGame.getState().forgeAsked)).toEqual([]);
  act(() => useGame.getState().select({ kind: 'city', id: 501 }));
  wait(ASK_PAUSE_MS); click(/^No Forge here/);
  act(() => undoNotice());
  expect(waiting()).toMatchObject([{ id: 501, asks: true }]);
});

it('a broken order keeps Return while a question is open', async () => {
  let unit = 0;
  await show(2, (view) => {
    const mine = new FixtureClient();
    mine.load(JSON.stringify(turnFlowFixture()));
    const u = mine.view(0).units.find((x) => x.owner === 0)!;
    unit = u.id;
    view.units = [{ ...structuredClone(u), owner: view.me }];
  });
  act(() => useGame.setState({ orders: [[{ type: 'FoundCity', unit }]], errors: [[{ index: 0, message: 'Too close to another city' }]], selection: { kind: 'city', id: 501 } }));
  expect(ask()!.textContent).not.toContain('Return');
  wait(ASK_PAUSE_MS); press(); wait(ASK_PAUSE_MS);
  expect(orders()).toEqual([{ type: 'FoundCity', unit }]);
  expect(selected()).toEqual({ kind: 'unit', id: unit });
});

it('Return does not answer a question scrolled out of view: it brings it back first', async () => {
  await show();
  press();
  const reveal = vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(() => { rowTop = 150; });
  rowTop = 20; // under the fixed heading
  wait(ASK_PAUSE_MS); press();
  expect(orders()).toEqual([]);
  expect(reveal).toHaveBeenCalled();
  wait(ASK_PAUSE_MS); press();
  expect(orders()).toHaveLength(1);
});

it('quick and held presses on a focused button of the question do nothing', async () => {
  await show();
  press();
  const build = ask()!.querySelector<HTMLButtonElement>('button.prod')!;
  const key = (repeat: boolean) => { const e = new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true, repeat }); build.dispatchEvent(e); return e.defaultPrevented; };
  expect(key(false)).toBe(true);
  for (let i = 0; i < 30; i++) { wait(50); expect(key(true)).toBe(true); }
  wait(ASK_PAUSE_MS);
  expect(key(false)).toBe(false);
});

it('opening a city whose Forge had no Iron left does not use up its question', async () => {
  await show(1);
  press(); wait(ASK_PAUSE_MS); press();
  act(() => useGame.getState().select({ kind: 'city', id: 502 }));
  expect(ask()).toBeNull();
  act(() => useGame.getState().select(null));
  act(() => undoNotice());
  expect(waiting()).toMatchObject([{ id: 501, asks: true }, { id: 502, asks: true }]);
});

it('the Forge has one row while its question stands, with Buy beside the no', async () => {
  await show();
  press();
  expect(host.querySelectorAll('button[aria-label="Build Forge"]')).toHaveLength(1);
  expect(ask()!.querySelector('.btn-buy')).not.toBeNull();
});

it('a key on a focused button of the question scrolled out of view brings it back first', async () => {
  await show();
  press();
  const reveal = vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(() => { rowTop = 150; });
  for (const name of [/^No Forge here/, /^Build Forge/]) {
    rowTop = -200; reveal.mockClear();
    wait(ASK_PAUSE_MS); click(name);
    expect(orders()).toEqual([]);
    expect(reveal).toHaveBeenCalled();
  }
  click(/^Build Forge/);
  expect(orders()).toHaveLength(1);
});

it('a double click that lands on the next city’s Buy buys nothing', async () => {
  await show(2, (view, a, b) => {
    view.economy = { ...view.economy, gold: 5000 };
    for (const c of [a, b]) Object.assign(c.detail!.options[0]!, { buy_cost: 640, buy_blocker: null });
  });
  press(); wait(ASK_PAUSE_MS);
  click(/^Build Forge/);
  expect(selected()).toEqual({ kind: 'city', id: 502 });
  expect(ask()!.querySelector<HTMLButtonElement>('.btn-buy')!.disabled).toBe(false);
  click(/^Buy Forge/);
  expect(orders()).toHaveLength(1);
  wait(ASK_PAUSE_MS); click(/^Buy Forge/);
  expect(orders()[1]).toMatchObject({ type: 'BuyItem', city: 502 });
});
