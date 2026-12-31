import type { EdgeTimes, Shown } from './edgeOfSight';
import { MISSION_ICON, TARGET_ICON } from '../missions/model';
import { missionSeal, targetSeal } from '../missions/model';
import { drawTombs, tombPieces } from './tombLandmark';
import { celebrationFrame, type MapCelebration } from '../celebrate/mapEffect';
// Map renderer. The painterly terrain (terrain.ts) is cached in chunks per zoom level; this file
// draws it and then the per-frame layers: movement reach, hover, lettering, routes, selection,
// unit tokens and city banners. Tokens, banners and text are drawn in screen space so they stay
// crisp at any zoom.
import { noteMapDraw } from '../frameTelemetry';
import { noteGameMapDrawn } from '../perfTelemetry';
import type { CityPlan } from './orderMarks';
import type { BuildingKind, CityBuildFocus, CityView, Faction, Hex, PlayerView, ProductionItem, UnitKind, UnitView } from '../types';
import { growthProgress, productionProgress, type GrowthProgress } from '../cityProgress';
import type { GoalPreview } from '../goalActions';
import { isWaterTerrain, unitIconName, itemIcon, itemName, sameItem, unitClass } from '../data';
import { isFighter } from '../airText';
import { capitalStar } from '../capitalMark';
import { hexEq, hexAt, hexCorner, hexToPixel, pixelToHex, neighbors, tileIndex } from '../hex';
import { unmetSeats } from '../empires';
import { healthColor, playerInk, rgba } from '../theme';
import { GOAL_CITY_ICON, goalCities, goalSealFor, isColoniaFounder, tombChip, tombStatus, type GoalCityKind, type TombStatus } from '../goalCities';
import { isOccupied } from '../limitedWars';
import { runsItself } from '../provinces';
import type { PathStep } from '../path';
import { iconEpoch, tintedIcon } from '../icons';
import type { LookId } from '../brand/look';
import { SELECT_HALO, SELECT_INK, orderConfirmRing, selectionBreath, selectionBurst, selectionOrbit } from './selectionMark';
import { MAP_STYLES, mapBorderColor, mapPlayerColor, markEdge, type MapStyle } from './style';
import { blockedCityDirs, cityBannerRise, cityDrawDrop, cityDrawScale, cityStem, cityTier, placeCity } from './cityArt';
import { CITY_DROP, TerrainCache, TOWN_OVAL } from './terrain';
import { getBorderVariant } from './borderVariant';
import { getTerrainVariant } from './terrainVariant';
import { BANNER_BOTTOM, CITY_UNIT_DROP, HEX_SIZE, K, PIP_HALF, sealRadius, boundary, centerX, centerY, hexPath, isFar, neighborIndex, stackOffset, stackSpacing, tokenHalf, tracePolylines } from './grid';
import { computeLabels, type MapLabel } from './labels';
import { reachTiles } from './reach';
import { cueBox, cueSpot, lossAlpha, spreadCues, tableCueSpot, type MapCue, type ReportArrow } from './cues';
import { drawPopulationNotches, drawSiegeBadge, drawSiegeBar, drawSiegeRing, drawSiegeSealRing, SIEGE_BAR_GAP, SIEGE_BAR_H, siegeBadgeBox, siegeRingBox, siegeSealRingBox, WALLS_STONE, WALLS_TRACK } from './siegeMark';
import { cityExposed } from '../bombard';
import type { SiegeLevel } from '../siege';
import { embarkHullImage, miniatureImage } from '../unitArt';
import { syncedAttackElapsedMs, unitAnimFrame, unitAnimMeta, type UnitAnimFrame, type UnitSpriteMode } from '../unitAnim';
import { siegePropFor, siegePropImage, siegePropRect, type SiegeProp } from '../siegeProps';
import { attackableEnemies, drawEraPlaque, drawStrengthChip, matchupStrength, plaqueHeight, unitEra } from './unitEra';
import type { Boarding } from './unitPoses';
import { rankLevel } from '../rankInsignia';
import { animatedFigureRect, FONTS, type BannerSpec, type GoalSeal, bannerMetersSize, bannerRect, drawBadge, drawBanner, drawBannerMeters, type BannerMeter, barbarianMiniature, drawBarbarianToken, drawLabel, drawPip, farRankRect, drawPromotion, drawRankInsignia, drawSprite, drawTag, drawToken, drawTokenHealth, drawVeteranName, veteranNameBox, veteranNameLayout, veteranNameTop, fontEpoch, miniatureGeometry, nameSprite, sealSprite, TOKEN_INK, capitalSealRadius, CAPITAL_GILT } from './sprites';
import { mapFeatureImage, RUIN_MASS } from './mapFeatures';
import { BARBARIAN, isBarbarian } from '../barbarians';
import type { Rect } from './compass';
import type { LensTile, MapLens } from './lenses';
import { drawLens } from './drawLens';
import { artFadeFor, DEFAULT_OVERLAYS, type OverlaySet } from './overlays';
import { drawYieldIcons, foldedBonuses, yieldClusterRects } from './yieldIcons';
import { drawImprovements } from './improvementArt';
import { afresh, type Held, holding } from './hold';
import { drawResourceIcons, medallionTop, resourceDetail, type Cover } from './resourceIcons';
import { drawRoads } from './roadArt';
import { drawCorridorCutMarkers, drawCorridorLines } from './corridorOverlay';
import { layFlat, worldToScreen, type Camera, type Point } from './view';
export type { Camera } from './view';
export { worldToScreen } from './view';
import { drawStationBadge, drawStationLand, stationBadgeAt, stationSites } from './yamRelayStation';
import { type BadgeSpot, drawBehindTowns, drawWonderArt, drawWonderBadges, wonderBoxes } from './wonderArt';
import { deathPos, fallTimes, hpAt, lossShownAt, type CombatPlan, type FxClash, type FxDeath, type FxGhost, type FxShot, type FxUnitMotion, type Pt } from './combatFx';
import { aircraftPassProgress, drawCombatFx, drawSiegeAmbient, siegeAmbientBox, type FxView } from './combatFxDraw';
import { drawTableFx, drawWheelDust, groundUnder } from './combatFxTable';
import { smoulderVisible } from './smoulder';
import type { March, MomentHold, MomentPlan } from './momentFx';
import { drawWaterGlints, embarkedSwellOffset, hasIdleWater, idleBoxes, type IdleView } from './idleLife';
import { fogRevealAlpha } from './fogReveal';
import { drawLandmarks, drawLandmarkSeals, LANDMARK_REF_ZOOM, landmarkBoxes, landmarksOf, referenceMarkContext, townCover } from './landmarks';
import { drawConstructionSites } from './constructionFx';
import { constructionStage, sitesOf, type ConstructionSite } from './constructionSites';
import { CONSTRUCTION_ANIMATION, buildPhases, repairedWallsHp } from './momentFx';
import { drawShimmerBanner, drawShimmerTile, type ShimmerLook } from './cityShimmer';
import { drawPingGhost, drawPings, type PingMark } from './pingDraw';
import { drawCityPins, type CityPin, type PinHit } from './pinDraw';
import { drawMarchDust, drawMomentFx, drawMomentGround, drawRevealed, revealAt, type MomentView } from './momentFxDraw';
import { drawImproveHot, drawImproveTiles, drawKeptChip, drawPlaceTiles, drawPriceChips, drawQueuedBuys } from './pickerDraw';
import { drawAirCandidates, drawAirLabels, drawAirOffscreen, drawAirRings, drawTileCandidates, type AirOverlay } from './airOverlay';
import { shownPlane } from './aircraftHud';
import { isOut, middleOf, seenIn, type AirLook } from './airFlights';
import { standardBox, symbolInk, traceStandard } from './unitStandard';
import { bySeal, badgeRadius, badgeRect, drawPieceBadge, leftMark, overWheels, pieceShape, pieceRank, pieceRect, pieceSpot, restingBadges, townBox, townCore, townPlate, townReach, townTower, uncoverPieces, weaponOnScreen, weaponSpot } from './tableMarks';
import { BANNER_FIGHT_ALPHA, fightShare } from './signFade';
import { contactPlace, type Poses } from './unitPoses';
import { besideFight, fightSpaces } from './fightSpace';
import { gunTurn, STONE } from './gunKind';
import { townLook, type TownLook } from './cityOrigin';
import { occupiedLand } from './occupied';
import { drawProvinceDots, provinceLand, type ProvinceLand } from './provinceDots';
import { unworkedClaimIndexes } from './unworkedClaims';
import { cityRing, clearOfTown, TOWN_GAP, wallTierOf } from './cityArt';

export { HEX_SIZE } from './grid';


/** How far to raise a token that stands behind a zoomed-in city banner (on a hex above the city): its centre
 * goes up to the banner's top edge, so the head and owner disc show above the banner, by at most 0.8 of a hex
 * (its centre stays on its own hex). Half a hex was too little at zoom 0.62, where the banner's top is more than
 * a hex above that token's centre and the whole token hid behind it. Tokens below a banner's bottom edge, or clear
 * of it, never move. */
export function bannerLift(x: number, y: number, tw: number, hexPx: number, covers: readonly Rect[]): number {
  let lift = 0;
  for (const c of covers) {
    if (x + tw <= c.x || x - tw >= c.x + c.w || y >= c.y + c.h || y + tw * 1.3 <= c.y) continue;
    lift = Math.max(lift, y - c.y);
  }
  return Math.min(lift, hexPx * 0.8);
}

/** Shared 2D placement for the painted token and its resting footprint. */
export function tokenAnchor(center: { x: number; y: number }, w: number, h: number, hexPx: number,
  stack: readonly Pick<UnitView, 'id'>[] | undefined, id: number, city: boolean, covers: readonly Rect[], moving: boolean) {
  let { x, y } = center;
  if (x < -60 || x > w + 60 || y < -60 || y > h + 60) return null;
  if (!moving && stack && stack.length > 1) {
    const o = stackOffset(stack.findIndex((s) => s.id === id), hexPx, stackSpacing(hexPx));
    x += o.x;
    y += o.y;
  }
  const far = isFar(hexPx);
  if (city) {
    if (far) { x += sealRadius(hexPx) * 0.8; y += sealRadius(hexPx) * 0.7; }
    else y += hexPx * CITY_UNIT_DROP;
  }
  const lift = far || moving || city ? 0 : bannerLift(x, y, tokenHalf(hexPx), hexPx, covers);
  return { x, y: y - lift, lift };
}

/** Zoomed-in city banner opacity when a unit on another tile overlaps behind it. */
export const BANNER_OVERLAP_ALPHA = 0.42;
/** Stronger fade when the player hovers or selects a unit behind the banner. */
export const BANNER_FOCUS_ALPHA = 0.18;
/** Minimum opacity kept on a city's siege/health bar and its "Occupied" strip so they stay legible even while focused. */
export const BANNER_HEALTH_MIN_ALPHA = 0.78;

export interface DrawnUnitBox { id: number; pos: Hex; rect: Rect }

/**
 * Screen footprint of a zoomed-in unit including its owner roundel, painted miniature drop,
 * era plaque, and wounded health bar (mirrors `drawUnit` geometry).
 */
export function unitOverlapRect(
  x: number,
  y: number,
  w: number,
  hasMiniature: boolean,
  military: boolean,
  wounded: boolean,
): Rect {
  const left = Math.min(x - w, x - w * 0.9 - 10);
  const top = Math.min(y - w * 1.15, y - w * 0.85 - 10);
  const right = x + w * 1.35;
  let bottom = y + w * 1.3;
  if (hasMiniature) {
    let drop = w * 0.8;
    if (military) {
      const g = miniatureGeometry(w);
      const py = y + g.baseDy + g.baseRy * 0.55;
      drop = Math.max(drop, py + plaqueHeight(w) / 2 + 1.5 - (y + w * 1.04 + 3));
    }
    bottom = Math.max(bottom, y + w * 1.04 + 3 + drop + (wounded ? 8 : 2));
  } else if (wounded) {
    bottom = Math.max(bottom, y + w * 1.04 + 11);
  }
  return { x: left, y: top, w: right - left, h: bottom - top };
}

/** Half the width of a painted figure's token on the 3D table, in world units: as tall as a solid piece looks from the normal seat. */
const PAINTED_HALF = 12.6;

interface VeteranRibbon { id: number; pos: Hex; name: string; x: number; top: number; w: number; hexPx: number }
/** True when a veteran's name ribbon would lie over another unit's drawn footprint (`unitOverlapRect`). */
export function ribbonCoversUnit(rect: Rect, own: number, units: readonly DrawnUnitBox[]): boolean {
  return units.some((u) => u.id !== own && rectsMeet(rect, u.rect));
}
const grow = (r: Rect, m: number): Rect => ({ x: r.x - m, y: r.y - m, w: r.w + 2 * m, h: r.h + 2 * m });
const rectsMeet = (a: Rect, b: Rect) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

// The air wing's disc, count chip and optional order badge, including their outlines.
function wingCovers(x: number, y: number, order: boolean, flag: Rect): boolean {
  const touches = (cx: number, cy: number, r: number) =>
    Math.hypot(Math.max(flag.x - cx, 0, cx - flag.x - flag.w), Math.max(flag.y - cy, 0, cy - flag.y - flag.h)) <= r + 1;
  return touches(x, y, 12) || touches(x + 9, y + 9, 6) || order && touches(x - 11, y - 9, 7);
}

/**
 * Opacity multiplier for a zoomed-in city banner when visible units stand behind it.
 * In 2D the garrison sits below its banner. In 3D pass null to include it. Hovering or
 * selecting an overlapped unit fades the banner further so the unit reads clearly.
 */
export function bannerUnitOverlapAlpha(
  cover: Rect,
  cityPos: Hex | null,
  citySelected: boolean,
  units: readonly DrawnUnitBox[],
  hover: Hex | null,
  selectedUnit: number | null,
  touch = false,
): number {
  let overlapped = false;
  let focused = false;
  for (const u of units) {
    if (cityPos && hexEq(u.pos, cityPos)) continue;
    const r = u.rect;
    if (r.x + r.w <= cover.x || r.x >= cover.x + cover.w || r.y + r.h <= cover.y || r.y >= cover.y + cover.h) continue;
    overlapped = true;
    // On touch, only a selected unit gets the stronger fade.
    if (u.id === selectedUnit || (!touch && hover != null && u.pos.q === hover.q && u.pos.r === hover.r)) {
      focused = true;
      break;
    }
  }
  if (!overlapped) return 1;
  if (focused) return BANNER_FOCUS_ALPHA;
  // Only 2D lifts covered units above the banner. In 3D they need the fade even on touch or in a selected city.
  if (cityPos && (citySelected || touch)) return 1;
  return BANNER_OVERLAP_ALPHA;
}

/** Turn markers and the destination stay visible through 3D banners. */
export function routeBoxes({ path, pathDoomed, pathUnreachable }: Pick<RenderInput, 'path' | 'pathDoomed' | 'pathUnreachable'>, at: (h: Hex) => Point): Rect[] {
  const mark = (h: Hex, r: number) => { const p = at(h); return { x: p.x - r, y: p.y - r, w: 2 * r, h: 2 * r }; };
  return [...(pathDoomed ? [] : path ?? []).filter((st, i, all) => st.endsTurn || i === all.length - 1).map((st) => mark(st.hex, 12)), ...(pathUnreachable ? [mark(pathUnreachable, 12)] : [])];
}


export function neutralBarbarianCue(view: Pick<PlayerView, 'me' | 'players'>, owner: number): boolean {
  return isBarbarian(owner) && view.players.find((p) => p.id === view.me)?.faction === 'Celts';
}

/** `invalid`: the queued order will fail (shown on the unit instead of its order line). */
export type PendingMark = 'explore' | 'move' | 'sleep' | 'heal' | 'skip' | 'found' | 'disband' | 'ranged' | 'upgrade' | 'invalid';

// A known target id alone is insufficient. Only the landing dust of a fallen piece can outlast its model.
export function defenderAtContact(inp: RenderInput, blow: FxClash | FxShot, gone = false) {
  const id = 'target' in blow ? blow.target : blow.defender;
  if (id == null || !inp.modeledUnits || !gone && !inp.modeledUnits.has(id)) return null;
  return contactPlace(inp, blow, 'defender');
}

export interface RenderInput {
  /** The map is on its way to the Empire map, which draws the units' badges itself (`empireMap.ts`). */
  empire?: boolean;
  /** While the host is occupied, leave room for its next view. */
  hostBusy?: boolean;
  /** Every unit standing in 3D on this presented surface, living or falling, and where, in world pixels, and on which tile (`home`): on its way that is not yet where it is going. */
  modeledUnits?: ReadonlyMap<number, { x: number; y: number; home?: number; boarding?: Boarding }>;
  /** What machines on the move raise behind them (`Poses`). */
  dust?: Poses['dust'];
  /** The same for the units that have no solid piece there: they stand as their paintings. */
  paintedUnits?: ReadonlyMap<number, { x: number; y: number }>;
  /** How the aircraft of the fight on screen are drawn, by their numbers in `airFlights.ts` (3D only). */
  flyers?: ReadonlyMap<number, AirLook>;
  /** The 3D board's trees did not come, so its woods are painted. */
  paintedWoods?: boolean;
  /** The solid ruins are still being fetched for this presented surface, so none is painted for a moment only. */
  ruinsOnTheirWay?: boolean;
  /** Units gliding outside a fight, on the same eased clock as `unitPos`. */
  walks?: ReadonlyMap<number, import('./unitPoses').Walk>;
  /** Visible towns standing in 3D on this presented surface only. */
  modeledCities?: ReadonlySet<number>;
  /** Land works, camps, ruins and Royal Tombs standing in 3D on this presented surface only. */
  modeledImprovements?: ReadonlySet<number>;
  /** Wonders standing in 3D on this presented surface only, finished or being built. */
  modeledLandmarks?: ReadonlySet<number>;
  /** Natural wonders with ground of their own on the 3D board, which need no painting. */
  modeledWonders?: ReadonlySet<number>;
  view: PlayerView;
  cityFocuses?: ReadonlyMap<number, import('../types').CityBuildFocus | null>;
  /** What each own city was told to build this turn (an order not yet resolved), so its banner shows the choice at once. */
  cityBuilds?: ReadonlyMap<number, ProductionItem>;
  /** Own cities whose growth forecast this turn's orders change. */
  cityPlans?: ReadonlyMap<number, CityPlan>;
  /** The Royal Tomb order given this turn: true builds, false pauses, null none. */
  tombOrder?: boolean | null;
  cam: Camera;
  /** The view is on its way: on the 3D table labels keep their places until it rests. */
  viewMoves?: boolean;
  width: number;
  height: number;
  dpr: number;
  time: number;
  /** The clock the selection pulse reads, when it must run ahead of `time` (a pulse-only frame freezes `time` so the rest of the map does not move). */
  pulseTime?: number;
  /** Milliseconds since the selection changed, while its burst plays (null with motion off or once it is over). */
  selectBurstMs?: number | null;
  /** Quiet ground ripples when a move/attack order is newly queued. */
  orderConfirms?: readonly { hex: Hex; attack: boolean; ms: number }[];
  /** Parchment veils lifting off newly explored hexes after discovery. */
  fogReveals?: readonly { hex: Hex; ms: number }[];
  hover: Hex | null;
  lens?: MapLens;
  lensTiles?: LensTile[];
  /** Yields can stack over either lens. */
  overlays?: OverlaySet;
  /** Yield clusters. */
  yieldTiles?: LensTile[];
  /** Screen rects of panels over the map: lens badges move clear of them. */
  lensAvoid?: readonly Rect[];
  /** Only the visible panels block combat results. The sidebar also encloses empty map. */
  panelFaces?: readonly Rect[];
  /** Where the compass stands on the 3D table: a wonder's label keeps off it. */
  compass?: Rect;
  /** Battle result cues (damage, losses) by the units and cities that took them, already faded for this frame. */
  cues?: MapCue[];
  /** A clicked combat line: attacker → target arrow (or a target ring when the attacker went unseen). */
  reportArrow?: ReportArrow | null;
  /** Teammates' map pings (teamPing.ts), with each ring's age for its pulse. */
  pings?: PingMark[];
  /** The city a mission's button led to, picked out once (cityShimmer.ts). */
  shimmer?: { hex: Hex; look: ShimmerLook | null } | null;
  /** The player's own pins for future cities (mapPins.ts). */
  cityPins?: readonly CityPin[];
  /** Name ribbons unfurling (ribbonUnfurl.ts): unit id to how far open (0 closed, 1 open); absent means open. */
  ribbonUnfurl?: ReadonlyMap<number, number>;
  celebration?: MapCelebration;
  /** The hovered tile holds the player's own unit or city: draw a select ring, not a path. */
  hoverSelect?: boolean;
  /** Ping is armed: no move preview, and the hovered tile shows a ghost ping ring. */
  pingArmed?: boolean;
  selectedUnit: number | null;
  selectedAir?: number | null;
  selectedCity: number | null;
  path: PathStep[] | null;
  pathAttack: boolean;
  /** The selected unit is destroyed by city fire before anyone moves: fade the route and omit turn numerals (#1632 item 11). */
  pathDoomed?: boolean;
  pathUnreachable: Hex | null;
  /** True when the path preview is a touch tap-1 preview awaiting tap-2 confirm. */
  pathConfirm?: boolean;
  /** A friend on this turn's route that may stop it (path.ts:previewRoute). */
  pathRisk?: Hex | null;
  campaignTargets?: { at: Hex; defend: boolean }[];
  /** Queued moves and shots of units other than the selected one, and every planned air order (`air`: from its base). */
  pendingLines: { from: Hex; to: Hex; attack: boolean; air?: 'strike' | 'recon' | 'rebase' }[];
  /** Each own city's air-wing badge for the answers its aircraft have this turn (orderMarks.ts `wingMarksFor`). */
  wingMarks?: Map<number, PendingMark | 'guard'>;
  pendingMarks: Map<number, PendingMark>;
  /** Own units that walled-city fire destroys before anyone moves (and no queued upgrade saves): shown with a red cue on the map (#1632 item 15). */
  doomedUnits?: ReadonlySet<number>;
  /** Stops the player placed on the selected unit's exact route (Shift+right-click), marked where the drawn route passes them. */
  routeStops?: Hex[];
  rangedTiles: { valid: Hex[]; blocked: Hex[] } | null;
  /** While Shift plans a waypoint: the reach from the end of the queued route, with the moves left there this turn. */
  reachFrom?: { pos: Hex; moves: number } | null;
  /** Growth claim highlighted while the city territory bar is hovered. */
  territory?: TerritoryOverlay | null;
  /** The selected own city's improvable tiles (map-first picker for the Improvements group). */
  improve?: ImproveOverlay | null;
  /** A tile-chosen build being placed: every eligible tile, and the one under the pointer. */
  place?: { candidates: Hex[]; hover: Hex | null; /** Buying a tile: a price on every buyable tile, greyed when unaffordable; the rest of the map is dimmed. */ prices?: { tile: Hex; price: number; affordable: boolean }[]; /** The tile that holds a wonder's progress, and its chip. */ kept?: { tile: Hex; text: string } | null } | null;
  /** Tiles with a queued purchase, each marked with its price. */
  tileBuys?: { tile: Hex; price: number }[];
  /** The selected own city's aircraft: their range rings, and the open strike or rebase picker's candidates. */
  air?: AirOverlay | null;
  /** Great Migration, weighed or ordered: the cities that shrink (ringed) and the tiles they release (washed). */
  goalPreview?: GoalPreview | null;
  /** Animated position overrides in world pixels. */
  unitPos: Map<number, { x: number; y: number }>;
  /** Combat playback (combatFx.ts): world-pixel offsets for lunges and flinches, units that fell this turn, and the effects at `t` ms. */
  unitShift?: Map<number, { x: number; y: number }>;
  /** Opt-in animated spritesheet motion state per unit (combatFx.ts / MapCanvas.tsx). */
  unitMotion?: Map<number, FxUnitMotion>;
  /** Resolved opt-in spritesheet experiment mode (resolved once per mount; omitted / 'off' in static playtests). */
  spriteMode?: UnitSpriteMode;
  /** Whether opt-in looping idle animation is enabled. */
  spriteIdle?: boolean;
  ghosts?: FxGhost[];
  /** Units at the edge of sight: each as it is now, and their whole turn (`edgeOfSight.ts`). */
  edgeUnits?: ReadonlyMap<number, Shown>;
  edge?: EdgeTimes;
  /** Marching units (momentFx.ts `marchOf`): a stride lift (world px) and the dust off their heels. */
  march?: Map<number, March>;
  fx?: { plan: CombatPlan; t: number; previousT?: number } | null;
  /** The fight that has played to its end, not one that was skipped or replaced before. */
  ended?: CombatPlan | null;
  /** Idle life (idleLife.ts): glints on the water, at `time`. */
  idle?: boolean;
  /** Payoff moments (momentFx.ts) at `t` ms, and what the map holds back for them. */
  moments?: { plan: MomentPlan; t: number; hold: MomentHold } | null;
  /** Map animations on: damaged cities smoulder and burn (combatFxDraw.ts drawSiegeAmbient), on this clock (ms). */
  ambientT?: number | null;
  /** Idle life's clock (idleLife.ts), when it differs from `time`: an idle tick advances only idle life. */
  idleT?: number;
  seatColor: string;
  /** Own cities under attack (city id → how soon it falls): drawn alarmed (siegeMark.ts). */
  siege?: ReadonlyMap<number, SiegeLevel>;
  reducedMotion: boolean;
}

/** What the map marks for the city panel's Improvements group. */
export interface ImproveOverlay {
  otherFarms?: Hex[];
  /** Every tile the city could improve now. */
  candidates: Hex[];
  /** Tiles the city is building or has queued an improvement on. */
  building: Hex[];
  /** Tiles a placed Yam Relay Station or Great Work will stand on: a gilt double ring, unlike any border. */
  sites: Hex[];
  /** The tile whose picker row is hovered or focused, and the one a map click chose. */
  hover: Hex | null;
  pick: Hex | null;
}

/** Growth claim highlighted while the city territory bar is hovered. */
export interface TerritoryOverlay {
  /** The tile the city's next growth claim takes, highlighted while the territory bar is hovered. */
  claim: Hex | null;
}

// ---- caches: one terrain cache per (look, seat, map, dpr) ----

