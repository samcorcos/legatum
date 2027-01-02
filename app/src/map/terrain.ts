// The marks the 3D map draws on and over its land: the grid, borders and washes on the table's page, and the painted
// towns, works and woods that stand in while a model is missing. The flat map paints its own land (plainMap.ts).
import type { CityView, PlayerView, Terrain } from '../types';
import { PLAYER_BORDER_DASH, hexToRgb, rgba } from '../theme';
import { CITY_CANVAS, CITY_GROUND, CITY_WORLD, WALLED_TOWN_SCALE, blockedCityDirs, townOval, cityDrawDrop, drawCityCanvas, cityImage, cityStem, cityTier, isBuildingConstantinopleWalls, placeCity, resolveWallRing, walledTown, markStem, ringEraOf, spriteSize, wallDrawScale, wallImage, type CityTier } from './cityArt';
import { sitesOf } from './constructionSites';
import { unmetSeats } from '../empires';
import { mapBorderColor, mapPlayerColor, type BorderSpec, type MapStyle } from './style';
import { getBorderVariant, type BorderVariant } from './borderVariant';
import { buildForest, drawTree, treesReady, type Forest, type Tree } from './forest';
import { mineLayout, minePiecesReady, type MineSpot } from './minePieces';
import { quarryLayout, quarryPiecesReady } from './quarryPieces';
import { pastureLayout, pasturePiecesReady } from './pasturePieces';
import { saltpetreLayout, saltpetrePiecesReady } from './saltpetrePieces';
import { oilLayout, oilPiecesReady } from './oilPieces';
import { quartzLayout, quartzPiecesReady } from './quartzPieces';
import { bannerShift, millPiecesReady, millSawmill, type MillPiece } from './millPieces';
import { SMALL_REGION, computeRegions, organicKind, type Regions } from './organicTerrain';
import { worldToScreen, type Camera } from './view';
import { CORNERS, HEX_SIZE, K, centerX, centerY, hexPath, isFar, neighborIndex, tilesInRect } from './grid';
import { type Ctx2D } from './noise';

/** Feature art strength under the Settle lens, and a little under the Yields overlay. */
const ART_FADE = 0.38;
const ART_FADE_OVERLAY = 0.72;
/** A country's wash: lighter on its land than a border's own tint, to keep the woods' and hills' own colours, and lighter still on its sea. */
const TABLE_WASH = { land: 0.12, sea: 0.063 };
/** Reference world size for a city master. Detailed towns use their measured per-sprite scale. */
export { CITY_WORLD };
export const CITY_DROP = 18;
/** A town's footprint about its hex centre (world units): the land art and ruins beside a town keep clear of it. */
export const TOWN_OVAL = townOval(CITY_WORLD, cityDrawDrop());
/** Nothing of a town is drawn farther from its hex centre than this (world units): the tallest ring rises under 85, a
 *  city shifts by at most 14, and a far mark drops 18. */
const TOWN_REACH = 128;

const isWater = (t: Terrain | null) => t === 'Ocean' || t === 'Coast';

export interface FrameCam {
  x: number;
  y: number;
  zoom: number;
}

/** What payoff moments hold back from the land (momentFx.ts `MomentHold`): `sig` changes when any of it does. */
export interface TerrainHold {
  towns: ReadonlySet<number>;
  walls: ReadonlySet<number>;
  pop: ReadonlyMap<number, number>;
  era: ReadonlyMap<number, number>;
  owner: ReadonlyMap<number, number | null>;
  sig: string;
}

const NO_HOLD: TerrainHold = { towns: new Set(), walls: new Set(), pop: new Map(), era: new Map(), owner: new Map(), sig: '' };

interface Wall {
  bastion: boolean;
  /** Dedicated Theodosian double-wall ring (Walls of Constantinople). */
  constantinople: boolean;
  /** Which era's ring art to paint (0 Ancient .. 8 Future): one ring per Walls level, level I the Ancient ring. */
  ring: number;
  /** Walls under construction: the painted footings, not the finished ring. */
  building: boolean;
}

