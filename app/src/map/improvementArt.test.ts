import { expect, it } from 'vitest';
import { counterFootprint, hasPaintedImprovementArt, IMPROVEMENT_CORE_HH, IMPROVEMENT_CORE_HW, improvementDetail, improvementOffset, improvementSize, improvementStem, missingImprovementArt } from './improvementArt';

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

it('nudges improvement art upward off a city banner covering the lower half of a north-east ring-1 hex', () => {
  const r = 45;
  const x = 400 + r * 0.866, y = 300 - r * 1.5;
  const banner = { x: 400 - r * 1.4, y: 300 - r * 1.5, w: r * 2.8, h: r * 0.9 };
  const off = improvementOffset(x, y, r, [banner]);
  expect(off.dy).toBeLessThan(0);
  const hw = r * IMPROVEMENT_CORE_HW, hh = r * IMPROVEMENT_CORE_HH;
  const box = { x: x + off.dx - hw, y: y + off.dy - hh, w: hw * 2, h: hh * 2 };
  expect(box.y + box.h).toBeLessThanOrEqual(banner.y);
});

it('uses paintings at normal zoom and the existing badge tier farther out', () => {
  expect(improvementDetail(22)).toBe('art');
  expect(improvementDetail(21.9)).toBe('badge');
  expect(improvementSize(45)).toBeLessThan(92); // smaller than the standard city miniature (CITY_WORLD)
});