const caches = new Map<string, TerrainCache>();
let lastView: PlayerView | null = null;
let labelCache: { view: PlayerView; labels: MapLabel[] } | null = null;

let surfaceMarks: { view: PlayerView; cache: TerrainCache; dpr: number; variant: ReturnType<typeof getBorderVariant> } | null = null;

// A fully revealed observer view can have the same player id as a fogged
// seat. Even one stale stand-in chunk would show the previous perspective.
export function clearPerspectiveTerrain() {
  for (const cache of caches.values()) cache.dispose();
  caches.clear();
  lastView = null;
  lastTerrain = null;
  surfaceMarks = null;
}

export function releaseSurfaceMarks() {
  surfaceMarks = null;
}

function terrainFor(view: PlayerView, style: MapStyle, dpr: number, table: boolean): TerrainCache {
  if (table) {
    const variant = getBorderVariant();
    if (!surfaceMarks || surfaceMarks.cache.style.id !== style.id || surfaceMarks.dpr !== dpr || surfaceMarks.variant !== variant ||
        surfaceMarks.view.me !== view.me || surfaceMarks.view.width !== view.width || surfaceMarks.view.height !== view.height) {
      surfaceMarks = { view, cache: new TerrainCache(view, style, dpr, variant, true), dpr, variant };
    } else if (surfaceMarks.view !== view) {
      surfaceMarks.cache.update(view);
      surfaceMarks.view = view;
    }
    return surfaceMarks.cache;
  }
  surfaceMarks = null;
  const key = `${style.id}|${view.me}|${view.width}x${view.height}|${dpr}|${getBorderVariant()}|${getTerrainVariant()}`;
  let c = caches.get(key);
  if (!c) {
    // Keep at most the two seats of the current look and map.
    for (const k of [...caches.keys()]) {
      if (!k.startsWith(`${style.id}|`) || !k.includes(`|${view.width}x${view.height}|${dpr}|`)) {
        caches.get(k)?.dispose();
        caches.delete(k);
      }
    }
    const t0 = performance.now();
    c = new TerrainCache(view, style, dpr);
    perf.buildMs = performance.now() - t0;
    caches.set(key, c);
  } else if (view !== lastView) {
    const t0 = performance.now();
    c.update(view);
    perf.updateMs = performance.now() - t0;
  }
  lastView = view;
  return c;
}

/** The newest terrain cache's chunk bookkeeping after its last draw (tests and the perf overlay read it). */
export function terrainStats(): TerrainCache['lastStats'] | null {
  let last: TerrainCache | null = null;
  for (const c of caches.values()) last = c;
  return last ? { ...last.lastStats } : null;
}

/**
 * Audit cached terrain backing stores across every live `TerrainCache` (called on `visibilitychange`
 * return or `contextrestored`). Returns true when any cache dropped or rebuilt canvases.
 */
export function recoverTerrainCaches(forceReset = false): boolean {
  let recovered = false;
  for (const c of caches.values()) {
    if (c.auditBackingStores(forceReset)) recovered = true;
  }
  return recovered;
}

function labelsFor(view: PlayerView): MapLabel[] {
  if (!labelCache || labelCache.view !== view) labelCache = { view, labels: computeLabels(view) };
  return labelCache.labels;
}

/** Map size in world pixels, for camera clamping. */
export function worldBounds(view: PlayerView) {
  const hw = HEX_SIZE * Math.sqrt(3);
  return {
    minX: -HEX_SIZE,
    minY: -HEX_SIZE,
    maxX: hw * (view.width - 0.5) + HEX_SIZE,
    maxY: HEX_SIZE * 1.5 * (view.height - 1) + HEX_SIZE,
  };
}

const ROMAN = ['I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX', 'X', 'XI', 'XII'];
const roman = (n: number) => ROMAN[n - 1] ?? String(n);

/** How long a frame may spend painting terrain chunks before the rest of the map is drawn. */
const TERRAIN_BUDGET_MS = 7;
let lastTerrain: TerrainCache | null = null;

/**
 * Paints a little more of the terrain the last `draw` was still waiting on, without drawing the map. Returns true when
 * the map should be drawn: a chunk landed, or there is nothing more to paint from here.
 */
export function stepTerrain(): boolean {
  return lastTerrain ? lastTerrain.step(TERRAIN_BUDGET_MS) : true;
}

/**
 * Whether the last `draw` changed what the terrain shows: it finished a chunk, or drew another zoom level than the
 * frame before. A clipped frame that did has shown it inside its boxes only, so the whole map is drawn next.
 */
export function terrainLanded(): boolean {
  return !!lastTerrain && (lastTerrain.landed > 0 || lastTerrain.relevelled);
}

// ---- performance probe (read by tests and the perf script via window.legatumMap.perf) ----
export type SurfaceFrameReason = 'camera' | 'hover' | 'idle' | 'anim' | 'turn' | 'load' | 'other';
const emptySurfaceReasons = (): Record<SurfaceFrameReason, number> => ({
  camera: 0, hover: 0, idle: 0, anim: 0, turn: 0, load: 0, other: 0,
});
export const perf = {
  frames: 0,
  partialFrames: 0,
  overlayOnlyFrames: 0,
  surfaceFrames: 0,
  surfaceDeferred: 0,
  surfaceReasons: emptySurfaceReasons(),
  drawMs: 0,
  maxMs: 0,
  workMs: 0,
  buildMs: 0,
  /** The marks of the Empire map, the last time they were drawn. */
  empireMs: 0,
  updateMs: 0,
  measureFrames: false,
  fxFrames: 0,
  fxMs: 0,
  fxMaxMs: 0,
  momentFrames: 0,
  momentMs: 0,
  momentMaxMs: 0,
  reset() {
    this.frames = 0;
    this.partialFrames = 0;
    this.overlayOnlyFrames = 0;
    this.surfaceFrames = 0;
    this.surfaceDeferred = 0;
    this.surfaceReasons = emptySurfaceReasons();
    this.drawMs = 0;
    this.maxMs = 0;
    this.workMs = 0;
    this.fxFrames = 0;
    this.fxMs = 0;
    this.fxMaxMs = 0;
    this.momentFrames = 0;
    this.momentMs = 0;
    this.momentMaxMs = 0;
  },
};

// ---- movement reach for the selected unit ----

let reachCache: { view: PlayerView; key: string; tiles: Set<number> } | null = null;
function reachOf(view: PlayerView, u: UnitView, from?: { pos: Hex; moves: number } | null): Set<number> {
  const at = from ? { ...u, pos: from.pos } : u;
  const key = `${u.id}|${at.pos.q},${at.pos.r}|${from?.moves ?? 'full'}|${view.turn}|${view.me}`;
  if (reachCache && reachCache.key === key && reachCache.view === view) return reachCache.tiles;
  const tiles = reachTiles(view, at, from?.moves);
  reachCache = { view, key, tiles };
  return tiles;
}

const NO_SIEGE: ReadonlyMap<number, SiegeLevel> = new Map();

// ---- per-(view, cam) derived caches so 30 Hz pulseOnly frames skip redundant full-view scans and sorting ----

interface TileUnitStack {
  sorted: UnitView[];
  badgeUnitId: number;
}

interface ViewRenderCache {
  factionOf: Map<number, Faction>;
  townTiles: Set<number>;
  cityHexes: Set<string>;
  besideImprovement: Set<number>;
  ruinTiles: { index: number; visible: boolean; x: number; y: number }[];
  wonderUnits: UnitView[];
  unworkedClaims: Set<number>;
  /** Limited wars: land held by an army that doesn't own it. */
  occupied: ReturnType<typeof occupiedLand>;
  provinces: ProvinceLand[];
  byTile: Map<string, TileUnitStack>;
  unitsByRow: UnitView[];
  unitsAtTile: Map<number, number>;
  ownAirByCity: Map<number, NonNullable<PlayerView['aircraft']>>;
  staticLandmarks: { tile: number; hex: Hex; building?: BuildingKind }[];
  sortedLabels: MapLabel[] | null;
  unitOrder: { selectedUnit: number | null; selectedAir: number | null; airUnit: UnitView | null; order: UnitView[] } | null;
  banners: {
    camX: number; camY: number; table?: Camera['table']; zoom: number; w: number; h: number; dpr: number; look: LookId;
    selectedCity: number | null; siege: ReadonlyMap<number, SiegeLevel>;
    cityFocuses: RenderInput['cityFocuses']; cityBuilds: RenderInput['cityBuilds']; cityPlans: RenderInput['cityPlans']; tombOrder: RenderInput['tombOrder']; epoch: string;
    solid?: ReadonlySet<number>; moves?: boolean; plane?: number; items: ReturnType<typeof cityBanners>; covers: Rect[]; liftCovers: Rect[];
  } | null;
  landmarkBoxes: {
    camX: number; camY: number; table?: Camera['table']; zoom: number; w: number; h: number;
    siege: ReadonlyMap<number, SiegeLevel>; boxes: ReturnType<typeof landmarkBoxes>;
  } | null;
  townCovers: {
    camX: number; camY: number; table?: Camera['table']; zoom: number; w: number; h: number;
    covers: ReturnType<typeof cityArtCovers>;
  } | null;
}

const viewRenderCache = new WeakMap<PlayerView, ViewRenderCache>();

/** A city banner's emblem: its owner's, or the "?" every screen shows for an empire not met yet. */
export const ownerGlyph = (faction: Faction | undefined): string => faction ? `glyph-${faction.toLowerCase()}` : 'mark-invalid';

/** Each player's people as the map shows them. An empire not met yet has none: generic figures, a "?" for its emblem. */
export function factionsOnMap(view: PlayerView): Map<number, Faction> {
  const unmet = unmetSeats(view);
  return new Map(view.players.filter((pl) => !unmet.has(pl.id)).map((pl) => [pl.id, pl.faction]));
}

/** Whether the map may write a veteran's name. Each people has its own ("Falcons of Memphis"), so an empire not met yet shows none. */
export const showsName = (u: UnitView, factionOf: Map<number, Faction>): u is UnitView & { name: string } =>
  !!u.name && (isBarbarian(u.owner) || factionOf.has(u.owner));

function viewCacheOf(view: PlayerView): ViewRenderCache {
  const hit = viewRenderCache.get(view);
  if (hit) return hit;
  const W = view.width, H = view.height;
  const factionOf = factionsOnMap(view);
  const townTiles = new Set<number>();
  const cityHexes = new Set<string>();
  const besideImprovement = new Set<number>();
  for (const c of view.cities) {
    cityHexes.add(`${c.pos.q},${c.pos.r}`);
    const tile = tileIndex(c.pos, W, H);
    if (tile >= 0) {
      townTiles.add(tile);
      let hasImp = !!view.tiles[tile]?.improvement;
      if (!hasImp) {
        for (let e = 0; e < 6; e++) {
          const near = neighborIndex(tile, e, W, H);
          if (near >= 0 && view.tiles[near]?.improvement) { hasImp = true; break; }
        }
      }
      if (hasImp) besideImprovement.add(tile);
    }
  }
  const ruinTiles: ViewRenderCache['ruinTiles'] = [];
  for (let i = 0; i < view.tiles.length; i++) {
    const t = view.tiles[i];
    if (t.ruin && t.explored) ruinTiles.push({ index: i, visible: t.visible, x: centerX(i, W), y: centerY(i, W) });
  }
  const wonderUnits: UnitView[] = [];
  const rawByTile = new Map<string, UnitView[]>();
  const unitsAtTile = new Map<number, number>();
  for (const u of view.units) {
    const ti = tileIndex(u.pos, W, H);
    if (ti >= 0 && view.tiles[ti]?.wonder) wonderUnits.push(u);
    unitsAtTile.set(ti, (unitsAtTile.get(ti) ?? 0) + 1);
    const k = `${u.pos.q},${u.pos.r}`;
    const arr = rawByTile.get(k);
    if (arr) arr.push(u); else rawByTile.set(k, [u]);
  }
  const byTile = new Map<string, TileUnitStack>();
  for (const [k, raw] of rawByTile) {
    const sorted = raw.length > 1
      ? [...raw].sort((a, b) => Number(b.military) - Number(a.military) || a.id - b.id)
      : raw;
    byTile.set(k, { sorted, badgeUnitId: raw[0].id });
  }
  const unitsByRow = [...view.units].sort((a, b) => a.pos.r - b.pos.r);
  const ownAirByCity = new Map<number, NonNullable<PlayerView['aircraft']>>();
  for (const a of view.aircraft ?? []) {
    if (a.owner !== view.me) continue;
    const list = ownAirByCity.get(a.city);
    if (list) list.push(a); else ownAirByCity.set(a.city, [a]);
  }
  const entry: ViewRenderCache = {
    factionOf,
    townTiles,
    cityHexes,
    besideImprovement,
    ruinTiles,
    wonderUnits,
    unworkedClaims: unworkedClaimIndexes(view, W, H),
    occupied: occupiedLand(view, W, H),
    provinces: provinceLand(view, W, H),
    byTile,
    unitsByRow,
    unitsAtTile,
    ownAirByCity,
    staticLandmarks: [...landmarksOf(view), ...sitesOf(view).filter((s) => !s.walls), ...tombPieces(view)],
    sortedLabels: null,
    unitOrder: null,
    banners: null,
    landmarkBoxes: null,
    townCovers: null,
  };
  viewRenderCache.set(view, entry);
  return entry;
}

// ---- main draw ----

