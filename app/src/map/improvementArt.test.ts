import { expect, it, vi } from 'vitest';

const ground = vi.hoisted(() => ({ loaded: true }));
vi.mock('./groundTerrain', () => ({ improvementGroundTexture: () => (ground.loaded ? {} : undefined) }));
const mill = vi.hoisted(() => ({ loaded: false }));
vi.mock('./millPieces', () => ({ millPiecesReady: () => mill.loaded }));
const mine = vi.hoisted(() => ({ loaded: false }));
vi.mock('./minePieces', () => ({ minePiecesReady: () => mine.loaded }));
const quarry = vi.hoisted(() => ({ loaded: false }));
vi.mock('./quarryPieces', () => ({ quarryPiecesReady: () => quarry.loaded }));
const pasture = vi.hoisted(() => ({ loaded: false, shelter: true }));
vi.mock('./pasturePieces', () => ({ pasturePiecesReady: (upgraded = false) => pasture.loaded && (!upgraded || pasture.shelter) }));
const saltpetre = vi.hoisted(() => ({ loaded: false }));
vi.mock('./saltpetrePieces', () => ({ saltpetrePiecesReady: () => saltpetre.loaded }));
const oil = vi.hoisted(() => ({ loaded: false }));
vi.mock('./oilPieces', () => ({ oilPiecesReady: () => oil.loaded }));
const quartz = vi.hoisted(() => ({ loaded: false }));
vi.mock('./quartzPieces', () => ({ quartzPiecesReady: () => quartz.loaded }));
const organic = vi.hoisted(() => ({ on: true }));
vi.mock('./terrainVariant', () => ({ isOrganic: () => organic.on }));
import { counterFootprint, fieldsOnly, hasPaintedImprovementArt, improvementBounds, improvementDetail, improvementLayout, improvementSize, improvementStem, MIN_IMPROVEMENT_SCALE, missingImprovementArt } from './improvementArt';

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
  expect(improvementStem('FishingBoats', false)).toBe('fishing-boats');
  expect(improvementStem('FishingBoats', true)).toBe('aquaculture');
  expect(hasPaintedImprovementArt('FishingBoats', false)).toBe(true);
  expect(hasPaintedImprovementArt('FishingBoats', true)).toBe(true);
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

it('every painted improvement\'s opaque pixels stay inside ART_SPAN_W x ART_SPAN_H for banner clearance', async () => {
  const { ART_SPAN_W, ART_SPAN_H } = await import('./improvementArt');
  const { alphaOf } = await import('../test/pngAlpha');
  const { readdirSync } = await import('node:fs');
  const { resolve } = await import('node:path');
  const dir = resolve(__dirname, '../assets/improvements');
  const masters = readdirSync(dir).filter((f) => f.endsWith('.png') && !f.endsWith('-64.png') && !f.endsWith('-128.png'));
  for (const file of masters) {
    const { width, height, alpha } = alphaOf(resolve(dir, file));
    let x0 = width, x1 = -1, y0 = height, y1 = -1;
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        if (alpha[y * width + x] >= 32) {
          if (x < x0) x0 = x;
          if (x > x1) x1 = x;
          if (y < y0) y0 = y;
          if (y > y1) y1 = y;
        }
      }
    }
    const spanW = (x1 - x0 + 1) / width;
    const spanH = (y1 - y0 + 1) / height;
    expect(spanW, `${file} width span`).toBeLessThanOrEqual(ART_SPAN_W);
    expect(spanH, `${file} height span`).toBeLessThanOrEqual(ART_SPAN_H);
  }
});

