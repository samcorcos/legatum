// @vitest-environment happy-dom
import { act } from 'react';
import { cleanup, render } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useLoadingPlate } from './LoadingScreen';

let reducedMotion = false;
vi.mock('../ui/useReducedMotion', () => ({ useReducedMotion: () => reducedMotion }));

function Probe({ active, task }: { active: boolean; task: string | null }) {
  const plate = useLoadingPlate(active, task);
  return (
    <div
      data-testid="plate"
      data-state={plate ? (plate.leaving ? 'leaving' : 'visible') : 'hidden'}
      data-task={plate?.task ?? ''}
    />
  );
}

beforeEach(() => {
  reducedMotion = false;
  vi.useFakeTimers();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe('useLoadingPlate', () => {
  it('does not reset the fade-out timer when unrelated busy task strings change while inactive', () => {
    const { rerender, getByTestId } = render(<Probe active={true} task="Generating map…" />);
    expect(getByTestId('plate').dataset.state).toBe('visible');
    expect(getByTestId('plate').dataset.task).toBe('Generating map…');

    // Work finishes -> enters leaving phase with 450ms fade timer.
    rerender(<Probe active={false} task="Generating map…" />);
    expect(getByTestId('plate').dataset.state).toBe('leaving');
    expect(getByTestId('plate').dataset.task).toBe('Generating map…');

    // Unrelated busy string changes at 200ms and 350ms must NOT reset the 450ms fade timer.
    act(() => { vi.advanceTimersByTime(200); });
    rerender(<Probe active={false} task={null} />);
    expect(getByTestId('plate').dataset.state).toBe('leaving');

    act(() => { vi.advanceTimersByTime(150); });
    rerender(<Probe active={false} task="Saving…" />);
    expect(getByTestId('plate').dataset.state).toBe('leaving');

    // Remaining 100ms completes the original 450ms fade without extension.
    act(() => { vi.advanceTimersByTime(100); });
    expect(getByTestId('plate').dataset.state).toBe('hidden');
  });

  it('cancels the fade-out timer if active becomes true again mid-fade', () => {
    const { rerender, getByTestId } = render(<Probe active={true} task="Loading…" />);
    rerender(<Probe active={false} task={null} />);
    expect(getByTestId('plate').dataset.state).toBe('leaving');

    act(() => { vi.advanceTimersByTime(300); });
    rerender(<Probe active={true} task="Opening save…" />);
    expect(getByTestId('plate').dataset.state).toBe('visible');
    expect(getByTestId('plate').dataset.task).toBe('Opening save…');

    // Advancing past the old 450ms mark must NOT hide the newly active plate.
    act(() => { vi.advanceTimersByTime(500); });
    expect(getByTestId('plate').dataset.state).toBe('visible');
  });

  it('hides immediately without waiting for the fade timer when reduced motion is enabled', () => {
    reducedMotion = true;
    const { rerender, getByTestId } = render(<Probe active={true} task="Loading…" />);
    expect(getByTestId('plate').dataset.state).toBe('visible');
    rerender(<Probe active={false} task={null} />);
    expect(getByTestId('plate').dataset.state).toBe('hidden');
  });
});
