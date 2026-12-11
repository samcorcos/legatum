// 2D animated unit spritesheet loader & frame selector (#1042, #1114).
// Defaults to `'painterly'` with idle enabled; `?sprites=off` or `prefers-reduced-motion: reduce` loads zero atlases.
import type { Faction, UnitKind } from './types';
import { iconLoaded } from './icons';
import { barbarianArtSlug, unitArtSlug } from './unitArt';

export type UnitSpriteMode = 'off' | 'painterly' | 'pixel' | 'base';
export type UnitAnimCycle = 'idle' | 'move' | 'attack';
export type UnitAnimFacing = 'se' | 'sw';

export interface UnitAnimCycleMeta {
  fps: Record<UnitAnimFacing, number>;
  loop: boolean;
  sheet: string;
  contactFrame?: number;
  /** Optional restriction so ranged-only sheets (e.g. Keshig bow) do not play during melee charges. */
  attackKind?: 'melee' | 'ranged';
}

/** How a figure's body is sized on its token: people on foot, kneeling or lying down, riders, crewless guns, vehicles. */
export type FigureClass = 'foot' | 'kneel' | 'prone' | 'mounted' | 'gun' | 'armour';

export interface UnitAnimMeta {
  slug: string;
  mode: 'painterly' | 'pixel';
  stoneBase?: boolean;
  cell: [number, number];
  pivot: [number, number];
  /** Standing figure height as a fraction of cell height, so map scale matches the static miniature. */
  figureHeightFrac?: number;
  /** Pivot-centred width of the widest idle or move silhouette, as a fraction of cell width. */
  figureWidthFrac?: number;
  /** Ground pivot to the top of the body with thin weapons (spears, pikes, bows) removed, as a fraction of cell height (#1475). */
  bodyHeightFrac?: number;
  /** `figureWidthFrac` of the body alone: a pike held out to the side may overhang the token, the body may not. */
  bodyWidthFrac?: number;
  /** Size class the map scales this figure's body to (`FIGURE_BODY_HEIGHT` in map/sprites.ts). */
  figureClass?: FigureClass;
  facings: UnitAnimFacing[];
  frames: number;
  cycles: Partial<Record<UnitAnimCycle, UnitAnimCycleMeta>>;
}

export interface UnitAnimState {
  cycle: UnitAnimCycle;
  facing: UnitAnimFacing;
  /** Elapsed milliseconds within this cycle (may be negative before a synced attack begins). */
  elapsedMs: number;
}

export interface UnitAnimFrame {
  image: HTMLImageElement;
  meta: UnitAnimMeta;
  sx: number;
  sy: number;
  sw: number;
  sh: number;
}

const SPRITE_MODE_KEY = 'legatum.sprites-exp';
const SPRITE_IDLE_KEY = 'legatum.sprites-idle';
const VALID_MODES = new Set<UnitSpriteMode>(['off', 'painterly', 'pixel', 'base']);

const animMetaFiles = import.meta.glob<UnitAnimMeta>('./assets/units/anim/*/*-anim.json', {
  eager: true,
  import: 'default',
});
const animSheetUrls = import.meta.glob<string>('./assets/units/anim/*/*-sheet.{webp,png}', {
  eager: true,
  query: '?url',
  import: 'default',
});

/**
 * Size class of each painterly figure that is not a person standing on foot (#1475). The map scales each figure's
 * body (`bodyHeightFrac`, measured by `tools/art/unit-sprite-sheet.py measure`) to its class's height, so a spearman,
 * an unarmed settler and a hoplite stand the same height, riders stand taller, and vehicles stay grounded. A crewed gun
 * takes its crew's stance: a standing gunner (Field Cannon) is foot; `gun` is for guns whose crew kneels or bends below the barrel.
 */
