// The map's layout rule around towns, checked as geometry at every zoom the painted towns show:
// a neighbouring tile's resource medallion, yield cluster and natural-wonder badge never land on a town's painted
// footprint (its ground oval, roofs and walls), and a walled town fits inside its ring.
import { describe, expect, it } from 'vitest';
import { fileURLToPath } from 'node:url';
import { readdirSync } from 'node:fs';
import { alphaOf } from '../test/pngAlpha';
import { hexToPixel, neighbors } from '../hex';
import { CITY_CANVAS, CITY_ERAS, CITY_GROUND, CITY_TIERS, WALLED_TOWN_SCALE, WALL_CUT, TOWN_GAP, cityDrawScale, clearOfTown, courtPixels } from './cityArt';
import { TOWN_OVAL } from './terrain';
import { RUIN_MASS } from './mapFeatures';
import { HEX_SIZE, isFar } from './grid';
import { townCover } from './landmarks';
import { medallionSlots, pickSlot, type Cover } from './resourceIcons';
import { CLUSTER_BANNER_GAP, clusterOffset, MIN_CLUSTER_SCALE, yieldCluster, yieldIconSize } from './yieldIcons';
import { improvementBounds, improvementLayout, improvementSize, MIN_IMPROVEMENT_SCALE } from './improvementArt';
import { bannerCoverLayout, cityArtCovers } from './render';
import { wonderBadgeAt, wonderBadgeLayout } from './wonderArt';
import { buildOverlayTiles } from './overlays';
import type { PlayerView } from '../types';

const ZOOMS = [0.62, 0.66, 0.8, 0.9, 1.0, 1.1, 1.25, 1.4, 1.6, 1.8, 2.4].filter((z) => !isFar(HEX_SIZE * z));
const city = { q: 6, r: 6 };
const at = (h: { q: number; r: number }, z: number) => { const p = hexToPixel(h, HEX_SIZE); return { x: p.x * z, y: p.y * z }; };
const hit = (a: Cover, b: Cover, pad = 0) => a.x < b.x + b.w + pad && a.x + a.w + pad > b.x && a.y < b.y + b.h + pad && a.y + a.h + pad > b.y;

/** Real renderer banner cover (union of plate + wider 143 px meters strip + optional damage bar) for a city tier at zoom `z`. */
function realBannerCover(z: number, tier: typeof CITY_TIERS[number], metersSize = { w: 143, h: 16 }, damageH = 0): Cover {
  const r = HEX_SIZE * z;
  const fs = Math.round(Math.max(11, Math.min(16, r * 0.42)) * 2) / 2;
  const h = Math.round(fs * 1.73), pad = 4;
  // Real banner plate is 116–129 px wide while the own-city meter strip is ~143 px wide; bannerCoverLayout takes their union.
  const plate = { w: Math.round(116 + Math.min(13, (fs - 11) * 2.6)), h: h + 2 + 2 * pad, ay: pad + h + 1 };
  const scale = cityDrawScale(`ancient-${tier}`);
  return bannerCoverLayout(at(city, z), r, scale, plate, metersSize, damageH).cover;
}