const IMP_NONE = 0;
const IMP_PASTURE = 3;
const IMP_LUMBER = 4;
const IMP_MINE = 5;
const IMP_QUARRY = 6;
const IMP_RANCH = 7;
const IMP_DEEP_MINE = 8;
const IMP_DEEP_QUARRY = 9;
const IMP_SALTPETRE = 10;
const IMP_OIL = 11;
const IMP_QUARTZ = 12;

/** Whether the works in loose pieces show at this zoom. The slack keeps them wherever the camera is at the detailed tier (`improvementArt.ts::improvementDetail`). */
export function worksStand(zoom: number): boolean {
  return !isFar((HEX_SIZE * zoom) / 0.97);
}

/** Which work stands on a tile in loose pieces (0 = none). A Farm has none: its fields are part of the 3D land. */
export function improvementGroundCode(t: PlayerView['tiles'][number]): number {
  if (!t.explored || !t.improvement || t.improvement.pillaged) return IMP_NONE;
  switch (t.improvement.kind) {
    case 'Pasture': return t.improvement.upgraded ? IMP_RANCH : IMP_PASTURE;
    case 'LumberMill': return IMP_LUMBER;
    // Mines and Deep Mines on Hills draw into their land (minePieces.ts); off-Hills mines keep the disc.
    case 'Mine': return t.terrain === 'Hills' ? (t.improvement.upgraded ? IMP_DEEP_MINE : IMP_MINE) : IMP_NONE;
    // Quarries and Deep Quarries draw into their land (quarryPieces.ts); each has its own look.
    case 'Quarry': return t.improvement.upgraded ? IMP_DEEP_QUARRY : IMP_QUARRY;
    // Saltpetre Works draws into its land (saltpetrePieces.ts); one look, no Deep variant.
    case 'SaltpetreWorks': return IMP_SALTPETRE;
    // Oil Well draws into its land (oilPieces.ts); one look, no Deep variant.
    case 'OilWell': return IMP_OIL;
    // Quartz Mine draws into its land (quartzPieces.ts); one look, no Deep variant.
    case 'QuartzMine': return IMP_QUARTZ;
    default: return IMP_NONE;
  }
}

export class TableLand {
  readonly w: number;
  readonly h: number;
  private tiles: PlayerView['tiles'] = [];
  /** Woods, hills and ranges, from the explored tiles. */
  private regions: Regions | null = null;
  private forest: Forest | null = null;
  private cityAt = new Map<number, CityView>();
  /** Walled cities, and cities building Walls, by tile: the Swiss Alpine Redoubt has its own trace. */
  private wallAt = new Map<number, Wall>();
  /** Each empire's current era, 0-based (public): a city is painted in its owner's era. */
  private ownerEra = new Map<number, number>();
  /** Empires not met yet: grey dashed borders and plain Walls until contact. */
  private unmet: ReadonlySet<number> = new Set();
  /** Per-tile improvement code (`improvementGroundCode`). */
  private impGround = new Uint8Array();
  /** The tiles that `standWoods` last grew its trees on. */
  private woodsOf?: PlayerView['tiles'];
  /** Multiplier on the woods' and works' art: 1, or `ART_FADE` under a lens that paints its own tint and icons. */
  private artFade = 1;
  private hold: TerrainHold = NO_HOLD;

  constructor(view: PlayerView, readonly style: MapStyle, readonly variant: BorderVariant = getBorderVariant()) {
    this.w = view.width;
    this.h = view.height;
    this.update(view);
  }

  /** The Settle lens fades the terrain art hard so its tints win; the Yields overlay only a little, so woods and hills still read with the icons on. */
  setArtFade(mode: 'none' | 'overlay' | 'lens') {
    this.artFade = mode === 'lens' ? ART_FADE : mode === 'overlay' ? ART_FADE_OVERLAY : 1;
  }