const PAINTERLY_FIGURE_CLASS: Partial<Record<string, FigureClass>> = {
  cataphract: 'mounted', cavalry: 'mounted', 'chariot-archer': 'mounted', cossack: 'mounted', cuirassier: 'mounted',
  horseman: 'mounted', keshig: 'mounted', knight: 'mounted', 'war-elephant': 'mounted',
  artillery: 'gun', 'barbarian-artillery': 'gun', 'barbarian-field-cannon': 'gun', 'barbarian-howitzer': 'gun',
  'barbarian-rocket-artillery': 'gun', howitzer: 'gun',
  'autonomous-armour': 'armour', 'barbarian-mechanised-infantry': 'armour', 'hunter-killer': 'armour', landship: 'armour',
  'main-battle-tank': 'armour', 'mechanised-infantry': 'armour', panzer: 'armour', 'rocket-artillery': 'armour', tank: 'armour',
  'barbarian-arquebusier': 'kneel', 'barbarian-musketman': 'kneel', 'barbarian-scout': 'kneel', 'composite-archer': 'kneel',
  'barbarian-infantry': 'prone',
};

const metaByModeSlug = new Map<string, UnitAnimMeta>();
for (const [path, meta] of Object.entries(animMetaFiles)) {
  const m = path.match(/\/anim\/([^/]+)\/([^/]+)-anim\.json$/);
  if (!m) continue;
  metaByModeSlug.set(`${m[1]}|${m[2]}`, meta.bodyHeightFrac ? { ...meta, figureClass: PAINTERLY_FIGURE_CLASS[m[2]] ?? 'foot' } : meta);
}

const sheetUrlByKey = new Map<string, string>();
for (const [path, url] of Object.entries(animSheetUrls)) {
  const m = path.match(/\/anim\/([^/]+)\/([^/]+)$/);
  if (m) sheetUrlByKey.set(`${m[1]}|${m[2]}`, url);
}

/** Current spritesheet mode (`?sprites=off|painterly|pixel|base` or localStorage). Defaults to `'painterly'`. */
export function unitSpriteMode(): UnitSpriteMode {
  try {
    const q = typeof globalThis.location?.search === 'string'
      ? new URLSearchParams(globalThis.location.search).get('sprites')
      : null;
    if (q && VALID_MODES.has(q as UnitSpriteMode)) return q as UnitSpriteMode;
    const saved = globalThis.localStorage?.getItem(SPRITE_MODE_KEY);
    if (saved && VALID_MODES.has(saved as UnitSpriteMode)) return saved as UnitSpriteMode;
  } catch {
    // Ignore restricted storage/location in headless or test environments.
  }
  return 'painterly';
}

/** Whether looping `idle` animation is enabled alongside move/attack (`?spritesIdle=0|1`). Defaults to `true`. */
export function unitSpriteIdleEnabled(): boolean {
  try {
    const q = typeof globalThis.location?.search === 'string'
      ? new URLSearchParams(globalThis.location.search).get('spritesIdle')
      : null;
    if (q === '1' || q === 'true') return true;
    if (q === '0' || q === 'false') return false;
    const saved = globalThis.localStorage?.getItem(SPRITE_IDLE_KEY);
    if (saved === '0' || saved === 'false') return false;
    if (saved === '1' || saved === 'true') return true;
  } catch {
    // Ignore restricted storage/location in headless or test environments.
  }
  return true;
}

export interface UnitSpriteConfig {
  mode: UnitSpriteMode;
  idle: boolean;
}

/** Resolve the opt-in experiment config once per mount/game so hot render loops never parse URLs or read storage. */
export function resolveUnitSpriteConfig(): UnitSpriteConfig {
  const mode = unitSpriteMode();
  return { mode, idle: mode !== 'off' && unitSpriteIdleEnabled() };
}

/** The map meta (with its figure class) for a painterly sheet by art slug. */
export const unitAnimMetaBySlug = (slug: string, mode: UnitSpriteMode = 'painterly'): UnitAnimMeta | null =>
  metaByModeSlug.get(`${mode}|${slug}`) ?? null;

export function unitAnimMeta(
  kind: UnitKind,
  faction: Faction | undefined,
  mode: UnitSpriteMode = unitSpriteMode(),
  barbarian = false,
): UnitAnimMeta | null {
  if (mode === 'off') return null;
  const slug = barbarian ? barbarianArtSlug(kind) : unitArtSlug(kind, faction);
  return metaByModeSlug.get(`${mode}|${slug}`) ?? null;
}

