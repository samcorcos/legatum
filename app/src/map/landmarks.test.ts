import { describe, expect, it, vi } from 'vitest';
import { readdirSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { drawLandmarks, drawLandmarkSeals, tableName, LANDMARK_REF_ZOOM, markLabelSize, markRects, townCover, landmarkArtUrl, landmarkBox, landmarkBoxes, landmarkCore, landmarkScaleOf, landmarksOf, shortLabel } from './landmarks';
import { landmarkWorldScale } from './worldScale';
import worldScale from './worldScale.json';
import { UNPAINTED_WONDERS, itemArtUrl } from '../unlockArt';
import { GREAT_WORKS } from '../data';
import { CITY_WORLD } from './terrain';
import { HEX_SIZE, tokenHalf } from './grid';
import { hexToPixel, tileIndex } from '../hex';
import type { BuildingKind, Hex, PlayerView } from '../types';

const W = 12, H = 10;
function view(sites: { tile: Hex; building: BuildingKind; owner: number; of: number }[]): PlayerView {
  const tiles = Array.from({ length: W * H }, () => ({ explored: false, visible: false, terrain: null, owner: null })) as PlayerView['tiles'];
  for (const site of sites) {
    tiles[tileIndex(site.tile, W, H)] = { explored: false, visible: false, terrain: null, owner: site.owner,
      landmark: { building: site.building, city: 3, of: site.of } } as PlayerView['tiles'][number];
  }
  return { me: 0, width: W, height: H, tiles, players: [{ id: 0, faction: 'Athens' }], units: [], cities: [] } as unknown as PlayerView;
}

describe('constructed wonder landmarks', () => {
  it('draws every Great Work at the towns\' world scale, inside its own hex, and moves clear of a banner', () => {
    const zoom = 0.9;
    const hexPx = HEX_SIZE * zoom;
    const centre = { x: 200, y: 200 };
    const ordinary = landmarkBox(centre, hexPx);
    // No painting is wider than its hex (it used to be 1.5 hexes, its houses two to three times the towns') and none
    // smaller than the readable minimum. Every measured painting is listed in worldScale.json.
    const hexWidth = hexPx * Math.sqrt(3);
    for (const slug of Object.keys(worldScale.landmarks)) {
      const s = hexPx * 3 * landmarkWorldScale(slug);
      expect(s * 0.95, slug).toBeLessThanOrEqual(hexWidth * 1.1);
      expect(s, slug).toBeGreaterThanOrEqual(hexPx * 3 * worldScale.minimumPaintingSpan);
    }
    expect(ordinary.s).toBeLessThan(CITY_WORLD * zoom);
    for (const file of readdirSync(resolve(__dirname, '../assets/landmarks'))) {
      const slug = file.replace(/-256\.png$/, '');
      expect(Object.keys(worldScale.landmarks), `${slug} needs its measured world scale`).toContain(slug);
    }
    const banner = { x: ordinary.x + 20, y: ordinary.y, w: 70, h: 25 };
    const overlap = (b: { x: number; y: number; s: number }) => Math.max(0, Math.min(b.x + b.s, banner.x + banner.w) - Math.max(b.x, banner.x))
      * Math.max(0, Math.min(b.y + b.s, banner.y + banner.h) - Math.max(b.y, banner.y));
    // It steps away from the banner, but only within its own hex: the nudge scales with the painting.
    const placed = landmarkBox(centre, hexPx, [banner]);
    expect(overlap(placed)).toBeLessThan(overlap(ordinary));
    for (const building of ['KennedySpaceCenter', 'GrandCanal'] as const) {
      const k = landmarkScaleOf(building), moved = landmarkBox(centre, hexPx, [banner], building);
      const dx = moved.x + moved.s / 2 - centre.x;
      expect(Math.abs(dx), building).toBeLessThanOrEqual(0.75 * hexPx * k + 1e-9);
      expect(moved.s, building).toBeCloseTo(hexPx * 3 * k);
    }
  });
  it('draws each public wonder at its stored tile, including a rival holder', () => {
    const a = { q: 3, r: 4 }, b = { q: 6, r: 5 };
    const sites = [
      { tile: a, building: 'GreatLibrary' as const, owner: 1, of: 0 },
      { tile: b, building: 'YamRelayStation' as const, owner: 2, of: 0 },
    ];
    expect(landmarksOf(view(sites))).toMatchObject([
      { building: 'GreatLibrary', owner: 1, tile: tileIndex(a, W, H) },
      { building: 'YamRelayStation', owner: 2, tile: tileIndex(b, W, H) },
    ]);
    expect(landmarksOf(view([]))).toEqual([]);
  });

  it('uses the tile record under fog without relying on private city detail', () => {
    const tile = { q: 4, r: 4 };
    const v = view([{ tile, building: 'GreatLibrary', owner: 1, of: 0 }]);
    expect(v.tiles[tileIndex(tile, W, H)].visible).toBe(false);
    expect(landmarksOf(v)).toMatchObject([{ city: 3, owner: 1, building: 'GreatLibrary', hex: tile }]);
  });

  it('has painted art for every world wonder not listed as unpainted, and the Yam Relay Station', () => {
    for (const building of [...GREAT_WORKS.filter((b) => !UNPAINTED_WONDERS.includes(b)), 'YamRelayStation'] as const) {
      for (const size of [64, 128, 256] as const) {
        expect(String(itemArtUrl({ kind: 'Building', building }, undefined, size)), `${building} ${size}`).toContain(`building-${building.toLowerCase()}-${size}`);
      }
    }
  });

  it('lists only wonders that really have no painting yet, so the map draws their badge (placeholder)', () => {
    for (const building of UNPAINTED_WONDERS) {
      expect(GREAT_WORKS as readonly BuildingKind[]).toContain(building);
      expect(landmarkArtUrl(building, undefined), building).toBeNull();
    }
  });

  it('shortens a long wonder label so it stays on its tile', () => {
    expect(shortLabel('Yam Relay Station')).toBe('Yam Station');
    expect(shortLabel('Library of Alexandria')).toBe('Alexandria Library');
    expect(shortLabel('Kennedy Space Center')).toBe('Space Center');
    expect(shortLabel('Highland Park Ford Plant')).toBe('Highland Park');
    expect(shortLabel('Grand Canal')).toBe('Grand Canal');
  });

  it('keeps a site at the same footprint across consecutive frames as a unit passes beside it', () => {
    const sites = [{ tile: 5, hex: { q: 2, r: 2 } }, { tile: 6, hex: { q: 3, r: 2 } }];
    const toScreen = (p: { x: number; y: number }) => p;
    const banners = [{ x: 30, y: 20, w: 70, h: 25 }];
    const first = landmarkBoxes(sites, toScreen, 40, banners);
    const unitBeside = { x: first.get(5)!.x + 20, y: first.get(5)!.y + 30, w: 30, h: 30 };
    expect(landmarkCore(first.get(5)!)).toBeDefined();
    expect(unitBeside.x).toBeGreaterThan(first.get(5)!.x);
    const next = landmarkBoxes(sites, toScreen, 40, banners);
    expect(next.get(5)).toEqual(first.get(5));
    expect(next.get(6)).toEqual(first.get(6));
    expect(next.get(5)).not.toEqual(next.get(6));
  });
  it('keeps a wonder on the same spot of its tile at every zoom and pan (Sam, 2026-11-22: it hopped a hex while zooming)', () => {
    // A site beside a city whose banner sits over the centred footprint, as beside Patna and Ahmedabad.
    const hex = { q: 5, r: 4 };
    const world = hexToPixel(hex, HEX_SIZE);
    const ref = { x: world.x * LANDMARK_REF_ZOOM, y: world.y * LANDMARK_REF_ZOOM };
    const refPx = HEX_SIZE * LANDMARK_REF_ZOOM;
    const banner = { x: ref.x - 60, y: ref.y - refPx * 1.1, w: 120, h: 26 };
    const spotOf = (zoom: number, panX: number, panY: number) => {
      const toScreen = (p: { x: number; y: number }) => ({ x: (p.x - panX) * zoom + 500, y: (p.y - panY) * zoom + 300 });
      const hexPx = HEX_SIZE * zoom;
      const c = toScreen(world);
      const b = landmarkBoxes([{ tile: 9, hex }], toScreen, hexPx, [banner]).get(9)!;
      expect(b.s).toBeCloseTo(hexPx * 3 * landmarkScaleOf(undefined));
      return [Math.round((b.x - (c.x - b.s / 2)) / hexPx * 100) / 100, Math.round((b.y - (c.y - b.s * 0.36)) / hexPx * 100) / 100];
    };
    const at = spotOf(LANDMARK_REF_ZOOM, world.x, world.y);
    expect(at).not.toEqual([0, 0]);
    for (const zoom of [0.62, 0.9, 1.3, 1.8, 2.4]) {
      for (const [px, py] of [[world.x, world.y], [world.x + 400, world.y - 250], [world.x - 900, world.y + 600]]) expect(spotOf(zoom, px, py), `zoom ${zoom}`).toEqual(at);
    }
  });
  it('only the landmark footprint uses the reference-zoom banners; labels, badges and medallions avoid the banners as drawn', () => {
    // PR #81 first fed the reference covers to everything that keeps clear of banners, in the wrong coordinates.
    const src = readFileSync(resolve(__dirname, 'render.ts'), 'utf8');
    expect(src).toMatch(/const bannerCovers = banners\.map\(\(b\) => b\.cover\);/);
    const uses = src.split('referenceBannerCovers(').length - 1;
    expect(uses, 'the definition and the one landmarkBoxes call').toBe(2);
    expect(src).toMatch(/landmarkBoxes\([^;]*referenceBannerCovers\(/);
  });
  it('keeps a wonder beside a city off the painted town', () => {
    const city = { q: 4, r: 4 }, site = { q: 5, r: 4 };
    const refPx = HEX_SIZE * LANDMARK_REF_ZOOM;
    const ref = (h: Hex) => { const p = hexToPixel(h, HEX_SIZE); return { x: p.x * LANDMARK_REF_ZOOM, y: p.y * LANDMARK_REF_ZOOM }; };
    const town = townCover(ref(city), refPx);
    const b = landmarkBoxes([{ tile: 1, hex: site }], (p) => ({ x: p.x * LANDMARK_REF_ZOOM, y: p.y * LANDMARK_REF_ZOOM }), refPx, [town]).get(1)!;
    const core = landmarkCore(b);
    expect(Math.max(0, Math.min(core.x + core.w, town.x + town.w) - Math.max(core.x, town.x))).toBe(0);
  });
});

const toRef = (p: { x: number; y: number }) => ({ x: p.x * LANDMARK_REF_ZOOM, y: p.y * LANDMARK_REF_ZOOM });

describe('the mark of a built wonder still owed its painting', () => {
  it('keeps its ring off a city banner over its hex, and off the unit counter at the hex centre', () => {
    const hex = { q: 5, r: 4 };
    const refPx = HEX_SIZE * LANDMARK_REF_ZOOM;
    const world = hexToPixel(hex, HEX_SIZE), ref = { x: world.x * LANDMARK_REF_ZOOM, y: world.y * LANDMARK_REF_ZOOM };
    // A banner over the middle and lower half of the hex and well past both sides, as over a hex just north of a city.
    const banner = { x: ref.x - refPx * 2.5, y: ref.y - refPx * 0.3, w: refPx * 5, h: refPx * 1.2 };
    const b = landmarkBoxes([{ tile: 3, hex }], toRef, refPx, [banner], { covers: [], labels: new Map([[3, 'MARIB DAM']]) }).get(3)!;
    const m = markRects(ref, refPx, b.mark!.spot);
    const clear = (a: { x: number; y: number; w: number; h: number }, r: { x: number; y: number; w: number; h: number }) =>
      a.x + a.w <= r.x || r.x + r.w <= a.x || a.y + a.h <= r.y || r.y + r.h <= a.y;
    expect(clear(m.ring, banner)).toBe(true);
    // The unit counter: about ±0.45 hex across and −0.58 to +0.6 down from the centre (its badge and tag reach a little further).
    expect(clear(m.ring, { x: ref.x - refPx * 0.45, y: ref.y - refPx * 0.58, w: refPx * 0.9, h: refPx * 1.18 })).toBe(true);
    // With nothing in the way it takes the right-hand side, its label under it.
    const open = landmarkBoxes([{ tile: 3, hex }], toRef, refPx, [], { covers: [], labels: new Map([[3, 'MARIB DAM']]) }).get(3)!;
    expect(open.mark).toEqual({ spot: 0, label: 0, lift: 0 });
  });

  it('is a seal of at least 10 px radius (an icon of 16 px or more) that never touches the counter or its owner roundel', () => {
    for (const hexPx of [22, 27, 32.4, 36, 45, 60]) {
      const c = { x: 0, y: 0 }, t = tokenHalf(hexPx);
      for (let spot = 0; spot < 7; spot++) {
        const m = markRects(c, hexPx, spot);
        expect(m.r).toBeGreaterThanOrEqual(Math.max(10, hexPx * 0.27));
        // The owner roundel: radius 7.5 (and its 2.2 px pen) at (−0.9, −0.85) token half-widths (sprites.ts).
        expect(Math.hypot(m.cx + 0.9 * t, m.cy + 0.85 * t), `roundel, ${hexPx}px spot ${spot}`).toBeGreaterThanOrEqual(m.r + 8.6);
        const counter = { x: -Math.max(t, hexPx * 0.45), y: -Math.max(t, hexPx * 0.58), w: 2 * Math.max(t, hexPx * 0.45), h: Math.max(t, hexPx * 0.58) + Math.max(t, hexPx * 0.6) };
        const r = m.ring;
        expect(r.x + r.w <= counter.x || counter.x + counter.w <= r.x || r.y + r.h <= counter.y || counter.y + counter.h <= r.y, `counter, ${hexPx}px spot ${spot}`).toBe(true);
      }
    }
  });

  it('in a crowd, leans over farms and medallions rather than slide under a city banner', () => {
    const hex = { q: 5, r: 4 };
    const refPx = HEX_SIZE * LANDMARK_REF_ZOOM;
    const world = hexToPixel(hex, HEX_SIZE), ref = { x: world.x * LANDMARK_REF_ZOOM, y: world.y * LANDMARK_REF_ZOOM };
    // Farms everywhere (every place is covered) and a banner over the hex's lower half and its right.
    const farms = { x: ref.x - refPx * 4, y: ref.y - refPx * 4, w: refPx * 8, h: refPx * 8 };
    const banner = { x: ref.x - refPx * 0.6, y: ref.y - refPx * 0.1, w: refPx * 4, h: refPx * 1.2 };
    const b = landmarkBoxes([{ tile: 3, hex }], toRef, refPx, [banner], { covers: [farms], labels: new Map([[3, 'MARIB DAM']]) }).get(3)!;
    const r = markRects(ref, refPx, b.mark!.spot, 0, 0, b.mark!.lift).ring;
    expect(r.x + r.w <= banner.x || banner.x + banner.w <= r.x || r.y + r.h <= banner.y || banner.y + banner.h <= r.y).toBe(true);
    expect(b.mark!.label).toBeNull();
  });

  it('keeps its ring and label off a resource medallion beside it, and drops the label when nowhere is clear', () => {
    const hex = { q: 5, r: 4 };
    const refPx = HEX_SIZE * LANDMARK_REF_ZOOM;
    const world = hexToPixel(hex, HEX_SIZE), ref = { x: world.x * LANDMARK_REF_ZOOM, y: world.y * LANDMARK_REF_ZOOM };
    const labels = new Map([[3, 'MARIB DAM']]);
    const first = markRects(ref, refPx, 0);
    // A medallion right where the first spot's seal and label would go (the neighbour's, south-east).
    const medallion = { x: first.cx - 4, y: first.cy + 4, w: 18, h: 18 };
    const b = landmarkBoxes([{ tile: 3, hex }], toRef, refPx, [], { covers: [medallion], labels }).get(3)!;
    expect(b.mark!.spot).not.toBe(0);
    expect(b.mark!.label).not.toBeNull();
    const m = markRects(ref, refPx, b.mark!.spot, b.mark!.label!, 9 * markLabelSize(refPx) * 0.7 + 3);
    const clear = (a: { x: number; y: number; w: number; h: number }, r: { x: number; y: number; w: number; h: number }) =>
      a.x + a.w <= r.x || r.x + r.w <= a.x || a.y + a.h <= r.y || r.y + r.h <= a.y;
    expect(clear(m.ring, medallion)).toBe(true);
    expect(clear(m.label, medallion)).toBe(true);
    // Furniture all round: the seal still stands, its label is left to the tile card.
    const crowd = { x: ref.x - refPx * 4, y: ref.y - refPx * 4, w: refPx * 8, h: refPx * 8 };
    const hidden = landmarkBoxes([{ tile: 3, hex }], toRef, refPx, [], { covers: [crowd], labels }).get(3)!;
    expect(hidden.mark!.label).toBeNull();
  });
});

describe('landmark map art and card art', () => {
  // The map keeps the palette-graded painting; cards use the ungraded copy (tools/art/card-grade.py, 2026-11-22).
  it('the map draws the graded copy, the cards the unlock copy', () => {
    for (const building of ['GreatLibrary'] as BuildingKind[]) {
      const map = landmarkArtUrl(building, undefined);
      const card = itemArtUrl({ kind: 'Building', building }, undefined, 256);
      expect(map, building).toMatch(/assets\/landmarks\//);
      expect(card, building).toMatch(/assets\/unlocks\//);
    }
  });
  it('a landmark with no graded copy falls back to its unlock art', () => {
    expect(landmarkArtUrl('YamRelayStation' as BuildingKind, undefined)).toBe(itemArtUrl({ kind: 'Building', building: 'YamRelayStation' as BuildingKind }, undefined, 256));
  });

  it('leaves the painting of one that stands on the 3D table away, and keeps its name on its own hex', () => {
    vi.stubGlobal('Image', class { complete = true; naturalWidth = 256; });
    const site = { q: 3, r: 3 }, v = view([{ tile: site, building: 'MaribDam', owner: 0, of: 0 }]), tile = tileIndex(site, W, H), hexPx = 45, at = { x: 300, y: 300 };
    const draw = (solid?: ReadonlySet<number>, covers?: { x: number; y: number; w: number; h: number }[]) => {
      const drawImage = vi.fn(), fillText = vi.fn();
      const ctx = new Proxy({ drawImage, fillText, measureText: () => ({ width: 40 }) }, { get: (o, k) => (o as Record<PropertyKey, unknown>)[k] ?? (() => {}), set: () => true }) as unknown as CanvasRenderingContext2D;
      // Its painting has stepped aside for a town.
      const boxes = new Map([[tile, landmarkBox(at, hexPx, [{ x: 305, y: 270, w: 80, h: 60 }], 'MaribDam')]]);
      drawLandmarks(ctx, v, () => at, hexPx, 600, 600, 1, undefined, boxes, undefined, solid);
      drawLandmarkSeals(ctx, v, () => at, hexPx, 600, 600, 1, undefined, boxes, solid, covers && { covers, spots: new Map(), moves: false });
      return { paintings: drawImage.mock.calls.length, names: fillText.mock.calls.map(([text, x]) => [text, Math.round(x as number)]) };
    };
    const flat = draw(), solid = draw(new Set([tile]), []);
    expect(flat.paintings).toBe(1);
    expect(flat.names[0]![1]).not.toBe(at.x);
    expect(solid).toEqual({ paintings: 0, names: [[flat.names[0]![0], at.x]] });
    expect(draw(new Set([tile]), [{ x: 0, y: 0, w: 600, h: 600 }]).names).toEqual([]);
    vi.unstubAllGlobals();
  });

  it('moves a name on the table along the edge of its hex, then under it, then beside it, off whatever lies there, and leaves it out where there is no room', () => {
    // A hex seen low over the table: far wider than it is deep.
    const c = { x: 300, y: 300 }, hex = { x: 260, y: 285, w: 80, h: 32 }, foot = { x: 299, y: 303, w: 2, h: 9 }, edge = { x: 260, y: 309, w: 80, h: 3 }, below = { x: 299, y: 319, w: 2, h: 9 }, beside = { x: 360, y: 295, w: 9, h: 9 };
    const name = (...covers: typeof foot[]) => tableName(c, hex, 80, 11, covers);
    // The letters stand against the hex as it is on the screen, wherever they go.
    expect(name()).toMatchObject({ spot: 0, x: 300 });
    expect(name()!.y).toBeLessThan(317);
    expect([name({ ...foot, x: 290 })!.x, name({ ...foot, x: 310 })!.x]).toEqual([340, 260]);
    expect(name(edge)).toMatchObject({ spot: 3, x: 300, y: 328 });
    const right = name(edge, below)!, left = name(edge, below, beside)!;
    expect([right.spot, right.x - 40, left.spot, left.x + 40]).toEqual([4, 340, 5, 260]);
    expect(name({ x: 0, y: 0, w: 600, h: 600 })).toBeNull();
  });

  it('keeps a name where it is while that is free, and never moves it to another place while the view moves', () => {
    const c = { x: 300, y: 300 }, hex = { x: 260, y: 270, w: 80, h: 60 }, name = (kept?: number | null, moves = false, ...covers: { x: number; y: number; w: number; h: number }[]) => tableName(c, hex, 80, 11, covers, kept, moves)?.spot ?? null;
    const foot = { x: 285, y: 316, w: 2, h: 5 };
    expect([name(), name(2), name(2, true)]).toEqual([0, 2, 2]);
    expect([name(0, false, foot), name(0, true, foot)]).toEqual([1, null]);
    // Gone while the view moves, it waits for the view to rest. One new on the screen comes at once.
    expect([name(null, true), name(null), name(undefined, true)]).toEqual([null, 0, 0]);
    // It may graze an edge.
    const at = tableName(c, hex, 80, 11, [])!.rect;
    expect([name(0, false, { x: at.x, y: at.y - 7, w: 20, h: 10 }), name(undefined, false, { x: at.x, y: at.y - 7, w: 20, h: 10 })]).toEqual([0, 1]);
  });
});