  /** Read what the marks show from a new view. */
  update(view: PlayerView) {
    // `era` is 1-based in the view; a legacy game without eras paints everything Ancient.
    const ownerEra = new Map((view.players ?? []).map((p) => [p.id, Math.max(0, (p.era ?? 1) - 1)] as const));
    const unmet = unmetSeats(view);
    // The Swiss Alpine Redoubt says whose city it is, so before contact it is drawn as ordinary Walls.
    const bastionOf = (id: number) => !unmet.has(id) && view.players.find((p) => p.id === id)?.faction === 'Switzerland';
    const cityAt = new Map<number, CityView>();
    const wallAt = new Map<number, Wall>();
    for (const c of view.cities) {
      const i = tileOf(c.pos.q, c.pos.r, this.w, this.h);
      if (i < 0) continue;
      cityAt.set(i, c);
      if (c.walls) {
        wallAt.set(i, { bastion: bastionOf(c.owner), constantinople: Boolean(c.constantinople_walls), building: false, ring: ringEraOf(c.walls_level ?? 1) });
      }
    }
    for (const site of sitesOf(view)) {
      if (!site.walls || wallAt.has(site.tile)) continue;
      const city = cityAt.get(site.tile);
      const constantinople = Boolean(city && isBuildingConstantinopleWalls(view, city));
      // Walls being built become level I: their footings are the Ancient ring's (or Constantinople's).
      wallAt.set(site.tile, { bastion: bastionOf(site.owner), constantinople, building: true, ring: ringEraOf(1) });
    }
    const kind = (tiles: PlayerView['tiles'], i: number) => (tiles[i].explored ? organicKind(tiles[i].terrain) : null);
    if (!this.regions || view.tiles.some((_, i) => kind(view.tiles, i) !== kind(this.tiles, i))) {
      this.regions = computeRegions(this.w, this.h, (i) => kind(view.tiles, i));
    }
    this.tiles = view.tiles;
    this.impGround = Uint8Array.from(view.tiles, improvementGroundCode);
    this.cityAt = cityAt;
    this.wallAt = wallAt;
    this.ownerEra = ownerEra;
    this.unmet = unmet;
  }

  /**
   * Payoff moments (momentFx.ts) hold back what they are still animating: a town or walls the overlay draws, the size a
   * town had before it grew, a tile's owner before its claim.
   */
  setHold(hold: TerrainHold | null) {
    this.hold = hold ?? NO_HOLD;
  }

  /** A tile's owner as painted: the held owner while a claim waits for its animation. */
  private ownerOf(i: number): number | null {
    return this.hold.owner.has(i) ? this.hold.owner.get(i)! : this.tiles[i].owner;
  }

  /** A mountain tile of an organic range too small for the range wash (a lone peak or a group of up to SMALL_REGION). */
  private loneRock(i: number): boolean {
    const R = this.regions;
    if (!R || this.tiles[i].terrain !== 'Mountains') return false;
    const r = R.id[i];
    return r >= 0 && R.size[r] <= SMALL_REGION;
  }

  /** The flat marks alone, for the 3D table's page: `dpr` device px per screen px. The table has the ground, rivers and fog,
   * whose edge is soft. No line runs along that, nor along the edge of sight: remembered land sits under rolling valley fog. */
  drawMarks(g: CanvasRenderingContext2D, cam: FrameCam, w: number, h: number, dpr: number) {
    const s = dpr * cam.zoom, px = 1 / cam.zoom;
    const x = cam.x - w * px / 2, y = cam.y - h * px / 2;
    const tiles = tilesInRect(x - 84, y - 84, x + w * px + 84, y + h * px + 84, this.w, this.h);
    g.save();
    g.setTransform(s, 0, 0, s, -x * s, -y * s);
    this.drawGrid(g, tiles, px, true);
    // Fainter where the land is only remembered.
    g.globalAlpha = 1 - this.style.fog.alpha;
    this.drawGrid(g, tiles, px, false);
    g.globalAlpha = 1;
    this.drawTerritory(g, tiles, px);
    g.restore();
    // The far marks load ahead, so the first zoom out never shows a seal with no town.
    for (const [i, ci] of this.cityAt) for (const stem of [markStem(cityTier(ci.population)), this.ringStem(i)]) {
      if (stem) for (const size of [64, 128] as const) cityImage(stem, size);
    }
  }