const sheetImages = new Map<string, HTMLImageElement | null>();
const drawnCycles: Record<UnitAnimCycle, number> = { idle: 0, move: 0, attack: 0 };
const drawnBySlug = new Map<string, Record<UnitAnimCycle, number>>();
let contactFrameDrawn = false;
const contactFrameSlugs = new Set<string>();

const sheetReady = (img: HTMLImageElement | null | undefined): img is HTMLImageElement => !!img && img.complete && img.naturalWidth > 0;

function loadSheet(mode: Exclude<UnitSpriteMode, 'off'>, filename: string): HTMLImageElement | null {
  const key = `${mode}|${filename}`;
  if (sheetImages.has(key)) {
    const img = sheetImages.get(key)!;
    return sheetReady(img) ? img : null;
  }
  const url = sheetUrlByKey.get(key);
  if (!url || typeof Image === 'undefined') {
    sheetImages.set(key, null);
    return null;
  }
  const img = new Image();
  img.onload = () => iconLoaded();
  img.src = url;
  sheetImages.set(key, img);
  return null;
}

/** A unit that plays its attack cycle in a turn's combat playback. */
export interface UnitAnimAttacker {
  kind: UnitKind;
  faction: Faction | undefined;
  barbarian: boolean;
  attackKind: 'melee' | 'ranged';
}

/**
 * The attack sheets these attackers will draw that are not decoded yet (#1312). Empty when sprites are off, when every
 * sheet is already cached, or when the browser cannot decode ahead (`HTMLImageElement.decode`), so playback then starts
 * at once as before.
 */
export function pendingAttackSheets(attackers: UnitAnimAttacker[], mode: UnitSpriteMode = unitSpriteMode()): string[] {
  if (mode === 'off' || typeof Image === 'undefined' || typeof Image.prototype.decode !== 'function') return [];
  const out = new Set<string>();
  for (const a of attackers) {
    const cm = unitAnimMeta(a.kind, a.faction, mode, a.barbarian)?.cycles.attack;
    // A ranged-only sheet (Keshig's bow) never plays in a melee charge, so a charge must not fetch it.
    if (!cm || (cm.attackKind && cm.attackKind !== a.attackKind)) continue;
    const key = `${mode}|${cm.sheet}`;
    if (!sheetUrlByKey.has(key) || sheetReady(sheetImages.get(key))) continue;
    out.add(cm.sheet);
  }
  return [...out];
}

/**
 * Fetch and decode sheets before playback first needs them. Resolves when every sheet is decoded or has failed (a
 * failed sheet draws the static miniature), or after `timeoutMs`, so a slow fetch never holds the turn.
 */
export function prepareUnitAnimSheets(sheets: string[], mode: UnitSpriteMode, timeoutMs: number): Promise<void> {
  if (mode === 'off' || !sheets.length) return Promise.resolve();
  const decoded = sheets.map((sheet) => {
    loadSheet(mode, sheet);
    const img = sheetImages.get(`${mode}|${sheet}`);
    return img ? img.decode().catch(() => undefined) : undefined;
  });
  let timer: ReturnType<typeof setTimeout> | undefined;
  const timeout = new Promise<void>((resolve) => { timer = setTimeout(resolve, timeoutMs); });
  return Promise.race([Promise.all(decoded).then(() => undefined), timeout]).finally(() => clearTimeout(timer));
}

/** Compute the `(col, row)` indices for a cycle at `elapsedMs`, or null if the cycle is absent. */
export function selectAnimCell(
  meta: UnitAnimMeta,
  cycle: UnitAnimCycle,
  facing: UnitAnimFacing,
  elapsedMs: number,
): { col: number; row: number } | null {
  const cm = meta.cycles[cycle];
  if (!cm || meta.frames <= 0) return null;
  const row = Math.max(0, meta.facings.indexOf(facing));
  const fps = cm.fps[facing] ?? cm.fps.se ?? 8;
  const raw = Math.floor((Math.max(0, elapsedMs) / 1000) * fps);
  const col = cm.loop
    ? ((raw % meta.frames) + meta.frames) % meta.frames
    : Math.max(0, Math.min(meta.frames - 1, raw));
  return { col, row };
}

