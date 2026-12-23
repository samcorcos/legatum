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

it('a closed connection says why and offers the way back in', async () => {
  const user = userEvent.setup();
  const rejoinOnline = vi.fn(), leaveOnline = vi.fn();
  useGame.setState({ error: MSG_TOO_MANY_WINDOWS, rejoinOnline, leaveOnline });
  render(<ClosedBanner mobile={false} />);

  expect(screen.getByRole('status').textContent).toContain(`You are disconnected from the game.${MSG_TOO_MANY_WINDOWS}`);
  await user.click(screen.getByRole('button', { name: 'Rejoin' }));
  expect(rejoinOnline).toHaveBeenCalledOnce();
  await user.click(screen.getByRole('button', { name: 'Leave' }));
  expect(leaveOnline).toHaveBeenCalledOnce();
});
