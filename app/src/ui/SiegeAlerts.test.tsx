// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { coopVsAiSetup } from '../gameSetup';
import { useGame } from '../store';
import { FakeSocket } from '../test/fakeSocket';
import { FixtureClient } from '../test/fixtureEngine';
import type { CityView, PlayerView } from '../types';
import { SiegeAlerts, siegeDefenseLine } from './SiegeAlerts';
import { neighbors } from '../hex';

vi.mock('../client', async (orig) => ({ ...(await orig<typeof import('../client')>()), createClient: async () => client }));

let client: FixtureClient, root: Root, host: HTMLDivElement;
beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  client = new FixtureClient();
  await client.newGame(coopVsAiSetup('42', [{ name: 'Ada', faction: 'India' }]));
  useGame.setState(useGame.getInitialState(), true);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => {
  act(() => { root.unmount(); useGame.getState().stopResolving(); });
  useGame.getState().leaveOnline();
  host.remove();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const at = { q: 6, r: 4 };
/** The viewer's units are gone and another empire's army holds its only city. */
function fallen(view: PlayerView, free = false): PlayerView {
  const city = { id: 90, name: 'Agra', owner: free ? view.me : 1, ...(free ? {} : { occupied_from: view.me }), pos: at, population: 3, hp: 0, max_hp: 200, visible: true, is_capital: false } as unknown as CityView;
  return { ...view, units: [], cities: [city] };
}
const alert = () => host.querySelector('[data-testid="last-city-alert"]');

it('opens a loaded save on the occupied last city, and says what can save it', async () => {
  const real = client.view.bind(client);
  vi.spyOn(client, 'view').mockImplementation((id) => fallen(real(id)));
  const save = { format: 'legatum-save', version: 1, client: 'wasm', names: ['Ada'], savedAt: new Date(0).toISOString(), turn: 1, game: client.save() } as const;
  await act(async () => { await useGame.getState().loadSave(save as never); root.render(<SiegeAlerts />); });
  expect(useGame.getState().focus?.hex).toEqual(at);
  expect(alert()?.textContent).toContain('Your last city is occupied');
  act(() => host.querySelector<HTMLButtonElement>('[aria-label="Go to Agra"]')!.click());
  expect(useGame.getState().selection).toEqual({ kind: 'city', id: 90 });
});

it('goes to the city its warning names, not to a capital another empire holds', () => {
  const base = fallen(client.view(0)), [agra] = base.cities;
  const team = base.players.find((p) => p.id === 1)!.team;
  const limited = { target: 1200, memory: 20, gold_percent: 20, conquests: [], wars: [{ enemy: team, imposed_on: true }] };
  const capital = { ...agra!, id: 80, name: 'Delhi', owner: 2, original_capital: true };
  const view = { ...base, cities: [capital, agra!], diplomacy: { ...base.diplomacy, limited } } as unknown as PlayerView;
  act(() => { useGame.setState({ views: [view], seat: 0 }); root.render(<SiegeAlerts />); });
  expect(alert()?.textContent).toContain('keep Agra.');
  act(() => host.querySelector<HTMLButtonElement>('[aria-label="Go to Agra"]')!.click());
  expect(useGame.getState().selection).toEqual({ kind: 'city', id: 90 });
});

it('opens a joined online game there, and a new turn shows the warning without moving the map', () => {
  const sockets: FakeSocket[] = [];
  vi.stubGlobal('WebSocket', class extends FakeSocket { constructor(url: string) { super(url); sockets.push(this); } });
  const status = { mode: 'server' as const, has_game: true, turn: 5, seats: [], is_local: false };
  const join = (view: PlayerView) => {
    useGame.setState({ net: { status, mySeat: null, seats: [], conn: 'closed' } });
    act(() => {
      useGame.getState().joinSeat(0, 'Ada');
      const socket = sockets.at(-1)!;
      socket.open();
      socket.push({ type: 'welcome', seat: 0, game_id: 'g1', orders: [] });
      socket.push({ type: 'view', view });
      root.render(<SiegeAlerts />);
    });
    return sockets.at(-1)!;
  };
  const base = client.view(0);
  const socket = join(fallen(base, true));
  expect(alert()).toBeNull();
  act(() => useGame.setState({ focus: null }));
  act(() => socket.push({ type: 'view', view: { ...fallen(base), turn: base.turn + 1 } }));
  expect(alert()).not.toBeNull();
  expect(useGame.getState().focus).toBeNull();
  act(() => useGame.getState().leaveOnline());
  join(fallen(base));
  expect(useGame.getState().focus?.hex).toEqual(at);
});

it('says what the city lost last turn in the short card\'s breakdown', () => {
  const base = client.view(0), [mine] = fallen(base, true).cities;
  const city = { ...mine!, hp: 120, max_hp: 200 } as CityView;
  const report = { turn: base.turn - 1, hits: { 0: [{ city: 90, before: 180, after: 120, lost: 60 }] } };
  act(() => { useGame.setState({ views: [{ ...base, units: [], cities: [city] }], seat: 0, report: report as never }); root.render(<SiegeAlerts />); });
  act(() => host.querySelector<HTMLElement>('.siege-compact-facts')!.click());
  expect(document.querySelector('.tip-bubble:not([hidden])')?.textContent).toContain('120/200 health · −60 last turn');
});

it('names a buyable or 1-turn defender on the siege card of an undefended city (#5246)', () => {
  const base = client.view(0);
  const city = base.cities.find((c) => c.owner === base.me)!;
  const rival = base.players.find((p) => p.id !== base.me && p.team !== base.team)!;
  const adj = neighbors(city.pos)[0]!;
  const enemy = { ...base.units[0]!, id: 9501, owner: rival.id, kind: 'Spearman' as const, military: true, hp: 100, strength: 12, ranged: 0, range: 0, pos: adj };
  const options = city.detail!.options.map((o) => {
    if (o.item.kind === 'Unit' && o.item.unit === 'Spearman') return { ...o, buy_cost: 160, buy_quote: null, buy_blocker: null, buy_block: undefined, turns: 3, resource_blocker: null, no_room: false };
    if (o.item.kind === 'Unit' && o.item.unit === 'Archer') return { ...o, buy_cost: 180, buy_quote: null, buy_blocker: null, buy_block: undefined, turns: 3, resource_blocker: null, no_room: false };
    return { ...o, buy_cost: null, buy_quote: null, turns: 5 };
  });
  const makeView = (gold: number, extraUnits: typeof base.units = [], cityPatch: Partial<CityView> = {}): PlayerView => ({
    ...base,
    economy: { ...base.economy, gold },
    diplomacy: { ...base.diplomacy, relations: [{ ...base.diplomacy.relations[0]!, a: base.team, b: rival.team, state: 'War' }] },
    units: [enemy, ...extraUnits],
    cities: [{ ...city, ...cityPatch, detail: { ...city.detail!, options, ...(cityPatch.detail ?? {}) } }],
  });

  // Buyable defender (picks strongest land combat unit affordable, with Gold price).
  const buyView = makeView(200);
  act(() => { useGame.setState({ views: [buyView], seat: 0, orders: [[]], errors: [[]] }); root.render(<SiegeAlerts />); });
  expect(host.querySelector('[data-testid="siege-defense"]')?.textContent).toBe('Buy a Spearman now (160 Gold).');

  // A friendly Scout inside the city does NOT count as a defender (#5378).
  const ownScout = { ...enemy, id: 9502, owner: base.me, kind: 'Scout' as const, pos: city.pos };
  expect(siegeDefenseLine(makeView(200, [ownScout]), city.id)).toBe('Buy a Spearman now (160 Gold).');

  // Queuing BuyItem for that defender clears the prompt; a combat garrison inside also hides it.
  expect(siegeDefenseLine(buyView, city.id, [{ type: 'BuyItem', city: city.id, item: { kind: 'Unit', unit: 'Spearman' } }])).toBeNull();
  const garrison = { ...enemy, id: 9503, owner: base.me, kind: 'Spearman' as const, pos: city.pos };
  act(() => { useGame.setState({ views: [makeView(200, [garrison])], seat: 0, orders: [[]], errors: [[]] }); root.render(<SiegeAlerts />); });
  expect(host.querySelector('[data-testid="siege-defense"]')).toBeNull();

  // Not enough Gold to buy, but Spearman would finish in 1 turn.
  const oneTurnOptions = options.map((o) => (o.item.kind === 'Unit' && o.item.unit === 'Spearman' ? { ...o, turns: 1 } : o));
  const oneTurnView = makeView(40, [], { detail: { ...city.detail!, options: oneTurnOptions, producing: { kind: 'Building', building: 'Granary' } } });
  act(() => { useGame.setState({ views: [oneTurnView], seat: 0, orders: [[]], errors: [[]] }); root.render(<SiegeAlerts />); });
  expect(host.querySelector('[data-testid="siege-defense"]')?.textContent).toBe('Can finish a Spearman this turn.');

  // Already building Spearman (or switched to it this turn) -> "A Spearman finishes this turn."
  expect(siegeDefenseLine(oneTurnView, city.id, [{ type: 'SetProduction', city: city.id, item: { kind: 'Unit', unit: 'Spearman' } }])).toBe('A Spearman finishes this turn.');

  // Inca uses no Gold -> skips Buy and names the 1-turn finish instead.
  const incaView: PlayerView = {
    ...oneTurnView,
    economy: { ...oneTurnView.economy, gold: 500 },
    players: oneTurnView.players.map((p) => (p.id === base.me ? { ...p, faction: 'Inca' as const } : p)),
  };
  expect(siegeDefenseLine(incaView, city.id)).toBe('Can finish a Spearman this turn.');
});
