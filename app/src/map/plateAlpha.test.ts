import { expect, it } from 'vitest';
import { routeBoxes } from './render';

const at = ({ q, r }: { q: number; r: number }) => ({ x: 60 * q, y: 50 * r });
const step = (q: number, r: number, endsTurn: boolean) => ({ hex: { q, r }, endsTurn, turn: 1 });
type Shown = Parameters<typeof routeBoxes>[0];
const nothing: Shown = { path: null, pathUnreachable: null };

it('reserves the turn marks and destination for the banner fade', () => {
  const path = [step(2, 3, false), step(4, 3, true), step(5, 3, true)] as unknown as Shown['path'];
  const centers = (input: Shown) => routeBoxes(input, at).map((r) => r.x + r.w / 2);
  expect(centers({ ...nothing, path })).toEqual([240, 300]);
  expect(centers({ ...nothing, path, pathDoomed: true })).toEqual([]);
  expect(centers({ ...nothing, pathUnreachable: { q: 5, r: 3 } })).toEqual([300]);
});