describe('marks keep clear of a neighbouring town', () => {
  it('has zooms to check', () => expect(ZOOMS.length).toBeGreaterThan(4));
  it('bannerCoverLayout includes a meter strip wider than the banner plate', () => {
    const narrow = realBannerCover(1.0, 'hamlet', { w: 0, h: 0 }, 0);
    const withMeters = realBannerCover(1.0, 'hamlet', { w: 143, h: 16 }, 0);
    expect(withMeters.w).toBe(143);
    expect(withMeters.w).toBeGreaterThan(narrow.w);
  });
  for (const z of ZOOMS) {
    const r = HEX_SIZE * z;
    const town = townCover(at(city, z), r);
    const banner = { x: at(city, z).x - r * 1.4, y: at(city, z).y - r * 1.5, w: r * 2.8, h: r * 0.9 };
    const realBanners = [
      ...CITY_TIERS.map((tier) => realBannerCover(z, tier, { w: 143, h: 16 }, 0)),
      realBannerCover(z, 'hamlet', { w: 143, h: 16 }, 6),
    ];
    it(`resource medallions, zoom ${z}`, () => {
      const slots = medallionSlots(r, false);
      for (const n of neighbors(city)) {
        const c = at(n, z);
        for (const set of [slots, { top: slots.stacked, side: slots.side }]) {
          const p = pickSlot(c.x, c.y, set, [town]);
          const box = { x: c.x + p.dx - p.radius, y: c.y + p.dy - p.radius, w: p.radius * 2, h: p.radius * 2 };
          expect(hit(box, town), `neighbour ${JSON.stringify(n)}`).toBe(false);
        }
      }
    });
    it(`yield clusters (3-Food Farm and 4-yield) keep >= 4 px clear of real banners, town, and displaced paintings inside their own hex, zoom ${z}`, () => {
      const icon = yieldIconSize(r);
      const fullImp = improvementSize(r);
      const clusters = [
        yieldCluster([{ kind: 'food', value: 3 }], icon),
        yieldCluster([{ kind: 'food', value: 2 }, { kind: 'production', value: 2 }, { kind: 'gold', value: 1 }, { kind: 'science', value: 1 }], icon),
      ];
      for (const b of [banner, ...realBanners]) for (const cl of clusters) {
        const w = Math.min(cl.width, r * 1.2), h = cl.height;
        for (const n of neighbors(city)) {
          const c = at(n, z);
          const imp = improvementLayout(c.x, c.y, r, [b, town]);
          const displaced = imp && imp.size < fullImp && imp.y < c.y - r * 0.15
            ? [improvementBounds(imp.x, imp.y, imp.size)]
            : [];
          const covers = [b, town, ...displaced];
          const pos = clusterOffset(c.x, c.y, w, h, r, covers);
          if (pos) {
            const { dx, top, scale } = pos;
            expect(scale).toBeGreaterThanOrEqual(MIN_CLUSTER_SCALE);
            const box = { x: c.x + dx - (w * scale) / 2, y: top, w: w * scale, h: h * scale };
            expect(hit(box, town), `town overlap on ${JSON.stringify(n)}`).toBe(false);
            expect(hit(box, b, CLUSTER_BANNER_GAP - 0.1), `banner <4px gap on ${JSON.stringify(n)}`).toBe(false);
            for (const d of displaced) expect(hit(box, d), `displaced painting overlap on ${JSON.stringify(n)}`).toBe(false);
            // Strictly inside its own hex body (never on the -1.0r top vertex or spilling into the row below).
            expect(top, `top vertex climb on ${JSON.stringify(n)}`).toBeGreaterThanOrEqual(c.y - r * 0.75);
            expect(top + h * scale, `bottom spill on ${JSON.stringify(n)}`).toBeLessThanOrEqual(c.y + r * 0.95);
          } else {
            // Only northern ring-1 neighbours under a wide banner may omit the cluster; E/W/SE/SW always fit in-hex.
            expect(n.r, `unexpected cluster omission on ${JSON.stringify(n)}`).toBeLessThan(city.r);
          }
        }
      }
    });
    it(`improvement art either clears banners and town at readable size or is omitted rather than drawn hidden, zoom ${z}`, () => {
      const minReadable = improvementSize(r) * MIN_IMPROVEMENT_SCALE;
      for (const b of [banner, ...realBanners]) for (const n of neighbors(city)) {
        const c = at(n, z);
        const layout = improvementLayout(c.x, c.y, r, [b, town]);
        if (layout) {
          expect(layout.size, `neighbour ${JSON.stringify(n)}`).toBeGreaterThanOrEqual(minReadable);
          const box = improvementBounds(layout.x, layout.y, layout.size);
          expect(hit(box, b) || hit(box, town), `neighbour ${JSON.stringify(n)}`).toBe(false);
        } else {
          // Only northern ring-1 neighbours under a wide banner may omit the painting; E/W/SE/SW always have a clear pocket.
          expect(n.r, `unexpected omission on ${JSON.stringify(n)}`).toBeLessThan(city.r);
        }
      }
    });
    it(`natural wonder bonus badges, zoom ${z}`, () => {
      // The canvas measures the text; here a generous 0.75 em a character stands in, so the check is the harder case.
      const L = wonderBadgeLayout(r, (text, font) => text.length * font * 0.75);
      for (const yieldsOn of [false, true]) for (const n of neighbors(city)) {
        const c = at(n, z);
        const b = wonderBadgeAt(c.x, c.y, r, L, yieldsOn, [town, banner]);
        expect(b, `neighbour ${JSON.stringify(n)}, yields ${yieldsOn}`).toBeDefined();
        const box = { x: b!.x - L.width / 2, y: b!.y - L.height / 2, w: L.width, h: L.height };
        // Zoomed out the pill (its font has a floor) is wider than a hex and can only take the least covered slot.
        if (L.width <= r * 1.5) expect(hit(box, town) || hit(box, banner), `neighbour ${JSON.stringify(n)}, yields ${yieldsOn}`).toBe(false);
      }
    });
  }

  it("draws no yield cluster on a city's own tile", () => {
    const tiles = Array.from({ length: 4 }, () => ({ explored: true, visible: true, terrain: 'Grassland', owner: 0 }));
    const view = { width: 2, height: 2, me: 0, players: [{ id: 0, faction: 'Rome' }], tiles, cities: [{ pos: { q: 0, r: 0 } }] } as unknown as PlayerView;
    const out = buildOverlayTiles(view, { yields: true });
    expect(out.yields.map((t) => t.index)).not.toContain(0);
    expect(out.yields.length).toBe(3);
  });
});