/**
 * Convert `dtFromContactMs = t - contactT` into attack-cycle `elapsedMs` so `contactFrame` lands on `dt = 0`.
 * Returns `null` when `t` is outside the attack cycle's active window.
 */
export function syncedAttackElapsedMs(
  meta: UnitAnimMeta,
  facing: UnitAnimFacing,
  dtFromContactMs: number,
): number | null {
  const cm = meta.cycles.attack;
  if (!cm || meta.frames <= 0) return null;
  const fps = cm.fps[facing] ?? cm.fps.se ?? 10;
  const contactFrame = cm.contactFrame ?? Math.floor(meta.frames / 2);
  const leadMs = ((contactFrame + 0.5) / fps) * 1000;
  const totalMs = (meta.frames / fps) * 1000;
  const elapsed = dtFromContactMs + leadMs;
  if (elapsed < 0 || elapsed > totalMs) return null;
  return elapsed;
}

/** Resolve the current atlas frame for a unit, or null if not enabled, missing, or still loading. */
export function unitAnimFrame(
  kind: UnitKind,
  faction: Faction | undefined,
  state: UnitAnimState,
  mode: UnitSpriteMode = unitSpriteMode(),
  barbarian = false,
): UnitAnimFrame | null {
  if (mode === 'off') return null;
  const meta = unitAnimMeta(kind, faction, mode, barbarian);
  if (!meta) return null;
  const cm = meta.cycles[state.cycle];
  if (!cm) return null;
  const img = loadSheet(mode, cm.sheet);
  if (!img) return null;
  const cell = selectAnimCell(meta, state.cycle, state.facing, state.elapsedMs);
  if (!cell) return null;
  drawnCycles[state.cycle]++;
  let slugCounts = drawnBySlug.get(meta.slug);
  if (!slugCounts) {
    slugCounts = { idle: 0, move: 0, attack: 0 };
    drawnBySlug.set(meta.slug, slugCounts);
  }
  slugCounts[state.cycle]++;
  if (state.cycle === 'attack' && cell.col === (cm.contactFrame ?? Math.floor(meta.frames / 2))) {
    contactFrameDrawn = true;
    contactFrameSlugs.add(meta.slug);
  }
  const [cw, ch] = meta.cell;
  return {
    image: img,
    meta,
    sx: cell.col * cw,
    sy: cell.row * ch,
    sw: cw,
    sh: ch,
  };
}

/** Loaded sheet count, decoded RGBA pixel bytes, and observed cycle draws (for benchmark & E2E verification). */
export function unitAnimStats(): {
  sheetsLoaded: number;
  decodedBytes: number;
  loadedSheets: string[];
  drawnCycles: Record<UnitAnimCycle, number>;
  drawnBySlug: Record<string, Record<UnitAnimCycle, number>>;
  contactFrameDrawn: boolean;
  contactFrameSlugs: string[];
} {
  let sheetsLoaded = 0;
  let decodedBytes = 0;
  const loadedSheets: string[] = [];
  for (const [key, img] of sheetImages.entries()) {
    if (sheetReady(img)) {
      sheetsLoaded++;
      decodedBytes += img.naturalWidth * img.naturalHeight * 4;
      loadedSheets.push(key);
    }
  }
  const bySlug: Record<string, Record<UnitAnimCycle, number>> = {};
  for (const [slug, counts] of drawnBySlug.entries()) bySlug[slug] = { ...counts };
  return {
    sheetsLoaded,
    decodedBytes,
    loadedSheets,
    drawnCycles: { ...drawnCycles },
    drawnBySlug: bySlug,
    contactFrameDrawn,
    contactFrameSlugs: [...contactFrameSlugs],
  };
}

if (typeof globalThis !== 'undefined') {
  (globalThis as Record<string, unknown>).__legatumUnitAnimStats = unitAnimStats;
}
