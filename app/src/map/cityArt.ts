// Painted city miniatures for the strategic map: one sprite per (era, size tier), chosen from the OWNER's era
// (public: `PlayerPublic.era`), so a city changes look the turn its owner enters the next era and a rival's
// city shows that rival's era. Files live in `assets/cities/` (`<era>-<tier>[-128|-64].png`, shared
// `marks/<tier>-mark-<size>.png` for the zoomed-out tier, `<era>-walls` overlays).
//
// The loader never leaves a cube behind: when a file is missing it falls back to the nearest finished era (then the
// nearest finished size), and while an image is still decoding the caller draws nothing for that frame and is told
// to repaint (`cityArtEpoch`, `onCityArtLoad`), the same contract as the icon loader.

// The Machine Age's city sprites are sepia-tinted Industrial ones until its own art (increment 2). `modern` is the World War
// era's; the Modern era (`contemporary`) has no sprites yet and falls back to the nearest finished era, the World War one.
import { unmetSeats } from '../empires';
import type { CityView, PlayerView } from '../types';
import { sitesOf } from './constructionSites';
import { HEX_SIZE, neighborIndex } from './grid';
import cityScaleData from './cityScale.json';

export { wallTierOf } from '../data';

/** World-unit width of a 512 px city-art canvas at scale 1.0. */
export const CITY_WORLD = 92;

export const CITY_ERAS = ['ancient', 'classical', 'medieval', 'renaissance', 'industrial', 'machine', 'modern', 'contemporary', 'future'] as const;
export const CITY_TIERS = ['hamlet', 'town', 'city', 'metropolis'] as const;
export type CityTier = (typeof CITY_TIERS)[number];

/** Strip a `-v2`, `-v3`, ... variant suffix so painted variants share their base sprite's scale entry. */
export function baseCityStem(stem: string): string {
  return stem.replace(/-v\d+$/, '');
}

/** Scale of a detailed town's 512 px master. Far marks have separate geometry. */
export function cityDrawScale(stem: string | null): number {
  const key = stem ? baseCityStem(stem) : stem;
  const base = cityScaleData.sprites[key as keyof typeof cityScaleData.sprites]?.scale;
  return base === undefined ? 1 : base * cityScaleData.globalScaleFactor;
}

/** Register the centre of the painted ground footprint to the city's hex centre. */
export function cityDrawDrop(): number {
  return 0;
}

/** Raise the banner rather than displacing the town to clear its highest ordinary roof. */
export function cityBannerRise(scale: number): number {
  // Source y=60 is a conservative roof line, about 50 world units above the ground centre.
  return Math.max(18, 50 * scale + 3);
}

