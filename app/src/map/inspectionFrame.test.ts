import { expect, it } from 'vitest';
import { inspectionFrame } from './inspectionFrame';

const area = {left:8,top:8,right:992,bottom:592};
const panels = [
  {left:6,right:346,top:62,bottom:419},
  {left:6,right:257,top:411,bottom:594},
  {left:694,right:994,top:335,bottom:600},
  {left:477,right:994,top:52,bottom:136},
  {left:-10,right:1010,top:-10,bottom:62},
];

it('clears the Zürich and Geneva rings at 1000×600 without a lateral jump when already clear', () => {
  const r = 36 * 4.8;
  const ring = inspectionFrame({x:440,y:292}, r, area, panels)!;
  expect(ring.x - Math.sqrt(3)*r/2).toBeGreaterThan(346);
  expect(ring.y + r).toBeLessThan(area.bottom);
  expect(inspectionFrame(ring, r, area, panels)).toEqual(ring);
  const geneva = {x:500, y:410};
  expect(inspectionFrame(geneva, r, area, panels)).toEqual(geneva);
  expect(inspectionFrame(geneva, r, area, [area])).toBeNull();
});

it('keeps the larger framing stationary when it already fits', () => {
  const p = {x:660, y:442};
  expect(inspectionFrame(p, 36*4.8, {...area,right:1432,bottom:892},
    [{left:370,right:634,top:695,bottom:894}])).toEqual(p);
});

it('keeps a tall town\'s sign clear of the panels too, and the ring alone where both do not fit', () => {
  const r = 36 * 3, sign = {left:95, right:95, top:210, bottom:-120}, from = {x:520, y:250};
  expect(inspectionFrame(from, r, area, panels)).toEqual(from);
  const both = inspectionFrame(from, r, area, panels, sign)!;
  expect(both).toEqual({x:520, y:136 + 210});
  expect(both.y + r).toBeLessThan(area.bottom);
  expect(inspectionFrame(both, r, area, panels, sign)).toEqual(both);
  expect(inspectionFrame(from, r, area, panels, {...sign, top:400})).toEqual(from);
});
