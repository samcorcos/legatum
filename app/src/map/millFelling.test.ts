import { expect, it } from 'vitest';
import { millFelling } from './forest';
import { HEX_SIZE } from './grid';

it('clears the yard glade, thins the edge with stumps and leaves the far wood standing', () => {
  expect(millFelling(0, 0, 7, [], 0.9)).toBe('clear');
  expect(millFelling(HEX_SIZE * 0.2, HEX_SIZE * 0.1, 7, [], 0.9)).toBe('clear');
  // Past the thinned edge the forest stands, whatever the roll.
  for (const pick of [0, 0.5, 0.99]) expect(millFelling(HEX_SIZE * 0.85, 0, 7, [], pick)).toBe('stand');
  // In the thinned edge some trees are felled, most stand.
  const edge = [0.05, 0.2, 0.5, 0.9].map((p) => millFelling(HEX_SIZE * 0.7, 0, 7, [], p));
  expect(edge).toContain('stump');
  expect(edge.filter((c) => c === 'stand').length).toBeGreaterThanOrEqual(2);
});

it('fells a lane towards a neighbouring mill, and only on that side', () => {
  const east: [number, number][] = [[1, 0]];
  expect(millFelling(HEX_SIZE * 0.85, 0, 7, east, 0.9)).not.toBe('stand');
  expect(millFelling(-HEX_SIZE * 0.85, 0, 7, east, 0.9)).toBe('stand');
  expect(millFelling(HEX_SIZE * 0.85, HEX_SIZE * 0.4, 7, east, 0.9)).toBe('stand');
});