/** Draw a frame, returning visible label bounds and whether terrain needs another frame. */
export function draw(ctx: CanvasRenderingContext2D, inp: RenderInput): { pending: boolean; labelRects: Rect[]; bannerRects: Rect[]; bannerHits: { city: CityView; rect: Rect; cover: Rect; parts: Rect[]; far: boolean }[]; liftedHits: { hex: Hex; rect: Rect }[]; unitHits: { id: number; hex: Hex; rect: Rect }[]; pinHits: PinHit[]; idle: boolean; spriteIdle: boolean; ring: SelectionRing | null; ambient: Rect[]; ribbonIds: number[] } {
  const t0 = performance.now();
  const { view, cam, width: w, height: h, dpr } = inp;
  const look: LookId = 'atlas';
  const S = MAP_STYLES[look];
  const vc = viewCacheOf(view);
  // On the 3D table what lies on the land is on its page (`drawTablePage`), and the rest stands at its place in the view.
  const table = cam.table;
  const z = cam.zoom;
  const hexPx = HEX_SIZE * z;
  const factionOf = vc.factionOf;

  const terrain = terrainFor(view, S, dpr, !!table);
  const overlays = inp.overlays ?? DEFAULT_OVERLAYS;
  terrain.setArtFade(artFadeFor(inp.lens, overlays));
  const moments = inp.moments ?? null;
  terrain.setHold(moments?.hold ?? null);
  lastTerrain = table ? null : terrain;
  if (table) { ctx.save(); ctx.resetTransform(); ctx.clearRect(0, 0, ctx.canvas.width, ctx.canvas.height); ctx.restore(); }
  const pending = !table && terrain.draw(ctx, cam, w, h, TERRAIN_BUDGET_MS);
  // During combat playback the HP bars drop as each blow lands (combatFx.ts), not all at once.
  const fxNow = inp.fx;
  const cityWalls = (c: CityView) => {
    const repair = moments?.plan.walls.find((x) => x.city === c.id && x.toHp > x.fromHp);
    const refill = moments ? repairedWallsHp(moments.plan, c.id, moments.t) : undefined;
    // Production follows combat; a long combat tail must not hide the later repair payoff.
    if (repair && moments!.t >= Math.min(repair.t, moments!.plan.shown)) return refill!;
    return (fxNow ? hpAt(fxNow.plan, `w${c.id}`, fxNow.t) : undefined) ?? refill ?? c.walls_hp ?? 0;
  };
  const cityHp = (c: CityView) => (fxNow ? hpAt(fxNow.plan, `c${c.id}`, fxNow.t) : undefined) ?? c.hp;
  const cityBar = (c: CityView) => bannerBarOf(c, cityHp(c), cityWalls(c), Math.max(c.walls_max_hp ?? 0, fxNow?.plan.wallBars.get(c.id)?.max ?? 0));
  const idleView: IdleView | null = inp.idle ? { toScreen: (p) => worldToScreen(cam, w, h, p.x, p.y), hexPx, far: isFar(hexPx), w, h, dpr } : null;
  const idleT = inp.idleT ?? inp.time;
  // The 3D sea and rivers move in their own shader (ground.wgsl); never draw 2D glint strokes over them,
  // but still report visible water so the shared IDLE_FPS clock keeps advancing the 3D surface.
  const idleLive = !idleView ? 0 : table ? (hasIdleWater(view, idleView) ? 1 : 0) : drawWaterGlints(ctx, view, idleT, idleView);
  // Parchment veil lifting smoothly off newly explored tiles (fogReveal.ts). The 3D map has its own fog, with a soft edge.
  if (!table && inp.fogReveals?.length) {
    ctx.save();
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.fillStyle = S.unexplored;
    for (const r of inp.fogReveals) {
      const a = fogRevealAlpha(r.ms);
      if (a === null) continue;
      const wp = hexToPixel(r.hex, HEX_SIZE);
      const p = worldToScreen(cam, w, h, wp.x, wp.y);
      if (p.x < -hexPx * 2 || p.x > w + hexPx * 2 || p.y < -hexPx * 2 || p.y > h + hexPx * 2) continue;
      ctx.globalAlpha = a;
      ctx.save();
      layFlat(ctx, cam, w, h, wp.x, wp.y);
      ctx.beginPath();
      hexPath(ctx, p.x, p.y, hexPx * 1.03);
      ctx.fill();
      ctx.restore();
    }
    ctx.restore();
  }
  const siege = inp.siege ?? NO_SIEGE;
  // A captured city's banner keeps its old owner until it flips (momentFx.ts).
  const held = moments?.hold.cityOwner;
  const bannerView = held?.size ? { ...view, cities: view.cities.map((c) => held.has(c.id) ? { ...c, owner: held.get(c.id)! } : c) } : view;
  const focusOf = buildFocusOf(inp);
  const canCacheBanners = !held?.size && !moments?.hold.unscored.size;
  const spriteEpoch = `${fontEpoch()}|${iconEpoch()}`;
  const solidTowns = table ? inp.modeledCities : undefined, solidWorks = table ? inp.modeledImprovements : undefined, solidLandmarks = table ? inp.modeledLandmarks : undefined;
  // As the board has them. A plate may name another owner for a while (`bannerView`), whose age may not be this one's.
  const looks = new Map(solidTowns && view.cities.filter((c) => solidTowns.has(tileIndex(c.pos, view.width, view.height))).map((c) => [c.id, townLook(view, c)] as const));
  // On the table, what medallions and wonder labels avoid.
  const plane = table ? shownPlane(inp, true) : null, planeAlarm = !!plane && view.cities.some((c) => siege.has(c.id) && hexEq(c.pos, plane.pos));
  const pieces = table && !isFar(hexPx) ? restingBadges(view, cam, w, h, vc.factionOf, vc.byTile, plane) : [];
  const { banners, bannerCovers, liftCovers } = (() => {
    const bc = vc.banners;
    if (canCacheBanners && bc
      && bc.camX === cam.x && bc.table === table && bc.camY === cam.y && bc.zoom === z && bc.w === w && bc.h === h && bc.dpr === dpr
      && bc.look === look && bc.selectedCity === inp.selectedCity && bc.siege === siege
      && bc.cityFocuses === inp.cityFocuses && bc.cityBuilds === inp.cityBuilds && bc.cityPlans === inp.cityPlans && bc.tombOrder === inp.tombOrder && bc.solid === solidTowns && (!table || bc.moves === inp.viewMoves && bc.plane === plane?.id) && bc.epoch === spriteEpoch) {
      return { banners: bc.items, bannerCovers: bc.covers, liftCovers: bc.liftCovers };
    }
    const flags = table && isFar(hexPx) ? restingBadges(view, cam, w, h, vc.factionOf, vc.byTile, plane, planeAlarm).map((p) => p.badge) : [];
    const banners = cityBanners(bannerView, cam, w, h, dpr, look, inp.selectedCity, siege, focusOf, moments?.hold.unscored, inp.cityBuilds, inp.cityPlans, inp.tombOrder, flags, !!inp.viewMoves);
    if (table && !isFar(hexPx)) platesOnTable(banners, view, cam, w, h, dpr, looks, siege);
    // What labels, badges and medallions keep clear of: the banners as drawn this frame (screen px).
    const bannerCovers = banners.map((b) => b.cover);
    const liftCovers = banners.filter((b) => !b.far).map((b) => b.cover);
    if (canCacheBanners) {
      vc.banners = {
        camX: cam.x, camY: cam.y, table, zoom: z, w, h, dpr, look,
        selectedCity: inp.selectedCity, siege, cityFocuses: inp.cityFocuses, cityBuilds: inp.cityBuilds, cityPlans: inp.cityPlans, tombOrder: inp.tombOrder,
        solid: solidTowns, moves: inp.viewMoves, plane: plane?.id, epoch: spriteEpoch, items: banners, covers: bannerCovers, liftCovers,
      };
    }
    return { banners, bannerCovers, liftCovers };
  })();
  const toScreen = (p: { x: number; y: number }) => worldToScreen(cam, w, h, p.x, p.y);
  let fixedLandmarkBoxes: ReturnType<typeof landmarkBoxes>;
  const lbc = vc.landmarkBoxes;
  if (!moments && lbc && lbc.camX === cam.x && lbc.table === table && lbc.camY === cam.y && lbc.zoom === z && lbc.w === w && lbc.h === h && lbc.siege === siege) {
    fixedLandmarkBoxes = lbc.boxes;
  } else {
    const landmarkSites = moments
      ? [...vc.staticLandmarks, ...moments.plan.builds.filter((b) => b.wonder).map((b) => ({ tile: b.tile, hex: b.at, building: b.item.kind === 'Building' || b.item.kind === 'Wonder' ? b.item.building : undefined }))]
      : vc.staticLandmarks;
    // Landmarks use a fixed footprint chosen from every banner at one reference zoom (never these screen covers, never moving units).
    fixedLandmarkBoxes = landmarkBoxes(landmarkSites, toScreen, hexPx, referenceBannerCovers(bannerView, look, siege), referenceMarkContext(view));
    if (!moments) vc.landmarkBoxes = { camX: cam.x, camY: cam.y, table, zoom: z, w, h, siege, boxes: fixedLandmarkBoxes };
  }
  // The ink-and-wash landmark sits in the land, under everything else the map draws (full colour belongs to its cards).
  const maskTowns = (g: CanvasRenderingContext2D, near: (tile: number) => boolean) =>
    terrain.stampTowns(g, cam, w, h, dpr, near);
  // A town out of sight, or with no model yet, stands as its painting.
  if (table) {
    if (inp.paintedWoods) terrain.standWoods(ctx, cam, w, h, dpr);
    terrain.stampTowns(ctx, cam, w, h, dpr, (tile) => !solidTowns?.has(tile) && !view.tiles[tile]?.visible, true);
    terrain.stampTowns(ctx, cam, w, h, dpr, (tile) => !solidTowns?.has(tile) && !!view.tiles[tile]?.visible);
    terrain.standWorks(ctx, cam, w, h, dpr, solidWorks);
  }
  // Before the wonders, improvements and roads, and behind the towns, so no stripe strikes through them.
  const inView = (i: number) => Math.abs(centerX(i, view.width) - cam.x) * z < w / 2 + hexPx + 2 && Math.abs(centerY(i, view.width) - cam.y) * z < h / 2 + hexPx + 2;
  if (!table && vc.occupied.some((o) => { for (const i of o.tiles) if (inView(i)) return true; return false; })) {
    const striped = (tile: number) => vc.occupied.some((o) => o.tiles.has(tile));
    const near = (tile: number) => striped(tile) || neighbors(hexAt(tile, view.width)).some((n) => striped(tileIndex(n, view.width, view.height)));
    drawBehindTowns(ctx, w, h, dpr, maskTowns, near, (g) => {
      g.setTransform(dpr * z, 0, 0, dpr * z, dpr * (w / 2 - cam.x * z), dpr * (h / 2 - cam.y * z));
      drawOccupied(g, view, 1 / z);
    });
  }
  // The table has it on its page, under the pieces.
  if (!table) drawWonderArt(ctx, view, cam, w, h, dpr, inp.lens, overlays.yields, maskTowns);
  const hxCenter = (hx: Hex) => hexToPixel(hx, HEX_SIZE);
  const S2 = (hx: Hex) => {
    const p = hxCenter(hx);
    return worldToScreen(cam, w, h, p.x, p.y);
  };
  const far = isFar(hexPx);
  const tableSpot = (u: UnitView) => {
    const faction = factionOf.get(u.owner);
    const solid = inp.modeledUnits?.get(u.id);
    const spot = pieceSpot(cam, w, h, solid ?? inp.paintedUnits?.get(u.id) ?? inp.unitPos.get(u.id) ?? hxCenter(u.pos), pieceShape(view, u, faction, solid?.home, solid?.boarding));
    // Zoomed out a city's own seal fills its hex, so its units sit at the seal's lower right, and the aircraft shown over it at the lower left.
    if (far && vc.cityHexes.has(`${u.pos.q},${u.pos.r}`)) spot.badge = bySeal(S2(u.pos), hexPx, u.id === plane?.id, planeAlarm);
    return { faction, spot };
  };
  // Improvements change the land itself: drawn on it, under every lens, overlay, unit and banner.
  const momentView: MomentView | null = moments ? {
    toScreen: (p, rise) => worldToScreen(cam, w, h, p.x, p.y, rise), table: !!table, hexPx, zoom: z, dpr, far, w, h, colorOf: mapBorderColor,
    eraOf: (owner) => Math.max(0, (view.players.find((p) => p.id === owner)?.era ?? 1) - 1),
    factionOf: (owner) => factionOf.get(owner),
    city: (id) => {
      const c = view.cities.find((x) => x.id === id);
      if (!c) return null;
      const baseRing = cityRing(view, c);
      const tile = tileIndex(c.pos, view.width, view.height);
      const blocked = blockedCityDirs(tile, view.tiles, view.width, view.height);
      const era = Math.max(0, (view.players.find((p) => p.id === c.owner)?.era ?? 1) - 1);
      const placement = placeCity(era, cityTier(c.population), Boolean(baseRing), blocked, c.id);
      const ring = baseRing ? cityRing(view, c, placement.tier) : null;
      return { population: c.population, owner: c.owner, ring, placement, reach: looks.has(id) ? townReach(looks.get(id)!) : undefined };
    },
    unitAt: (id) => { const u = view.units.find((x) => x.id === id); return u ? inp.unitPos.get(id) ?? hexToPixel(u.pos, HEX_SIZE) : null; },
    ...(table ? {
      unitGlint: (id: number) => {
        const u = view.units.find((x) => x.id === id);
        if (!u) return null;
        const { faction, spot: { badge } } = tableSpot(u), r = badgeRadius(hexPx), rank = pieceRank(u, faction), { top, bottom } = standardBox(r, rank);
        return { at: { x: badge.x, y: badge.y + (top + bottom) / 2 }, r: (bottom - top) / 2, trace: (g: CanvasRenderingContext2D) => traceStandard(g, badge, r, rank, 0) };
      },
    } : {}),
    tokenHalf: far ? PIP_HALF : tokenHalf(hexPx),
    landmarkAt: (city, building) => { const l = landmarksOf(view).find((x) => x.city === city && x.building === building); return l ? hexToPixel(l.hex, HEX_SIZE) : null; },
    landmarkBoxes: fixedLandmarkBoxes, solidLandmarks,
  } : null;
  // A neighbour's improvement art, medallion, yield cluster or wonder badge keeps clear of painted towns and city banners.
  let townCovers: ReturnType<typeof cityArtCovers>;
  const tcc = vc.townCovers;
  if (tcc && tcc.camX === cam.x && tcc.table === table && tcc.camY === cam.y && tcc.zoom === z && tcc.w === w && tcc.h === h) {
    townCovers = tcc.covers;
  } else {
    townCovers = cityArtCovers(view, toScreen, z, hexPx);
    vc.townCovers = { camX: cam.x, camY: cam.y, table, zoom: z, w, h, covers: townCovers };
  }
  const mapCovers = [...bannerCovers, ...townCovers];
  // On the 3D table no mark looks for a new place while the view moves.
  const moves = !!inp.viewMoves;
  if (heldMarks.game !== gameOf(view)) heldMarks = { game: gameOf(view), zoom: 0, at: new Map() };
  const steady = (mark: string) => table ? holding(heldMarks.at, mark, moves) : afresh;
  // New improvements and roads draw themselves in (momentFx.ts): the land from before outside what they have reached.
  const reveal = moments && momentView ? revealAt(moments.plan, moments.t, view, momentView) : null;
  let displacedImpCovers: Rect[] = [];
  if (reveal?.improves) drawRevealed(ctx, dpr, w, h, reveal.improves, view, (v) => { displacedImpCovers = drawImprovements(ctx, v, cam, w, h, dpr, look, mapCovers, solidWorks, steady('works')); });
  else displacedImpCovers = drawImprovements(ctx, view, cam, w, h, dpr, look, mapCovers, solidWorks, steady('works'));
  // Detailed towns overhang neighbouring tiles. Restore visible roofs above improvements painted in screen space.
  if (!far && vc.besideImprovement.size) {
    terrain.stampTowns(ctx, cam, w, h, dpr, (tile) => !solidTowns?.has(tile) && vc.besideImprovement.has(tile) && view.tiles[tile]?.visible === true);
  }
  // The lens tints the land under the roads, so a road stays whole across tinted tiles.
  if (inp.lensTiles?.length && !table) drawLens(ctx, inp.lensTiles, cam, w, h, view.width, dpr, look);
  // Roads: above terrain, natural wonders and improvements, below towns, built wonders and their sites, yield icons,
  // resource medallions, banners and units.
  const paintRoads = (ctx: CanvasRenderingContext2D) => {
    ctx.save();
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    if (reveal?.roads) drawRevealed(ctx, dpr, w, h, reveal.roads, view, (v) => drawRoads(ctx, v, S2, hexPx, w, h));
    else drawRoads(ctx, view, S2, hexPx, w, h);
    ctx.restore();
  };
  if (table) {
    // On its page.
  } else if (!isFar(hexPx) && view.cities.length && view.tiles.some((t) => t.road)) {
    const roadTowns = new Set<number>();
    for (const c of view.cities) {
      const ct = tileIndex(c.pos, view.width, view.height);
      if (ct >= 0 && (view.tiles[ct]?.road || neighbors(c.pos).some((n) => view.tiles[tileIndex(n, view.width, view.height)]?.road))) {
        roadTowns.add(ct);
      }
    }
    if (roadTowns.size) {
      drawBehindTowns(ctx, w, h, dpr, maskTowns, (tile) => roadTowns.has(tile), paintRoads);
    } else {
      paintRoads(ctx);
    }
  } else {
    paintRoads(ctx);
  }
  // Constructed wonders stand on their chosen tile (landmarks.ts); one being built this turn waits for its construction.
  const building = moments && CONSTRUCTION_ANIMATION ? moments.plan.builds.filter((b) => b.wonder && !solidLandmarks?.has(b.tile) && moments.t < b.t + buildPhases(b).done) : [];
  drawLandmarks(ctx, view, toScreen, hexPx, w, h, dpr, building.length ? (l) => building.some((b) => b.city === l.city) : undefined, fixedLandmarkBoxes, maskTowns, solidLandmarks);
  // A completion removes the site from the after-view. Keep its old state until the finish begins,
  // then let the moment draw it alone; otherwise two semi-transparent cranes ghost over each other.
  const activeSites = !CONSTRUCTION_ANIMATION ? [] : moments?.plan.builds.filter((b) => (b.wonder || b.walls) && moments.t >= b.t && moments.t < b.t + buildPhases(b).done) ?? [];
  const currentSiteCities = new Set(sitesOf(view).map((s) => s.city));
  const oldSites: ConstructionSite[] = !CONSTRUCTION_ANIMATION ? [] : moments?.plan.builds.filter((b) => (b.wonder || b.walls) && b.to >= 1 && moments.t < b.t && !currentSiteCities.has(b.city) && !solidLandmarks?.has(b.tile)).map((b) => ({
    city: b.city, owner: b.owner, tile: b.tile, hex: b.at,
    building: b.item.kind === 'Building' || b.item.kind === 'Wonder' ? b.item.building : 'Walls',
    era: Math.max(0, (view.players.find((p) => p.id === b.owner)?.era ?? 1) - 1),
    k: b.from, stage: constructionStage(b.from), seed: b.seed, walls: b.walls,
  })) ?? [];
  drawConstructionSites(ctx, view, toScreen, hexPx, w, h, dpr, moments?.hold.sites, fixedLandmarkBoxes, oldSites, new Set(activeSites.map((b) => b.city)), solidLandmarks);
  // Egypt's Royal Tomb, staged while the work is on, then standing beside its capital (tombLandmark.ts).
  drawTombs(ctx, view, toScreen, hexPx, w, h, dpr, fixedLandmarkBoxes, solidWorks);
  // Until a town's model arrives, keep one still frame of smoke on its painting. Uncover the pieces over it too.
  if (table && !isFar(hexPx)) for (const c of view.cities) {
    if (solidTowns?.has(tileIndex(c.pos, view.width, view.height)) || !smoulderVisible(c, cityHp(c), cam, w, h)) continue;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    drawSiegeAmbient(ctx, S2(c.pos), 1 - cityHp(c) / c.max_hp, c.id * 97 + 5, 4000, hexPx);
  }
  if (table && !isFar(hexPx) && inp.modeledUnits) uncoverPieces(ctx, view, cam, w, h, dpr, inp.modeledUnits, factionOf);
  // A town being founded or growing, walls going up, land changing hands: drawn into the land, under everything else.
  if (moments && momentView) drawMomentGround(ctx, moments.plan, moments.t, momentView);
  // Yield icons draw over the Settle tint, so the lens does not hide them.
  // Tile yields sit under every unit and banner: quiet enough to leave on.
  // A unit resting on a wonder's tile covers its middle: the bonus keeps clear of its counter.
  const tokenCovers = isFar(hexPx) || !vc.wonderUnits.length ? [] : table ? pieces.map((p) => p.rect) : vc.wonderUnits.map((u) => {
    const p = toScreen(inp.unitPos.get(u.id) ?? hexToPixel(u.pos, HEX_SIZE)), t = tokenHalf(hexPx);
    return { x: p.x - t, y: p.y - t, w: t * 2, h: t * 2 };
  });
  // Where the yield icons show and there is room, a wonder tile's "+25%" folds into its cluster (after the boosted yield) and
  // the tile gets no pill; a cramped or unit-covered cluster leaves the bonus to the pill (foldedBonuses).
  const yieldCovers = displacedImpCovers.length ? [...mapCovers, ...displacedImpCovers] : mapCovers;
  // On the 3D table the pill has places of its own, over the wonder and at its foot, and keeps to them.
  const folded = overlays.yields && !table ? foldedBonuses(inp.yieldTiles ?? [], cam, w, h, view.width, yieldCovers, tokenCovers) : new Set<number>();
  const yieldTiles = (inp.yieldTiles ?? []).map((t) => t.bonus && !folded.has(t.index) ? { ...t, bonus: undefined } : t);
  if (yieldTiles.length) drawYieldIcons(ctx, yieldTiles, cam, w, h, view.width, dpr, look, inp.lens === 'settle', yieldCovers, steady('yields'));
  // Banner positions are known up front so the resource medallions below them can keep clear.
  const bannerMotion = moments?.hold.banner;
  // Known resources, on every lens (as in Civ): top of the hex, under units and banners.
  const iconView = moments?.hold.resources.size
    ? { ...view, tiles: view.tiles.map((tile, i) => moments.hold.resources.has(i) ? { ...tile, resource: null } : tile) }
    : view;
  // Reserve the place where each unit falls. Following its march would move every marker it passes.
  const resourceCovers = pieces.map((p) => p.rect);
  if (table && !far && (fxNow || inp.ended || inp.walks?.size)) for (const u of [...view.units, ...(fxNow?.plan.deaths ?? []).map((d) => d.unit)]) {
    const from = leaving(inp, u.id) ?? struckFrom(inp, u.id);
    if (!from) continue;
    const faction = factionOf.get(u.owner), spot = pieceSpot(cam, w, h, from, pieceShape(view, u, faction, tileIndex(pixelToHex(from.x, from.y, HEX_SIZE), view.width, view.height)));
    resourceCovers.push(pieceRect(spot, badgeRect(spot.badge, badgeRadius(hexPx), u, faction, u.owner === view.me, !!leftMark(view, u)), z));
  }
  const losses = new Map<number, { front: Point; rect: Rect; badge: Rect; alpha: number }>();
  const reserveLoss = (u: UnitView, at: Point, alpha: number) => {
    const faction = factionOf.get(u.owner);
    const spot = pieceSpot(cam, w, h, at, pieceShape(view, u, faction));
    if (spot.foot.x < -60 || spot.foot.x > w + 60 || spot.foot.y < -60 || spot.badge.y > h + 60) return;
    const badge = badgeRect(spot.badge, badgeRadius(hexPx), u, faction, u.owner === view.me, !!leftMark(view, u));
    const rect = pieceRect(spot, badge, z);
    // The marker returning under the word would move it halfway through the read time.
    if (!far && (alpha > 0 || inp.ghosts?.some((g) => g.unit.id === u.id))) resourceCovers.push(rect);
    losses.set(u.id, { front: spot.front, rect, badge, alpha });
  };
  if (table && fxNow && fxNow.plan.seat === view.me && fxNow.plan.turn === view.turn) {
    for (const d of fxNow.plan.deaths) reserveLoss(d.unit, deathPos(fxNow.plan, d), lossAlpha(fxNow.t - lossShownAt(d)));
  } else if (table && !fxNow && !inp.reducedMotion) {
    // A survivor's number can outlast the playback. Keep its neighbour's space until the cues end.
    for (const { fallen: e } of inp.cues ?? []) {
      if (e) reserveLoss({ id: e.unit, owner: e.owner, kind: e.unit_kind, pos: e.at, military: true } as UnitView, hxCenter(e.at), 0);
    }
  }
  const medallions: Rect[] | undefined = table && inp.cues?.length ? [] : undefined;
  drawResourceIcons(ctx, iconView, cam, w, h, dpr, look, bannerCovers, townCovers, solidWorks, resourceCovers, steady('resource'), medallions);
  // On the table a wonder's name keeps clear of the plates, with the alarm round a city under attack, and of the pieces and pills.
  const named = table && !isFar(hexPx) && landmarksOf(view).length > 0;
  if (named && tableNames.game !== gameOf(view)) tableNames = { game: gameOf(view), spots: new Map() };
  const names = !named ? undefined : { ...tableNames, moves, covers: [...banners.map(({ c, cover: r }) => siege.has(c.id) ? { x: r.x - 14, y: r.y - 14, w: r.w + 28, h: r.h + 28 } : r), ...pieces.map((p) => p.rect), ...wonderBoxes(view, cam, w, h)] };
  // An unpainted wonder's seal sits above the medallions and farms it may lean over in a crowd (landmarks.ts).
  drawLandmarkSeals(ctx, view, toScreen, hexPx, w, h, dpr, building.length ? (l) => building.some((b) => b.city === l.city) : undefined, fixedLandmarkBoxes, solidLandmarks, names);
  // A natural wonder's bonus, on its tile: above the lens tint and yield icons, under units and banners (folded or as its pill).
  if (table && wonderSpots.game !== gameOf(view)) wonderSpots = { game: gameOf(view), spots: new Map() };
  // On the 3D table the towns are smaller than their paintings, and a town beside a wonder is common.
  const wonderTowns = table ? view.cities.flatMap((c) => { const as = looks.get(c.id) ?? null, houses = townCore(cam, w, h, c.pos, as), tower = townTower(cam, w, h, c.pos, as, houses); return tower ? [houses, tower] : [houses]; }) : [], wonderCovers = table ? bannerCovers : mapCovers;
  const wonderPillsOverUnits = drawWonderBadges(ctx, view, cam, w, h, dpr, overlays.yields, inp.compass ? [...wonderCovers, inp.compass] : wonderCovers, tokenCovers, folded, table && wonderSpots.spots, moves, wonderTowns);

  // World transform for vector overlays.
  const worldT = () => ctx.setTransform(dpr * z, 0, 0, dpr * z, dpr * (w / 2 - cam.x * z), dpr * (h / 2 - cam.y * z));
  const screenT = () => ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  const W = view.width;
  const H = view.height;
  const px = 1 / z;

  worldT();
  const selUnit = inp.selectedUnit !== null ? view.units.find((u) => u.id === inp.selectedUnit) ?? null : null;
  const ownSel = selUnit && selUnit.owner === view.me ? selUnit : null;

  const labelRects: Rect[] = [];
  const airLabels = () => {
    if (!inp.air?.rings.length) return;
    // Labels under every token and banner: screen space, then back to the world transform.
    screenT();
    // A gap beside each panel, so a label never reads as part of a chip above it.
    const panels = (inp.lensAvoid ?? []).map((b) => ({ x: b.x - 6, y: b.y - 6, w: b.w + 12, h: b.h + 12 }));
    // Use resting tiles so the text stays put as a unit crosses the ring.
    const units: Rect[] = [];
    if (!table) for (const u of view.units) {
      const key = `${u.pos.q},${u.pos.r}`;
      const anchor = tokenAnchor(S2(u.pos), w, h, hexPx, vc.byTile.get(key)?.sorted, u.id, vc.cityHexes.has(key), liftCovers, false);
      if (!anchor) continue;
      const { x, y } = anchor;
      units.push(far ? { x: x - PIP_HALF, y: y - PIP_HALF, w: 2 * PIP_HALF, h: 2 * PIP_HALF }
        : unitOverlapRect(x, y, tokenHalf(hexPx), true, u.military, u.hp < 100));
    }
    labelRects.push(...drawAirLabels(ctx, inp.air, (x, y) => worldToScreen(cam, w, h, x, y), inp.seatColor, FONTS[look].sans, { w, h }, [...panels, ...bannerCovers], steady('air'), units));
    worldT();
  };
  if (table) {
    airLabels();
    screenT();
    if (inp.hover && tileIndex(inp.hover, W, H) >= 0) drawTableHover(ctx, inp.hover, !!inp.hoverSelect, S, mapPlayerColor(view.me), cam, w, h);
  } else drawLandMarks(ctx, inp, z, airLabels);

  // ---- screen space ----
  screenT();

  // The Yam Relay Station's rhumb lines and compass-rose plaque: above the roads, below banners and units.
  if (!table) drawStationLand(ctx, view, S2, hexPx, w, h);

  // Vignette. The 3D map's fog runs to the edge of the screen, all in one light.
  if (!table && S.vignette > 0) {
    ctx.save();
    ctx.translate(w / 2, h * 0.52);
    ctx.scale(w, h);
    const gr = ctx.createRadialGradient(0, 0, 0, 0, 0, 0.72);
    gr.addColorStop(0.55, rgba(S.vignetteColor, 0));
    gr.addColorStop(1, rgba(S.vignetteColor, S.vignette));
    ctx.fillStyle = gr;
    ctx.fillRect(-0.5, -0.52, 1, 1);
    ctx.restore();
  }

  // Lettering: seas, ranges and regions. Names never print over one another (seas first, then
  // ranges, then regions), and zoomed out they keep clear of the city seals. The choice depends on
  // zoom only, not on the pan, so a name never flickers as the map scrolls.
  const lscale = Math.max(0.8, Math.min(1.35, Math.sqrt(z / 0.9)));
  if (!inp.lens || inp.lens === 'default') {
    const rank = { sea: 0, range: 1, land: 2 } as const;
    const sortedLabels = vc.sortedLabels ?? (vc.sortedLabels = [...labelsFor(view)].sort((a, b) => rank[a.kind] - rank[b.kind]));
    const kept: Rect[] = [];
    const clear = (r: Rect, others: readonly Rect[]) => others.every((o) => r.x + r.w + 4 <= o.x || o.x + o.w + 4 <= r.x || r.y + r.h + 2 <= o.y || o.y + o.h + 2 <= r.y);
    const avoid = isFar(hexPx) ? bannerCovers : [];
    // At one zoom a name that shows, or does not, stays so while the table moves.
    const letters = table ? holding(heldMarks.at, 'letters', moves && heldMarks.zoom === z) : afresh;
    heldMarks.zoom = z;
    for (const [i, l] of sortedLabels.entries()) {
      const p = worldToScreen(cam, w, h, l.x, l.y);
      // The table's sea is deep and painted: pale letters with a dark edge read on it, on its shallows and on remembered water.
      const pale = !!table && l.kind === 'sea', color = pale ? S.ink.deepSea : l.kind === 'sea' ? S.ink.sea : S.ink.land, edge = pale ? S.ink.deepSeaEdge : undefined;
      const rect = drawLabel(ctx, look, l.kind, l.text, color, p.x, p.y, l.angle, lscale, dpr, false, edge);
      const shows = () => clear(rect, kept) && clear(rect, avoid);
      if (!letters(i, z, shows)) continue;
      kept.push(rect);
      if (p.x < -300 || p.x > w + 300 || p.y < -60 || p.y > h + 60) continue;
      labelRects.push(drawLabel(ctx, look, l.kind, l.text, color, p.x, p.y, l.angle, lscale, dpr, true, edge));
    }
  }

  // Industry (Beta) (#3333): contestable Factory-to-Factory road corridors beneath units and banners.
  drawCorridorLines(ctx, view, inp.selectedCity, S2, hexPx, w, h, look);

  // Mark the objective even on a turn when the entire force holds position.
  for (const goal of inp.campaignTargets ?? []) {
    const { x, y } = S2(goal.at);
    ctx.save();
    ctx.setLineDash([6, 4]);
    for (const [stroke, width] of [[S.tone.vellum, 5], [goal.defend ? S.ink.route : S.ink.attack, 3]] as const) {
      ctx.beginPath();
      ctx.arc(x, y, Math.max(12, hexPx * 0.6), 0, Math.PI * 2);
      ctx.strokeStyle = stroke;
      ctx.lineWidth = width;
      ctx.stroke();
    }
    ctx.restore();
  }

  // Pending move lines for other units.
  for (const l of inp.pendingLines) {
    const a = S2(l.from);
    const b = S2(l.to);
    ctx.beginPath();
    ctx.moveTo(a.x, a.y);
    ctx.lineTo(b.x, b.y);
    ctx.strokeStyle = rgba(l.attack ? S.ink.attack : S.ink.route, 0.6);
    ctx.lineWidth = 1.5;
    ctx.setLineDash([3, 5]);
    ctx.stroke();
    ctx.setLineDash([]);
    // An air strike's or recon's target gets its reticle above the unit counters (below), not a dot a token would hide.
    if (l.air === 'strike' || l.air === 'recon') continue;
    ctx.beginPath();
    ctx.arc(b.x, b.y, 3.5, 0, Math.PI * 2);
    ctx.fillStyle = l.attack ? S.ink.attack : S.ink.route;
    ctx.fill();
  }

  // Quiet ground confirmation ripples when a move/attack order is newly queued.
  for (const c of inp.orderConfirms ?? []) {
    const ring = orderConfirmRing(c.ms);
    if (!ring) continue;
    const p = S2(c.hex);
    const rad = hexPx * ring.scale;
    const stroke = c.attack ? S.ink.attack : SELECT_INK;
    ctx.save();
    const at = hxCenter(c.hex);
    layFlat(ctx, cam, w, h, at.x, at.y);
    ctx.beginPath();
    ctx.arc(p.x, p.y, rad, 0, Math.PI * 2);
    ctx.globalAlpha = ring.alpha * 0.52;
    ctx.strokeStyle = SELECT_HALO;
    ctx.lineWidth = Math.max(2.0, hexPx * 0.064);
    ctx.stroke();
    ctx.globalAlpha = ring.alpha;
    ctx.strokeStyle = stroke;
    ctx.lineWidth = Math.max(1.2, hexPx * 0.036);
    ctx.stroke();
    ctx.restore();
  }

  // Painted ruins sit on the land beneath counters and banners; remembered art is authored at 60%.
  const townTiles = vc.townTiles;
  for (const rt of vc.ruinTiles) {
    const i = rt.index;
    if (solidWorks?.has(i) || table && inp.ruinsOnTheirWay) continue;
    const p = worldToScreen(cam, w, h, rt.x, rt.y);
    if (p.x < -40 || p.x > w + 40 || p.y < -40 || p.y > h + 40) continue;
    const image = mapFeatureImage('ruin', isFar(hexPx), rt.visible, hexPx);
    if (image) {
      let r = isFar(hexPx) ? Math.max(4, hexPx * 0.3) : Math.max(9, hexPx * 0.88);
      // Beside a town, the ruins step back and shrink so they never run into its walls (UI review, PR 129: Cologne).
      if (!isFar(hexPx)) {
        const k = hexPx / HEX_SIZE;
        let ox = 0, oy = 0;
        for (let e = 0; e < 6; e++) {
          const j = neighborIndex(i, e, W, view.height);
          if (j < 0 || !view.tiles[j]?.explored || !townTiles.has(j)) continue;
          const half = r / k;
          // From where the ruin stands now (a ruin between two towns moves for each in turn, not twice from its centre).
          const dx = rt.x - centerX(j, W) + ox, dy = rt.y - centerY(j, W) + oy;
          const out = clearOfTown(dx, dy, half * RUIN_MASS.ha, half * RUIN_MASS.hb, TOWN_OVAL, { gap: TOWN_GAP, maxPush: HEX_SIZE * 0.4, minScale: 0.7 });
          ox += out.dx - dx; oy += out.dy - dy;
          r *= out.scale;
        }
        p.x += ox * k; p.y += oy * k;
      }
      ctx.drawImage(image, p.x - r, p.y - r, r * 2, r * 2);
    }
  }

  // Painted camps stay centred under the unit counter; their clear middle is counter-sized. Drawn before
  // the route, so a move into a camp shows its arrival marker.
  for (const camp of view.barbarian_camps ?? []) {
    if (solidWorks?.has(tileIndex(camp.pos, W, view.height))) continue;
    const p = S2(camp.pos);
    if (p.x < -80 || p.x > w + 80 || p.y < -80 || p.y > h + 80) continue;
    const far = isFar(hexPx);
    const image = mapFeatureImage('camp', far, camp.visible, hexPx);
    if (image) {
      const r = far ? Math.max(4, hexPx * 0.3) : Math.max(9, hexPx * 0.88);
      ctx.drawImage(image, p.x - r, p.y - r, r * 2, r * 2);
    }
  }

  // Path preview with turn markers.
  const routeBox = inp.path && selUnit ? drawRoute(ctx, inp, S, look, S2, selUnit) : null;
  if (inp.path && inp.pathRisk) drawRouteRisk(ctx, S, S2(inp.pathRisk), hexPx);
  if (inp.pathUnreachable) {
    const p = S2(inp.pathUnreachable);
    ctx.strokeStyle = S.ink.attack;
    ctx.lineWidth = 2.5;
    ctx.lineCap = 'round';
    const r = Math.max(5, hexPx * 0.22);
    ctx.beginPath();
    ctx.moveTo(p.x - r, p.y - r);
    ctx.lineTo(p.x + r, p.y + r);
    ctx.moveTo(p.x + r, p.y - r);
    ctx.lineTo(p.x - r, p.y + r);
    ctx.stroke();
  }

  // Selection mark under the token (unit or hangar aircraft), else city.
  const selCity = inp.selectedCity !== null ? view.cities.find((c) => c.id === inp.selectedCity) : null;
  const pulse = selectionBreath(inp.pulseTime ?? inp.time, !inp.pulseTime);
  const orbit = selectionOrbit(inp.pulseTime ?? inp.time, !inp.pulseTime);
  const burst = inp.selectBurstMs != null ? selectionBurst(inp.selectBurstMs) : null;
  let ring: SelectionRing | null = null;
  const ringAt = (x: number, y: number): void => { ring = { x, y, r: selectionReach(hexPx, inp.selectBurstMs != null) }; };
  // Zoomed in, a token behind a city banner is raised (bannerLift): its selection mark goes with it.
  const cityHexes = vc.cityHexes;
  const liftOf = (u: UnitView, x: number, y: number) => inp.unitPos.has(u.id) || cityHexes.has(`${u.pos.q},${u.pos.r}`) ? 0 : bannerLift(x, y, tokenHalf(hexPx), hexPx, liftCovers);
  if (table) {
    // It lies on the page under what stands there. A unit on the move takes its mark along.
    const wp = selUnit ? inp.unitPos.get(selUnit.id) : undefined;
    if (wp) {
      const p = worldToScreen(cam, w, h, wp.x, wp.y);
      ctx.save();
      layFlat(ctx, cam, w, h, wp.x, wp.y);
      drawSelection(ctx, p.x, p.y, hexPx, pulse, orbit, burst);
      ctx.restore();
    } else if (burst) {
      const plane = view.aircraft?.find((a) => a.id === inp.selectedAir);
      const at = selUnit?.pos ?? (plane ? view.cities.find((c) => c.id === plane.city) : selCity)?.pos;
      if (at) {
        const wp = hxCenter(at), p = worldToScreen(cam, w, h, wp.x, wp.y);
        ctx.save();
        layFlat(ctx, cam, w, h, wp.x, wp.y);
        drawSelectionBurst(ctx, p.x, p.y, hexPx, burst);
        ctx.restore();
        ringAt(p.x, p.y);
      }
    }
  } else if (selUnit) {
    const wp = inp.unitPos.get(selUnit.id) ?? hxCenter(selUnit.pos);
    const p = worldToScreen(cam, w, h, wp.x, wp.y);
    if (!isFar(hexPx)) p.y -= liftOf(selUnit, p.x, p.y);
    drawSelection(ctx, p.x, p.y, hexPx, pulse, orbit, burst);
    ringAt(p.x, p.y);
  } else if (inp.selectedAir != null && !inp.fx?.plan.shots.some((s) => s.shooter === inp.selectedAir && aircraftPassProgress(s, inp.fx!.t) != null) && !(table && inp.fx && isOut(inp.fx.plan, inp.selectedAir, inp.fx.t))) {
    const plane = view.aircraft?.find((a) => a.id === inp.selectedAir);
    const home = plane && view.cities.find((c) => c.id === plane.city);
    if (home) { const p = S2(home.pos); drawSelection(ctx, p.x, p.y, hexPx, pulse, orbit, burst); ringAt(p.x, p.y); }
  } else if (selCity) {
    const p = S2(selCity.pos);
    drawSelection(ctx, p.x, p.y, hexPx, pulse, orbit, burst);
    ringAt(p.x, p.y);
  }

  // A damaged city burns for the whole turn: smoke and fires over its art, under banners and units.
  // Each box is what a clipped ambient frame repaints (MapCanvas: smoke and siege rings move without a full redraw).
  const ambient: Rect[] = [];
  // The route's dashes march on the pulse clock, so selection-pulse frames repaint its box too.
  if (routeBox) ambient.push(routeBox);
  if (inp.ambientT != null && !table) {
    for (const c of view.cities) {
      if (!smoulderVisible(c, cityHp(c), cam, w, h)) continue;
      const damage = 1 - cityHp(c) / c.max_hp;
      const cp = S2(c.pos);
      drawSiegeAmbient(ctx, cp, damage, c.id * 97 + 5, inp.ambientT, hexPx);
      ambient.push(siegeAmbientBox(cp, hexPx));
    }
  }

  // Zoomed out a city is a seal with its name beside it (the name dropped only where it has no clear room):
  // its units sit at the seal's lower right, over it. Zoomed in, every banner waits until after the units
  // (as in Civ 6), so a token on the hex above never hides the city's name or meters.
  for (const { c, x, far, alpha: a0 } of banners) {
    if (!far) continue;
    const motion = bannerMotion?.get(c.id);
    const alpha = a0 * (motion?.alpha ?? 1);
    if (alpha <= 0.01) continue;
    if (motion && motion.sx !== 1) { ctx.save(); ctx.translate(x, 0); ctx.scale(motion.sx, 1); ctx.translate(-x, 0); }
    drawSprite(ctx, far.seal, far.x, far.y + (motion?.dy ?? 0), alpha);
    if (motion && motion.sx !== 1) ctx.restore();
    if (siege.has(c.id)) {
      const bar = cityBar(c);
      drawSiegeBar(ctx, far.x, far.y - far.seal.ay + far.seal.h + 2, Math.max(30, far.seal.w), bar.value, bar.max, FONTS[look].sans, false, bar.walls, cityExposed(view, c) ? c.population : 0);
    }
  }

  drawStationBadge(ctx, view, S2, hexPx, w, h);

  // Rome's Colonia and Egypt's tomb are public to every empire: where the viewer has never seen the city,
  // its banner (or far seal) still stands on the map, faded, so every player can find the points.
  for (const g of goalCities(view)) {
    if (view.cities.some((c) => c.id === g.city)) continue;
    const p = S2(g.at);
    if (p.x < -200 || p.x > w + 200 || p.y < -80 || p.y > h + 120) continue;
    const spec: BannerSpec = { owner: g.holder, name: g.name, pop: null, color: mapPlayerColor(g.holder), capital: null,
      goal: goalSeal({ kind: g.kind, of: g.of, dashed: false }), selected: false, glyph: null, wallTier: 0 };
    if (isFar(hexPx)) drawSprite(ctx, sealSprite(look, spec, sealRadius(hexPx), dpr), p.x, p.y - hexPx * 0.1, 0.85);
    else drawBanner(ctx, look, spec, p.x, p.y - hexPx * BANNER_BOTTOM, Math.round(Math.max(11, Math.min(16, hexPx * 0.42)) * 2) / 2, dpr, 0.85);
  }

  // Units. Sharing a tile, they fan out side by side (military right, civilian left) so both
  // tokens read; three or more also carry a count badge.
  const airUnit = shownPlane(inp, !!table);
  let byTile: Map<string, TileUnitStack>;
  if (!airUnit) {
    byTile = vc.byTile;
  } else {
    byTile = new Map(vc.byTile);
    const k = `${airUnit.pos.q},${airUnit.pos.r}`;
    const prev = byTile.get(k);
    const raw = prev ? [...prev.sorted, airUnit] : [airUnit];
    const sorted = raw.length > 1
      ? [...raw].sort((a, b) => Number(b.military) - Number(a.military) || a.id - b.id)
      : raw;
    byTile.set(k, { sorted, badgeUnitId: prev ? prev.badgeUnitId : airUnit.id });
  }
  const cityTiles = vc.cityHexes;
  const tw = far ? PIP_HALF : tokenHalf(hexPx);
  const unitBottoms = new Map<number, number>();
  const liftedHits: { hex: Hex; rect: Rect }[] = [];
  const drawnUnits: DrawnUnitBox[] = [];
  // Where each token stands (a lunge aside), for the damage figures that go with it.
  const unitStands = new Map<number, Point>();
  // A held garrison stands in its city, under the banner: its padlock is drawn after the banners so it is never hidden.
  const lockMarks: { x: number; y: number; w: number }[] = [];
  // Veteran name ribbons are drawn after every token, so a neighbour's figure never cuts one in half.
  const ribbons: VeteranRibbon[] = [];
  let order: UnitView[];
  const selAir = inp.selectedAir ?? null;
  const uoc = vc.unitOrder;
  if (!airUnit && uoc && uoc.selectedUnit === inp.selectedUnit && uoc.selectedAir === selAir && uoc.airUnit === null) {
    order = uoc.order;
  } else if (!airUnit && inp.selectedUnit === null && selAir === null) {
    order = vc.unitsByRow;
  } else {
    const displayUnits = airUnit ? [...view.units, airUnit] : vc.unitsByRow;
    order = [...displayUnits].sort((a, b) => a.pos.r - b.pos.r || Number(a.id === inp.selectedUnit || a.id === selAir) - Number(b.id === inp.selectedUnit || b.id === selAir));
    if (!airUnit) vc.unitOrder = { selectedUnit: inp.selectedUnit, selectedAir: selAir, airUnit: null, order };
  }
  // One at the edge of sight stands where it was seen, and nowhere while it is out of sight.
  const edged = inp.edgeUnits?.size ? inp.edgeUnits : null, veilOf = (id: number) => edged?.get(id)?.veil ?? 0;
  if (edged) {
    const here = [...edged.values()].filter((e) => e.veil < 1 && (!table || e.lit)).map((e) => e.unit);
    order = [...order.filter((u) => !edged.has(u.id)), ...here].sort((a, b) => a.pos.r - b.pos.r || Number(a.id === inp.selectedUnit || a.id === selAir) - Number(b.id === inp.selectedUnit || b.id === selAir));
  }
  /** Draws a unit with all its marks, as far as it is there. */
  const faded = (id: number, paint: () => void) => { const veil = veilOf(id); if (!veil) return paint(); ctx.save(); ctx.globalAlpha = 1 - veil; paint(); ctx.restore(); };
  const strengthCue: StrengthCue | null = ownSel && ownSel.military && !inp.unitPos.size
    ? { sel: ownSel, selFaction: factionOf.get(ownSel.owner), targets: new Set(attackableEnemies(view, ownSel, () => reachOf(view, ownSel)).map((t) => t.id)), neutralBarbarians: neutralBarbarianCue(view, BARBARIAN) }
    : null;
  if (inp.march?.size && !far && !table) drawMarchDust(ctx, inp.march, (p) => worldToScreen(cam, w, h, p.x, p.y), tw, z, dpr);
  if (table && !far && inp.dust?.length) drawWheelDust(ctx, inp.dust, (p) => worldToScreen(cam, w, h, p.x, p.y), hexPx, dpr);
  let spriteIdleVisible = false;
  // On the table each unit has a badge of its own to click, whatever stands in front of it.
  const unitHits: { id: number; hex: Hex; rect: Rect }[] = [];
  // Badges the player can act on: over the towns' plates and every other badge.
  const badgesOnTop: (() => void)[] = [];
  // Stronger/weaker comparison marks: drawn in a pass after all unit roundels/tokens so an adjacent unit to the right never covers them.
  const strengthMarks: { theirs: number; yours: number; x: number; y: number; scale: number; markOnly: boolean; neutral: boolean }[] = [];
  const tableStrengthMarks: typeof strengthMarks = [];
  if (table) {
    const r = badgeRadius(hexPx);
    const chosen = (u: UnitView) => u.id === inp.selectedUnit || u.id === selAir;
    const placed = order.flatMap((unit) => {
      const hp = fxNow ? hpAt(fxNow.plan, `u${unit.id}`, fxNow.t) : undefined, u = hp !== undefined && hp !== unit.hp ? { ...unit, hp } : unit;
      const { faction, spot } = tableSpot(u);
      const { x, y } = spot.badge;
      return x < -60 || x > w + 60 || y < -60 || y > h + 60 ? [] : [{ u, faction, spot }];
    });
    // The nearest last, however the table is turned.
    placed.sort((a, b) => Number(chosen(a.u)) - Number(chosen(b.u)) || a.spot.foot.y - b.spot.foot.y);
    // A unit whose model is still loading has no solid piece yet.
    if (!far) for (const { u, faction, spot: { foot } } of placed) {
      if (!inp.modeledUnits?.has(u.id)) faded(u.id, () => drawPaintedPiece(ctx, look, view, u, foot, z, dpr, faction));
    }
    for (const { u, faction, spot } of placed) {
      const mine = u.owner === view.me, target = !!strengthCue?.targets.has(u.id);
      const focused = chosen(u) || inp.hover != null && hexEq(u.pos, inp.hover);
      const { foot, front, badge } = spot;
      // Use this frame's pose so the fade follows a moving miniature.
      if (!far || inp.cues?.length) {
        const flag = badgeRect(badge, r, u, faction, mine, !!leftMark(view, u));
        const rect = far ? flag : pieceRect(spot, flag, z);
        if (!far) drawnUnits.push({ id: u.id, pos: u.pos, rect });
        if (inp.cues?.length) unitStands.set(u.id, far ? { x: badge.x, y: flag.y + flag.h } : front);
      }
      const tile = tileIndex(u.pos, W, H);
      unitBottoms.set(tile, Math.max(unitBottoms.get(tile) ?? 0, front.y - S2(u.pos).y + 4));
      // On the way to the Empire map a sign keeps its fade over a unit, but that map draws the badges.
      if (inp.empire) continue;
      const paint = () => {
        const doomed = mine && !!inp.doomedUnits?.has(u.id), mark = inp.pendingMarks.get(u.id), top = badge.y - r * 0.5, box = standardBox(r, pieceRank(u, faction));
        // The era, under the base of the one unit the player looks at, clear of its rim.
        if (focused && u.military && !far) drawEraPlaque(ctx, unitEra(u.kind as UnitKind), foot.x, front.y + plaqueHeight(tw) / 2 + 4, tw, FONTS[look].display);
        // An order it has is quiet. Red is only for one that will fail, and a unit that will be lost.
        const order = target ? null
          : mark ? { icon: MARK_ICON[mark], alarm: mark === 'invalid' || mark === 'disband' }
          : mine && doomed ? { icon: 'ui-alert', alarm: true }
          : mine && u.standing_order ? { icon: u.standing_order === 'Heal' ? 'mark-heal' : u.standing_order === 'AutoFire' ? 'mark-autofire' : 'mark-sleep', alarm: false }
          : mine && u.goto ? { icon: 'mark-move', alarm: false }
          : (mine || focused) && u.fortify > 0 ? { icon: 'fortify', alarm: false } : null;
        const left = leftMark(view, u);
        if (chosen(u)) {
          // The mark on the ground lies still. What breathes is the badge, which nothing stands in front of.
          drawBadgePulse(ctx, badge, r, pieceRank(u, faction), pulse, !!left, !!order);
          ring ??= { x: badge.x, y: badge.y, r: Math.hypot(box.half + (left || order ? box.side : 0), box.top) + 8 };
        }
        drawPieceBadge(ctx, u, badge, r, dpr, faction, { doomed, order, left });
        if (!edged?.get(u.id)?.gone && !veilOf(u.id)) unitHits.push({ id: u.id, hex: u.pos, rect: badgeRect(badge, r, u, faction, !!order, !!left) });
        if (target) {
          tableStrengthMarks.push({
            theirs: matchupStrength(u, faction, strengthCue!.sel, false),
            yours: matchupStrength(strengthCue!.sel, strengthCue!.selFaction, u, true),
            // Beside the cloth, never over its symbol.
            x: badge.x + box.half + (far ? 9 : 18),
            y: top,
            scale: far ? 0.8 : 1,
            markOnly: far,
            neutral: strengthCue!.neutralBarbarians && isBarbarian(u.owner),
          });
        }
      };
      if (focused && showsName(u, factionOf) && u.military && !far) ribbons.push({ id: u.id, pos: u.pos, name: u.name, x: foot.x, top: front.y + plaqueHeight(tw) + 6, w: tw, hexPx });
      if (mine || target || focused) badgesOnTop.push(() => faded(u.id, paint));
      else faded(u.id, paint);
    }
  } else for (const unit of order) faded(unit.id, () => {
    const fxHp = fxNow ? hpAt(fxNow.plan, `u${unit.id}`, fxNow.t) : undefined;
    const u = fxHp !== undefined && fxHp !== unit.hp ? { ...unit, hp: fxHp } : unit;
    const wp = inp.unitPos.get(u.id) ?? hxCenter(u.pos);
    const center = toScreen(wp);
    const k = `${u.pos.q},${u.pos.r}`;
    const tileStack = byTile.get(k);
    // One who is not there yet moves nobody aside.
    const sorted = tileStack ? edged ? tileStack.sorted.filter((s) => veilOf(s.id) < 1) : tileStack.sorted : [u];
    const anchor = tokenAnchor(center, w, h, hexPx, sorted, u.id, cityTiles.has(k), liftCovers, inp.unitPos.has(u.id));
    if (!anchor) return;
    let { x, y } = anchor;
    // Siege gear stays inside the hex even when a stack spreads its units.
    const hexBox = { cx: center.x, half: hexPx * (Math.sqrt(3) / 2) };
    if (anchor.lift > 0) {
      // The hit box covers what shows of the token above the banner: the figure, the owner roundel at its upper left
      // (radius about 9 px, drawn by drawPlayerNumber) and the order badge at its upper right. Often the roundel is all that pokes out.
      const left = Math.min(x - tw, x - tw * 0.9 - 10), top = Math.min(y - tw * 1.3, y - tw * 0.85 - 10), right = x + tw * 1.4;
      if (!edged?.has(u.id)) liftedHits.push({ hex: u.pos, rect: { x: left, y: top, w: right - left, h: y + tw * 1.3 - top } });
    }
    if (inp.cues?.length) unitStands.set(u.id, { x, y });
    const shift = inp.unitShift?.get(u.id);
    if (shift) { x += shift.x * z; y += shift.y * z; }
    const faction = factionOf.get(u.owner);
    const tile = tileIndex(u.pos, W, H);
    const animFrame = !far ? resolveUnitAnimFrame(u, faction, inp) : null;
    if (animFrame && inp.spriteIdle && inp.idle && !inp.unitMotion?.has(u.id)) {
      const r = animatedFigureRect(animFrame.meta, x, y, tw);
      if (r.x + r.w > 0 && r.x < w && r.y + r.h > 0 && r.y < h) spriteIdleVisible = true;
    }
    const stride = inp.march?.get(u.id);
    // Animated sprites already animate their stride; keep their ground anchor fixed instead of applying static token lift.
    if (stride && !animFrame) y += stride.lift * z;
    unitBottoms.set(tile, Math.max(unitBottoms.get(tile) ?? 0, y - S2(u.pos).y + tw + 4));
    const doomed = u.owner === view.me && !!inp.doomedUnits?.has(u.id);
    if (far) {
      drawPip(ctx, look, u.owner, u.military, x, y, tw, dpr, u.kind as UnitKind, factionOf.get(u.owner));
      const rank = u.military ? rankLevel(u.level ?? 0, factionOf.get(u.owner)) : null;
      if (rank) {
        if (rank >= 5) {
          // A gilt rim remains the far-tier cue for a veteran; the badge identifies the exact level.
          ctx.beginPath(); ctx.arc(x, y, tw + 2, 0, Math.PI * 2);
          ctx.strokeStyle = MAP_STYLES[look].tone.ink; ctx.lineWidth = 4; ctx.stroke();
          ctx.strokeStyle = MAP_STYLES[look].tone.chevron; ctx.lineWidth = 2.4; ctx.stroke();
        }
        // A unit you could attack carries the strength mark there instead: it already counts promotions.
        if (!strengthCue?.targets.has(u.id)) {
          const at = farRankRect(tw);
          drawRankInsignia(ctx, rank, x + at.x, y + at.y, at.w);
        }
      }
      if (u.hp < 100 || doomed) drawTokenHealth(ctx, look, u.hp, x, y, tw, 0, doomed);
      if (u.occupation_lock != null) lockMarks.push({ x, y, w: tw });
      // Far zoom keeps only the strength cue's direction: a small rising or falling mark beside the roundel, in place of a rank badge,
      // deferred until after all unit roundels so a unit directly to the right never covers it.
      if (strengthCue?.targets.has(u.id)) {
        const theirs = matchupStrength(u, factionOf.get(u.owner), strengthCue.sel, false), yours = matchupStrength(strengthCue.sel, strengthCue.selFaction, u, true);
        strengthMarks.push({ theirs, yours, x: x + tw + 6, y: y - tw, scale: 0.8, markOnly: true, neutral: strengthCue.neutralBarbarians && isBarbarian(u.owner) });
      }
      return;
    }
    if (u.occupation_lock != null) lockMarks.push({ x, y, w: tw });
    const hasMini = isBarbarian(u.owner) ? barbarianMiniature(u.kind as UnitKind) : !!miniatureImage(u.kind as UnitKind, faction);
    const unitTile = view.tiles[tileIndex(u.pos, view.width, view.height)];
    const embarked = isWaterTerrain(unitTile?.terrain);
    const rect = unitOverlapRect(x, y, tw, hasMini, u.military, u.hp < 100 || doomed);
    drawnUnits.push({ id: u.id, pos: u.pos, rect });
    if (embarked && inp.idle && !inp.unitPos.has(u.id)) {
      y += embarkedSwellOffset(u.id, idleT, hexPx, false);
    }
    // A veteran's name ribbon hangs below its base; where a city banner would cover it, the name waits for open ground.
    const nameRoom = showsName(u, factionOf) && !banners.some((bn) => !bn.far && rectsMeet(grow(bn.cover, 6), veteranNameBox(x, y, tw, hexPx)));
    const prop = siegePropFor(view, u);
    drawUnit(ctx, look, u, x, y, tw, dpr, u.owner === view.me, inp.pendingMarks.get(u.id), faction, prop, hexBox, u.owner === view.me && isColoniaFounder(view, u.id), embarked, animFrame, nameRoom ? { hexPx, out: ribbons } : null, doomed);
    if (strengthCue?.targets.has(u.id)) {
      strengthMarks.push({
        theirs: matchupStrength(u, faction, strengthCue.sel, false),
        yours: matchupStrength(strengthCue.sel, strengthCue.selFaction, u, true),
        x: x + tw * 0.95 + 5,
        y: y - tw * 0.85 - 5,
        scale: 1,
        markOnly: false,
        neutral: strengthCue.neutralBarbarians && isBarbarian(u.owner),
      });
    }
    if (tileStack && sorted.length > 2 && tileStack.badgeUnitId === u.id) drawBadge(ctx, look, x - tw, y - tw, tw * 0.45, String(sorted.length), true);
  });
  for (const m of strengthMarks) {
    drawStrengthChip(ctx, m.theirs, m.yours, m.x, m.y, FONTS[look].sans, m.scale, m.markOnly, m.neutral);
  }
  // A natural wonder's bonus pill that a resting counter would hide goes above the units (still under the banners).
  wonderPillsOverUnits();

  // Units that fell this turn stand (from the view before the turn) until their blow lands, then sink and fade.
  for (const g of inp.ghosts ?? []) {
    let { x, y } = worldToScreen(cam, w, h, g.x, g.y);
    if (x < -60 || x > w + 60 || y < -60 || y > h + 60 || g.alpha <= 0) continue;
    if (table) {
      // Its body falls in 3D, and its badge fades with it.
      const faction = factionOf.get(g.unit.owner), solid = inp.modeledUnits?.get(g.unit.id), { badge } = pieceSpot(cam, w, h, solid ?? g, pieceShape(view, g.unit, faction, solid?.home, solid?.boarding));
      ctx.save();
      ctx.globalAlpha = g.alpha;
      drawPieceBadge(ctx, g.unit, badge, badgeRadius(hexPx), dpr, faction);
      ctx.restore();
      continue;
    }
    if (cityTiles.has(`${g.unit.pos.q},${g.unit.pos.r}`) && !far) y += hexPx * CITY_UNIT_DROP;
    y += g.sink * z;
    ctx.save();
    ctx.globalAlpha = g.alpha;
    // It topples about its feet.
    if (g.tilt) { const fy = y + tw; ctx.translate(x, fy); ctx.rotate(g.tilt); ctx.translate(-x, -fy); }
    if (far) drawPip(ctx, look, g.unit.owner, g.unit.military, x, y, tw, dpr, g.unit.kind as UnitKind, factionOf.get(g.unit.owner));
    else if (isBarbarian(g.unit.owner)) drawBarbarianToken(ctx, look, g.unit.kind as UnitKind, g.unit.military, x, y, tw, dpr);
    else drawToken(ctx, look, g.unit.kind as UnitKind, mapPlayerColor(g.unit.owner), g.unit.military, x, y, tw, dpr, g.unit.owner, 1, factionOf.get(g.unit.owner));
    ctx.restore();
  }

  // A ribbon that would cover another unit (its roundel or figure) waits for open ground, like one under a city banner;
  // the selected or hovered veteran shows its name over a neighbour, drawn last (a city banner still hides it: `nameRoom`).
  // The ribbons drawn this frame (ids), so a newly named veteran's unfurl starts when it is first on screen.
  const ribbonIds: number[] = [];
  const focusRibbon = (r: VeteranRibbon) => r.id === inp.selectedUnit || (inp.hover != null && r.pos.q === inp.hover.q && r.pos.r === inp.hover.r);
  for (const r of [...ribbons].sort((a, b) => Number(focusRibbon(a)) - Number(focusRibbon(b)))) {
    const layout = veteranNameLayout(ctx, look, r.name, r.x, r.top, r.w, r.hexPx);
    if (!focusRibbon(r) && ribbonCoversUnit(layout.rect, r.id, drawnUnits)) continue;
    ribbonIds.push(r.id);
    const open = inp.ribbonUnfurl?.get(r.id) ?? 1;
    if (open > 0) faded(r.id, () => drawVeteranName(ctx, layout, open));
  }

  const pinHits = drawCityPins(ctx, inp.cityPins ?? [], (h) => vc.byTile.has(`${h.q},${h.r}`), S2, hexPx);

  // Team pings sit above the tokens and under every city banner. Armed, the hovered tile shows a ghost ring.
  if (inp.pings?.length) drawPings(ctx, inp.pings, S2, hexPx, S.tone.vellum, !!inp.reducedMotion);
  if (inp.pingArmed && inp.hover && tileIndex(inp.hover, W, H) >= 0) drawPingGhost(ctx, S2(inp.hover), hexPx, S.tone.vellum);

  // The city a mission's button led to: the ring lies under its banner, whose own light follows once it is drawn.
  const shimmer = inp.shimmer, litBanner = shimmer?.look ? banners.find((b) => !b.far && b.c.pos.q === shimmer.hex.q && b.c.pos.r === shimmer.hex.r) : undefined;
  const litPlate = litBanner && bannerRect(look, litBanner.spec, litBanner.x, litBanner.y, litBanner.fs, dpr);
  const litBox = litPlate && { ...litPlate, x: litPlate.x + (litBanner.off?.x ?? 0), y: litPlate.y + (litBanner.off?.y ?? 0) };
  const lit = shimmer?.look ? { look: shimmer.look, ...S2(shimmer.hex), span: Math.max(hexPx, (litBox?.w ?? 0) / 2) } : null;
  if (lit) {
    const wp = hxCenter(shimmer!.hex);
    ctx.save();
    if (table) layFlat(ctx, cam, w, h, wp.x, wp.y);
    drawShimmerTile(ctx, lit.look, lit.x, lit.y, hexPx, lit.span);
    ctx.restore();
  }

  // Zoomed out, the names go over the units, so a stack never hides a city's name.
  for (const { far: city, alpha } of banners) if (city?.name) drawSprite(ctx, city.name.sprite, city.name.x, city.name.y, alpha);
  // Zoomed out, an automated city wears an "Auto" tag above its seal (zoomed in, the banner's meter strip carries it).
  for (const { c, far } of banners) {
    if (far && focusOf(c)) drawTag(ctx, look, far.x, far.y - far.seal.ay - 15, 'Auto', 'neutral');
  }

  // Zoomed in, every banner above the units; a city under attack also wears its alarm: a ring
  // (steady under reduced motion) and a siege badge, on top of the banner or seal at both zoom levels.
  const route = table ? routeBoxes(inp, S2) : [];
  const touchBanners = !!globalThis.matchMedia?.('(pointer: coarse)').matches;
  // On the 3D map a sign nearly clears over whoever fights behind it, the fallen too (signFade.ts): only for this view's own fights.
  const fighters = table && !far && fxNow && fxNow.plan.seat === view.me && fxNow.plan.turn === view.turn && banners.length ? [...drawnUnits, ...[...losses].map(([id, { rect }]) => ({ id, rect }))].map(({ id, rect }) => ({ rect, share: fightShare(fxNow.plan, id, fxNow.t) })) : [];
  const overFight = (box: Rect, alpha: number) => alpha + Math.min(0, BANNER_FIGHT_ALPHA - alpha) * Math.max(0, ...fighters.filter((f) => rectsMeet(box, f.rect)).map((f) => f.share));
  for (const { c, spec, x, y, fs, alpha, meters, cover, far: city, off } of banners) {
    const level = siege.get(c.id);
    if (city) {
      if (!level) continue;
      const rad = sealRadius(hexPx);
      drawSiegeSealRing(ctx, city.x, city.y, rad, level, inp.pulseTime ?? inp.time, inp.reducedMotion);
      ambient.push(siegeSealRingBox(city.x, city.y, rad));
      const mark = table ? alarmBy(city) : { x: 1, y: -1 };
      drawSiegeBadge(ctx, city.x + mark.x * rad * 0.85, city.y + mark.y * rad * 0.85, 8, dpr);
    } else {
      const motion = bannerMotion?.get(c.id);
      // A 3D garrison can project above its own roofs, unlike a flat counter.
      const overlapAlpha = overFight(cover, route.some((r) => rectsMeet(cover, r)) ? BANNER_FOCUS_ALPHA
        : bannerUnitOverlapAlpha(cover, table ? null : c.pos, c.id === inp.selectedCity, drawnUnits, inp.hover, inp.selectedUnit ?? (table ? selAir : null), touchBanners));
      const baseAlpha = alpha * (motion?.alpha ?? 1);
      const drawAlpha = baseAlpha * overlapAlpha;
      if (drawAlpha <= 0.01) continue;
      const healthAlpha = overlapAlpha < 1 ? Math.max(overlapAlpha, BANNER_HEALTH_MIN_ALPHA) * baseAlpha : baseAlpha;
      // A city just taken has units round it, and "Occupied" is what its sign must still say.
      const metersAlpha = meters[0] === OCCUPIED_METER ? healthAlpha : drawAlpha;
      ctx.save();
      if (off) ctx.translate(off.x, off.y);
      if (motion && motion.sx !== 1) { ctx.translate(x, 0); ctx.scale(motion.sx, 1); ctx.translate(-x, 0); }
      const r = drawBanner(ctx, look, spec, x, y + (motion?.dy ?? 0), fs, dpr, drawAlpha);
      if (level) {
        const barY = r.y + r.h + SIEGE_BAR_GAP;
        const bar = cityBar(c);
        ctx.globalAlpha = healthAlpha;
        drawSiegeBar(ctx, x, barY, Math.min(Math.max(r.w - 8, 64), 128), bar.value, bar.max, FONTS[look].sans, true, bar.walls, cityExposed(view, c) ? c.population : 0, itemName({ kind: 'Building', building: 'Walls' }, view.players.find((p) => p.id === c.owner)?.faction));
        if (meters.length) {
          ctx.globalAlpha = metersAlpha;
          drawBannerMeters(ctx, look, meters, x, barY + SIEGE_BAR_H + 4, dpr);
        }
        ctx.globalAlpha = healthAlpha;
        if (off) ctx.translate(-off.x, -off.y);
        drawSiegeRing(ctx, cover, level, inp.pulseTime ?? inp.time, inp.reducedMotion, overFight(cover, 1));
        ambient.push(siegeRingBox(cover));
        // On the 3D table the badge keeps its corner and fades over a unit under it, also where the banner itself is clear of that unit.
        const under = table ? overFight(siegeBadgeBox(cover), bannerUnitOverlapAlpha(siegeBadgeBox(cover), null, false, drawnUnits, inp.hover, inp.selectedUnit ?? selAir)) : 1;
        ctx.globalAlpha = under < 1 ? under * baseAlpha : healthAlpha;
        drawSiegeBadge(ctx, cover.x + cover.w, cover.y, 11, dpr);
      } else {
        const bar = cityBar(c);
        const hurt = c.visible && bar.value < bar.max;
        if (meters.length) {
          ctx.globalAlpha = metersAlpha;
          drawBannerMeters(ctx, look, meters, x, r.y + r.h + (hurt ? 6 : 1), dpr);
        }
        if (hurt) {
          ctx.globalAlpha = healthAlpha;
          const f = Math.max(0, bar.value / bar.max);
          const bw = Math.min(r.w - 16, 72), bx = x - bw / 2, by = r.y + r.h + 1;
          // A Walls bar sits on a dark track with a small tower at its left end, so a rival's stone fill never reads as empty (UI review, PR 212).
          ctx.fillStyle = bar.walls ? WALLS_TRACK : TOKEN_INK.atlas.paper; ctx.fillRect(bx, by, bw, 4);
          ctx.fillStyle = bar.walls ? WALLS_STONE : healthColor(f); ctx.fillRect(bx, by, bw * f, 4);
          // Rules 141: at 0 health with nobody inside, the empty bar shows the population the next hits kill.
          if (!bar.walls && cityExposed(view, c)) drawPopulationNotches(ctx, bx, by, bw, 4, c.population);
          ctx.strokeStyle = TOKEN_INK.atlas.ink; ctx.lineWidth = 0.8; ctx.strokeRect(bx, by, bw, 4);
          if (bar.walls) {
            // The banner's own Walls icon, not a second drawing of it (art review, PR 212).
            const ic = tintedIcon(c.constantinople_walls ? 'building-wallsofconstantinople' : 'building-walls', TOKEN_INK.atlas.ink, Math.ceil(10 * dpr));
            if (ic) ctx.drawImage(ic, bx - 11, by - 3, 10, 10);
          }
        }
      }
      ctx.restore();
    }
  }
  if (lit && litBanner && litBox) drawShimmerBanner(ctx, lit.look, lit.x, lit.span, litBox, dpr, (g) => { g.translate(litBanner.off?.x ?? 0, litBanner.off?.y ?? 0); drawBanner(g, look, litBanner.spec, litBanner.x, litBanner.y, litBanner.fs, dpr); g.translate(-(litBanner.off?.x ?? 0), -(litBanner.off?.y ?? 0)); });
  for (const paint of badgesOnTop) paint();
  for (const m of tableStrengthMarks) {
    drawStrengthChip(ctx, m.theirs, m.yours, m.x, m.y, FONTS[look].sans, m.scale, m.markOnly, m.neutral);
  }
  for (const m of lockMarks) drawLockMark(ctx, look, m.x, m.y, m.w);
  // Industry (Beta) (#3333): cut badges on enemy-interrupted road passes sit above occupying units.
  drawCorridorCutMarkers(ctx, view, inp.selectedCity, S2, hexPx, w, h, look);

  // Air-wing furniture stays on the banner edge, after the banners.
  if (vc.ownAirByCity.size) {
    for (const b of banners) {
      const wing = vc.ownAirByCity.get(b.c.id);
      if (!wing?.length) continue;
      // An original capital's star seal hangs off the banner's right end: the wing badge sits left of it.
      const answer = inp.wingMarks?.get(b.c.id), y = b.cover.y - 4;
      let x = b.cover.x + b.cover.w - 2 - (b.spec.capital && !b.far ? 2 * capitalSealRadius(b.fs) + 2 : 0);
      // Only move the disc if it hides the selected aircraft. Try the opposite end first.
      const flag = table && airUnit && wing.some(a => a.id === selAir) && unitHits.find(u => u.id === selAir)?.rect;
      if (flag && wingCovers(x, y, !!answer, flag)) {
        const alarm = siege.has(b.c.id) && siegeBadgeBox(b.cover);
        const left = b.cover.x + 2 + (b.spec.goal && !b.far ? 2 * capitalSealRadius(b.fs) + 2 : 0);
        for (let at = left; at < x; at += 2) {
          if (alarm && wingCovers(at, y, !!answer, alarm)) continue;
          if (!unitHits.some(u => wingCovers(at, y, !!answer, u.rect))) { x = at; break; }
        }
      }
      ctx.save();
      ctx.fillStyle = TOKEN_INK.atlas.paper;
      ctx.strokeStyle = inp.seatColor;
      ctx.lineWidth = 1.5;
      ctx.beginPath(); ctx.arc(x, y, 12, 0, Math.PI * 2); ctx.fill(); ctx.stroke();
      const icon = tintedIcon(wing.some((a) => isFighter(a.kind)) ? 'unit-fighter' : 'unit-bomber', TOKEN_INK.atlas.ink, Math.ceil(15 * dpr));
      if (icon) ctx.drawImage(icon, x - 9.5, y - 7.5, 15, 15);
      // The count on its own parchment chip, so it never straddles the disc's rim.
      ctx.beginPath(); ctx.arc(x + 9, y + 9, 6, 0, Math.PI * 2); ctx.fill(); ctx.strokeStyle = TOKEN_INK.atlas.ink; ctx.lineWidth = 1; ctx.stroke();
      ctx.fillStyle = TOKEN_INK.atlas.ink;
      ctx.font = `bold 9px ${FONTS[look].sans}`;
      ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
      ctx.fillText(String(wing.length), x + 9, y + 9.5);
      ctx.restore();
      // The wing's answer this turn, worn like a land unit's order badge, on the disc's other shoulder.
      if (answer) drawBadge(ctx, look, x - 11, y - 9, 7, '', true, answer === 'guard' ? 'fortify' : MARK_ICON[answer]);
    }
  }

  if (inp.lensTiles?.length) {
    const medallions = resourceDetail(hexPx) === 'medallions';
    const cityAt = vc.townTiles;
    const unitsAt = vc.unitsAtTile;
    drawLens(ctx, inp.lensTiles, cam, w, h, W, dpr, look, 'labels', unitBottoms, [...(inp.lensAvoid ?? []), ...bannerCovers],
      (i) => medallions && view.tiles[i]?.resource && view.tiles[i]?.explored ? medallionTop(hexPx, cityAt.has(i), (unitsAt.get(i) ?? 0) > 1) : 0, { yieldsOn: overlays.yields, yieldRects: overlays.yields && inp.lensTiles.some((t) => t.rank) ? yieldClusterRects(yieldTiles, cam, w, h, W, mapCovers) : [], hold: steady('site') });
  }

  if (inp.reportArrow && inp.reportArrow.alpha > 0) {
    const r = inp.reportArrow;
    const b = S2(r.to);
    const ink = S.ink.attack, halo = S.tone.vellum;
    ctx.save();
    ctx.globalAlpha = r.alpha;
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    const stroke = (path: () => void, width: number) => {
      for (const [color, w] of [[halo, width + 3], [ink, width]] as const) {
        ctx.beginPath(); path(); ctx.strokeStyle = color; ctx.lineWidth = w; ctx.stroke();
      }
    };
    const ring = Math.max(8, hexPx * 0.62);
    stroke(() => ctx.arc(b.x, b.y, ring, 0, Math.PI * 2), 2.5);
    if (r.from) {
      const a = S2(r.from);
      const len = Math.hypot(b.x - a.x, b.y - a.y);
      if (len > 1) {
        const ux = (b.x - a.x) / len, uy = (b.y - a.y) / len;
        const start = { x: a.x + ux * hexPx * 0.3, y: a.y + uy * hexPx * 0.3 };
        const tip = { x: b.x - ux * ring, y: b.y - uy * ring };
        const head = Math.max(8, Math.min(16, hexPx * 0.4));
        const side = (k: number) => ({ x: tip.x - ux * head - uy * head * 0.55 * k, y: tip.y - uy * head + ux * head * 0.55 * k });
        stroke(() => { ctx.moveTo(start.x, start.y); ctx.lineTo(tip.x - ux * head * 0.6, tip.y - uy * head * 0.6); }, 3.5);
        stroke(() => ctx.arc(start.x, start.y, 3.5, 0, Math.PI * 2), 2);
        const [l, rr] = [side(1), side(-1)];
        ctx.beginPath(); ctx.moveTo(tip.x, tip.y); ctx.lineTo(l.x, l.y); ctx.lineTo(rr.x, rr.y); ctx.closePath();
        ctx.strokeStyle = halo; ctx.lineWidth = 3; ctx.stroke();
        ctx.fillStyle = ink; ctx.fill();
      }
    }
    ctx.restore();
  }

  // Where the turn's damage figures go: placed before the fights are drawn, whose captions keep clear of them.
  const cueSize = Math.round(Math.max(12, Math.min(18, hexPx * 0.5)));
  const cues = inp.cues ?? [];
  const figures = (table ? cues.filter((c) => c.unit == null) : cues).map((c) => {
    const own = c.unit == null ? banners.find((b) => hexEq(b.c.pos, c.hex))?.cover : undefined;
    // Where a unit fell behind a banner, its token was drawn raised: the word goes over that.
    const tile = S2(c.hex);
    if (!own && !far && !table) tile.y -= bannerLift(tile.x, tile.y, tw, hexPx, liftCovers);
    const spot = cueSpot(c.text, cueSize, hexPx, tile, c.unit != null ? unitStands.get(c.unit) : undefined, table ? badgeRadius(hexPx) + 6 : far ? tw : tw * 1.85 + 11, own, bannerCovers, far);
    return { cue: c, text: c.text, own: !!own, spot };
  }).sort((a, b) => Number(b.own) - Number(a.own));
  // A city's figure keeps its place; the others step clear of it.
  const spots = spreadCues(figures, cueSize, bannerCovers);
  const figureBoxes = figures.map((f, i) => cueBox(f.text, cueSize, spots[i]));
  if (table && cues.length) {
    // Choose sides with everyone at rest. A charge or a fading badge must not move a neighbour's word.
    const resting = far ? restingBadges(view, cam, w, h, vc.factionOf, vc.byTile, plane, planeAlarm) : pieces;
    const all = [...resting, ...losses.values()];
    const covers = [...bannerCovers, ...all.map((p) => p.badge), ...(inp.panelFaces ?? []), ...figureBoxes];
    const bodies = all.map((p) => p.rect);
    ctx.save();
    ctx.font = `700 ${cueSize}px ${FONTS[look].sans}`;
    // The fight is known from the plan, during the playback and after it: a label keeps its place.
    const played = inp.fx?.plan ?? inp.ended, fights = played && !inp.reducedMotion && played.seat === view.me && played.turn === view.turn ? fightSpaces(inp, played, vc.factionOf) : [];
    const leavers = fights.length ? played!.crossings : undefined;
    const atRest = (u: UnitView, pos: Hex) => {
      const f = factionOf.get(u.owner), spot = pieceSpot(cam, w, h, hxCenter(pos), pieceShape(view, { ...u, pos }, f)), badge = badgeRect(spot.badge, badgeRadius(hexPx), u, f, false, false);
      return { pos, badge, rect: pieceRect(spot, badge, z) };
    };
    // A survivor keeps the space by its base while a loss beside it fades.
    for (const c of [...cues].sort((a, b) => Number(!!a.fallen) - Number(!!b.fallen))) {
      if (c.unit == null) continue;
      const lost = losses.get(c.unit);
      if (c.fallen && !lost && !inp.reducedMotion) continue;
      const alpha = lost?.alpha ?? c.alpha;
      // A rival that goes out of sight is not in the new view, and its number outlasts it: that stays by the place where the unit was struck.
      const left = lost ? undefined : leavers?.get(c.unit), gone = left?.gone ? left.unit : undefined, rest = gone ? atRest(gone, c.hex) : resting.find((p) => p.id === c.unit), here = S2(c.hex);
      const rect = lost?.rect ?? (far ? rest?.badge : rest?.rect) ?? { ...here, w: 0, h: 0 };
      const end = rest ? S2(rest.pos) : here;
      const front = lost?.front ?? { x: end.x, y: rect.y + rect.h };
      const travel = { x: here.x - end.x, y: here.y - end.y };
      const width = ctx.measureText(c.text).width + (c.fallen ? cueSize + 4 : 0);
      const at = tableCueSpot(front, rect, width, cueSize, w, h, covers, { bodies, markers: medallions, loss: !!c.fallen, travel, now: gone ? undefined : unitStands.get(c.unit), ...besideFight(fights, c.unit, !!c.fallen) });
      if (!at) continue;
      const spot = { x: at.x, y: at.y, down: true, under: at.y };
      covers.push(at.box);
      figureBoxes.push(at.box);
      figures.push({ cue: { ...c, alpha, rise: 0 }, text: c.text, own: false, spot });
      spots.push(spot);
    }
    ctx.restore();
  }

  // Combat playback: missiles, clashes, losses and captures over the units and banners, under the damage cues.
  // The 3D map shows none of a fight of another seat or turn: its board casts nobody for it, and its marks could tell what this seat may not see.
  if (inp.fx && (!table || inp.fx.plan.seat === view.me && inp.fx.plan.turn === view.turn)) {
    const f0 = performance.now();
    // A volley can outlive its shooter. Keep the last stand, even in a shared hex, only where this seat saw him fall.
    const shooterPlace = (id: number) => {
      const standing = inp.modeledUnits?.get(id);
      if (standing || !inp.modeledUnits) return standing;
      const { plan, t } = inp.fx!, death = plan.deaths.find(d => d.unit.id === id);
      if (!death || t < death.t + fallTimes(plan).gone) return;
      const at = deathPos(plan, death);
      if (view.tiles[tileIndex(pixelToHex(at.x, at.y, HEX_SIZE), W, H)]?.visible) return contactPlace(inp, death) ?? undefined;
    };
    const fxView: FxView = { toScreen: (p) => worldToScreen(cam, w, h, p.x, p.y), hexPx, far, w, h, colorOf: mapPlayerColor, plates: bannerCovers, figures: figureBoxes,
      cityGround: (id) => {
        const c = view.cities.find((x) => x.id === id);
        if (!c) return null;
        const p = S2(c.pos);
        // Use the same ground anchor as the town/ring artwork.
        return { x: p.x, y: p.y + (far ? CITY_DROP : cityDrawDrop()) * z };
      },
      muzzle: (s, defender) => {
        if (!table) return null;
        let u: UnitView | undefined, posed: (Pt & { home?: number }) | undefined;
        if ('attacker' in s) {
          if (s.attacker === null || !inp.modeledUnits) return null;
          const live = view.units.find((x) => x.id === s.attacker) ?? inp.ghosts?.find((g) => g.unit.id === s.attacker)?.unit;
          if (live && !inp.modeledUnits.has(s.attacker)) return null;
          u = live ?? inp.fx!.plan.ghosts.get(s.attacker);
          if (!u || !live && inp.paintedUnits?.has(s.attacker)) return null;
          posed = contactPlace(inp, s) ?? undefined;
        } else {
          // One who falls later in the turn shoots too: he is among the ghosts, and posed only where this seat may see him.
          if (s.kind === 'stone' || s.kind === 'bombs') return null;
          if (s.shooter === null) return null;
          // Where he let go, though he may have moved on since.
          posed = shooterPlace(s.shooter) && (contactPlace(inp, s) ?? undefined);
          u = posed && (view.units.find((x) => x.id === s.shooter) ?? inp.fx!.plan.ghosts.get(s.shooter));
        }
        if (!u || !posed) return null;
        const { at, start, groundGun, position } = weaponOnScreen(cam, w, h, view, u, factionOf.get(u.owner), s, posed, !far, defender);
        const turn = groundGun ? gunTurn(u.kind, factionOf.get(u.owner)) : 0;
        const rear = start.rear && up(weaponSpot(at, s, start.rear), start.rear.high - STONE);
        return { ...position, tail: start.tail, strike: start.strike, rear, missile: start.missile, ...(turn && { turn }) };
      },
    };
    const { plan } = inp.fx, up = (p: Pt, rise: number, kind?: UnitKind) => overWheels(cam, w, h, p, p, rise, kind);
    if (table) fxView.plane = (of, which, t) => {
      const { solid, share, spot } = seenIn(plan, view, inp.flyers, of, which, t);
      return { solid, share, at: solid && spot ? middleOf(cam, w, h, spot) : null };
    };
    const defender = (c: FxClash | FxShot, gone = false) => {
      if (!table) return null;
      const posed = defenderAtContact(inp, c, gone);
      if (!posed) return null;
      const stand = table.board.stand(cam, w, h, posed);
      return { ...stand, kind: posed.kind, owner: posed.owner };
    };
    const fell = (d: FxDeath) => {
      // Landing dust starts on the same stand as the blow. Smoke can outlast the model.
      const blow = table && d.atContact && plan.clashes.find(c => c.defender === d.unit.id && c.t === d.t);
      return (blow && defender(blow, inp.fx!.t >= d.t + fallTimes(plan).gone)) || deathPos(plan, d);
    };
    if (table) drawTableFx(ctx, plan, inp.fx.t, { ...fxView, plates: bannerCovers, up, factionOf, badges: unitHits, reducedMotion: inp.reducedMotion, defender, previousT: inp.fx.previousT,
      visibleShooter: id => !!(inp.paintedUnits?.has(id) || shooterPlace(id)),
      ground: (p) => groundUnder(view.tiles[tileIndex(pixelToHex(p.x, p.y, HEX_SIZE), view.width, view.height)]?.terrain) }, fell);
    else drawCombatFx(ctx, inp.fx.plan, inp.fx.t, fxView, fell);
    const fms = performance.now() - f0;
    perf.fxFrames++;
    perf.fxMs += fms;
    perf.fxMaxMs = Math.max(perf.fxMaxMs, fms);
  }
  // Payoff moments over the units and banners: survey stakes, rising buildings and wonders.
  if (moments && momentView) {
    const m0 = performance.now();
    drawMomentFx(ctx, moments.plan, moments.t, momentView);
    const mms = performance.now() - m0;
    perf.momentFrames++;
    perf.momentMs += mms;
    perf.momentMaxMs = Math.max(perf.momentMaxMs, mms);
  }

  // The hovered or clicked improvement tile: a heavy ring above the unit counters, so a unit standing
  // on the tile never hides what the picker row points at.
  if (!table && inp.improve && (inp.improve.hover || inp.improve.pick)) {
    worldT();
    drawImproveHot(ctx, inp.improve, inp.seatColor, px);
    screenT();
  }

  // The placement's hovered tile, above the unit counters so a unit standing on it never hides it. Drawn before the price chips so its wash never dims its own price.
  if (!table && inp.place?.hover) {
    worldT();
    drawTileCandidates(ctx, [inp.place.hover], inp.place.hover, S.tone.gold, px, 0.3, 4.2);
    screenT();
  }
  // Gold prices while a tile is being bought (greyed when the treasury cannot pay), and the mark on a queued purchase,
  // above the unit counters so a unit standing on the tile never hides its price.
  const chips = [...(inp.place?.prices ?? []).map((t) => ({ ...t, queued: false })), ...(inp.tileBuys ?? []).map((t) => ({ ...t, affordable: true, queued: true }))];
  if (!table && inp.tileBuys?.length) {
    worldT();
    drawQueuedBuys(ctx, inp.tileBuys, inp.seatColor, px);
    screenT();
  }
  if (chips.length && hexPx >= 22) drawPriceChips(ctx, chips, S2, hexPx, inp.seatColor, S, FONTS[look].sans);
  // The tile that holds the progress of the wonder being placed, above the counters too.
  const kept = inp.place?.kept, keptAt = kept && hexPx >= 22 ? S2(kept.tile) : null;
  if (kept && keptAt) drawKeptChip(ctx, kept.text, keptAt, hexPx, inp.seatColor, S, FONTS[look].sans);

  // Planned air strikes and recons: the aircraft stays home, so the order's mark is on its target, above the unit
  // counters so the unit struck never hides it. A strike wears a reticle, a recon a plain ring.
  for (const l of inp.pendingLines) {
    if (l.air !== 'strike' && l.air !== 'recon') continue;
    const b = S2(l.to);
    const r = Math.max(7, hexPx * 0.4);
    const ink = l.attack ? S.ink.attack : S.ink.route;
    ctx.save();
    for (const [stroke, width] of [[S.tone.vellum, 4.5], [ink, 2.2]] as const) {
      ctx.beginPath();
      ctx.arc(b.x, b.y, r, 0, Math.PI * 2);
      if (l.air === 'strike') for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) { ctx.moveTo(b.x + dx * r * 0.55, b.y + dy * r * 0.55); ctx.lineTo(b.x + dx * r * 1.3, b.y + dy * r * 1.3); }
      ctx.strokeStyle = stroke; ctx.lineWidth = width; ctx.stroke();
    }
    ctx.restore();
  }

  // The aircraft picker's candidates, above the unit counters so a unit standing on a target never hides it.
  if (inp.air?.pickKind) {
    if (!table) {
      worldT();
      drawAirCandidates(ctx, inp.air, inp.air.pickKind === 'strike' ? S.ink.attack : inp.seatColor, px);
      screenT();
    }
    drawAirOffscreen(ctx, inp.air, (x, y) => worldToScreen(cam, w, h, x, y), inp.seatColor, FONTS[look].sans, { w, h }, inp.lensAvoid);
  }

  // Battle results from the last turn: damage and losses by the units and cities that took them, fading out.
  for (const [i, { cue: c }] of figures.entries()) {
    if (c.alpha <= 0) continue;
    const p = spots[i];
    ctx.save();
    ctx.globalAlpha = c.alpha;
    ctx.font = `700 ${cueSize}px ${FONTS[look].sans}`;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.lineJoin = 'round';
    ctx.lineWidth = 4;
    ctx.strokeStyle = S.tone.vellum;
    const ty = p.y - c.rise;
    let tx = p.x;
    if (c.fallen) {
      // The winner may now stand on this hex. Keep the fallen unit's own colour and symbol with the word.
      const { owner, unit_kind } = c.fallen, cloth = isBarbarian(owner) ? S.barb.ink : mapPlayerColor(owner);
      const icon = tintedIcon(unitIconName(unit_kind, factionOf.get(owner)), symbolInk(cloth), (cueSize - 3) * dpr);
      const x = p.x - ctx.measureText(c.text).width / 2 - 2;
      ctx.beginPath();
      ctx.arc(x, ty, cueSize / 2, 0, Math.PI * 2);
      ctx.stroke();
      ctx.fillStyle = cloth;
      ctx.fill();
      if (icon) ctx.drawImage(icon, x - icon.width / dpr / 2, ty - icon.height / dpr / 2, icon.width / dpr, icon.height / dpr);
      tx += (cueSize + 4) / 2;
    }
    ctx.strokeText(c.text, tx, ty);
    ctx.fillStyle = c.tone === 'bad' ? S.tone.bad : c.tone === 'good' ? S.tone.good : S.tone.ink;
    ctx.fillText(c.text, tx, ty);
    ctx.restore();
  }

  const celebration = inp.celebration;
  if (celebration?.moment.at && !celebration.reduced) {
    const { moment, elapsed, reduced } = celebration;
    const p = S2(moment.at!);
    const f = celebrationFrame(elapsed, reduced);
    const gold = moment.tier === 'notable' ? S.tone.goldNotable : S.tone.gold;
    const outline = S.tone.vellum;
    ctx.save();
    ctx.strokeStyle = gold;
    ctx.fillStyle = gold;
    ctx.lineWidth = moment.tier === 'minor' ? 2 : 3;
    ctx.globalAlpha = moment.tier === 'major' || moment.tier === 'legendary' ? Math.max(.55, f.alpha) : f.alpha;
    // A quiet gilt rule below the label is enough; radiating rings and spokes hid the city and its border.
    if (moment.scout) {
      const to = S2(moment.scout.to);
      ctx.globalAlpha = .6;
      ctx.setLineDash([4, 5]); ctx.beginPath(); ctx.moveTo(p.x, p.y); ctx.lineTo(to.x, to.y); ctx.stroke(); ctx.setLineDash([]);
      ctx.beginPath(); ctx.arc(to.x, to.y, hexPx * .7, 0, Math.PI * 2); ctx.stroke();
    }
    ctx.globalAlpha = 1;
    ctx.font = `700 15px ${FONTS[look].sans}`;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.strokeStyle = outline;
    ctx.lineWidth = 4;
    const caption = moment.tier === 'minor' ? moment.effect : moment.title;
    // On a paper slip over the celebrated hex itself, below its centre: at 1.65 hexes down it sat
    // on a unit in the next row (playtest-6); the slip keeps it legible over the city art.
    const cy = p.y + hexPx * 0.5;
    const cw = ctx.measureText(caption).width + 14;
    ctx.globalAlpha = .92;
    ctx.fillStyle = outline;
    ctx.fillRect(p.x - cw / 2, cy - 11, cw, 22);
    ctx.globalAlpha = 1;
    ctx.lineWidth = 1;
    ctx.strokeStyle = gold;
    ctx.strokeRect(p.x - cw / 2 + .5, cy - 10.5, cw - 1, 21);
    ctx.fillStyle = gold;
    ctx.fillText(caption, p.x, cy + 1);
    ctx.beginPath(); ctx.moveTo(p.x - cw / 3, cy + 14); ctx.lineTo(p.x + cw / 3, cy + 14); ctx.stroke();
    ctx.restore();
  }

  const ms = performance.now() - t0;
  if (perf.measureFrames)
    performance.measure('legatum:mapDraw', { start: t0, end: t0 + ms });
  perf.frames++;
  perf.drawMs += ms;
  noteMapDraw(ms, terrain.lastWorkMs);
  noteGameMapDrawn();
  perf.workMs += terrain.lastWorkMs;
  perf.maxMs = Math.max(perf.maxMs, ms);
  // City banners, so hover cards can keep clear of them (a card over your own city's banner hides it).
  // idle: whether idle life has anything in view to move (the loop stops ticking for it when not).
  return { pending, labelRects, bannerRects: banners.map((b) => b.cover),
    bannerHits: banners.map((b) => {
      const at = { x: b.x + (b.off?.x ?? 0), y: b.y + (b.off?.y ?? 0) }, rect = b.far ? b.cover : bannerRect(look, b.spec, at.x, at.y, b.fs, dpr);
      // What is drawn: the plate, then the strip under it (meters, siege bar or HP bar), centred and no wider than they are.
      const under = Math.max(b.meters.length ? bannerMetersSize(look, b.meters, dpr).w : 0, siege.has(b.c.id) ? Math.min(Math.max(rect.w - 8, 64), 128) : 0, barHurt(b.c, cityHp(b.c)) ? Math.min(rect.w - 16, 72) : 0);
      const parts = b.far ? [b.cover] : [rect, { x: at.x - under / 2, y: rect.y + rect.h, w: under, h: b.cover.h - rect.h }];
      return { city: b.c, rect, cover: b.cover, parts, far: !!b.far };
    }),
    liftedHits, unitHits, pinHits,
    idle: idleLive > 0, spriteIdle: spriteIdleVisible, ring, ambient, ribbonIds };
}