  /** Every shared edge, or with `seen` only those with a side in sight, or only the others. */
  private drawGrid(g: Ctx2D, tiles: number[], px: number, seen?: boolean) {
    const land = new Path2D();
    const water = new Path2D();
    // Organic terrain: an edge touching a wood, hill or range also gets a cased line (a pale casing under an ink hairline), so tiles
    // stay countable inside big woods and ranges where the plain line sinks into the art; open ground keeps the faint line alone.
    const art = new Path2D();
    for (const i of tiles) {
      const t = this.tiles[i];
      if (!t.explored) continue;
      const cx = centerX(i, this.w);
      const cy = centerY(i, this.w);
      for (let e = 0; e < 3; e++) {
        const nb = neighborIndex(i, e, this.w, this.h);
        if (nb < 0 || !this.tiles[nb].explored) continue;
        if (seen !== undefined && (t.visible || this.tiles[nb].visible) !== seen) continue;
        const p = isWater(t.terrain) && isWater(this.tiles[nb].terrain) ? water : land;
        const a = CORNERS[e];
        const b = CORNERS[(e + 1) % 6];
        const x0 = cx + a[0] * HEX_SIZE, y0 = cy + a[1] * HEX_SIZE, x1 = cx + b[0] * HEX_SIZE, y1 = cy + b[1] * HEX_SIZE;
        p.moveTo(x0, y0);
        p.lineTo(x1, y1);
        if (this.regions && this.casedEdge(i, nb)) { art.moveTo(x0, y0); art.lineTo(x1, y1); }
      }
    }
    g.lineWidth = px;
    g.strokeStyle = this.style.gridWater;
    g.stroke(water);
    g.strokeStyle = this.style.grid;
    g.stroke(land);
    if (this.regions) {
      const a = this.style.tableGridArt;
      g.lineCap = 'round';
      g.lineWidth = px * a.casing;
      g.strokeStyle = a.light;
      g.stroke(art);
      g.lineWidth = px * a.core;
      g.strokeStyle = a.dark;
      g.stroke(art);
      g.lineCap = 'butt';
    }
  }

  /** Whether a shared edge gets the cased grid line: it touches a wood, hills or a range, except where a lone peak or small
   * group meets open ground (there the peak stands clear of its edge, and a full cased outline cut it out as a hex sticker). */
  private casedEdge(i: number, j: number): boolean {
    const a = organicKind(this.tiles[i].terrain), b = organicKind(this.tiles[j].terrain);
    if (!a && !b) return false;
    if (a && b) return true;
    return !this.loneRock(a ? i : j);
  }

  /** A standing Lumber Mill drawn into its forest at this level (where the foreground hides its disc). */
  private millWood(tile: number): boolean {
    return this.impGround[tile] === IMP_LUMBER && this.tiles[tile].terrain === 'Forest';
  }

  /** A standing Mine on Hills drawn into its hills at this level (where the foreground hides its disc). */
  private loosePieceLayout(tile: number, shift: number): MineSpot[] | null {
    switch (this.impGround[tile]) {
      case IMP_MINE: return this.tiles[tile].terrain === 'Hills' && minePiecesReady() ? mineLayout(tile, shift, false) : null;
      case IMP_DEEP_MINE: return this.tiles[tile].terrain === 'Hills' && minePiecesReady() ? mineLayout(tile, shift, true) : null;
      case IMP_QUARRY: return quarryPiecesReady() ? quarryLayout(tile, shift, false) : null;
      case IMP_DEEP_QUARRY: return quarryPiecesReady() ? quarryLayout(tile, shift, true) : null;
      case IMP_PASTURE: return pasturePiecesReady(false) ? pastureLayout(tile, shift, false) : null;
      case IMP_RANCH: return pasturePiecesReady(true) ? pastureLayout(tile, shift, true) : null;
      case IMP_SALTPETRE: return saltpetrePiecesReady() ? saltpetreLayout(tile, shift) : null;
      case IMP_OIL: return oilPiecesReady() ? oilLayout(tile, shift) : null;
      case IMP_QUARTZ: return quartzPiecesReady() ? quartzLayout(tile, shift) : null;
      default: return null;
    }
  }

  /**
   * A mill hex just above a city (its NW or NE neighbour) sits beside the city's banner; its sawmill steps
   * sideways, away from the city, so the banner does not cover it (as `improvementLayout` moves a disc).
   */
  private millShift(tile: number): number {
    return bannerShift(tile, this.w, this.h, (j) => this.cityAt.has(j));
  }

