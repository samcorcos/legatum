import { expect, it } from 'vitest';
import { headsUp } from './headsUp';
import type { PendingMark, RenderInput } from './render';

const input = (more: Partial<RenderInput> = {}) => ({
  view: { units: [1, 2, 3, 4].map((id) => ({ id })) }, selectedUnit: null, pendingMarks: new Map<number, PendingMark>(), ...more,
}) as unknown as RenderInput;

it('calls the unit picked and those with something to do', () => {
  expect(headsUp(input())).toEqual([]);
  // The unit picked may be one that this view no longer has.
  expect(headsUp(input({ selectedUnit: 9 }))).toEqual([]);
  expect(headsUp(input({ selectedUnit: 3, pendingMarks: new Map<number, PendingMark>([[1, 'move'], [2, 'sleep'], [4, 'ranged']]) }))).toEqual([1, 3, 4]);
});

it('calls everyone while a turn is worked out or played', () => {
  expect(headsUp(input({ hostBusy: true }))).toEqual([1, 2, 3, 4]);
  expect(headsUp(input({ fx: { t: 0 } as unknown as RenderInput['fx'] }))).toEqual([1, 2, 3, 4]);
});
