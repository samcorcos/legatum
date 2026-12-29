// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { EndGameDialog } from './EndGameDialog';

afterEach(cleanup);

it.each([[false, 'End this game?'], [true, 'End the game for everyone?']] as const)('asks first, with Keep playing in focus (everyone: %s)', (everyone, title) => {
  const onEnd = vi.fn(), onCancel = vi.fn();
  render(<EndGameDialog everyone={everyone} onEnd={onEnd} onCancel={onCancel} />);
  expect(screen.getByRole('heading', { name: title })).toBeTruthy();
  const keep = screen.getByRole('button', { name: 'Keep playing' });
  expect(document.activeElement).toBe(keep);
  fireEvent.click(keep);
  expect(onCancel).toHaveBeenCalledOnce();
  expect(onEnd).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole('button', { name: 'End game' }));
  expect(onEnd).toHaveBeenCalledOnce();
});
