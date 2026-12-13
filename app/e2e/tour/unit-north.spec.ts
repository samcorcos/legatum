// A unit on any tile around a city never covers the city's banner (tour 2026-11-22, §4: a token on
// the hex above hid the name and the meters). Zoomed in, banners draw above units, as in Civ 6.
// At the two zooms where the banner overlaps most, a token behind it makes the banner translucent.
// A token clear of the banner leaves it unchanged. Both the overhang and the unit head pass clicks through.
import { test, expect } from '../fixtures';
import type { Page } from '@playwright/test';
import { coreFixture } from '../../src/test/coreFixture';
import { improvementCity } from '../../src/test/improvementsFixture';
import { spawnUnit, refreshVision } from '../../src/test/fixtureEngine';
import { hexEq, neighbors } from '../../src/hex';
import type { Hex } from '../../src/types';
import { SIZES, frameHall, hexPoint, loadFixture, parkMouse, shot, type GameWindow } from './helpers';

// DIRECTIONS order: E, NE, NW, W, SW, SE; "two-up" is the tile straight above the hex above.
const CASES = ['none', 'e', 'ne', 'nw', 'w', 'sw', 'se', 'two-up'] as const;
type Case = (typeof CASES)[number];
const ZOOMS = [0.62, 0.7] as const;

function spot(city: Hex, c: Case): Hex | null {
  if (c === 'none') return null;
  if (c === 'two-up') return { q: city.q + 1, r: city.r - 2 };
  return neighbors(city)[['e', 'ne', 'nw', 'w', 'sw', 'se'].indexOf(c)];
}

function scene(c: Case) {
  const s = improvementCity();
  const city = s.cities[0];
  city.name = 'Ajmer';
  s.units = s.units.filter((u) => u.owner !== 0 || hexEq(u.pos, city.pos));
  if (!s.units.some((u) => hexEq(u.pos, city.pos))) spawnUnit(s, 0, 'Spearman', city.pos, false);
  const at = spot(city.pos, c);
  s.units = s.units.filter((u) => !at || hexEq(u.pos, city.pos) || !hexEq(u.pos, at));
  const unit = at ? spawnUnit(s, 0, 'Spearman', at, false) : null;
  refreshVision(s);
  return { s, city, unit };
}

type Box = { x: number; y: number; w: number; h: number };
type Banner = { city: number; rect: Box; cover: Box; far: boolean };

/** The canvas pixels of a box on the map (CSS pixels, relative to the canvas). */
const pixels = (page: Page, box: Box) => page.evaluate((b) => {
  const canvas = document.querySelector<HTMLCanvasElement>('[data-game-map]')!;
  const k = canvas.width / canvas.getBoundingClientRect().width;
  return Array.from(canvas.getContext('2d')!.getImageData(Math.round(b.x * k), Math.round(b.y * k), Math.round(b.w * k), Math.round(b.h * k)).data);
}, box);

/** The city's banner as last drawn: its name plate and its cover (plate and meters). */
const bannerOf = (page: Page, city: number) => page.evaluate((city) =>
  (window as unknown as { legatumMap: { banners: Banner[] } }).legatumMap.banners.find((x) => x.city === city)!, city);

/** Observe the actual name-plate draw, including when its alpha is below 1. */
const drawnPlateAlpha = (page: Page, plate: Box) => page.evaluate(async ({ x, y, w, h }) => {
  const canvas = document.querySelector<HTMLCanvasElement>('[data-game-map]')!;
  const ctx = canvas.getContext('2d')!;
  const drawImage = ctx.drawImage;
  const seen: number[] = [];
  ctx.drawImage = function (image: CanvasImageSource, ...coords: number[]) {
    if (coords.length === 4 && coords[0] === x && coords[1] === y && coords[2] === w && coords[3] === h) seen.push(this.globalAlpha);
    Reflect.apply(drawImage, this, [image, ...coords]);
  };
  try {
    (window as unknown as { legatumMap: { redraw(): void } }).legatumMap.redraw();
    await new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
    return Array.from(new Set(seen));
  } finally {
    ctx.drawImage = drawImage;
  }
}, plate);

/** The strip just above the banner over a hex's centre, where a token behind the banner shows its head. */
async function above(page: Page, banner: Banner, hex: Hex): Promise<Box> {
  const map = (await page.locator('[data-game-map]').boundingBox())!;
  const p = await hexPoint(page, hex);
  return { x: p.x - map.x - 6, y: banner.cover.y - 9, w: 12, h: 8 };
}

/** A wider strip above the banner around a hex: where any part of a raised token (its figure, owner roundel or badge) shows. */
async function headStrip(page: Page, banner: Banner, hex: Hex): Promise<Box> {
  const map = (await page.locator('[data-game-map]').boundingBox())!;
  const p = await hexPoint(page, hex);
  return { x: p.x - map.x - 24, y: banner.cover.y - 10, w: 48, h: 9 };
}

