// The web map's static layers over the land chunks (render.ts `draw`, the part between the terrain cache and the
// units), drawn by the web's own functions onto a transparent canvas for one chunk's camera: the golden source of
// the native overlay painter (crates/render/src/terrain/overlay). Banners are not drawn and nothing keeps clear of
// them (the native map has no banners yet); everything else follows render.ts in its order.
import '../../../app/src/brand/fonts';
import type { PlayerView } from '../../../app/src/types';
import { TerrainCache } from '../../../app/src/map/terrain';
import { terrainSpritesReady } from '../../../app/src/map/terrainVariant';
import { MAP_STYLES } from '../../../app/src/map/style';
import { HEX_SIZE, isFar, centerX, centerY, neighborIndex } from '../../../app/src/map/grid';
import { hexToPixel, neighbors, tileIndex } from '../../../app/src/hex';
import { cityArtCovers } from '../../../app/src/map/render';
import { drawImprovements } from '../../../app/src/map/improvementArt';
import { drawRoads } from '../../../app/src/map/roadArt';
import { drawBehindTowns, drawWonderArt } from '../../../app/src/map/wonderArt';
import { drawLandmarks, landmarkBoxes, landmarksOf, townCover } from '../../../app/src/map/landmarks';
import { drawConstructionSites } from '../../../app/src/map/constructionFx';
import { sitesOf } from '../../../app/src/map/constructionSites';
import { blockedCityDirs, cityRing, cityTier, clearOfTown, placeCity } from '../../../app/src/map/cityArt';
import { mapFeatureImage, RUIN_MASS } from '../../../app/src/map/mapFeatures';
import { computeLabels } from '../../../app/src/map/labels';
import { drawLabel } from '../../../app/src/map/sprites';
import { TOWN_OVAL } from '../../../app/src/map/terrain';
import { TOWN_GAP } from '../../../app/src/map/cityArt';

const LEVELS = [0.3, 0.42, 0.6, 0.85, 1.2, 1.7, 2.4, 3.4, 4.8];
type Pt = { x: number; y: number };
type Rect = { x: number; y: number; w: number; h: number };

let tc: TerrainCache | null = null;
let view: PlayerView | null = null;

async function setView(v: PlayerView) {
  await terrainSpritesReady();
  view = v;
  tc = new TerrainCache(v, MAP_STYLES.atlas, 1);
}

/** The town covers of referenceBannerCovers (render.ts) without the banner blocks. */
function refTownCovers(v: PlayerView, ref: number): Rect[] {
  const hexPx = HEX_SIZE * ref;
  return v.cities.map((c) => {
    const world = hexToPixel(c.pos, HEX_SIZE);
    const tile = tileIndex(c.pos, v.width, v.height);
    const era = Math.max(0, (v.players.find((pl) => pl.id === c.owner)?.era ?? 1) - 1);
    const hasWall = Boolean(cityRing(v, c));
    const p = placeCity(era, cityTier(c.population), hasWall, blockedCityDirs(tile, v.tiles, v.width, v.height), c.id);
    const townAt = { x: (world.x + p.dx) * ref, y: (world.y + p.dy) * ref };
    return townCover(townAt, hexPx, hasWall ? p.ringScale : p.townScale);
  });
}

/**
 * Paint the static layers of chunk (lv, cx, cy) at dpr 1 onto `ctx`, whose canvas is the chunk plus `pad` chunk
 * sides on every side (so the web's own screen-edge culling stays out of the chunk). `layers` picks which.
 */