  /** The painted woods, each tree standing at its foot on a 3D table that has no trees of its own. */
  standWoods(g: CanvasRenderingContext2D, cam: Camera, w: number, h: number, dpr: number) {
    if (this.woodsOf !== this.tiles) {
      if (!treesReady()) return;
      const terrainAt = (i: number) => this.tiles[i].explored ? this.tiles[i].terrain : null;
      this.forest = buildForest({ w: this.w, h: this.h, terrainAt, isCity: (i) => this.cityAt.has(i) }, this.forest);
      this.woodsOf = this.tiles;
    }
    const { trees, byTile } = this.forest!, far = isFar(HEX_SIZE * cam.zoom), out = 2 * HEX_SIZE * cam.zoom, s = dpr * cam.zoom;
    const spots: { x: number; y: number; tree: Tree }[] = [];
    for (const [i, own] of byTile) {
      const at = worldToScreen(cam, w, h, centerX(i, this.w), centerY(i, this.w));
      if (at.x < -out || at.x > w + out || at.y < -out || at.y > h + out) continue;
      for (const k of own) spots.push({ ...worldToScreen(cam, w, h, trees[k].x, trees[k].y), tree: trees[k] });
    }
    spots.sort((a, b) => a.y - b.y);
    g.save();
    g.imageSmoothingEnabled = true;
    g.imageSmoothingQuality = 'high';
    for (const { x, y, tree } of spots) {
      g.setTransform(s, 0, 0, s, dpr * x - s * tree.x, dpr * y - s * tree.y);
      drawTree(g, tree, s, far, (this.tiles[tree.tile].visible ? 1 : this.style.fog.glyph) * this.artFade);
    }
    g.restore();
  }

  /** The works in loose pieces, each standing at its foot on the 3D table, the nearest last. */
  standWorks(g: CanvasRenderingContext2D, cam: Camera, w: number, h: number, dpr: number, solid?: ReadonlySet<number>) {
    if (!this.regions || !worksStand(cam.zoom)) return;
    const spots: { x: number; y: number; piece: MillPiece; alpha: number }[] = [];
    for (let i = 0; i < this.tiles.length; i++) {
      const t = this.tiles[i];
      if (!t.explored || !t.improvement || solid?.has(i)) continue;
      const cx = centerX(i, this.w), cy = centerY(i, this.w), at = worldToScreen(cam, w, h, cx, cy), far = 2 * HEX_SIZE * cam.zoom;
      if (at.x < -far || at.x > w + far || at.y < -far || at.y > h + far) continue;
      const shift = this.millShift(i), saw = this.millWood(i) && millPiecesReady() ? millSawmill(i) : undefined;
      const layout = saw ? [{ piece: saw, dx: shift, dy: saw.h * 0.4 }] : this.loosePieceLayout(i, shift) ?? [];
      const alpha = (t.visible ? 1 : this.style.fog.glyph) * this.artFade;
      for (const { piece, dx, dy } of layout) spots.push({ ...worldToScreen(cam, w, h, cx + dx, cy + dy), piece, alpha });
    }
    spots.sort((a, b) => a.y - b.y);
    g.save();
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.imageSmoothingEnabled = true;
    g.imageSmoothingQuality = 'high';
    for (const { x, y, piece: p, alpha } of spots) {
      g.globalAlpha = alpha;
      g.drawImage(p.img, x - p.w * cam.zoom / 2, y - p.h * cam.zoom, p.w * cam.zoom, p.h * cam.zoom);
    }
    g.restore();
  }