describe('a walled town fits inside its ring', () => {
  type Png = ReturnType<typeof alphaOf>;
  const read = (stem: string) => alphaOf(fileURLToPath(new URL(`../assets/cities/${stem}.png`, import.meta.url)));
  const cx = (CITY_GROUND.x0 + CITY_GROUND.x1) / 2, cy = CITY_GROUND.middle;
  // The ring's outer half-width on the cut line, scanning in from each side.
  const outerHalfWidth = (png: Png) => {
    const opaque = (x: number) => png.alpha[WALL_CUT * png.width + x] > 128;
    let l = 0, rr = png.width - 1;
    while (l < cx && !opaque(l)) l++;
    while (rr > cx && !opaque(rr)) rr--;
    return Math.min(cx - l, rr - cx);
  };
  // The wall's own thickness on that line, in canvas px: the scaled town must end inside it.
  const WALL = 20;
  const fitsTown = (room: number, townStem: string) => {
    let town: Png;
    try { town = read(townStem); } catch { return; }
    let left = town.width, right = 0;
    for (let x = 0; x < town.width; x++) {
      if (town.alpha[cy * town.width + x] <= 128) continue;
      left = Math.min(left, x);
      right = Math.max(right, x);
    }
    const half = Math.max(cx - left, right - cx) * WALLED_TOWN_SCALE;
    expect(half, townStem).toBeLessThanOrEqual(room);
  };
  for (const era of CITY_ERAS) {
    let ring: Png;
    try { ring = read(`${era}-walls`); } catch { continue; }
    it(`${era}: every town size and era ends inside the ring's wall on the cut line`, () => {
      const room = outerHalfWidth(ring) - WALL;
      for (const townEra of CITY_ERAS) for (const tier of CITY_TIERS) fitsTown(room, `${townEra}-${tier}`);
    });
  }
  for (const tier of ['town', 'city', 'metropolis'] as const) {
    it(`Classical ${tier} ring fits the same population tier from every era`, () => {
      const room = outerHalfWidth(read(`classical-walls-${tier}`)) - WALL;
      for (const townEra of CITY_ERAS) fitsTown(room, `${townEra}-${tier}`);
    });
  }
});

