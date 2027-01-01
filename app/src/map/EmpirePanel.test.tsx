// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { coopVsAiSetup } from '../gameSetup';
import { useGame } from '../store';
import { FixtureClient } from '../test/fixtureEngine';
import { SeatBar } from '../ui/SeatBar';
import { useEmpire } from './empire';
import { EmpirePanel } from './EmpirePanel';
import { useEmpirePanel } from './empirePanelShown';

let root: Root, host: HTMLDivElement;
const view = () => useGame.getState().views![0]!;
beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const client = new FixtureClient();
  await client.newGame(coopVsAiSetup('42', [{ name: 'Ada', faction: 'India' }, { name: 'Bo', faction: 'Byzantium' }]));
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ screen: 'game', client, humans: [0, 1], views: [0, 1].map((id) => client.view(id)), ready: [false, false], orders: [[], []], errors: [[], []] });
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => {
  act(() => root.unmount());
  host.remove();
  useEmpire.setState({ empire: false });
  useEmpirePanel.setState({ shown: false, section: 'Overview' });
  vi.unstubAllGlobals();
});

it('has one section button, and a row for what Return opens next', () => {
  act(() => root.render(<EmpirePanel view={view()} />));
  expect([...host.querySelectorAll('.ep-nav [aria-current]')].map((b) => b.textContent)).toEqual(['Overview']);
  const rows = host.querySelectorAll<HTMLButtonElement>('.ep-needs li button');
  expect(rows.length).toBeGreaterThan(0);
  expect(host.querySelector('.ep-gold')?.textContent).toContain('a turn');
});

it('takes the place of This Turn while it shows, and the turn button stays', () => {
  act(() => root.render(<SeatBar />));
  expect(host.querySelector('#turn-details')).not.toBeNull();
  expect(host.querySelector('.touch-turn-controls')).not.toBeNull();
  act(() => useEmpirePanel.setState({ shown: true }));
  expect(host.querySelector('#turn-details')).toBeNull();
  expect(host.querySelector('.turn-action-dock .cta')).not.toBeNull();
  // On touch, the second pair of turn buttons only repeats these two, except while the connection is lost.
  expect(host.querySelector('.touch-turn-controls')).toBeNull();
  const s = useGame.getState(), seat = { seat: 0, name: 'Ada', player: 0, connected: false, ready: false, orders: 0 };
  act(() => useGame.setState({ client: Object.assign(Object.create(s.client), { kind: 'remote' }), net: { status: { is_local: false }, mySeat: 0, conn: 'reconnecting', seats: [seat] } } as never));
  expect(host.querySelector('.touch-turn-controls')).not.toBeNull();
});

it('moves the map for a unit’s orders, and not for a city’s production while the Empire view is open', () => {
  const city = view().cities.find((c) => c.owner === 0)!, unit = view().units.find((u) => u.owner === 0)!;
  useEmpire.setState({ empire: true });
  const before = useGame.getState().focus;
  act(() => useGame.getState().openDecision({ kind: 'city', id: city.id, label: '' }));
  expect(useGame.getState().selection).toEqual({ kind: 'city', id: city.id });
  expect(useGame.getState().focus).toBe(before);
  act(() => useGame.getState().openDecision({ kind: 'unit', id: unit.id, label: '' }));
  expect(useGame.getState().selection).toEqual({ kind: 'unit', id: unit.id });
  expect(useGame.getState().focus?.hex).toEqual(unit.pos);
});

it('online: opens the seats when the host can let a lost player go, and keeps them for a player who is out', () => {
  const s = useGame.getState(), seat = (n: number, name: string, connected: boolean) => ({ seat: n, name, player: n, connected, ready: false, orders: 0 });
  const net = (connected: boolean) => ({ status: { is_local: true }, mySeat: 0, conn: 'open', seats: [seat(0, 'Ada', true), seat(1, 'Bo', connected)] });
  useGame.setState({ client: Object.assign(Object.create(s.client), { kind: 'remote' }), humans: [0], net: net(true) } as never);
  act(() => root.render(<EmpirePanel view={view()} />));
  const details = () => host.querySelector<HTMLDetailsElement>('.sidebar-turn-more');
  expect(details()!.open).toBe(false);
  act(() => useGame.setState({ net: net(false) } as never));
  expect(details()!.open).toBe(true);
  const out = { ...view(), players: view().players.map((p) => (p.id === 0 ? { ...p, alive: false } : p)), cities: [], units: [] };
  act(() => { useGame.setState({ views: [out, view()] }); root.render(<EmpirePanel view={out} />); });
  expect(details()).toBeNull();
  expect(host.querySelector('[aria-label="Room Progress"] [data-testid="online-seat-1"]')?.textContent).toContain('Bo');
});