/** The hexes a shot can hit, and those out of its sight. On the 3D table a wood's dark crowns need stronger marks than open ground. */
export function drawTargets(ctx: CanvasRenderingContext2D, view: PlayerView, { valid, blocked }: { valid: Hex[]; blocked: Hex[] }, S: MapStyle, px: number, table: boolean) {
  const wooded = (hx: Hex) => table && view.tiles[tileIndex(hx, view.width, view.height)]?.terrain === 'Forest';
  const open = (hx: Hex) => !wooded(hx);
  const mark = (tiles: Hex[], fill: string, line: string, width: number) => {
    if (!tiles.length) return;
    ctx.beginPath();
    for (const hx of tiles) {
      const p = hexToPixel(hx, HEX_SIZE);
      hexPath(ctx, p.x, p.y, HEX_SIZE * 0.96);
    }
    ctx.fillStyle = fill;
    ctx.fill();
    ctx.strokeStyle = line;
    ctx.lineWidth = width * px;
    ctx.stroke();
  };
  mark(valid.filter(open), rgba(S.ink.attack, 0.16), rgba(S.ink.attack, 0.6), 1.5);
  mark(valid.filter(wooded), rgba(S.ink.attack, 0.5), S.ink.attack, 2.5);
  ctx.setLineDash([4 * px, 4 * px]);
  mark(blocked.filter(open), S.tone.wash, S.tone.attackWash, 1.5);
  mark(blocked.filter(wooded), S.tone.woodWash, S.tone.woodDash, 2);
  ctx.setLineDash([]);
}

