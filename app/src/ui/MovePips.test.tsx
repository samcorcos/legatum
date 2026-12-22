// @vitest-environment happy-dom
import { describe, expect, it } from 'vitest';
import { render } from '@testing-library/react';
import { movesSentence } from '../moveWords';
import { MovePips, MAX_MOVE_PIPS } from './MovePips';

describe('MovePips', () => {
  it('draws one filled pip per move of the allowance', () => {
    const { container } = render(<MovePips moves={3} max={3} bonus={null} />);
    const pips = container.querySelector('.move-pips')!;
    expect(pips.getAttribute('aria-label')).toBe('3 moves');
    expect(pips.querySelectorAll('i.on')).toHaveLength(3);
    expect(pips.querySelectorAll('i.bonus')).toHaveLength(0);
  });
  it('adds a start-of-turn bonus as gilt pips and names its source', () => {
    const road = render(<MovePips moves={4} max={2} bonus="railway" />).container.querySelector('.move-pips')!;
    expect(road.getAttribute('aria-label')).toBe('4 moves, including 2 from starting on a railway');
    expect(road.querySelectorAll('i.on')).toHaveLength(2);
    expect(road.querySelectorAll('i.bonus')).toHaveLength(2);
    const coast = render(<MovePips moves={3} max={2} bonus="coast" />).container.querySelector('.move-pips')!;
    expect(coast.getAttribute('aria-label')).toBe('3 moves, including 1 from starting on the Coast');
    expect(coast.querySelectorAll('i.bonus')).toHaveLength(1);
  });
  it("names both counts when a rival's Railways is unknown", () => {
    const { container } = render(<MovePips moves={3} max={2} bonus="maybeRailway" />);
    expect(container.querySelector('.move-pips')!.getAttribute('aria-label')).toBe('3 moves, or 4 if its empire knows Railways');
  });
  it('counts a single move as "1 move"', () => {
    const { container } = render(<MovePips moves={1} max={2} bonus={null} />);
    expect(container.querySelector('.move-pips')!.getAttribute('aria-label')).toBe('1 move');
  });
  it('says the bonus once in the hover sentence', () => {
    expect(movesSentence(4, 2, 'railway')).toBe('Moves this turn: 4, including 2 from starting on a railway.');
    expect(movesSentence(3, 2, 'road')).toBe('Moves this turn: 3, including 1 from starting on a road.');
    expect(movesSentence(2, 2, null)).toBe('Moves this turn: 2.');
  });
  it('falls back to the number when there are too many to count at a glance', () => {
    const { container } = render(<MovePips moves={MAX_MOVE_PIPS + 1} max={MAX_MOVE_PIPS + 1} bonus={null} />);
    expect(container.querySelector('.move-pips')).toBeNull();
    expect(container.textContent).toBe(`${MAX_MOVE_PIPS + 1}`);
  });
});