it('painted improvements fade in their own ground tone with no pale deckle rim', async () => {
  const { alphaOf } = await import('../test/pngAlpha');
  const { readdirSync } = await import('node:fs');
  const { resolve } = await import('node:path');
  const dir = resolve(__dirname, '../assets/improvements');
  const masters = readdirSync(dir).filter((f) => f.endsWith('.png') && !f.endsWith('-64.png') && !f.endsWith('-128.png'));
  for (const file of masters) {
    const { width, height, alpha, rgba } = alphaOf(resolve(dir, file));
    const opaque = (x: number, y: number) => x >= 0 && x < width && y >= 0 && y < height && alpha[y * width + x] >= 180;
    let rimSum = 0, rimN = 0, intSum = 0, intN = 0;
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        if (!opaque(x, y)) continue;
        // A pixel is on the opaque rim if any pixel within radius 6 is non-opaque.
        let isRim = false;
        for (let dy = -6; dy <= 6 && !isRim; dy += 3) {
          for (let dx = -6; dx <= 6; dx += 3) {
            if (!opaque(x + dx, y + dy)) { isRim = true; break; }
          }
        }
        const o = (y * width + x) * 4;
        const lum = 0.299 * rgba[o] + 0.587 * rgba[o + 1] + 0.114 * rgba[o + 2];
        if (isRim) { rimSum += lum; rimN++; } else { intSum += lum; intN++; }
      }
    }
    const rimMean = rimSum / Math.max(1, rimN);
    const intMean = intSum / Math.max(1, intN);
    expect(rimMean - intMean, `${file} rim (${rimMean.toFixed(1)}) vs interior (${intMean.toFixed(1)})`).toBeLessThanOrEqual(20);
  }
});

it('draws no disc on a standing Farm: its painted fields carry it; a pillaged Farm and every other improvement keep theirs', () => {
  expect(fieldsOnly('Farm', false)).toBe(true);
  expect(fieldsOnly('Farm', true)).toBe(false);
  for (const kind of ['Pasture', 'Quarry', 'Mine', 'LumberMill', 'Aquaculture'] as const) expect(fieldsOnly(kind, false)).toBe(false);
  // Without the field texture the terrain cannot paint the fields, so the disc comes back.
  ground.loaded = false;
  expect(fieldsOnly('Farm', false)).toBe(false);
  ground.loaded = true;
});

it('draws no disc on a standing Lumber Mill in a forest once its sawmill and log art has loaded', () => {
  mill.loaded = true;
  expect(fieldsOnly('LumberMill', false, false, 'Forest')).toBe(true);
  // Pillaged, off forest, or without the art the terrain cannot draw it into the wood, so the disc stays.
  expect(fieldsOnly('LumberMill', true, false, 'Forest')).toBe(false);
  expect(fieldsOnly('LumberMill', false, false, 'Grassland')).toBe(false);
  organic.on = false;
  expect(fieldsOnly('LumberMill', false, false, 'Forest')).toBe(false);
  organic.on = true;
  mill.loaded = false;
  expect(fieldsOnly('LumberMill', false, false, 'Forest')).toBe(false);
});

it('draws no disc on a standing Mine or Deep Mine on Hills once its working and spoil-heap art has loaded', () => {
  mine.loaded = true;
  expect(fieldsOnly('Mine', false, false, 'Hills')).toBe(true);
  expect(fieldsOnly('Mine', false, true, 'Hills')).toBe(true);
  // Pillaged, on other terrain (plain or Deep Mine), or without the art, the Mine keeps its disc.
  expect(fieldsOnly('Mine', true, false, 'Hills')).toBe(false);
  expect(fieldsOnly('Mine', true, true, 'Hills')).toBe(false);
  expect(fieldsOnly('Mine', false, false, 'Plains')).toBe(false);
  expect(fieldsOnly('Mine', false, true, 'Plains')).toBe(false);
  mine.loaded = false;
  expect(fieldsOnly('Mine', false, false, 'Hills')).toBe(false);
  expect(fieldsOnly('Mine', false, true, 'Hills')).toBe(false);
});

it('draws no disc on a standing Quarry or Deep Quarry once its cut-face, block and working art has loaded', () => {
  quarry.loaded = true;
  expect(fieldsOnly('Quarry', false, false, 'Hills')).toBe(true);
  expect(fieldsOnly('Quarry', false, false, 'Plains')).toBe(true);
  expect(fieldsOnly('Quarry', false, true, 'Hills')).toBe(true);
  expect(fieldsOnly('Quarry', false, true, 'Plains')).toBe(true);
  // Pillaged, non-organic, or unloaded art keep the disc.
  expect(fieldsOnly('Quarry', true, false, 'Hills')).toBe(false);
  expect(fieldsOnly('Quarry', true, true, 'Hills')).toBe(false);
  organic.on = false;
  expect(fieldsOnly('Quarry', false, false, 'Hills')).toBe(false);
  expect(fieldsOnly('Quarry', false, true, 'Hills')).toBe(false);
  organic.on = true;
  quarry.loaded = false;
  expect(fieldsOnly('Quarry', false, false, 'Hills')).toBe(false);
  expect(fieldsOnly('Quarry', false, true, 'Hills')).toBe(false);
});

