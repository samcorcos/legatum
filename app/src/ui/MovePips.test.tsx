// @vitest-environment happy-dom
import { describe, expect, it } from 'vitest';
import { render } from '@testing-library/react';
import { MovePips, MAX_MOVE_PIPS } from './MovePips';

describe('MovePips', () => {
  it('draws one pip per move of the allowance, filled for moves left', () => {
    const { container } = render(<MovePips moves={1} max={3} />);
    const pips = container.querySelector('.move-pips')!;
    expect(pips.getAttribute('aria-label')).toBe('1 of 3 moves');
    expect(pips.querySelectorAll('i')).toHaveLength(3);
    expect(pips.querySelectorAll('i.on')).toHaveLength(1);
  });
  it('adds road moves as extra pips past the allowance', () => {
    const { container } = render(<MovePips moves={4} max={2} />);
    const pips = container.querySelector('.move-pips')!;
    expect(pips.getAttribute('aria-label')).toBe('4 moves: 2 plus 2 from the road');
    expect(pips.querySelectorAll('i.on')).toHaveLength(2);
    expect(pips.querySelectorAll('i.road')).toHaveLength(2);
  });
  it('falls back to the number when there are too many to count at a glance', () => {
    const { container } = render(<MovePips moves={MAX_MOVE_PIPS + 1} max={MAX_MOVE_PIPS + 1} />);
    expect(container.querySelector('.move-pips')).toBeNull();
    expect(container.textContent).toBe(`${MAX_MOVE_PIPS + 1}/${MAX_MOVE_PIPS + 1}`);
  });
});