/** The centre of the pixels in `box` that differ from `empty`: the part of the token that shows, in CSS pixels on the canvas. */
async function shownAt(page: Page, box: Box, empty: number[]) {
  const now = await pixels(page, box);
  const k = await page.evaluate(() => { const c = document.querySelector<HTMLCanvasElement>('[data-game-map]')!; return c.width / c.getBoundingClientRect().width; });
  const cols = Math.round(box.w * k);
  let sx = 0, sy = 0, n = 0;
  for (let i = 0; i < now.length; i += 4) {
    if (Math.abs(now[i] - empty[i]) + Math.abs(now[i + 1] - empty[i + 1]) + Math.abs(now[i + 2] - empty[i + 2]) <= 48) continue;
    const j = i / 4;
    sx += j % cols; sy += Math.floor(j / cols); n++;
  }
  return n ? { x: box.x + sx / n / k, y: box.y + sy / n / k } : null;
}

function differing(a: number[], b: number[]) {
  if (a.length !== b.length) return 1;
  let n = 0;
  for (let i = 0; i < a.length; i += 4) {
    if (Math.abs(a[i] - b[i]) + Math.abs(a[i + 1] - b[i + 1]) + Math.abs(a[i + 2] - b[i + 2]) > 48) n++;
  }
  return n / (a.length / 4);
}

for (const size of SIZES) test.describe(`unit north ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  for (const zoom of ZOOMS) test(`banner over units at zoom ${zoom}`, async ({ page }) => {
    test.setTimeout(240_000);
    let reference: number[] | null = null;
    let referenceBanner: Banner | null = null;
    const empty = new Map<string, number[]>();
    let emptyStrip: { box: Box; px: number[] } | null = null;
    for (const c of CASES) {
      const { s, city, unit } = scene(c);
      await loadFixture(page, coreFixture(s), s.turn);
      await frameHall(page, city.pos, zoom);
      await parkMouse(page);
      await page.waitForTimeout(300);
      await shot(page, size, `un-${c}-z${Math.round(zoom * 100)}`);
      const banner = await bannerOf(page, city.id);
      expect(banner.far, 'zoomed in, the city wears a full banner').toBe(false);
      const drawn = await pixels(page, banner.cover);
      if (!reference) {
        reference = drawn;
        referenceBanner = banner;
        expect(await drawnPlateAlpha(page, banner.rect)).toEqual([1]);
        for (const k of ['ne', 'nw'] as const) empty.set(k, await pixels(page, await above(page, banner, spot(city.pos, k)!)));
        const strip = await headStrip(page, banner, spot(city.pos, 'ne')!);
        emptyStrip = { box: strip, px: await pixels(page, strip) };
        continue;
      }
      expect.soft(banner, `${c}: the full banner stays in place`).toEqual(referenceBanner);
      const overlapped = c === 'ne' || c === 'nw' || c === 'two-up';
      const alpha = await drawnPlateAlpha(page, banner.rect);
      if (overlapped) {
        // The renderer fades the plate over a nearby token. An actual draw at this opacity rules out hiding it.
        expect.soft(alpha, `${c}: the overlapping banner is painted at reduced opacity`).toEqual([expect.closeTo(0.42, 2)]);
      } else {
        expect.soft(alpha, `${c}: a clear banner remains opaque`).toEqual([1]);
        expect.soft(differing(reference, drawn), `${c}: banner pixels differ from the empty case`).toBeLessThan(0.05);
      }
      // A token on the hex above is raised so its head shows above the banner, not hidden behind it.
      if (unit && (c === 'ne' || c === 'nw')) {
        expect.soft(differing(empty.get(c)!, await pixels(page, await above(page, banner, unit.pos))), `${c}: the token's head shows above the banner`).toBeGreaterThan(0.25);
      }
      if (c !== 'ne' || !unit) continue;
      // City banners are full pass-through: hovering or clicking where a banner overhangs the hex above
      // acts on the hex/unit behind the city, never hijacking to the city or showing a banner tooltip.
      const map = (await page.locator('[data-game-map]').boundingBox())!;
      const unitAt = await hexPoint(page, unit.pos);
      const over = { x: Math.round(Math.max(banner.rect.x + 4, unitAt.x - map.x)), y: Math.round(banner.rect.y + banner.rect.h / 2) };
      await page.mouse.move(map.x + over.x, map.y + over.y, { steps: 3 });
      await page.mouse.click(map.x + over.x, map.y + over.y);
      const picked = () => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().selection);
      await expect.poll(picked, { message: 'a click on an overhanging banner selects the unit behind it, not the city' }).toEqual({ kind: 'unit', id: unit.id });
      expect(await drawnPlateAlpha(page, banner.rect), 'selecting the unit fades the banner further').toEqual([expect.closeTo(0.18, 2)]);
      // The part of the token that shows above the banner (often only its owner roundel) still selects the unit.
      await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
      await parkMouse(page);
      await page.waitForTimeout(300);
      const head = await shownAt(page, emptyStrip!.box, emptyStrip!.px);
      expect(head, 'part of the token shows above the banner').not.toBeNull();
      await page.mouse.click(map.x + head!.x, map.y + head!.y);
      await expect.poll(picked).toEqual({ kind: 'unit', id: unit.id });
    }
  });
});
