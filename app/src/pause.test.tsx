// @vitest-environment happy-dom
// Pausing an online game: the message to the host, who the banner names, and the menu row.
import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { canPause, pausedLine, setPaused } from './pause';
import { RemoteClient, type SeatStatus } from './remote';
import { useGame } from './store';
import { FakeSocket } from './test/fakeSocket';
import { coopVsAiSetup } from './gameSetup';
import { FixtureClient } from './test/fixtureEngine';
import { GameMenu } from './ui/GameMenu';

beforeEach(() => { useGame.setState(useGame.getInitialState(), true); });
afterEach(() => {
  useGame.getState().leaveOnline();
  vi.unstubAllGlobals();
  localStorage.clear();
});

async function online(pause: boolean) {
  const setup = coopVsAiSetup('42', [{ name: 'Ada', faction: 'India' }, { name: 'Bo', faction: 'Byzantium' }]);
  const engine = new FixtureClient();
  await engine.newGame(setup);
  const view = engine.view(0);
  const socket = new FakeSocket('ws://host/ws');
  vi.stubGlobal('WebSocket', class { constructor() { return socket; } });
  const seats = view.players.filter((p) => p.is_human).map((p, seat) => ({
    seat, player: p.id, name: p.name, faction: p.faction, connected: true, ready: false, orders: 0,
  })) as SeatStatus[];
  useGame.setState({ net: { status: { mode: 'server', has_game: true, turn: view.turn, seats, is_local: false }, mySeat: null, seats, conn: 'closed' } });
  useGame.getState().joinSeat(0, 'Ada');
  socket.open();
  socket.push({ type: 'welcome', seat: 0, game_id: 'g1', orders: [], ...(pause ? { pause: true } : {}) });
  socket.push({ type: 'view', view });
  await Promise.resolve();
  return { socket, seats };
}

it('sends the state it wants, and every player reads who paused', async () => {
  const { socket, seats } = await online(true);
  const s = useGame.getState;
  expect(canPause(s())).toBe(true);
  expect(pausedLine(s().net)).toBeNull();
  setPaused(true);
  expect(socket.sent.at(-1)).toEqual({ type: 'pause', game_id: 'g1', paused: true });
  // Nothing shows until the host says so.
  expect(pausedLine(s().net)).toBeNull();
  socket.push({ type: 'seats', seats, turn_seconds_left: 20, paused_by: 'Ada' });
  expect(pausedLine(s().net)).toBe('Ada paused the game.');
  socket.push({ type: 'seats', seats, paused_by: 'Bo' });
  expect(pausedLine(s().net)).toBe('Bo paused the game.');
  // Someone else took the pauser's seat, here our own: the pause keeps the first name, and we can resume.
  socket.push({ type: 'seats', seats, paused_by: 'Zed' });
  expect(pausedLine(s().net)).toBe('Zed paused the game.');
  expect(canPause(s())).toBe(true);
  setPaused(false);
  expect(socket.sent.at(-1)).toEqual({ type: 'pause', game_id: 'g1', paused: false });
  socket.push({ type: 'seats', seats });
  expect(pausedLine(s().net)).toBeNull();
});

it('a host from before pausing offers no control and gets no message', async () => {
  const { socket } = await online(false);
  expect(canPause(useGame.getState())).toBe(false);
  setPaused(true);
  expect(socket.types()).not.toContain('pause');
});

it('the menu pauses, then offers to resume', async () => {
  const { socket, seats } = await online(true);
  expect(useGame.getState().client).toBeInstanceOf(RemoteClient);
  render(<GameMenu />);
  fireEvent.click(screen.getByRole('button', { name: 'Menu' }));
  fireEvent.click(screen.getByRole('button', { name: 'Pause the game' }));
  expect(socket.sent.at(-1)).toMatchObject({ type: 'pause', paused: true });
  socket.push({ type: 'seats', seats, paused_by: 'Ada' });
  fireEvent.click(screen.getByRole('button', { name: 'Menu' }));
  fireEvent.click(await screen.findByRole('button', { name: 'Resume the game' }));
  expect(socket.sent.at(-1)).toMatchObject({ type: 'pause', paused: false });
});