describe('every wall ring has a closed court for the town to stand in', () => {
  // Mirrors `courtMask`: a flood fill of clear ground from the oval's centre on the cut row. If a repaint made the
  // centre opaque or opened a gap to the canvas edge, the runtime clip would silently switch off.
  const dir = (d: string) => fileURLToPath(new URL(`../assets/${d}/`, import.meta.url));
  const files = [...readdirSync(dir('cities')).filter((f) => /^[a-z]+-walls(?:-(?:hamlet|town|city|metropolis))?(-128|-64)?\.png$/.test(f)).map((f) => `${dir('cities')}${f}`),
    ...readdirSync(dir('construction')).filter((f) => /^[a-z]+-walls-stage1(-128|-64)?\.png$/.test(f)).map((f) => `${dir('construction')}${f}`)];
  it('finds the rings and footings at every size', () => expect(files.length).toBeGreaterThanOrEqual(CITY_ERAS.length * 2 * 3));
  for (const file of files) it(file.replace(/^.*assets\//, ''), () => {
    const { width: n, alpha } = alphaOf(file);
    const k = n / CITY_CANVAS, cut = Math.round(WALL_CUT * k);
    const start = cut * n + Math.round((CITY_GROUND.x0 + CITY_GROUND.x1) / 2 * k);
    expect(alpha[start], 'the court centre is clear').toBeLessThan(40);
    const seen = new Uint8Array(n * n), stack = [start];
    seen[start] = 1;
    let leaks = false;
    while (stack.length) {
      const i = stack.pop()!, x = i % n, y = (i - x) / n;
      if (x === 0 || y === 0 || x === n - 1 || y === n - 1) { leaks = true; break; }
      for (const j of [i - n, i + n, i - 1, i + 1]) if (!seen[j] && alpha[j] < 40) { seen[j] = 1; stack.push(j); }
    }
    expect(leaks, 'the court is closed by the wall').toBe(false);
  });

  // The plain statement of the mask: the court filled row by row, open above each column's top, open below the cut, then grown.
  const plainMask = (alpha: ArrayLike<number>, n: number) => {
    const k = n / CITY_CANVAS, cut = Math.round(WALL_CUT * k), grow = Math.max(1, Math.round(6 * k));
    const start = cut * n + Math.round((CITY_GROUND.x0 + CITY_GROUND.x1) / 2 * k);
    const court = new Uint8Array(n * n), stack = [start];
    court[start] = 1;
    while (stack.length) {
      const i = stack.pop()!, x = i % n;
      for (const j of [i - n, i + n, x > 0 ? i - 1 : -1, x < n - 1 ? i + 1 : -1]) if (j >= 0 && j < n * n && !court[j] && alpha[j] < 40) { court[j] = 1; stack.push(j); }
    }
    const allow = new Uint8Array(n * n);
    for (let y = 0; y < n; y++) {
      const row = court.subarray(y * n, (y + 1) * n), l = row.indexOf(1);
      if (l >= 0) allow.fill(1, y * n + l, y * n + row.lastIndexOf(1) + 1);
    }
    for (let x = 0; x < n; x++) {
      let top = 0;
      while (top < n && !allow[top * n + x]) top++;
      if (top < n) for (let y = 0; y < top; y++) allow[y * n + x] = 1;
    }
    allow.fill(1, cut * n);
    return Uint8Array.from(allow, (on, i) => {
      const x = i % n, y = (i - x) / n;
      for (let d = 1; !on && d <= grow; d++) on = (x >= d && allow[i - d]) || (x + d < n && allow[i + d]) || (y >= d && allow[i - d * n]) || (y + d < n && allow[i + d * n]) ? 1 : 0;
      return on ? 255 : 0;
    });
  };
  const same = (alpha: ArrayLike<number>, n: number) => {
    const pixels = new Uint8ClampedArray(n * n * 4);
    for (let i = 0; i < n * n; i++) pixels[i * 4 + 3] = alpha[i];
    const start = Math.round(WALL_CUT * n / CITY_CANVAS) * n + Math.round((CITY_GROUND.x0 + CITY_GROUND.x1) / 2 * n / CITY_CANVAS);
    if (!courtPixels(pixels, n)) return alpha[start] >= 40;
    const want = plainMask(alpha, n);
    return want.every((a, i) => a === pixels[i * 4 + 3]);
  };
  it('clips every town to exactly the plain mask of its ring', () => {
    for (const file of files) { const { width, alpha } = alphaOf(file); expect(same(alpha, width), file).toBe(true); }
  });
  it('matches the plain mask on ragged courts with towers, islands and open edges', () => {
    let seed = 7;
    const rnd = () => (seed = Math.imul(seed ^ (seed >>> 15), 0x2c1b3c6d) + 0x9e3779b9 | 0) >>> 24;
    for (let round = 0; round < 60; round++) {
      const n = 64, wall = 40 + round * 2;
      expect(same(Uint8Array.from({ length: n * n }, () => (rnd() < wall ? 255 : 0)), n), `round ${round}`).toBe(true);
    }
  });
});

describe('ruins beside a town keep clear of it', () => {
  // render.ts draws a ruin's painting 0.88 hex radii either side of its centre (near zooms), so in world units its half side is fixed.
  const half = HEX_SIZE * 0.88;
  const centre = hexToPixel(city, HEX_SIZE);
  for (const n of neighbors(city)) it(`neighbour ${JSON.stringify(n)}`, () => {
    const p = hexToPixel(n, HEX_SIZE);
    const dx = p.x - centre.x, dy = p.y - centre.y;
    const out = clearOfTown(dx, dy, half * RUIN_MASS.ha, half * RUIN_MASS.hb, TOWN_OVAL, { gap: TOWN_GAP, maxPush: HEX_SIZE * 0.4, minScale: 0.7 });
    const inside = (out.dx / (TOWN_OVAL.a + half * RUIN_MASS.ha * out.scale + TOWN_GAP)) ** 2 + ((out.dy - TOWN_OVAL.cy) / (TOWN_OVAL.b + half * RUIN_MASS.hb * out.scale + TOWN_GAP)) ** 2;
    expect(inside).toBeGreaterThanOrEqual(1);
    // It stays on its own tile: never pushed more than 0.4 of a hex radius, never shrunk below 70%.
    expect(Math.hypot(out.dx - dx, out.dy - dy)).toBeLessThanOrEqual(HEX_SIZE * 0.4 + 1e-6);
    expect(out.scale).toBeGreaterThanOrEqual(0.7);
  });
  it('leaves a painting that already clears the town alone', () => {
    expect(clearOfTown(200, 0, 10, 10, TOWN_OVAL, { gap: 1.5, maxPush: 14, minScale: 0.7 })).toEqual({ dx: 200, dy: 0, scale: 1 });
  });
});