it('draws no disc on a standing Pasture or Ranch once its pen and detail art has loaded', () => {
  pasture.loaded = true;
  pasture.shelter = true;
  expect(fieldsOnly('Pasture', false, false, 'Grassland')).toBe(true);
  expect(fieldsOnly('Pasture', false, true, 'Grassland')).toBe(true);
  // If shelter sprites fail to load, plain Pasture still draws pieces while Ranch falls back to its disc.
  pasture.shelter = false;
  expect(fieldsOnly('Pasture', false, false, 'Grassland')).toBe(true);
  expect(fieldsOnly('Pasture', false, true, 'Grassland')).toBe(false);
  pasture.shelter = true;
  // Pillaged, non-organic, or unloaded art keep the disc.
  expect(fieldsOnly('Pasture', true, false, 'Grassland')).toBe(false);
  expect(fieldsOnly('Pasture', true, true, 'Grassland')).toBe(false);
  organic.on = false;
  expect(fieldsOnly('Pasture', false, false, 'Grassland')).toBe(false);
  expect(fieldsOnly('Pasture', false, true, 'Grassland')).toBe(false);
  organic.on = true;
  pasture.loaded = false;
  expect(fieldsOnly('Pasture', false, false, 'Grassland')).toBe(false);
  expect(fieldsOnly('Pasture', false, true, 'Grassland')).toBe(false);
});

it('draws no disc on a standing Saltpetre Works once its nitre bed, boiling shed and detail art has loaded', () => {
  saltpetre.loaded = true;
  for (const t of ['Plains', 'Desert', 'Grassland'] as const) {
    expect(fieldsOnly('SaltpetreWorks', false, false, t)).toBe(true);
    expect(fieldsOnly('SaltpetreWorks', false, true, t)).toBe(true);
  }
  // Pillaged, non-organic, or unloaded art keep the disc.
  expect(fieldsOnly('SaltpetreWorks', true, false, 'Plains')).toBe(false);
  organic.on = false;
  expect(fieldsOnly('SaltpetreWorks', false, false, 'Plains')).toBe(false);
  organic.on = true;
  saltpetre.loaded = false;
  expect(fieldsOnly('SaltpetreWorks', false, false, 'Plains')).toBe(false);
});

it('draws no disc on a standing Oil Well once its derrick, tank and detail art has loaded', () => {
  oil.loaded = true;
  for (const t of ['Desert', 'Tundra', 'Plains'] as const) {
    expect(fieldsOnly('OilWell', false, false, t)).toBe(true);
    expect(fieldsOnly('OilWell', false, true, t)).toBe(true);
  }
  // Pillaged, non-organic, or unloaded art keep the disc.
  expect(fieldsOnly('OilWell', true, false, 'Desert')).toBe(false);
  organic.on = false;
  expect(fieldsOnly('OilWell', false, false, 'Tundra')).toBe(false);
  organic.on = true;
  oil.loaded = false;
  expect(fieldsOnly('OilWell', false, false, 'Plains')).toBe(false);
});

it('draws no disc on a standing Quartz Mine once its stockpile, shed and detail art has loaded', () => {
  quartz.loaded = true;
  for (const t of ['Hills', 'Desert'] as const) {
    expect(fieldsOnly('QuartzMine', false, false, t)).toBe(true);
    expect(fieldsOnly('QuartzMine', false, true, t)).toBe(true);
  }
  // Pillaged, non-organic, or unloaded art keep the disc.
  expect(fieldsOnly('QuartzMine', true, false, 'Hills')).toBe(false);
  organic.on = false;
  expect(fieldsOnly('QuartzMine', false, false, 'Desert')).toBe(false);
  organic.on = true;
  quartz.loaded = false;
  expect(fieldsOnly('QuartzMine', false, false, 'Hills')).toBe(false);
});