  /**
   * Stamps the towns `near` accepts onto a screen canvas in CSS pixels (applying `dpr` scaling), opaque: the shape of
   * each town as the land under it shows it (painted, or the far mark), for art drawn later over the land to cut itself away from or sit behind.
   * `remembered`: under the paper wash of land out of sight, on a canvas that holds nothing else there yet.
   */
  stampTowns(g: CanvasRenderingContext2D, cam: Camera, w: number, h: number,
    dpr: number, near: (tile: number) => boolean, remembered = false) {
    const far = isFar(HEX_SIZE * cam.zoom);
    // Include the full canvas even for a displaced, walled metropolis.
    // Leave a further two CSS pixels for backing-store rounding.
    const paintMargin = TOWN_REACH * cam.zoom + 2, stamped: [x: number, y: number][] = [];
    g.save();
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    for (const [i, ci] of this.cityAt) {
      const t = this.tiles[i];
      if (!t?.explored || this.hold.towns.has(i) || !near(i)) continue;
      const { x, y } = worldToScreen(cam, w, h, centerX(i, this.w), centerY(i, this.w));
      if (x < -paintMargin || x > w + paintMargin || y < -paintMargin || y > h + paintMargin) {
        // Do not construct an offscreen wall mask just to stamp roads.
        continue;
      }
      g.save();
      g.translate(x, y);
      g.scale(cam.zoom, cam.zoom);
      this.drawTown(g, i, ci, cam.zoom * dpr, far);
      g.restore();
      if (remembered) stamped.push([x - paintMargin, y - paintMargin]);
    }
    if (stamped.length) {
      const { tint, alpha } = this.style.fog;
      g.beginPath();
      for (const [x, y] of stamped) g.rect(x, y, 2 * paintMargin, 2 * paintMargin);
      g.globalCompositeOperation = 'source-atop';
      g.globalAlpha = alpha;
      g.fillStyle = tint;
      g.fill();
    }
    g.restore();
  }

  /** One town in world units about its hex centre, at `s` device px per world px: the mark zoomed out, else the painted town in its ring. */
  private drawTown(g: Ctx2D | CanvasRenderingContext2D, i: number, ci: CityView, s: number, far: boolean) {
    const era = this.hold.era.get(i) ?? this.ownerEra.get(ci.owner) ?? 0;
    const tier = cityTier(this.hold.pop.get(i) ?? ci.population);
    g.imageSmoothingEnabled = true;
    g.imageSmoothingQuality = 'high';
    const hasWall = this.wallAt.has(i);
    let displayTier = tier;
    let townScale = 1;
    let ringScale = wallDrawScale(1);
    if (!far) {
      const blocked = blockedCityDirs(i, this.tiles, this.w, this.h);
      const p = placeCity(era, tier, hasWall, blocked, ci.id);
      displayTier = p.tier;
      townScale = p.townScale;
      ringScale = p.ringScale;
      if (p.dx !== 0 || p.dy !== 0) g.translate(p.dx, p.dy);
    }
    const stem = far ? markStem(tier) : cityStem(era, displayTier, ci.id);
    const rstem = this.ringStem(i, far ? undefined : displayTier);
    const drop = far ? CITY_DROP : cityDrawDrop();
    const size = spriteSize(CITY_WORLD * s * (far ? 1 : Math.max(townScale, ringScale)));
    const img = stem ? cityImage(stem, size) : null;
    const ring = rstem ? (far ? cityImage(rstem, size) : wallImage(rstem, size)) : null;
    if (far || !rstem) {
      if (img) this.drawSprite(g, img, 'all', townScale, drop);
      if (ring) this.drawSprite(g, ring);
      return;
    }
    // The town stands inside its ring: the far wall behind it, the near wall in front (never a ring painted across the houses).
    if (ring) this.drawSprite(g, ring, 'back', ringScale, drop);
    // Clipped to the ring's court, so no house stands on a rampart; until the ring loads, just the scaled town.
    const fitted = img && ring ? walledTown(img, ring) : null;
    if (fitted) this.drawSprite(g, fitted, 'all', ringScale, drop);
    else if (img) this.drawSprite(g, img, 'all', ringScale * WALLED_TOWN_SCALE, drop);
    if (ring) this.drawSprite(g, ring, 'front', ringScale, drop);
  }

  /**
   * The wall ring a town shows: finished Walls drawn by their level (`ringEraOf`) or dedicated special ring (`constantinople-walls`),
   * else the footings of Walls being built (also while a finishing moment holds the finished ring back), else none.
   */
  ringStem(i: number, tierOverride?: CityTier): string | null {
    const wall = this.wallAt.get(i);
    if (!wall) return null;
    const population = this.hold.pop.get(i) ?? this.cityAt.get(i)?.population;
    const tier = tierOverride ?? (population === undefined ? undefined : cityTier(population));
    return resolveWallRing(wall.ring, wall.bastion, wall.constantinople, wall.building || this.hold.walls.has(i), tier);
  }