/**
 * Limited wars: occupied land keeps the occupier's tint, under bold stripes in the colour of the empire it belongs to.
 * Each stripe has a pale or ink edge, so a grey or ground-coloured one never reads as shadow (#4607).
 * World transform. Under towns, roads and medallions on the 2D map; on the page the 3D table lays on its land.
 */
function drawOccupied(ctx: CanvasRenderingContext2D, view: PlayerView, px: number) {
  const W = view.width, H = view.height;
  for (const { legal, tiles } of viewCacheOf(view).occupied) {
    const theirs = mapPlayerColor(legal), edge = markEdge(theirs);
    ctx.save();
    ctx.beginPath();
    for (const i of tiles) hexPath(ctx, centerX(i, W), centerY(i, W), HEX_SIZE);
    ctx.clip();
    // One set of lines for the whole map, so stripes run unbroken from tile to tile. `off` moves the set across itself.
    const step = HEX_SIZE * 0.5;
    const lines = (off: number) => {
      const aside = off * Math.SQRT2;
      for (const i of tiles) {
        const cx = centerX(i, W), cy = centerY(i, W), r = HEX_SIZE;
        const from = Math.ceil((cx + cy - 2 * r - aside) / step), to = Math.floor((cx + cy + 2 * r - aside) / step);
        for (let k = from; k <= to; k++) {
          const sum = k * step + aside;
          ctx.moveTo(sum - (cy + r), cy + r);
          ctx.lineTo(sum - (cy - r), cy - r);
        }
      }
    };
    // Zoomed far out the edges stay thin enough to leave ground between the stripes. They lie beside the stripe, not under it: an opaque stripe would cut the 3D roads (`ground_color` in ground.wgsl).
    const wide = HEX_SIZE * 0.13, thin = Math.min(HEX_SIZE * 0.07, Math.max(HEX_SIZE * 0.03, 0.75 * px));
    ctx.beginPath();
    lines(-(wide + thin) / 2);
    lines((wide + thin) / 2);
    ctx.strokeStyle = rgba(edge, 0.75);
    ctx.lineWidth = thin;
    ctx.stroke();
    ctx.beginPath();
    lines(0);
    ctx.strokeStyle = rgba(theirs, 0.85);
    ctx.lineWidth = wide;
    ctx.stroke();
    ctx.restore();
    ctx.beginPath();
    tracePolylines(ctx, boundary(tiles, (i) => tiles.has(i), W, H, HEX_SIZE * 0.95));
    ctx.strokeStyle = rgba(theirs, 0.95);
    ctx.lineWidth = 2 * px;
    ctx.setLineDash([6 * px, 4 * px]);
    ctx.stroke();
    ctx.setLineDash([]);
  }
}

