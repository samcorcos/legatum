import { expect, it } from 'vitest';
import { counterFootprint, hasPaintedImprovementArt, improvementBounds, improvementDetail, improvementLayout, improvementSize, improvementStem, missingImprovementArt } from './improvementArt';

it('leaves the counters\' footprint bare: wider for a stack, lower on a city tile', () => {
  const one = counterFootprint(40, 1, false), two = counterFootprint(40, 2, false), town = counterFootprint(40, 1, true);
  expect(one.x).toBeCloseTo(-(one.x + one.w));
  expect(two.w).toBeGreaterThan(one.w * 1.8);
  expect(two.h).toBeGreaterThan(one.h);
  expect(town.y).toBeGreaterThan(one.y);
  expect(one.w).toBeGreaterThan(2 * 17 * 0.9);
});

it('ships a painted form for every resource improvement and reuses painted Farm and Mine art on bare terrain', () => {
  expect(missingImprovementArt()).toEqual([]);
  expect(['Farm', 'Pasture', 'Quarry', 'Mine'].map((kind) => improvementStem(kind as 'Farm' | 'Pasture' | 'Quarry' | 'Mine', false))).toEqual(['farm', 'pasture', 'quarry', 'mine']);
  expect(['Farm', 'Pasture', 'Quarry', 'Mine'].map((kind) => improvementStem(kind as 'Farm' | 'Pasture' | 'Quarry' | 'Mine', true))).toEqual(['irrigated-farm', 'ranch', 'deep-quarry', 'deep-mine']);
  expect(['SaltpetreWorks', 'OilWell', 'QuartzMine'].map((kind) => improvementStem(kind as 'SaltpetreWorks' | 'OilWell' | 'QuartzMine', false))).toEqual(['saltpetre-works', 'oil-well', 'quartz-mine']);
  expect(hasPaintedImprovementArt('Farm', false)).toBe(true);
  expect(hasPaintedImprovementArt('Farm', true)).toBe(true);
  expect(hasPaintedImprovementArt('Mine', false)).toBe(true);
  expect(hasPaintedImprovementArt('Mine', true)).toBe(true);
});

it('places improvement art completely clear of an own city banner on NE and NW ring-1 hexes', () => {
  const r = 45, cx0 = 400, cy0 = 300;
  // Realistic own-city banner with growth + production meters: bottom at cy0 - 1.20*r, top at cy0 - 2.43*r.
  const ownBanner = { x: cx0 - 75, y: cy0 - r * 2.43, w: 150, h: r * 1.23 };
  for (const dx of [-r * 0.866, r * 0.866]) {
    const x = cx0 + dx, y = cy0 - r * 1.5;
    const layout = improvementLayout(x, y, r, [ownBanner]);
    const box = improvementBounds(layout.x, layout.y, layout.size);
    const overlaps = box.x + box.w > ownBanner.x && box.x < ownBanner.x + ownBanner.w
      && box.y + box.h > ownBanner.y && box.y < ownBanner.y + ownBanner.h;
    expect(overlaps).toBe(false);
    expect(box.y).toBeGreaterThanOrEqual(y - r);
    expect(box.y + box.h).toBeLessThanOrEqual(y + r);
  }
});

it('uses paintings at normal zoom and the existing badge tier farther out', () => {
  expect(improvementDetail(22)).toBe('art');
  expect(improvementDetail(21.9)).toBe('badge');
  expect(improvementSize(45)).toBeLessThan(92); // smaller than the standard city miniature (CITY_WORLD)
});