  /**
   * One city-art canvas, its ground oval centred on the hex (a little low, so tall roofs rise into the hex's top half),
   * drawn at `scale` about the oval's centre, whole or as a wall ring's `back` or `front` part (`drawCityCanvas`).
   */
  private drawSprite(g: Ctx2D | CanvasRenderingContext2D, img: HTMLImageElement | HTMLCanvasElement, part: 'all' | 'back' | 'front' = 'all', scale = 1, drop = CITY_DROP) {
    const k = CITY_WORLD / CITY_CANVAS;
    const size = CITY_WORLD * scale;
    const x = -(CITY_GROUND.x0 + CITY_GROUND.x1) / 2 * k * scale, y = -CITY_GROUND.middle * k * scale + drop;
    drawCityCanvas(g, img, x, y, size, part);
  }

  private drawTerritory(g: Ctx2D, tiles: number[], px: number) {
    if (this.variant !== 'current') {
      return this.drawBoldTerritory(g, tiles, this.style.borders[this.variant], px);
    }
    const S = this.style;
    const owners = new Map<number, number[]>();
    for (const i of tiles) {
      const t = this.tiles[i];
      const own = this.ownerOf(i);
      if (!t.explored || own === null) continue;
      const l = owners.get(own);
      if (l) l.push(i);
      else owners.set(own, [i]);
    }
    if (!owners.size) return;
    for (const [owner, idx] of owners) {
      const col = mapPlayerColor(owner);
      const area = new Path2D();
      for (const i of idx) hexPath(area, centerX(i, this.w), centerY(i, this.w), HEX_SIZE + 0.4 * K);
      g.fillStyle = rgba(col, S.border.tint);
      g.fill(area);
      const edge = new Path2D();
      const inside = (i: number) => this.tiles[i].explored && this.ownerOf(i) === owner;
      for (const i of idx) {
        const cx = centerX(i, this.w);
        const cy = centerY(i, this.w);
        for (let e = 0; e < 6; e++) {
          const nb = neighborIndex(i, e, this.w, this.h);
          if (nb >= 0 && inside(nb)) continue;
          const a = CORNERS[e];
          const b = CORNERS[(e + 1) % 6];
          edge.moveTo(cx + a[0] * HEX_SIZE, cy + a[1] * HEX_SIZE);
          edge.lineTo(cx + b[0] * HEX_SIZE, cy + b[1] * HEX_SIZE);
        }
      }
      const band = S.border.band * K * 2;
      g.save();
      g.clip(area);
      g.lineCap = 'round';
      g.lineJoin = 'round';
      g.globalAlpha = S.border.bandAlpha;
      g.strokeStyle = col;
      g.lineWidth = band;
      g.stroke(edge);
      g.globalAlpha = 1;
      g.lineCap = 'round';
      g.lineJoin = 'round';
      g.strokeStyle = col;
      g.lineWidth = Math.max(S.border.width * K * 2, 2.2 * px);
      g.setLineDash(PLAYER_BORDER_DASH[owner % PLAYER_BORDER_DASH.length].map((n) => n * K));
      g.stroke(edge);
      g.restore();
    }
  }