/**
 * Everything drawn on the land in world pixels: reach, ranges, claims, candidates, camps, the hover mark and a proposed
 * city. `ctx` is already in world pixels; `z` is screen px per world px, so lines keep their width.
 */
function drawLandMarks(ctx: CanvasRenderingContext2D, inp: RenderInput, z: number, airLabels?: () => void, table = false) {
  const { view } = inp;
  const look: LookId = 'atlas';
  const S = MAP_STYLES[look];
  const vc = viewCacheOf(view);
  const hexPx = HEX_SIZE * z, px = 1 / z, W = view.width, H = view.height;
  const hxCenter = (hx: Hex) => hexToPixel(hx, HEX_SIZE);
  const selUnit = inp.selectedUnit !== null ? view.units.find((u) => u.id === inp.selectedUnit) ?? null : null;
  const ownSel = selUnit && selUnit.owner === view.me ? selUnit : null;

  // Movement reach: a wash plus an edge.
  if ((!inp.lens || inp.lens === 'default') && ownSel && !inp.rangedTiles && ownSel.max_moves > 0 && !inp.unitPos.size) {
    const reach = reachOf(view, ownSel, inp.reachFrom);
    if (reach.size) {
      ctx.beginPath();
      for (const i of reach) hexPath(ctx, centerX(i, W), centerY(i, W), HEX_SIZE - 2 * K);
      ctx.fillStyle = S.ink.reachFill;
      ctx.fill();
      const start = tileIndex(inp.reachFrom?.pos ?? ownSel.pos, W, H);
      const lines = boundary([...reach, start], (i) => reach.has(i) || i === start, W, H);
      ctx.beginPath();
      tracePolylines(ctx, lines);
      ctx.strokeStyle = S.ink.reachEdge;
      ctx.lineWidth = 1.2 * px;
      ctx.lineCap = 'round';
      ctx.setLineDash(S.ink.reachDash ? S.ink.reachDash.map((d) => d * px) : []);
      ctx.stroke();
      ctx.setLineDash([]);
    }
  }

  // The aircraft in the selected city: each range as a ring (the labels follow in screen space).
  if (inp.air?.rings.length) {
    drawAirRings(ctx, inp.air, W, H, inp.seatColor, px);
    airLabels?.();
  }

  if (table) drawOccupied(ctx, view, px);

  if (vc.provinces.length) {
    const settling = ownSel?.kind === 'Settler';
    drawProvinceDots(ctx, vc.provinces, W, H, px, (p) => settling || (inp.selectedCity !== null && p.cities.includes(inp.selectedCity)), { dot: S.ink.reachEdge, halo: S.ink.markerFill });
  }

  // Population is territory: tiles an own city has claimed beyond its work radius are owned but
  // not worked (they only block rivals). They read as yours: player-colour hatch lines and a
  // dashed outline around the whole unworked claim; zoomed out, a flat wash and a lighter outline.
  {
    const unworked = vc.unworkedClaims;
    if (unworked.size) {
      const own = inp.seatColor;
      const flat = hexPx < 24;
      ctx.save();
      if (flat) {
        ctx.fillStyle = rgba(own, 0.25);
        ctx.beginPath();
        for (const i of unworked) hexPath(ctx, centerX(i, W), centerY(i, W), HEX_SIZE);
        ctx.fill();
      } else {
        ctx.strokeStyle = rgba(own, 0.35);
        ctx.lineWidth = px * 1.2;
        for (const i of unworked) {
          const cx = centerX(i, W), cy = centerY(i, W);
          ctx.save();
          ctx.beginPath();
          hexPath(ctx, cx, cy, HEX_SIZE * 0.96);
          ctx.clip();
          ctx.beginPath();
          const step = 7 * px, r = HEX_SIZE;
          for (let o = -2 * r; o <= 2 * r; o += step) {
            ctx.moveTo(cx + o - r, cy + r);
            ctx.lineTo(cx + o + r, cy - r);
          }
          ctx.stroke();
          ctx.restore();
        }
      }
      ctx.beginPath();
      tracePolylines(ctx, boundary(unworked, (i) => unworked.has(i), W, H, HEX_SIZE * 0.96));
      ctx.strokeStyle = rgba(own, flat ? 0.5 : 0.85);
      ctx.lineWidth = (flat ? 1 : 1.6) * px;
      ctx.setLineDash(flat ? [3 * px, 4 * px] : [5 * px, 3 * px]);
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.restore();
    }
  }

  // Selected city: its territory outline. Every owned tile inside the work radius is worked (the hatch
  // marks the claimed-only ones beyond it), so a per-tile "worked" mark said nothing the hatch didn't.
  const selCity = inp.selectedCity !== null ? view.cities.find((c) => c.id === inp.selectedCity) : null;
  if (selCity?.detail) {
    const set = new Set(selCity.detail.territory.map((hx) => tileIndex(hx, W, H)).filter((i) => i >= 0));
    ctx.beginPath();
    tracePolylines(ctx, boundary(set, (i) => set.has(i), W, H, HEX_SIZE * 0.92));
    ctx.strokeStyle = TOKEN_INK.atlas.ink;
    ctx.lineWidth = 1.4 * px;
    ctx.setLineDash([5 * px, 3 * px]);
    ctx.stroke();
    ctx.setLineDash([]);
  }

  const T = inp.territory;
  // Highlight the tile a city will claim when its population grows.
  if (T?.claim) {
    const p = hxCenter(T.claim);
    ctx.beginPath();
    hexPath(ctx, p.x, p.y, HEX_SIZE * 0.84);
    ctx.strokeStyle = S.tone.growth;
    ctx.lineWidth = 3 * px;
    ctx.setLineDash([]);
    ctx.stroke();
  }

  // Improvements: the selected city's improvable tiles are outlined (dashed, translucent); tiles it is
  // already improving read solid; the hovered row's tile and the clicked tile are stronger.
  if (inp.improve) drawImproveTiles(ctx, inp.improve, inp.seatColor, S, px);

  // A tile-chosen build being placed (Civ's district placement): every eligible tile lit, under the
  // counters and banners; the hovered tile's heavy ring is drawn above them, further down.
  if (inp.place) drawPlaceTiles(ctx, inp.place, S, px);

  if (inp.rangedTiles) drawTargets(ctx, view, inp.rangedTiles, S, px, table);

  // A great deed's cities in a heavier red ring (legatum-ui: special actions show where they act).
  if (inp.goalPreview) {
    if (inp.goalPreview.cities.length && !inp.goalPreview.camps.length) {
      ctx.beginPath();
      for (const hx of inp.goalPreview.cities) {
        const p = hxCenter(hx);
        hexPath(ctx, p.x, p.y, HEX_SIZE * 1.02);
      }
      ctx.strokeStyle = rgba(S.tone.bad, 0.95);
      ctx.lineWidth = 3 * px;
      ctx.stroke();
    }
    // Call the warbands: each camp it would raise (dashed blood-red hex, like a camp) joined to its city by a thin line.
    if (inp.goalPreview.camps.length) {
      ctx.beginPath();
      for (const hx of inp.goalPreview.camps) {
        const p = hxCenter(hx);
        hexPath(ctx, p.x, p.y, HEX_SIZE * 0.9);
      }
      ctx.fillStyle = rgba(S.barb.ink, 0.22);
      ctx.fill();
      ctx.setLineDash([5 * px, 3 * px]);
      ctx.strokeStyle = rgba(S.barb.blood, 0.95);
      ctx.lineWidth = 2.2 * px;
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.beginPath();
      inp.goalPreview.cities.forEach((city, i) => {
        const camp = inp.goalPreview!.camps[i];
        if (!camp) return;
        const a = hxCenter(city), b = hxCenter(camp);
        ctx.moveTo(a.x, a.y);
        ctx.lineTo(b.x, b.y);
      });
      ctx.strokeStyle = rgba(S.barb.blood, 0.55);
      ctx.lineWidth = 1.5 * px;
      ctx.setLineDash([2 * px, 4 * px]);
      ctx.stroke();
      ctx.setLineDash([]);
    }
    // A one-time unit action (retiring a veteran): the cities where it is valid, in a gold ring over a translucent wash.
    if (inp.goalPreview.places.length) {
      ctx.beginPath();
      for (const hx of inp.goalPreview.places) {
        const p = hxCenter(hx);
        hexPath(ctx, p.x, p.y, HEX_SIZE * 1.55);
      }
      ctx.fillStyle = rgba(S.tone.gold, 0.2);
      ctx.fill();
      ctx.strokeStyle = rgba(S.tone.gold, 0.98);
      ctx.lineWidth = 4 * px;
      ctx.setLineDash([9 * px, 5 * px]);
      ctx.stroke();
      ctx.setLineDash([]);
    }
  }

  // Barbarian camp tiles: a faint ink wash inside a dashed accent-red hex, so the camp reads even
  // with its guard standing on it (faded where only remembered).
  for (const camp of view.barbarian_camps ?? []) {
    const p = hxCenter(camp.pos);
    ctx.beginPath();
    hexPath(ctx, p.x, p.y, HEX_SIZE * 0.9);
    ctx.fillStyle = rgba(S.barb.ink, camp.visible ? 0.1 : 0.06);
    ctx.fill();
    ctx.setLineDash([5 * px, 3 * px]);
    ctx.strokeStyle = rgba(S.barb.blood, camp.visible ? 0.9 : 0.5);
    ctx.lineWidth = S.pen.line * px;
    ctx.stroke();
    ctx.setLineDash([]);
  }

  // Hover.
  if (inp.hover && tileIndex(inp.hover, W, H) >= 0) {
    const p = hxCenter(inp.hover);
    ctx.beginPath();
    hexPath(ctx, p.x, p.y, HEX_SIZE * 0.94);
    ctx.strokeStyle = S.ink.hover;
    ctx.lineWidth = 1.6 * px;
    ctx.stroke();
    if (inp.hoverSelect) {
      // Select affordance: a ring in the player's colour around what a click would select.
      ctx.beginPath();
      ctx.arc(p.x, p.y, HEX_SIZE * 0.66, 0, Math.PI * 2);
      ctx.strokeStyle = mapPlayerColor(view.me);
      ctx.lineWidth = 2.5 * px;
      ctx.stroke();
    }
  }

  // Proposed city: a dashed ring around where a settler will found.
  if (ownSel?.kind === 'Settler') {
    const target = inp.pendingMarks.get(ownSel.id) === 'found' ? ownSel.pos : inp.path?.length ? inp.path[inp.path.length - 1].hex : null;
    const ti = target ? tileIndex(target, W, H) : -1;
    if (ti >= 0) {
      const set = new Set<number>([ti]);
      for (let e = 0; e < 6; e++) {
        const nb = neighborIndex(ti, e, W, H);
        if (nb >= 0) set.add(nb);
      }
      const col = mapPlayerColor(view.me);
      ctx.beginPath();
      tracePolylines(ctx, boundary(set, (i) => set.has(i), W, H));
      ctx.fillStyle = rgba(col, 0.1);
      ctx.fill();
      ctx.strokeStyle = col;
      ctx.lineWidth = 1.6 * px;
      ctx.lineCap = 'round';
      ctx.setLineDash([6 * px, 3 * px]);
      ctx.stroke();
      ctx.setLineDash([]);
    }
  }
}

/** The hover mark on the 3D table: drawn with what stands, so moving the pointer never repaints the page. */
function drawTableHover(ctx: CanvasRenderingContext2D, hex: Hex, select: boolean, S: MapStyle, seat: string, cam: Camera, w: number, h: number) {
  const c = hexToPixel(hex, HEX_SIZE);
  ctx.beginPath();
  for (let i = 0; i < 6; i++) {
    const [x, y] = hexCorner(c.x, c.y, HEX_SIZE * 0.94, i), p = worldToScreen(cam, w, h, x, y);
    if (i) ctx.lineTo(p.x, p.y); else ctx.moveTo(p.x, p.y);
  }
  ctx.closePath();
  ctx.strokeStyle = S.ink.hover;
  ctx.lineWidth = 1.6;
  ctx.stroke();
  if (!select) return;
  const p = worldToScreen(cam, w, h, c.x, c.y);
  ctx.save();
  layFlat(ctx, cam, w, h, c.x, c.y);
  ctx.beginPath();
  ctx.arc(p.x, p.y, HEX_SIZE * 0.66 * cam.zoom, 0, Math.PI * 2);
  ctx.strokeStyle = seat;
  ctx.lineWidth = 2.5;
  ctx.stroke();
  ctx.restore();
}

/**
 * The page the 3D table lays on its land: borders, tints, ranges and the selection, looking straight down on
 * `inp.width` x `inp.height` px round `inp.cam`. Nothing on it depends on how the table stands or on the clock.
 */
export function drawTablePage(ctx: CanvasRenderingContext2D, inp: RenderInput, seenDpr: number) {
  const { view, cam, width: w, height: h, dpr } = inp;
  const look: LookId = 'atlas';
  const S = MAP_STYLES[look];
  const z = cam.zoom, hexPx = HEX_SIZE * z;
  const at = (hx: Hex) => { const p = hexToPixel(hx, HEX_SIZE); return worldToScreen(cam, w, h, p.x, p.y); };
  const worldT = () => ctx.setTransform(dpr * z, 0, 0, dpr * z, dpr * (w / 2 - cam.x * z), dpr * (h / 2 - cam.y * z));
  const screenT = () => ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  const terrain = terrainFor(view, S, seenDpr, true);
  terrain.setArtFade(artFadeFor(inp.lens, inp.overlays ?? DEFAULT_OVERLAYS));
  terrain.setHold(inp.moments?.hold ?? null);
  drawWonderArt(ctx, view, cam, w, h, dpr, inp.lens, (inp.overlays ?? DEFAULT_OVERLAYS).yields, undefined, inp.modeledWonders);
  terrain.drawMarks(ctx, cam, w, h, dpr);
  screenT();
  if (inp.lensTiles?.length) drawLens(ctx, inp.lensTiles, cam, w, h, view.width, dpr, look);
  worldT();
  drawLandMarks(ctx, { ...inp, hover: null }, z, undefined, true);
  screenT();
  drawStationLand(ctx, view, at, hexPx, w, h);
  const unit = inp.selectedUnit !== null ? view.units.find((u) => u.id === inp.selectedUnit) : undefined;
  const plane = inp.selectedAir != null ? view.aircraft?.find((a) => a.id === inp.selectedAir) : undefined;
  const town = view.cities.find((c) => c.id === (plane ? plane.city : inp.selectedCity));
  const marked = unit ? inp.unitPos.has(unit.id) ? undefined : unit.pos : town?.pos;
  if (marked) { const p = at(marked); drawSelection(ctx, p.x, p.y, hexPx, selectionBreath(0, true), null, null); }
  worldT();
  const px = 1 / z;
  if (inp.improve && (inp.improve.hover || inp.improve.pick)) drawImproveHot(ctx, inp.improve, inp.seatColor, px);
  if (inp.place?.hover) drawTileCandidates(ctx, [inp.place.hover], inp.place.hover, S.tone.gold, px, 0.3, 4.2);
  if (inp.tileBuys?.length) drawQueuedBuys(ctx, inp.tileBuys, inp.seatColor, px);
  if (inp.air?.pickKind) drawAirCandidates(ctx, inp.air, inp.air.pickKind === 'strike' ? S.ink.attack : inp.seatColor, px);
  screenT();
}

const q24 = (f: number) => Math.round(Math.max(0, Math.min(1, f)) * 24) / 24;

const OCCUPIED_METER: BannerMeter = { kind: 'production', fraction: null, text: 'Occupied', icon: 'fortify', inkIcon: true };

