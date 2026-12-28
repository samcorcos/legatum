// The painterly map: everything that only changes when a turn resolves (terrain, coast, relief,
// glyphs, towns, fog, territory, the unexplored veil) is rendered into 512 px chunks per zoom
// level and cached. A frame just blits the chunks under the camera, so pan and zoom stay at
// display rate; a new turn re-renders only the chunks near tiles that changed.
//
// Layer order follows tools/design/directions.md ("Map rendering"): deep water and mottle,
// blurred shallows, coastline and offshore wave lines, blended land color, hillshade, texture,
// grid, glyphs, towns, fog, territory, fog hatch, unexplored veil, known edge.
import type { CityView, PlayerView, Terrain } from '../types';
import { PLAYER_BORDER_DASH, hexToRgb, rgba } from '../theme';
import { CITY_CANVAS, CITY_ERAS, CITY_GROUND, CITY_WORLD, WALLED_TOWN_SCALE, blockedCityDirs, townOval, cityArtArrivals, cityDrawDrop, drawCityCanvas, cityArtEpoch, cityImage, cityStem, cityTier, isBuildingConstantinopleWalls, placeCity, resolveWallRing, walledTown, markStem, ringEraOf, spriteSize, traceCityArt, wallDrawScale, wallImage, type CityTier } from './cityArt';
import { sitesOf } from './constructionSites';
import { unmetSeats } from '../empires';
import { mapBorderColor, mapPlayerColor, type BorderSpec, type MapStyle } from './style';
import { getBorderVariant, type BorderVariant } from './borderVariant';
import { MAX_CACHED_LEVELS, MAX_CHUNKS, cacheLimit, evictionPlan, fallbackLevels, showLanded, shownLevel, stageFits, gestureLevel, affectedChunkKeys } from './chunkCache';
import { getTerrainVariant, isOrganic } from './terrainVariant';
import { drawGroundFeature, groundTexture, GROUND_KINDS, improvementGroundTexture, requestTerrainTexture, terrainArtSettlements, terrainArtEpoch, terrainTextureKey, terrainTexturePending, waterTexture, type GroundKind, type GroundTextureKind, type ImprovementGroundKind } from './groundTerrain';
import { buildForest, drawTree, rockTexture, treesReady, type Forest, type Tree } from './forest';
import { mineLayout, minePiecesReady, type MineSpot } from './minePieces';
import { quarryLayout, quarryPiecesReady } from './quarryPieces';
import { pastureLayout, pasturePiecesReady } from './pasturePieces';
import { saltpetreLayout, saltpetrePiecesReady } from './saltpetrePieces';
import { oilLayout, oilPiecesReady } from './oilPieces';
import { quartzLayout, quartzPiecesReady } from './quartzPieces';
import { bannerShift, millLogs, millPiecesReady, millSawmill, millTreePick, millTreeRole, type MillPiece } from './millPieces';
import { encodeTerrain, reliefEpoch, reliefPending, requestRelief, takeRelief } from './reliefJobs';
import { RELIEF_SCALE, ROCK_DETAIL_TEXELS, highlands, reliefSig, rockDetailTile, type ReliefPatch } from './relief';
import { ORGANIC_REACH, SMALL_REGION, computeRegions, organicKind, organicSig, type Regions } from './organicTerrain';
import { COAST_GRID, COAST_LEVEL, COAST_MARGIN, COAST_SHIFT, COAST_SIGMA, landValue } from './shoreField';
import { worldToScreen, type Camera } from './view';
import { buildRiverNetwork, changedRiverRects, drawRivers, type RiverNetwork } from './riverArt';
import {
  CORNERS,
  HEX_SIZE,
  HEX_W,
  K,
  ROW_H,
  centerX,
  centerY,
  hexPath,
  isFar,
  nearestTile,
  neighborIndex,
  tilesInRect,
} from './grid';
import {
  type AnyCanvas,
  type Ctx2D,
  blurCanvas,
  coastGrid,
  updateCoastField,
  canvasFilterSupported,
  ctx2d,
  displacementTiles,
  grainCanvas,
  makeCanvas,
  mottleCanvas,
  probit,
  rnd,
  sampleTile,
} from './noise';

const CHUNK = 512;
/** Device pixels per world pixel for each cached level (about sqrt(2) apart). */
export const LEVELS = [0.3, 0.42, 0.6, 0.85, 1.2, 1.7, 2.4, 3.4, 4.8];
const OVERVIEW = 0;
/**
 * The stand-in layer: the whole map at the overview's scale (0.3 device px per world px), kept for good
 * and drawn under the current level while its chunks fill in, so a view is never blank. It is drawn as if
 * seen at `STANDIN_ZOOM` (a typical working zoom), because strokes floored at CSS pixels (borders, grid,
 * coast) are sized for the zoom a chunk is drawn for: the old level-0 overview, drawn for a zoom of 0.15,
 * had borders 5-10x too fat once stretched over a normal view.
 */
const STANDIN = LEVELS.length;
const STANDIN_ZOOM = 0.62;
/**
 * While the camera's zoom is changing, the level in use stays put (its chunks scaled by at most this much
 * either way) until the zoom has rested for `ZOOM_HOLD_MS`. Switching level on every crossing of a 1.4x step
 * needs a whole new set of chunks, drawn a stage a frame, so a pinch or wheel zoom showed patches of
 * stand-in (soft, wrong coast) the whole time it ran (playtest 8.9.3).
 */
/** Frames before a chunk that failed to draw is tried again. */
const RETRY_FRAMES = 20;
/** Deferred soft-layer rebuild cadence and cap when allocation transiently fails during recovery. */
const SOFT_RETRY_INTERVAL = 4;
const MAX_SOFT_RETRIES = 4;
const HOLD_SCALE_MAX = 2;
const HOLD_SCALE_MIN = 0.55;
const ZOOM_HOLD_MS = 250;
// WKWebView defers canvas commands past the next scratch-canvas reuse. Chromium's chunk draws
// finish in order without a readback; forcing one there stalls software rasterization.
const flushDeferredChunkDraws = typeof navigator !== 'undefined'
  && /AppleWebKit\//.test(navigator.userAgent)
  && !/(?:Chrome|Chromium|CriOS|Edg|OPR)\//.test(navigator.userAgent);
/**
 * Every how many chunk renders one is read back to see that the platform gave it a backing store. The readback waits
 * for the GPU (about 3 ms on a fast Mac, a third of chunk rendering time during a zoom), and the blank chunks it
 * guards against were WebKit's, so other engines are sampled a quarter as often.
 */
const BLANK_CHECK_EVERY = flushDeferredChunkDraws ? 6 : 24;
/** Lower base chunk ceiling on WebKit where Safari enforces a strict process-wide 2D canvas memory cap. */
const CACHE_BASE_CHUNKS = flushDeferredChunkDraws ? 64 : MAX_CHUNKS;
/** Device px per world px of a cached level, or of the stand-in. */
const scaleOf = (lv: number) => (lv === STANDIN ? LEVELS[OVERVIEW] : LEVELS[lv]);
/** Time a frame may spend rendering chunks while some visible chunk has never been drawn (the veil would show through). */
const FILL_BUDGET_MS = 40;
/** A chunk stage this slow means canvases are drawn on the CPU (a stage is 1 to 2 ms with a graphics card). */
const SLOW_STAGE_MS = 5;
/** On such a machine a redraw of the whole map costs as much as half a chunk, so chunks painted between frames are shown at most this often. */
const LAND_BATCH_MS = 200;
/** Feature art strength under the Settle lens, and a little under the Yields overlay (the biome colour stays; the trees, peaks and region wash recede). */
const ART_FADE = 0.38;
const ART_FADE_OVERLAY = 0.72;
/** A country's wash on the 3D table: on its land, lighter than on the painted map to keep the woods' and hills' own colours, and on its sea. */
const TABLE_WASH = { land: 0.12, sea: 0.063 };
const G = COAST_GRID;
/** Soft layer scales (canvas px per world px). */
const SC_COLOR = 0.5;
const SC_SOFT = 0.25;
const MARGIN = COAST_MARGIN;
/** Padding (device px) around the band/veil scratch so blurs don't fade at chunk seams. */
const PAD = 72;
/** Reference world size for a city master. Detailed towns use their measured per-sprite scale. */
export { CITY_WORLD };
export const CITY_DROP = 18;
/** A town's footprint about its hex centre (world units): the land art and ruins beside a town keep clear of it. */
export const TOWN_OVAL = townOval(CITY_WORLD, cityDrawDrop());
/** Nothing of a town is drawn farther from its hex centre than this (world units): the tallest ring rises under 85, a
 *  city shifts by at most 14, and a far mark drops 18. */
const TOWN_REACH = 128;

const TERRAIN_IDX: Record<Terrain, number> = {
  Ocean: 1,
  Coast: 2,
  Grassland: 3,
  Plains: 4,
  Forest: 5,
  Hills: 6,
  Desert: 7,
  Tundra: 8,
  Mountains: 9,
};
const isWater = (t: Terrain | null) => t === 'Ocean' || t === 'Coast';
/** Organic underlay under a range: a cool stone grey, so a massif reads as rock rather than a brown shadow. */
const ROCK = '#a39c8c';

/** A chunk waiting to be painted, in the order the last draw wants it. */
interface Queued {
  key: string;
  lv: number;
  cx: number;
  cy: number;
  /** In the ring round the view, painted ahead of need: started only while the frame has time to spare. */
  ring: boolean;
}

/** The chunk being painted, a stage at a time, on a canvas the cache does not show until it is whole. */
interface Job extends Queued {
  canvas: AnyCanvas;
  steps: Generator<void, void, void>;
  out: { awaits: Set<string> | null };
  artEpoch: number;
  terrainEpoch: number;
}

interface Chunk {
  canvas: AnyCanvas;
  level: number;
  cx: number;
  cy: number;
  stale: boolean;
  used: number;
  /** The town (or wall) sprites this chunk drew without because they were still decoding; it repaints when the last of them arrives, and no other chunk does. */
  awaits: Set<string> | null;
  /** Stale because art arrived (counted in `artRenders` when it repaints). */
  byArt: boolean;
}

interface Soft {
  canvas: AnyCanvas;
  scale: number;
  ox: number;
  oy: number;
}

export interface FrameCam {
  x: number;
  y: number;
  zoom: number;
}

function jitter(c: string, j: number): string {
  const [r, g, b] = hexToRgb(c);
  const f = (v: number) => Math.round(j > 0 ? v + (255 - v) * j : v * (1 + j));
  return `rgb(${f(r)},${f(g)},${f(b)})`;
}

let dispReach = -1;
/** How far from 0.5 the two displacement noise tiles ever get (a bilinear sample stays inside the texels' range). */
function displacementReach(dx: { data: ArrayLike<number> }, dy: { data: ArrayLike<number> }): number {
  if (dispReach < 0) {
    let far = 0;
    for (const t of [dx, dy]) for (let i = 0; i < t.data.length; i++) far = Math.max(far, Math.abs(t.data[i] - 0.5));
    dispReach = far;
  }
  return dispReach;
}

/**
 * The field value past which the coast formula is settled: with `above`, the smallest value whose signed distance
 * `ds` (increasing in the value) is at least `target`; otherwise the largest whose distance is at most `target`.
 * Returns a value no field cell reaches (2 or -1) when the distance never gets there.
 */
export function coastBound(ds: (a: number) => number, target: number, above: boolean): number {
  if (above ? ds(1) < target : ds(0) > target) return above ? 2 : -1;
  let lo = 0;
  let hi = 1;
  for (let i = 0; i < 40; i++) {
    const mid = (lo + hi) / 2;
    if (above ? ds(mid) >= target : ds(mid) > target) hi = mid;
    else lo = mid;
  }
  return above ? hi : lo;
}

/** A city's era in the tile signature (era + 1 << 21, four bits): every era of city art has its own value, so a city repaints when its owner enters a new era. */
export const cityEraSig = (era: number) => (Math.min(CITY_ERAS.length - 1, Math.max(0, era)) + 1) << 21;

/**
 * Whether a tile's signature change (TerrainCache.update) touches what the blurred land fields are built from: the
 * tile being explored, its terrain, a city standing on it (organic features keep clear of cities) or its organic
 * region. Sight, owners, population, walls and eras repaint chunks but leave the fields as they are; in a late game
 * sight changes on hundreds of tiles every turn, and rebuilding the whole map's fields for it was the slowest map
 * frame of each turn.
 */
export function landChanged(before: number, after: number): boolean {
  const LAND = 1 | (0xf << 2) | (0x7f << 25);
  const city = (s: number) => ((s >>> 11) & 0x3f) !== 0;
  return ((before ^ after) & LAND) !== 0 || city(before) !== city(after);
}

/** What payoff moments hold back from the cache (momentFx.ts `MomentHold`): `sig` changes when any of it does. */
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
const IMP_FARM = 1;
const IMP_IRRIGATED = 2;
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

const IMP_GROUND_LAYERS: readonly [readonly number[], ImprovementGroundKind][] = [
  [[IMP_FARM], 'farm'],
  [[IMP_IRRIGATED], 'irrigated-farm'],
  [[IMP_PASTURE, IMP_RANCH], 'pasture'],
];

/**
 * How strongly each painted improvement ground shows. Farms have no painted disc on top
 * (`improvementArt.ts`), so their fields carry the whole read: a fuller, nearly opaque core
 * that still feathers into the open land and merges across neighbouring farm hexes.
 * Pastures and Ranches keep this quieter meadow wash beneath their loose fence/detail pieces (`pasturePieces.ts`).
 */
export function improvementGroundLook(kind: ImprovementGroundKind): { reach: number; inner: number; mid: number; alpha: number; edge: boolean } {
  return kind === 'pasture'
    ? { reach: 1.15, inner: 0.56, mid: 0.58, alpha: 0.86, edge: false }
    : { reach: 1.2, inner: 0.68, mid: 0.8, alpha: 0.96, edge: true };
}

/** `levelFor` picks a level once it reaches 97% of the camera zoom, so a level can be drawn at up to 1/0.97 of its own zoom. */
export const LEVEL_SLACK = 0.97;

/**
 * Whether a chunk level bakes the improvement fields. It counts the level-selection slack, so whenever the
 * camera is at the detailed tier (`improvementArt.ts::improvementDetail`, where a standing Farm draws no disc)
 * the level in view has its fields: a Farm is never left with no mark at any zoom.
 */
export function bakesFields(levelZoom: number): boolean {
  return !isFar((HEX_SIZE * levelZoom) / LEVEL_SLACK);
}

/** Stepped erase over a non-farm neighbour (hex radius fraction, alpha), outermost first: about half strength on the shared edge, gone by 0.94. */
export const FIELD_EDGE_FEATHER: readonly [number, number][] = [[1.05, 0.25], [1.0, 0.35], [0.97, 0.45], [0.94, 1]];

