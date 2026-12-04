import { expect, it } from 'vitest';
import { counterFootprint, hasPaintedImprovementArt, improvementBounds, improvementDetail, improvementLayout, improvementSize, improvementStem, MIN_IMPROVEMENT_SCALE, missingImprovementArt } from './improvementArt';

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
  expect(hasPaintedImprovementArt('LumberMill', false)).toBe(true);
  expect(hasPaintedImprovementArt('Aquaculture', false)).toBe(true);
});

it('places improvement art clear of a metropolis banner and omits it when a hamlet banner leaves no readable clear pocket', () => {
  const r = 45, cx0 = 400, cy0 = 300;
  // Metropolis banner sits high enough that a full readable pocket exists below it on NE/NW ring-1 hexes.
  const metroBanner = { x: cx0 - 75, y: cy0 - r * 2.8, w: 150, h: r * 1.2 };
  // Hamlet banner sits right across the middle of the NE/NW hex: omit rather than drawing hidden under the banner.
  const hamletBanner = { x: cx0 - 75, y: cy0 - r * 2.0, w: 150, h: r * 1.25 };
  for (const dx of [-r * 0.866, r * 0.866]) {
    const x = cx0 + dx, y = cy0 - r * 1.5;
    const clearLayout = improvementLayout(x, y, r, [metroBanner]);
    expect(clearLayout).not.toBeNull();
    expect(clearLayout!.size).toBeGreaterThanOrEqual(improvementSize(r) * MIN_IMPROVEMENT_SCALE);
    const box = improvementBounds(clearLayout!.x, clearLayout!.y, clearLayout!.size);
    const overlaps = box.x + box.w > metroBanner.x && box.x < metroBanner.x + metroBanner.w
      && box.y + box.h > metroBanner.y && box.y < metroBanner.y + metroBanner.h;
    expect(overlaps).toBe(false);

    const crowded = improvementLayout(x, y, r, [hamletBanner]);
    expect(crowded).toBeNull();
  }
});

it('uses paintings at normal zoom and the existing badge tier farther out', () => {
  expect(improvementDetail(22)).toBe('art');
  expect(improvementDetail(21.9)).toBe('badge');
  expect(improvementSize(45)).toBeLessThan(92); // smaller than the standard city miniature (CITY_WORLD)
});

it('draws every painted improvement at the towns\' world scale, never larger than its hex-filling size', async () => {
  const { improvementWorldScale } = await import('./worldScale');
  const { default: data } = await import('./worldScale.json');
  const { readdirSync } = await import('node:fs');
  const { resolve } = await import('node:path');
  const stems = readdirSync(resolve(__dirname, '../assets/improvements'))
    .filter((f) => f.endsWith('.png') && !f.endsWith('-64.png') && !f.endsWith('-128.png'))
    .map((f) => f.replace('.png', ''));
  for (const stem of stems) {
    expect(Object.keys(data.improvements), `${stem} needs its measured world scale`).toContain(stem);
    expect(improvementWorldScale(stem)).toBeGreaterThan(0);
    expect(improvementWorldScale(stem)).toBeLessThanOrEqual(1);
  }
  // Repainted at the towns' world scale, the saltpetre works and lumber mill no longer need close-up shrinking.
  expect(improvementWorldScale('saltpetre-works')).toBeGreaterThanOrEqual(0.85);
  expect(improvementWorldScale('lumber-mill')).toBeGreaterThanOrEqual(0.85);
});
