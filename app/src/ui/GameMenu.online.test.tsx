// @vitest-environment happy-dom
import { act, fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { onlinePlayTimeKey } from '../activePlayTime';
import { RemoteClient } from '../remote';
import { useGame } from '../store';
import { citiesFixture } from '../test/citiesFixture';
import { viewFromFixture } from '../test/fixtureEngine';
import { approveFeedback, forgetFeedbackAccount } from '../test/feedbackAccount';
import { GameMenu } from './GameMenu';

afterEach(() => {
  forgetFeedbackAccount();
  localStorage.clear();
  useGame.setState(useGame.getInitialState(), true);
});

it.each([true, false])('shows no play-time line for an online seat (host %s)', (isHost) => {
  const seat = isHost ? 0 : 2;
  const remote = new RemoteClient(seat, isHost ? 'Host' : 'Guest');
  remote.gameId = 'existing-game';
  localStorage.setItem(onlinePlayTimeKey(remote.gameId, seat), '3720');
  useGame.setState({
    client: remote,
    net: {
      status: { mode: 'server', has_game: true, turn: 4, seats: [], is_local: isHost },
      mySeat: seat,
      seats: [],
      conn: 'open',
    },
  });

  const { unmount } = render(<GameMenu />);
  fireEvent.click(screen.getByRole('button', { name: 'Menu' }));
  expect(screen.queryByText(/Active play/)).toBeNull();
  expect(screen.getByRole('button', { name: 'Settings' })).toBeTruthy();
  unmount();
});

it.each(['observer', 'spectator', null])('offers Research in the menu only in God view, a watcher\'s or an eliminated player\'s (%s)', (god) => {
  const { observer, spectator } = useGame.getState();
  useGame.setState({ observer: { ...observer, active: god === 'observer', perspective: 'god' }, spectator: { ...spectator, unlocked: god === 'spectator', perspective: 'god' } });
  const { unmount } = render(<GameMenu />);
  fireEvent.click(screen.getByRole('button', { name: 'Menu' }));
  const research = screen.queryByRole('button', { name: 'Research' });
  if (!god) {
    expect(research).toBeNull();
  } else {
    fireEvent.click(research!);
    expect(useGame.getState().techOpen).toBe(true);
    expect(useGame.getState().orders.flat()).toHaveLength(0);
  }
  unmount();
});

it('leaves, pauses and resumes from the command bar only when that is what was typed or picked', async () => {
  const remote = new RemoteClient(0, 'Guest');
  vi.spyOn(remote, 'canPause').mockReturnValue(true);
  const pause = vi.spyOn(remote, 'setPaused').mockResolvedValue(undefined as never), leaveOnline = vi.fn();
  const net = { status: { mode: 'server' as const, has_game: true, turn: 2, seats: [], is_local: false }, mySeat: 0, seats: [], conn: 'open' as const };
  useGame.setState({ client: remote, net, leaveOnline, views: [viewFromFixture(citiesFixture(), 0)], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });
  const { unmount } = render(<GameMenu />);
  const enter = async (query: string, keys = '{Enter}') => {
    if (!screen.queryByRole('combobox')) fireEvent.keyDown(window, { key: 'k', ctrlKey: true });
    await userEvent.clear(screen.getByRole('combobox'));
    await userEvent.type(screen.getByRole('combobox'), query);
    if (keys) await userEvent.keyboard(keys);
  };
  for (const query of ['seat', 'free', 'new', 'main menu', 'leave', 'how do I quit?']) await enter(query);
  expect(leaveOnline).not.toHaveBeenCalled();
  for (const query of ['resume', 'unpause', 'timer', 'stop']) await enter(query);
  expect(pause).not.toHaveBeenCalled();
  // Another player pauses while "pause" is typed: Enter must not resume the game.
  await enter('pause', '');
  act(() => useGame.setState({ net: { ...net, pausedBy: 'Ada' } as never }));
  await userEvent.keyboard('{Enter}');
  for (const query of ['pause', 'stop']) await enter(query);
  expect(pause).not.toHaveBeenCalled();
  await enter('resume');
  expect(pause).toHaveBeenCalledOnce();
  await enter('leave', '{ArrowDown}{Enter}');
  expect(leaveOnline).toHaveBeenCalledOnce();
  unmount();
});

it('names what the feedback switch will do, so typing its state never turns it over', async () => {
  vi.stubGlobal('SpeechRecognition', class {});
  await approveFeedback();
  useGame.setState({ views: [viewFromFixture(citiesFixture(), 0)], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });
  const { unmount } = render(<GameMenu />);
  for (const [on, state] of [[false, 'Off'], [true, 'On']] as const) {
    act(() => useGame.setState({ liveFeedbackEnabled: on }));
    fireEvent.keyDown(window, { key: 'k', ctrlKey: true });
    for (const query of ['Live game feedback · ' + state, 'feedback ' + state]) {
      await userEvent.clear(screen.getByRole('combobox'));
      await userEvent.type(screen.getByRole('combobox'), query + '{Enter}');
      expect(useGame.getState().liveFeedbackEnabled, query).toBe(on);
    }
    await userEvent.clear(screen.getByRole('combobox'));
    await userEvent.type(screen.getByRole('combobox'), `turn ${on ? 'off' : 'on'} live{ArrowDown}{Enter}`);
    expect(useGame.getState().liveFeedbackEnabled).toBe(!on);
  }
  unmount();
  vi.unstubAllGlobals();
});

it.each([[true, true], [true, false], [false, true]])('offers voice feedback only to approved hosts (host %s, approved %s)', async (isHost, approved) => {
  if (approved) await approveFeedback();
  vi.stubGlobal('SpeechRecognition', class {});
  useGame.setState({
    client: new RemoteClient(isHost ? 0 : 1, 'Ana'), views: [viewFromFixture(citiesFixture(), 0)], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false],
    net: { status: { mode: 'server', has_game: true, turn: 2, seats: [], is_local: isHost }, mySeat: isHost ? 0 : 1, seats: [], conn: 'open' },
  });
  const { unmount } = render(<GameMenu />);
  fireEvent.click(screen.getByRole('button', { name: 'Menu' }));
  const row = screen.queryByTestId('menu-live-feedback');
  expect(!!row).toBe(isHost && approved);
  if (row) {
    fireEvent.click(row);
    expect(useGame.getState().liveFeedbackEnabled).toBe(true);
  }
  unmount();
  vi.unstubAllGlobals();
});