/** Compact per-tile improvement ground code baked into TerrainCache chunks (0 = none). */
export function improvementGroundCode(t: PlayerView['tiles'][number]): number {
  if (!t.explored || !t.improvement || t.improvement.pillaged) return IMP_NONE;
  switch (t.improvement.kind) {
    case 'Farm': return t.improvement.upgraded ? IMP_IRRIGATED : IMP_FARM;
    case 'Pasture': return t.improvement.upgraded ? IMP_RANCH : IMP_PASTURE;
    case 'LumberMill': return IMP_LUMBER;
    // Mines and Deep Mines on Hills draw into their land (minePieces.ts); off-Hills mines keep the disc.
    case 'Mine': return t.terrain === 'Hills' ? (t.improvement.upgraded ? IMP_DEEP_MINE : IMP_MINE) : IMP_NONE;
    // Quarries and Deep Quarries draw into their land (quarryPieces.ts); distinct codes invalidate chunks on upgrade.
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

export class TerrainCache {
  readonly w: number;
  readonly h: number;
  readonly style: MapStyle;
  readonly dpr: number;
  private rivers: RiverNetwork | null = null;
  private tiles: PlayerView['tiles'] = [];
  /** Organic modifier: regions from explored tiles. */
  private organic = isOrganic();
  private regions: Regions | null = null;
  /** Shaded relief of each explored highland (relief.ts), keyed by its signature so an unchanged range is not rebuilt. */
  private relief = new Map<string, { patch: ReliefPatch; canvas: AnyCanvas; rock: AnyCanvas }>();
  private rockDetail: AnyCanvas | null = null;
  private forest: Forest | null = null;
  private reliefWant = new Map<string, number[]>();
  private seenReliefEpoch = -1;
  private sig: Int32Array;
  private cityAt = new Map<number, CityView>();
  /** Walled cities, and cities building Walls, by tile: the Swiss Alpine Redoubt has its own trace. */
  private wallAt = new Map<number, Wall>();
  /** Each empire's current era, 0-based (public): a city is painted in its owner's era. */
  private ownerEra = new Map<number, number>();
  /** Empires not met yet: grey dashed borders and plain Walls until contact. */
  private unmet: ReadonlySet<number> = new Set();
  /** Per-tile improvement ground code (0=none, 1=farm, 2=irrigated-farm, 3=pasture, 4=lumber-mill) baked into chunks. */
  private impGround: Uint8Array;
  /** The tiles that `standWoods` last grew its trees on. */
  private woodsOf?: PlayerView['tiles'];
  private artEpoch = 0;
  private terrainEpoch = terrainArtEpoch();
  private chunks = new Map<string, Chunk>();
  /** Multiplier on the forest, hill and mountain art (sprites and region wash): 1, or `ART_FADE` under a lens that paints its own tint and icons. */
  private artFade = 1;
  private frame = 0;
  /** The zoom (CSS px per world px) the chunk being rendered is drawn for; set by `renderChunk`. */
  private chunkZoom = 1;
  /** The levels standing in under the last frame's missing chunks, the topmost last. */
  private under: readonly number[] = [];
  private lastZoom = NaN;
  /** Which way the zoom last changed. */
  private zoomingIn = false;
  /** Whether the last `draw` drew another level than the one before it: a clipped frame that did has drawn it in its boxes only. */
  relevelled = false;
  /** Chunks that failed to draw (frame of the last failure per key) and how many times; retried after `RETRY_FRAMES`. */
  private failedAt = new Map<string, number>();
  private failures = 0;
  private auditAll = false;
  private probeCursor = 0;
  private softRebuildPending = false;
  private softRetryAt = 0;
  private softRetries = 0;
  private readonly onChunkRestored = () => { this.auditAll = true; };
  private zoomChangedAt = -Infinity;
  private curLevel = -1;
  // Coastline field.
  private fx0: number;
  private fy0: number;
  private fw: number;
  private fh: number;
  private coastSamples: ReturnType<typeof coastGrid>;
  private field: Float32Array;
  private edgeSum: Int32Array;
  private coastLand: Uint8Array | null = null;
  private soft: { color: Soft; relief: Soft; shallow: Soft; shallowMask: Soft | null; under: Soft | null; ground: Map<GroundTextureKind, Soft>; groundExtent: Soft } | null = null;
  // Scratch canvases reused by every chunk.
  private scratch: { land: AnyCanvas; ground: AnyCanvas; rock: AnyCanvas; mask: AnyCanvas; lines: AnyCanvas; band: AnyCanvas } | null = null;
  private patterns = new Map<string, CanvasPattern | null>();
  readonly bounds: { minX: number; minY: number; maxX: number; maxY: number };
  /** Milliseconds spent rendering chunks in the last frame (for the perf hook). */
  lastWorkMs = 0;
  /** Chunks rendered since this cache was built (the perf and regression hook). */
  private renders = 0;
  /** The chunk in the middle of being painted (see `advance`), and the chunks the last draw still wants, in order. */
  private job: Job | null = null;
  private queue: Queued[] = [];
  /** Whether the last draw's chunks may use the longer fill budget (a visible chunk or a stand-in was missing). */
  private filling = false;
  /** Whether the next draw is the first of a new view. */
  private landing = false;
  /** The slowest recent stage of a chunk, in ms: what one more stage is expected to cost on this machine. */
  private stageMs = 0;
  /** A canvas left over when a repainted chunk swapped in its new one, kept for the next repaint. */
  private spare: AnyCanvas | null = null;
  private probe: AnyCanvas | null = null;
  /** Whether `step` ran since the last draw: the caller paints between frames, so a draw need not force a stage. */
  private stepped = false;
  /** How long that `step` painted for: the draw that follows it in the same frame has that much less of the budget. */
  private stepMs = 0;
  /** When a draw is needed whatever `step` does (a zoom gesture coming to rest), as a `performance.now()` time. */
  private wakeAt = Infinity;
  /** Chunks that landed in `step` since the last draw, and when that draw was. */
  private unshown = 0;
  private drawnAt = 0;
  /** Chunks the last `draw` call showed for the first time. */
  landed = 0;
  /** After the last draw: cached chunks, renders so far, visible chunks still missing or stale, how many are visible, and how many visible chunks show only the soft stand-in layer; also the pinned set and the limit it sets, stale and evicted chunks, art arrivals (`epochs`) and the repaints they caused (`artRenders`). */
  lastStats = { chunks: 0, renders: 0, missing: 0, visible: 0, exposed: 0, level: -1, wanted: -1, failures: 0, pinned: 0, limit: 0, stale: 0, evictions: 0, workMs: 0, epochs: 0, artRenders: 0 };
  private evictions = 0;
  private epochs = 0;
  private artRenders = 0;

  /** Which border look this cache draws (dev switch; see borderVariant.ts). */
  readonly variant: BorderVariant;

  constructor(view: PlayerView, style: MapStyle, dpr: number, variant: BorderVariant = getBorderVariant(), private readonly marksOnly = false, private readonly reliefScale = RELIEF_SCALE) {
    this.variant = variant;
    this.w = view.width;
    this.h = view.height;
    this.style = style;
    this.dpr = dpr;
    this.sig = new Int32Array(this.w * this.h).fill(-1);
    this.impGround = new Uint8Array(this.w * this.h);
    this.bounds = {
      minX: -HEX_W / 2,
      minY: -HEX_SIZE,
      maxX: HEX_W * (this.w - 0.5) + HEX_W / 2,
      maxY: ROW_H * (this.h - 1) + HEX_SIZE,
    };
    this.fx0 = this.bounds.minX - MARGIN;
    this.fy0 = this.bounds.minY - MARGIN;
    this.fw = Math.ceil((this.bounds.maxX - this.bounds.minX + 2 * MARGIN) / G) + 1;
    this.fh = Math.ceil((this.bounds.maxY - this.bounds.minY + 2 * MARGIN) / G) + 1;
    // The GPU surface only needs the tile and town indexes. It never builds
    // the painted map's sampling grid, relief fields or chunk backing stores.
    if (marksOnly) {
      this.coastSamples = coastGrid(0, 0, 0, () => 0);
      this.field = new Float32Array();
      this.edgeSum = new Int32Array();
      this.update(view);
      return;
    }
    this.coastSamples = coastGrid(this.fw, this.fh, this.w * this.h,
      (x, y) => nearestTile(this.fx0 + x * G, this.fy0 + y * G, this.w, this.h));
    this.field = new Float32Array(this.fw * this.fh);
    this.edgeSum = new Int32Array((this.fw + 1) * (this.fh + 1));
    this.update(view);
  }

  // ---------------------------------------------------------------- per-turn update

  /** The Settle lens fades the terrain art hard so its tints win; the Yields overlay only a little, so woods and hills still read with the icons on. The chunks repaint in place, so nothing flashes. */
  setArtFade(mode: 'none' | 'overlay' | 'lens') {
    const v = mode === 'lens' ? ART_FADE : mode === 'overlay' ? ART_FADE_OVERLAY : 1;
    if (v === this.artFade) return;
    this.artFade = v;
    this.cancelJob();
    for (const ch of this.chunks.values()) ch.stale = true;
  }

  /** Diff the view against the last one; rebuild fields and mark affected chunks stale. */
  update(view: PlayerView) {
    const n = this.w * this.h;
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
    if (this.marksOnly) {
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
      return;
    }
    this.landing = this.frame > 0;
    let regions: Regions | null = null;
    if (this.organic) regions = computeRegions(this.w, this.h, (i) => (view.tiles[i].explored ? organicKind(view.tiles[i].terrain) : null));
    let dirty = false;
    // Whether the land itself changed (see landChanged): only then are the blurred land fields rebuilt.
    let land = false;
    const rects: [number, number, number, number][] = [];
    const changedTiles: number[] = [];
    for (let i = 0; i < n; i++) {
      const t = view.tiles[i];
      const c = cityAt.get(i);
      const s =
        (t.explored ? 1 : 0) |
        (t.visible ? 2 : 0) |
        ((t.terrain ? TERRAIN_IDX[t.terrain] : 0) << 2) |
        (((t.owner ?? -1) + 1) << 6) |
        ((c ? Math.min(31, c.population) + 1 : 0) << 11) |
        (c?.visible && c.is_capital ? 1 << 17 : 0) |
        (wallAt.has(i) ? 1 << 18 : 0) |
        (wallAt.get(i)?.bastion ? 1 << 19 : 0) |
        (wallAt.get(i)?.building ? 1 << 20 : 0) |
        (c ? cityEraSig(ownerEra.get(c.owner) ?? 0) : 0) |
        (regions ? organicSig(regions, i) << 25 : 0);
      // The ring's level and special ring identity have no room in the packed signature, so they are compared on their own.
      const prevWall = this.wallAt.get(i);
      const nextWall = wallAt.get(i);
      const ring = nextWall?.ring ?? -1;
      const constantinople = Boolean(nextWall?.constantinople);
      const imp = improvementGroundCode(t);
      const prevImp = this.impGround ? this.impGround[i] : 0;
      const recoloured = t.owner !== null && unmet.has(t.owner) !== this.unmet.has(t.owner);
      if (s === this.sig[i] && ring === (prevWall?.ring ?? -1) && constantinople === Boolean(prevWall?.constantinople) && imp === prevImp && !recoloured) continue;
      if (landChanged(this.sig[i], s)) land = true;
      this.sig[i] = s;
      if (this.impGround) this.impGround[i] = imp;
      dirty = true;
      changedTiles.push(i);
      const x = centerX(i, this.w);
      const y = centerY(i, this.w);
      rects.push([x, y, x, y]);
    }
    if (dirty && changedTiles.length) {
      // Revealing or changing a neighbouring Coast/Mountain shifts a sprawling city's placement:
      // include both old and new world footprints of any city on or adjacent to a changed tile.
      const affectedCities = new Set<number>();
      for (const i of changedTiles) {
        if (this.cityAt.has(i) || cityAt.has(i)) affectedCities.add(i);
        for (let e = 0; e < 6; e++) {
          const nb = neighborIndex(i, e, this.w, this.h);
          if (nb >= 0 && (this.cityAt.has(nb) || cityAt.has(nb))) affectedCities.add(nb);
        }
      }
      const pushCityBounds = (
        srcTiles: PlayerView['tiles'],
        cMap: Map<number, CityView>,
        wMap: Map<number, { ring: number; bastion: boolean; constantinople: boolean; building: boolean }>,
        eMap: Map<number, number>,
        idx: number,
      ) => {
        const c = cMap.get(idx);
        if (!c || !srcTiles.length) return;
        const blocked = blockedCityDirs(idx, srcTiles, this.w, this.h);
        const p = placeCity(eMap.get(c.owner) ?? 0, cityTier(c.population), wMap.has(idx), blocked, c.id);
        const fp = wMap.has(idx) ? p.ringScale : p.townScale;
        const halfW = CITY_WORLD * fp * 0.5;
        const cx = centerX(idx, this.w) + p.dx;
        const cy = centerY(idx, this.w) + p.dy;
        rects.push([cx - halfW, cy - CITY_WORLD * fp * 0.65, cx + halfW, cy + CITY_WORLD * fp * 0.35]);
      };
      for (const idx of affectedCities) {
        pushCityBounds(this.tiles, this.cityAt, this.wallAt, this.ownerEra, idx);
        pushCityBounds(view.tiles, cityAt, wallAt, ownerEra, idx);
      }
    }
    this.tiles = view.tiles;
    this.cityAt = cityAt;
    this.wallAt = wallAt;
    this.ownerEra = ownerEra;
    this.unmet = unmet;
    if (!dirty) return;
    this.cancelJob();
    if (regions && land) {
      const isCity = (i: number) => cityAt.has(i);
      this.regions = regions;
      const terrainAt = (i: number) => view.tiles[i].explored ? view.tiles[i].terrain : null;
      this.forest = treesReady() ? buildForest({ w: this.w, h: this.h, terrainAt, isCity }, this.forest) : null;
    }
    if (land) {
      const prevRivers = this.rivers;
      this.rivers = buildRiverNetwork(view);
      for (const r of changedRiverRects(prevRivers, this.rivers)) rects.push(r);
    }
    if (land) this.rebuildRelief(view, rects);
    if (land) this.rebuildFields();
    this.staleNear(rects);
  }

  /**
   * Payoff moments (momentFx.ts) hold back what they are still animating: a town or walls the overlay draws, the size a
   * town had before it grew, a tile's owner before its claim. Only chunks near a tile whose hold changed repaint.
   */
  setHold(hold: TerrainHold | null) {
    const next = hold ?? NO_HOLD;
    if (next.sig === this.hold.sig) { this.hold = next; return; }
    const prev = this.hold;
    const changed: [number, number, number, number][] = [];
    const add = (i: number) => { if (i >= 0) { const x = centerX(i, this.w), y = centerY(i, this.w); changed.push([x, y, x, y]); } };
    for (const i of new Set([...prev.towns, ...next.towns])) if (prev.towns.has(i) !== next.towns.has(i)) add(i);
    for (const i of new Set([...prev.walls, ...next.walls])) if (prev.walls.has(i) !== next.walls.has(i)) add(i);
    for (const i of new Set([...prev.pop.keys(), ...next.pop.keys()])) if (prev.pop.get(i) !== next.pop.get(i)) add(i);
    for (const i of new Set([...prev.era.keys(), ...next.era.keys()])) if (prev.era.get(i) !== next.era.get(i)) add(i);
    for (const i of new Set([...prev.owner.keys(), ...next.owner.keys()])) if (prev.owner.has(i) !== next.owner.has(i) || prev.owner.get(i) !== next.owner.get(i)) add(i);
    this.hold = next;
    if (changed.length) {
      this.cancelJob();
      this.staleNear(changed);
    }
  }

  private hold: TerrainHold = NO_HOLD;
  /** A tile's owner as painted: the held owner while a claim waits for its animation. */
  private ownerOf(i: number): number | null {
    return this.hold.owner.has(i) ? this.hold.owner.get(i)! : this.tiles[i].owner;
  }

  /**
   * Ask for the relief of every highland whose tiles or explored surroundings changed (built in a worker, see
   * reliefJobs.ts). Patches still wanted stay; ones no longer wanted stay drawn until their replacements arrive, so
   * a range never blinks out while it is rebuilt.
   */
  private rebuildRelief(view: PlayerView, rects: [number, number, number, number][]) {
    const terrainAt = (i: number) => (view.tiles[i].explored ? view.tiles[i].terrain : null);
    const inp = { w: this.w, h: this.h, terrainAt };
    const want = new Map<string, number[]>();
    let codes: Uint8Array | null = null;
    for (const tiles of highlands(inp)) {
      const sig = `${this.reliefScale}|${reliefSig(inp, tiles)}`;
      want.set(sig, tiles);
      if (this.relief.has(sig)) continue;
      codes ??= encodeTerrain(this.w * this.h, terrainAt);
      const now = requestRelief(this.w, this.h, codes, tiles, sig, this.reliefScale);
      if (now) this.addRelief(now, rects);
    }
    this.reliefWant = want;
    this.retireRelief(rects);
  }

  private addRelief(patch: ReliefPatch, rects: [number, number, number, number][]) {
    const canvas = makeCanvas(patch.w, patch.h);
    ctx2d(canvas).putImageData(new ImageData(patch.rgba, patch.w, patch.h), 0, 0);
    const rock = makeCanvas(patch.w, patch.h);
    ctx2d(rock).putImageData(new ImageData(patch.rock, patch.w, patch.h), 0, 0);
    this.relief.set(patch.sig, { patch, canvas, rock });
    rects.push(reliefArea(patch));
  }

  /** True once every wanted relief patch is present locally on this cache. */
  private reliefComplete(): boolean {
    for (const sig of this.reliefWant.keys()) {
      if (!this.relief.has(sig)) return false;
    }
    return true;
  }

  /** Drop patches nobody wants only once every wanted replacement is present locally. */
  private retireRelief(rects: [number, number, number, number][]) {
    if (!this.reliefComplete()) return;
    for (const [sig, old] of this.relief) {
      if (this.reliefWant.has(sig)) continue;
      this.relief.delete(sig);
      old.canvas.width = old.canvas.height = 0;
      old.rock.width = old.rock.height = 0;
      rects.push(reliefArea(old.patch));
    }
  }

  /** Take relief that finished building for this cache; true when the map should repaint. */
  private landRelief(): boolean {
    const ep = reliefEpoch();
    if (ep === this.seenReliefEpoch && this.reliefComplete()) return false;
    this.seenReliefEpoch = ep;
    const rects: [number, number, number, number][] = [];
    for (const p of takeRelief(this.reliefWant, this.relief)) this.addRelief(p, rects);
    // Re-request wanted patches absent from both this cache and the worker's pending set
    // (e.g. evicted from the bounded shared cache before a delayed sibling read it, or
    // dropped when the worker failed and fell back to synchronous builds).
    let codes: Uint8Array | null = null;
    for (const [sig, tiles] of this.reliefWant) {
      if (this.relief.has(sig) || reliefPending(sig)) continue;
      codes ??= encodeTerrain(this.w * this.h, (i) => (this.tiles[i]?.explored ? this.tiles[i].terrain : null));
      const now = requestRelief(this.w, this.h, codes, tiles, sig, this.reliefScale);
      if (now) this.addRelief(now, rects);
    }
    this.retireRelief(rects);
    if (!rects.length) return false;
    // The chunk in flight was painted from the old relief: left to land, it would show a range cut off at its
    // edge (a hard-edged box of bare ground beside the rock), and landing marks it fresh, so it never repaints.
    this.cancelJob();
    this.staleNear(rects);
    return true;
  }

  /** The rock detail tile as a pattern in world units (ROCK_DETAIL_TEXELS texels each). */
  private rockPattern(on: AnyCanvas): CanvasPattern | null {
    if (!this.rockDetail) {
      const size = 512;
      const img = rockTexture();
      if (img) this.rockDetail = detailFrom(img, size);
      else {
        this.rockDetail = makeCanvas(size, size);
        ctx2d(this.rockDetail).putImageData(new ImageData(rockDetailTile(size), size, size), 0, 0);
      }
    }
    const pat = this.pattern(ctx2d(on), 'rock-detail', () => this.rockDetail as CanvasImageSource);
    pat?.setTransform(new DOMMatrix().scale(1 / ROCK_DETAIL_TEXELS));
    return pat;
  }

  /** Mark chunks stale near changed tiles (blur, displacement and bands reach ~2 hexes; organic sprites a little more). */
  private staleNear(rects: [number, number, number, number][]) {
    const m = Math.max(HEX_SIZE * 2.4, this.organic ? ORGANIC_REACH + HEX_SIZE : 0);
    const levels = new Map<number, number>();
    for (const ch of this.chunks.values()) levels.set(ch.level, CHUNK / scaleOf(ch.level));
    for (const key of affectedChunkKeys(rects, levels, m)) {
      const ch = this.chunks.get(key);
      if (ch) ch.stale = true;
    }
  }

  private rebuildFields() {
    const land = new Uint8Array(this.w * this.h);
    for (let i = 0; i < land.length; i++) land[i] = landValue(this.tiles, i, this.w, this.h);
    updateCoastField(this.field, this.edgeSum, this.coastSamples, COAST_SIGMA / G, this.coastLand, land);
    this.coastLand = land;
    this.buildSoft();
  }

  private terrainColor(i: number): string {
    const t = this.tiles[i].terrain!;
    // A lone peak or small group stands on the land around it: its hex takes the commonest open
    // neighbour's ground colour, so no grey hex shows round the painted peak (a hex-shaped sticker).
    const ground = this.loneRock(i) ? this.footTerrain(i) : t;
    let color = this.style.pal[ground];
    // Give the margin of a range or hill field a little of its adjoining open ground.
    // The interior and every forest retain their own unmistakable terrain colour.
    const region = this.regions?.id[i] ?? -1;
    if (region >= 0 && this.regions!.edge[i] === 0 && (t === 'Mountains' || t === 'Hills') && !this.loneRock(i)) {
      const open = [0, 1, 2, 3, 4, 5].some((e) => {
        const j = neighborIndex(i, e, this.w, this.h);
        return j >= 0 && this.tiles[j].explored && this.tiles[j].terrain
          && !isWater(this.tiles[j].terrain) && !organicKind(this.tiles[j].terrain);
      });
      if (open) color = mixHex(this.style.pal[this.footTerrain(i)], color, t === 'Mountains' ? 0.76 : 0.85);
    }
    return jitter(color, (rnd(i % this.w, Math.floor(i / this.w), 9) - 0.5) * 0.08);
  }

  /** A mountain tile of an organic range too small for the range wash (a lone peak or a group of up to SMALL_REGION). */
  private loneRock(i: number): boolean {
    const R = this.regions;
    if (!R || this.tiles[i].terrain !== 'Mountains') return false;
    const r = R.id[i];
    return r >= 0 && R.size[r] <= SMALL_REGION;
  }

  /** The commonest explored land terrain round a tile that is not a painted feature (ties to the first found), else Plains. */
  private footTerrain(i: number): Terrain {
    const n = new Map<Terrain, number>();
    for (let e = 0; e < 6; e++) {
      const j = neighborIndex(i, e, this.w, this.h);
      const t = j >= 0 && this.tiles[j].explored ? this.tiles[j].terrain : null;
      if (!t || isWater(t) || organicKind(t)) continue;
      n.set(t, (n.get(t) ?? 0) + 1);
    }
    let best: Terrain = 'Plains', most = 0;
    for (const [t, k] of n) if (k > most) { best = t; most = k; }
    return best;
  }

  private softPool = new Map<string, AnyCanvas>();

  /** A cleared canvas of this size under this name, reused across rebuilds. */
  private pooled(name: string, w: number, h: number): AnyCanvas {
    const wi = Math.max(1, Math.ceil(w));
    const hi = Math.max(1, Math.ceil(h));
    let c = this.softPool.get(name);
    if (!c || c.width !== wi || c.height !== hi || this.isLost(c)) {
      c = makeCanvas(wi, hi);
      if (this.isLost(c)) {
        c.width = c.height = 0;
        throw new Error(`soft canvas unavailable: ${name}`);
      }
      this.softPool.set(name, c);
    } else {
      const g = ctx2d(c);
      g.setTransform(1, 0, 0, 1, 0, 0);
      g.globalAlpha = 1;
      g.globalCompositeOperation = 'source-over';
      g.clearRect(0, 0, wi, hi);
    }
    return c;
  }

  /**
   * Build fresh soft layers into a candidate pool and swap atomically on success.
   * If a 2D context allocation returns null or is lost, any partial canvases are freed
   * and the previous soft layer stays intact instead of throwing or leaving `this.soft === null`.
   */
  private tryRebuildSoft(): boolean {
    const prevPool = this.softPool;
    const prevSoft = this.soft;
    const freshPool = new Map<string, AnyCanvas>();
    this.softPool = freshPool;
    try {
      this.buildSoft();
      for (const c of prevPool.values()) { c.width = 0; c.height = 0; }
      this.softRebuildPending = false;
      this.softRetries = 0;
      return true;
    } catch {
      for (const c of freshPool.values()) { c.width = 0; c.height = 0; }
      this.softPool = prevPool;
      this.soft = prevSoft;
      this.softRebuildPending = true;
      this.softRetryAt = this.frame + SOFT_RETRY_INTERVAL;
      return false;
    }
  }

  /** The blurred layers: land color, hillshade, shallows (low resolution; they are soft anyway). */
  private buildSoft() {
    const S = this.style;
    const ox = this.bounds.minX - MARGIN;
    const oy = this.bounds.minY - MARGIN;
    const ww = this.bounds.maxX - this.bounds.minX + 2 * MARGIN;
    const wh = this.bounds.maxY - this.bounds.minY + 2 * MARGIN;
    // The soft layers are rebuilt whenever a tile changes (a scout reveals some every turn): reuse their canvases,
    // since Safari frees a dropped canvas's memory only when it collects garbage and refuses new canvases meanwhile.
    const mk = (name: string, scale: number): Soft => {
      const canvas = this.pooled(name, ww * scale, wh * scale);
      return { canvas, scale, ox, oy };
    };
    const color = mk('color', SC_COLOR);
    const relief = mk('relief', SC_SOFT);
    const shallow = mk('shallow', SC_SOFT);
    const n = this.w * this.h;
    const tiles = this.tiles;

    // Land color field: land hexes, plus water next to land and the unexplored rim painted with a
    // neighboring land color so the blur has no dark fringe.
    {
      const g = ctx2d(color.canvas);
      g.setTransform(color.scale, 0, 0, color.scale, -ox * color.scale, -oy * color.scale);
      const buckets = new Map<string, number[]>();
      for (let i = 0; i < n; i++) {
        const t = tiles[i];
        let src = -1;
        if (t.explored && !isWater(t.terrain)) src = i;
        else {
          for (let e = 0; e < 6 && src < 0; e++) {
            const nb = neighborIndex(i, e, this.w, this.h);
            if (nb >= 0 && tiles[nb].explored && !isWater(tiles[nb].terrain)) src = nb;
          }
        }
        if (src < 0) continue;
        const col = this.terrainColor(src);
        const l = buckets.get(col);
        if (l) l.push(i);
        else buckets.set(col, [i]);
      }
      for (const [col, idx] of buckets) {
        g.beginPath();
        for (const i of idx) {
          if (this.organic) wobblyHex(g, centerX(i, this.w), centerY(i, this.w), HEX_SIZE + 0.3 * K);
          else hexPath(g, centerX(i, this.w), centerY(i, this.w), HEX_SIZE + 0.6 * K);
        }
        g.fillStyle = col;
        g.fill();
      }
      blurCanvas(color.canvas, S.blend * K * color.scale);
    }

    // Hillshade: pseudo-elevation from terrain, lit from the north-west.
    {
      const elev = new Float32Array(n);
      const base: Partial<Record<Terrain, number>> = { Ocean: -0.5, Coast: -0.25, Hills: 0.55, Mountains: 1, Forest: 0.16 };
      for (let i = 0; i < n; i++) {
        const t = tiles[i];
        const b = t.terrain ? base[t.terrain] ?? 0.08 : 0.1;
        elev[i] = b + (rnd(i, 3, 17) - 0.5) * 0.14;
      }
      const sm = new Float32Array(n);
      for (let i = 0; i < n; i++) {
        let acc = elev[i] * 2;
        let wsum = 2;
        for (let e = 0; e < 6; e++) {
          const nb = neighborIndex(i, e, this.w, this.h);
          if (nb < 0) continue;
          acc += elev[nb];
          wsum++;
        }
        sm[i] = acc / wsum;
      }
      const g = ctx2d(relief.canvas);
      g.setTransform(relief.scale, 0, 0, relief.scale, -ox * relief.scale, -oy * relief.scale);
      for (let i = 0; i < n; i++) {
        const t = tiles[i];
        if (!t.explored || isWater(t.terrain)) continue;
        const nw = neighborIndex(i, 4, this.w, this.h);
        const se = neighborIndex(i, 1, this.w, this.h);
        const w = neighborIndex(i, 3, this.w, this.h);
        const e = neighborIndex(i, 0, this.w, this.h);
        const at = (j: number) => (j < 0 ? sm[i] : sm[j]);
        let s = (at(nw) - at(se)) * 1.5 + (at(w) - at(e)) * 0.5;
        s += t.terrain === 'Mountains' ? 0.25 : t.terrain === 'Hills' ? 0.12 : 0;
        s = Math.max(-1, Math.min(1, s));
        if (Math.abs(s) < 0.04) continue;
        g.globalAlpha = Math.min(1, Math.abs(s));
        g.fillStyle = s > 0 ? S.light : S.shadow;
        g.beginPath();
        hexPath(g, centerX(i, this.w), centerY(i, this.w), HEX_SIZE);
        g.fill();
      }
      g.globalAlpha = 1;
      blurCanvas(relief.canvas, 9 * K * relief.scale);
    }

    // Shallows: coast hexes, blurred into the deep (solid color fallback + organic white alpha mask for painted Coast).
    const shallowMask = getTerrainVariant() === 'current' ? null : mk('shallowMask', SC_SOFT);
    {
      const g = ctx2d(shallow.canvas);
      g.setTransform(shallow.scale, 0, 0, shallow.scale, -ox * shallow.scale, -oy * shallow.scale);
      g.beginPath();
      for (let i = 0; i < n; i++) {
        const t = tiles[i];
        if (t.explored && t.terrain === 'Coast') hexPath(g, centerX(i, this.w), centerY(i, this.w), HEX_SIZE * 1.05);
      }
      g.fillStyle = S.shallow;
      g.fill();
      blurCanvas(shallow.canvas, 12 * K * shallow.scale);

      if (shallowMask) {
        const mg = ctx2d(shallowMask.canvas);
        mg.setTransform(shallowMask.scale, 0, 0, shallowMask.scale, -ox * shallowMask.scale, -oy * shallowMask.scale);
        mg.beginPath();
        for (let i = 0; i < n; i++) {
          const t = tiles[i];
          if (t.explored && t.terrain === 'Coast') wobblyHex(mg, centerX(i, this.w), centerY(i, this.w), HEX_SIZE * 1.06);
        }
        mg.fillStyle = '#fff';
        mg.fill();
        blurCanvas(shallowMask.canvas, 10 * K * shallowMask.scale);
      }
    }
    const ground = new Map<GroundTextureKind, Soft>();
    const groundKinds: GroundTextureKind[] = [...GROUND_KINDS];
    if (getTerrainVariant() !== 'current' && tiles.some((t) => t.explored && t.terrain === 'Tundra')) {
      groundKinds.push('Tundra');
    }
    for (const kind of groundKinds) {
      const mask = mk(`ground:${kind}`, SC_COLOR);
      const g = ctx2d(mask.canvas);
      g.setTransform(mask.scale, 0, 0, mask.scale, -ox * mask.scale, -oy * mask.scale);
      g.beginPath();
      for (let i = 0; i < n; i++) if (tiles[i].explored && tiles[i].terrain === kind)
        wobblyHex(g, centerX(i, this.w), centerY(i, this.w), HEX_SIZE + 0.3 * K);
      g.fillStyle = '#fff';
      g.fill();
      // A narrow feather retains the irregular painted boundary without a fog band.
      blurCanvas(mask.canvas, 1.8 * K * mask.scale);
      ground.set(kind, mask);
    }
    // The blurred biome masks cross into an adjoining hill, forest or range by a few pixels.
    // Keep the explored land outline sharp so neither pigment crosses water or the known-world edge.
    const groundExtent = mk('ground:extent', SC_COLOR);
    const eg = ctx2d(groundExtent.canvas);
    eg.setTransform(groundExtent.scale, 0, 0, groundExtent.scale, -ox * groundExtent.scale, -oy * groundExtent.scale);
    eg.beginPath();
    for (let i = 0; i < n; i++) if (tiles[i].explored && !isWater(tiles[i].terrain))
      hexPath(eg, centerX(i, this.w), centerY(i, this.w), HEX_SIZE + 0.15 * K);
    eg.fillStyle = '#fff';
    eg.fill();
    this.soft = { color, relief, shallow, shallowMask, under: this.organic ? this.buildUnderlay(mk('under', SC_SOFT)) : null, ground, groundExtent };
  }

  /**
   * Organic underlay: a soft wash under each big region (canopy shade under a wood, rock under a range,
   * a little earth under rolling hills), deeper toward the interior, with a wobbly outline. Built from
   * explored tiles only, so it never shows the shape of anything unexplored.
   */
  private buildUnderlay(soft: Soft): Soft {
    const S = this.style;
    const R = this.regions;
    const g = ctx2d(soft.canvas);
    g.setTransform(soft.scale, 0, 0, soft.scale, -soft.ox * soft.scale, -soft.oy * soft.scale);
    if (R) {
      const WASH: Record<string, { col: string; a: [number, number, number] }> = {
        Forest: { col: S.tree.dark, a: [0.15, 0.25, 0.32] },
        Mountains: { col: ROCK, a: [0.28, 0.36, 0.42] },
        Hills: { col: S.hill.line, a: [0.16, 0.24, 0.3] },
      };
      for (let r = 0; r < R.kind.length; r++) {
        if (R.size[r] <= SMALL_REGION) continue;
        const wash = WASH[R.kind[r]];
        for (const d of [0, 1, 2]) {
          g.beginPath();
          let any = false;
          for (const i of R.tiles[r]) {
            if (Math.min(2, R.edge[i]) !== d) continue;
            wobblyHex(g, centerX(i, this.w), centerY(i, this.w), HEX_SIZE * (d === 0 ? 0.88 : 1.02));
            any = true;
          }
          if (!any) continue;
          g.globalAlpha = wash.a[d];
          g.fillStyle = wash.col;
          g.fill();
        }
      }
      g.globalAlpha = 1;
      blurCanvas(soft.canvas, 7 * K * soft.scale);
      // Keep the wash inside its regions (UI review: blurred, it stained the open tiles beside a wood or
      // range): clip it to the regions' own wobbly union, feathered a little so the edge stays soft.
      const mask = this.pooled('underMask', soft.canvas.width, soft.canvas.height);
      const mg = ctx2d(mask);
      mg.setTransform(soft.scale, 0, 0, soft.scale, -soft.ox * soft.scale, -soft.oy * soft.scale);
      mg.beginPath();
      for (let r = 0; r < R.kind.length; r++) if (R.size[r] > SMALL_REGION) for (const i of R.tiles[r]) wobblyHex(mg, centerX(i, this.w), centerY(i, this.w), HEX_SIZE * 0.92);
      mg.fillStyle = '#000';
      mg.fill();
      blurCanvas(mask, 3 * K * soft.scale);
      g.setTransform(1, 0, 0, 1, 0, 0);
      g.globalCompositeOperation = 'destination-in';
      g.drawImage(mask as CanvasImageSource, 0, 0);
      g.globalCompositeOperation = 'source-over';
    }
    return soft;
  }

  // ---------------------------------------------------------------- frame

  /** Pick the cache level for an effective scale (device px per world px). */
  static levelFor(eff: number): number {
    for (let i = 0; i < LEVELS.length; i++) if (LEVELS[i] >= eff * LEVEL_SLACK) return i;
    return LEVELS.length - 1;
  }

  /** The flat marks alone, for the 3D table's page: `dpr` device px per screen px. The table has the ground, rivers and fog,
   * whose edge is soft. No line runs along that, nor along the edge of sight: remembered land is washed out and hatched. */
  drawMarks(g: CanvasRenderingContext2D, cam: FrameCam, w: number, h: number, dpr: number) {
    const s = dpr * cam.zoom, px = 1 / cam.zoom;
    const x = cam.x - w * px / 2, y = cam.y - h * px / 2;
    const tiles = tilesInRect(x - 84, y - 84, x + w * px + 84, y + h * px + 84, this.w, this.h);
    this.chunkZoom = cam.zoom;
    g.save();
    g.setTransform(s, 0, 0, s, -x * s, -y * s);
    this.drawGrid(g, tiles, px, true);
    // The painted map's wash lies over the grid too.
    g.globalAlpha = 1 - this.style.fog.alpha;
    this.drawGrid(g, tiles, px, false);
    g.globalAlpha = 1;
    this.drawTerritory(g, tiles, x, y, s, px);
    g.restore();
    // The far marks load ahead, so the first zoom out never shows a seal with no town.
    for (const [i, ci] of this.cityAt) for (const stem of [markStem(cityTier(ci.population)), this.ringStem(i)]) {
      if (stem) for (const size of [64, 128] as const) cityImage(stem, size);
    }
  }

  /**
   * Blit cached chunks for the camera (device-pixel transform must be identity * dpr handled here)
   * and render missing or stale ones within the time budget. Returns true while work remains.
   */
  draw(ctx: CanvasRenderingContext2D, cam: FrameCam, w: number, h: number, budgetMs: number): boolean {
    this.frame++;
    // City sprites finished loading: a chunk that drew a town without them repaints once, when the last sprite it waited
    // for is in; no other chunk does. (A pan or zoom loads sprites for a while, and repainting every chunk on each arrival
    // kept a big view busy for tens of seconds on a slow machine.)
    const artEpoch = cityArtEpoch();
    const tEpoch = terrainArtEpoch();
    if (artEpoch !== this.artEpoch || tEpoch !== this.terrainEpoch) {
      const arrived = [
        ...(artEpoch !== this.artEpoch ? cityArtArrivals(this.artEpoch) : []),
        ...(tEpoch !== this.terrainEpoch ? terrainArtSettlements(this.terrainEpoch) : []),
      ];
      this.artEpoch = artEpoch;
      this.terrainEpoch = tEpoch;
      this.epochs++;
      for (const ch of this.chunks.values()) {
        if (!ch.awaits || ch.stale) continue;
        for (const key of arrived) ch.awaits.delete(key);
        if (!ch.awaits.size) ch.stale = ch.byArt = true;
      }
    }
    this.landRelief();
    if (this.softRebuildPending && this.softRetries < MAX_SOFT_RETRIES) {
      if (this.frame >= this.softRetryAt) {
        this.softRetries++;
        if (this.tryRebuildSoft()) {
          this.cancelJob();
          for (const ch of this.chunks.values()) ch.stale = true;
        }
      }
    }
    const dpr = this.dpr;
    const eff = cam.zoom * dpr;
    const t0 = performance.now();
    let pending = this.softRebuildPending && this.softRetries < MAX_SOFT_RETRIES;
    if (cam.zoom !== this.lastZoom) {
      if (!Number.isNaN(this.lastZoom)) this.zoomingIn = cam.zoom > this.lastZoom;
      this.lastZoom = cam.zoom;
      this.zoomChangedAt = t0;
    }
    const wanted = TerrainCache.levelFor(eff);
    let level = wanted;
    // Hold the level in use through a zoom gesture, while its chunks still scale to the view without looking
    // wrong. Past that range, go toward the wanted level (see `gestureLevel`), and only once the held level is
    // complete, so the level left behind is always a finished stand-in for the one being drawn.
    if (wanted !== this.curLevel && this.curLevel >= 0 && t0 - this.zoomChangedAt < ZOOM_HOLD_MS) {
      const ratio = eff / LEVELS[this.curLevel];
      if (ratio > HOLD_SCALE_MIN && ratio < HOLD_SCALE_MAX) level = this.curLevel;
      else level = gestureLevel(this.curLevel, wanted, this.lastStats.missing);
      pending = true; // come back once the zoom rests, to settle on the right level
    }
    this.relevelled = level !== this.curLevel;
    this.curLevel = level;

    // World rect on screen.
    const wx0 = cam.x - w / 2 / cam.zoom;
    const wy0 = cam.y - h / 2 / cam.zoom;
    const wx1 = cam.x + w / 2 / cam.zoom;
    const wy1 = cam.y + h / 2 / cam.zoom;

    const need = (lv: number, pad: number) => {
      const cw = CHUNK / scaleOf(lv);
      const out: [number, number][] = [];
      // The stand-in layer is the whole map (a handful of chunks), wherever the camera is, so a jump never lands on a blank view.
      if (lv === STANDIN) {
        const b = this.bounds;
        for (let cy = Math.floor(b.minY / cw); cy <= Math.floor(b.maxY / cw); cy++)
          for (let cx = Math.floor(b.minX / cw); cx <= Math.floor(b.maxX / cw); cx++) out.push([cx, cy]);
        return out;
      }
      for (let cy = Math.floor(wy0 / cw) - pad; cy <= Math.floor(wy1 / cw) + pad; cy++)
        for (let cx = Math.floor(wx0 / cw) - pad; cx <= Math.floor(wx1 / cw) + pad; cx++) out.push([cx, cy]);
      return out;
    };

    // The chunks to paint, in order: the stand-in layer first (so a view is never blank), then the view nearest the
    // centre first, then a ring round it. A visible chunk that was never drawn is on a stand-in until it is, so
    // those get the longer fill budget.
    const queue: Queued[] = [];
    const queued = new Set<string>();
    const enqueue = (lv: number, pad: number, ring: boolean) => {
      const cells = need(lv, pad);
      const cw = CHUNK / scaleOf(lv);
      cells.sort(
        (a, b) =>
          Math.hypot((a[0] + 0.5) * cw - cam.x, (a[1] + 0.5) * cw - cam.y) -
          Math.hypot((b[0] + 0.5) * cw - cam.x, (b[1] + 0.5) * cw - cam.y),
      );
      for (const [cx, cy] of cells) {
        const key = `${lv}:${cx}:${cy}`;
        const ch = this.chunks.get(key);
        if ((ch && !ch.stale) || queued.has(key)) continue;
        queued.add(key);
        queue.push({ key, lv, cx, cy, ring });
      }
    };
    const visible = need(level, 0);
    const unseen = visible.some(([cx, cy]) => !this.chunks.has(`${level}:${cx}:${cy}`));
    const bare = level !== OVERVIEW && need(STANDIN, 0).some(([cx, cy]) => !this.chunks.has(`${STANDIN}:${cx}:${cy}`));
    const gesture = t0 - this.zoomChangedAt < ZOOM_HOLD_MS;
    // Where chunks paint slowly, a zoom gesture paints none: a chunk takes longer than the gesture stays at its
    // level, so each level passed through was a view of chunks nobody saw sharp. The cached levels stand in
    // (what such a machine showed anyway) and the level the zoom lands on is painted once it rests.
    const wait = gesture && this.stageMs >= SLOW_STAGE_MS;
    if (level !== OVERVIEW) enqueue(STANDIN, 0, false);
    if (!wait) enqueue(level, 0, false);
    // Zooming out reveals ground no chunk covers yet, so that gesture pre-renders a wider ring. Zooming in
    // reveals none and leaves this level soon, so it paints no ring at all until the zoom rests: a ring is three
    // to five times the chunks of the view, and each level passed through painted one.
    const ringPad = !gesture ? 1 : this.zoomingIn || wait ? 0 : 2;
    if (ringPad) enqueue(level, ringPad, true);
    else pending = true; // come back once the zoom rests, for the ring (and the view, where it waited)
    this.queue = queue;
    // The frame a turn lands on has the whole interface to draw as well: it paints one stage, over a stand-in if need be.
    const landing = this.landing;
    this.landing = false;
    this.filling = bare || (unseen && !landing);
    this.wakeAt = pending ? this.zoomChangedAt + ZOOM_HOLD_MS : Infinity;
    // A caller that paints between frames (`step`) is not made to paint in this one too; any other is, a stage a
    // draw, so the map always fills in.
    const force = !this.stepped;
    this.landed = this.unshown + this.advance(t0 - (this.stepped ? this.stepMs : 0), landing ? 0 : budgetMs, force);
    this.stepped = false;
    this.unshown = 0;
    this.drawnAt = t0;
    if (this.job || this.queue.length) pending = true;
    // Drop any visible (or stand-in) chunk whose 2D context was lost (zero GPU readback) so fallback covers it immediately.
    for (const lv of level === OVERVIEW ? [level] : [STANDIN, level]) {
      for (const [cx, cy] of need(lv, 0)) {
        const key = `${lv}:${cx}:${cy}`;
        const ch = this.chunks.get(key);
        if (ch && this.isLost(ch.canvas)) {
          this.dropChunk(key);
          this.auditAll = true;
        }
      }
    }
    // Probe one present visible chunk every BLANK_CHECK_EVERY draws (round-robin) to catch detached canvases
    // that silently cleared and restored between frames (`isContextLost() === false` with alpha 0) without a
    // per-frame GPU readback or triggering Chrome's software de-acceleration heuristic; a hit sweeps the cache.
    if (!this.auditAll && visible.length && this.frame % BLANK_CHECK_EVERY === 0) {
      const presentVisible: [number, number][] = [];
      for (const cell of visible) {
        const ch = this.chunks.get(`${level}:${cell[0]}:${cell[1]}`);
        if (ch && !ch.stale) presentVisible.push(cell);
      }
      if (presentVisible.length) {
        const [px, py] = presentVisible[this.probeCursor++ % presentVisible.length];
        const probeKey = `${level}:${px}:${py}`;
        const probeCh = this.chunks.get(probeKey);
        if (probeCh && this.isBlank(probeCh)) {
          this.dropChunk(probeKey);
          this.auditAll = true;
        }
      }
    }
    if (this.auditAll) {
      this.auditAll = false;
      this.auditBackingStores(false);
    }

    // Blit: the stand-ins (the stand-in layer, then any other cached level close in scale) only while a visible
    // chunk of the current level is missing, then the current level.
    ctx.save();
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.imageSmoothingEnabled = true;
    ctx.fillStyle = this.style.unexplored;
    ctx.fillRect(0, 0, w * dpr, h * dpr);
    // World rects of the visible chunks still missing: the stand-in chunks that cover them are in use (kept resident), the rest are not.
    const gapRects: [number, number, number, number][] = [];
    const blit = (lv: number, standIn: boolean) => {
      const s = scaleOf(lv);
      const cw = CHUNK / s;
      const sx = (x: number) => Math.round(((x - cam.x) * cam.zoom + w / 2) * dpr);
      const sy = (y: number) => Math.round(((y - cam.y) * cam.zoom + h / 2) * dpr);
      for (const [cx, cy] of need(lv, 0)) {
        const ch = this.chunks.get(`${lv}:${cx}:${cy}`);
        // A previous-level chunk from an earlier turn would show borders and fog as they were, so it is skipped
        // (the stand-in layer is refreshed every turn and is better than nothing even for a frame or two).
        if (!ch || (standIn && ch.stale && lv !== STANDIN) || this.isLost(ch.canvas)) continue;
        // A stand-in chunk that covers no gap would be clipped away whole.
        if (standIn && !gapRects.some((r) => cx * cw < r[2] && (cx + 1) * cw > r[0] && cy * cw < r[3] && (cy + 1) * cw > r[1])) continue;
        // Stand-ins count as use only where they cover a gap, or a zoom-out would pin its whole old level and push the current one out.
        if (!standIn) ch.used = this.frame;
        else if (lv !== STANDIN && gapRects.some((r) => cx * cw < r[2] && (cx + 1) * cw > r[0] && cy * cw < r[3] && (cy + 1) * cw > r[1])) ch.used = this.frame;
        const x0 = sx(cx * cw);
        const y0 = sy(cy * cw);
        ctx.drawImage(ch.canvas as CanvasImageSource, x0, y0, sx((cx + 1) * cw) - x0, sy((cy + 1) * cw) - y0);
      }
    };
    const gaps = visible.filter(([cx, cy]) => !this.chunks.has(`${level}:${cx}:${cy}`));
    this.under = [];
    let exposed = 0;
    if (gaps.length) {
      const cwg = CHUNK / scaleOf(level);
      for (const [cx, cy] of gaps) gapRects.push([cx * cwg, cy * cwg, (cx + 1) * cwg, (cy + 1) * cwg]);
      const present = new Set<number>();
      for (const c of this.chunks.values()) if (c.level !== level && !c.stale) present.add(c.level);
      const layers = this.under = fallbackLevels(level, present, OVERVIEW, STANDIN);
      // Stand-ins are drawn only where a chunk is missing: the current level's chunks are opaque and cover the
      // rest, so drawing every stand-in level across the whole view was work nobody saw.
      const sxg = (x: number) => Math.round(((x - cam.x) * cam.zoom + w / 2) * dpr);
      const syg = (y: number) => Math.round(((y - cam.y) * cam.zoom + h / 2) * dpr);
      ctx.save();
      ctx.beginPath();
      for (const [gx0, gy0, gx1, gy1] of gapRects) ctx.rect(sxg(gx0), syg(gy0), sxg(gx1) - sxg(gx0), syg(gy1) - syg(gy0));
      ctx.clip();
      for (const lv of layers) blit(lv, true);
      ctx.restore();
      // Gaps with no real chunk of any other level under them show only the soft stand-in layer.
      const cwv = CHUNK / scaleOf(level);
      for (const [cx, cy] of gaps) {
        const x = (cx + 0.5) * cwv;
        const y = (cy + 0.5) * cwv;
        const covered = layers.some((lv) => lv !== STANDIN && this.chunks.has(`${lv}:${Math.floor(x / (CHUNK / scaleOf(lv)))}:${Math.floor(y / (CHUNK / scaleOf(lv)))}`));
        if (!covered) exposed++;
      }
    }
    blit(level, false);
    ctx.restore();

    // Drop the least recently used chunks. The current view (its chunks and the ring) is never dropped
    // for older ones, and the limit grows with the view, so a big window cannot evict what it shows.
    const ring = need(level, gesture ? 2 : 1);
    const pinned = new Set<string>(ring.map(([cx, cy]) => `${level}:${cx}:${cy}`));
    const limit = cacheLimit(pinned.size, CACHE_BASE_CHUNKS);
    const cachedLevels = new Set<number>();
    for (const c of this.chunks.values()) if (c.level !== STANDIN) cachedLevels.add(c.level);
    if (this.chunks.size > limit || cachedLevels.size > MAX_CACHED_LEVELS) {
      const entries = [...this.chunks.entries()].map(([key, c]) => ({ key, level: c.level, used: c.used, pinned: pinned.has(key) }));
      for (const key of evictionPlan(entries, limit, STANDIN)) { this.dropChunk(key); this.evictions++; }
    }
    let missing = 0;
    for (const lv of new Set(level === OVERVIEW ? [level] : [STANDIN, level]))
      for (const [cx, cy] of need(lv, 0)) {
        const ch = this.chunks.get(`${lv}:${cx}:${cy}`);
        if (!ch || ch.stale) {
          pending = true;
          missing++;
        }
      }
    this.lastWorkMs = performance.now() - t0;
    let stale = 0;
    for (const c of this.chunks.values()) if (c.stale) stale++;
    this.lastStats = { chunks: this.chunks.size, renders: this.renders, missing, visible: visible.length, exposed, level, wanted, failures: this.failures, pinned: pinned.size, limit, stale, evictions: this.evictions, workMs: Math.round(this.lastWorkMs), epochs: this.epochs, artRenders: this.artRenders };
    return pending;
  }

  /**
   * Recover from browser 2D canvas backing-store eviction or GPU context loss (Safari memory cap,
   * tab backgrounding, GPU process reset). When `forceReset` is true (e.g. `contextrestored`),
   * every cached chunk and backing canvas is discarded and rebuilt; otherwise every cached chunk
   * across all levels (including `STANDIN`) is audited and only blank/lost canvases are dropped.
   * Returns true if anything was dropped or rebuilt.
   */
  auditBackingStores(forceReset = false): boolean {
    let recovered = false;
    if (forceReset) {
      this.cancelJob();
      if (this.spare) { this.spare.width = this.spare.height = 0; this.spare = null; }
      if (this.probe) { this.probe.width = this.probe.height = 0; this.probe = null; }
      for (const key of [...this.chunks.keys()]) { this.dropChunk(key); recovered = true; }
      this.patterns.clear();
      this.resetScratchAndDetail();
      this.rebuildReliefCanvases();
      this.softRetries = 0;
      this.tryRebuildSoft();
      return true;
    }
    for (const [key, ch] of [...this.chunks]) {
      if (!ch.stale && this.isBlank(ch)) {
        this.dropChunk(key);
        recovered = true;
      }
    }
    let auxLost = false;
    if (this.scratch && Object.values(this.scratch).some((c) => this.isLost(c))) auxLost = true;
    if (!auxLost) {
      for (const c of this.softPool.values()) {
        if (this.isLost(c)) { auxLost = true; break; }
      }
    }
    if (!auxLost) {
      for (const r of this.relief.values()) {
        if (this.isLost(r.canvas) || this.isLost(r.rock)) { auxLost = true; break; }
      }
    }
    if (auxLost) {
      this.cancelJob();
      this.patterns.clear();
      this.resetScratchAndDetail();
      this.rebuildReliefCanvases();
      this.tryRebuildSoft();
      recovered = true;
    }
    return recovered;
  }

  private rebuildReliefCanvases() {
    for (const r of this.relief.values()) {
      const canvas = makeCanvas(r.patch.w, r.patch.h);
      const rock = makeCanvas(r.patch.w, r.patch.h);
      if (this.isLost(canvas) || this.isLost(rock)) {
        canvas.width = canvas.height = 0;
        rock.width = rock.height = 0;
        continue;
      }
      ctx2d(canvas).putImageData(new ImageData(r.patch.rgba, r.patch.w, r.patch.h), 0, 0);
      ctx2d(rock).putImageData(new ImageData(r.patch.rock, r.patch.w, r.patch.h), 0, 0);
      r.canvas.width = r.canvas.height = 0;
      r.rock.width = r.rock.height = 0;
      r.canvas = canvas;
      r.rock = rock;
    }
  }

  private resetScratchAndDetail() {
    if (this.scratch) {
      for (const c of Object.values(this.scratch)) { c.width = 0; c.height = 0; }
      this.scratch = null;
    }
    if (this.rockDetail) { this.rockDetail.width = this.rockDetail.height = 0; this.rockDetail = null; }
  }

  /** Release every cached chunk and scratch canvas back to the browser immediately. */
  dispose() {
    this.cancelJob();
    if (this.spare) { this.spare.width = this.spare.height = 0; this.spare = null; }
    if (this.probe) { this.probe.width = this.probe.height = 0; this.probe = null; }
    for (const key of [...this.chunks.keys()]) this.dropChunk(key);
    this.patterns.clear();
    this.resetScratchAndDetail();
    for (const c of this.softPool.values()) { c.width = 0; c.height = 0; }
    this.softPool.clear();
    for (const r of this.relief.values()) {
      r.canvas.width = r.canvas.height = 0;
      r.rock.width = r.rock.height = 0;
    }
    this.relief.clear();
    this.reliefWant.clear();
    this.soft = null;
  }

  // ---------------------------------------------------------------- chunk rendering

  private isLost(canvas: AnyCanvas): boolean {
    if (canvas.width === 0 || canvas.height === 0) return true;
    const g = ctx2d(canvas) as (Ctx2D & { isContextLost?: () => boolean }) | null;
    return !g || (typeof g.isContextLost === 'function' && g.isContextLost());
  }

  private isBlank(ch: Chunk): boolean {
    if (this.isLost(ch.canvas)) return true;
    try {
      return ctx2d(ch.canvas).getImageData(CHUNK >> 1, CHUNK >> 1, 1, 1).data[3] < 255;
    } catch {
      return true;
    }
  }

  /** Forget a chunk and give its canvas memory back at once (Safari holds it until a garbage collection otherwise). */
  private dropChunk(key: string) {
    const ch = this.chunks.get(key);
    if (!ch) return;
    this.chunks.delete(key);
    ch.canvas.removeEventListener?.('contextrestored', this.onChunkRestored);
    ch.canvas.width = 0;
    ch.canvas.height = 0;
  }

  private pattern(g: Ctx2D, key: string, make: () => CanvasImageSource): CanvasPattern | null {
    if (!this.patterns.has(key)) this.patterns.set(key, g.createPattern(make() as CanvasImageSource, 'repeat'));
    return this.patterns.get(key)!;
  }

  private scratchCanvases() {
    if (!this.scratch)
      this.scratch = {
        land: makeCanvas(CHUNK, CHUNK),
        ground: makeCanvas(CHUNK, CHUNK),
        rock: makeCanvas(CHUNK, CHUNK),
        mask: makeCanvas(CHUNK, CHUNK),
        lines: makeCanvas(CHUNK, CHUNK),
        band: makeCanvas(CHUNK + 2 * PAD, CHUNK + 2 * PAD),
      };
    return this.scratch;
  }

  private drawSoft(g: Ctx2D, soft: Soft, x0: number, y0: number, cw: number) {
    const k = soft.scale;
    const pad = 2 / k;
    const sx = (x0 - pad - soft.ox) * k;
    const sy = (y0 - pad - soft.oy) * k;
    const sw = (cw + 2 * pad) * k;
    const cx = Math.max(0, sx);
    const cy = Math.max(0, sy);
    const cx1 = Math.min(soft.canvas.width, sx + sw);
    const cy1 = Math.min(soft.canvas.height, sy + sw);
    if (cx1 <= cx || cy1 <= cy) return;
    g.drawImage(soft.canvas as CanvasImageSource, cx, cy, cx1 - cx, cy1 - cy, cx / k + soft.ox, cy / k + soft.oy, (cx1 - cx) / k, (cy1 - cy) / k);
  }

  /**
   * Paint between frames: a stage or more of the chunks the last draw wanted, without drawing the map. Returns true
   * when the caller should draw: a chunk landed, or nothing more can be done from here.
   *
   * A chunk costs 5 to 10 ms on a machine with a graphics card and 150 ms and more on one that draws canvases on the
   * CPU, where a chunk a frame made every frame of a fill a long task and the map's own redraw (another 30 ms there)
   * was paid once per chunk on top. Painting a stage per frame, and redrawing only when a chunk is whole, keeps input
   * answered while the map fills in.
   */
  step(budgetMs: number): boolean {
    if (!this.job && !this.queue.length) return true;
    const t0 = performance.now();
    if (t0 >= this.wakeAt) return true;
    this.stepped = true;
    this.unshown += this.advance(t0, budgetMs, true);
    const now = performance.now();
    this.stepMs = now - t0;
    if (!this.job && !this.queue.length) return true;
    // Nothing new to show: a chunk still in flight, or chunks of the ring, which is out of sight.
    if (!this.unshown) return false;
    // Where drawing the map is itself slow, finished chunks are shown a few at a time.
    const more = (!!this.job && !this.job.ring) || this.queue.some((q) => !q.ring);
    return showLanded(more, this.stageMs >= SLOW_STAGE_MS, now - this.drawnAt, LAND_BATCH_MS);
  }

  /** Drop the chunk being painted: what it was painting from has changed. It is still missing or stale, so it is queued again. */
  private cancelJob() {
    if (!this.job) return;
    this.recycle(this.job.canvas);
    this.job = null;
  }

  /**
   * On a machine that draws canvases on the CPU, make `c` do the drawing it has queued now, so a stage's cost falls
   * in its own frame. Chrome queues canvas calls and runs them when the canvas is next read, which was the frame that
   * shows the finished chunk: that one frame then paid for the whole chunk. Using the canvas as a source runs the
   * queue without reading pixels back. A machine with a graphics card (cheap stages) is left alone.
   */
  private settle(c: AnyCanvas) {
    if (this.stageMs < SLOW_STAGE_MS) return;
    if (!this.probe) this.probe = makeCanvas(1, 1);
    ctx2d(this.probe).drawImage(c as CanvasImageSource, 0, 0, 1, 1, 0, 0, 1, 1);
  }

  private recycle(c: AnyCanvas) {
    if (!this.spare) this.spare = c;
    else c.width = c.height = 0;
  }

  /**
   * Paint queued chunks, a stage at a time, until one more stage would overrun the budget counted from `t0`
   * (`force`: one stage runs whatever the budget). Returns how many chunks of the view landed (the ring is out of sight).
   */
  private advance(t0: number, budgetMs: number, force: boolean): number {
    let landed = 0;
    let ran = 0;
    const limit = this.filling ? Math.max(budgetMs, FILL_BUDGET_MS) : budgetMs;
    for (;;) {
      const spent = performance.now() - t0;
      if (!this.job) {
        const next = this.queue[0];
        if (!next) break;
        const ch = this.chunks.get(next.key);
        if ((ch && !ch.stale) || (this.failedAt.get(next.key) ?? -Infinity) > this.frame - RETRY_FRAMES) {
          this.queue.shift();
          continue;
        }
        // The ring is painted ahead of need, with time to spare only.
        if (next.ring && spent >= budgetMs * 0.6 && !(force && !ran)) break;
        this.queue.shift();
        const canvas = this.spare ?? makeCanvas(CHUNK, CHUNK);
        this.spare = null;
        const out = { awaits: null };
        this.job = { ...next, canvas, out, artEpoch: cityArtEpoch(), terrainEpoch: terrainArtEpoch(), steps: this.paintChunk(canvas, next.lv, next.cx, next.cy, out) };
      }
      const job: Job = this.job;
      if (!stageFits(ran, force, spent, this.stageMs, job.ring ? budgetMs : limit)) break;
      const s0 = performance.now();
      let done = false;
      try {
        done = !!job.steps.next().done;
        if (done) {
          this.land(job);
          if (!job.ring) landed++;
        }
      } catch (e) {
        // Never leave a half-drawn or blank chunk marked as drawn: drop it, free memory, and try again shortly.
        this.job = null;
        if (done) this.dropChunk(job.key);
        else this.recycle(job.canvas);
        this.failedAt.set(job.key, this.frame);
        this.failures++;
        if (this.failures <= 3) console.warn('legatum: terrain chunk', job.key, 'failed:', e);
      }
      ran++;
      this.stageMs = Math.max(performance.now() - s0, this.stageMs * 0.9);
    }
    return landed;
  }

  /** A painted chunk takes its place in the cache: a repaint swaps canvases, so the old picture shows until the new one is whole. */
  private land(job: Job) {
    this.job = null;
    let ch = this.chunks.get(job.key);
    if (ch) {
      const old = ch.canvas;
      old.removeEventListener?.('contextrestored', this.onChunkRestored);
      ch.canvas = job.canvas;
      ch.canvas.addEventListener?.('contextrestored', this.onChunkRestored);
      this.recycle(old);
    } else {
      job.canvas.addEventListener?.('contextrestored', this.onChunkRestored);
      ch = { canvas: job.canvas, level: job.lv, cx: job.cx, cy: job.cy, stale: false, used: this.frame, awaits: null, byArt: false };
      this.chunks.set(job.key, ch);
    }
    if (ch.byArt) this.artRenders++;
    ch.stale = false;
    ch.byArt = false;
    ch.awaits = job.out.awaits;
    ch.used = this.frame;
    this.renders++;
    // Sprites or lazy terrain textures that arrived while the chunk was being painted: it may have drawn without one.
    if (ch.awaits && (job.artEpoch !== cityArtEpoch() || job.terrainEpoch !== terrainArtEpoch())) {
      if (job.artEpoch !== cityArtEpoch()) for (const key of cityArtArrivals(job.artEpoch)) ch.awaits.delete(key);
      if (job.terrainEpoch !== terrainArtEpoch()) for (const key of terrainArtSettlements(job.terrainEpoch)) ch.awaits.delete(key);
      if (!ch.awaits.size) ch.stale = ch.byArt = true;
    }
    this.failedAt.delete(job.key);
    // Every chunk is opaque, so a transparent centre means the platform did not give the canvas a backing store.
    // A readback stalls the GPU, so only one chunk in BLANK_CHECK_EVERY is sampled; a blank one audits the rest of the level.
    if (this.renders % BLANK_CHECK_EVERY === 0 && this.isBlank(ch)) {
      this.auditAll = true;
      throw new Error('blank chunk');
    }
  }

  /**
   * Paints one chunk onto `canvas`, yielding between stages so `advance` can stop at a frame's budget. The scratch
   * canvases belong to the chunk in flight, so only one is painted at a time.
   */
  private *paintChunk(canvas: AnyCanvas, lv: number, cx: number, cy: number, out: { awaits: Set<string> | null }): Generator<void, void, void> {
    const s = scaleOf(lv);
    const cw = CHUNK / s;
    const x0 = cx * cw;
    const y0 = cy * cw;
    const g = ctx2d(canvas);
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.globalAlpha = 1;
    g.globalCompositeOperation = 'source-over';
    g.clearRect(0, 0, CHUNK, CHUNK);
    const world = (c: Ctx2D) => c.setTransform(s, 0, 0, s, -x0 * s, -y0 * s);
    const S = this.style;
    const b = this.bounds;
    const off = x0 + cw < b.minX - HEX_SIZE || y0 + cw < b.minY - HEX_SIZE || x0 > b.maxX + HEX_SIZE || y0 > b.maxY + HEX_SIZE;
    // Feature sprites and sprawling walled metropolises reach past one hex, so gather a wide enough ring.
    const m = getTerrainVariant() === 'current' ? 84 : this.organic ? Math.max(84, HEX_SIZE + ORGANIC_REACH) : 84;
    const tiles = off ? [] : tilesInRect(x0 - m, y0 - m, x0 + cw + m, y0 + cw + m, this.w, this.h);
    const anyExplored = tiles.some((i) => this.tiles[i].explored);
    // CSS px per world px this chunk is drawn for (the stand-in pretends to be seen at a typical zoom).
    const zoom = lv === STANDIN ? STANDIN_ZOOM : s / this.dpr;
    this.chunkZoom = zoom;
    const px = 1 / zoom; // one CSS pixel in world units

    if (anyExplored) {
      const sc = this.scratchCanvases();
      const useWaterArt = getTerrainVariant() !== 'current';
      let anyWater = false;
      let anyCoast = false;
      for (const i of tiles) {
        const t = this.tiles[i];
        if (!t.explored) continue;
        if (t.terrain === 'Coast') { anyWater = true; anyCoast = true; break; }
        if (t.terrain === 'Ocean') anyWater = true;
      }
      const terrainAwaits: string[] = [];
      world(g);
      // 1. Deep water: base tone, world-space painterly ocean watercolor (only where water is present), and subtle macro mottle.
      g.fillStyle = S.deep;
      g.fillRect(x0, y0, cw, cw);
      let oceanTex: HTMLImageElement | undefined;
      if (anyWater && useWaterArt) {
        oceanTex = requestTerrainTexture('Ocean');
        if (oceanTex) {
          const oceanPat = this.pattern(g, terrainTextureKey('Ocean'), () => oceanTex!);
          if (oceanPat) {
            g.globalAlpha = 0.92 * this.artFade;
            g.fillStyle = oceanPat;
            g.fillRect(x0, y0, cw, cw);
            g.globalAlpha = 1;
          }
        } else if (terrainTexturePending('Ocean')) {
          terrainAwaits.push(terrainTextureKey('Ocean'));
        }
      }
      if (anyWater) {
        const mot = this.pattern(g, 'mottle', mottleCanvas);
        if (mot) {
          mot.setTransform(new DOMMatrix([4, 0, 0, 4, 0, 0]));
          g.globalCompositeOperation = S.mottleBlend;
          g.globalAlpha = S.seaMottle * (oceanTex ? 0.55 : 1);
          g.fillStyle = mot;
          g.fillRect(x0, y0, cw, cw);
          g.globalCompositeOperation = 'source-over';
          g.globalAlpha = 1;
        }
      }
      // 2. Shallows: only needed when the chunk (or its margin) contains explored Coast tiles.
      if (anyCoast) {
        const coastTex = useWaterArt && this.soft!.shallowMask ? requestTerrainTexture('Coast') : undefined;
        if (coastTex && this.soft!.shallowMask) {
          if (this.artFade < 1) {
            g.globalAlpha = 0.9 * (1 - this.artFade);
            this.drawSoft(g, this.soft!.shallow, x0, y0, cw);
          }
          const wg = ctx2d(sc.ground);
          wg.setTransform(1, 0, 0, 1, 0, 0);
          wg.globalAlpha = 1;
          wg.globalCompositeOperation = 'source-over';
          wg.clearRect(0, 0, CHUNK, CHUNK);
          wg.setTransform(s, 0, 0, s, -x0 * s, -y0 * s);
          const coastPat = this.pattern(wg, terrainTextureKey('Coast'), () => coastTex);
          if (coastPat) {
            wg.fillStyle = coastPat;
            wg.fillRect(x0, y0, cw, cw);
            wg.globalCompositeOperation = 'destination-in';
            this.drawSoft(wg, this.soft!.shallowMask, x0, y0, cw);
            g.setTransform(1, 0, 0, 1, 0, 0);
            g.globalAlpha = 0.94 * this.artFade;
            g.drawImage(sc.ground as CanvasImageSource, 0, 0);
            world(g);
          }
        } else {
          if (useWaterArt && this.soft!.shallowMask && terrainTexturePending('Coast')) {
            terrainAwaits.push(terrainTextureKey('Coast'));
          }
          g.globalAlpha = 0.9;
          this.drawSoft(g, this.soft!.shallow, x0, y0, cw);
        }
        g.globalAlpha = 1;
      }

      // 3. Coastline mask, shoreline shallows/foam, coast ink and cartographic swell lines.
      this.coastPixels(sc.mask, sc.lines, x0, y0, s);
      g.setTransform(1, 0, 0, 1, 0, 0);
      g.drawImage(sc.lines as CanvasImageSource, 0, 0);
      yield this.settle(canvas);
      this.chunkZoom = zoom;

      // 4-6. Land: color field, relief, mottle, grain, clipped to the mask.
      const lg = ctx2d(sc.land);
      lg.setTransform(1, 0, 0, 1, 0, 0);
      lg.globalCompositeOperation = 'source-over';
      lg.globalAlpha = 1;
      lg.clearRect(0, 0, CHUNK, CHUNK);
      world(lg);
      this.drawSoft(lg, this.soft!.color, x0, y0, cw);
      lg.globalAlpha = S.relief;
      this.drawSoft(lg, this.soft!.relief, x0, y0, cw);
      const lmot = this.pattern(lg, 'mottle', mottleCanvas);
      if (lmot) {
        lmot.setTransform(new DOMMatrix([4, 0, 0, 4, 0, 0]));
        lg.globalCompositeOperation = S.mottleBlend;
        lg.globalAlpha = S.mottle;
        lg.fillStyle = lmot;
        lg.fillRect(x0, y0, cw, cw);
      }
      lg.setTransform(1, 0, 0, 1, 0, 0);
      const grain = this.pattern(lg, 'grain', grainCanvas);
      if (grain) {
        lg.globalCompositeOperation = 'source-over';
        lg.globalAlpha = S.grain;
        lg.fillStyle = grain;
        lg.fillRect(0, 0, CHUNK, CHUNK);
      }
      // Painted open ground: each kind's texture, cut to its biome mask and the explored land.
      const gg = ctx2d(sc.ground);
      for (const [kind, mask] of this.soft!.ground) {
        let texture: HTMLImageElement | undefined;
        if (kind === 'Tundra') {
          if (!tiles.some((i) => this.tiles[i].explored && this.tiles[i].terrain === kind)) continue;
          texture = requestTerrainTexture(kind);
          if (terrainTexturePending(kind)) terrainAwaits.push(terrainTextureKey(kind));
        } else {
          texture = groundTexture(kind);
        }
        if (!texture) continue;
        gg.setTransform(1, 0, 0, 1, 0, 0);
        gg.globalAlpha = 1;
        gg.globalCompositeOperation = 'source-over';
        gg.clearRect(0, 0, CHUNK, CHUNK);
        gg.setTransform(s, 0, 0, s, -x0 * s, -y0 * s);
        const pattern = this.pattern(gg, `ground:${kind}`, () => texture);
        if (!pattern) continue;
        gg.fillStyle = pattern;
        gg.fillRect(x0, y0, cw, cw);
        gg.globalCompositeOperation = 'destination-in';
        this.drawSoft(gg, mask, x0, y0, cw);
        this.drawSoft(gg, this.soft!.groundExtent, x0, y0, cw);
        lg.setTransform(1, 0, 0, 1, 0, 0);
        lg.globalCompositeOperation = 'source-over';
        lg.globalAlpha = 0.9 * this.artFade;
        lg.drawImage(sc.ground as CanvasImageSource, 0, 0);
      }
      // Painted improvement ground (farmland, irrigated valleys, grazed pastures) baked into chunks
      // at near/normal zoom; far tier stays a clean glyph view.
      if (bakesFields(zoom) && this.impGround.length) {
        const rg = ctx2d(sc.rock);
        for (const [codes, kind] of IMP_GROUND_LAYERS) {
          const texture = improvementGroundTexture(kind);
          if (!texture) continue;
          const look = improvementGroundLook(kind);
          const discR = HEX_SIZE * look.reach;
          let any = false;
          for (const i of tiles) {
            if (codes.includes(this.impGround[i])) { any = true; break; }
          }
          if (!any) continue;
          // 1. Soft radial union mask on sc.rock: adjacent matching hexes sum smoothly to 1.0 across
          //    shared edges while outer edges feather softly into open terrain (no hard outlines or pale rings).
          rg.setTransform(1, 0, 0, 1, 0, 0);
          rg.globalAlpha = 1;
          rg.globalCompositeOperation = 'source-over';
          rg.clearRect(0, 0, CHUNK, CHUNK);
          rg.setTransform(s, 0, 0, s, -x0 * s, -y0 * s);
          for (const i of tiles) {
            if (!codes.includes(this.impGround[i])) continue;
            const cx = centerX(i, this.w);
            const cy = centerY(i, this.w);
            const grad = rg.createRadialGradient(cx, cy, discR * look.inner, cx, cy, discR);
            grad.addColorStop(0, 'rgba(0,0,0,1)');
            grad.addColorStop(0.55, `rgba(0,0,0,${look.mid})`);
            grad.addColorStop(1, 'rgba(0,0,0,0)');
            rg.fillStyle = grad;
            rg.beginPath();
            rg.arc(cx, cy, discR, 0, Math.PI * 2);
            rg.fill();
          }
          if (look.edge) {
            // Fields run on across neighbouring farms but stop at the edge of any other tile, so each
            // farmed hex can still be counted: erase the spill over non-farm neighbours, feathered
            // by a few stepped hex outlines either side of the shared edge.
            const cut = new Set<number>();
            for (const i of tiles) {
              if (!codes.includes(this.impGround[i])) continue;
              for (let e = 0; e < 6; e++) {
                const j = neighborIndex(i, e, this.w, this.h);
                if (j >= 0 && !codes.includes(this.impGround[j])) cut.add(j);
              }
            }
            rg.globalCompositeOperation = 'destination-out';
            for (const [rad, alpha] of FIELD_EDGE_FEATHER) {
              rg.globalAlpha = alpha;
              rg.beginPath();
              for (const j of cut) hexPath(rg, centerX(j, this.w), centerY(j, this.w), HEX_SIZE * rad);
              rg.fill();
            }
            rg.globalAlpha = 1;
          }
          rg.globalCompositeOperation = 'destination-in';
          this.drawSoft(rg, this.soft!.groundExtent, x0, y0, cw);

          // 2. World-space tiled painted watercolor texture cut to the soft union mask.
          gg.setTransform(1, 0, 0, 1, 0, 0);
          gg.globalAlpha = 1;
          gg.globalCompositeOperation = 'source-over';
          gg.clearRect(0, 0, CHUNK, CHUNK);
          gg.setTransform(s, 0, 0, s, -x0 * s, -y0 * s);
          const pattern = this.pattern(gg, `imp:${kind}`, () => texture);
          if (!pattern) continue;
          if (typeof DOMMatrix !== 'undefined' && typeof pattern.setTransform === 'function') {
            pattern.setTransform(new DOMMatrix().scale(0.42));
          }
          gg.fillStyle = pattern;
          gg.fillRect(x0, y0, cw, cw);
          gg.setTransform(1, 0, 0, 1, 0, 0);
          gg.globalCompositeOperation = 'destination-in';
          gg.drawImage(sc.rock as CanvasImageSource, 0, 0);

          lg.setTransform(1, 0, 0, 1, 0, 0);
          lg.globalCompositeOperation = 'source-over';
          lg.globalAlpha = look.alpha * this.artFade;
          lg.drawImage(sc.ground as CanvasImageSource, 0, 0);
        }
      }
      lg.globalAlpha = 1;
      lg.setTransform(1, 0, 0, 1, 0, 0);
      if (this.soft!.under) {
        lg.setTransform(s, 0, 0, s, -x0 * s, -y0 * s);
        lg.globalCompositeOperation = 'multiply';
        // Zoomed out the wash steps back so the far marks keep their contrast.
        lg.globalAlpha = (isFar(HEX_SIZE * zoom) ? 0.5 : 1) * this.artFade;
        this.drawSoft(lg, this.soft!.under, x0, y0, cw);
        lg.setTransform(1, 0, 0, 1, 0, 0);
      }
      if (this.relief.size) {
        lg.setTransform(s, 0, 0, s, -x0 * s, -y0 * s);
        lg.globalCompositeOperation = 'source-over';
        lg.globalAlpha = this.artFade;
        lg.imageSmoothingEnabled = true;
        lg.imageSmoothingQuality = 'high';
        const hit = [...this.relief.values()].filter(({ patch: p }) => !(p.x0 > x0 + cw || p.y0 > y0 + cw || p.x0 + p.w / p.scale < x0 || p.y0 + p.h / p.scale < y0));
        for (const { patch: p, canvas: rc } of hit) lg.drawImage(rc as CanvasImageSource, p.x0, p.y0, p.w / p.scale, p.h / p.scale);
        // Crisp rock detail at device resolution, multiplied over the rock only.
        const detail = hit.length ? this.rockPattern(sc.ground) : null;
        if (detail) {
          const gg = ctx2d(sc.ground);
          gg.setTransform(1, 0, 0, 1, 0, 0);
          gg.globalAlpha = 1;
          gg.globalCompositeOperation = 'source-over';
          gg.clearRect(0, 0, CHUNK, CHUNK);
          gg.setTransform(s, 0, 0, s, -x0 * s, -y0 * s);
          gg.fillStyle = detail;
          gg.fillRect(x0, y0, cw, cw);
          // Cut to the union of every range's rock at once. One destination-in per range kept only where they all
          // overlap (each also clears outside its own box), so a chunk reached by two ranges lost its detail in a
          // hard-edged box and a range broke at the chunk edge.
          const rg = ctx2d(sc.rock);
          rg.setTransform(1, 0, 0, 1, 0, 0);
          rg.globalAlpha = 1;
          rg.globalCompositeOperation = 'source-over';
          rg.clearRect(0, 0, CHUNK, CHUNK);
          rg.setTransform(s, 0, 0, s, -x0 * s, -y0 * s);
          for (const { patch: p, rock } of hit) rg.drawImage(rock as CanvasImageSource, p.x0, p.y0, p.w / p.scale, p.h / p.scale);
          gg.setTransform(1, 0, 0, 1, 0, 0);
          gg.globalCompositeOperation = 'destination-in';
          gg.drawImage(sc.rock as CanvasImageSource, 0, 0);
          gg.globalCompositeOperation = 'source-over';
          lg.setTransform(1, 0, 0, 1, 0, 0);
          lg.globalCompositeOperation = 'multiply';
          lg.drawImage(sc.ground as CanvasImageSource, 0, 0);
          lg.globalCompositeOperation = 'source-over';
        }
        lg.setTransform(1, 0, 0, 1, 0, 0);
      }
      lg.globalAlpha = 1;
      lg.globalCompositeOperation = 'destination-in';
      lg.drawImage(sc.mask as CanvasImageSource, 0, 0);
      lg.globalCompositeOperation = 'source-over';
      g.drawImage(sc.land as CanvasImageSource, 0, 0);
      yield this.settle(canvas);
      this.chunkZoom = zoom;

      world(g);
      // 7. Grid: each shared edge once, land edges darker than sea edges. Organic terrain draws it over
      // its art instead (a faint overlay, now the only grid line), so tiles still read inside a wood.
      if (!this.regions) this.drawGrid(g, tiles, px);
      // 8-9. Glyphs, rivers and towns.
      this.drawGlyphs(g, tiles);
      if (this.regions) {
        this.drawOrganic(g, tiles, s);
        this.drawGrid(g, tiles, px);
      }
      drawRivers(g, this.rivers, x0, y0, x0 + cw, y0 + cw, S, px);
      yield this.settle(canvas);
      this.chunkZoom = zoom;
      // Remembered towns and loose improvement pieces sit under the fog wash with their land; those in sight draw after the territory tint.
      this.drawLoosePieces(g, tiles, false);
      const waiting = traceCityArt(() => this.drawTowns(g, tiles, s, false));
      // 10. Fog: desaturate and wash explored-but-unseen hexes.
      const fog = new Path2D();
      let anyFog = false;
      for (const i of tiles) {
        const t = this.tiles[i];
        if (t.explored && !t.visible) {
          hexPath(fog, centerX(i, this.w), centerY(i, this.w), HEX_SIZE + 0.5 * K);
          anyFog = true;
        }
      }
      if (anyFog) {
        g.globalCompositeOperation = 'saturation';
        g.globalAlpha = S.fog.desat;
        g.fillStyle = '#808080';
        g.fill(fog);
        g.globalCompositeOperation = S.fog.blend;
        g.globalAlpha = S.fog.alpha;
        g.fillStyle = S.fog.tint;
        g.fill(fog);
        g.globalCompositeOperation = 'source-over';
        g.globalAlpha = 1;
      }
      yield this.settle(canvas);
      this.chunkZoom = zoom;
      // 11. Current territory above the fog tint; the later hatch still marks unseen land.
      this.drawTerritory(g, tiles, x0, y0, s, px);
      this.drawLoosePieces(g, tiles, true);
      // Towns in sight above the territory tint: under it a town came out paler than the farms round it (improvements are
      // drawn later, in screen space), and at a 0.18 seat-colour tint a grown city read as a few grey roofs.
      for (const k of traceCityArt(() => this.drawTowns(g, tiles, s, true))) waiting.add(k);
      for (const k of terrainAwaits) waiting.add(k);
      out.awaits = waiting.size ? waiting : null;
      // 12. Fog hatch and the edge of current vision.
      if (anyFog) {
        const hatch = this.pattern(g, `hatch:${S.fog.hatch}`, () => hatchTile(S.fog.hatch, Math.round(6 * this.dpr), 1));
        if (hatch) {
          hatch.setTransform(new DOMMatrix([1 / s, 0, 0, 1 / s, 0, 0]));
          g.globalAlpha = S.fog.hatchAlpha;
          g.fillStyle = hatch;
          g.fill(fog);
          g.globalAlpha = 1;
        }
        this.drawSightEdge(g, tiles, px);
      }
    }

    if (anyExplored) {
      yield this.settle(canvas);
      this.chunkZoom = zoom;
    }
    // 13. The unexplored veil (and everything off the map): the chunk minus explored hexes.
    // Organic terrain removes the explored hexes as one union, so a chunk inside the map whose every hex in
    // reach is explored has an empty veil: skip its fill, blur and blit, a third of a chunk's cost on a
    // machine that draws canvases on the CPU (most of a late game's map is such chunks).
    if (!this.veilIsEmpty(x0, y0, cw, s)) {
      const sc = this.scratchCanvases();
      const bg = ctx2d(sc.band);
      bg.setTransform(1, 0, 0, 1, 0, 0);
      bg.globalCompositeOperation = 'source-over';
      bg.globalAlpha = 1;
      bg.clearRect(0, 0, CHUNK + 2 * PAD, CHUNK + 2 * PAD);
      bg.setTransform(s, 0, 0, s, -x0 * s + PAD, -y0 * s + PAD);
      const veil = new Path2D();
      const m = (PAD + 8) / s;
      veil.rect(x0 - m, y0 - m, cw + 2 * m, cw + 2 * m);
      // Classic: each explored hex is a hole slightly smaller than the hex, so a thin sliver of veil stays
      // between explored hexes and, once blurred, rules a soft pale line along every hex edge over the art.
      // Organic terrain removes the explored hexes as one overlapping union instead (overlapping holes in
      // one path would fill again), so a wood or a range is not ruled into tiles; only the faint grid line,
      // drawn under the art, remains.
      if (!this.organic) for (const i of tiles) if (this.tiles[i].explored) hexPath(veil, centerX(i, this.w), centerY(i, this.w), HEX_SIZE - 0.6, true);
      bg.fillStyle = S.unexplored;
      bg.fill(veil, 'nonzero');
      const unx = this.pattern(bg, `unx:${S.id}`, () => unexploredTile(S, this.dpr));
      if (unx) {
        unx.setTransform(new DOMMatrix([1 / s, 0, 0, 1 / s, 0, 0]));
        bg.fillStyle = unx;
        bg.fill(veil, 'nonzero');
      }
      if (this.organic) {
        const known = new Path2D();
        for (const i of tiles) if (this.tiles[i].explored) hexPath(known, centerX(i, this.w), centerY(i, this.w), HEX_SIZE + 0.6);
        bg.globalCompositeOperation = 'destination-out';
        bg.fillStyle = '#000';
        bg.fill(known, 'nonzero');
        bg.globalCompositeOperation = 'source-over';
      }
      if (anyExplored && canvasFilterSupported()) blurCanvas(sc.band, S.unexploredBlur * this.dpr);
      g.setTransform(1, 0, 0, 1, 0, 0);
      g.drawImage(sc.band as CanvasImageSource, PAD, PAD, CHUNK, CHUNK, 0, 0, CHUNK, CHUNK);
    }
    if (anyExplored) {
      // 14. A crisp line where the known world meets the unknown.
      world(g);
      this.drawKnownEdge(g, tiles, px);
    }
    // Read a pixel back so the canvas finishes its pending work now. The Mac's WKWebView (Metal, OffscreenCanvas) defers
    // canvas operations, and a chunk is built from scratch canvases (land, mask, coast lines, band, blur temp) that the next
    // chunk overwrites in the same frame: unless this chunk's deferred draws have run first, it shows a rectangle of the
    // next chunk's coast, water on land (playtest 8.9.4: "random water elements where they shouldn't be", T36). Without the
    // readback about half of the fresh loads in real WebKit on a Mac show it, with it none of 11 did (tools/ui/webkit-mac).
    if (flushDeferredChunkDraws) g.getImageData(0, 0, 1, 1);
    else this.settle(canvas);
  }

  /** Whether the unexplored veil of the chunk at `x0, y0` (world size `cw`, scale `s`) has nothing in it, blur reach included. */
  private veilIsEmpty(x0: number, y0: number, cw: number, s: number): boolean {
    if (!this.organic) return false; // the classic veil keeps a sliver between explored hexes
    const b = this.bounds;
    // How far the blur can carry veil into the chunk, in world units.
    const reach = (3 * this.style.unexploredBlur * this.dpr + 2) / s;
    // Every row covers x from half a hex inside the bounds, and the rows' points leave y uncovered for half a hex size.
    if (x0 - reach < b.minX + HEX_W / 2 || x0 + cw + reach > b.maxX - HEX_W / 2) return false;
    if (y0 - reach < b.minY + HEX_SIZE / 2 || y0 + cw + reach > b.maxY - HEX_SIZE / 2) return false;
    const m = reach + HEX_SIZE;
    return tilesInRect(x0 - m, y0 - m, x0 + cw + m, y0 + cw + m, this.w, this.h).every((i) => this.tiles[i].explored);
  }

  /** The edge of current vision. */
  private drawSightEdge(g: Ctx2D, tiles: number[], px: number) {
    g.beginPath();
    this.edges(g, tiles, (i) => this.tiles[i].visible, (nb) => nb >= 0 && this.tiles[nb].explored);
    g.strokeStyle = this.style.fog.edge;
    g.lineWidth = px;
    g.stroke();
  }

  /** Where the known world meets the unknown. */
  private drawKnownEdge(g: Ctx2D, tiles: number[], px: number) {
    g.beginPath();
    this.edges(g, tiles, (i) => this.tiles[i].explored, () => true);
    g.strokeStyle = this.style.unexploredEdge;
    g.lineWidth = px;
    g.stroke();
  }

  /** Adds boundary edges of tiles where `inside` holds and the neighbor does not (and `want(nb)`). */
  private edges(g: Ctx2D, tiles: number[], inside: (i: number) => boolean, want: (nb: number) => boolean) {
    for (const i of tiles) {
      if (!inside(i)) continue;
      const cx = centerX(i, this.w);
      const cy = centerY(i, this.w);
      for (let e = 0; e < 6; e++) {
        const nb = neighborIndex(i, e, this.w, this.h);
        if (nb >= 0 && inside(nb)) continue;
        if (!want(nb)) continue;
        const a = CORNERS[e];
        const b = CORNERS[(e + 1) % 6];
        g.moveTo(cx + a[0] * HEX_SIZE, cy + a[1] * HEX_SIZE);
        g.lineTo(cx + b[0] * HEX_SIZE, cy + b[1] * HEX_SIZE);
      }
    }
  }

  private coastPixels(maskC: AnyCanvas, linesC: AnyCanvas, x0: number, y0: number, s: number) {
    const mg = ctx2d(maskC);
    const lgc = ctx2d(linesC);
    const mask = mg.createImageData(CHUNK, CHUNK);
    const lines = lgc.createImageData(CHUNK, CHUNK);
    const m32 = new Uint32Array(mask.data.buffer);
    const l8 = lines.data;
    const S = this.style;
    const [dx, dy] = displacementTiles();
    const f = this.field;
    const fw = this.fw;
    const fh = this.fh;
    const fx0 = this.fx0;
    const fy0 = this.fy0;
    const es = this.edgeSum;
    const W1 = fw + 1;
    const inv = 1 / s;
    const SIG = COAST_SIGMA;
    const P0 = COAST_LEVEL;
    const DSC = COAST_SHIFT;
    const coastW = Math.max(S.coastWidth * K * s, 0.9);
    const foamW = 4.6 * K * s;
    const r1a = 5 * K * s;
    const r1b = Math.max(5.8 * K * s, r1a + 0.6);
    const r2a = 10 * K * s;
    const r2b = Math.max(10.7 * K * s, r2a + 0.5);
    const [cr, cg, cb] = hexToRgb(S.coast);
    const [wr, wg, wb] = hexToRgb(S.waveLine);
    const fr = 234, fg = 243, fb = 239; // warm seafoam-vellum shallows wash
    const wA = S.waveAlpha;
    const WHITE = 0xffffffff;
    const fieldAt = (x: number, y: number) => {
      const gx = (x - fx0) / G;
      const gy = (y - fy0) / G;
      let xi = Math.floor(gx);
      let yi = Math.floor(gy);
      let tx = gx - xi;
      let ty = gy - yi;
      if (xi < 0) {
        xi = 0;
        tx = 0;
      } else if (xi >= fw - 1) {
        xi = fw - 2;
        tx = 1;
      }
      if (yi < 0) {
        yi = 0;
        ty = 0;
      } else if (yi >= fh - 1) {
        yi = fh - 2;
        ty = 1;
      }
      const o = yi * fw + xi;
      const a = f[o];
      const b = f[o + 1];
      const c = f[o + fw];
      const d = f[o + fw + 1];
      return a + (b - a) * tx + (c - a) * ty + (a - b - c + d) * tx * ty;
    };
    const B = 16;
    const clamp01 = (v: number) => (v < 0 ? 0 : v > 1 ? 1 : v);
    // Most pixels near a coast are still plainly land or plainly sea: past `aHi` the mask is full and no line is
    // drawn, under `aLo` nothing is drawn at all (the same result the full formula gives, without its noise and
    // probit lookups). A block whose field cells all lie on one side is settled without visiting its pixels.
    const dsOf = (a: number) => SIG * (probit(a) - P0) * s;
    const reach = Math.max(coastW, r1b, r2b, foamW);
    const aHi = coastBound(dsOf, 0.5 + 1e-3, true);
    const aLo = coastBound(dsOf, -0.5 - reach - 1e-3, false);
    const half = DSC * displacementReach(dx, dy);
    const Q = 4;
    // Settles a square of pixels when every field value its pixels can read (its world box, widened by the
    // displacement's reach) lies on one side: all land (the mask filled) or all open sea (nothing drawn).
    const settled = (px: number, py: number, size: number): boolean => {
      const c0 = Math.min(fw - 1, Math.max(0, Math.floor((x0 + px * inv - half - fx0) / G)));
      const c1 = Math.min(fw - 1, Math.max(0, Math.floor((x0 + (px + size) * inv + half - fx0) / G) + 1));
      const r0 = Math.min(fh - 1, Math.max(0, Math.floor((y0 + py * inv - half - fy0) / G)));
      const r1 = Math.min(fh - 1, Math.max(0, Math.floor((y0 + (py + size) * inv + half - fy0) / G) + 1));
      let lo = Infinity;
      let hi = -Infinity;
      for (let r = r0; r <= r1; r++)
        for (let c = c0, o = r * fw + c0; c <= c1; c++, o++) {
          const v = f[o];
          if (v < lo) lo = v;
          if (v > hi) hi = v;
        }
      if (hi <= aLo) return true;
      if (lo < aHi) return false;
      for (let y = py; y < py + size; y++) m32.fill(WHITE, y * CHUNK + px, y * CHUNK + px + size);
      return true;
    };
    for (let by = 0; by < CHUNK; by += B) {
      for (let bx = 0; bx < CHUNK; bx += B) {
        const wxa = x0 + bx * inv;
        const wya = y0 + by * inv;
        const wxb = x0 + (bx + B) * inv;
        const wyb = y0 + (by + B) * inv;
        const ga = Math.max(0, Math.floor((wxa - fx0) / G) - 4);
        const gb = Math.min(fw, Math.ceil((wxb - fx0) / G) + 4);
        const ha = Math.max(0, Math.floor((wya - fy0) / G) - 4);
        const hb = Math.min(fh, Math.ceil((wyb - fy0) / G) + 4);
        const edgeCells = gb > ga && hb > ha ? es[hb * W1 + gb] - es[ha * W1 + gb] - es[hb * W1 + ga] + es[ha * W1 + ga] : 0;
        if (edgeCells === 0) {
          const full = fieldAt((wxa + wxb) / 2, (wya + wyb) / 2) > 0.5 ? WHITE : 0;
          if (full)
            for (let y = by; y < by + B; y++) m32.fill(full, y * CHUNK + bx, y * CHUNK + bx + B);
          continue;
        }
        if (settled(bx, by, B)) continue;
        // The same test on each quarter of the block's side, then pixel by pixel in what is left.
        for (let qy = by; qy < by + B; qy += Q) {
          for (let qx = bx; qx < bx + B; qx += Q) {
            if (settled(qx, qy, Q)) continue;
            for (let y = qy; y < qy + Q; y++) {
              const wy = y0 + (y + 0.5) * inv;
              for (let x = qx; x < qx + Q; x++) {
                const wx = x0 + (x + 0.5) * inv;
                const ox = (sampleTile(dx, wx / 2, wy / 2) - 0.5) * DSC;
                const oy = (sampleTile(dy, wx / 2, wy / 2) - 0.5) * DSC;
                const a = fieldAt(wx + ox, wy + oy);
                if (a <= aLo) continue;
                if (a >= aHi) {
                  m32[y * CHUNK + x] = WHITE;
                  continue;
                }
                const ds = SIG * (probit(a) - P0) * s; // device px, positive on land
                const mA = clamp01(0.5 + ds);
                const k = y * CHUNK + x;
                if (mA > 0) {
                  const v = Math.round(mA * 255);
                  m32[k] = (v << 24) | 0x00ffffff;
                }
                if (ds > 1) continue;
                const coast = clamp01(0.5 + ds + coastW) - mA;
                // Organic spatial modulation from the shoreline displacement noise: softens offshore
                // contour lines into broken engraved waterlines and pools sunlit seafoam in coves.
                const nMod = clamp01(0.5 + (ox + oy) / (DSC * 0.85));
                const foamT = clamp01(1 + (ds + coastW * 0.5) / foamW) * (1 - mA);
                const foam = foamT * foamT * (0.18 + 0.22 * nMod);
                const swellFade = 0.35 + 0.65 * nMod;
                const ring = ((clamp01(0.5 + ds + r1b) - clamp01(0.5 + ds + r1a)) * 0.62
                  + (clamp01(0.5 + ds + r2b) - clamp01(0.5 + ds + r2a)) * 0.3) * wA * swellFade;
                const rfA = ring + (1 - ring) * foam;
                const al = coast + (1 - coast) * rfA;
                if (al <= 0.004) continue;
                const invAl = 1 / al;
                const fW = foam * (1 - ring) * (1 - coast);
                const rW = ring * (1 - coast);
                const o = 4 * k;
                l8[o] = (cr * coast + wr * rW + fr * fW) * invAl;
                l8[o + 1] = (cg * coast + wg * rW + fg * fW) * invAl;
                l8[o + 2] = (cb * coast + wb * rW + fb * fW) * invAl;
                l8[o + 3] = al * 255;
              }
            }
          }
        }
      }
    }
    mg.putImageData(mask, 0, 0);
    lgc.putImageData(lines, 0, 0);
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
      const a = this.marksOnly ? this.style.tableGridArt : this.style.gridArt;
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

  private drawGlyphs(g: Ctx2D, tiles: number[]) {
    const S = this.style;
    const detail = this.chunkZoom > 0.45;
    g.lineCap = 'round';
    g.lineJoin = 'round';
    for (const i of tiles) {
      const t = this.tiles[i];
      if (!t.explored || !t.terrain || this.cityAt.has(i)) continue;
      // Every explored forest, hill and mountain belongs to a region: trees and relief are painted there, not glyphs.
      if (this.regions && this.regions.id[i] >= 0) continue;
      const c = i % this.w;
      const r = (i - c) / this.w;
      const rr = (k: number) => rnd(c, r, k);
      const op = t.visible ? 1 : S.fog.glyph;
      g.save();
      g.translate(centerX(i, this.w), centerY(i, this.w));
      g.scale(K, K);
      g.globalAlpha = op;
      const R = 27;
      if ((t.terrain === 'Grassland' || t.terrain === 'Plains' || t.terrain === 'Desert')) {
        if (drawGroundFeature(g, t.terrain as GroundKind, c, r, this.artFade)) { g.restore(); continue; }
      }
      switch (t.terrain) {
        case 'Forest': {
          const n = 6 + Math.floor(rr(1) * 3);
          const trees: [number, number, number][] = [];
          for (let k = 0; k < n; k++) {
            const a = rr(10 + k) * Math.PI * 2;
            const d = Math.sqrt(rr(20 + k)) * R * 0.62;
            trees.push([Math.cos(a) * d, Math.sin(a) * d * 0.85, 3.6 + rr(30 + k) * 2.2]);
          }
          trees.sort((a, b) => a[1] - b[1]);
          g.fillStyle = S.tree.shadow;
          g.beginPath();
          for (const [x, y, tr] of trees) {
            g.moveTo(x + 1.6 + tr, y + 2.2);
            g.ellipse(x + 1.6, y + 2.2, tr, tr * 0.7, 0, 0, Math.PI * 2);
          }
          g.fill();
          for (const [x, y, tr] of trees) {
            g.fillStyle = S.tree.dark;
            g.beginPath();
            g.arc(x, y, tr, 0, Math.PI * 2);
            g.fill();
            g.fillStyle = S.tree.light;
            g.beginPath();
            g.arc(x - tr * 0.3, y - tr * 0.35, tr * 0.55, 0, Math.PI * 2);
            g.fill();
          }
          break;
        }
        case 'Mountains': {
          const peaks: [number, number, number][] = rr(2) < 0.5 ? [[0, 2, 1]] : [[-7, 5, 0.72], [5, 1, 1]];
          for (const [ox, oy, sc] of peaks) {
            const px = ox;
            const py = oy + 8;
            const w = R * 0.78 * sc;
            const h = R * 0.95 * sc;
            const ax = px + (rr(3) - 0.5) * 4;
            const ay = py - h;
            const mx = px + w * 0.08;
            const ridge: [number, number][] = [
              [ax, ay],
              [ax + w * 0.18, ay + h * 0.32],
              [mx + w * 0.1, py - h * 0.3],
              [mx, py],
            ];
            g.fillStyle = S.peak.base;
            g.beginPath();
            g.ellipse(px + 3, py + 1, w * 1.02, 3.2 * sc, 0, 0, Math.PI * 2);
            g.fill();
            g.fillStyle = S.peak.light;
            g.beginPath();
            g.moveTo(px - w, py);
            for (const [x, y] of ridge) g.lineTo(x, y);
            g.closePath();
            g.fill();
            g.fillStyle = S.peak.dark;
            g.beginPath();
            g.moveTo(ridge[0][0], ridge[0][1]);
            for (const [x, y] of ridge) g.lineTo(x, y);
            g.lineTo(px + w, py);
            g.closePath();
            g.fill();
            g.fillStyle = S.peak.snow;
            g.beginPath();
            g.moveTo(ax, ay);
            g.lineTo(ax - w * 0.3, ay + h * 0.32);
            g.lineTo(ax - w * 0.1, ay + h * 0.26);
            g.lineTo(ax + w * 0.02, ay + h * 0.36);
            g.lineTo(ax + w * 0.18, ay + h * 0.32);
            g.closePath();
            g.fill();
            g.strokeStyle = S.peak.line;
            g.lineWidth = 0.9;
            g.beginPath();
            g.moveTo(px - w, py);
            g.lineTo(ax, ay);
            g.lineTo(ax + w * 0.18, ay + h * 0.32);
            g.lineTo(px + w, py);
            g.stroke();
            if (detail) {
              g.lineWidth = 0.7;
              g.globalAlpha = op * 0.55;
              g.beginPath();
              for (let k = 0; k < 4; k++) {
                const tt = 0.3 + k * 0.16;
                const hx = ax + (px + w - ax) * tt;
                const hy = ay + (py - ay) * tt;
                g.moveTo(hx, hy);
                g.lineTo(hx - w * 0.14, hy + h * 0.1);
              }
              g.stroke();
              g.globalAlpha = op;
            }
          }
          break;
        }
        case 'Hills': {
          const hs: [number, number, number][] = [[-8, 6, 0.9], [7, 3, 1.05]];
          if (rr(4) < 0.5) hs.push([-1, -9, 0.75]);
          for (const [ox, oy, sc] of hs) {
            const w = 10 * sc;
            const h = 7 * sc;
            g.beginPath();
            g.moveTo(ox - w, oy);
            g.quadraticCurveTo(ox - w * 0.2, oy - h * 1.5, ox + w, oy);
            g.fillStyle = S.hill.fill;
            g.fill();
            g.strokeStyle = S.hill.line;
            g.lineWidth = 1;
            g.stroke();
            if (detail) {
              g.globalAlpha = op * 0.6;
              g.lineWidth = 0.8;
              g.beginPath();
              for (let k = 0; k < 3; k++) {
                const hx = ox + w * (0.1 + k * 0.28);
                const hy = oy - h * (0.62 - k * 0.2);
                g.moveTo(hx, hy);
                g.lineTo(hx + 1.2, oy - 0.8);
              }
              g.stroke();
              g.globalAlpha = op;
            }
          }
          break;
        }
        case 'Desert': {
          g.globalAlpha = op * 0.9;
          g.strokeStyle = S.dune;
          g.lineWidth = 1;
          g.beginPath();
          for (let k = 0; k < 3; k++) {
            const ox = (rr(40 + k) - 0.5) * R;
            const oy = (k - 1) * 9 + (rr(50 + k) - 0.5) * 4;
            g.moveTo(ox - 8, oy);
            g.quadraticCurveTo(ox - 4, oy - 4, ox, oy);
            g.quadraticCurveTo(ox + 4, oy + 4, ox + 8, oy);
          }
          g.stroke();
          break;
        }
        case 'Tundra': {
          g.fillStyle = S.snow;
          g.beginPath();
          for (let k = 0; k < 3; k++) {
            const ox = (rr(60 + k) - 0.5) * R * 1.1;
            const oy = (rr(70 + k) - 0.5) * R * 0.9;
            const rx = 4 + rr(80 + k) * 4;
            g.moveTo(ox + rx, oy);
            g.ellipse(ox, oy, rx, 1.6, 0, 0, Math.PI * 2);
          }
          g.fill();
          break;
        }
        case 'Grassland':
        case 'Plains': {
          if (!detail) break;
          const n = t.terrain === 'Grassland' ? 4 : 3;
          g.globalAlpha = op * 0.8;
          g.strokeStyle = t.terrain === 'Grassland' ? S.tuft.grass : S.tuft.plains;
          g.lineWidth = 0.9;
          g.beginPath();
          for (let k = 0; k < n; k++) {
            const tx = (rr(90 + k) - 0.5) * R * 1.1;
            const ty = (rr(100 + k) - 0.5) * R;
            g.moveTo(tx - 2, ty);
            g.lineTo(tx - 3, ty - 3);
            g.moveTo(tx, ty);
            g.lineTo(tx, ty - 4);
            g.moveTo(tx + 2, ty);
            g.lineTo(tx + 3, ty - 3);
          }
          g.stroke();
          break;
        }
        case 'Ocean': {
          // Painted ocean watercolor replaces the isolated vector squiggle; keep it in ?terrain=current or as fallback.
          if ((getTerrainVariant() !== 'current' && waterTexture('Ocean')) || rr(5) >= 0.22) break;
          const ox = (rr(6) - 0.5) * R * 0.8;
          const oy = (rr(7) - 0.5) * R * 0.6;
          g.strokeStyle = S.wave;
          g.lineWidth = 1;
          g.beginPath();
          g.moveTo(ox - 7, oy);
          g.quadraticCurveTo(ox - 3.5, oy - 3, ox, oy);
          g.quadraticCurveTo(ox + 3.5, oy + 3, ox + 7, oy);
          g.stroke();
          break;
        }
      }
      g.restore();
    }
  }

  /** A standing Lumber Mill drawn into its forest at this level (where the foreground hides its disc). */
  private millWood(tile: number): boolean {
    return this.impGround[tile] === IMP_LUMBER && this.tiles[tile].terrain === 'Forest' && bakesFields(this.chunkZoom);
  }

  /** A standing Mine on Hills drawn into its hills at this level (where the foreground hides its disc). */
  private loosePieceLayout(tile: number, shift: number): MineSpot[] | null {
    if (!bakesFields(this.chunkZoom)) return null;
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

  /**
   * Land improvements drawn as loose pieces (Mines/Deep Mines on Hills, Quarries/Deep Quarries, Pastures/Ranches,
   * Saltpetre Works). Like towns, those in sight are drawn above the territory tint; remembered ones sit under the
   * fog wash with their land.
   */
  private drawLoosePieces(g: Ctx2D, tiles: number[], sight: boolean) {
    // Only the organic terrain draws loose improvement pieces; elsewhere the disc stays (improvementArt.ts::fieldsOnly).
    if (!this.regions || !bakesFields(this.chunkZoom)) return;
    const spots: { x: number; y: number; spot: MineSpot }[] = [];
    for (const i of tiles) {
      if (this.tiles[i].visible !== sight) continue;
      const layout = this.loosePieceLayout(i, this.millShift(i));
      if (!layout?.length) continue;
      const cx = centerX(i, this.w), cy = centerY(i, this.w);
      for (const spot of layout) spots.push({ x: cx + spot.dx, y: cy + spot.dy, spot });
    }
    if (!spots.length) return;
    spots.sort((a, b) => a.y - b.y);
    g.save();
    g.imageSmoothingEnabled = true;
    g.imageSmoothingQuality = 'high';
    g.globalAlpha = (sight ? 1 : this.style.fog.glyph) * this.artFade;
    // Each piece's foot sits at its spot; the sprites carry their own contact shadows.
    for (const { x, y, spot: { piece: p } } of spots) g.drawImage(p.img, x - p.w / 2, y - p.h, p.w, p.h);
    g.restore();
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
    this.chunkZoom = cam.zoom;
    if (!this.regions || !bakesFields(cam.zoom)) return;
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

  /** Painted trees anchored on the chunk's tiles, back to front. */
  private drawForest(g: Ctx2D, forest: Forest, tiles: number[], s: number, far: boolean) {
    const picked: number[] = [];
    for (const i of tiles) {
      const l = forest.byTile.get(i);
      if (l) for (const k of l) picked.push(k);
    }
    // No early return on a chunk without tree sprites: a Lumber Mill there still draws its sawmill.
    picked.sort((a, b) => a - b);
    const fog = this.style.fog.glyph;
    g.save();
    g.imageSmoothingEnabled = true;
    g.imageSmoothingQuality = 'high';
    // Lumber Mills stand in the wood itself: a sawmill among the trees, some trees felled into log stacks.
    const piece = (p: MillPiece, x: number, y: number, alpha: number) => {
      g.globalAlpha = alpha;
      // The same soft ground shadow as a tree's, so the piece stands on the forest floor.
      g.fillStyle = 'rgba(46, 52, 30, 0.2)';
      g.beginPath();
      g.ellipse(x + p.w * 0.06, y - p.h * 0.06, p.w * 0.55, p.h * 0.2, 0, 0, Math.PI * 2);
      g.fill();
      g.drawImage(p.img, x - p.w / 2, y - p.h, p.w, p.h);
    };
    const buildings: { y: number; draw: () => void }[] = [];
    const mills = millPiecesReady();
    if (mills) {
      for (const i of tiles) {
        if (!this.millWood(i)) continue;
        const cx = centerX(i, this.w), cy = centerY(i, this.w);
        const alpha = (this.tiles[i].visible ? 1 : fog) * this.artFade;
        const saw = millSawmill(i);
        const foot = cy + saw.h * 0.4;
        const x = cx + this.millShift(i);
        buildings.push({ y: foot, draw: () => piece(saw, x, foot, alpha) });
      }
    }
    buildings.sort((a, b) => a.y - b.y);
    let next = 0;
    for (const k of picked) {
      const tr = forest.trees[k];
      while (next < buildings.length && buildings[next].y <= tr.y) buildings[next++].draw();
      const alpha = (this.tiles[tr.tile].visible ? 1 : fog) * this.artFade;
      if (mills && this.millWood(tr.tile)) {
        // Keyed by the tree's position, so a re-bake after distant land is explored draws the same mill.
        const pick = millTreePick(tr.x, tr.y);
        const role = millTreeRole(tr.x - centerX(tr.tile, this.w), tr.y - centerY(tr.tile, this.w), pick.pick, this.millShift(tr.tile));
        if (role === 'clear') continue;
        if (role === 'logs') {
          const l = millLogs();
          piece(l[pick.log % l.length], tr.x, tr.y + 1, alpha);
          continue;
        }
      }
      drawTree(g, tr, s, far, alpha);
    }
    while (next < buildings.length) buildings[next++].draw();
    g.restore();
  }

  /** The organic forests on the chunk's tiles, from the painted tree library. */
  private drawOrganic(g: Ctx2D, tiles: number[], s: number) {
    if (this.forest) this.drawForest(g, this.forest, tiles, s, this.chunkZoom * 36 < 22);
  }

  /**
   * Towns are painted miniatures chosen by the owner's era and the city's size tier (cityArt.ts). Zoomed out
   * (the same threshold as the seals) the shared far mark replaces the detailed sprite. A sprite that is still
   * decoding is simply skipped: the cache repaints when it arrives, so a town never falls back to a cube.
   */
  private drawTowns(g: Ctx2D, tiles: number[], s: number, inSight: boolean) {
    const far = isFar(HEX_SIZE * this.chunkZoom);
    for (const i of tiles) {
      const ci = this.cityAt.get(i);
      const t = this.tiles[i];
      if (!ci || !t.explored || this.hold.towns.has(i) || t.visible !== inSight) continue;
      g.save();
      g.translate(centerX(i, this.w), centerY(i, this.w));
      g.globalAlpha = t.visible ? 1 : 0.75;
      this.drawTown(g, i, ci, s, far);
      g.restore();
    }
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
      this.drawTown(g, i, ci, cam.zoom * dpr, this.townIsMark(i) ?? far);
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

  /** Whether the land shows town `i` as its far mark: its chunk may be painted for another zoom than the view's (a cached level standing in). Null where no chunk shows. */
  private townIsMark(i: number): boolean | null {
    const at = (lv: number) => { const cw = CHUNK / scaleOf(lv); return `${lv}:${Math.floor(centerX(i, this.w) / cw)}:${Math.floor(centerY(i, this.w) / cw)}`; };
    const lv = shownLevel(this.chunks, this.curLevel, this.under, STANDIN, at);
    return lv === null ? null : isFar(HEX_SIZE * (lv === STANDIN ? STANDIN_ZOOM : LEVELS[lv] / this.dpr));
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

  private drawTerritory(g: Ctx2D, tiles: number[], x0: number, y0: number, s: number, px: number) {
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
    // The blur scratch canvas is sized for a single painted chunk.
    const blur = !this.marksOnly && S.border.blur > 0 && canvasFilterSupported();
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
      if (blur) {
        const sc = this.scratchCanvases();
        const bg = ctx2d(sc.band);
        bg.setTransform(1, 0, 0, 1, 0, 0);
        bg.globalCompositeOperation = 'source-over';
        bg.globalAlpha = 1;
        bg.clearRect(0, 0, CHUNK + 2 * PAD, CHUNK + 2 * PAD);
        bg.setTransform(s, 0, 0, s, -x0 * s + PAD, -y0 * s + PAD);
        bg.lineCap = 'round';
        bg.lineJoin = 'round';
        bg.strokeStyle = col;
        bg.lineWidth = band;
        bg.stroke(edge);
        blurCanvas(sc.band, S.border.blur * K * s);
        bg.setTransform(s, 0, 0, s, -x0 * s + PAD, -y0 * s + PAD);
        bg.globalCompositeOperation = 'destination-in';
        bg.fillStyle = '#000';
        bg.fill(area);
        bg.globalCompositeOperation = 'source-over';
        g.save();
        g.setTransform(1, 0, 0, 1, 0, 0);
        g.globalAlpha = S.border.bandAlpha;
        g.drawImage(sc.band as CanvasImageSource, PAD, PAD, CHUNK, CHUNK, 0, 0, CHUNK, CHUNK);
        g.restore();
        g.save();
        g.clip(area);
      } else {
        g.save();
        g.clip(area);
        g.lineCap = 'round';
        g.lineJoin = 'round';
        g.globalAlpha = S.border.bandAlpha;
        g.strokeStyle = col;
        g.lineWidth = band;
        g.stroke(edge);
        g.globalAlpha = 1;
      }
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
      let wash = area;
      if (this.marksOnly) {
        wash = new Path2D();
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
      }
      g.fillStyle = rgba(col, this.marksOnly ? TABLE_WASH.land : spec.tint);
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

/** `a` thinned toward `b` by `t`, as a hex. */
/**
 * The painted rock surface as a multiply layer: its light and shade kept, its colour mostly dropped (the relief
 * already carries the rock's colour), normalised so the average texel darkens by about a tenth.
 */
function detailFrom(img: HTMLImageElement, size: number): AnyCanvas {
  const c = makeCanvas(size, size);
  const g = ctx2d(c);
  g.drawImage(img, 0, 0, size, size);
  const d = g.getImageData(0, 0, size, size);
  const px = d.data;
  let sum = 0;
  for (let k = 0; k < px.length; k += 4) sum += px[k] * 0.3 + px[k + 1] * 0.59 + px[k + 2] * 0.11;
  const mean = sum / (px.length / 4);
  for (let k = 0; k < px.length; k += 4) {
    const l = px[k] * 0.3 + px[k + 1] * 0.59 + px[k + 2] * 0.11;
    for (let ch = 0; ch < 3; ch++) {
      const v = l + (px[k + ch] - l) * 0.3;
      px[k + ch] = Math.min(255, 230 * Math.pow(v / mean, 1.6));
    }
  }
  g.putImageData(d, 0, 0);
  return c;
}

const reliefArea = (p: ReliefPatch): [number, number, number, number] => [p.x0, p.y0, p.x0 + p.w / p.scale, p.y0 + p.h / p.scale];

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

function hatchTile(color: string, pitch: number, width: number): AnyCanvas {
  const c = makeCanvas(pitch, pitch);
  const g = ctx2d(c);
  g.strokeStyle = color;
  g.lineWidth = width;
  g.beginPath();
  // 45-degree lines that tile seamlessly.
  g.moveTo(-1, pitch + 1);
  g.lineTo(pitch + 1, -1);
  g.moveTo(-1, 1);
  g.lineTo(1, -1);
  g.moveTo(pitch - 1, pitch + 1);
  g.lineTo(pitch + 1, pitch - 1);
  g.stroke();
  return c;
}

function unexploredTile(S: MapStyle, dpr: number): AnyCanvas {
  if (S.unexploredPattern === 'hatch') {
    // Terra incognita: a fine diagonal hatch.
    return hatchTile(S.unexploredInk, Math.round(7 * dpr), Math.max(1, dpr * 0.8));
  }
  // Deco scales: rows of overlapping arcs.
  const w = Math.round(24 * dpr);
  const h = Math.round(12 * dpr);
  const c = makeCanvas(w, h);
  const g = ctx2d(c);
  g.strokeStyle = S.unexploredInk;
  g.lineWidth = dpr;
  const r = w / 2;
  g.beginPath();
  g.arc(r, h + 0, r, Math.PI, 0);
  g.moveTo(0 + r, h / 2);
  g.arc(0, h / 2 + 0, r, 0, Math.PI, true);
  g.moveTo(w + r, h / 2);
  g.arc(w, h / 2, r, 0, Math.PI, true);
  g.stroke();
  return c;
}

/**
 * A hex outline with every corner and edge point nudged by noise keyed to its world position, so two
 * hexes sharing an edge trace the same wobbly line (no gaps) and biome boundaries stop following the grid.
 */
function wobblyHex(g: Ctx2D | Path2D, cx: number, cy: number, size: number) {
  const A = HEX_SIZE * 0.36;
  const nudge = (x: number, y: number): [number, number] => {
    const kx = Math.round(x / 3) + 5000;
    const ky = Math.round(y / 3) + 5000;
    return [x + (rnd(kx, ky, 71) - 0.5) * A, y + (rnd(kx, ky, 72) - 0.5) * A];
  };
  // Nudges are keyed on the true corner position, then scaled with the hex, so shared edges match at size HEX_SIZE.
  const k = size / HEX_SIZE;
  for (let e = 0; e < 6; e++) {
    const a = CORNERS[e];
    const b = CORNERS[(e + 1) % 6];
    const ax = cx + a[0] * HEX_SIZE;
    const ay = cy + a[1] * HEX_SIZE;
    const bx = cx + b[0] * HEX_SIZE;
    const by = cy + b[1] * HEX_SIZE;
    for (let q = 0; q < 4; q++) {
      const t = q / 4;
      const [px, py] = nudge(ax + (bx - ax) * t, ay + (by - ay) * t);
      const x = cx + (px - cx) * k;
      const y = cy + (py - cy) * k;
      if (e === 0 && q === 0) g.moveTo(x, y);
      else g.lineTo(x, y);
    }
  }
  g.closePath();
}
/** The border dash of an empire not met yet, in world units: two periods to a hex edge, so dashes join at every corner. */
const UNMET_DASH = [HEX_SIZE / 4, HEX_SIZE / 4];
