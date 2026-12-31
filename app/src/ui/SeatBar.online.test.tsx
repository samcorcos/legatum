// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { RemoteClient, type ServerStatus } from '../remote';
import { useGame } from '../store';
import { SeatBar } from './SeatBar';

let container: HTMLDivElement;
let root: Root;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
});
afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});

it('waits for living online players and drops eliminated players from the waiting text', async () => {
  const mock = new FixtureClient();
  await mock.newGame(await mock.standardSetup('7', 'India', 'Byzantium', 'Ana', 'Ben'));
  const view = mock.view(0);
  const seats: ServerStatus['seats'] = view.players.slice(0, 3).map((p, seat) => ({
    seat, player: p.id, name: p.name, faction: p.faction,
    connected: true, reserved: true, ready: seat === 0, orders: 0,
  }));
  useGame.setState({
    client: new RemoteClient(0, 'Ana'), views: [view], humans: [0], seat: 0,
    ready: [true], orders: [[]], errors: [[]],
    net: {
      status: { mode: 'server', has_game: true, turn: view.turn, seats, is_local: true },
      seats, mySeat: 0, conn: 'open', turnSecondsLeft: 75,
    },
  });
  act(() => root.render(<SeatBar />));
  expect(container.querySelector('[role=timer]')?.textContent).toBe('Turn ends in 1:15');
  const label = () => container.querySelector('.cta-label')?.textContent;
  expect(label()).toBe(`Waiting for ${seats[1].name}, ${seats[2].name}…`);
  // A pause is what holds the turn, not the players who aren't Ready, and the clock says it is stopped.
  act(() => useGame.setState({ net: { ...useGame.getState().net!, pausedBy: 'Ben' } }));
  expect(label()).toBe('Game paused');
  expect(container.querySelector('[role=timer]')?.textContent).toBe('Paused with 1:15 left');
  act(() => useGame.setState({ net: { ...useGame.getState().net!, pausedBy: null } }));
  act(() => useGame.setState({
    views: [{ ...view, players: view.players.map((p) => p.id === seats[1].player ? { ...p, alive: false } : p) }],
  }));
  expect(label()).toBe(`Waiting for ${seats[2].name}…`);
  const net = useGame.getState().net!;
  act(() => useGame.setState({
    net: { ...net, seats: seats.map((s) => s.seat === 2 ? { ...s, ready: true } : s) },
  }));
  expect(label()).toBe('Resolving…');
  act(() => useGame.setState({ net: { ...useGame.getState().net!, conn: 'reconnecting' } }));
  // With the connection down, the turn waits for that, not for the others: the button says it, once.
  expect(container.querySelector('[role=timer]')?.textContent).toBe('Timer unavailable');
  expect(label()).toBe('Reconnecting');
  act(() => useGame.setState({ net: { ...useGame.getState().net!, turnSecondsLeft: null } }));
  expect(container.querySelector('[role=timer]')).toBeNull();
  // Still planning: the next decision can be opened while the app reconnects, and only then. Ready can't be given.
  const button = () => container.querySelector<HTMLButtonElement>('.cta')!;
  const anyway = () => container.querySelector<HTMLButtonElement>('.ready-anyway');
  act(() => useGame.setState({ ready: [false] }));
  expect(button().disabled).toBe(false);
  expect(label()).not.toBe('Reconnecting');
  expect(anyway()!.disabled).toBe(true);
  act(() => useGame.setState({ net: { ...useGame.getState().net!, conn: 'closed' } }));
  expect(button().disabled).toBe(true);
  expect(button().textContent).toBe('Disconnected');
  expect(anyway()).toBeNull();
});

it('puts the End turn question away once the connection is over, so the banner can be used, but not while it is retrying', async () => {
  const mock = new FixtureClient();
  await mock.newGame(await mock.standardSetup('7', 'India', 'Byzantium', 'Ana', 'Ben'));
  const view = mock.view(0);
  const orders = [[]];
  const net = { status: { mode: 'server' as const, has_game: true, turn: view.turn, seats: [], is_local: false }, seats: [], mySeat: 0, conn: 'open' as const, turnSecondsLeft: null };
  useGame.setState({
    client: new RemoteClient(0, 'Ana'), views: [view], humans: [0], seat: 0, ready: [false], orders, errors: [[]], net,
    endTurnConfirmation: { seat: 0, view, orders: orders[0] },
  });
  act(() => root.render(<SeatBar />));
  const open = () => !!container.querySelector('dialog.end-turn-confirmation');
  expect(open()).toBe(true);
  act(() => useGame.setState({ net: { ...net, conn: 'reconnecting' } }));
  expect(open()).toBe(true);
  act(() => useGame.setState({ net: { ...net, conn: 'taken' } }));
  expect(open()).toBe(false);
});

it('lets the host remove an open seat no guest has taken, so it stops holding up the turn', async () => {
  const mock = new FixtureClient();
  await mock.newGame(await mock.standardSetup('7', 'India', 'Byzantium', 'Ana', 'Ben'));
  const view = mock.view(0);
  const seats: ServerStatus['seats'] = view.players.slice(0, 2).map((p, seat) => ({
    seat, player: p.id, name: p.name, faction: p.faction,
    connected: seat === 0, reserved: seat === 0, ready: false, orders: 0,
  }));
  useGame.setState({
    client: new RemoteClient(0, 'Ana'), views: [view], humans: [0], seat: 0,
    ready: [false], orders: [[]], errors: [[]],
    net: {
      status: { mode: 'server', has_game: true, turn: view.turn, seats, is_local: true },
      seats, mySeat: 0, conn: 'open', turnSecondsLeft: null,
    },
  });
  act(() => root.render(<SeatBar />));
  const remove = container.querySelector<HTMLButtonElement>(`[data-testid=online-seat-1] .remove-player`);
  expect(remove).not.toBeNull();
  act(() => remove!.click());
  act(() => container.querySelector<HTMLButtonElement>(`[data-testid=online-seat-1] .seat-confirm .confirm`)!.click());
  // The store passes the request on: with no live connection in this test it asks to connect
  // first, where before it dropped the request for a seat with nobody connected.
  expect(useGame.getState().error).toBeTruthy();
});