function paint(ctx: CanvasRenderingContext2D, lv: number, cx: number, cy: number, pad: number, layers: string[]) {
  const v = view!, terrain = tc!;
  const dpr = 1, s = LEVELS[lv], cw = 512 / s;
  const w = 512 * (1 + 2 * pad), h = w;
  const cam = { x: cx * cw + cw / 2, y: cy * cw + cw / 2, zoom: s };
  const z = cam.zoom, hexPx = HEX_SIZE * z;
  const toScreen = (p: Pt) => ({ x: (p.x - cam.x) * z + w / 2, y: (p.y - cam.y) * z + h / 2 });
  const S2 = (hx: { q: number; r: number }) => toScreen(hexToPixel(hx, HEX_SIZE));
  const stamp = (g: CanvasRenderingContext2D, near: (tile: number) => boolean) => terrain.stampTowns(g, cam, w, h, dpr, near);
  const on = (k: string) => layers.includes(k);
  const W = v.width;
  if (on('wonders')) drawWonderArt(ctx, v, cam, w, h, dpr, undefined, false, stamp);
  const townCovers = cityArtCovers(v, toScreen, z, hexPx);
  if (on('improvements')) {
    drawImprovements(ctx, v, cam, w, h, dpr, 'atlas', townCovers);
    const beside = new Set<number>();
    for (const c of v.cities) {
      const tile = tileIndex(c.pos, W, v.height);
      if (tile < 0) continue;
      let has = !!v.tiles[tile]?.improvement;
      for (let e = 0; e < 6 && !has; e++) { const n = neighborIndex(tile, e, W, v.height); if (n >= 0 && v.tiles[n]?.improvement) has = true; }
      if (has) beside.add(tile);
    }
    if (!isFar(hexPx) && beside.size) terrain.stampTowns(ctx, cam, w, h, dpr, (tile) => beside.has(tile) && v.tiles[tile]?.visible === true);
  }
  const sites = [...landmarksOf(v), ...sitesOf(v).filter((x) => !x.walls)];
  const boxes = landmarkBoxes(sites, toScreen, hexPx, refTownCovers(v, 0.9));
  if (on('landmarks')) drawLandmarks(ctx, v, toScreen, hexPx, w, h, dpr, undefined, boxes, stamp);
  if (on('sites')) drawConstructionSites(ctx, v, toScreen, hexPx, w, h, dpr, undefined, boxes);
  if (on('roads')) {
    const paintRoads = (g: CanvasRenderingContext2D) => { g.save(); g.setTransform(dpr, 0, 0, dpr, 0, 0); drawRoads(g, v, S2, hexPx, w, h); g.restore(); };
    if (!isFar(hexPx) && v.cities.length && v.tiles.some((t) => t.road)) {
      const roadTowns = new Set<number>();
      for (const c of v.cities) {
        const ct = tileIndex(c.pos, W, v.height);
        if (ct >= 0 && (v.tiles[ct]?.road || neighbors(c.pos).some((n) => v.tiles[tileIndex(n, W, v.height)]?.road))) roadTowns.add(ct);
      }
      if (roadTowns.size) drawBehindTowns(ctx, w, h, dpr, stamp, (tile) => roadTowns.has(tile), paintRoads);
      else paintRoads(ctx);
    } else paintRoads(ctx);
  }
  if (on('labels')) {
    const S = MAP_STYLES.atlas;
    const lscale = Math.max(0.8, Math.min(1.35, Math.sqrt(z / 0.9)));
    const rank = { sea: 0, range: 1, land: 2 } as const;
    const sorted = [...computeLabels(v)].sort((a, b) => rank[a.kind] - rank[b.kind]);
    const kept: Rect[] = [];
    const clear = (r: Rect, others: readonly Rect[]) => others.every((o) => r.x + r.w + 4 <= o.x || o.x + o.w + 4 <= r.x || r.y + r.h + 2 <= o.y || o.y + o.h + 2 <= r.y);
    ctx.save();
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    for (const l of sorted) {
      const p = toScreen(l);
      const color = l.kind === 'sea' ? S.ink.sea : S.ink.land;
      const rect = drawLabel(ctx, 'atlas', l.kind, l.text, color, p.x, p.y, l.angle, lscale, dpr, false);
      if (!clear(rect, kept)) continue;
      kept.push(rect);
      drawLabel(ctx, 'atlas', l.kind, l.text, color, p.x, p.y, l.angle, lscale, dpr);
    }
    ctx.restore();
  }
  ctx.save();
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  if (on('ruins')) {
    const townTiles = new Set(v.cities.map((c) => tileIndex(c.pos, W, v.height)));
    for (let i = 0; i < v.tiles.length; i++) {
      const t = v.tiles[i];
      if (!t.ruin || !t.explored) continue;
      const rx = centerX(i, W), ry = centerY(i, W);
      const p = toScreen({ x: rx, y: ry });
      const image = mapFeatureImage('ruin', isFar(hexPx), t.visible, hexPx);
      if (!image) continue;
      let r = isFar(hexPx) ? Math.max(4, hexPx * 0.3) : Math.max(9, hexPx * 0.88);
      if (!isFar(hexPx)) {
        const k = hexPx / HEX_SIZE;
        let ox = 0, oy = 0;
        for (let e = 0; e < 6; e++) {
          const j = neighborIndex(i, e, W, v.height);
          if (j < 0 || !v.tiles[j]?.explored || !townTiles.has(j)) continue;
          const half = r / k;
          const dx = rx - centerX(j, W) + ox, dy = ry - centerY(j, W) + oy;
          const out = clearOfTown(dx, dy, half * RUIN_MASS.ha, half * RUIN_MASS.hb, TOWN_OVAL, { gap: TOWN_GAP, maxPush: HEX_SIZE * 0.4, minScale: 0.7 });
          ox += out.dx - dx; oy += out.dy - dy;
          r *= out.scale;
        }
        p.x += ox * k; p.y += oy * k;
      }
      ctx.drawImage(image, p.x - r, p.y - r, r * 2, r * 2);
    }
  }
  if (on('camps')) {
    for (const camp of v.barbarian_camps ?? []) {
      const p = S2(camp.pos);
      const far = isFar(hexPx);
      const image = mapFeatureImage('camp', far, camp.visible, hexPx);
      if (!image) continue;
      const r = far ? Math.max(4, hexPx * 0.3) : Math.max(9, hexPx * 0.88);
      ctx.drawImage(image, p.x - r, p.y - r, r * 2, r * 2);
    }
  }
  ctx.restore();
}

(window as unknown as { golden: unknown }).golden = { setView, paint };