/** Growth (the territory bar: each growth claims a tile) and production meters for an own city's banner, from the same forecasts as the city panel. */
export function bannerMeters(c: CityView, faction?: Faction, focus: CityBuildFocus | null = null, chosen: ProductionItem | null = null, tomb: TombStatus | null = null, planned?: GrowthProgress, self = false): BannerMeter[] {
  if (c.razing) {
    return [{
      kind: 'production',
      fraction: 1,
      text: `Raze ${Math.max(1, c.population)}t`,
      bad: true,
      icon: 'goal-new-fire',
    }];
  }
  // An occupied city neither builds nor grows: a quiet word, never a red Build banner.
  if (isOccupied(c)) return [OCCUPIED_METER];
  const growth = planned ?? growthProgress(c);
  if (!growth) return [];
  // Egypt's Royal Tomb: the production meter is the tomb's mark and count. Growth keeps its own state, because a city
  // still grows on Food it stored, and still starves.
  const stopped = !!tomb?.working;
  const out: BannerMeter[] = [{
    kind: 'growth', fraction: q24(growth.needed > 0 ? growth.stored / growth.needed : 0),
    text: growth.turns !== null ? String(growth.turns) : '–', bad: growth.state === 'starving', paused: growth.state !== 'growing' && growth.state !== 'starving',
  }];
  if (stopped) {
    out.push({ kind: 'production', fraction: q24(tomb.turns / Math.max(1, tomb.target)), text: tombChip(tomb), paused: true, icon: GOAL_CITY_ICON.tomb, inkIcon: true });
    return out;
  }
  const production = productionProgress(c, faction);
  // Occupation lock experiment: a frozen city shows the seal of a held city, not the red Build prompt.
  if (production && c.occupation_lock != null) out.push({ kind: 'production', fraction: 0, text: 'Held', paused: true, icon: 'fortify', inkIcon: true });
  else if (production && chosen && !sameItem(chosen, c.detail?.producing ?? null)) {
    // Chosen this turn, not yet resolved: the banner shows the choice at once, with the forecast its build card gives.
    const option = c.detail?.options.find((o) => sameItem(o.item, chosen));
    out.push({
      kind: 'production', fraction: q24(option && option.cost > 0 ? option.production_stored / option.cost : 0),
      // No output (or a project with no turn count) has no forecast: a dash, as the build card prints no number.
      text: option && option.turns > 0 ? String(option.turns) : '–', icon: itemIcon(chosen, faction),
    });
  } else if (production) {
    const auto = focus ? { label: 'Auto', icon: 'building-workshop' } : undefined;
    out.push(production.state === 'idle'
      // An automated idle city, a province's or a colony chooses at Ready: never show the red "Build" prompt.
      ? auto ? { kind: 'production', fraction: 0, text: 'Auto', paused: true, icon: auto.icon, inkIcon: true }
        : self ? { kind: 'production', fraction: 0, text: c.detail?.colony ? 'Colony' : 'Province', paused: true, icon: 'building-workshop', inkIcon: true }
        : { kind: 'production', fraction: 0, text: 'Build', bad: true, icon: null }
      : {
        kind: 'production', fraction: q24(production.needed > 0 ? production.stored / production.needed : 0),
        text: production.state === 'building' ? (production.turns !== null ? String(production.turns) : '–') : '–',
        bad: production.state === 'stalled', paused: production.state === 'waiting', icon: itemIcon(production.item!, faction), auto,
      });
  }
  return out;
}

/** A city zoomed out: its seal (centred on the hex) and, if there is clear room, its name beside it. */
interface FarCity { x: number; y: number; seal: ReturnType<typeof sealSprite>; name: { sprite: ReturnType<typeof nameSprite>; x: number; y: number } | null }

/** A goal city's banner seal: its mark (and the solid far variant) in the ink of the empire whose goal it is; dashed while not yet standing. */
function goalSeal(g: { kind: GoalCityKind; of: number; dashed: boolean }): GoalSeal {
  return { icon: GOAL_CITY_ICON[g.kind], ink: playerInk(g.of), dashed: g.dashed };
}

/** What a city's banner and far-zoom seal show. The star marks the original capital for the whole game, in the founder's ink; a replacement capital gets none. */
export function bannerSpec(view: Pick<PlayerView, 'me' | 'team' | 'players'> & Partial<Pick<PlayerView, 'colonias' | 'royal_tombs' | 'tomb_sites' | 'missions'>>, c: CityView, glyph: string | null, selected: boolean): BannerSpec {
  // Rome's Colonia and Egypt's tomb wear their mark in the ink of the empire whose goal it is (the tomb first if a city holds both);
  // a tomb still being built wears it dashed on the city where it will stand.
  // A city a mission names wears the mark of a capture: yours to take, or yours that a rival wants.
  const goal = goalSealFor(view, c.id), target = goal ? null : targetSeal(view, c.id), mission = goal || target ? null : missionSeal(view, c.id);
  return { owner: c.owner, name: c.name, pop: c.visible ? c.population : null, color: mapPlayerColor(c.owner), capital: capitalStar(view, c),
    goal: goal ? goalSeal(goal) : target ? { icon: TARGET_ICON, ink: playerInk(target.of), dashed: true } : mission ? { icon: MISSION_ICON, ink: playerInk(mission.of), dashed: mission.dashed } : null, selected, glyph, wallTier: wallTierOf(c), ...(wallTierOf(c) > 0 && (c.walls_upgrades ?? 0) > 0 ? { wallUpgrades: c.walls_upgrades } : {}), ...(c.constantinople_walls ? { constantinople: true } : {}) };
}

/**
 * A city centred at `p` shows no part of its banner on a `w` x `h` screen. The banner rises with the zoom and the
 * town's size, so how far below the screen its city can be grows with them; the 120 px on top is the banner's own
 * height with its bars and meters.
 */
export function bannerOffScreen(p: { x: number; y: number }, w: number, h: number, hexPx: number, townScale: number): boolean {
  const rise = cityBannerRise(townScale) * hexPx / HEX_SIZE;
  return p.x < -200 || p.x > w + 200 || p.y < -80 || p.y > h + rise + 120;
}

/** Every on-screen city banner: its spec, anchor and the screen rect it covers (health bar included). Zoomed out, the banner is a seal and a name instead. */
export function cityBanners(view: PlayerView, cam: Camera, w: number, h: number, dpr: number, look: LookId, selectedCity: number | null, siege: ReadonlyMap<number, SiegeLevel>, focusOf: (c: CityView) => CityBuildFocus | null, unscored?: ReadonlySet<number>, builds?: ReadonlyMap<number, ProductionItem>, plans?: ReadonlyMap<number, CityPlan>, tombOrder: boolean | null = null, flags: readonly Rect[] = [], moves = false) {
  const hexPx = HEX_SIZE * cam.zoom;
  const far = isFar(hexPx);
  const fs = Math.round(Math.max(11, Math.min(16, hexPx * 0.42)) * 2) / 2;
  // The viewer's own Royal Tomb work, public on its player row: while it is on, every own banner shows its count.
  const own = view.players.find((pl) => pl.id === view.me);
  const myTomb = tombStatus({ tomb_turns: own?.tomb_turns, tomb_work: tombOrder ?? own?.tomb_work });
  const factions = factionsOnMap(view);
  const items = view.cities.flatMap((c) => {
    const p = worldToScreen(cam, w, h, hexToPixel(c.pos, HEX_SIZE).x, hexToPixel(c.pos, HEX_SIZE).y);
    // `platesOnTable` moves a plate as one piece, so its parts start on whole pixels: rounded one by one, they shook against each other.
    if (cam.table && !far) p.x = Math.round(p.x);
    const townScale = cityDrawScale(cityStem(Math.max(0, (view.players.find((pl) => pl.id === c.owner)?.era ?? 1) - 1), cityTier(c.population)));
    if (bannerOffScreen(p, w, h, hexPx, townScale)) return [];
    const mine = c.owner === view.me;
    const faction = factions.get(c.owner);
    // Every named banner needs a shape for ownership, including the smallest named hexes.
    const glyph = ownerGlyph(faction);
    // A capital taken this turn keeps its filled star until the VP seal lands (momentFx.ts), then goes hollow.
    const marked = bannerSpec(view, c, glyph, c.id === selectedCity);
    const spec = marked.capital?.scored && unscored?.has(c.id) ? { ...marked, capital: { ...marked.capital, scored: false } } : marked;
    const alpha = c.visible ? 1 : 0.85;
    if (far) {
      const r = sealRadius(hexPx);
      const seal = sealSprite(look, spec, r, dpr);
      const farCity: FarCity = { x: p.x, y: p.y - hexPx * 0.1, seal, name: null };
      const cover = { x: farCity.x - seal.ax, y: farCity.y - seal.ay, w: seal.w, h: seal.h + (siege.has(c.id) ? 10 : 0) };
      return [{ c, spec, x: p.x, y: p.y, fs, alpha, cover, meters: [] as BannerMeter[], far: farCity, off: null as Point | null }];
    }
    // Own cities get growth & production meters; any visible city being razed (own or rival)
    // shows its razing countdown so everyone with sight sees it (Pillar 5).
    const meters = c.visible && hexPx >= 20
      ? (mine
        ? bannerMeters(plans?.get(c.id)?.city ?? c, faction, focusOf(c), builds?.get(c.id) ?? null, myTomb, plans?.get(c.id)?.growth, runsItself(view, c))
        : c.razing
          ? [{ kind: 'production' as const, fraction: 1, text: `Raze ${c.population}t`, bad: true, icon: 'goal-new-fire' }]
          : isOccupied(c) ? [OCCUPIED_METER] : [])
      // Who holds a city stays known out of sight, as its border does.
      : hexPx >= 20 && isOccupied(c) ? [OCCUPIED_METER] : [];
    const { y, cover } = bannerBlock(c, spec, meters, p, hexPx, fs, look, dpr, siege, townScale);
    return [{ c, spec, x: p.x, y, fs, alpha, meters, cover, far: null as FarCity | null, off: null as Point | null }];
  });
  // The Yam Relay Station's badge sits beside its city's seal: names keep clear of it.
  const badges = far ? stationSites(view).map(({ city }) => {
    const q = worldToScreen(cam, w, h, hexToPixel(city.pos, HEX_SIZE).x, hexToPixel(city.pos, HEX_SIZE).y);
    const b = stationBadgeAt(q, hexPx);
    return { x: b.x - b.r, y: b.y - b.r, w: b.r * 2, h: b.r * 2 };
  }) : [];
  if (cam.table && farNames.game !== gameOf(view)) farNames = { game: gameOf(view), spots: new Map() };
  if (far) placeFarNames(items, view.me, selectedCity, dpr, look, badges, flags, cam.table && farNames.spots, moves);
  return items;
}

const gameOf = (view: PlayerView) => [view.me, view.width, view.height].join();
/** The spots of the wonders' names on the 3D table, kept the same way. */
let tableNames = { game: '', spots: new Map<number, number | null>() };
/** The places of the medallions and yield icons on the 3D table, kept the same way. */
let heldMarks = { game: '', zoom: 0, at: new Map<string, Held>() };
/** The places of the natural wonders' badges on the 3D table, kept the same way. */
let wonderSpots = { game: '', spots: new Map<number, BadgeSpot>() };
/** Which side of its seal each city's name stands on, zoomed out on the 3D table, so that none changes over while the view moves. */
let farNames = { game: '', spots: new Map<number, number | null>() };

/** How far a sign moves up, still over the middle of its town, so that the near half of a worked tile behind it shows: a farm is known by its fields, not by its wheat. As the player knows the land, so a farm lost out of sight looks the same. It eases in and out as the tile passes behind the sign, so that the sign never jumps while the view moves. */
export function offWorks(sign: Rect, view: PlayerView, town: Hex, cam: Camera, w: number, h: number): number {
  let up = 0;
  for (const hex of neighbors(town)) {
    if (!view.tiles[tileIndex(hex, view.width, view.height)]?.improvement) continue;
    const p = hexToPixel(hex, HEX_SIZE), at = worldToScreen(cam, w, h, p.x, p.y), half = HEX_SIZE * cam.zoom / 2;
    // How far the tile's middle is above the sign's lower edge. Near the top edge the sign comes back down.
    const over = sign.y + sign.h - at.y, lift = Math.min(over, 1.7 * (1.35 * sign.h - over));
    const across = Math.min(at.x + half, sign.x + sign.w) - Math.max(at.x - half, sign.x);
    up = Math.max(up, lift * Math.max(0, Math.min(1, across / half)));
  }
  return up;
}

function platesOnTable(items: ReturnType<typeof cityBanners>, view: PlayerView, cam: Camera, w: number, h: number, dpr: number, looks: ReadonlyMap<number, TownLook>, siege: ReadonlyMap<number, SiegeLevel>) {
  for (const item of items) {
    const { c, cover: from } = item;
    const as = looks.get(c.id) ?? null, town = townBox(cam, w, h, c.pos, as);
    const at = townPlate(town, townTower(cam, w, h, c.pos, as, town), from, siege.has(c.id));
    at.y -= offWorks(at, view, c.pos, cam, w, h);
    // To the nearest pixel of the screen, as a unit's badge is: a sharp screen has two or more to a pixel of the page.
    const x = Math.round(at.x * dpr) / dpr, y = Math.round(at.y * dpr) / dpr;
    const dx = Math.round(x - from.x), dy = Math.round(y - from.y);
    item.x += dx;
    item.y += dy;
    item.off = { x: x - from.x - dx, y: y - from.y - dy };
    item.cover = { ...from, x, y };
  }
}

const buildFocusOf = ({ view, cityFocuses }: Pick<RenderInput, 'view' | 'cityFocuses'>) => (c: CityView) =>
  c.owner === view.me ? (cityFocuses?.has(c.id) ? cityFocuses.get(c.id) : c.detail?.build_automation) ?? null : null;

/** How far a city's banner, with its bars and meters, reaches from the centre of its tile at this zoom, in screen pixels. */
export function bannerReach(c: CityView, inp: Pick<RenderInput, 'view' | 'siege' | 'cityFocuses' | 'cityBuilds' | 'cityPlans' | 'tombOrder' | 'modeledCities'>, zoom: number, on?: { cam: Camera; w: number; h: number }) {
  const { x, y } = hexToPixel(c.pos, HEX_SIZE), siege = inp.siege ?? NO_SIEGE;
  // The view centred on the city. On the flat map, and for a seal, a screen of no size does: its tile is at 0, 0.
  // A zoomed-out table would also keep the name's side from here, where the city stands alone.
  const flat = !on?.cam.table || isFar(HEX_SIZE * zoom), cam = flat ? { x, y, zoom } : { ...on.cam, x, y, zoom }, w = flat ? 0 : on.w, h = flat ? 0 : on.h;
  const items = cityBanners({ ...inp.view, cities: [c] }, cam, w, h, 1, 'atlas', null, siege, buildFocusOf(inp), undefined, inp.cityBuilds, inp.cityPlans, inp.tombOrder);
  // The 3D table sets the plate over the skyline, higher than the flat map's, and an alarm goes round it.
  if (!flat) platesOnTable(items, inp.view, cam, w, h, 1, inp.modeledCities?.has(tileIndex(c.pos, inp.view.width, inp.view.height)) ? new Map([[c.id, townLook(inp.view, c)]]) : new Map(), siege);
  const at = worldToScreen(cam, w, h, x, y), plate = items[0]!.cover;
  const cover = !flat && siege.has(c.id) ? siegeRingBox(plate) : plate;
  return { left: at.x - cover.x, top: at.y - cover.y, right: cover.x + cover.w - at.x, bottom: cover.y + cover.h - at.y };
}

/**
 * The bar a city's banner shows: its Walls bar while the Walls stand (hits land there first and it never
 * heals), otherwise its health.
 */
export function bannerBarOf(c: CityView, hpNow: number, wallsNow = c.walls_hp ?? 0, wallsMax = c.walls_max_hp ?? 0): { value: number; max: number; walls: boolean } {
  const max = wallsMax, walls = wallsNow;
  if (max > 0 && walls > 0) return { value: walls, max, walls: true };
  return { value: hpNow, max: c.max_hp, walls: false };
}

/** The banner shows a damage bar: its Walls bar or its health is below full. */
function barHurt(c: CityView, hpNow: number): boolean {
  const bar = bannerBarOf(c, hpNow);
  return bar.value < bar.max;
}

/** Exact union cover of a city's banner plate, damage/siege bar, and meters strip (shared by `bannerBlock` and clearance tests). */
export function bannerCoverLayout(
  p: { x: number; y: number },
  hexPx: number,
  townScale: number,
  plate: { x: number; y: number; w: number; h: number } | { w: number; h: number; ay: number },
  metersSize: { w: number; h: number },
  damageH: number,
): { y: number; cover: Rect } {
  const metersH = metersSize.h > 0 ? metersSize.h + 1 : 0;
  // The complete banner block moves above the roof; the town footprint stays on its hex.
  const y = p.y - cityBannerRise(townScale) * hexPx / HEX_SIZE - metersH - damageH;
  const px = 'x' in plate ? plate.x : Math.round(p.x - plate.w / 2);
  const py = 'y' in plate ? plate.y : Math.round(y - plate.ay);
  const metersLeft = metersSize.w > 0 ? Math.round(p.x - metersSize.w / 2) : px;
  const left = Math.min(px, metersLeft);
  const right = Math.max(px + plate.w, metersSize.w > 0 ? metersLeft + metersSize.w : px + plate.w);
  return {
    y,
    cover: {
      x: left,
      y: py,
      w: right - left,
      h: plate.h + damageH + metersH,
    },
  };
}

function bannerBlock(c: CityView, spec: BannerSpec, meters: BannerMeter[], p: { x: number; y: number }, hexPx: number, fs: number, look: LookId, dpr: number, siege: ReadonlyMap<number, SiegeLevel>, townScale: number) {
  const metersSize = meters.length ? bannerMetersSize(look, meters, dpr) : { w: 0, h: 0 };
  const metersH = metersSize.h > 0 ? metersSize.h + 1 : 0;
  const damageH = siege.has(c.id) ? SIEGE_BAR_H + SIEGE_BAR_GAP + 3 : c.visible && barHurt(c, c.hp) ? 6 : 0;
  const y = p.y - cityBannerRise(townScale) * hexPx / HEX_SIZE - metersH - damageH;
  const rect = bannerRect(look, spec, p.x, y, fs, dpr);
  return bannerCoverLayout(p, hexPx, townScale, rect, metersSize, damageH);
}

/**
 * Every city's banner block and painted town as they stand at LANDMARK_REF_ZOOM, in world units × LANDMARK_REF_ZOOM: what a wonder's footprint
 * is chosen against (landmarks.ts), so the choice depends on neither the camera's zoom nor what is on screen.
 */
const refCoverMemo = new WeakMap<PlayerView, { look: LookId; siege: ReadonlyMap<number, SiegeLevel>; covers: Rect[] }>();
export function referenceBannerCovers(view: PlayerView, look: LookId, siege: ReadonlyMap<number, SiegeLevel>): Rect[] {
  const hit = refCoverMemo.get(view);
  if (hit && hit.look === look && hit.siege === siege) return hit.covers;
  const hexPx = HEX_SIZE * LANDMARK_REF_ZOOM;
  const fs = Math.round(Math.max(11, Math.min(16, hexPx * 0.42)) * 2) / 2;
  const factions = factionsOnMap(view);
  const covers = view.cities.map((c) => {
    const world = hexToPixel(c.pos, HEX_SIZE);
    const faction = factions.get(c.owner);
    const spec = bannerSpec(view, c, ownerGlyph(faction), false);
    const meters = c.owner === view.me && c.visible ? bannerMeters(c, faction) : isOccupied(c) ? [OCCUPIED_METER] : [];
    const at = { x: world.x * LANDMARK_REF_ZOOM, y: world.y * LANDMARK_REF_ZOOM };
    const tile = tileIndex(c.pos, view.width, view.height);
    const era = Math.max(0, (view.players.find((pl) => pl.id === c.owner)?.era ?? 1) - 1);
    const hasWall = Boolean(cityRing(view, c));
    const p = placeCity(era, cityTier(c.population), hasWall, blockedCityDirs(tile, view.tiles, view.width, view.height), c.id);
    const townAt = { x: (world.x + p.dx) * LANDMARK_REF_ZOOM, y: (world.y + p.dy) * LANDMARK_REF_ZOOM };
    // The painted town too, so a wonder beside a city never stands on its towers (UI review, 2026-11-22).
    return [bannerBlock(c, spec, meters, at, hexPx, fs, look, 1, siege, p.townScale).cover, townCover(townAt, hexPx, hasWall ? p.ringScale : p.townScale)];
  }).flat();
  refCoverMemo.set(view, { look, siege, covers });
  return covers;
}

/** Which corner of a seal on the 3D table its alarm takes, by the city's name: the upper right, else one that the name is not on, nor the garrison's flag at the lower right. */
export function alarmBy(city: Pick<FarCity, 'x' | 'y'> & { name?: Point | null }): Point {
  const above = !!city.name && city.name.y < city.y;
  return { x: above || !!city.name && city.name.x > city.x ? -1 : 1, y: above ? 1 : -1 };
}

/** Names beside the seals, own and capital cities first: right of the seal, else left, below, above; no name where all four would print over another seal or name. A side clear of the units' `flags` comes before one that is not, and the side it had (`kept`) before any other as good. While the view `moves`, each stays as it was, whatever comes under it. */
export function placeFarNames(items: { c: CityView; cover: { x: number; y: number; w: number; h: number }; far: FarCity | null; spec: { name: string } }[], me: number, selected: number | null, dpr: number, look: LookId, keepClear: Rect[] = [], flags: readonly Rect[] = [], kept?: Map<number, number | null>, moves = false) {
  const taken = [...items.map((i) => ({ ...i.cover })), ...keepClear];
  const own = new Map(items.map((i, k) => [i, k]));
  const order = [...items].sort((a, b) => Number(b.c.id === selected) - Number(a.c.id === selected) || Number(b.c.owner === me) - Number(a.c.owner === me)
    || Number(!!b.c.original_capital) - Number(!!a.c.original_capital) || b.c.population - a.c.population || a.c.id - b.c.id);
  const free = (r: { x: number; y: number; w: number; h: number }, self: number) => taken.every((t, k) => k === self || r.x + r.w + 2 <= t.x || t.x + t.w + 2 <= r.x || r.y + r.h + 1 <= t.y || t.y + t.h + 1 <= r.y);
  for (const item of order) {
    const f = item.far!;
    const sprite = nameSprite(look, item.spec.name, dpr);
    const rx = f.seal.w / 2 - 3, ry = f.seal.h / 2 - 3;
    const spots = [
      { x: f.x + rx + sprite.w / 2 - 1, y: f.y }, { x: f.x - rx - sprite.w / 2 + 1, y: f.y },
      { x: f.x, y: f.y + ry + sprite.h / 2 - 1 }, { x: f.x, y: f.y - ry - sprite.h / 2 + 1 },
    ];
    const self = own.get(item)!;
    const last = kept?.get(item.c.id), box = (s: Point) => ({ x: s.x - sprite.w / 2, y: s.y - sprite.h / 2, w: sprite.w, h: sprite.h });
    const open = (last == null ? spots : [spots[last]!, ...spots]).filter((s) => free(box(s), self));
    const at = moves && last !== undefined ? last === null ? undefined : spots[last] : open.find((s) => !flags.some((f) => rectsMeet(box(s), f))) ?? open[0];
    kept?.set(item.c.id, at ? spots.indexOf(at) : null);
    if (!at) continue;
    f.name = { sprite, x: at.x, y: at.y };
    const rect = { x: at.x - sprite.w / 2, y: at.y - sprite.h / 2, w: sprite.w, h: sprite.h };
    taken.push(rect);
    const cover = item.cover;
    const x0 = Math.min(cover.x, rect.x), y0 = Math.min(cover.y, rect.y);
    item.cover = { x: x0, y: y0, w: Math.max(cover.x + cover.w, rect.x + rect.w) - x0, h: Math.max(cover.y + cover.h, rect.y + rect.h) - y0 };
  }
}

/** Where the selection ring was drawn (screen CSS pixels), outer edge included. */
export interface SelectionRing { x: number; y: number; r: number }
const selectionRadius = (hexPx: number) => hexPx * (24 / 27) * 0.92;

