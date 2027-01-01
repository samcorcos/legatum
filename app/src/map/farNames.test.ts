// @vitest-environment happy-dom
import { expect, it, vi } from 'vitest';
import { alarmBy, placeFarNames } from './render';

const NAME = { w: 60, h: 14 };
vi.mock('./sprites', async (original) => ({ ...await original<typeof import('./sprites')>(), nameSprite: () => NAME }));

type Items = Parameters<typeof placeFarNames>[0];
type Box = { x: number; y: number; w: number; h: number };
const meet = (a: Box, b: Box) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
/** Seals as they lie on the screen, and where their names go. */
const names = (at: [number, number][], flags: Box[], kept: Map<number, number | null>, moves: boolean, ring = 0) => {
  const items = at.map(([x, y], id) => ({ c: { id, owner: 0, population: 9 - id }, spec: { name: 'Lucerne' }, cover: { x: x - 11, y: y - 11, w: 22, h: 22 }, far: { x, y, seal: { w: 22, h: 22 }, ...ring && { ring } } })) as unknown as Items;
  placeFarNames(items, 0, null, 1, 'atlas', [], flags, kept, moves);
  return items.map((i) => i.far!.name && { x: i.far!.name.x - i.far!.x, y: i.far!.name.y - i.far!.y, box: { x: i.far!.name.x - 30, y: i.far!.name.y - 7, ...NAME } });
};

it('a zoomed-out name keeps its side while the view moves, whatever comes under it, and changes once it rests', () => {
  const kept = new Map<number, number | null>(), [first] = names([[200, 200]], [], kept, true), flag = first!.box;
  expect(first!.x).toBeGreaterThan(0);
  for (let i = 0; i < 5; i++) expect(names([[200 + i, 200]], [{ ...flag, x: flag.x + 40 - 10 * i }], kept, true)[0]).toMatchObject({ x: first!.x, y: first!.y });
  // Another seal passes right under it.
  expect(names([[200, 200], [240, 200]], [], kept, true)[0]).toMatchObject({ x: first!.x, y: first!.y });
  const [rests] = names([[200, 200]], [flag], kept, false);
  expect(meet(rests!.box, flag)).toBe(false);
  // The flag goes, and it does not hop back.
  expect(names([[200, 200]], [], kept, false)[0]).toEqual(rests);
});

it('a name that had no room comes back only when the view rests', () => {
  const kept = new Map<number, number | null>(), crowd: [number, number][] = [[200, 200], [230, 200], [170, 200], [200, 222], [200, 178]];
  const at = names(crowd, [], kept, false).findIndex((n) => !n);
  expect(at).toBeGreaterThanOrEqual(0);
  const spread = crowd.map(([x, y]): [number, number] => [200 + (x - 200) * 9, 200 + (y - 200) * 9]);
  expect(names(spread, [], kept, true)[at]).toBeFalsy();
  expect(names(spread, [], kept, false)[at]).toBeTruthy();
});

it('with units on every side of its city a name takes the side they cover least, and stays there', () => {
  const kept = new Map<number, number | null>(), sides = [[40, 0, 30], [-40, 0, 30], [0, 16, 8], [0, -16, 30]].map(([x, y, w]) => ({ x: 200 + x! - w! / 2, y: 200 + y! - 6, w: w!, h: 12 }));
  const [at] = names([[200, 200]], sides, kept, false);
  expect(at!.y).toBeGreaterThan(0);
  expect(names([[200, 200]], [...sides, { x: 210, y: 210, w: 12, h: 12 }], kept, false)[0]).toEqual(at);
});

it('a name that kept its side gives way where it leaves another city without one', () => {
  // The second city has room only on its right, where the first one's name hangs.
  const at: [number, number][] = [[200, 200], [110, 200], [85, 200], [110, 222], [110, 178]];
  const [first, second] = names(at, [], new Map([[0, 1]]), false);
  expect(second).toBeTruthy();
  expect(first!.x).toBeGreaterThan(0);
  // Alone it stays where it was.
  expect(names([at[0]!], [], new Map([[0, 1]]), false)[0]!.x).toBeLessThan(0);
});

it('a name stands clear of the ring of a city under attack', () => {
  const [calm] = names([[200, 200]], [], new Map(), false), [alarmed] = names([[200, 200]], [], new Map(), false, 20);
  expect(alarmed!.box.x + 3).toBeGreaterThanOrEqual(220);
  expect(calm!.box.x).toBeLessThan(alarmed!.box.x);
});

it('the alarm of a city under attack stands clear of its name on every side, and of its garrison', () => {
  for (const [x, y] of [[40, 0], [-40, 0], [0, 18], [0, -18]]) {
    const s = alarmBy({ x: 0, y: 0, name: { x: x!, y: y! } }), r = 11 * 0.85;
    expect(meet({ x: s.x * r - 8, y: s.y * r - 8, w: 16, h: 16 }, { x: x! - 30, y: y! - 5, w: 60, h: 10 })).toBe(false);
    expect(s).not.toEqual({ x: 1, y: 1 });
  }
  expect(alarmBy({ x: 0, y: 0 })).toEqual({ x: 1, y: -1 });
});