  /**
   * The bold border looks. Each empire paints its tint, an inner band and its lines clipped to its
   * own tiles, so on a shared boundary the two empires' lines sit side by side (ink against ink)
   * and never overpaint each other.
   */
  private drawBoldTerritory(g: Ctx2D, tiles: number[], spec: BorderSpec, px: number) {
    const S = this.style;
    const owners = new Map<number, number[]>();
    for (const i of tiles) {
      const t = this.tiles[i];
      const own = this.ownerOf(i);
      if (!t.explored || own === null) continue;
      const l = owners.get(own);
      if (l) l.push(i);
      else owners.set(own, [i]);
    }
    const floor = (world: number, minPx: number) => (world > 0 ? Math.max(world, minPx * px) : 0);
    const ink = rgba(S.tone.ink, spec.inkAlpha);
    for (const [owner, idx] of owners) {
      // Grey alone reads as Germany's steel, so an empire not met yet has a dashed line, like its "?" disc.
      const dashed = this.unmet.has(owner);
      const col = mapBorderColor(owner);
      const area = new Path2D();
      for (const i of idx) hexPath(area, centerX(i, this.w), centerY(i, this.w), HEX_SIZE + 0.4 * K);
      // On the 3D table the sea shows depth by how light the water is, so a full wash would make a country's shallows look deep.
      const wash = new Path2D();
      const sea = new Path2D();
      let wet = false;
      for (const i of idx) {
        const water = isWater(this.tiles[i].terrain);
        hexPath(water ? sea : wash, centerX(i, this.w), centerY(i, this.w), HEX_SIZE + 0.4 * K);
        wet ||= water;
      }
      if (wet) {
        g.fillStyle = rgba(col, TABLE_WASH.sea);
        g.fill(sea);
      }
      g.fillStyle = rgba(col, TABLE_WASH.land);
      g.fill(wash);
      const free = new Path2D();
      const shared = new Path2D();
      const all = new Path2D();
      for (const i of idx) {
        const cx = centerX(i, this.w);
        const cy = centerY(i, this.w);
        for (let e = 0; e < 6; e++) {
          const nb = neighborIndex(i, e, this.w, this.h);
          const other = nb >= 0 ? this.tiles[nb] : null;
          if (other && other.explored && this.ownerOf(nb) === owner) continue;
          const a = CORNERS[e];
          const b = CORNERS[(e + 1) % 6];
          const meets = !!other && other.explored && this.ownerOf(nb) !== null;
          for (const path of [all, meets ? shared : free]) {
            path.moveTo(cx + a[0] * HEX_SIZE, cy + a[1] * HEX_SIZE);
            path.lineTo(cx + b[0] * HEX_SIZE, cy + b[1] * HEX_SIZE);
          }
        }
      }
      g.save();
      g.clip(area);
      g.lineCap = 'round';
      g.lineJoin = 'round';
      // The inner band: a stack of strokes, each narrower than the last, fading from the boundary inward.
      const depth = floor(spec.band, spec.bandMin);
      const steps = 6;
      g.strokeStyle = col;
      g.globalAlpha = spec.bandAlpha / steps;
      for (let k = 0; k < steps; k++) {
        g.lineWidth = 2 * depth * (1 - k / steps);
        g.stroke(all);
      }
      g.globalAlpha = 1;
      const outerCol = spec.outer > 0 ? mixHex(col, S.tone.vellum, spec.outerMix) : col;
      for (const [path, mul] of [[free, 1], [shared, spec.shared]] as const) {
        const inkW = floor(spec.ink, spec.inkMin) * mul;
        const outerW = floor(spec.outer, spec.outerMin);
        const lineW = floor(spec.line, spec.lineMin);
        g.strokeStyle = col;
        g.lineWidth = 2 * (inkW + outerW + lineW);
        if (dashed) { g.lineCap = 'butt'; g.setLineDash(UNMET_DASH); g.lineDashOffset = UNMET_DASH[0] / 2; }
        g.stroke(path);
        if (dashed) { g.lineCap = 'round'; g.setLineDash([]); }
        if (outerW) {
          g.strokeStyle = outerCol;
          g.lineWidth = 2 * (inkW + outerW);
          g.stroke(path);
        }
        if (inkW) {
          g.strokeStyle = ink;
          g.lineWidth = 2 * inkW;
          g.stroke(path);
        }
      }
      g.restore();
    }
  }
}

function mixHex(a: string, b: string, t: number): string {
  const [ar, ag, ab] = hexToRgb(a);
  const [br, bg, bb] = hexToRgb(b);
  const h = (x: number, y: number) => Math.round(x * (1 - t) + y * t).toString(16).padStart(2, '0');
  return `#${h(ar, br)}${h(ag, bg)}${h(ab, bb)}`;
}

function tileOf(q: number, r: number, w: number, h: number): number {
  const c = q + (r - (r & 1)) / 2;
  if (c < 0 || r < 0 || c >= w || r >= h) return -1;
  return r * w + c;
}

/** The border dash of an empire not met yet, in world units: two periods to a hex edge, so dashes join at every corner. */
const UNMET_DASH = [HEX_SIZE / 4, HEX_SIZE / 4];