describe('cityArtCovers tracks sprawling walled metropolises and nudged coastal cities', () => {
  it('clears east and west resource medallions from opaque medieval-walls-metropolis ring art at 1.55x zoom', () => {
    const w = 14, h = 14, z = 1.55, r = HEX_SIZE * z;
    const toScreen = (p: { x: number; y: number }) => ({ x: p.x * z, y: p.y * z });
    const makeView = (eastCoast: boolean) => {
      const tiles = Array.from({ length: w * h }, () => ({ explored: true, visible: true, terrain: 'Grassland', owner: 0 }));
      // (q=6, r=6) in odd-r offset is col = 6 + 3 = 9, row = 6; East neighbour is col = 10, row = 6.
      if (eastCoast) tiles[6 * w + 10] = { explored: true, visible: true, terrain: 'Coast', owner: null as unknown as number };
      return {
        width: w,
        height: h,
        me: 0,
        players: [{ id: 0, faction: 'Byzantium', era: 3 }],
        tiles,
        cities: [{ id: 1, owner: 0, pos: city, population: 16, visible: true, walls: true, walls_level: 3 }],
      } as unknown as PlayerView;
    };

    const inlandCovers = cityArtCovers(makeView(false), toScreen, z, r);
    expect(inlandCovers).toHaveLength(1);
    const baseCover = townCover(at(city, z), r);
    // Sprawling walled metropolis cover is wider than the old scale-1 cover.
    expect(inlandCovers[0].w).toBeGreaterThan(baseCover.w * 1.25);

    // East and West adjoining resource medallion slots must stay clear of both the cover rect and opaque ring pixels.
    const png = alphaOf(fileURLToPath(new URL('../assets/cities/medieval-walls-metropolis.png', import.meta.url)));
    const ringScale = cityDrawScale('medieval-metropolis') / WALLED_TOWN_SCALE;
    const drawSize = 92 * ringScale * z;
    const cc = at(city, z);
    const gx = (CITY_GROUND.x0 + CITY_GROUND.x1) / 2;
    const slots = medallionSlots(r, false);

    for (const nb of [{ q: city.q + 1, r: city.r }, { q: city.q - 1, r: city.r }]) {
      const c = at(nb, z);
      const p = pickSlot(c.x, c.y, slots, inlandCovers);
      const box = { x: c.x + p.dx - p.radius, y: c.y + p.dy - p.radius, w: p.radius * 2, h: p.radius * 2 };
      expect(hit(box, inlandCovers[0]), `cover clearance ${JSON.stringify(nb)}`).toBe(false);
      // Sample opaque ring pixels inside the medallion's bounding disc.
      let overlapPx = 0;
      for (let py = 0; py < png.height; py += 2) {
        const sy = cc.y + ((py - CITY_GROUND.middle) / CITY_CANVAS) * drawSize;
        if (sy < box.y || sy > box.y + box.h) continue;
        for (let px = 0; px < png.width; px += 2) {
          if (png.alpha[py * png.width + px] < 128) continue;
          const sx = cc.x + ((px - gx) / CITY_CANVAS) * drawSize;
          if (Math.hypot(sx - (c.x + p.dx), sy - (c.y + p.dy)) <= p.radius) overlapPx++;
        }
      }
      expect(overlapPx, `opaque ring pixels under medallion at ${JSON.stringify(nb)}`).toBe(0);
    }

    // Coastal walled metropolis shifts its cover westward away from the East Coast hex.
    const coastalCovers = cityArtCovers(makeView(true), toScreen, z, r);
    expect(coastalCovers[0].x + coastalCovers[0].w / 2).toBeLessThan(inlandCovers[0].x + inlandCovers[0].w / 2 - 5);
  });
});
