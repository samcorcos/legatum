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

it.each([true, false])('shows this browser’s active play time for an online seat (host %s)', (isHost) => {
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
  expect(screen.getByLabelText('Active play time').textContent).toBe('Active play in this browser: 1 h 2 min');
  unmount();
});