/** The device-pixel box a pulse-only frame repaints: the ring's outer edge, padded for anti-aliasing, kept on the canvas. */
export function ringClipRect(ring: SelectionRing, dpr: number, pad = 2): { x: number; y: number; w: number; h: number } {
  const x0 = Math.max(0, Math.floor((ring.x - ring.r) * dpr) - pad), y0 = Math.max(0, Math.floor((ring.y - ring.r) * dpr) - pad);
  const x1 = Math.ceil((ring.x + ring.r) * dpr) + pad, y1 = Math.ceil((ring.y + ring.r) * dpr) + pad;
  return { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
}

/** Where idle life paints at `t` (CSS px), for the view as the camera shows it: what an idle tick repaints. */
export function idleClipBoxes(view: PlayerView, cam: Camera, w: number, h: number, t: number): Rect[] {
  if (cam.table) return [];
  const hexPx = HEX_SIZE * cam.zoom;
  return idleBoxes(view, t, { toScreen: (p) => worldToScreen(cam, w, h, p.x, p.y), hexPx, far: isFar(hexPx), w, h, dpr: 1 });
}

/** Screen-space CSS pixel boxes covering active ground order-confirmation ripples for clipped repaints. */
export function orderConfirmClipBoxes(confirms: readonly { hex: Hex }[], cam: Camera, w: number, h: number): Rect[] {
  if (!confirms.length) return [];
  const hexPx = HEX_SIZE * cam.zoom;
  const half = hexPx * 1.15 + 6;
  return confirms.map((c) => {
    const wp = hexToPixel(c.hex, HEX_SIZE);
    const p = worldToScreen(cam, w, h, wp.x, wp.y);
    return { x: p.x - half, y: p.y - half, w: half * 2, h: half * 2 };
  });
}

/** Screen-space CSS pixel boxes covering newly explored hexes while their parchment veil lifts. */
export function fogRevealClipBoxes(reveals: readonly { hex: Hex }[], cam: Camera, w: number, h: number): Rect[] {
  if (!reveals.length) return [];
  const hexPx = HEX_SIZE * cam.zoom;
  const half = hexPx * 1.08 + 4;
  return reveals.map((r) => {
    const wp = hexToPixel(r.hex, HEX_SIZE);
    const p = worldToScreen(cam, w, h, wp.x, wp.y);
    return { x: p.x - half, y: p.y - half, w: half * 2, h: half * 2 };
  });
}

/**
 * Where the hover mark and the route preview draw, in CSS pixels: what a frame repaints when only the tile under
 * the pointer changed (MapCanvas clips to these boxes for the old and the new hover instead of redrawing the map).
 */
export function hoverClipBoxes(inp: Pick<RenderInput, 'view' | 'cam' | 'width' | 'height' | 'hover' | 'path' | 'pathRisk' | 'pathUnreachable' | 'selectedUnit' | 'pendingMarks'>): Rect[] {
  const { view, cam, width: w, height: h } = inp;
  const hexPx = HEX_SIZE * cam.zoom;
  const at = (hx: Hex) => { const p = hexToPixel(hx, HEX_SIZE); return worldToScreen(cam, w, h, p.x, p.y); };
  const around = (hx: Hex, half: number): Rect => { const p = at(hx); return { x: p.x - half, y: p.y - half, w: half * 2, h: half * 2 }; };
  const out: Rect[] = [];
  // The hover hex (radius 0.94 of a hex) and its select ring, with room for the stroke.
  if (inp.hover) out.push(around(inp.hover, Math.max(hexPx + 4, 26))); // 26: room for the armed Ping ghost on a small hex
  const unit = inp.selectedUnit !== null ? view.units.find((u) => u.id === inp.selectedUnit) ?? null : null;
  if (unit && inp.path?.length) {
    // The route line, its shadow and turn roundels (radius 11), and the risk mark on one of its tiles.
    const pts = [unit.pos, ...inp.path.map((st) => st.hex)].map(at);
    const pad = Math.max(16, hexPx);
    const xs = pts.map((p) => p.x), ys = pts.map((p) => p.y);
    const x0 = Math.min(...xs) - pad, y0 = Math.min(...ys) - pad;
    out.push({ x: x0, y: y0, w: Math.max(...xs) + pad - x0, h: Math.max(...ys) + pad - y0 });
  }
  if (inp.pathRisk) out.push(around(inp.pathRisk, hexPx + 4));
  if (inp.pathUnreachable) out.push(around(inp.pathUnreachable, Math.max(12, hexPx)));
  // A Settler's proposed city: the dashed ring around the target tile and its six neighbours.
  if (unit?.kind === 'Settler' && unit.owner === view.me) {
    const target = inp.pendingMarks.get(unit.id) === 'found' ? unit.pos : inp.path?.length ? inp.path[inp.path.length - 1].hex : null;
    if (target) out.push(around(target, hexPx * 2.75 + 4));
  }
  return out;
}

/** The device-pixel boxes an ambient-only frame repaints: the selection ring's, then each smoke column's and siege ring's, kept on the canvas. */
export function ambientClipRects(ring: SelectionRing | null, ambient: readonly Rect[], dpr: number, pad = 2): { x: number; y: number; w: number; h: number }[] {
  const out = ring ? [ringClipRect(ring, dpr, pad)] : [];
  for (const r of ambient) {
    const x0 = Math.max(0, Math.floor(r.x * dpr) - pad), y0 = Math.max(0, Math.floor(r.y * dpr) - pad);
    const x1 = Math.ceil((r.x + r.w) * dpr) + pad, y1 = Math.ceil((r.y + r.h) * dpr) + pad;
    if (x1 > x0 && y1 > y0) out.push({ x: x0, y: y0, w: x1 - x0, h: y1 - y0 });
  }
  return out;
}

/** How far the selection mark reaches from its centre (screen CSS pixels), halo and orbiting bead included; while the burst plays, its widest ring. */
function selectionReach(hexPx: number, bursting: boolean): number {
  const edge = hexPx * 0.97 + selectionHalo(hexPx) / 2;
  const orbPad = Math.max(2.3, Math.min(3.8, hexPx * 0.085)) + 3.5;
  return Math.max(selectionRadius(hexPx) + 1.5 + orbPad, bursting ? edge * 2.4 + 2 : edge) + 1;
}
const selectionHalo = (hexPx: number) => Math.max(3, Math.min(6, hexPx * 0.2));

/** The selection: a bright white tile edge on a dark halo, a calm breathing wash, a ring with a slow orbiting compass bead, and the burst when it changes (see selectionMark.ts). */
function drawSelection(ctx: CanvasRenderingContext2D, x: number, y: number, hexPx: number, pulse: number, orbit: number | null, burst: { scale: number; alpha: number } | null) {
  const r = selectionRadius(hexPx);
  const ringR = r + 1.5;
  const halo = selectionHalo(hexPx), line = halo * 0.5;
  ctx.save();
  ctx.translate(x, y);
  ctx.lineJoin = 'round';
  ctx.beginPath();
  hexPath(ctx, 0, 0, hexPx * 0.97);
  ctx.fillStyle = SELECT_INK;
  ctx.globalAlpha = 0.09 + 0.11 * pulse;
  ctx.fill();
  ctx.globalAlpha = 0.9;
  ctx.strokeStyle = SELECT_HALO;
  ctx.lineWidth = halo;
  ctx.stroke();
  ctx.globalAlpha = 0.82 + 0.18 * pulse;
  ctx.strokeStyle = SELECT_INK;
  ctx.lineWidth = line;
  ctx.stroke();
  // A ring round the token itself, so the unit (not just its tile) is marked.
  ctx.beginPath();
  ctx.arc(0, 0, ringR, 0, Math.PI * 2);
  ctx.globalAlpha = 0.85;
  ctx.strokeStyle = SELECT_HALO;
  ctx.lineWidth = line + 1.6;
  ctx.stroke();
  ctx.globalAlpha = 0.92;
  ctx.strokeStyle = SELECT_INK;
  ctx.lineWidth = line;
  ctx.stroke();
  // A slow orbiting white compass bead with a fine tapered tail along the ring.
  if (orbit !== null) {
    const tail = 0.62;
    const steps = 6;
    ctx.lineCap = 'round';
    // Pass 1: continuous dark halo behind the tail, then Pass 2: smooth tapered white ink on top (no seam lines).
    ctx.beginPath();
    ctx.arc(0, 0, ringR, orbit - tail, orbit);
    ctx.globalAlpha = 0.55;
    ctx.strokeStyle = SELECT_HALO;
    ctx.lineWidth = line + 2.4;
    ctx.stroke();
    for (let s = 0; s < steps; s++) {
      const a0 = orbit - tail * ((steps - s) / steps);
      const a1 = orbit - tail * ((steps - s - 1) / steps);
      const frac = (s + 1) / steps;
      ctx.beginPath();
      ctx.arc(0, 0, ringR, a0, a1);
      ctx.globalAlpha = frac * 0.95;
      ctx.strokeStyle = SELECT_INK;
      ctx.lineWidth = line + 0.8 * frac;
      ctx.stroke();
    }
    const ox = Math.cos(orbit) * ringR;
    const oy = Math.sin(orbit) * ringR;
    const orbR = Math.max(2.3, Math.min(3.8, hexPx * 0.085));
    ctx.beginPath();
    ctx.arc(ox, oy, orbR + 1.4, 0, Math.PI * 2);
    ctx.globalAlpha = 0.92;
    ctx.fillStyle = SELECT_HALO;
    ctx.fill();
    ctx.beginPath();
    ctx.arc(ox, oy, orbR, 0, Math.PI * 2);
    ctx.globalAlpha = 1;
    ctx.fillStyle = SELECT_INK;
    ctx.fill();
  }
  ctx.restore();
  if (burst) drawSelectionBurst(ctx, x, y, hexPx, burst);
}

function drawSelectionBurst(ctx: CanvasRenderingContext2D, x: number, y: number, hexPx: number, burst: { scale: number; alpha: number }) {
  const halo = selectionHalo(hexPx);
  ctx.save();
  ctx.lineJoin = 'round';
  ctx.beginPath();
  hexPath(ctx, x, y, hexPx * 0.97 * burst.scale);
  ctx.globalAlpha = burst.alpha * 0.8;
  ctx.strokeStyle = SELECT_HALO;
  ctx.lineWidth = halo;
  ctx.stroke();
  ctx.globalAlpha = burst.alpha;
  ctx.strokeStyle = SELECT_INK;
  ctx.lineWidth = halo * 0.5;
  ctx.stroke();
  ctx.restore();
}

/** The selected piece's badge on the 3D table: a white line round its cloths that breathes. */
export function drawBadgePulse(ctx: CanvasRenderingContext2D, at: { x: number; y: number }, r: number, rank: number | null, pulse: number, left: boolean, right: boolean) {
  ctx.save();
  ctx.lineJoin = 'round';
  traceStandard(ctx, at, r, rank, 1, left, right);
  ctx.globalAlpha = 0.35 + 0.4 * pulse;
  ctx.strokeStyle = SELECT_HALO;
  ctx.lineWidth = 4;
  ctx.stroke();
  ctx.globalAlpha = 0.25 + 0.75 * pulse;
  ctx.strokeStyle = SELECT_INK;
  ctx.lineWidth = 1.75;
  ctx.stroke();
  ctx.restore();
}

/** Your selected military unit and the enemies it could attack this turn (the strength cue). */
interface StrengthCue { sel: UnitView; selFaction?: Faction; targets: Set<number>; neutralBarbarians: boolean }

/** Pending-order badges are icons (the same ones the panels use), each with a plain-text label for accessibility tooling. */
export const MARK_ICON: Record<PendingMark, string> = { explore: 'unit-scout', move: 'mark-move', sleep: 'mark-sleep', heal: 'mark-heal', skip: 'mark-skip', found: 'mark-found', disband: 'ui-cross', ranged: 'unit-archer', upgrade: 'ui-trend-up', invalid: 'mark-invalid' };

/** Occupation lock experiment: a padlock on the token's top-left shoulder (the right is the order badge, the left foot the rank), so a unit a rule holds in place looks held before it is asked to move. */
function drawLockMark(ctx: CanvasRenderingContext2D, look: LookId, x: number, y: number, w: number) {
  drawBadge(ctx, look, x - w * 0.95, y - w * 0.85, w * 0.55, '', false, 'mark-lock');
}

/** Rome's Colonia Victrix founder: the laurel on a gilt-ringed seal centred at (cx, cy). */
export function drawColoniaSeal(ctx: CanvasRenderingContext2D, cx: number, cy: number, w: number, dpr: number) {
  const r = Math.max(8, w * 0.42);
  ctx.beginPath(); ctx.arc(cx, cy, r, 0, Math.PI * 2); ctx.fillStyle = TOKEN_INK.atlas.paper; ctx.fill();
  ctx.strokeStyle = TOKEN_INK.atlas.ink; ctx.lineWidth = 1; ctx.stroke();
  ctx.beginPath(); ctx.arc(cx, cy, r - 1.8, 0, Math.PI * 2); ctx.strokeStyle = CAPITAL_GILT; ctx.lineWidth = 1.3; ctx.stroke();
  const s = (r - 2) * 1.6, ic = tintedIcon('goal-colonia', TOKEN_INK.atlas.ink, s * dpr);
  if (ic) ctx.drawImage(ic, cx - s / 2, cy - s / 2, s, s);
}

/** A fortified unit's mark, 12 px, top-left at (x, y). */
export function drawFortifyMark(ctx: CanvasRenderingContext2D, x: number, y: number, dpr: number) {
  const ic = tintedIcon('fortify', TOKEN_INK.atlas.ink, 14 * dpr);
  if (ic) ctx.drawImage(ic, x, y, 12, 12);
}

function resolveUnitAnimFrame(u: UnitView, faction: Faction | undefined, inp: RenderInput): UnitAnimFrame | null {
  const mode = inp.spriteMode;
  if (!mode || mode === 'off' || inp.reducedMotion) return null;
  const kind = u.kind as UnitKind;
  const barb = isBarbarian(u.owner);
  const meta = unitAnimMeta(kind, faction, mode, barb);
  if (!meta) return null;
  const m = inp.unitMotion?.get(u.id);
  if (m?.kind === 'attack' && m.dtFromContactMs !== undefined) {
    const reqKind = meta.cycles.attack?.attackKind;
    if (reqKind && m.attackKind && reqKind !== m.attackKind) return null;
    const elapsed = syncedAttackElapsedMs(meta, m.facing, m.dtFromContactMs);
    if (elapsed !== null) {
      return unitAnimFrame(kind, faction, { cycle: 'attack', facing: m.facing, elapsedMs: elapsed }, mode, barb);
    }
  }
  if (m?.kind === 'move') {
    return unitAnimFrame(kind, faction, { cycle: 'move', facing: m.facing, elapsedMs: m.elapsedMs }, mode, barb);
  }
  const facing = m?.kind === 'stand' ? m.facing : 'se';
  if (inp.spriteIdle && inp.idle || facing === 'sw') {
    const clock = inp.idleT ?? inp.time;
    const phase = (u.id * 373) % 4000;
    return unitAnimFrame(kind, faction, { cycle: 'idle', facing, elapsedMs: clock + phase }, mode, barb);
  }
  return null;
}

/** The middle of the hex that a unit on the move still stands in, or null once it has left it. By where its piece is drawn: a tank waits at home while the plan has it on its way. */
export function leaving({ unitPos, modeledUnits, paintedUnits, walks, fx }: Pick<RenderInput, 'unitPos' | 'modeledUnits' | 'paintedUnits' | 'walks' | 'fx'>, id: number): Point | null {
  const at = modeledUnits?.get(id) ?? paintedUnits?.get(id) ?? unitPos.get(id), start = walks?.get(id)?.path[0];
  const from = fx ? fx.plan.moves?.get(id)?.map((s) => s.from) : start && [hexToPixel(start, HEX_SIZE)];
  const hex = at && pixelToHex(at.x, at.y, HEX_SIZE);
  return hex && from?.find((p) => hexEq(hex, pixelToHex(p.x, p.y, HEX_SIZE))) || null;
}

/** The middle of the hex a unit struck from, while a label of that fight shows: a medallion that came back sooner would push the label aside. */
export function struckFrom({ fx, ended, cues }: Pick<RenderInput, 'fx' | 'ended' | 'cues'>, id: number): Point | null {
  if (!cues?.length) return null;
  const plan = fx?.plan ?? ended, t = fx?.t ?? Infinity;
  const labelled = (unit: number | null) => unit !== null && cues.some((c) => c.unit === unit && (c.fallen ? plan!.deaths.some((d) => d.unit.id === unit && lossAlpha(t - lossShownAt(d)) > 0) : c.alpha > 0));
  const blow = plan?.clashes.find((c) => c.attacker === id && c.t <= t && (labelled(id) || labelled(c.defender)));
  return blow && plan!.moves.get(id)?.find((s) => hexEq(pixelToHex(s.from.x, s.from.y, HEX_SIZE), pixelToHex(blow.from.x, blow.from.y, HEX_SIZE)))?.from || null;
}

/** On the 3D table, a unit with no solid piece: its painting, or on the water its boat, with its base at `foot`. The badge says the rest. */
function drawPaintedPiece(ctx: CanvasRenderingContext2D, look: LookId, view: PlayerView, u: UnitView, foot: { x: number; y: number }, zoom: number, dpr: number, faction?: Faction) {
  const kind = u.kind as UnitKind, w = PAINTED_HALF * zoom, y = foot.y - miniatureGeometry(w).baseDy;
  if (isWaterTerrain(view.tiles[tileIndex(u.pos, view.width, view.height)]?.terrain) && unitClass(kind) !== 'Air') {
    const hull = embarkHullImage(), side = miniatureGeometry(w).S * 1.15;
    if (hull) {
      ctx.drawImage(hull, foot.x - side / 2, foot.y - side * 0.48, side, side);
      return;
    }
  }
  // The token draws its engraved counter until the picture arrives.
  if (isBarbarian(u.owner)) drawBarbarianToken(ctx, look, kind, u.military, foot.x, y, w, dpr, null, true);
  else drawToken(ctx, look, kind, mapPlayerColor(u.owner), u.military, foot.x, y, w, dpr, null, 1, faction, null, true);
}

function drawUnit(ctx: CanvasRenderingContext2D, look: LookId, u: UnitView, x: number, y: number, w: number, dpr: number, mine: boolean, mark: PendingMark | undefined, faction?: Faction, prop?: SiegeProp | null, hexBox?: { cx: number; half: number }, colonia = false, embarked = false, animFrame?: UnitAnimFrame | null, names: { hexPx: number; out: VeteranRibbon[] } | null = null, doomed = false) {
  if (embarked) {
    const hull = embarkHullImage();
    if (hull) {
      const g = miniatureGeometry(w);
      const hullSize = g.S * 1.15;
      // Align the open midship deck right beneath the miniature's feet so the unit rides inside the boat.
      ctx.drawImage(hull, x - hullSize / 2, y + g.baseDy - hullSize * 0.48, hullSize, hullSize);
    }
  }
  if (isBarbarian(u.owner)) drawBarbarianToken(ctx, look, u.kind as UnitKind, u.military, x, y, w, dpr, animFrame);
  else drawToken(ctx, look, u.kind as UnitKind, mapPlayerColor(u.owner), u.military, x, y, w, dpr, u.owner, 1, faction, animFrame);
  // A unit an Engineer covers wears its siege gear in front of its feet, on the hex's right side and always inside the hex: the
  // stack already fills the hex, so the gear overlaps its own figure rather than the unit on the next hex (user, 2026-10-19).
  const gear = prop && hexBox ? siegePropImage(prop) : null;
  if (gear && prop && hexBox) {
    const r = siegePropRect(prop, w, hexBox.cx, hexBox.half, y);
    ctx.drawImage(gear, r.x, r.y, r.size, r.size);
  }
  // A painted miniature stands lower (its base is bigger), so its health bar and tag sit further down.
  const mini = isBarbarian(u.owner) ? barbarianMiniature(u.kind as UnitKind) : !!miniatureImage(u.kind as UnitKind, faction);
  // The era plaque on the front of a military miniature's base (user, 2026-10-11: tell the eras apart); the health bar drops under it.
  let drop = mini ? w * 0.8 : 0;
  if (mini && u.military) {
    const g = miniatureGeometry(w);
    const py = y + g.baseDy + g.baseRy * 0.55;
    drawEraPlaque(ctx, unitEra(u.kind as UnitKind), x, py, w, FONTS[look].display);
    drop = Math.max(drop, py + plaqueHeight(w) / 2 + 1.5 - (y + w * 1.04 + 3));
  }
  if (u.hp < 100 || doomed) drawTokenHealth(ctx, look, u.hp, x, y, w, drop, doomed);
  if (u.military && u.level) drawPromotion(ctx, look, u.level, x, y, w, faction);
  // A named veteran carries its name on a ribbon under the health bar's place, so the ribbon never moves when it is hurt.
  if (names && u.name && u.military) names.out.push({ id: u.id, pos: u.pos, name: u.name, x, top: veteranNameTop(y, w, drop), w, hexPx: names.hexPx });
  // Rome: a veteran that founds the Colonia Victrix wears its laurel on a gilt-ringed seal over the token's head (16 px or more),
  // clear of the owner roundel (upper left) and the order badge (upper right).
  if (colonia) drawColoniaSeal(ctx, x, y - w * 1.12, w, dpr);
  const bx = x + w * 0.95;
  if (u.fortify > 0) drawFortifyMark(ctx, bx - 5, y + w * 0.35, dpr);
  if (mark) drawBadge(ctx, look, bx, y - w * 0.85, w * 0.42, '', true, MARK_ICON[mark]);
  // A unit walled-city fire destroys before anyone moves wears a red alert mark so it reads on the map without opening the card (#1632 item 15).
  else if (mine && doomed) drawBadge(ctx, look, bx, y - w * 0.85, w * 0.42, '', true, 'ui-alert');
  else if (mine && u.standing_order) drawBadge(ctx, look, bx, y - w * 0.85, w * 0.38, '', false, u.standing_order === 'Heal' ? 'mark-heal' : u.standing_order === 'AutoFire' ? 'mark-autofire' : 'mark-sleep');
  else if (mine && u.goto) drawBadge(ctx, look, bx, y - w * 0.85, w * 0.38, '', false, 'mark-move');
}

/** A warning roundel on the friend's tile that may stop the previewed route: "!" in attack ink. */
function drawRouteRisk(ctx: CanvasRenderingContext2D, S: MapStyle, p: { x: number; y: number }, hexPx: number) {
  const r = Math.max(7, hexPx * 0.17);
  const x = p.x + hexPx * 0.42, y = p.y - hexPx * 0.42;
  ctx.save();
  ctx.beginPath();
  ctx.arc(x, y, r, 0, Math.PI * 2);
  ctx.fillStyle = S.ink.markerFill;
  ctx.fill();
  ctx.strokeStyle = S.ink.attack;
  ctx.lineWidth = 1.6;
  ctx.stroke();
  ctx.fillStyle = S.ink.attack;
  ctx.font = `bold ${Math.round(r * 1.5)}px sans-serif`;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText('!', x, y + 0.5);
  ctx.restore();
}

export function drawRoute(
  ctx: CanvasRenderingContext2D,
  inp: RenderInput,
  S: MapStyle,
  look: LookId,
  P: (h: Hex) => { x: number; y: number },
  unit: UnitView,
): Rect | null {
  const path = inp.path!;
  if (!path.length) return null;
  const color = inp.pathAttack ? S.ink.attack : S.ink.route;
  const pts = [P(unit.pos), ...path.map((st) => P(st.hex))];
  const last = pts[pts.length - 1];
  // Stop short of the final marker.
  const prev = pts[pts.length - 2];
  const d = Math.hypot(last.x - prev.x, last.y - prev.y) || 1;
  const cut = Math.min(12, d * 0.5);
  const end = { x: last.x - ((last.x - prev.x) / d) * cut, y: last.y - ((last.y - prev.y) / d) * cut };
  ctx.save();
  if (inp.pathDoomed) ctx.globalAlpha = 0.35;
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  const trace = () => {
    ctx.beginPath();
    ctx.moveTo(pts[0].x, pts[0].y);
    // Rounded through the hex centers: quadratic segments via midpoints.
    for (let k = 1; k < pts.length - 1; k++) {
      const m = k === pts.length - 2 ? end : { x: (pts[k].x + pts[k + 1].x) / 2, y: (pts[k].y + pts[k + 1].y) / 2 };
      ctx.quadraticCurveTo(pts[k].x, pts[k].y, m.x, m.y);
    }
    if (pts.length === 2) ctx.lineTo(end.x, end.y);
  };
  if (S.ink.routeShadow) {
    trace();
    ctx.strokeStyle = S.ink.routeShadow;
    ctx.lineWidth = 5;
    ctx.stroke();
  }
  trace();
  ctx.strokeStyle = color;
  ctx.lineWidth = 2;
  if (S.ink.routeDash) {
    ctx.setLineDash(S.ink.routeDash);
    ctx.lineDashOffset = inp.pathDoomed ? 0 : -(inp.pulseTime ?? inp.time) / 60;
  }
  ctx.stroke();
  ctx.setLineDash([]);
  // A doomed unit never walks this route, so omit waypoint pips and turn numerals (#1632 item 11).
  if (!inp.pathDoomed) {
    // Stops the player placed: a small ink pip, smaller than and distinct from a turn roundel (which wins where both fall).
    for (const stop of inp.routeStops ?? []) {
      const st = path.find((x) => x.hex.q === stop.q && x.hex.r === stop.r);
      if (!st || st.endsTurn || st === path[path.length - 1]) continue;
      const p = P(st.hex);
      ctx.beginPath();
      ctx.arc(p.x, p.y, 5, 0, Math.PI * 2);
      ctx.fillStyle = S.ink.markerFill;
      ctx.fill();
      ctx.strokeStyle = color;
      ctx.lineWidth = 1.4;
      ctx.stroke();
      ctx.beginPath();
      ctx.arc(p.x, p.y, 2, 0, Math.PI * 2);
      ctx.fillStyle = color;
      ctx.fill();
    }
    // Turn markers: roundels with the turn in roman numerals.
    for (const st of path) {
      if (!st.endsTurn) continue;
      const p = P(st.hex);
      const F = FONTS[look];
      const confirmEnd = !!inp.pathConfirm && st === path[path.length - 1];
      ctx.lineWidth = 1.2;
      if (confirmEnd) {
        // Touch tap-1 destination: inverted solid-ink roundel + concentric tap-again ring (static under reduced motion).
        const breath = inp.pulseTime != null ? 0.5 + 0.5 * Math.sin(inp.pulseTime / 360) : 0.4;
        ctx.save();
        ctx.beginPath();
        ctx.arc(p.x, p.y, 15 + breath * 3, 0, Math.PI * 2);
        ctx.strokeStyle = color;
        ctx.globalAlpha = 0.48 - breath * 0.2;
        ctx.lineWidth = 1.8;
        ctx.stroke();
        ctx.restore();
        ctx.beginPath();
        ctx.arc(p.x, p.y, 12.5, 0, Math.PI * 2);
        ctx.fillStyle = color;
        ctx.fill();
        ctx.strokeStyle = S.ink.markerFill;
        ctx.lineWidth = 1.6;
        ctx.stroke();
        ctx.font = `700 13px ${F.display}`;
        ctx.fillStyle = S.ink.markerFill;
      } else {
        ctx.beginPath();
        ctx.arc(p.x, p.y, 11, 0, Math.PI * 2);
        ctx.fillStyle = S.ink.markerFill;
        ctx.fill();
        ctx.strokeStyle = color;
        ctx.lineWidth = 1.4;
        ctx.stroke();
        ctx.beginPath();
        ctx.arc(p.x, p.y, 8, 0, Math.PI * 2);
        ctx.lineWidth = 0.6;
        ctx.stroke();
        ctx.font = `700 13px ${F.display}`;
        ctx.fillStyle = color;
      }
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(roman(st.turn), p.x, p.y + 1);
      ctx.textAlign = 'left';
      ctx.textBaseline = 'alphabetic';
    }
  }
  ctx.restore();
  if (!S.ink.routeDash || inp.pathDoomed) return null;
  // Everything the route draws: the line and its shadow, and the turn roundels (plus outer tap-again ring on touch confirm).
  const pad = inp.pathConfirm ? 22 : 14;
  const xs = pts.map((p) => p.x), ys = pts.map((p) => p.y);
  const x0 = Math.min(...xs) - pad, y0 = Math.min(...ys) - pad;
  return { x: x0, y: y0, w: Math.max(...xs) + pad - x0, h: Math.max(...ys) + pad - y0 };
}

/**
 * Screen rects of the painted towns in view (their ground oval and roofs, walls included), tagged with the town's tile.
 * Zoomed out the town is a small mark and nothing needs to move, so there are none.
 */
export function cityArtCovers(view: PlayerView, toScreen: (p: { x: number; y: number }) => { x: number; y: number }, zoom: number, hexPx: number): (Cover & { tile: number })[] {
  if (isFar(hexPx)) return [];
  const eraOf = new Map(view.players.map((p) => [p.id, Math.max(0, (p.era ?? 1) - 1)]));
  return view.cities.flatMap((c) => {
    const tile = tileIndex(c.pos, view.width, view.height);
    if (tile < 0 || !view.tiles[tile]?.explored) return [];
    const hasWall = Boolean(cityRing(view, c));
    const blocked = blockedCityDirs(tile, view.tiles, view.width, view.height);
    const p = placeCity(eraOf.get(c.owner) ?? 0, cityTier(c.population), hasWall, blocked, c.id);
    const base = hexToPixel(c.pos, HEX_SIZE);
    const footprintScale = hasWall ? p.ringScale : p.townScale;
    return [{ ...townCover(toScreen({ x: base.x + p.dx, y: base.y + p.dy }), HEX_SIZE * zoom, footprintScale), tile }];
  });
}
