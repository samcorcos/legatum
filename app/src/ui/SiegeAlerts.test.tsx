// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { coopVsAiSetup } from '../gameSetup';
import { useGame } from '../store';
import { FakeSocket } from '../test/fakeSocket';
import { FixtureClient } from '../test/fixtureEngine';
import type { CityView, PlayerView } from '../types';
import { SiegeAlerts } from './SiegeAlerts';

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
