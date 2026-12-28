import { expect, it } from 'vitest';
import type { RiverCurve } from './riverArt';
import { runsBack } from './riverFlow';

const curve = (x0: number, x1: number, w0: number, w1: number, estuary = false, y = 0): RiverCurve =>
  ({ p0: { x: x0, y }, pc: { x: (x0 + x1) / 2, y }, p1: { x: x1, y }, w0, w1, estuary, biome: 'temperate', minX: 0, minY: 0, maxX: 0, maxY: 0 });

it('runs every curve toward the sea, whichever way round it was drawn', () => {
  const spring = curve(0, 10, 1, 2), turned = curve(20, 10, 3, 2), mouth = curve(20, 30, 3, 4, true);
  expect([...runsBack([spring, turned, mouth])]).toEqual([turned]);
});

it('runs a river with no known mouth toward its widest end, and takes the curves in any order', () => {
  const a = curve(10, 0, 2, 1), b = curve(10, 20, 2, 3), lone = curve(0, 10, 1, 1, false, 90);
  for (const curves of [[a, b, lone], [lone, b, a]]) {
    const back = runsBack(curves);
    expect([back.has(a), back.has(b)]).toEqual([true, false]);
    expect(back.has(lone)).toBe(runsBack([lone]).has(lone));
  }
});
