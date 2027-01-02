// @vitest-environment happy-dom
import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useGame } from '../store';
import { MSG_TOO_MANY_WINDOWS } from '../remote';
import { ClosedBanner, GameErrorToast } from './GameScreen';

beforeEach(() => {
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ error: 'Nothing to fire on there' });
});

afterEach(() => {
  cleanup();
  useGame.setState(useGame.getInitialState(), true);
});

it('announces the error and clears it with the keyboard-reachable Dismiss button', async () => {
  const user = userEvent.setup();
  render(<GameErrorToast />);

  const alert = screen.getByRole('alert');
  expect(alert.textContent).toContain('Nothing to fire on there');
  const dismiss = screen.getByRole('button', { name: 'Dismiss' });
  dismiss.focus();
  await user.keyboard('{Enter}');

  expect(screen.queryByRole('alert')).toBeNull();
  expect(useGame.getState().error).toBeNull();
});

it('capitalizes a raw lowercase engine error when drawn without mutating stored state (#5339)', () => {
  useGame.setState({ error: 'destination is impassable' });
  render(<GameErrorToast />);
  expect(screen.getByRole('alert').textContent).toContain('Destination is impassable');
  expect(useGame.getState().error).toBe('destination is impassable');
});

it('a closed connection says why and offers the way back in', async () => {
  const user = userEvent.setup();
  const rejoinOnline = vi.fn(), leaveOnline = vi.fn();
  useGame.setState({ error: 'No route to that tile.', net: { conn: 'closed', closedReason: MSG_TOO_MANY_WINDOWS } as never, rejoinOnline, leaveOnline });
  render(<ClosedBanner />);

  expect(screen.getByRole('status').textContent).toBe(`You are disconnected from the game.${MSG_TOO_MANY_WINDOWS}RejoinLeave`);
  await user.click(screen.getByRole('button', { name: 'Rejoin' }));
  expect(rejoinOnline).toHaveBeenCalledOnce();
  await user.click(screen.getByRole('button', { name: 'Leave' }));
  expect(leaveOnline).toHaveBeenCalledOnce();
});
