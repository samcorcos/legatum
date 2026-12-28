import { expect, it } from 'vitest';
import { BANNER_FOCUS_ALPHA, inHandBoxes, plateAlpha } from './render';
import type { PieceBox } from './tableMarks';

const at = ({ q, r }: { q: number; r: number }) => ({ x: 60 * q, y: 50 * r });
const unit = { x: 100, y: 100, w: 30, h: 60 };
const piece = (held: boolean): PieceBox => ({ pos: { q: 2, r: 2 }, rect: unit, badge: { ...unit, h: 20 }, held });
const step = (q: number, r: number, endsTurn: boolean) => ({ hex: { q, r }, endsTurn, turn: 1 });
type Shown = Parameters<typeof inHandBoxes>[0];
const nothing: Shown = { path: null, pathUnreachable: null };

it('a plate on the 3D table fades over what the player has in hand, and over nothing else', () => {
  const town = { q: 7, r: 7 }, over = { x: 90, y: 130, w: 140, h: 40 };
  expect(plateAlpha(over, town, inHandBoxes(nothing, [piece(false)], at))).toBe(1);
  expect(plateAlpha(over, town, inHandBoxes(nothing, [piece(true)], at))).toBe(BANNER_FOCUS_ALPHA);
  // Not its own garrison, which stands clear of it.
  expect(plateAlpha(over, { q: 2, r: 2 }, inHandBoxes(nothing, [piece(true)], at))).toBe(1);
  // The turn marks of a route, not the line between them.
  const path = [step(2, 3, false), step(4, 3, true), step(5, 3, true)] as unknown as Shown['path'];
  const plate = (x: number) => ({ x: x - 10, y: 140, w: 20, h: 20 });
  expect([120, 240, 300].map((x) => plateAlpha(plate(x), town, inHandBoxes({ ...nothing, path }, [], at)))).toEqual([1, BANNER_FOCUS_ALPHA, BANNER_FOCUS_ALPHA]);
  expect(plateAlpha(plate(300), town, inHandBoxes({ ...nothing, path, pathDoomed: true }, [], at))).toBe(1);
  expect(plateAlpha(plate(300), town, inHandBoxes({ ...nothing, pathUnreachable: { q: 5, r: 3 } }, [], at))).toBe(BANNER_FOCUS_ALPHA);
});
