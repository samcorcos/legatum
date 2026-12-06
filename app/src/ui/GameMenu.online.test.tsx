// @vitest-environment happy-dom
import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { onlinePlayTimeKey } from '../activePlayTime';
import { RemoteClient } from '../remote';
import { useGame } from '../store';
import { GameMenu } from './GameMenu';

afterEach(() => {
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

it.each([true, false])('offers Research in the menu only in observer God view (god %s)', (god) => {
  useGame.setState({ observer: { ...useGame.getState().observer, active: god, perspective: 'god' } });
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
