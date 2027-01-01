import { expect, it } from 'vitest';
import { gather } from './unitGroups';

const stand = (id: number, x: number, y: number, kind = 'mine') => ({ id, x, y, kind });
const groups = (all: ReturnType<typeof stand>[]) => [...gather(all)].map(([lead, of]) => [lead.id, of.map((s) => s.id)]);

it('units close together share one mark, in the middle of them', () => {
  expect(groups([stand(1, 0, 0), stand(2, 20, 0), stand(3, 40, 0), stand(4, 200, 0)])).toEqual([[2, [1, 2, 3]], [4, [4]]]);
});

it('units of another kind keep their own', () => {
  expect(groups([stand(1, 0, 0), stand(2, 5, 0, 'theirs'), stand(3, 5, 0)])).toEqual([[1, [1, 3]], [2, [2]]]);
});

it('every unit is in exactly one group, however they stand', () => {
  const all = Array.from({ length: 300 }, (_, i) => stand(i, (i * 37) % 400, (i * 91) % 300, String(i % 3)));
  const seen = groups(all).flatMap(([, of]) => of as number[]);
  expect(seen.sort((a, b) => a - b)).toEqual(all.map((s) => s.id));
});