// Machine Age, World War, Modern and Future wall families added 2026-11-16; refresh the shared glob transform cache.
const urls = import.meta.glob<string>('../assets/cities/**/*.png', { eager: true, query: '?url', import: 'default' });
/** `ancient-hamlet-128` style key (path below `assets/cities/`, no extension) to URL. */
const byKey = new Map<string, string>();
for (const [path, url] of Object.entries(urls)) byKey.set(path.replace(/^.*\/assets\/cities\//, '').replace(/\.png$/, ''), url);
// Walls under construction: the era's painted footings (`construction/<era>-walls-stage1`), registered to the finished ring's canvas,
// keyed `<era>-walls-footings` so the terrain cache draws them with the town (back half, town, front half) like finished Walls.
const footings = import.meta.glob<string>('../assets/construction/*-walls-stage1*.png', { eager: true, query: '?url', import: 'default' });
for (const [path, url] of Object.entries(footings)) byKey.set(path.replace(/^.*\/construction\//, '').replace(/\.png$/, '').replace('-walls-stage1', '-walls-footings'), url);

/** City size tiers by population (the art's own bands: 1-3, 4-7, 8-12, 13+). */
export function cityTier(population: number): CityTier {
  return population >= 13 ? 'metropolis' : population >= 8 ? 'city' : population >= 4 ? 'town' : 'hamlet';
}

/** `era` is 0-based (0 Ancient .. 8 Future). Out-of-range values clamp, so a legacy game without eras shows Ancient. */
const clampEra = (era: number) => Math.min(CITY_ERAS.length - 1, Math.max(0, Number.isFinite(era) ? Math.round(era) : 0));

/** Which resolution to use for a sprite drawn about `px` device pixels wide: the 512 master only when it is needed. */
export function spriteSize(px: number): 64 | 128 | 512 {
  return px <= 80 ? 64 : px <= 200 ? 128 : 512;
}
const SUFFIX = { 64: '-64', 128: '-128', 512: '' } as const;

type Has = (stem: string, size: 64 | 128 | 512) => boolean;
const has: Has = (stem, size) => byKey.has(`${stem}${SUFFIX[size]}`);
/** Nearest finished item of a list to `index`, ties toward the earlier one (the older look is the safer stand-in). */
function nearest<T>(list: readonly T[], index: number, ok: (item: T) => boolean): T | null {
  for (let d = 0; d < list.length; d++) {
    for (const j of [index - d, index + d]) if (j >= 0 && j < list.length && ok(list[j])) return list[j];
  }
  return null;
}

/** Maximum numbered variants probed after the base sprite (`-v2` .. `-vN`). */
const MAX_CITY_VARIANTS = 8;

/**
 * The sprite stem (`medieval-city`, or `medieval-city-v2` / `-v3` when `cityId` is given and variants exist)
 * for an era and tier, falling back to the nearest era that has the size, then the nearest size.
 * `exists` is injectable for tests.
 */
export function cityStem(era: number, tier: CityTier, cityId?: number, exists?: Has): string | null;
export function cityStem(era: number, tier: CityTier, exists: Has): string | null;
export function cityStem(era: number, tier: CityTier, cityIdOrExists?: number | Has, maybeExists: Has = has): string | null {
  const cityId = typeof cityIdOrExists === 'number' ? cityIdOrExists : undefined;
  const exists = typeof cityIdOrExists === 'function' ? cityIdOrExists : maybeExists;
  const e = clampEra(era);
  const t = CITY_TIERS.indexOf(tier);
  const hasStem = (stem: string) => exists(stem, 128) || exists(stem, 512);
  const eraHas = (name: string, k: number) => hasStem(`${name}-${CITY_TIERS[k]}`);
  let base: string | null = null;
  if (eraHas(CITY_ERAS[e], t)) base = `${CITY_ERAS[e]}-${tier}`;
  else {
    const sameSize = nearest(CITY_ERAS, e, (name) => eraHas(name, t));
    if (sameSize) base = `${sameSize}-${tier}`;
    else {
      const size = nearest(CITY_TIERS, t, (name) => eraHas(CITY_ERAS[e], CITY_TIERS.indexOf(name)));
      if (size) base = `${CITY_ERAS[e]}-${size}`;
      else {
        outer: for (const name of CITY_ERAS) for (const sz of CITY_TIERS) if (eraHas(name, CITY_TIERS.indexOf(sz))) { base = `${name}-${sz}`; break outer; }
      }
    }
  }
  if (!base || cityId === undefined || !Number.isFinite(cityId)) return base;
  const variants = [base];
  for (let v = 2; v <= MAX_CITY_VARIANTS; v++) {
    const candidate = `${base}-v${v}`;
    if (hasStem(candidate)) variants.push(candidate);
  }
  if (variants.length === 1) return base;
  const idx = ((Math.trunc(cityId) % variants.length) + variants.length) % variants.length;
  return variants[idx];
}

/** The wall overlay stem for an era: the era's own, else the nearest finished one (World War, Modern and Future share the last). */
export function wallStem(era: number, bastion: boolean, exists: Has = has): string | null {
  const e = clampEra(era);
  const ok = (name: string) => exists(`${name}-walls`, 128) || exists(`${name}-walls`, 512);
  const pick = bastion && ok('renaissance') ? 'renaissance' : nearest(CITY_ERAS, e, ok);
  return pick ? `${pick}-walls` : null;
}

/** The era whose ring art shows a Walls level: level I the Ancient ring, each level one era later (IX Future). */
export function ringEraOf(level: number): number {
  return clampEra(Math.max(1, level) - 1);
}

/** The footings stem for Walls under construction: the same ring as `wallStem`, unfinished. */
export function footingsStem(era: number, bastion: boolean): string | null {
  const stem = wallStem(era, bastion, (name, size) => has(name.replace(/-walls$/, '-walls-footings'), size));
  return stem ? stem.replace(/-walls$/, '-walls-footings') : null;
}

/** Whether a city is currently constructing the Walls of Constantinople (own production or public rival stage). */
export function isBuildingConstantinopleWalls(view: PlayerView, c: CityView): boolean {
  return Boolean(c.constantinople_walls_stage)
    || (c.owner === view.me && c.detail?.producing?.kind === 'Building' && c.detail.producing.building === 'WallsOfConstantinople');
}

/** Shared wall ring / footings stem resolver used by both the terrain cache and moment animations. */
export function resolveWallRing(era: number, bastion: boolean, constantinople: boolean, building: boolean, tier?: CityTier): string | null {
  const dedicated = 'constantinople-walls' + (building ? '-footings' : '');
  const base = constantinople && (has(dedicated, 128) || has(dedicated, 512))
    ? dedicated
    : building ? footingsStem(era, bastion) : wallStem(era, bastion);
  if (!base || !tier) return base;
  const sized = `${base}-${tier}`;
  return has(sized, 128) || has(sized, 512) ? sized : base;
}

/** The wall ring a city's town stands in on the map (finished Walls, else footings while Walls are built), as the terrain cache draws it. */
export function cityRing(view: PlayerView, c: CityView, tierOverride?: CityTier): string | null {
  const owner = view.players.find((p) => p.id === c.owner);
  const bastion = owner?.faction === 'Switzerland' && !unmetSeats(view).has(c.owner);
  const tier = tierOverride ?? cityTier(c.population);
  if (c.visible && c.walls) return resolveWallRing(ringEraOf(c.walls_level ?? 1), bastion, Boolean(c.constantinople_walls), false, tier);
  const wallSite = sitesOf(view).find((s) => s.walls && s.city === c.id);
  if (!wallSite) return null;
  return resolveWallRing(ringEraOf(1), bastion, isBuildingConstantinopleWalls(view, c), true, tier);
}

/** Shared far-zoom mark for a tier (not era-specific). */
export function markStem(tier: CityTier): string {
  return `marks/${tier}-mark`;
}

/** Eras with a complete set of four sizes: what the art directory covers right now. Used by the tour to list any gap. */
export function missingCityArt(): string[] {
  const out: string[] = [];
  for (const era of CITY_ERAS) for (const tier of CITY_TIERS) if (!has(`${era}-${tier}`, 512)) out.push(`${era}-${tier}`);
  for (const tier of CITY_TIERS) if (!has(markStem(tier), 128)) out.push(markStem(tier));
  return out;
}

// ---- image loading ----

const images = new Map<string, HTMLImageElement | null>();
const listeners = new Set<() => void>();
/** File keys in the order they finished decoding. */
const arrived: string[] = [];
let tracing: Set<string> | null = null;

/** Bumped whenever a city image finishes loading: terrain chunks that drew without it repaint. */
export function cityArtEpoch(): number {
  return arrived.length;
}

/** The sprites that finished decoding after the first `since` arrivals (`since` is an earlier `cityArtEpoch()`). */
export function cityArtArrivals(since: number): string[] {
  return arrived.slice(since);
}

/** Runs `draw` and returns the sprites it found still decoding: what the drawing is waiting for, so it repaints when those arrive and not for any other sprite. */
export function traceCityArt(draw: () => void): Set<string> {
  const outer = tracing;
  const waiting = new Set<string>();
  tracing = waiting;
  try {
    draw();
  } finally {
    tracing = outer;
  }
  return waiting;
}

/** Called after an image loads (the map asks for a frame). Returns the unsubscribe. */
export function onCityArtLoad(cb: () => void): () => void {
  listeners.add(cb);
  return () => listeners.delete(cb);
}

/** The decoded sprite for `stem` at `size`, or null while it loads (a load is started). A missing size falls back to the next larger one. */
export function cityImage(stem: string, size: 64 | 128 | 512): HTMLImageElement | null {
  const order: (64 | 128 | 512)[] = size === 64 ? [64, 128, 512] : size === 128 ? [128, 512, 64] : [512, 128, 64];
  const use = order.find((s) => byKey.has(`${stem}${SUFFIX[s]}`));
  if (use === undefined) return null;
  const key = `${stem}${SUFFIX[use]}`;
  if (images.has(key)) {
    const img = images.get(key)!;
    if (img && img.complete && img.naturalWidth > 0) return img;
    if (img) tracing?.add(key);
    return null;
  }
  if (typeof Image === 'undefined') {
    images.set(key, null);
    return null;
  }
  const img = new Image();
  // A sprite that fails to load is settled too (nothing more will come), so a chunk never waits on it for ever.
  img.onload = img.onerror = () => {
    arrived.push(key);
    for (const cb of listeners) cb();
  };
  img.src = byKey.get(key)!;
  images.set(key, img);
  tracing?.add(key);
  return null;
}

/** The URL of a city sprite, for DOM use (the era-up card shows the board's own art). */
export function cityUrl(stem: string, size: 64 | 128 | 512 = 512): string | null {
  return byKey.get(`${stem}${SUFFIX[size]}`) ?? byKey.get(stem) ?? null;
}

/** Sprite geometry, from the art's shared canvas: the ground oval spans x 18..493 of 512 and rests on y = 454. */
export const CITY_CANVAS = 512;
export const CITY_GROUND = { x0: 18, x1: 493, bottom: 454, middle: 335 };

export type CitySprite = HTMLImageElement | HTMLCanvasElement;

export function citySpriteWidth(sprite: CitySprite): number {
  return 'naturalWidth' in sprite ? sprite.naturalWidth : sprite.width;
}

const projectedWalls = new WeakMap<HTMLImageElement, HTMLCanvasElement>();

/**
 * Vertical ground-plane depth multipliers for sized wall rings whose painted oval is shallower than the settlement art
 * (#1001, #1033). Each factor deepens the ring about the front ground edge (`CITY_GROUND.bottom`), keeping the gate,
 * horizontal registration and town footprint fixed, while bringing the rear courtyard edge (`courtTop`) behind the
 * settlement's roofs without opening a gap.
 */
export const WALL_RING_DEPTH: Readonly<Record<string, number>> = {
  'ancient-walls-town': 1.22,
  'ancient-walls-city': 1.32,
  'ancient-walls-metropolis': 1.22,
  'classical-walls-town': 1.28,
  'classical-walls-city': 1.14,
  'medieval-walls-town': 1.14,
  'medieval-walls-city': 1.14,
};

export function wallRingDepth(stem: string): number {
  return WALL_RING_DEPTH[stem] ?? 1;
}

/** Shallow painted wall rings get a shared depth projection about the front ground edge (#1001, #1033).
 * Cache the projection at the decoded size so the wall halves, courtyard mask and moment effects agree.
 */
export function wallImage(stem: string, size: 64 | 128 | 512): CitySprite | null {
  const image = cityImage(stem, size);
  const depth = wallRingDepth(stem);
  if (!image || depth === 1) return image;
  const cached = projectedWalls.get(image);
  if (cached) return cached;
  if (typeof document === 'undefined') return image;
  const n = image.naturalWidth;
  const projected = document.createElement('canvas');
  projected.width = projected.height = n;
  const g = projected.getContext('2d');
  if (!g) return image;
  const front = CITY_GROUND.bottom * n / CITY_CANVAS;
  g.imageSmoothingQuality = 'high';
  g.drawImage(image, 0, front * (1 - depth), n, n * depth);
  projectedWalls.set(image, projected);
  return projected;
}

/**
 * A walled town is drawn at this scale about its ground centre, so it stands inside the ring instead of under it: the
 * ring's back half is drawn first, then the town, then the front half (`WALL_CUT`). Every era's ring leaves this much room.
 */
export const WALLED_TOWN_SCALE = 0.78;
/**
 * Every walled tier keeps its full architectural ("human doorway") scale (`townScale`), letting large walled
 * metropolises sprawl further onto adjacent land hexes instead of shrinking their buildings inside a capped ring (#893).
 */
export const wallDrawScale = (townScale: number) => townScale / WALLED_TOWN_SCALE;

const S3 = Math.sqrt(3) / 2;
/** Unit direction vectors for hex edges 0..5 (E, SE, SW, W, NW, NE) in world coordinates (+x right, +y down). */
const HEX_DIR_VEC: readonly [number, number][] = [
  [1, 0],
  [0.5, S3],
  [-0.5, S3],
  [-1, 0],
  [-0.5, -S3],
  [0.5, -S3],
];

/** Distance from a hex centre to each of its six flat edges (`HEX_W / 2`). */
const HEX_APOTHEM = HEX_SIZE * S3;
/** Maximum inland nudge (world units) for a sprawling city beside Water or Mountains. */
const MAX_SPRAWL_SHIFT = 14;

/** Hex edges 0..5 (E..NE) around `tileIdx` that cannot receive city sprawl (off-map, or explored water/Mountains). */
export function blockedCityDirs(
  tileIdx: number,
  tiles: readonly { explored?: boolean; terrain?: string | null }[],
  w: number,
  h: number,
): number[] {
  const blocked: number[] = [];
  if (tileIdx < 0 || !tiles.length) return blocked;
  for (let e = 0; e < 6; e++) {
    const nb = neighborIndex(tileIdx, e, w, h);
    if (nb < 0) { blocked.push(e); continue; }
    const nt = tiles[nb];
    if (nt?.explored && (nt.terrain === 'Ocean' || nt.terrain === 'Coast' || nt.terrain === 'Mountains')) blocked.push(e);
  }
  return blocked;
}

/** Rendered placement of a city and its optional wall ring in world units about the city's hex centre. */
export interface CityPlacement {
  dx: number;
  dy: number;
  townScale: number;
  ringScale: number;
  /** Whether the footprint at `(dx, dy)` stays inside the hex edge of every blocked neighbour without shrinking. */
  fits: boolean;
  /** Displayed footprint tier when placed on a constrained coastal/island site (always at full one-world house scale). */
  tier?: CityTier;
}

/**
 * Shared rendered placement for a city at a fixed one-world architectural scale: `townScale` and `ringScale`
 * are NEVER shrunk below the inland scale (`baseTownScale`, `wallDrawScale(baseTownScale)`). When blocked
 * neighbours (`Coast`, `Ocean`, `Mountains`, or off-map) are present, the city nudges gently toward open land
 * (up to `MAX_SPRAWL_SHIFT` world units) and reports `fits` so callers can step down to a smaller footprint tier
 * (showing less city at the exact same house scale) rather than shrinking buildings or walls.
 */
export function cityPlacement(
  baseTownScale: number,
  hasRing: boolean,
  blockedDirs: readonly number[],
  cityWorld = CITY_WORLD,
): CityPlacement {
  const baseRingScale = wallDrawScale(baseTownScale);
  if (blockedDirs.length === 0) {
    return { dx: 0, dy: 0, townScale: baseTownScale, ringScale: baseRingScale, fits: true };
  }
  const footprintScale = hasRing ? baseRingScale : baseTownScale;
  const k = cityWorld / CITY_CANVAS;
  // Support ellipse of the 512 px city/ring canvas at scale 1.0: ground oval width and south/north painted extents
  // (walled rings top out near y=125; unwalled city variants with spires/smokestacks reach y=40).
  const rx = ((CITY_GROUND.x1 - CITY_GROUND.x0) / 2 + 1) * k;
  const rySouth = (CITY_GROUND.bottom - CITY_GROUND.middle + 2) * k;
  const ryNorth = (CITY_GROUND.middle - (hasRing ? 125 : 40)) * k;
  const supportOf = (nx: number, ny: number) => Math.hypot(rx * nx, (ny >= 0 ? rySouth : ryNorth) * ny);

  let vx = 0, vy = 0, maxOverhang = 0;
  for (const e of blockedDirs) {
    const d = HEX_DIR_VEC[e];
    if (!d) continue;
    vx -= d[0];
    vy -= d[1];
    const overhang = supportOf(d[0], d[1]) * footprintScale - HEX_APOTHEM;
    if (overhang > maxOverhang) maxOverhang = overhang;
  }
  if (maxOverhang <= 0) {
    return { dx: 0, dy: 0, townScale: baseTownScale, ringScale: baseRingScale, fits: true };
  }
  let dx = 0, dy = 0;
  const len = Math.hypot(vx, vy);
  if (len >= 1e-4) {
    const shift = Math.min(MAX_SPRAWL_SHIFT, maxOverhang);
    dx = (vx / len) * shift;
    dy = (vy / len) * shift;
  }
  let fits = true;
  for (const e of blockedDirs) {
    const d = HEX_DIR_VEC[e];
    if (!d) continue;
    const avail = HEX_APOTHEM - (dx * d[0] + dy * d[1]);
    const need = supportOf(d[0], d[1]) * footprintScale;
    if (need > avail + 1e-6) { fits = false; break; }
  }
  return { dx, dy, townScale: baseTownScale, ringScale: baseRingScale, fits };
}

/**
 * Pick the largest footprint tier (`<= tier`) that fits cleanly off blocked neighbours at 100% one-world house
 * scale (never shrinking houses or walls). Inland cities always keep their full `tier`.
 */
export function placeCity(
  era: number,
  tier: CityTier,
  hasRing: boolean,
  blockedDirs: readonly number[],
  cityId?: number,
  cityWorld = CITY_WORLD,
): CityPlacement & { tier: CityTier } {
  const start = CITY_TIERS.indexOf(tier);
  if (blockedDirs.length === 0 || start <= 0) {
    const stem = cityStem(era, tier, cityId);
    return { ...cityPlacement(cityDrawScale(stem), hasRing, blockedDirs, cityWorld), tier };
  }
  for (let i = start; i >= 0; i--) {
    const candidate = CITY_TIERS[i];
    const stem = cityStem(era, candidate, cityId);
    const p = cityPlacement(cityDrawScale(stem), hasRing, blockedDirs, cityWorld);
    if (p.fits || i === 0) return { ...p, tier: candidate };
  }
  const stem = cityStem(era, 'hamlet', cityId);
  return { ...cityPlacement(cityDrawScale(stem), hasRing, blockedDirs, cityWorld), tier: 'hamlet' };
}
/** Where a wall ring is cut into back and front (canvas y): the ground oval's middle. */
export const WALL_CUT = CITY_GROUND.middle;
/**
 * Draws a city-art canvas (`img`, square) into the box at `x, y` sized `size`: whole, or the `back` or `front` part of a
 * wall ring cut at `WALL_CUT`. The back part keeps one spare source row, which the front part covers, so no seam shows.
 */
export function drawCityCanvas(g: CanvasDrawImage, img: CitySprite, x: number, y: number, size: number, part: 'all' | 'back' | 'front' = 'all') {
  if (part === 'all') { g.drawImage(img, x, y, size, size); return; }
  const n = 'naturalHeight' in img ? img.naturalHeight : img.height, w = citySpriteWidth(img);
  const cut = Math.round(n * WALL_CUT / CITY_CANVAS);
  if (part === 'back') g.drawImage(img, 0, 0, w, cut + 1, x, y, size, size * (cut + 1) / n);
  else g.drawImage(img, 0, cut, w, n - cut, x, y + size * cut / n, size, size * (n - cut) / n);
}

const walled = new WeakMap<CitySprite, Map<HTMLImageElement, HTMLCanvasElement | null>>();

/**
 * A town fitted into its wall ring, on a canvas in the ring's own frame (`ring`'s pixel size): the town at
 * `WALLED_TOWN_SCALE` about the ground centre, kept only inside the ring's court (`courtMask`), so in the back half no
 * house stands on a rampart or bastion. Drawn between the ring's back and front halves. Null where there is no canvas
 * (tests), and the caller draws the scaled town unclipped.
 */
export function walledTown(town: HTMLImageElement, ring: CitySprite): HTMLCanvasElement | null {
  let towns = walled.get(ring);
  if (!towns) {
    towns = new Map();
    walled.set(ring, towns);
  }
  if (towns.has(town)) return towns.get(town)!;
  const mask = courtMask(ring);
  let out: HTMLCanvasElement | null = null;
  if (mask) {
    const n = citySpriteWidth(ring);
    out = document.createElement('canvas');
    out.width = out.height = n;
    const g = out.getContext('2d');
    if (g) {
      const k = n / CITY_CANVAS, s = n * WALLED_TOWN_SCALE;
      const cx = (CITY_GROUND.x0 + CITY_GROUND.x1) / 2 * k, cy = CITY_GROUND.middle * k;
      g.imageSmoothingEnabled = true;
      g.imageSmoothingQuality = 'high';
      g.drawImage(town, cx - cx * WALLED_TOWN_SCALE, cy - cy * WALLED_TOWN_SCALE, s, s);
      g.globalCompositeOperation = 'destination-in';
      g.drawImage(mask, 0, 0);
    } else out = null;
  }
  towns.set(town, out);
  return out;
}

/**
 * Where a town may show inside a wall ring (`ring`'s pixel size, opaque = allowed): the ring's court (the clear ground
 * reached from the oval's centre without crossing the wall), filled row by row; every column above the court (roofs
 * and towers rising over the far wall); and all of the front half, which the near wall covers anyway. Grown a little,
 * so roofs tuck under the wall's inner edge.
 */
export function courtMask(ring: CitySprite): HTMLCanvasElement | null {
  if (typeof document === 'undefined') return null;
  const n = citySpriteWidth(ring);
  const c = document.createElement('canvas');
  c.width = c.height = n;
  const g = c.getContext('2d', { willReadFrequently: true });
  if (!g) return null;
  g.drawImage(ring, 0, 0);
  let data: ImageData;
  try { data = g.getImageData(0, 0, n, n); } catch { return null; }
  if (!courtPixels(data.data, n)) return null;
  g.putImageData(data, 0, 0);
  return c;
}

/** `courtMask` on a ring's RGBA pixels (side `n`), turned in place into the mask. False, and unchanged, when the centre is not clear ground. */
export function courtPixels(pixels: Uint8ClampedArray, n: number): boolean {
  const k = n / CITY_CANVAS;
  // Flood by horizontal runs; an opaque alpha marks a pixel as visited. A row keeps its outermost ends, so a tower
  // that splits the court in two on that row is spanned.
  const clear = (i: number) => pixels[i * 4 + 3] < 40;
  const cut = Math.round(WALL_CUT * k), start = cut * n + Math.round((CITY_GROUND.x0 + CITY_GROUND.x1) / 2 * k);
  if (!clear(start)) return false;
  const left = new Int32Array(n).fill(n), right = new Int32Array(n);
  const stack = [start];
  while (stack.length) {
    const i = stack.pop()!;
    if (!clear(i)) continue;
    const y = Math.floor(i / n), row = y * n;
    let l = i, r = i;
    while (l > row && clear(l - 1)) l--;
    while (r + 1 < row + n && clear(r + 1)) r++;
    left[y] = Math.min(left[y], l - row);
    right[y] = Math.max(right[y], r + 1 - row);
    let above = false, below = false;
    for (let p = l; p <= r; p++) {
      pixels[p * 4 + 3] = 255;
      const up = y > 0 && clear(p - n), down = y + 1 < n && clear(p + n);
      if (up && !above) stack.push(p - n);
      if (down && !below) stack.push(p + n);
      above = up;
      below = down;
    }
  }
  // Neighbouring rows of a connected court overlap, so the columns reached by any run of rows are one interval. Every
  // column is open above its first court row, so a row allows its own span plus the strips either side that no row
  // above it has reached yet.
  let lo = n, hi = 0;
  for (let y = 0; y < n; y++) {
    lo = Math.min(lo, left[y]);
    hi = Math.max(hi, right[y]);
  }
  // Grow by about 6 master pixels, so the clip edge sits under the wall, not in the open court.
  const grow = Math.max(1, Math.round(6 * k));
  const rgba = new Uint32Array(pixels.buffer, pixels.byteOffset, n * n);
  rgba.fill(0);
  const black = new Uint32Array(Uint8Array.of(0, 0, 0, 255).buffer)[0];
  // It grows as a cross, so only the span's own row widens.
  const paint = (y: number, l: number, r: number) => {
    if (l >= r) return;
    rgba.fill(black, y * n + Math.max(0, l - grow), y * n + Math.min(n, r + grow));
    for (let j = Math.max(0, y - grow); j <= Math.min(n - 1, y + grow); j++) {
      if (j !== y) rgba.fill(black, j * n + l, j * n + r);
    }
  };
  let seenL = n, seenR = 0;
  for (let y = 0; y < cut; y++) {
    seenL = Math.min(seenL, left[y]);
    seenR = Math.max(seenR, right[y]);
    if (!seenR) paint(y, lo, hi);
    else {
      paint(y, lo, seenL);
      paint(y, left[y], right[y]);
      paint(y, seenR, hi);
    }
  }
  // The whole front half is allowed, so it grows upward as a block.
  rgba.fill(black, Math.max(0, cut - grow) * n);
  return true;
}

/**
 * The city art's footprint relative to the hex centre, in world units, for marks that must keep clear of it (resource
 * medallions, wonder badges): the ground oval's width, from the top of an ordinary town's roofs to the oval's front edge.
 * Spires and towers rise above `top`; marks above that height sit over sky, not over buildings.
 */
export function cityArtFootprint(world: number, drop: number): { x0: number; x1: number; y0: number; y1: number } {
  const k = world / CITY_CANVAS;
  const half = (CITY_GROUND.x1 - CITY_GROUND.x0) / 2 * k;
  return { x0: -half, x1: half, y0: drop - (CITY_GROUND.middle - 190) * k, y1: drop + (CITY_GROUND.bottom - CITY_GROUND.middle) * k };
}

/** A town's footprint (`cityArtFootprint`) as an oval about its hex centre, in world units: what painted neighbours keep clear of. */
export interface TownOval { cy: number; a: number; b: number }
/** The clear ground (world units, about 5 px at z1.1) between a town's footprint and a painting beside it: wall towers and bastions stand a little past the ground oval, and a touching neighbour still reads as crowding (UI review, PR 205). */
export const TOWN_GAP = 5;
export function townOval(world: number, drop: number): TownOval {
  const f = cityArtFootprint(world, drop);
  return { cy: (f.y0 + f.y1) / 2, a: (f.x1 - f.x0) / 2, b: (f.y1 - f.y0) / 2 };
}

/**
 * Where a painting beside a town goes so it keeps clear of the town (a mountain, a wood or ruins on the next hex): `dx, dy`
 * is the painting's centre from the town's hex centre and `ha, hb` the half size of its painted mass at full scale (world
 * units). Left alone when it already clears the oval by `gap`; otherwise it steps straight away from the town by up to
 * `maxPush` and shrinks to no less than `minScale`, taking the least change of the two that clears (each counted against
 * its limit). When nothing within the limits clears, it takes both limits.
 */
export function clearOfTown(dx: number, dy: number, ha: number, hb: number, oval: TownOval, opts: { gap: number; maxPush: number; minScale: number }): { dx: number; dy: number; scale: number } {
  const { gap, maxPush, minScale } = opts;
  const clear = (x: number, y: number, s: number) => (x / (oval.a + ha * s + gap)) ** 2 + ((y - oval.cy) / (oval.b + hb * s + gap)) ** 2 >= 1;
  if (clear(dx, dy, 1)) return { dx, dy, scale: 1 };
  const len = Math.hypot(dx, dy - oval.cy);
  // Straight away from the oval's middle (a painting right on the middle goes down, in front of the town).
  const ux = len > 1e-6 ? dx / len : 0, uy = len > 1e-6 ? (dy - oval.cy) / len : 1;
  let best: { dx: number; dy: number; scale: number } | null = null, cost = Infinity;
  const steps = 10;
  for (let i = 0; i <= steps; i++) {
    const s = 1 - (1 - minScale) * i / steps;
    for (let p = 0; p <= maxPush + 1e-9; p += Math.max(0.5, maxPush / 24)) {
      const x = dx + ux * p, y = dy + uy * p;
      if (!clear(x, y, s)) continue;
      const c = p / Math.max(1e-6, maxPush) + i / steps;
      if (c < cost) { cost = c; best = { dx: x, dy: y, scale: s }; }
      break;
    }
  }
  return best ?? { dx: dx + ux * maxPush, dy: dy + uy * maxPush, scale: minScale };
}
