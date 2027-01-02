import { glideSegment } from './glideSegment';
import type { Walk } from './unitPoses';
import { edgeNow, edgeOfPlan } from './edgeOfSight';
import { chooseMap, mapFailed, previewEnabled, useMapDisplay } from '../platform/mapDisplay';
import { setRendererMode } from '../perfTelemetry';
import { setMapProjector } from './screenPos';
import { retirePreview, wildPreview } from '../goalActions';
import { useCelebration } from '../celebrate/MomentLane';
import { useLossesShown } from '../celebrate/LossesCard';
import { useOpeningFilmUp } from '../celebrate/openingFilm';
import { drawCounterFlights, EFFECT_MS, FLIGHT_MS, type MapCelebration } from '../celebrate/mapEffect';
import { inspectionFrame } from './inspectionFrame';
import { coverRails, firstWithRoom, visibleTilePoint } from '../celebrate/visibleTile';
import { pieceRise } from './tableMarks';
import { visibleTimeout } from './visibleTimeout';
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { exploredBounds, knownBounds } from './knownBounds';
import { useIntroducing } from '../ui/empireIntro';
import { useAdvisor } from '../ui/advisorModel';
import { useEmpireOpen } from '../empireUnlock';
import { isReadOnlyObserver, useGame } from '../store';
import type { Hex, PlayerView, UnitView } from '../types';
import { hexEq, hexToPixel, tileIndex, within } from '../hex';
import { campHex, hireSiteAt } from '../hire';
import { cityFireView, cityFireIsLethal, upgradeSaves } from '../cityFire';
import { ZOOM_REST_MS } from './plainMap';
import { bannerReach, draw, HEX_SIZE, perf, releaseSurfaceMarks, repaintLand, terrainStats, worldBounds, ambientClipRects, fogRevealClipBoxes, hoverClipBoxes, orderConfirmClipBoxes, type Camera, type RenderInput, type SelectionRing, type Stands, standsOf, type SurfaceFrameReason, type TerritoryOverlay } from './render';
import { fontEpoch } from './sprites';
import { onIconLoad } from '../icons';
import { tileCycle } from './tileCycle';
import { onMapFeatureLoad } from './mapFeatures';
import { onCityArtLoad } from './cityArt';
import { onImprovementArtLoad } from './improvementArt';
import { onLandmarkArtLoad } from './landmarks';
import { onWonderArtLoad } from './wonderArt';
import { onGroundArtLoad } from './groundTerrain';
import { terrainSpritesReady } from './terrainVariant';
import { enemyAt, moveSelected, rangedSelected, selectedOwnUnit, addWaypointSelected, routeStops } from '../commands';
import { pointerIntent } from './intent';
import { MapLensBar, useSettleCard } from './MapLensBar';
import { MAP_ARIA_LABEL } from './mapLabel';
import { cancelBattleSounds, playBattleSounds } from '../feel/sound';
import { useLandSound } from './useLandSound';
import { battleSoundCues } from '../feel/battleSound';
import { useSettleInspector } from './settleInspector';
import { PING_PULSE_MS, pingsFor } from '../teamPing';
import { addPin, pinBlocked, removePin } from '../mapPins';
import { CITY_SHIMMER_MS, cityShimmer } from './cityShimmer';
import { UNFURL_MS, newlyNamed, unfurlAt } from './ribbonUnfurl';
import type { PingMark } from './pingDraw';
import { arrowAt, battleCues, cuesAt, replayCues, ARROW_FADE_MS, ARROW_HOLD_MS, CUE_FADE_MS, CUE_HOLD_MS, type MapCue, type ReportArrow } from './cues';
import { acceptedOrders, UNIT_ACTIONS, orderUnit } from '../orders';
import { eligibleUpgradeTarget, pendingSpend } from '../ui/productionPurchases';
import { occupationSelectionNotice } from '../ui/forecastWarnings';
import type { CardAnchor } from '../ui/usePlacedCard';
import { mapPlayerColor } from './style';
import { shotBlockReason } from '../los';
import { useMapLens } from './useMapLens';
import { useMissionsUi } from '../missions/state';
import { pickerClick, pickerOpen, useAirPicker, useImproveOverlay, usePlacePicker, useQueuedBuys } from './tilePickers';
import { pendingTomb } from '../goalCities';
import { missionsLaid } from '../missions/model';
import { airOrderLines, cityBuildsFor, cityPlansFor, pendingMarksFor, wingMarksFor } from './orderMarks';
import { CompassRose } from './CompassRose';
import { MapStopped } from './MapStopped';
import { COMPASS_R, compassCovered, placeCompass as compassPlace, type Rect } from './compass';
import { clearMiddle, observeHudLayout } from './hudObserver';
import { gameplayFocusAllowed, gameplayKeyAllowed } from '../gameplayKeys';
import { useReducedMotion } from '../ui/useReducedMotion';
import { motionStill } from '../ui/motion';
import { observerAnimElapsedMs, rebaseCueStart } from '../observer';
import { feel, useCombatFx } from '../feel';
import { captureTime, cueLeave, cueShownAt, fxLive, fxUnits, plainGlide, stepNow, type FxGhost } from './combatFx';
import { IDLE_FPS } from './idleLife';
import { holdAt, momentTime, momentsLive } from './momentFx';
import { atWar, relationKindOf } from '../diplomacy';
import { hideUnmetLandmarks, withDeclaredWars } from '../empires';

import { clampCamera, emptyGesture, fitWorldCamera, gestureStep, isDoubleTap, LONG_PRESS_MS, MIN_ZOOM, MAX_ZOOM, INSPECTION_ZOOM, zoomCamera, type GestureEvent, type Point, type Tap } from './gestures';
import { sameOrderContext, tapOrder, type TapOrder } from './tapOrders';
import { deskShellOn } from '../desktop/flag';
import { pendingRenameOrder, setUnitOrder } from '../orders';
import { ORDER_CONFIRM_MS, SELECT_BURST_MS, queuedConfirmTargets } from './selectionMark';
import { FOG_REVEAL_MS, newlyExploredHexes } from './fogReveal';
import { clearArea, forgetWholeMap, leaveWholeMap, movedFromWholeMap, useWholeMap, wholeMapShown } from './wholeMap';
import { createCameraDriver, notifyMapCamera, onMapCamera, noteMapTaken, registerMapCamera, type CameraDriverController } from './camera';
import { aimedAt, groundUnder, hexOnScreen, hexUnder, panned, screenToWorld, worldToScreen, type Stance, type Table } from './view';
import { dragged, NORMAL, setStance, useStance } from './stance';
import { Drifting, glidePlace, glideShare, type Pull, pulled, NOTCH_RATE, CROSS_MS, SETTLE_RATE, SHORT_PRESS_MS, Turning, Zooming } from './tableMotion';
import { keepPanel } from './empirePanelShown';
import { empireZoomOn, farZoom, kept, knownLand, nearZoom, onGo, onRefit, openMiddle, panelWidth, rangeFor, risen, shareAt, shareShown, SHUT, stage, STAGES, useEmpire, zoomOnItsWay, type Range } from './empire';
import { drawEmpire, planAhead, planWaits } from './empireMap';
import { setOneTier } from './grid';
import { followQueue } from './queueCamera';
import { alarmedCities } from '../siege';
import { useCityAlarms } from '../ui/useCityAlarms';
import { setBorderVariant, type BorderVariant } from './borderVariant';
import { MapCards, useHoverReady, useMapPreview, useTouchDismiss } from './MapCards';
import { clearTouch, useMapTouch, type TouchInfo } from './mapTouch';

/** What a frame of the Empire map leaves for the marks of the 3D map. */
const NOTHING_DRAWN: ReturnType<typeof draw> = { labelRects: [], bannerRects: [], bannerHits: [], liftedHits: [], unitHits: [], pinHits: [], idle: false, ring: null, ambient: [], ribbonIds: [] };
/** How long after the player's last step of zoom the view settles on the nearer of its two maps. */
const SETTLE_AFTER_MS = 160, WHEEL_AFTER_MS = 60;

/** Whether a field the draw loop reads changed between two renders (by identity; the effects flag by value). */
const NO_PINGS: PingMark[] = [];

export function frameChanged<T extends Record<string, unknown>>(prev: T, next: T): boolean {
  for (const key of Object.keys(next)) {
    const a = prev[key], b = next[key];
    if (key === 'combatFx') {
      if ((a as { enabled: boolean } | undefined)?.enabled !== (b as { enabled: boolean }).enabled) return true;
    } else if (!Object.is(a, b)) return true;
  }
  return false;
}

/** The fields that follow the tile under the pointer: the hover mark and the selected unit's route preview. */
const HOVER_FIELDS = new Set(['hover', 'hoverSelect', 'pathInfo', 'pathAttack', 'pathDoomed']);
/** How long the view of the 3D table has lain still when it counts as at rest. */
const VIEW_RESTS_MS = 180;
/** How long after a map tap, and how near it, a click counts as that tap's own click landing on a newly opened panel. */
const GHOST_CLICK_MS = 600;
const GHOST_CLICK_PX = 24;

/** Whether every field that changed between two renders is one of the hover's (and at least one did). */
export function hoverOnlyChange<T extends Record<string, unknown>>(prev: T, next: T): boolean {
  let hover = false;
  for (const key of Object.keys(next)) {
    const one = { [key]: prev[key] }, other = { [key]: next[key] };
    if (!frameChanged(one, other)) continue;
    if (!HOVER_FIELDS.has(key)) return false;
    hover = true;
  }
  return hover;
}

/** Tile index where a selected own Settler's founding ring sits on the 3D marks page, or -1 if none. */
export function settlerFoundTile(
  view: PlayerView | null | undefined,
  selUnit: UnitView | null | undefined,
  pendingMarks: ReadonlyMap<number, unknown> | undefined,
  path: readonly { hex: Hex }[] | null | undefined,
): number {
  if (!view || !selUnit || selUnit.owner !== view.me || selUnit.exit_path || selUnit.kind !== 'Settler') return -1;
  const target = pendingMarks?.get(selUnit.id) === 'found' ? selUnit.pos : path?.at(-1)?.hex;
  return target ? tileIndex(target, view.width, view.height) : -1;
}

/** Primary reason a 3D surface frame was submitted, for telemetry attribution. */
export function classifySurfaceReason(flags: {
  load: boolean;
  turn: boolean;
  camera: boolean;
  anim: boolean;
  hover: boolean;
  idle: boolean;
}): SurfaceFrameReason {
  if (flags.load) return 'load';
  if (flags.turn) return 'turn';
  if (flags.camera) return 'camera';
  if (flags.anim) return 'anim';
  if (flags.hover) return 'hover';
  if (flags.idle) return 'idle';
  return 'other';
}

/** Whether a non-ambient animation just finished and needs one full unclipped settle frame. */
export function fullMotionEnding(hadFullMotion: boolean, fullMotion: boolean): boolean {
  return hadFullMotion && !fullMotion;
}

interface Hover {
  hex: Hex;
}

// Keep the clip of a pulse-only repaint. Never retain an image from an
// earlier camera or player. The live WebGPU canvas is the only source.
function compositeGround(ctx: CanvasRenderingContext2D, layer: HTMLCanvasElement) {
  ctx.save();
  try {
    ctx.resetTransform();
    ctx.globalCompositeOperation = 'destination-over';
    ctx.globalAlpha = 1;
    ctx.drawImage(layer, 0, 0);
  } finally {
    ctx.restore();
  }
}

export function MapCanvas({ inspectRequest }: { inspectRequest?: Hex | null }) {
  // The desktop-native frame (GameScreen chooses it the same way): the lens is one label on the minimap.
  const desk = !useGame((st) => isReadOnlyObserver(st) || st.spectator.unlocked) && deskShellOn();
  const reducedMotion = useReducedMotion();
  const combatFx = useCombatFx();
  const still = motionStill(reducedMotion, combatFx.enabled);
  const celebration = useCelebration();
  const celebrationTargets = useRef<MapCelebration['targets']>({});
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const flightRef = useRef<HTMLCanvasElement>(null);
  const empireRef = useRef<HTMLCanvasElement>(null);
  const flightSize = useRef({ w: 800, h: 600, x: 0, y: 0 });
  const raceRect = useRef<DOMRect | null>(null);
  const wrapRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const measure = () => {
      const rect = canvasRef.current?.getBoundingClientRect();
      celebrationTargets.current = {};
      raceRect.current = document.querySelector('.right-sidebar')?.getBoundingClientRect() ?? null;
      if (!rect || !celebration.active) return;
      for (const { counter } of celebration.active.deltas) {
        const target = document.querySelector(`[data-celebration-counter="${counter}"]`)?.getBoundingClientRect();
        if (target?.width && target.height) celebrationTargets.current[counter] = { x: target.x + target.width / 2 - rect.x, y: target.y + target.height / 2 - rect.y };
      }
      dirty.current = true;
    };
    measure();
    const observer = new ResizeObserver(measure);
    if (canvasRef.current) observer.observe(canvasRef.current);
    const race = document.querySelector('.right-sidebar'); if (race) observer.observe(race);
    return () => observer.disconnect();
  }, [celebration.active]);
  const compassRef = useRef<HTMLDivElement>(null);
  const panels = useRef<Rect[]>([]);
  const panelFaces = useRef<Rect[]>([]);
  /** On the 3D table: the compass for labels to keep clear of. */
  const compassFace = useRef<Rect | undefined>(undefined);
  const labels = useRef<Rect[]>([]);
  const banners = useRef<Rect[]>([]);
  const bannerHits = useRef<ReturnType<typeof draw>['bannerHits']>([]);
  const liftedHits = useRef<ReturnType<typeof draw>['liftedHits']>([]);
  const unitHits = useRef<ReturnType<typeof draw>['unitHits']>([]);
  const pinHits = useRef<ReturnType<typeof draw>['pinHits']>([]);
  const playedFrom = useRef<PlayerView | undefined>(undefined);
  const cam = useRef<Camera>({ x: 0, y: 0, zoom: 0.9 });
  // How the 3D table stands belongs to the view: a look at the 2D map and back keeps it, as it keeps the place and the zoom.
  const stance = useRef<Stance>(NORMAL);
  // While GPU work drains, gestures can advance the requested camera.
  // Anchors and picks must stay on the last frame the player can see.
  const presented = useRef<Camera | null>(null);
  /** What stands in 3D on that frame: an overlay-only or clipped frame repaints marks round the same pieces. */
  const standing = useRef<Stands & Pick<RenderInput, 'view'> | null>(null);
  const visibleCamera = () => presented.current ?? cam.current;
  // An Option drag on the 3D table: where it began, and how the table stood.
  const leaning = useRef<{ id: number; from: Point; stance: Stance } | null>(null);
  // The 3D table on its way: to another stance (set while the table is up), and to another zoom, which the camera driver owns.
  const turnTable = useRef<{ step(t: number): void; stop(at: Stance): void } | null>(null);
  const zooming = useRef<{ token: number; way: Zooming } | null>(null);
  // The Empire map (empire.ts): how the player keeps the table, whatever the zoom makes of it.
  const tableBase = useRef<Stance>(NORMAL);
  const lifted = useRef<Table | null>(null);
  const range = useRef<Range | null>(null);
  /** The zoom at which the Empire map is complete. */
  const empireFar = () => {
    const s = useGame.getState(), v = s.views?.[s.seat];
    return v ? (range.current = rangeFor(range.current, farZoom(v, size.current, tableBase.current.turn), cam.current.zoom)).far : MIN_ZOOM;
  };
  /** The table at a zoom: as the player keeps it, risen by how far it has gone over to the Empire map. */
  const tableAt = (zoom: number, board: Table['board']): Table => {
    if (!empireZoomOn()) range.current = SHUT;
    const empire = empireZoomOn() ? shareAt(zoom, empireFar()) : 0, { lean, turn } = risen(tableBase.current, empire), last = lifted.current;
    if (last && last.board === board && last.lean === lean && last.turn === turn && (last.empire ?? 0) === empire) return last;
    return lifted.current = { lean, turn, board, ...empire && { empire } };
  };
  /** The zoom changed: the table rises or leans with it, and the ground under `hold` stays there. */
  const relean = (hold?: Point) => {
    const c = cam.current;
    if (!empireZoomOn() || !c.table) return;
    const next = tableAt(c.zoom, c.table.board);
    if (next === c.table) return;
    const { w, h } = size.current, at = hold ?? { x: w / 2, y: h / 2 }, ground = groundUnder(c, size.current, at);
    c.table = next;
    Object.assign(c, aimedAt(c, size.current, ground, at));
    dirty.current = true;
  };
  /** Where the Empire map stands with all the known land in the open: the same at every zoom, so it is asked for once. */
  const homes = useRef<{ view: PlayerView; w: number; h: number; panel: number; turn: number; far: number; at: Point } | null>(null);
  const empireHome = (v: PlayerView, board: Table['board']): Point => {
    const { w, h } = size.current, far = empireFar(), table = tableAt(far, board), known = homes.current;
    if (known && known.view === v && known.w === w && known.h === h && known.panel === panelWidth() && known.turn === table.turn && known.far === far) return known.at;
    const land = knownLand(v, table.turn), at = aimedAt({ x: land.x, y: land.y, zoom: far, table }, size.current, { ...land, z: 0 }, openMiddle(size.current));
    homes.current = { view: v, w, h, panel: panelWidth(), turn: table.turn, far, at };
    return at;
  };
  const crossNow = useRef<(empire: boolean, at?: Point) => void>(() => {});
  /** The Empire map was up when its 3D map closed for other eyes: where it shows all the land they know, once it starts again. */
  const wasWhole = useRef<Camera | null>(null);
  /** Where the game sent the map in that same step, such as to the other empire's capital: the Empire map doesn't go there. */
  const notGone = useRef<typeof focus>(null);
  /** Where a zoom under way is going. */
  const zoomGoal = () => zooming.current && cameraDriver.is(zooming.current.token) ? zooming.current.way.goal : undefined;
  /** The zoom the player comes back to from the Empire map: where they played, or where they are on the way to, and never so far out that the change has begun. */
  const closeZoom = () => {
    const near = nearZoom(empireFar()) * 1.05, goal = zoomGoal() ?? 0;
    return Math.max(near, useWholeMap.getState().zoom ?? (goal >= near ? goal : 1));
  };
  /** The Empire map stands off its middle to make room for a panel: how often the player had moved the map by then. */
  const madeRoom = useRef<number | null>(null);
  const hasMadeRoom = () => madeRoom.current !== null && madeRoom.current === handMoves.current;
  /** How far the Empire map stands off its middle, in px on the screen, and back to a place that far off. */
  const offHome = (v: PlayerView, c: Camera): Point => { const home = empireHome(v, c.table!.board); return { x: (c.x - home.x) * c.zoom, y: (c.y - home.y) * c.zoom }; };
  const standOff = (v: PlayerView, off: Point, left = 1) => {
    const c = cam.current, home = empireHome(v, c.table!.board);
    c.x = home.x + off.x * left / c.zoom;
    c.y = home.y + off.y * left / c.zoom;
  };
  /** `change` turns the map or gives it another window. An Empire map at rest still shows all the land after it, as far off its middle as before where it made room for a panel. */
  const refit = (change: () => void) => {
    const s = useGame.getState(), v = s.views?.[s.seat], c = cam.current, whole = c.table?.empire === 1 && !zooming.current;
    const off = whole && v && hasMadeRoom() ? offHome(v, c) : { x: 0, y: 0 };
    change();
    if (!whole || !v) return;
    c.zoom = empireFar();
    // Under the player's hand the map stays where they hold it.
    if (!gesture.current.contacts.length) standOff(v, off);
    c.table = tableAt(c.zoom, c.table!.board);
  };
  /** Newly found land may fit only from farther off. An Empire map at rest then shows it at once, or its share would fall back below 1. */
  const refitLand = () => {
    const c = cam.current;
    if (c.table?.empire === 1 && !zooming.current && empireFar() < c.zoom) { refit(() => {}); dirty.current = true; }
  };
  /** When the pointer last moved over the map. */
  const pointerMoved = useRef(-Infinity), pointerAt = useRef<Point>({ x: 0, y: 0 });
  /** When and where the player last zoomed. */
  const zoomedAt = useRef<{ at: number; point: Point | null; empire?: boolean }>({ at: -Infinity, point: null });
  /** With animations off, or reduced motion, the 3D table jumps to where it goes. */
  const tableStill = () => motionStill(frame.current.reducedMotion, frame.current.combatFx.enabled);
  // The last frame's own time: what sets off between two frames has moved by the next.
  const frameAt = useRef(0);
  const lastTableFx = useRef<RenderInput['fx']>(null);
  const size = useRef({ w: 800, h: 600, dpr: 1 });
  const dirty = useRef(true);
  const hoverDirty = useRef(false);
  const surfaceLoadDirty = useRef(false);
  const surfaceHoverDirty = useRef(false);
  const cameraDriverRef = useRef<CameraDriverController | null>(null);
  /** Where a jump has put the view since the last frame drawn. */
  const jumped = useRef<Camera | null>(null);
  /** Where whatever moves the view next sets off from. Easing and drags run ahead of the frames drawn, so on the 3D table that is the view the
   * player sees. What moved at once stays: a jump, and with animations off everything. */
  const startCamera = (): Camera => {
    const { x, y, zoom, table } = jumped.current ?? visibleCamera();
    const now = cam.current.table;
    // That place belongs to how the table stood there, which goes with the zoom on the way to the Empire map.
    return { ...cam.current, ...table && now && !tableStill() && { x, y, zoom, ...empireZoomOn() && table.board === now.board && { table } } };
  };
  const toStart = () => { Object.assign(cam.current, startCamera()); };
  const cameraDriver = cameraDriverRef.current ??= createCameraDriver(toStart);
  const jumpTo = (to: Point & { zoom?: number }) => {
    cameraDriver.cancel();
    jumped.current = { ...Object.assign(cam.current, to) };
    dirty.current = true;
  };
  const pointerDriverToken = useRef(0);
  // Tracks an active mouse secondary press so a camera takeover suppresses its late contextmenu.
  const secondaryContextMenu = useRef<'idle' | 'pending' | 'suppressed'>('idle');
  const clearPointerGesture = () => {
    if (holdTimer.current) {
      clearTimeout(holdTimer.current);
      holdTimer.current = null;
    }
    const contacts = gesture.current.contacts;
    if (secondaryContextMenu.current === 'pending' && contacts.some((c) => c.kind === 'mouse' && c.button === 2)) {
      secondaryContextMenu.current = 'suppressed';
    }
    gesture.current = emptyGesture();
    const canvas = canvasRef.current;
    if (canvas) {
      for (const c of contacts) {
        if (canvas.hasPointerCapture?.(c.id)) canvas.releasePointerCapture(c.id);
      }
    }
    lastTap.current = null;
    setDragTarget(null);
  };
  /** Called by CameraDriver when another navigation takes over from an active pointer gesture. */
  const interruptPointer = () => {
    pointerDriverToken.current = 0;
    clearPointerGesture();
  };
  /** Normal release when all pointer contacts lift without interruption. */
  const releasePointerDriver = () => {
    const tok = pointerDriverToken.current;
    if (!tok) return;
    pointerDriverToken.current = 0;
    cameraDriver.complete(tok);
  };
  const cancelPointerGesture = () => {
    const tok = pointerDriverToken.current;
    pointerDriverToken.current = 0;
    if (tok) cameraDriver.cancelIf(tok);
    clearPointerGesture();
  };
  const [pointed, setHover] = useState<Hover | null>(null);
  // Where the mouse last was on the map: a move of the camera puts another tile under it without a pointer event.
  const mouseAt = useRef<Point>({ x: 0, y: 0 });
  const [dragTarget, setDragTarget] = useState<Hex | null>(null);
  const gesture = useRef(emptyGesture());
  const holdTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const lastTap = useRef<Tap | null>(null);
  /** The last click or tap on the Empire map, and its tile: a second one zooms in there, if nothing else has happened since. `was`: what it let go of, which the
   *  second one takes up again. `left`: the game as it left it. */
  const empireTap = useRef<Tap & { hex: Hex; was?: ReturnType<typeof useGame.getState>['selection']; left?: readonly unknown[] } | null>(null);
  /** When the browser took in the last release, in ms: a page that is busy with the first click handles the second one late. */
  const releasedAt = useRef(0);
  const lastPointerType = useRef('mouse');
  const lastTouchUp = useRef<{ x: number; y: number; at: number } | null>(null);
  // The waiting tap and the open touch card: shared with MapCards through mapTouch.ts.
  const tapPreview = useMapTouch((s) => s.tapPreview);
  const touchInfo = useMapTouch((s) => s.touchInfo);
  const setTouch = (nextInfo: TouchInfo | null, nextPreview: TapOrder | null = null) => {
    useMapTouch.setState({ tapPreview: nextPreview, touchInfo: nextInfo });
  };
  const inspectorRef = useRef<HTMLElement>(null);

  const views = useGame((s) => s.views);
  const seat = useGame((s) => s.seat);
  const cityAlarms = useCityAlarms();
  const siege = useMemo(() => alarmedCities(cityAlarms), [cityAlarms]);
  const selection = useGame((s) => s.selection);
  const orders = useGame((s) => s.orders[s.seat]);
  const orderErrors = useGame((s) => s.errors[s.seat]);
  const airHeld = useGame((s) => s.airHeld);
  const mode = useGame((s) => s.mode);
  const anim = useGame((s) => s.anim);
  // A battle is heard as it is drawn: the sounds are scheduled against the same plan and clock.
  useEffect(() => {
    if (!anim?.plan || still) return;
    playBattleSounds(
      battleSoundCues(anim.plan, views?.[seat]),
      observerAnimElapsedMs(anim, performance.now()),
      anim.rate ?? 1,
      anim.offset !== undefined,
    );
    return cancelBattleSounds;
    // The view is the one the fight came with: a later one must not start its sounds again.
  }, [anim, still]); // eslint-disable-line react-hooks/exhaustive-deps
  const focus = useGame((s) => s.focus);
  const fitWorldSeq = useGame((s) => s.observer.fitWorldSeq);
  const client = useGame((s) => s.client);
  const forecastTick = useGame((s) => s.forecastTick);
  const report = useGame((s) => s.report);
  const territory = useGame((s) => s.territory);
  // Battle results of the turn just resolved, shown on the map for a few seconds.
  const turnCues = useMemo(() => {
    const v = views?.[seat];
    if (!report || !v) return null;
    const list = battleCues(report.events[seat] ?? [], v);
    return list.length ? { list, table: battleCues(report.events[seat] ?? [], v, '3d'), start: performance.now() } : null;
  }, [report, seat]); // eslint-disable-line react-hooks/exhaustive-deps
  // A fight you asked to see again shows its own results, never the rest of the turn's (#2428).
  const replayed = anim?.plan?.queue?.replay ? anim.plan.queue.beats[0] : null;
  const ownCues = useMemo(() => {
    const v = views?.[seat];
    return replayed && v ? { list: replayCues(replayed, v), table: replayCues(replayed, v, '3d'), start: performance.now() } : null;
  }, [replayed, seat]); // eslint-disable-line react-hooks/exhaustive-deps
  // Once a replay starts the turn's own figures are done: skipping it early never brings them back.
  if (replayed && turnCues) turnCues.start = -Infinity;
  const cues = replayed ? ownCues : turnCues;
  // Preserve monotonic cue age if combat playback snaps off mid-turn (e.g. 4× → 8× while paused
  // or Map animations turned off), so already-faded battle cues never resurrect on the same report.
  const lastCueClock = useRef<{ cues: typeof cues; anim: typeof anim } | null>(null);
  const activeCueAnim = !still && anim?.plan ? anim : null;
  if (cues && lastCueClock.current?.cues === cues && lastCueClock.current.anim && !activeCueAnim) {
    cues.start = rebaseCueStart(cues.start, lastCueClock.current.anim, performance.now());
  }
  lastCueClock.current = cues ? { cues, anim: activeCueAnim } : null;
  // A clicked combat line in the turn report: an arrow from the attacker, for a few seconds.
  const reportArrow = useGame((s) => s.reportArrow);
  const arrow = useMemo(() => (reportArrow ? { from: reportArrow.from, to: reportArrow.to, start: performance.now() } : null), [reportArrow]);
  const drawnArrow = useRef<ReportArrow | null>(null);
  // Team pings (teamPing.ts): this turn's rings from the viewer's team, drawn only while there are any.
  const allPings = useGame((s) => s.pings);
  const pingMode = useGame((s) => s.pingMode);
  const canPing = useGame((s) => s.canPing());
  const livePings = useMemo(() => pingsFor(views ? views[seat] : null, allPings), [views, seat, allPings]);
  const pingSeen = useRef(new Map<string, number>());
  // Name ribbons that unfurl once (ribbonUnfurl.ts): veterans named since the last view wait until first drawn, then open.
  const ribbonWait = useRef(new Set<number>());
  const ribbonStart = useRef(new Map<number, number>());
  const ribbonLast = useRef<{ seat: number; units: PlayerView['units'] } | null>(null);
  const busy = useGame((s) => s.busy);
  const view: PlayerView | null = views ? views[seat] : null;
  // Internal opt-in only. The match, camera, animation clock and event targets
  // belong to this map for the lifetime of both surfaces.
  // Nothing is drawn or loaded under the opening film, which covers the whole map and must not stutter.
  const filmUp = useOpeningFilmUp();
  const filmUpRef = useRef(filmUp);
  filmUpRef.current = filmUp;
  // Ask the current surface for a fresh frame, even when animations are off.
  const quality = useMapDisplay(s => s.quality);
  const unitSquads = useMapDisplay(s => s.unitSquads);
  useLayoutEffect(() => { dirty.current = true; }, [quality, unitSquads]);
  const requested3d = useMapDisplay(s => s.enabled) && !filmUp;
  const failed = useMapDisplay(s => s.failed);
  // The Empire map is whole without the 3D land, so nothing there is waiting for it.
  const atEmpire = useEmpire(s => s.empire), starting = useMapDisplay(s => s.starting) && !atEmpire;
  const slowStart = useMapDisplay(s => s.slow);
  const surface = useRef<((input: RenderInput) => boolean | 'defer') | null>(null);
  useEffect(() => {
    const toggle = (e: Event) => {
      const mode = (e as CustomEvent<unknown>).detail;
      if (mode === '3d' || mode === '2d') chooseMap(mode, false);
    };
    window.addEventListener('legatum-map-mode', toggle);
    return () => window.removeEventListener('legatum-map-mode', toggle);
  }, []);
  const paintNow = useRef<(() => void) | null>(null);
  const recordingGround = useRef<(() => void) | null>(null);
  const retired3d = useRef(false);
  // Passive pointing must not trace the edge of the board through the fog.
  const hover = pointed && view?.tiles[tileIndex(pointed.hex, view.width, view.height)]?.explored ? pointed : null;
  const tileHoverReady = useHoverReady(hover?.hex);
  const viewer = view?.me;
  // Omniscient and player zero can share the same seat and PlayerView.me.
  const perspective = useGame(s => s.observer.active ? 'observe:' + s.observer.perspective
    : s.spectator.watching ? 'spectate:' + s.spectator.perspective : 'play');
  useLayoutEffect(() => {
    const canvas = canvasRef.current!;
    canvas.dataset.mapMode = '2d';
    canvas.dataset.mapStatus = failed ? 'failed' : 'off';
    // The uploaded frame times name the map the player is on. A start that never presents stays 2D.
    if (!requested3d) {
      setRendererMode('2d');
      // Leaving an active 3D surface removed the GPU canvas while the 2D canvas still held
      // transparent 3D marks and hit targets. Repaint 2D now instead of waiting for a rAF
      // that a busy GPU compositor can delay by over a second.
      if (viewer != null && retired3d.current) {
        retired3d.current = false;
        paintNow.current?.();
      }
    } else {
      retired3d.current = false;
    }
    const whole = wasWhole.current;
    wasWhole.current = null;
    // Spelled out here so the bundler drops the import below from a build without 3D.
    if (import.meta.env.VITE_LEGATUM_MAP_PREVIEW !== '1' || !requested3d || viewer == null) return;
    if (whole) {
      jumpTo(whole);
      notGone.current = focus;
    }

    // A fresh canvas per request prevents a late device callback from painting
    // another seat. Only a synchronous draw of the current frame can reveal it.
    const layer = document.createElement('canvas');
    layer.setAttribute('aria-hidden', 'true');
    layer.style.cssText = 'position:absolute;inset:0;width:100%;height:100%;pointer-events:none;background:#000';
    const activation = new AbortController();
    let disposed = false, shown = false;
    let renderer: import('./mapSurface').MapSurface | undefined;
    let table: Table | undefined;
    let turning: Turning | undefined;
    // A deferred request may be several gestures ahead of the visible map.
    // Restore the painted limit around the last presented world centre and
    // discard any animation or pinch still targeting the inspection range.
    function leaveInspection() {
      const shown = visibleCamera();
      if (Math.max(shown.zoom, cam.current.zoom, cameraDriver.zoomTarget()?.zoom ?? 0) <= MAX_ZOOM) return;
      jumpTo({ x: shown.x, y: shown.y, zoom: Math.min(shown.zoom, MAX_ZOOM) });
      clearPointerGesture();
    }
    // The flat map takes over: nothing may ask the renderer's view again.
    function leaveTable() {
      if (!cam.current.table) return;
      cameraDriver.cancel();
      delete cam.current.table;
      delete presented.current?.table;
      leaning.current = null;
      turning = undefined;
      setOneTier(false);
      keepPanel();
      shareShown(0);
      useEmpire.setState({ ready: false });
      if (canvas) canvas.style.opacity = '';
      useStance.setState({ stance: null, held: undefined });
    }
    function retire(status: 'off' | 'failed') {
      if (disposed) return;
      disposed = true;
      if (shown) retired3d.current = true;
      activation.abort();
      stopWaiting();
      window.clearInterval(looking);
      useMapDisplay.setState({ starting: false, slow: false, solid: false });
      leaveInspection();
      leaveTable();
      surface.current = null;
      standing.current = null;
      releaseSurfaceMarks();
      recordingGround.current = null;
      layer.remove();
      canvas.dataset.mapMode = '2d';
      canvas.dataset.mapStatus = status;
      dirty.current = true;
      renderer?.dispose();
      layer.width = layer.height = 0;
    }
    const lost = (reason: unknown) => {
      if (disposed) return;
      console.warn('3D map: back to 2D.', reason);
      retire('failed');
      mapFailed(shown ? 'running' : 'start');
    };
    // The painted map stays up and playable meanwhile, so a slow computer gets plenty of time. Errors don't wait for this.
    const startWaiting = () => visibleTimeout(() => lost('No picture after 60 seconds'), 60_000);
    let stopWaiting = () => {};
    // The first pictures may lack pieces that are still loading. The sign stays until one has them all.
    let looking: number | undefined;
    useMapDisplay.setState({ starting: true });
    let offStance: (() => void) | undefined;
    canvas.dataset.mapStatus = 'loading';
    layer.width = canvas.width;
    layer.height = canvas.height;
    // A game begun on the flat map has not loaded the painted ground and stand-ins yet. That wait ends by itself
    // (`untilStalled`), so the minute for a first picture starts after it.
    const art = terrainSpritesReady().then(() => { if (!disposed) stopWaiting = startWaiting(); });
    void Promise.all([import('./mapSurface'), art]).then(async ([{ createMapSurface }]) => {
      if (disposed) return;
      renderer = await createMapSurface(layer, lost, activation.signal, {
        quality: useMapDisplay.getState().quality,
        squads: useMapDisplay.getState().unitSquads,
        known: frame.current.view ?? undefined,
        redraw: () => { if (!disposed) { dirty.current = true; surfaceLoadDirty.current = true; } },
        slow: () => { if (!disposed) useMapDisplay.setState({ slow: true }); },
      });
      if (disposed) { renderer.dispose(); return; }
      const active = renderer, board = active.board;
      tableBase.current = stance.current;
      table = tableAt(cam.current.zoom, board);
      const stand = (next: Stance) => {
        if (next.turn === tableBase.current.turn) tableBase.current = next; else refit(() => { tableBase.current = next; });
        table = tableAt(cam.current.zoom, board);
        if (cam.current.table) cam.current.table = table;
        dirty.current = true;
      };
      offStance = useStance.subscribe(({ stance: next, held }) => {
        if (!next || next === stance.current) return;
        stance.current = next;
        if (!cam.current.table || tableStill()) {
          turning = undefined;
          stand(next);
          return;
        }
        turning ??= new Turning(empireZoomOn() ? tableBase.current : cam.current.table, frameAt.current);
        turning.toward(next, !!held, empireZoomOn() ? tableBase.current : visibleCamera().table ?? cam.current.table);
      });
      turnTable.current = {
        step: (t) => {
          if (!turning) return;
          const next = tableStill() ? stance.current : turning.step(stance.current, t);
          if (next === stance.current) turning = undefined;
          stand(next);
        },
        stop: ({ lean, turn }) => {
          turning = undefined;
          stand({ lean, turn });
          setStance({ lean, turn });
        },
      };
      surface.current = (input) => {
        if (layer.width !== canvas.width) layer.width = canvas.width;
        if (layer.height !== canvas.height) layer.height = canvas.height;
        let presented: boolean | 'defer';
        if (table) input.cam = { ...cam.current, table: table = tableAt(cam.current.zoom, board) };
        try { presented = active.draw(input, useMapDisplay.getState().quality, useMapDisplay.getState().unitSquads); }
        catch (error) { lost(error); presented = false; }
        if (presented === 'defer' && layer.isConnected) return 'defer';
        // The flat map draws this very frame, and must not ask a renderer that may be gone where anything stands.
        if (presented !== true) input.cam = cam.current;
        if (disposed) return false;
        if (presented !== true) {
          if (layer.isConnected) {
            leaveInspection();
            leaveTable();
            recordingGround.current = null;
            layer.remove();
            stopWaiting = startWaiting();
            window.clearInterval(looking);
            useMapDisplay.setState({ starting: true, solid: false });
            canvas.dataset.mapMode = '2d';
            canvas.dataset.mapStatus = 'loading';
          }
          dirty.current = true;
          return false;
        }
        if (!layer.isConnected) {
          shown = true;
          stopWaiting();
          looking = window.setInterval(() => {
            if (!active.complete()) return;
            window.clearInterval(looking);
            useMapDisplay.setState({ starting: false, slow: false });
          }, 100);
          layer.dataset.mapSurface = '3d';
          canvas.before(layer);
          recordingGround.current = composite;
          tableBase.current = stance.current;
          table = tableAt(cam.current.zoom, board);
          useEmpire.setState({ ready: true });
          setOneTier(empireZoomOn());
          turning = undefined;
          useStance.setState({ stance: stance.current });
          canvas.dataset.mapMode = '3d';
          canvas.dataset.mapStatus = 'active';
          setRendererMode('3d');
          useMapDisplay.setState({ solid: true });
        }
        if (table) cam.current.table = table;
        return true;
      };
      dirty.current = true;
    }).catch(lost);
    // captureStream sees a single canvas. Paint the current ground behind
    // the marks before capture, keeping the same stream when modes change.
    const composite = () => {
      const ctx = canvas.getContext('2d');
      if (!ctx) return;
      try { compositeGround(ctx, layer); }
      catch (error) { lost(error); }
    };
    const recordingChanged = () => {
      dirty.current = true;
    };
    canvas.addEventListener('legatum-map-recording', recordingChanged);
    return () => {
      canvas.removeEventListener('legatum-map-recording', recordingChanged);
      offStance?.();
      // Worked out now, from the view that has just come: the board goes with its renderer.
      const { table: last } = cam.current, next = useGame.getState(), known = next.client === client && next.seat === seat && next.views?.[seat];
      if (last?.empire === 1 && !zooming.current && known) { const zoom = empireFar(); wasWhole.current = { ...empireHome(known, last.board), zoom }; }
      retire('off');
    };
  }, [requested3d, client, seat, viewer, perspective, failed]);

  // Renderer switches preserve hit targets. Only a change of authority
  // invalidates them before the next draw.
  useLayoutEffect(() => {
    const canvas = canvasRef.current, flights = flightRef.current;
    // The prior seat's pixels were just wiped. Paint the authorized view
    // before captureStream can encode that cleared canvas as a black frame.
    if (canvas?.hasAttribute('data-map-recording')) paintNow.current?.();
    return () => {
      // A place on another map, or in another player's view, is no place to go back to.
      forgetWholeMap();
      releaseSurfaceMarks();
      repaintLand();
      canvas?.removeAttribute('data-inspection');
      presented.current = null;
      labels.current = [];
      banners.current = [];
      bannerHits.current = [];
      liftedHits.current = [];
      unitHits.current = [];
      pinHits.current = [];
      // On seat or match replacement, even the transparent marks belong to
      // the previous player. Wipe them before the browser can composite again.
      for (const target of [canvas, flights, empireRef.current]) {
        const g = target?.getContext('2d');
        if (!g || !target) continue;
        g.save();
        g.resetTransform();
        g.clearRect(0, 0, target.width, target.height);
        g.restore();
      }
      dirty.current = true;
    };
  }, [client, seat, viewer, perspective]);

  // Noted as the view arrives (not in an effect), so the draw loop never shows a new name open for a frame first.
  if (view && (ribbonLast.current?.units !== view.units || ribbonLast.current.seat !== seat)) {
    const last = ribbonLast.current;
    if (!last || last.seat !== seat) { ribbonWait.current.clear(); ribbonStart.current.clear(); }
    else for (const id of newlyNamed(last.units, view.units)) ribbonWait.current.add(id);
    const here = new Set(view.units.map((u) => u.id));
    for (const id of [...ribbonWait.current]) if (!here.has(id)) ribbonWait.current.delete(id);
    ribbonLast.current = { seat, units: view.units };
  }
  // A great deed, while it is weighed or ordered: the warbands' cities and camps. A veteran's retirement marks the valid Agoge cities (below).
  const wildOpen = useGame((s) => s.goalDialog === 'CallTheWild' || !!(s.orders[s.seat] ?? []).find((o) => o.type === 'Action' && o.action.action === 'CallTheWild'));
  const retireWeighing = useGame((s) => s.goalDialog === 'RetireVeteran');

  const readOnly = useGame(isReadOnlyObserver);
  const selUnit = useMemo(() => {
    if (!view || selection?.kind !== 'unit') return null;
    return view.units.find((u) => u.id === selection.id) ?? null;
  }, [view, selection]);
  const ownSel = selUnit && view && !view.finished && !readOnly && selUnit.owner === view.me ? selUnit : null;
  const goalPreview = useMemo(() => {
    if (!view || view.finished) return null;
    if (selection?.kind === 'camp') { const at = hireSiteAt(view, campHex(view, selection.id))?.soldier_at; return at ? { cities: [], camps: [], places: [at] } : null; }
    if (wildOpen) return wildPreview(view);
    return retirePreview(view, ownSel, retireWeighing);
  }, [wildOpen, retireWeighing, view, ownSel, selection]);
  const mapLens = useMapLens(view, ownSel, seat, orders);
  const { lens, overlays, scoreUnit, siteAt, lensTiles, overlayTiles, pinning, pins, pinAt } = mapLens;
  const cityPins = useMemo(() => view ? pins.map((hex) => ({ hex, blocked: pinBlocked(view, hex) })) : [], [view, pins]);
  // Ping and Pins both take the next map click, so neither shows what a selected unit would do there.
  const marking = pingMode || pinning;
  const { inspectedSite, blockedSiteNote } = useSettleCard(view, mapLens, touchInfo?.hex ?? (tileHoverReady ? hover?.hex : null), hover?.hex);
  // Desktop: the Settle site card stands beside the inspected hex (settleInspector.ts); the draw loop re-places it as the camera moves.
  const placeInspector = useSettleInspector({ hex: touchInfo?.hex ?? null, open: !!inspectedSite, inspectorRef, wrapRef, toScreen: (h) => toScreen(h), zoom: () => cam.current.zoom });
  const preview = useMapPreview({ view, ownSel, seat, mode, orders, orderErrors, client, forecastTick, pingMode: marking, hover, dragTarget });
  const { activePreview, aim, intent, previewTarget, reachFrom, previewDoomed, pathInfo, pathAttack } = preview;
  useEffect(() => {
    if (!inspectRequest) return;
    setHover(null);
    setTouch({ hex: inspectRequest, context: true, placement: 'top' });
  }, [inspectRequest]);
  useEffect(() => {
    cancelPointerGesture();
    clearTouch();
  }, [seat, view?.turn, busy]);
  useTouchDismiss(wrapRef);
  useEffect(() => {
    const stop = () => {
      cancelPointerGesture();
      clearTouch();
    };
    window.addEventListener('blur', stop);
    return () => {
      if (holdTimer.current) {
        clearTimeout(holdTimer.current);
        holdTimer.current = null;
      }
      window.removeEventListener('blur', stop);
    };
  }, []);

  // Own units walled-city fire destroys before anyone moves (unless a valid queued upgrade saves them): shown with a red cue on the map (#1632 item 15).
  const doomedUnits = useMemo(() => {
    const ids = new Set<number>();
    if (!view) return ids;
    const fire = cityFireView(view, acceptedOrders(orders, orderErrors));
    const failed = new Set(orderErrors?.map((e) => e.index));
    let spend: ReturnType<typeof pendingSpend> | null = null;
    for (const u of view.units) {
      if (u.owner !== view.me || !u.military) continue;
      if (!cityFireIsLethal(fire, u)) continue;
      const upgradeIdx = orders.findIndex((o, i) => o.type === 'UpgradeUnit' && o.unit === u.id && !failed.has(i));
      if (upgradeIdx >= 0) {
        spend ??= pendingSpend(view, orders, orderErrors ?? []);
        const bal = spend.available({ type: 'UpgradeUnit', unit: u.id }, upgradeIdx);
        const liveTarget = eligibleUpgradeTarget(u, view, bal.gold, bal.stock);
        if (upgradeSaves(fire, u, liveTarget)) continue;
      }
      ids.add(u.id);
    }
    return ids;
  }, [view, orders, orderErrors]);

  const pendingLines = useMemo(() => {
    if (!view) return [];
    // An aircraft's strike, recon or rebase keeps a line from its base, as a land unit's order does (the card moves on).
    const lines: { from: Hex; to: Hex; attack: boolean; air?: 'strike' | 'recon' | 'rebase' }[] = airOrderLines(view, orders, orderErrors);
    const seen = new Set<number>();
    for (const [i, o] of orders.entries()) {
      if (o.type !== 'MoveUnit' && o.type !== 'MoveUnitPath' && o.type !== 'RangedAttack') continue;
      // An order that will fail never looks accepted: no line, and the unit's mark says it needs fixing.
      if (orderErrors?.some((e) => e.index === i)) continue;
      const u = view.units.find((x) => x.id === o.unit);
      if (!u || u.id === ownSel?.id || (o.type !== 'RangedAttack' && doomedUnits.has(u.id))) continue;
      seen.add(u.id);
      const to = o.type === 'RangedAttack' ? o.target : o.to;
      lines.push({ from: u.pos, to, attack: o.type === 'RangedAttack' || !!enemyAt(view, to) });
    }
    for (const u of view.units) {
      if (u.owner !== view.me || !u.goto || seen.has(u.id) || u.id === ownSel?.id || doomedUnits.has(u.id)) continue;
      if (orders.some((o) => UNIT_ACTIONS.has(o.type) && orderUnit(o) === u.id)) continue;
      lines.push({ from: u.pos, to: u.goto, attack: u.attack_target !== undefined });
    }
    return lines;
  }, [view, orders, orderErrors, ownSel, doomedUnits]);

  const pendingMarks = useMemo(() => {
    const marks = pendingMarksFor(view, orders, orderErrors);
    // A movement badge would cover the alert for a unit that never gets to move.
    for (const id of doomedUnits) if (marks.get(id) === 'move') marks.delete(id);
    return marks;
  }, [orders, orderErrors, view, doomedUnits]);
  const wingMarks = useMemo(() => wingMarksFor(view, orders, orderErrors, view ? airHeld[view.me] : undefined), [orders, orderErrors, view, airHeld]);
  // A mission begun or stopped, or a rename queued this turn shows on the map at once, as on its cards. So do the unique landmarks of an
  // empire you queue War on, though who it is stays hidden (#2805, #4553).
  // So does the board while a turn plays back: the same view gives the same answer until the orders change.
  const withOrders = useMemo(() => {
    const made = new WeakMap<PlayerView, PlayerView>();
    return (from: PlayerView) => {
      let next = made.get(from);
      if (next) return next;
      next = missionsLaid(hideUnmetLandmarks(from, withDeclaredWars(from, orders, orderErrors)), orders);
      if (orders.some((o) => o.type === 'RenameUnit')) {
        next = { ...next, units: next.units.map((u) => { const r = u.owner === from.me ? pendingRenameOrder(orders, u.id) : undefined; return r ? { ...u, name: r.name } : u; }) };
      }
      made.set(from, next);
      return next;
    };
  }, [orders, orderErrors]);
  const drawnView = useMemo(() => view && withOrders(view), [view, withOrders]);
  // The frame counts the landmarks a queued War shows, which `drawnView` alone does not (`withDeclaredWars`).
  const bounds = useMemo(() => drawnView && knownBounds(withDeclaredWars(drawnView, orders, orderErrors), readOnly, livePings), [drawnView, orders, orderErrors, readOnly, livePings]);
  const navigation = useRef(bounds);
  navigation.current = bounds;
  const confirmTargets = useMemo(
    () => (view ? queuedConfirmTargets(orders, orderErrors, (h) => !!enemyAt(view, h)) : []),
    [view, orders, orderErrors],
  );
  const confirmState = useRef<{ ctx: string; keys: Set<string>; active: { hex: Hex; attack: boolean; at: number }[] }>({
    ctx: '',
    keys: new Set(),
    active: [],
  });
  useEffect(() => {
    const st = confirmState.current;
    const ctx = view ? `${seat}:${view.turn}` : '';
    const still = motionStill(reducedMotion, combatFx.enabled);
    const nextKeys = new Set(confirmTargets.map((t) => t.key));
    if (!ctx || ctx !== st.ctx || still) {
      st.active = [];
    } else {
      const added = confirmTargets.filter((item) => !st.keys.has(item.key));
      // Only ripple individual player orders, not bulk-inserted queues.
      if (added.length <= 2) {
        for (const item of added) st.active.push({ hex: item.hex, attack: item.attack, at: -1 });
      }
    }
    st.ctx = ctx;
    st.keys = nextKeys;
  }, [confirmTargets, seat, view?.turn, reducedMotion, combatFx.enabled]);
  const prevExploreView = useRef<PlayerView | null>(null);
  const fogRevealsRef = useRef<{ hex: Hex; at: number }[]>([]);
  useEffect(() => {
    const still = motionStill(reducedMotion, combatFx.enabled);
    if (!view || still) {
      fogRevealsRef.current = [];
    } else {
      const newly = newlyExploredHexes(prevExploreView.current, view);
      if (newly.length) {
        for (const hex of newly) fogRevealsRef.current.push({ hex, at: -1 });
      }
    }
    prevExploreView.current = view;
  }, [view, reducedMotion, combatFx.enabled]);
  const stops = useMemo(() => (ownSel && orders ? routeStops(orders, ownSel.id) : []), [ownSel, orders]);
  const cityBuilds = useMemo(() => cityBuildsFor(view, orders), [view, orders]);
  const cityPlans = useMemo(() => cityPlansFor(view, orders), [view, orders]);
  const tombOrder = pendingTomb(orders ?? []);

  const rangedTiles = useMemo(() => {
    if (mode !== 'ranged' || !ownSel || !view || !client) return null;
    const valid: Hex[] = [], blocked: Hex[] = [];
    for (const h of within(ownSel.pos, ownSel.range)) {
      const i = tileIndex(h, view.width, view.height);
      if (hexEq(h, ownSel.pos) || i < 0 || !view.tiles[i].visible) continue;
      const owners = [...view.cities.filter((c) => hexEq(c.pos, h)),
        ...view.units.filter((u) => hexEq(u.pos, h) && u.military)].map((x) => x.owner);
      if (!owners.length) continue;
      // Only an enemy eligible for a shot can receive a target marker.
      const attackable = owners.some((owner) => {
        if (atWar(view, owner)) return true;
        const team = view.players.find((p) => p.id === owner)?.team;
        return orders.some((o, index) => o.type === 'DeclareWar' && o.against === team
          && !useGame.getState().errors[seat].some((e) => e.index === index))
          && view.diplomacy.actions.some((a) => a.order.type === 'DeclareWar' && a.order.against === team
            && !a.blocked_reason && a.effective_turn === view.turn);
      });
      if (!attackable) continue;
      if (shotBlockReason(view, ownSel.pos, h, ownSel.kind)) { blocked.push(h); continue; }
      if (client.kind === 'remote') {
        // Online validate() only returns the last server result. Use the advertised effective
        // turn for a queued declaration, while LOS is checked locally from this PlayerView.
        valid.push(h);
      } else {
        const candidate = setUnitOrder(orders, { type: 'RangedAttack', unit: ownSel.id, target: h });
        if (!client.validate(view.me, candidate).some((e) => e.index === candidate.length - 1)) valid.push(h);
      }
    }
    return { valid, blocked };
  }, [mode, ownSel, view, client, orders, seat]);

  const territoryOverlay = useMemo((): TerritoryOverlay | null => {
    if (selection?.kind !== 'city' || !view || view.finished) return null;
    const city = view.cities.find((c) => c.id === selection.id);
    const d = city?.detail;
    if (!city || !d || city.owner !== view.me) return null;
    // Prices come straight from the selected city's view; the preview only adds what the treasury can pay.
    return { claim: territory.claimHover ? d.next_claim?.tile ?? null : null };
  }, [territory.claimHover, selection, view]);
  // A queued tile purchase keeps a mark on its tile, so the map stays clean otherwise.
  const tileBuys = useQueuedBuys(view, orders);

  // Tile pickers: a city's improvable tiles, placing a wonder or buying a tile, an aircraft's target.
  const improveOverlay = useImproveOverlay(view, selection, orders);
  const { placeOverlay, placeNote, placeRefusal, placeLost } = usePlacePicker(view, selection, orders, orderErrors, hover?.hex);
  const { airOverlay, airShot, airForecast } = useAirPicker(client, view, selection, orders, orderErrors, hover?.hex, forecastTick, marking);

  // Everything the draw loop reads, kept in a ref so the loop never re-subscribes.
  const frame = useRef({
    report,
    anchoringPreview: !!activePreview,
    sourceView: view,
    view,
    withOrders,
    selUnit,
    selection,
    pathInfo,
    pathAttack,
    pathDoomed: previewDoomed,
    pendingLines,
    pendingMarks,
    wingMarks,
    doomedUnits,
    readOnly,
    stops: [] as Hex[],
    cityBuilds, cityPlans, tombOrder,
    rangedTiles,
    reachFrom: null as { pos: Hex; moves: number } | null,
    territoryOverlay,
    tileBuys,
    improveOverlay,
    placeOverlay,
    airOverlay,
    goalPreview,
    hover,
    hoverSelect: false,
    pingArmed: pingMode,
    lens,
    lensTiles,
    overlays,
    yieldTiles: overlayTiles.yields,
    cues: null as { list: MapCue[]; table: MapCue[]; start: number } | null,
    arrow: null as { from: Hex | null; to: Hex; start: number } | null,
    pings: livePings,
    focus,
    cityPins,
    anim,
    seat,
    reducedMotion,
    combatFx: { enabled: combatFx.enabled },
    celebration,
    siege,
  });
  const nextFrame = { report, anchoringPreview: !!activePreview, lens, lensTiles, overlays, yieldTiles: overlayTiles.yields, sourceView: view, view: drawnView, withOrders, selUnit, selection, pathInfo, pathAttack, pathDoomed: previewDoomed, pendingLines, pendingMarks, wingMarks, doomedUnits, stops, cityBuilds, cityPlans, tombOrder, rangedTiles, reachFrom, goalPreview, territoryOverlay, tileBuys, improveOverlay, placeOverlay, airOverlay, hover, hoverSelect: intent === 'select', pingArmed: pingMode, cues, arrow, pings: livePings, focus, cityPins, anim, seat, readOnly, reducedMotion, combatFx: { enabled: combatFx.enabled }, celebration, siege };
  // Redraw only when something the map draws changed: a render for a card or a panel leaves the canvas alone.
  // A change of the tile under the pointer alone repaints only the hover mark and the route (hoverClipBoxes in 2D,
  // full 2D overlay over the unchanged 3D board unless a selected Settler's founding ring moved on TablePage).
  const hoverOnly = hoverOnlyChange(frame.current, nextFrame);
  const settlerMoved = hoverOnly && !!cam.current.table && settlerFoundTile(frame.current.view, frame.current.selUnit, frame.current.pendingMarks, frame.current.pathInfo?.steps)
    !== settlerFoundTile(nextFrame.view, nextFrame.selUnit, nextFrame.pendingMarks, nextFrame.pathInfo?.steps);
  if (hoverOnly && !settlerMoved) hoverDirty.current = true;
  else if (frameChanged(frame.current, nextFrame)) {
    dirty.current = true;
    if (settlerMoved || (frame.current.hover !== nextFrame.hover && (frame.current.improveOverlay !== nextFrame.improveOverlay || frame.current.placeOverlay !== nextFrame.placeOverlay || frame.current.airOverlay !== nextFrame.airOverlay))) {
      surfaceHoverDirty.current = true;
    }
  }
  frame.current = nextFrame;

  // The panels that can cover a tile: a tile the player is sent to must be left clear of them.
  const hudObstacles = (canvas: HTMLCanvasElement, game: Element) => {
    const r = canvas.getBoundingClientRect();
    // The docked Settle legend floats above the minimap, outside the dock's bounds.
    // The seat bar is measured by its two groups: its own box is a tall column down the right, open map and all.
    // A pinned breakdown (the supply chip's Show on map) stays open over the map: what it shows lands beside it.
    return [...game.querySelectorAll(`.moment-lane, .report, ${coverRails(!!cam.current.table)}, .topbar, .d-chrome, .left-dock > *, .minimap, .minimap .lens-legend, .map-lenses, .empire-panel:not([aria-hidden="true"])`), ...document.querySelectorAll('.tip-bubble.tip-pinned, .command-bar.beside')]
      .map((el) => el.getBoundingClientRect()).filter((b) => b.width && b.height)
      .map((b) => ({ left: b.left - r.left - 10, right: b.right - r.left + 10, top: b.top - r.top - 10, bottom: b.bottom - r.top + 10 }))
      // The advisor only must not stand on the tile: he takes none of the open ground a panel keeps round it. In a conversation, what he shows keeps clear of all of him.
      .concat([...game.querySelectorAll<HTMLElement>('.advisor-figure')].map((el) => ({ b: el.getBoundingClientRect(), in: el.dataset.stage === 'talk' ? 0 : 50 })).filter(({ b }) => b.width > 100)
        .map(({ b, in: by }) => ({ left: b.left - r.left + by, right: b.right - r.left - by, top: b.top - r.top + by, bottom: b.bottom - r.top })));
  };

  // How far a city's whole banner reaches from its tile, never less than `room`: a city the camera brings into view
  // shows its name and meters too. `slack` is room for a report still sliding in. Null where no city stands.
  const bannerRoom = (hex: Hex, zoom: number, room: number, slack = 10) => {
    const shown = frame.current.view, city = shown?.cities.find((c) => hexEq(c.pos, hex));
    if (!shown || !city) return null;
    const banner = bannerReach(city, { ...frame.current, view: shown, modeledCities: standing.current?.modeledCities }, zoom, { cam: { ...cam.current, zoom }, ...size.current });
    // The report slides in 10 px as it opens, and is measured before it settles.
    const reach = (px: number) => Math.max(room, px + slack);
    return { left: reach(banner.left), top: reach(banner.top), right: reach(banner.right), bottom: reach(banner.bottom) };
  };

  // Center on focus requests; a `clear` request (a turn report line) settles on the nearest tile position no panel covers.
  // On the 3D table, switching animations on or off ends a glide under way, and otherwise leaves the view where the player has it.
  const focused = useRef<typeof focus>(null);
  const manuallyFramed = useRef(false), handMoves = useRef(0);
  const takeMap = () => { manuallyFramed.current = true; handMoves.current++; noteMapTaken(); };
  const movedByHand = (zoomTo?: number) => { takeMap(); movedFromWholeMap(zoomTo ?? cam.current.zoom, zoomTo !== undefined); };
  // The shimmer on the city a mission's button leads to: which request it answers, and when it was first drawn.
  const shimmer = useRef({ seq: 0, at: -Infinity });
  // It opens under the player's hands, and a game gone back to an earlier turn locks it again, from wherever they were.
  // Before the focus effect below: loading a turn also asks for its selected unit, and this cancels every camera move that began earlier.
  const empireIsOpen = useEmpireOpen();
  useEffect(() => {
    const c = cam.current, s = useGame.getState(), v = s.views?.[s.seat];
    setOneTier(empireIsOpen && !!c.table);
    dirty.current = true;
    // Loading an earlier turn has already taken the table away. `lifted` still knows where it stood.
    if (empireIsOpen || !(c.table ?? lifted.current)?.empire && !useEmpire.getState().under && !useEmpire.getState().empire) return;
    const { home, zoom } = useWholeMap.getState();
    cameraDriver.cancel();
    zooming.current = null;
    Object.assign(c, home && { x: home.x, y: home.y }, { zoom: Math.max(v ? nearZoom(farZoom(v, size.current, tableBase.current.turn)) * 1.05 : 0, zoom ?? 1) });
    if (c.table) c.table = tableAt(c.zoom, c.table.board); else lifted.current = null;
    forgetWholeMap();
    empireRef.current?.getContext('2d')?.clearRect(0, 0, empireRef.current.width, empireRef.current.height);
    if (canvasRef.current) canvasRef.current.style.opacity = '';
    shareShown(0);
    useEmpire.setState({ under: false });
  }, [empireIsOpen]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    if (!focus || (cam.current.table && focused.current === focus)) return;
    focused.current = focus;
    if (notGone.current === focus) return;
    manuallyFramed.current = false;
    // A second jump while the map still zooms in from the Empire view ends as close as the first would have.
    const goal = empireZoomOn() ? zoomGoal() : undefined, start = startCamera();
    // Out of the Empire view it goes the way the Tactical button does, to this place.
    const risenFrom = start.table?.empire ? { ...start, table: tableAt(closeZoom(), start.table.board) } : null;
    // From the whole map, back to the zoom the player was playing at.
    const zoom = risenFrom ? closeZoom() : useWholeMap.getState().zoom ?? goal ?? start.zoom;
    if (!risenFrom) leaveWholeMap();
    let p = hexToPixel(focus.hex, HEX_SIZE);
    const canvas = canvasRef.current, game = canvas?.closest('.game');
    if ((focus.clear || selection) && canvas && game) {
      const r = canvas.getBoundingClientRect();
      if (r.width && r.height) {
        const origin = { x: r.width / 2, y: r.height / 2 };
        const bounds = { left: 8, top: 8, right: r.width - 8, bottom: r.height - 8 }, obstacles = hudObstacles(canvas, game);
        const roomy = Math.max(selection ? 100 : 48, HEX_SIZE * zoom + 24);
        // In the gap beside a report, give up the extra space around the tile before its banner.
        const tight = HEX_SIZE * zoom + 8;
        const withBanner = (room: number) => {
          const margin = bannerRoom(focus.hex, zoom, room);
          return margin && visibleTilePoint(origin, margin, bounds, obstacles);
        };
        const visible = withBanner(roomy) ?? withBanner(tight)
          ?? visibleTilePoint(origin, roomy, bounds, obstacles)
          ?? visibleTilePoint(origin, tight, bounds, obstacles);
        if (visible) p = panned({ ...risenFrom ?? start, ...p, zoom }, { w: r.width, h: r.height }, origin, visible);
      }
    }
    if (risenFrom) { crossNow.current(false, p); return; }
    const t0 = performance.now();
    // First focus of a game snaps instead of flying across the planet.
    if (still || focus.seq <= 1 || (start.x === 0 && start.y === 0)) {
      jumpTo({ x: p.x, y: p.y, zoom });
      forgetWholeMap();
      return;
    }
    const token = cameraDriver.enterGlide('focus', (tok, setRaf, done) => {
      const step = (t: number) => {
        if (!cameraDriver.is(tok)) return;
        const k = Math.min(1, Math.max(0, t - t0) / 380);
        const e = glideShare(k, !!cam.current.table);
        Object.assign(cam.current, glidePlace(start, { ...p, zoom }, e));
        dirty.current = true;
        if (k < 1) setRaf(requestAnimationFrame(step));
        else { forgetWholeMap(); done(); }
      };
      setRaf(requestAnimationFrame(step));
    }, 400);
    return () => {
      if (cameraDriver.is(token)) focused.current = null;
      cameraDriver.cancelIf(token);
    };
  }, [focus, still]);
  useLandSound();

  const legendary = useRef(false);
  legendary.current = celebration.active?.tier === 'legendary' && !!celebration.active.at;
  // The engagement queue (#2097): the camera glides to each of your fights in turn; Esc or a map click skips (queueCamera.ts).
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!anim || still || !canvas) return;
    return followQueue(anim, {
      canvas,
      cam: cam.current,
      glide: (run) => {
        const token = cameraDriver.enterGlide('queue', (tok, setRaf, done) => {
          run(() => cameraDriver.is(tok), setRaf, done);
        });
        return () => cameraDriver.cancelIf(token);
      },
      redraw: () => { dirty.current = true; },
      clearHover: () => setHover(null),
      moves: () => handMoves.current,
      story: () => legendary.current || useLossesShown.getState().shown && !useGame.getState().reportOpen,
      covers: () => { const game = canvas.closest('.game'); return game ? hudObstacles(canvas, game) : []; },
    });
  }, [anim, still]);

  // Fit entire map in viewport when Observer "Fit world" (F) is triggered.
  useEffect(() => {
    if (!fitWorldSeq) return;
    const v = useGame.getState().views?.[useGame.getState().seat];
    if (!v || !size.current.w || !size.current.h) return;
    const { x, y, zoom } = fitWorldCamera(worldBounds(v), size.current, undefined, cam.current.table);
    takeMap();
    jumpTo({ x, y, zoom });
  }, [fitWorldSeq]);

  // A click can open the left panel over its own unit. Once selection/focus motion settles,
  // reveal the unit and its adjacent destinations; resize follows the same measured HUD bounds.
  useEffect(() => {
    manuallyFramed.current = false;
    if (!selection) {
      // The Empire map goes back to show all the land, unless the player has moved it since. The panel may grow meanwhile and change the
      // zoom (`refit`), so this only takes away what is left of the distance.
      const from = startCamera();
      if (!view || !hasMadeRoom() || from.table?.empire !== 1 || zooming.current) { madeRoom.current = null; return; }
      const off = offHome(view, from), t0 = performance.now();
      const token = cameraDriver.enterGlide('reveal', (tok, setRaf, finish) => {
        const step = (t: number) => {
          if (!cameraDriver.is(tok)) return;
          const k = tableStill() ? 1 : Math.min(1, Math.max(0, t - t0) / 300);
          standOff(view, off, 1 - glideShare(k, true));
          dirty.current = true;
          if (k < 1) { setRaf(requestAnimationFrame(step)); return; }
          madeRoom.current = null;
          finish();
        };
        step(t0);
      });
      return () => cameraDriver.cancelIf(token);
    }
    if (!view) return;
    const at = selection.kind === 'unit' ? view.units.find((u) => u.id === selection.id)?.pos
      : selection.kind === 'camp' ? campHex(view, selection.id)
      : view.cities.find((c) => c.id === (selection.kind === 'air'
        ? view.aircraft?.find((p) => p.id === selection.id)?.city : selection.id))?.pos;
    const canvas = canvasRef.current, game = canvas?.closest<HTMLElement>('.game');
    if (!at || !canvas || !game) return;
    let cancelPending = () => {};
    let glideToken = 0;
    const reveal = () => {
      if (glideToken) cameraDriver.cancelIf(glideToken);
      const r = canvas.getBoundingClientRect(), camera = cam.current;
      if (!r.width || !r.height) return;
      const from = startCamera();
      // On a busy 3D table the focus glide can finish before its last frame is drawn.
      // Starting a reveal from the old picture would throw away the glide.
      if (camera.table && (from.x !== camera.x || from.y !== camera.y)) {
        const generation = cameraDriver.generation;
        cancelPending = onMapCamera(() => {
          cancelPending();
          if (cameraDriver.generation === generation) reveal();
        });
        return;
      }
      const world = hexToPixel(at, HEX_SIZE);
      const origin = worldToScreen(from, r.width, r.height, world.x, world.y);
      const bounds = { left: 8, top: 8, right: r.width - 8, bottom: r.height - 8 };
      // A unit already off screen is one the player panned or jumped away from: a panel opening is no reason to fly back.
      if (origin.x < 0 || origin.y < 0 || origin.x > r.width || origin.y > r.height) return;
      const placed = standing.current;
      const index = tileIndex(at, view.width, view.height);
      const inspecting = selection.kind === 'city' && camera.zoom > MAX_ZOOM &&
        canvas.hasAttribute('data-inspection') && placed?.view === frame.current.view && !!placed?.modeledCities?.has(index);
      const obstacles = hudObstacles(canvas, game);
      const tile = visibleTilePoint(origin, HEX_SIZE * camera.zoom + 12, bounds, obstacles);
      const roomy = Math.max(100, HEX_SIZE * camera.zoom * 2.5);
      // A city: its banner and the tiles around it, or else its banner and its own tile.
      const banner = (room: number) => {
        const margin = selection.kind === 'unit' ? null : bannerRoom(at, camera.zoom, room, 0);
        return margin && visibleTilePoint(origin, margin, bounds, obstacles);
      };
      // Once for the whole search: it asks the renderer for the ground many times.
      const rise = camera.table ? pieceRise(camera, r.width, r.height) : 0;
      const visible = inspecting ? inspectionFrame(origin, HEX_SIZE * camera.zoom, bounds, obstacles, bannerRoom(at, camera.zoom, 0, 0)) ?? tile
        // On the table too, a place with less room round the tile beats one that leaves the city's banner under a panel.
        : camera.table ? firstWithRoom(origin, roomy, HEX_SIZE * camera.zoom + 12, [banner, (room) => visibleTilePoint(origin, { left: room, right: room, bottom: room, top: Math.max(room, rise) }, bounds, obstacles)]) ?? tile
        : banner(roomy) ?? banner(HEX_SIZE * camera.zoom + 12) ?? visibleTilePoint(origin, roomy, bounds, obstacles) ?? tile;
      if (!visible) return;
      // An inspected town is framed anew on each look: less than half a pixel is no reason to move.
      if (inspecting && Math.abs(visible.x - origin.x) + Math.abs(visible.y - origin.y) < .5) return;
      const to = panned(from, { w: r.width, h: r.height }, origin, visible), dx = to.x - from.x, dy = to.y - from.y;
      // Nor is rounding: on the 3D table even a move by nothing comes back a last digit off.
      if ((Math.abs(dx) + Math.abs(dy)) * from.zoom < .001) return;
      if (from.table?.empire === 1 && !zooming.current) {
        const off = offHome(view, from);
        if (Math.hypot(off.x, off.y) < 1) madeRoom.current = handMoves.current;
      }
      // Each frame adds its share of the way, so keys that pan the map meanwhile still count.
      const snap = motionStill(frame.current.reducedMotion, frame.current.combatFx.enabled), t0 = performance.now();
      let done = 0;
      glideToken = cameraDriver.enterGlide('reveal', (tok, setRaf, finish) => {
        const step = (t: number) => {
          if (!cameraDriver.is(tok)) return;
          const k = snap || (camera.table && tableStill()) ? 1 : Math.min(1, Math.max(0, t - t0) / 300), ease = glideShare(k, !!camera.table);
          camera.x += dx * (ease - done);
          camera.y += dy * (ease - done);
          done = ease;
          dirty.current = true;
          if (k < 1) setRaf(requestAnimationFrame(step));
          else finish();
        };
        step(t0);
      });
    };
    const schedule = () => { cancelPending(); cancelPending = cameraDriver.scheduleReveal(420, reveal); };
    // The minimap may change docks when crossing the zoom limit. That
    // layout change must not recenter a wheel gesture or a return to 2D.
    let inspection = canvas.hasAttribute('data-inspection');
    const observer = new ResizeObserver(entries => {
      // The 3D buttons resize the minimap and sometimes the selection dock too.
      // Keep the player's framing across panel changes, but adapt to a new viewport.
      const resized = entries.some(e => e.target === canvas);
      const changed = inspection !== canvas.hasAttribute('data-inspection');
      inspection = canvas.hasAttribute('data-inspection');
      if (changed && !resized) cancelPending();
      else if (resized || !manuallyFramed.current) schedule();
    });
    observer.observe(canvas);
    for (const el of game.querySelectorAll('.left-dock, .unit-panel, .minimap, .map-lenses')) observer.observe(el);
    // Explicit map navigation wins over an outstanding layout nudge.
    const cancel = () => {
      cancelPending();
      if (glideToken) cameraDriver.cancelIf(glideToken);
    };
    // A player already moving the mouse to the next click keeps the map still under the cursor, a glide under way included.
    let aimFrom: Point | null = null;
    const aim = (e: PointerEvent) => {
      aimFrom ??= { x: e.clientX, y: e.clientY };
      if (Math.hypot(e.clientX - aimFrom.x, e.clientY - aimFrom.y) > 8) cancel();
    };
    // The unit panel can open under the pointer and receive every move on the way to the next tile.
    game.addEventListener('pointermove', aim, true);
    canvas.addEventListener('pointerdown', cancel);
    canvas.addEventListener('wheel', cancel);
    canvas.addEventListener('keydown', cancel);
    schedule();
    return () => {
      cancel(); observer.disconnect();
      game.removeEventListener('pointermove', aim, true);
      canvas.removeEventListener('pointerdown', cancel);
      canvas.removeEventListener('wheel', cancel);
      canvas.removeEventListener('keydown', cancel);
    };
  }, [selection?.kind, selection?.id]);

  // Legendary moments keep their tile clear of the banner/report and live controls,
  // including after fonts or viewport sizes change.
  useEffect(() => {
    const moment = celebration.active;
    if (moment?.tier !== 'legendary' || !moment.at) return;
    const at = moment.at, world = hexToPixel(at, HEX_SIZE);
    let navGen = cameraDriver.generation;
    let measureFrame = 0;
    let glideToken = 0;
    const reveal = () => {
      if (cameraDriver.generation !== navGen) return;
      const canvas = canvasRef.current, game = canvas?.closest('.game');
      if (!canvas || !game) return;
      const r = canvas.getBoundingClientRect();
      if (!r.width || !r.height) return;
      const start = startCamera();
      const origin = worldToScreen(start, r.width, r.height, world.x, world.y);
      const bounds = { left: 8, top: 8, right: r.width - 8, bottom: r.height - 8 }, obstacles = hudObstacles(canvas, game);
      const roomy = Math.max(48, HEX_SIZE * start.zoom + 24), withBanner = bannerRoom(at, start.zoom, roomy);
      const visible = (withBanner && visibleTilePoint(origin, withBanner, bounds, obstacles)) ?? visibleTilePoint(origin, roomy, bounds, obstacles);
      if (!visible) return;
      const target = panned(start, { w: r.width, h: r.height }, origin, visible);
      if (Math.abs(target.x - start.x) + Math.abs(target.y - start.y) < .5) return;
      const t0 = performance.now();
      glideToken = cameraDriver.enterGlide('celebration', (tok, setRaf, done) => {
        const step = (t: number) => {
          if (!cameraDriver.is(tok)) return;
          const k = still ? 1 : Math.min(1, (t - t0) / 380);
          const ease = glideShare(k, !!cam.current.table);
          cam.current.x = start.x + (target.x - start.x) * ease;
          cam.current.y = start.y + (target.y - start.y) * ease;
          dirty.current = true;
          if (k < 1) setRaf(requestAnimationFrame(step));
          else done();
        };
        step(t0);
      });
      navGen = cameraDriver.generation;
    };
    const schedule = () => { cancelAnimationFrame(measureFrame); measureFrame = requestAnimationFrame(reveal); };
    const observer = new ResizeObserver(schedule);
    const game = canvasRef.current?.closest('.game');
    for (const el of game?.querySelectorAll('.map-canvas, .moment-lane, .report') ?? []) observer.observe(el);
    schedule();
    return () => {
      observer.disconnect();
      cancelAnimationFrame(measureFrame);
      if (glideToken) cameraDriver.cancelIf(glideToken);
    };
  }, [celebration.active, celebration.holding, focus, still]);

  // Resize.
  useEffect(() => {
    const wrap = wrapRef.current!;
    const canvas = canvasRef.current!;
    let resizeFrame = 0;
    const resize = () => {
      resizeFrame = 0;
      const r = wrap.getBoundingClientRect();
      if (!r.width || !r.height) return;
      const flight = r;
      flightSize.current = { w: flight.width, h: flight.height, x: 0, y: 0 };
      const dpr = Math.min(2, window.devicePixelRatio || 1);
      const sized = size.current.w !== r.width || size.current.h !== r.height, next = { w: r.width, h: r.height, dpr };
      if (sized) refit(() => { size.current = next; }); else size.current = next;
      for (const layer of [canvas, flightRef.current!, ...empireRef.current ? [empireRef.current] : []]) {
        const bounds = layer === canvas ? r : flight;
        const width = Math.round(bounds.width * dpr), height = Math.round(bounds.height * dpr);
        if (layer.width !== width) layer.width = width;
        if (layer.height !== height) layer.height = height;
        if (layer.style.width !== `${bounds.width}px`) layer.style.width = `${bounds.width}px`;
        if (layer.style.height !== `${bounds.height}px`) layer.style.height = `${bounds.height}px`;
      }
      dirty.current = true;
    };
    // Canvas dimensions notify descendant observers. Write them on the next frame,
    // never while the sheet/lens/map ResizeObservers are delivering notifications.
    const ro = new ResizeObserver(() => { if (!resizeFrame) resizeFrame = requestAnimationFrame(resize); });
    resize();
    ro.observe(wrap);
    onIconLoad(() => (dirty.current = true));
    onMapFeatureLoad(() => (dirty.current = true));
    const offCityArt = onCityArtLoad(() => (dirty.current = true));
    const offImprovementArt = onImprovementArtLoad(() => (dirty.current = true));
    const offLandmarkArt = onLandmarkArtLoad(() => (dirty.current = true));
    const offWonderArt = onWonderArtLoad(() => (dirty.current = true));
    const offGroundArt = onGroundArtLoad(() => (dirty.current = true));
    void document.fonts?.ready.then(() => (dirty.current = true));
    // Where a tile is in the viewport, for DOM overlays that point at the map (the advisor's ring).
    setMapProjector((h: Hex) => {
      const canvas = canvasRef.current;
      if (!canvas) return null;
      const rect = canvas.getBoundingClientRect(), p = toScreen(h);
      const camera = visibleCamera(), at = { x: rect.left + p.x, y: rect.top + p.y, radius: HEX_SIZE * camera.zoom };
      if (!camera.table) return at;
      const c = hexToPixel(h, HEX_SIZE), { w, h: high } = size.current;
      return { ...at, corners: Array.from({ length: 6 }, (_, k) => {
        const a = (k * Math.PI) / 3 - Math.PI / 2, q = worldToScreen(camera, w, high, c.x + HEX_SIZE * Math.cos(a), c.y + HEX_SIZE * Math.sin(a));
        return { x: rect.left + q.x, y: rect.top + q.y };
      }) };
    });
    // Debug/testing hook: where a hex is on screen (CSS pixels, relative to the canvas).
    (window as unknown as { legatumMap: unknown }).legatumMap = {
      toScreen,
      /** The hex a click at this point of the canvas acts on. */
      hexAt: (x: number, y: number) => targetAtScreen(x, y),
      /** The 3D table's unit badges as last drawn. */
      get unitBadges() { return unitHits.current; },
      /** The city pins as last drawn. */
      get cityPins() { return pinHits.current; },
      /** While a turn plays back: this seat's view before it, which the board may still show. */
      get playedFrom() { return playedFrom.current; },
      /** Frame timing: { frames, drawMs, maxMs, workMs } since the last reset(). */
      perf,
      /** How often the flat map has repainted its land, and how long the last time took. */
      get terrain() { return terrainStats(); },
      /** The report arrow as last drawn (attacker → target, with its fade), or null. */
      get reportArrow() { return drawnArrow.current; },
      /** The lens tiles as last built (Settle: one per legal site, with its band). */
      get lensTiles() { return frame.current.lensTiles; },
      /** The city banners as last drawn (pass-through overlays): the name plate and the whole cover with meters, in CSS pixels. */
      get banners() { return bannerHits.current.map((b) => ({ city: b.city.id, rect: b.rect, cover: b.cover, parts: b.parts, far: b.far })); },
      /** The cities drawn alarmed (under attack), by id. */
      get siege() { return [...frame.current.siege.keys()]; },
      /** The placement overlay as last built: the lit tiles of a tile-chosen build, or null. */
      get place() { return frame.current.placeOverlay; },
      /** The improvement overlay as last built: improvable tiles, and tiles being improved or holding a placed Wonder site. */
      get improve() { return frame.current.improveOverlay; },
      /** The aircraft overlay as last built: ring radii and labels, the open picker's candidates. */
      /** Planned air orders as last drawn: the strike, recon and rebase lines from each base, and each wing's badge. */
      get airOrders() { const f = frame.current; return { lines: f.pendingLines.filter((l) => l.air).map((l) => ({ from: l.from, to: l.to, air: l.air })), wings: Object.fromEntries(f.wingMarks) }; },
      get air() { const a = frame.current.airOverlay; return a ? { center: a.center, rings: a.rings.map((r) => [r.radius, r.label]), pick: a.pickKind, candidates: a.candidates } : null; },
      /** The zoom at which the Empire map (`empire.ts`) is complete. */
      empireFar: () => empireFar(),
      camera: cam.current,
      /** The last frame shown can trail a drag while the GPU queue is full. */
      get visibleCamera() { const { x, y, zoom } = visibleCamera(); return { x, y, zoom }; },
      redraw: () => (dirty.current = true),
      /** Dev switch for the territory border look (`current`, `a`, `b`, `c`); also `?borders=` in the URL. */
      setBorderVariant: (v: BorderVariant) => { setBorderVariant(v); dirty.current = true; },
    };
    // A look change swaps the map palette: redraw.
    const unregister = registerMapCamera({
      viewport: () => ({ ...visibleCamera(), w: size.current.w, h: size.current.h }),
      pressed: () => gesture.current.contacts.length > 0 || !!leaning.current,
      center: (x, y, smooth, byGame) => {
        if (byGame) manuallyFramed.current = true;
        else movedByHand();
        const from = startCamera();
        if (!smooth || motionStill(frame.current.reducedMotion, frame.current.combatFx.enabled) || Math.hypot(x - from.x, y - from.y) < 1) {
          jumpTo({ x, y });
          return;
        }
        const t0 = performance.now();
        const dur = 200;
        cameraDriver.enterGlide('center', (tok, setRaf, done) => {
          const step = (now: number) => {
            if (!cameraDriver.is(tok)) return;
            const k = cam.current.table && tableStill() ? 1 : Math.min(1, Math.max(0, now - t0) / dur);
            const e = glideShare(k, !!cam.current.table);
            cam.current.x = from.x + (x - from.x) * e;
            cam.current.y = from.y + (y - from.y) * e;
            dirty.current = true;
            if (k < 1) setRaf(requestAnimationFrame(step));
            else done();
          };
          setRaf(requestAnimationFrame(step));
        }, dur + 20);
      },
      wholeMap: () => {
        const canvas = canvasRef.current, game = canvas?.closest('.game'), s = useGame.getState(), v = s.views?.[s.seat];
        if (!canvas || !game || !v || !size.current.w || !size.current.h) return;
        // With the Empire map (`empire.ts`) the button and its key go there and back.
        // A whole map opened before the view did goes back first.
        const { on, home } = useWholeMap.getState(), share = cam.current.table?.empire ?? 0;
        if (empireZoomOn() && cam.current.table && !(on && !share)) { crossNow.current(!on && share < 0.5); return; }
        const from = startCamera();
        takeMap();
        const back = on ? home : null;
        let to = back;
        if (back) useWholeMap.setState({ on: false });
        else {
          const bounds = exploredBounds(v, isReadOnlyObserver(s));
          const area = clearArea(size.current, hudObstacles(canvas, game), { w: bounds.maxX - bounds.minX, h: bounds.maxY - bounds.minY });
          const { x, y, zoom } = fitWorldCamera(bounds, size.current, 8, from.table, area);
          to = { x, y, zoom };
          wholeMapShown({ x: from.x, y: from.y, zoom: from.zoom }, zoom);
        }
        const end = to!, t0 = performance.now(), dur = 380;
        const arrived = () => { if (back) forgetWholeMap(); };
        if (motionStill(frame.current.reducedMotion, frame.current.combatFx.enabled)) {
          jumpTo(end);
          arrived();
          return;
        }
        cameraDriver.enterGlide('whole', (tok, setRaf, done) => {
          const step = (now: number) => {
            if (!cameraDriver.is(tok)) return;
            const k = Math.min(1, Math.max(0, now - t0) / dur);
            Object.assign(cam.current, glidePlace(from, end, glideShare(k, !!cam.current.table)));
            dirty.current = true;
            if (k < 1) setRaf(requestAnimationFrame(step));
            else { arrived(); done(); }
          };
          setRaf(requestAnimationFrame(step));
        }, dur + 20);
      },
    });
    return () => {
      forgetWholeMap();
      cameraDriver.cancel();
      setMapProjector(null);
      unregister();
      offCityArt();
      offImprovementArt();
      offLandmarkArt();
      offWonderArt();
      offGroundArt();
      ro.disconnect();
      cancelAnimationFrame(resizeFrame);
    };
  }, []);

  // Compass: keep clear of panels and of the labels and city banners drawn in the current frame.
  // Panel rects are updated when panels mount, resize, or toggle rather than polled on an interval.
  const placeCompass = () => {
    const el = compassRef.current;
    const bounds = navigation.current;
    if (!el || !bounds) return;
    const { x, y, covered } = compassPlace(bounds, visibleCamera(), size.current.w, size.current.h, [...panels.current, ...labels.current, ...banners.current]);
    const rose = visibleCamera().table && !compassCovered(x, y, panels.current) ? { x: x - COMPASS_R, y: y - COMPASS_R, w: 2 * COMPASS_R, h: 2 * COMPASS_R } : undefined, was = compassFace.current;
    if (rose?.x !== was?.x || rose?.y !== was?.y) {
      compassFace.current = rose;
      if (rose) dirty.current = true;
    }
    const north = `${-(visibleCamera().table?.turn ?? 0)}deg`;
    if (el.style.getPropertyValue('--north') !== north) el.style.setProperty('--north', north);
    el.classList.toggle('on-table', !!visibleCamera().table);
    const transform = `translate(${Math.round(x)}px, ${Math.round(y)}px)`;
    if (el.style.transform !== transform) el.style.transform = transform;
    if (el.classList.contains('covered') !== covered) el.classList.toggle('covered', covered);
  };
  useEffect(() => {
    const wrap = wrapRef.current;
    if (!wrap) return;
    // The seat bar by its two groups, as in `hudObstacles`. The open legend hangs outside the lens bar's own box.
    const selector = '.game .panel:not(.seatbar), .game .seatbar > *, .game .vp, .game .empire-panel, .game .report, .map-lenses, .lens-legend, .advisor-card, .topbar, .d-chrome, .conn-banner';
    const sample = () => {
      const o = wrap.getBoundingClientRect();
      const elements = [...document.querySelectorAll(selector)];
      // A folded legend is still on the page, with no size.
      panels.current = elements.map((e) => e.getBoundingClientRect()).filter((r) => r.width && r.height)
        .map((r) => ({ x: r.left - o.left, y: r.top - o.top, w: r.width, h: r.height }));
      // Measure the visible panels for map notices. The sidebar itself is mostly clear map.
      const faces = '.topbar, .report, .moment-lane, .advisor-card, .d-chrome, .minimap, .map-lenses, .leader-ribbon, .sidebar-scroll > *, .hud-bottom-right > *, .left-dock > *';
      panelFaces.current = [...document.querySelectorAll(faces)].map((e) => e.getBoundingClientRect()).filter((r) => r.width && r.height)
        // Above the bar along the top there is no screen: a notice is no better off there than under it.
        .map((r) => ({ x: r.left - o.left, y: r.top - o.top, w: r.width, h: r.height }))
        .map((r) => r.y > 0 ? r : { ...r, y: r.y - 200, h: r.h + 200 });
      if (cam.current.table || frame.current.airOverlay?.rings.length || frame.current.lensTiles?.some((t) => t.rank)) dirty.current = true;
      // The "Starting the 3D map" sign stands in a row of its own under the top bar.
      const middle = `${Math.round(clearMiddle(panelFaces.current, o.width, 72, 106, 176))}px`;
      if (wrap.style.getPropertyValue('--sign') !== middle) wrap.style.setProperty('--sign', middle);
      placeCompass();
    };
    return observeHudLayout(wrap, selector, sample);
  }, []); // placeCompass reads refs only

  // Draw loop.
  useEffect(() => {
    const canvas = canvasRef.current!;
    const ctx = canvas.getContext('2d')!;
    let raf = 0;
    let lastPulse = 0;
    let lastFonts = -1;
    let reported = '';
    let lastCam: Camera = { x: NaN, y: NaN, zoom: NaN };
    // When the view last moved, for labels on the 3D table: they take their best places once it rests.
    let movedAt = -Infinity;
    let labelsWait = false;
    let settled: ReturnType<typeof setTimeout> | undefined, sharpen: ReturnType<typeof setTimeout> | undefined;
    let hadFullMotion = false;
    let lastIdle = -Infinity;
    // The selection ring as the last frame drew it, and the clock of the last frame that drew more than the ring.
    let lastRing: SelectionRing | null = null;
    // The selection the last frame drew, and when it changed (its burst plays from then).
    let lastSel = '';
    let selAt = -Infinity;
    // Where the last frame drew active order-confirmation ripples and fog-reveal veils, so clipped frames erase them cleanly.
    let lastConfirmBoxes: Rect[] = [];
    let lastFogBoxes: Rect[] = [];
    // The smoke and siege-ring boxes the last full frame drew: what an ambient-only frame repaints.
    let lastAmbient: Rect[] = [];
    // Where the last frame drew the hover mark and the route preview.
    let lastHoverBoxes: Rect[] = [];
    let lastBannerCovers: Rect[] = [];
    let lastFullT = 0;
    let flightDrawn = false;
    let empireDrawn = false;
    // Whether the last drawn frame had anything for idle life to move (water glints) in view.
    let idleInView = true;
    const movedSince = (c: Camera) => c.x !== lastCam.x || c.y !== lastCam.y || c.zoom !== lastCam.zoom || c.table !== lastCam.table;
    const loop = (t: number) => {
      raf = requestAnimationFrame(loop);
      if (filmUpRef.current || (typeof document !== 'undefined' && document.hidden)) return;
      const f = frame.current;
      if (!f.view) return;
      frameAt.current = t;
      turnTable.current?.step(t);
      // Before the step: a new way starts from the last frame shown, and this frame must still move.
      if (empireZoomOn()) { refitLand(); settleEmpire(t); }
      zoomTable(t);
      if (empireZoomOn()) { relean(); zoomOnItsWay(!!cam.current.table && (!!zooming.current || t - zoomedAt.current.at < 2 * SETTLE_AFTER_MS), pointerMoved.current > t - 100); }
      const animT = f.anim ? observerAnimElapsedMs(f.anim, t) : -1;
      // Combat playback (combatFx.ts) replaces the plain glide while it runs: it moves units round by round after the volley.
      const still = motionStill(f.reducedMotion, f.combatFx.enabled);
      const selKey = f.selection ? `${f.selection.kind}:${f.selection.id}` : '';
      if (selKey !== lastSel) { lastSel = selKey; selAt = selKey ? t : -Infinity; }
      const selectBurstMs = !still && t - selAt < SELECT_BURST_MS ? t - selAt : null;
      const confirmBuf = confirmState.current.active;
      if (still) {
        if (confirmBuf.length) confirmBuf.length = 0;
      } else if (confirmBuf.length) {
        for (const c of confirmBuf) if (c.at < 0) c.at = t;
        confirmState.current.active = confirmBuf.filter((c) => t - c.at < ORDER_CONFIRM_MS);
      }
      const activeConfirms = confirmState.current.active;
      const orderConfirmLive = !still && activeConfirms.length > 0;
      const confirmClean = lastConfirmBoxes.length > 0 && !orderConfirmLive;
      const fogBuf = fogRevealsRef.current;
      if (still) {
        if (fogBuf.length) fogBuf.length = 0;
      } else if (fogBuf.length) {
        for (const r of fogBuf) if (r.at < 0) r.at = t;
        fogRevealsRef.current = fogBuf.filter((r) => t - r.at < FOG_REVEAL_MS);
      }
      const activeFogs = fogRevealsRef.current;
      const fogRevealLive = !still && !cam.current.table && activeFogs.length > 0;
      const fogRevealClean = lastFogBoxes.length > 0 && !fogRevealLive;
      const plan = !still ? f.anim?.plan ?? null : null;
      const fxT = plan && f.anim ? animT : -1;
      const fxRunning = !!plan && fxLive(plan, fxT);
      // Map animations Off is the reduced-motion map: units step straight to where they ended.
      // Payoff moments (momentFx.ts) on the same speed-scaled clock as the combat playback.
      const onTable = !!cam.current.table;
      // Both maps show the board as far as the turn has played. Orders given meanwhile, or a new view of the same turn
      // (a teammate's diplomacy online), don't end it; another turn, seat or watcher's view does.
      const staged = f.anim?.board, ends = staged?.after;
      // A skip brings what waited for the fights forward.
      const turnT = animT + (f.anim?.plan?.queue?.jump ?? 0);
      const played = !still && staged && ends!.turn === f.view.turn && ends!.me === f.view.me && !ends!.observer === !f.view.observer && turnT < staged.total ? staged : null;
      const mplan = !still ? f.anim?.moments ?? null : null;
      const mT = mplan && f.anim ? turnT : -1;
      const momentsRunning = !!mplan && momentsLive(mplan, mT);
      const glideRunning = !plan && !still && !!f.anim && (f.anim.paths.size > 0 || !!f.anim.edge) && animT < f.anim.duration + 50;
      const animating = fxRunning || momentsRunning || glideRunning || !!played;
      // On the 3D table only a selected piece's badge breathes: the mark on the page lies still.
      // The Empire map at rest lies on a canvas of its own, and covers all of the 3D picture's marks. What breathes on it needs no new 3D picture.
      const onEmpire = onTable && empireDrawn && cam.current.table!.empire === 1;
      const pulse = !still && !!f.selection && (!onTable || !!lastRing || onEmpire && f.selection.kind === 'unit') && t - lastPulse > 33;
      const cueList = onTable ? f.cues?.table : f.cues?.list;
      const cueDelay = plan ? (hex: Hex, blow: MapCue['blow']) => cueShownAt(plan, hex, blow) : undefined;
      const cueSpan = CUE_HOLD_MS + CUE_FADE_MS + 100 + (plan ? Math.max(0, ...plan.cueDelay.values(), ...(plan.answers ?? []).map((a) => a.t)) : 0);
      // When combat playback is active, evaluate battle cues on the same rate-scaled clock as `plan.cueDelay`
      // so damage/destroyed tags pop in on impact even at 2×/4× speed or across mid-combat speed changes.
      const cueElapsed = f.cues ? (plan && f.anim ? animT : t - f.cues.start) : 0;
      const cueLive = !!f.cues && cueElapsed < cueSpan;
      const arrowLive = !!f.arrow && t - f.arrow.start < ARROW_HOLD_MS + ARROW_FADE_MS + 100;
      // A captured city's celebration waits for the capture in the playback (the taker's unit arriving), not before it.
      // A founded city's or a finished building's celebration waits for its moment on the map too.
      const at = f.celebration.active?.at;
      const capT = at && f.anim ? (plan ? captureTime(plan, at) : null) ?? (mplan ? momentTime(mplan, at) : null) : null;
      // On the playback clock (speed-scaled).
      const celebStarted = capT != null && f.anim
        ? Math.max(f.celebration.started, t + (capT - animT) / Math.max(0.25, f.anim.rate ?? 1))
        : f.celebration.started;
      // A teammate's ping pulses the first time this viewer sees it (and always draws once, still); no ping, no work.
      let pingLive = false;
      const pingMarks: PingMark[] = f.pings.length ? [] : NO_PINGS;
      if (!f.pings.length && pingSeen.current.size) pingSeen.current.clear();
      for (const p of f.pings) {
        const key = `${f.seat}:${p.seq}`;
        if (!pingSeen.current.has(key)) pingSeen.current.set(key, t);
        const age = still ? PING_PULSE_MS : t - pingSeen.current.get(key)!;
        if (age < PING_PULSE_MS) pingLive = true;
        pingMarks.push({ hex: p.hex, color: mapPlayerColor(p.from), age, own: p.from === f.view.me });
      }
      // A newly named veteran's ribbon: closed until first drawn, then it opens over UNFURL_MS (none with motion off).
      if (still && (ribbonWait.current.size || ribbonStart.current.size)) { ribbonWait.current.clear(); ribbonStart.current.clear(); }
      let ribbonLive = false;
      let ribbonUnfurl: Map<number, number> | undefined;
      if (ribbonWait.current.size || ribbonStart.current.size) {
        ribbonUnfurl = new Map();
        for (const id of ribbonWait.current) ribbonUnfurl.set(id, 0);
        for (const [id, at] of ribbonStart.current) {
          if (t - at >= UNFURL_MS) { ribbonStart.current.delete(id); continue; }
          ribbonLive = true;
          ribbonUnfurl.set(id, unfurlAt(t - at));
        }
      }
      const shimmerSeq = f.focus?.shimmer ? f.focus.seq : 0;
      if (shimmerSeq !== shimmer.current.seq) shimmer.current = { seq: shimmerSeq, at: shimmerSeq ? t : -Infinity };
      const shimmerMs = t - shimmer.current.at, shimmerLive = shimmerMs < CITY_SHIMMER_MS;
      const celebrating = !still && !!f.celebration.active && t - celebStarted < EFFECT_MS + 50;
      // One full unclipped frame after any full-frame animation/effect ends so movement reach
      // (suppressed while unitPos.size > 0) and cleared overlays repaint across the whole map.
      const fullMotion = animating || celebrating || cueLive || arrowLive || pingLive || ribbonLive || shimmerLive;
      const motionEnding = fullMotionEnding(hadFullMotion, fullMotion);
      hadFullMotion = fullMotion;
      const siegePulse = !still && f.siege.size > 0 && t - lastPulse > 33;
      // Idle life (idleLife.ts) redraws the map a few times a second, never every frame, with map animations on.
      const idleLife = !still;
      const modelRate = onTable ? cam.current.table!.board.ambient : 0;
      const tableIdle = onTable && (idleInView || modelRate > 0);
      const idleRate = Math.max(idleInView ? IDLE_FPS : 0, modelRate);
      const idleTick = idleLife && idleRate > 0 && t - lastIdle > 1000 / idleRate;
      if (idleTick) lastIdle = t;
      const camChanged = !Number.isNaN(lastCam.x) && movedSince(cam.current);
      if (onTable && camChanged) movedAt = t;
      const viewMoves = onTable && t - movedAt < VIEW_RESTS_MS;
      if (labelsWait && !viewMoves) dirty.current = true;
      const hoverMoved = hoverDirty.current && !dirty.current;
      if (!dirty.current && !hoverMoved && !fullMotion && !motionEnding && !pulse && !orderConfirmLive && !confirmClean && !fogRevealLive && !fogRevealClean && !siegePulse && !idleTick) {
        return;
      }
      if (pulse || siegePulse) lastPulse = t;
      // Nothing but the ambient motion wants a frame (the selection pulse, a siege ring breathing, a damaged city's
      // smoke, idle life): repaint just their boxes, with the rest of the map's clock held. A full redraw of a crowded
      // late-game map 20 to 30 times a second only for these kept the main thread busy and made hover and clicks lag.
      // The pointer reaching a new tile is the same kind of frame: the old and new hover marks and routes are a few boxes.
      // WebGPU discards the presented texture. Only a fresh draw in this
      // same animation callback can be composited into an observer video.
      const recording3d = !!surface.current && canvas.hasAttribute('data-map-recording');
      // Water and visible solid pieces share one slow tick. A clipped repaint leaves the GPU picture alone.
      const surfaceTick = idleTick && tableIdle;
      const selectedAir = f.selection?.kind === 'air' ? f.selection.id : null;
      const tableFullOverlay = onTable && (hoverMoved || orderConfirmLive || confirmClean);
      const boardReady = !onTable ? !standing.current || standing.current.view === f.view
        : standing.current !== null && standing.current.view === f.view && !camChanged;
      const overlayOnly = boardReady && !recording3d && !surfaceTick
        && (pulse || siegePulse || idleTick || hoverMoved || orderConfirmLive || confirmClean || fogRevealLive || fogRevealClean)
        && !dirty.current && !fullMotion && !motionEnding
        && (!pulse || !!lastRing || tableFullOverlay || onEmpire)
        && (!siegePulse || lastAmbient.length > 0 || tableFullOverlay || onEmpire);
      // On the leaned 3D table, hover marks, routes and order-confirm ripples have no flat 2D clip box:
      // repaint the whole 2D overlay canvas over the unchanged 3D WebGPU picture without clipping or submitting 3D.
      const pulseOnly = overlayOnly && !tableFullOverlay && !onEmpire;
      const drawT = overlayOnly ? lastFullT : t;
      if (!overlayOnly) lastFullT = t;
      const confirmNow = orderConfirmLive ? orderConfirmClipBoxes(activeConfirms, cam.current, size.current.w, size.current.h) : [];
      const fogNow = fogRevealLive ? fogRevealClipBoxes(activeFogs, cam.current, size.current.w, size.current.h) : [];
      const hoverNow = hoverClipBoxes({ view: f.view, cam: cam.current, width: size.current.w, height: size.current.h, hover: f.hover?.hex ?? null,
        path: f.pathInfo?.steps ?? null, pathRisk: f.pathInfo?.risk?.hex ?? null, pathUnreachable: f.pathInfo?.unreachable ?? null,
        selectedUnit: f.selection?.kind === 'unit' ? f.selection.id : null, pendingMarks: f.pendingMarks });
      // Hovering/unhovering a unit behind a city banner changes the whole banner's opacity: repaint any touched banner in full.
      const hoverBanners = hoverMoved ? lastBannerCovers
        .filter((b) => [...lastHoverBoxes, ...hoverNow].some((h) => h.x < b.x + b.w && h.x + h.w > b.x && h.y < b.y + b.h && h.y + h.h > b.y))
        .map((b) => ({ x: b.x - 16, y: b.y - 16, w: b.w + 32, h: b.h + 32 })) : [];
      const clipBoxes = pulseOnly ? ambientClipRects(lastRing, [...lastAmbient, ...(orderConfirmLive || confirmClean ? [...lastConfirmBoxes, ...confirmNow] : []), ...(fogRevealLive || fogRevealClean ? [...lastFogBoxes, ...fogNow] : []), ...(hoverMoved ? [...lastHoverBoxes, ...hoverNow, ...hoverBanners] : [])], size.current.dpr) : [];
      lastConfirmBoxes = confirmNow;
      lastFogBoxes = fogNow;
      lastHoverBoxes = hoverNow;
      hoverDirty.current = false;
      dirty.current = false;
      if (navigation.current) clampCamera(cam.current, navigation.current, size.current);
      let unitPos = new Map<number, { x: number; y: number }>();
      let unitShift: Map<number, { x: number; y: number }> | undefined;
      let ghosts: FxGhost[] | undefined;
      let walks: Map<number, Walk> | undefined;
      // Units at the edge of sight. What one seat saw is never drawn in another's view.
      const crossed = still || !animating ? undefined : plan ? fxRunning ? edgeOfPlan(plan) : undefined : f.anim?.edge;
      const edge = crossed?.seat === f.view.me && crossed.turn === f.view.turn ? crossed : undefined;
      if (plan && fxRunning) {
        const u = fxUnits(plan, fxT);
        unitPos = u.pos; unitShift = u.shift; ghosts = u.ghosts;
      } else if (!plan && f.anim && animating) {
        const { stepMs } = f.anim, duration = f.anim.pathsMs ?? f.anim.duration;
        // Each unit's way, when it began it, and how long it has for it.
        const ways = [...[...f.anim.paths].map(([id, path]) => ({ id, path, t0: 0, ms: duration })), ...[...edge?.units ?? []].map(([id, { steps }]) => { const s = stepNow(steps, animT); return { id, path: s.hexes!, t0: s.t0, ms: s.t1 - s.t0 }; })];
        if (surface.current) walks = new Map();
        for (const { id, path, t0, ms } of ways) {
          if (path.length < 2) {
            // Where the turn leaves it, it has its own place beside others.
            if (path !== edge?.units.get(id)?.steps.at(-1)?.hexes) unitPos.set(id, hexToPixel(path[0], HEX_SIZE));
            continue;
          }
          const { k, e } = plainGlide(path.length - 1, animT - t0, ms, stepMs);
          const {index: i, fraction: fr} = glideSegment(path.length, e);
          const a = hexToPixel(path[i], HEX_SIZE);
          const b = hexToPixel(path[i + 1], HEX_SIZE);
          unitPos.set(id, { x: a.x + (b.x - a.x) * fr, y: a.y + (b.y - a.y) * fr });
          walks?.set(id, { path, share: e, elapsed: k });
        }
      }
      const edgeUnits = edge && edgeNow(edge, f.view, animT);
      const gift = f.celebration.active;
      if (!still && gift?.at && gift.scout) {
        const k = Math.min(1, Math.max(0, (t - celebStarted) / FLIGHT_MS));
        const e = 1 - Math.pow(1 - k, 3);
        const a = hexToPixel(gift.at, HEX_SIZE), b = hexToPixel(gift.scout.to, HEX_SIZE);
        unitPos.set(gift.scout.unit, { x: a.x + (b.x - a.x) * e, y: a.y + (b.y - a.y) * e });
        if (surface.current) (walks ??= new Map()).set(gift.scout.unit, { path: [gift.at, gift.scout.to], share: e, elapsed: k });
      }
      if (overlayOnly && onTable) perf.overlayOnlyFrames++;
      if (pulseOnly) {
        perf.partialFrames++;
        ctx.save();
        ctx.setTransform(1, 0, 0, 1, 0, 0);
        ctx.beginPath();
        for (const box of clipBoxes) ctx.rect(box.x, box.y, box.w, box.h);
        ctx.clip();
      }
      const input: RenderInput = {
        hostBusy: !!surface.current && useGame.getState().busy !== null,
        view: played ? f.withOrders(played.at(turnT)) : f.view,
        events: f.report?.events[f.seat],
        settled: f.view,
        cam: cam.current,
        viewMoves,
        width: size.current.w,
        height: size.current.h,
        dpr: size.current.dpr,
        time: still ? 0 : drawT,
        pulseTime: still ? 0 : t,
        selectBurstMs,
        orderConfirms: orderConfirmLive ? activeConfirms.map((c) => ({ hex: c.hex, attack: c.attack, ms: t - c.at })) : undefined,
        fogReveals: fogRevealLive ? activeFogs.map((r) => ({ hex: r.hex, ms: t - r.at })) : undefined,
        hover: f.hover?.hex ?? null,
        hoverSelect: f.hoverSelect,
        pingArmed: f.pingArmed,
        lens: f.lens,
        lensTiles: f.lensTiles,
        overlays: f.overlays,
        yieldTiles: f.yieldTiles,
        lensAvoid: panels.current,
        panelFaces: panelFaces.current,
        compass: compassFace.current,
        selectedUnit: f.selection?.kind === 'unit' ? f.selection.id : null,
        selectedAir,
        selectedCity: f.selection?.kind === 'city' ? f.selection.id : null,
        path: f.pathInfo?.steps ?? null,
        pathAttack: f.pathAttack,
        pathConfirm: f.anchoringPreview,
        pathDoomed: f.pathDoomed,
        pathUnreachable: f.pathInfo?.unreachable ?? null,
        pathRisk: f.pathInfo?.risk?.hex ?? null,
        pendingLines: f.pendingLines,
        pendingMarks: f.pendingMarks,
        wingMarks: f.wingMarks,
        doomedUnits: f.doomedUnits,
        watching: f.readOnly,
        routeStops: f.stops,
        cityBuilds: f.cityBuilds,
        cityPlans: f.cityPlans,
        tombOrder: f.tombOrder,
        cues: cueList && (!onTable || cueLive || fxRunning) ? cuesAt(plan?.intercepts?.length ? cueList.filter((c) => !c.air) : cueList, cueElapsed, still, cueDelay, plan ? (hex) => cueLeave(plan, hex) : undefined) : [],
        pings: pingMarks,
        shimmer: shimmerLive ? { hex: f.focus!.hex, look: cityShimmer(shimmerMs, still) } : null,
        cityPins: f.cityPins,
        ribbonUnfurl,
        reportArrow: (drawnArrow.current = f.arrow ? arrowAt(f.arrow, t - f.arrow.start) : null),
        celebration: !still && f.celebration.active && t >= celebStarted ? { moment: f.celebration.active, elapsed: t - celebStarted, reduced: still, targets: celebrationTargets.current } : undefined,
        rangedTiles: f.rangedTiles,
        reachFrom: f.reachFrom,
        goalPreview: f.goalPreview,
        territory: f.territoryOverlay,
        tileBuys: f.tileBuys,
        improve: f.improveOverlay,
        place: f.placeOverlay,
        air: f.airOverlay,
        unitPos,
        unitShift,
        walks,
        ghosts,
        edge, edgeUnits,
        idle: idleLife,
        fx: plan && fxRunning ? { plan, t: fxT } : null,
        ended: plan && fxT >= plan.total ? plan : null,
        moments: mplan && momentsRunning ? { plan: mplan, t: mT, hold: holdAt(mplan, mT) } : null,
        seatColor: mapPlayerColor(f.view?.me),
        siege: f.siege,
        reducedMotion: still,
      };
      playedFrom.current = played?.before;
      // An overlay-only frame only repaints the 2D overlay canvas. Surface lifecycle changes,
      // camera moves, and marks-page updates always submit a 3D frame.
      const wasLoad = surfaceLoadDirty.current;
      const wasHover = surfaceHoverDirty.current;
      surfaceLoadDirty.current = false;
      surfaceHoverDirty.current = false;
      let underlay: boolean | 'defer';
      if (overlayOnly) {
        underlay = canvas.dataset.mapMode === '3d';
      } else if (surface.current) {
        const reason = classifySurfaceReason({
          load: wasLoad || !standing.current,
          turn: !!standing.current && standing.current.view !== f.view,
          camera: camChanged || viewMoves,
          anim: fullMotion || motionEnding,
          hover: wasHover,
          idle: surfaceTick,
        });
        underlay = surface.current(input);
        if (underlay === 'defer') {
          perf.surfaceDeferred++;
          if (wasLoad) surfaceLoadDirty.current = true;
          if (wasHover) surfaceHoverDirty.current = true;
        } else if (underlay) {
          perf.surfaceFrames++;
          perf.surfaceReasons[reason]++;
        }
      } else {
        underlay = false;
      }
      if (underlay === 'defer') {
        // No clip or pixels have changed on a deferred full frame. Redraw
        // both layers at the latest camera and playback time on the next tick.
        dirty.current = true;
        return;
      }
      if (!overlayOnly) {
        standing.current = underlay ? { view: input.view, ...standsOf(input) } : null;
      } else if (underlay) Object.assign(input, standing.current);
      // Only a presented frame counts when checking whether the shot crossed impact between frames.
      if (underlay && input.fx && lastTableFx.current?.plan === input.fx.plan) input.fx.previousT = lastTableFx.current.t;
      lastTableFx.current = underlay ? input.fx : null;
      const share = underlay ? input.cam.table?.empire ?? 0 : 0;
      input.empire = share > 0;
      // The page's marks of the 3D map fade first. Once they are gone, nothing draws them.
      const drawn = share >= STAGES.marks[1] ? { ...NOTHING_DRAWN } : draw(ctx, input);
      if (empireZoomOn()) {
        const own = empireRef.current?.getContext('2d');
        if (own && (share > 0 || empireDrawn)) {
          const began = performance.now(), hits = drawEmpire(own, input, share, empireFar(), drawn.bannerHits);
          perf.empireMs = performance.now() - began;
          if (planWaits()) dirty.current = true;
          if (share > 0) drawn.unitHits = hits;
        }
        empireDrawn = share > 0;
        const clear = String(1 - stage(share, ...STAGES.marks));
        if (canvas.style.opacity !== clear) canvas.style.opacity = clear;
        shareShown(share);
      }
      const { labelRects, bannerRects, bannerHits: hits, liftedHits: lifted, unitHits: badges, pinHits: seenPins, idle: idleSeen, ring, ambient, ribbonIds, landRough, landPainted } = drawn;
      if (!overlayOnly) {
        if (!underlay) retired3d.current = false;
        const inspecting = underlay && cam.current.zoom > MAX_ZOOM;
        if (inspecting !== ((presented.current?.zoom ?? 0) > MAX_ZOOM)) canvas.toggleAttribute('data-inspection', inspecting);
        presented.current = underlay ? { ...cam.current } : null;
        jumped.current = null;
      }
      // Tell the minimap where the map looks, only when that changed.
      const where = `${cam.current.x},${cam.current.y},${cam.current.zoom},${cam.current.table?.lean},${cam.current.table?.turn},${size.current.w},${size.current.h}`;
      if (where !== reported) { reported = where; notifyMapCamera(); }
      if (underlay && recording3d) recordingGround.current?.();
      if (pulseOnly) ctx.restore();
      // A waiting ribbon drawn (closed) this frame starts opening now; the next frame picks it up.
      if (ribbonWait.current.size) for (const id of ribbonIds) if (ribbonWait.current.delete(id)) { ribbonStart.current.set(id, t); dirty.current = true; }
      lastRing = ring ?? null;
      // A new route is a new box for the pulse frames to repaint.
      if (!pulseOnly || hoverMoved) lastAmbient = ambient;
      if (!pulseOnly) lastBannerCovers = bannerRects ?? [];
      const flightCtx = flightRef.current?.getContext('2d');
      const flightLive = !!f.celebration.active?.at && t >= celebStarted;
      if (flightCtx && (flightLive || flightDrawn)) {
        flightDrawn = flightLive;
        const { w, h, dpr } = size.current;
        const flight = flightSize.current;
        flightCtx.setTransform(dpr, 0, 0, dpr, 0, 0); flightCtx.clearRect(0, 0, flight.w, flight.h);
        if (f.celebration.active?.at && t >= celebStarted) {
          const from = hexToPixel(f.celebration.active.at, HEX_SIZE);
          const at = worldToScreen(cam.current, w, h, from.x, from.y), origin = { x: at.x + flight.x, y: at.y + flight.y };
          const bounds = canvas.getBoundingClientRect(), race = raceRect.current;
          const momentCard = document.querySelector('.moment-card:not(.unlock)')?.getBoundingClientRect();
          const targets = Object.fromEntries(Object.entries(celebrationTargets.current).map(([key, point]) => [key, { x: point.x + flight.x, y: point.y + flight.y }]));
          drawCounterFlights(flightCtx, { moment: f.celebration.active, elapsed: t - celebStarted,
            reduced: still, targets }, origin, flight.w, flight.h,
            race ? { x: race.x - bounds.x + flight.x, y: race.y - bounds.y + flight.y, width: race.width, height: race.height } : null,
            momentCard ? { x: momentCard.x - bounds.x + flight.x, y: momentCard.y - bounds.y + flight.y, width: momentCard.width, height: momentCard.height } : null,
            '#b68c25', '#fff6da', 'sans-serif');
        }
      }
      // The flat land was stretched to a new zoom: once the zoom rests, paint it sharp.
      if (!pulseOnly) {
        clearTimeout(sharpen);
        if (landRough) sharpen = setTimeout(() => { dirty.current = true; }, ZOOM_REST_MS + 20);
      } else if (landPainted) dirty.current = true; // Painted afresh, but shown only inside this frame's clip.
      labels.current = labelRects;
      idleInView = idleSeen;
      banners.current = bannerRects ?? [];
      bannerHits.current = hits ?? [];
      liftedHits.current = lifted ?? [];
      unitHits.current = badges ?? [];
      pinHits.current = seenPins ?? [];
      const c = cam.current;
      const camMoved = movedSince(c);
      labelsWait = viewMoves;
      if (!pulseOnly || camMoved) placeCompass();
      if (camMoved) {
        lastCam = { ...c };
        placeInspector.current?.();
        // Once the camera rests, the hover card, route preview and hover mark follow what is now under a still mouse.
        clearTimeout(settled);
        settled = setTimeout(() => setHover((h) => h && { hex: hoverAtScreen(mouseAt.current.x, mouseAt.current.y) }), 120);
      }
      // Fonts arriving: keep drawing.
      if (fontEpoch() !== lastFonts) dirty.current = true;
      lastFonts = fontEpoch();
    };
    // Do not call preventDefault() on Canvas 2D `contextlost`: canceling it disables automatic restoration.
    const onContextRestored = () => {
      repaintLand();
      dirty.current = true;
    };
    const onVisibilityChange = () => {
      if (document.hidden) return;
      repaintLand();
      dirty.current = true;
    };
    canvas.addEventListener('contextrestored', onContextRestored);
    document.addEventListener('visibilitychange', onVisibilityChange);
    raf = requestAnimationFrame(loop);
    paintNow.current = () => {
      cancelAnimationFrame(raf);
      loop(performance.now());
    };
    return () => {
      paintNow.current = null;
      cancelAnimationFrame(raf);
      clearTimeout(settled); clearTimeout(sharpen);
      canvas.removeEventListener('contextrestored', onContextRestored);
      document.removeEventListener('visibilitychange', onVisibilityChange);
    };
  }, []);

  // Keyboard panning. `endCoast` stops what the 3D table still runs once no key is held.
  const endCoast = useRef(() => {});
  useEffect(() => {
    // The keys that are down now. A press that is over waits in `past` until the 3D table has counted it.
    const held = new Map<string, Pull>();
    let past: Pull[] = [];
    // Pressed since the last step: a short press may come and go before any frame is drawn.
    const fresh = new Set<string>();
    let keyToken = 0;
    // On the 3D table the view starts and stops softly under the keys. `counted`: until when they have moved it.
    let drift: Drifting | null = null, counted = 0;
    // How far they have moved the ground on the screen since the frame the player sees.
    let ahead: Point = { x: 0, y: 0 };
    const unseen = () => { const shown = visibleCamera(); return shown.x !== cam.current.x || shown.y !== cam.current.y; };
    const eased = () => !!cam.current.table && !tableStill();
    const clearKeys = () => {
      held.clear();
      past = [];
      fresh.clear();
      keyToken = 0;
      drift = null;
      ahead = { x: 0, y: 0 };
    };
    const stop = () => {
      const tok = keyToken;
      clearKeys();
      if (tok) cameraDriver.cancelIf(tok);
    };
    endCoast.current = () => { if (!held.size) stop(); };
    const step = () => {
      fresh.clear();
      const mid = { x: size.current.w / 2, y: size.current.h / 2 }, way = pulled([...past, ...held.values()]);
      Object.assign(cam.current, panned(cam.current, size.current, mid, { x: mid.x + 14 * way.x, y: mid.y + 14 * way.y }));
      dirty.current = true;
    };
    const shift = (by: Point) => {
      const c = cam.current, mid = { x: size.current.w / 2, y: size.current.h / 2 };
      Object.assign(c, aimedAt(c, size.current, { ...screenToWorld(c, size.current.w, size.current.h, mid.x, mid.y), z: 0 }, { x: mid.x + by.x, y: mid.y + by.y }));
      dirty.current = true;
    };
    /** Whether the view still runs, or has yet to be seen where it stopped. */
    const ease = (now: number): boolean => {
      if (!unseen()) ahead = { x: 0, y: 0 };
      drift ??= new Drifting(counted);
      if (!held.size && !past.length && drift.resting) return unseen();
      const by = drift.step([...past, ...held.values()], now);
      shift(by);
      ahead = { x: ahead.x + by.x, y: ahead.y + by.y };
      past = past.filter((p) => p.until > now);
      fresh.clear();
      return true;
    };
    /** A key takes over left and right, or up and down, unless another holds against it: what still runs the other way ends where the player sees it. */
    const takeOver = (way: Point, at: number) => {
      const against = (p: Point) => p.x * way.x + p.y * way.y < 0;
      if (!cameraDriver.is(keyToken) || !eased() || [...held.values()].some(against)) return;
      // For as long as both were down they still cancel out.
      past = past.map((p) => against(p) ? { ...p, until: Math.min(p.until, at), beaten: true } : p);
      drift?.halt(way);
      if (!against(ahead) || !unseen()) return;
      ahead = way.x ? { x: 0, y: ahead.y } : { x: ahead.x, y: 0 };
      toStart();
      shift(ahead);
    };
    // Which way each key moves the ground.
    const north = { x: 0, y: 1 }, south = { x: 0, y: -1 }, west = { x: 1, y: 0 }, east = { x: -1, y: 0 };
    const panKeys: Record<string, Point> = { w: north, a: west, s: south, d: east, arrowup: north, arrowleft: west, arrowdown: south, arrowright: east };
    const down = (e: KeyboardEvent) => {
      if (!gameplayKeyAllowed(e)) return;
      const k = e.key.toLowerCase(), way = Object.hasOwn(panKeys, k) && panKeys[k];
      if (!way) return;
      e.preventDefault();
      // A held key displaced by another driver (e.g. snap or pointer takeover) must not reclaim
      // the camera on OS auto-repeat; require a fresh keydown press instead.
      if (e.repeat || held.has(k)) return;
      movedByHand();
      takeOver(way, e.timeStamp);
      if (!cameraDriver.is(keyToken)) {
        counted = e.timeStamp;
        keyToken = cameraDriver.enterKeyboard(clearKeys, (tok, setRaf, done) => {
          const tick = (now: number) => {
            if (!cameraDriver.is(tok)) return;
            // Focus or an overlay may change while a pan key is still held down.
            if (!gameplayFocusAllowed(document.activeElement, 'arrowup')) { stop(); return; }
            let runs = false;
            if (eased()) runs = ease(now);
            else { step(); past = []; drift = null; }
            counted = now;
            if (runs || held.size) setRaf(requestAnimationFrame(tick));
            else { clearKeys(); done(); }
          };
          setRaf(requestAnimationFrame(tick));
        });
      }
      fresh.add(k);
      held.set(k, { ...way, from: Math.max(e.timeStamp, counted), until: Infinity });
    };
    const up = (e: KeyboardEvent) => {
      const k = e.key.toLowerCase(), press = held.get(k);
      if (!press) return;
      if (gameplayFocusAllowed(document.activeElement, 'arrowup')) {
        if (eased()) {
          // The next steps count it for as long as it was held, and a short press for long enough to be seen.
          past.push({ ...press, until: Math.max(e.timeStamp, press.from + SHORT_PRESS_MS) });
          held.delete(k);
          for (const way of held.values()) takeOver(way, e.timeStamp);
          return;
        }
        if (fresh.has(k)) step();
      }
      held.delete(k);
      if (!held.size) stop();
    };
    const focusChanged = () => { if (!gameplayFocusAllowed(document.activeElement, 'arrowup')) stop(); };
    window.addEventListener('keydown', down);
    window.addEventListener('keyup', up);
    window.addEventListener('blur', stop);
    window.addEventListener('focusin', focusChanged);
    return () => {
      stop();
      window.removeEventListener('keydown', down);
      window.removeEventListener('keyup', up);
      window.removeEventListener('blur', stop);
      window.removeEventListener('focusin', focusChanged);
    };
  }, []);


  const hexAtScreen = (sx: number, sy: number): Hex => hexUnder(visibleCamera(), size.current.w, size.current.h, sx, sy);
  // The unit whose own badge is under a screen point, on the 3D table.
  const badgeAt = (sx: number, sy: number) => pickerOpen() ? undefined
    : unitHits.current.findLast(({ rect: r }) => sx >= r.x && sx <= r.x + r.w && sy >= r.y && sy <= r.y + r.h);
  // What a click or hover at a screen point acts on: a token raised clear of a banner (its head pokes
  // above its own hex) wins first, then the hex underneath (except while picking a tile or a plane's target).
  // City title banners are full pass-through so overhanging banners never capture clicks, orders, or hover.
  const targetAtScreen = (sx: number, sy: number): Hex => {
    // While pinning, a pin's own picture means its tile, wherever the tilted table stands it.
    const pin = useGame.getState().pinMode && pinHits.current.findLast(({ rect: r }) => sx >= r.x && sx <= r.x + r.w && sy >= r.y && sy <= r.y + r.h);
    if (pin) return pin.hex;
    if (pickerOpen()) return hexAtScreen(sx, sy);
    return badgeAt(sx, sy)?.hex ?? liftedHits.current.findLast(({ rect: r }) => sx >= r.x && sx <= r.x + r.w && sy >= r.y && sy <= r.y + r.h)?.hex
      ?? hexAtScreen(sx, sy);
  };
  // What a right-click there gives the selected unit an order for. A badge stands over the tiles behind its unit, so only one
  // the unit could attack takes the order: its own and its friends' let it through to the tile the player points at.
  const orderAtScreen = (sx: number, sy: number): Hex => {
    const badge = badgeAt(sx, sy), s = useGame.getState(), v = s.views?.[s.seat], unit = badge && v?.units.find((u) => u.id === badge.id);
    // The badge's own unit counts, not who else stands on its hex.
    const relation = unit && v && relationKindOf(v, unit.owner), foe = relation === 'War' || relation === 'Peace';
    return badge && !(foe && selectedOwnUnit()?.military) ? hexAtScreen(sx, sy) : targetAtScreen(sx, sy);
  };
  // What the mouse is over. While a unit can be ordered, the card and the route are those of the order a right-click would give.
  const hoverAtScreen = (sx: number, sy: number): Hex => {
    const s = useGame.getState();
    return selectedOwnUnit() && s.mode !== 'ranged' && !s.pingMode && !s.pinMode ? orderAtScreen(sx, sy) : targetAtScreen(sx, sy);
  };
  // Another unit selected under a mouse that lies still may get another order there.
  useEffect(() => {
    if (cam.current.table) setHover((h) => {
      const hex = h && hoverAtScreen(mouseAt.current.x, mouseAt.current.y);
      return hex && !hexEq(h.hex, hex) ? { hex } : h;
    });
  }, [selection?.kind, selection?.id, mode, marking]);

  const local = (e: { clientX: number; clientY: number }) => {
    const r = canvasRef.current!.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };

  // Clear of the panels, the whole known map can stand a little farther off than this. The wheel then stops where the view is.
  const effectiveMinZoom = () => {
    const s = useGame.getState();
    const v = s.views?.[s.seat];
    if (!v || !size.current.w || !size.current.h) return MIN_ZOOM;
    // The Empire map ends where all known land shows. Past that there is nothing more to see.
    if (empireZoomOn() && cam.current.table) return empireFar();
    return Math.min(MIN_ZOOM, cam.current.zoom, fitWorldCamera(worldBounds(v), size.current, undefined, cam.current.table).zoom);
  };

  const effectiveMaxZoom = () => {
    if (!surface.current || canvasRef.current?.dataset.mapMode !== '3d') return MAX_ZOOM;
    const game = useGame.getState();
    return game.observer.active || game.spectator.watching ? MAX_ZOOM : INSPECTION_ZOOM;
  };

  // The player takes the 3D table in hand as it shows, though its next frame, not drawn yet, is further on its way.
  const grabTable = () => {
    const { table } = visibleCamera(), { kind } = cameraDriver.state;
    if (!table) return;
    // Under an Option press a held key and the glide to a fight run on.
    if (kind !== 'keyboard' && kind !== 'glide') toStart();
    turnTable.current?.stop(tableStill() ? stance.current : empireZoomOn() ? tableBase.current : table);
    dirty.current = true;
  };

  // The 3D table's zoom follows what the player asked for, a frame at a time.
  const zoomTable = (t: number) => {
    const on = zooming.current, c = cam.current;
    if (!on) return;
    if (!c.table || !cameraDriver.is(on.token)) { zooming.current = null; return; }
    // Until its end is on the screen, another step adds to it.
    if (c.zoom === on.way.goal && visibleCamera().zoom === c.zoom) {
      zooming.current = null;
      cameraDriver.complete(on.token);
      return;
    }
    c.zoom = tableStill() ? on.way.goal : on.way.step(t);
    if (empireZoomOn()) c.table = tableAt(c.zoom, c.table.board);
    Object.assign(c, aimedAt(c, size.current, on.way.path?.(c.zoom) ?? on.way.ground, on.way.at));
    // On the way out the land comes to the middle of the open map. From the zoom alone, so the way back is the same.
    const s = useGame.getState(), v = s.views?.[s.seat];
    if (v && on.way.from !== undefined && !on.way.path && c.table!.empire) Object.assign(c, kept(c, empireHome(v, c.table!.board), v, size.current, c.table!.empire, on.way.from, empireFar(), c.table!.turn));
    dirty.current = true;
  };

  /** The game's own way to another zoom: `ground` comes, or stays, under `at`. */
  const easeZoom = (goal: number, pace: number, at: Point, path?: Zooming['path']) => {
    const c = cam.current, board = c.table!.board, on = zooming.current && cameraDriver.is(zooming.current.token) ? zooming.current.way : undefined;
    if (!on) toStart();
    const way = new Zooming(c.zoom, groundUnder(c, size.current, at), at, frameAt.current, on);
    if (path) way.cross(goal, pace); else way.ease(goal, pace);
    way.path = path;
    way.from = c.table!.empire ?? 0;
    const target = { ...c, zoom: goal, table: tableAt(goal, board) };
    zooming.current = { way, token: cameraDriver.enterZoom({ ...c }, { ...target, ...aimedAt(target, size.current, path?.(goal) ?? way.ground, at) }, performance.now(), () => {}) };
    dirty.current = true;
  };

  // Let go part way, the map goes softly on to the nearer of its two ends, round the point the player zoomed at. A wheel has nothing
  // to let go of: it goes on the way it was turned.
  const settleEmpire = (t: number) => {
    const c = cam.current, on = zooming.current?.way, { state } = cameraDriver;
    if (!c.table?.empire || c.table.empire >= 1) return;
    const { at, point, empire = c.table.empire >= 0.5 || !!range.current?.grown } = zoomedAt.current;
    // The wheel goes on without a stop. Fingers may yet go on.
    if (on?.own || (zoomedAt.current.empire === undefined ? on && c.zoom !== on.goal || t - at < SETTLE_AFTER_MS : t - at < WHEEL_AFTER_MS) || leaning.current || gesture.current.contacts.length) return;
    if (state.kind !== 'idle' && state.kind !== 'zoom') return;
    const { w, h } = size.current;
    const near = nearZoom(empireFar()), wheel = zoomedAt.current.empire !== undefined;
    // A wheel turned further than the end of the change goes as far as it was turned.
    easeZoom(empire ? empireFar() : wheel && on ? Math.max(near, on.goal) : near, wheel ? NOTCH_RATE : SETTLE_RATE, point ?? { x: w / 2, y: h / 2 });
    // Its turn is used up: whoever stops the map now lets go of it where it is.
    zoomedAt.current = { at: -Infinity, point: null };
  };

  // The two buttons. Empire goes to all the land the player knows, Tactical back to where they left, or to `at`, where the game sends them.
  const cross = (empire: boolean, at?: Point) => {
    const c = cam.current, s = useGame.getState(), v = s.views?.[s.seat];
    if (empire && !empireZoomOn() || !c.table || !v || !at && (c.table.empire ?? 0) === (empire ? 1 : 0) && !(empire && !zooming.current)) return;
    const board = c.table.board, { w, h } = size.current, mid = { x: w / 2, y: h / 2 }, far = empireFar();
    zoomedAt.current = { at: -Infinity, point: null };
    const from = { ...groundUnder(c, size.current, mid), zoom: c.zoom };
    const home = empireHome(v, board);
    let to: Point & { z: number }, goal: number;
    if (empire) {
      wholeMapShown({ x: c.x, y: c.y, zoom: c.zoom }, far);
      to = { ...home, z: 0 };
      goal = far;
    } else {
      // Moved about since, the player goes down where they are now.
      const whole = useWholeMap.getState(), left = at ?? (whole.on ? whole.home : null);
      goal = closeZoom();
      to = left ? groundUnder({ x: left.x, y: left.y, zoom: goal, table: tableAt(goal, board) }, size.current, mid) : groundUnder(c, size.current, openMiddle(size.current));
      forgetWholeMap();
    }
    if (tableStill()) {
      cameraDriver.cancel();
      Object.assign(c, { x: to.x, y: to.y, zoom: goal, table: tableAt(goal, board) });
      Object.assign(c, aimedAt(c, size.current, to, mid));
      dirty.current = true;
      return;
    }
    // Straight across and out together, so that the land leaves the middle at the pace it shrinks.
    const done = (zoom: number) => Math.abs(goal / from.zoom - 1) < 0.01 ? 1 : (1 / zoom - 1 / from.zoom) / (1 / goal - 1 / from.zoom);
    const change = Math.log(nearZoom(far) / far), took = Math.max(1000, Math.min(2200, CROSS_MS * Math.abs(Math.log(goal / from.zoom)) / change));
    easeZoom(goal, took, mid, (zoom) => { const k = done(zoom); return { x: from.x + (to.x - from.x) * k, y: from.y + (to.y - from.y) * k, z: from.z + (to.z - from.z) * k }; });
  };
  const underEmpire = useEmpire((s) => s.under), introducing = useIntroducing();
  // The advisor introduces the view over the card of a tile the mouse only rests on.
  useEffect(() => { if (introducing) setHover(null); }, [introducing]);
  crossNow.current = cross;
  useEffect(() => { onGo((empire) => crossNow.current(empire)); return () => onGo(null); }, []);
  const refitNow = useRef(refit);
  refitNow.current = refit;
  useEffect(() => { onRefit((change) => { refitNow.current(change); dirty.current = true; }); return () => onRefit(null); }, []);
  const empireReady = useEmpire((s) => s.ready) && empireIsOpen, seen = useGame((s) => s.views?.[s.seat]);
  useEffect(() => {
    if (!empireReady || !seen || !window.requestIdleCallback) return;
    const id = window.requestIdleCallback(() => planAhead(seen, empireFar(), stance.current.turn, readOnly), { timeout: 2000 });
    return () => window.cancelIdleCallback(id);
  }, [empireReady, seen, readOnly]); // eslint-disable-line react-hooks/exhaustive-deps

  const zoomAt = (sx: number, sy: number, factor: number, smooth = false, pinch = false) => {
    zoomedAt.current = { at: performance.now(), point: { x: sx, y: sy } };
    if (cam.current.table && !tableStill()) {
      const c = cam.current, seen = { ...startCamera(), table: visibleCamera().table ?? c.table }, now = frameAt.current, on = zooming.current && cameraDriver.is(zooming.current.token) ? zooming.current.way : undefined;
      // It takes over from a glide or a held key where the player sees the view, and holds the ground they see under the pointer.
      if (!on) toStart();
      const goal = Math.max(effectiveMinZoom(), Math.min(effectiveMaxZoom(), (on?.own ? seen.zoom : on?.goal ?? c.zoom) * factor));
      movedByHand(goal);
      const way = on && !on.own && Math.hypot(on.at.x - sx, on.at.y - sy) < 1 ? on : new Zooming(c.zoom, groundUnder(seen, size.current, { x: sx, y: sy }), { x: sx, y: sy }, now, on);
      if (way !== on) way.from = seen.table!.empire ?? 0;
      way.toward(goal, pinch, seen.zoom, empireZoomOn() && Math.min(goal, seen.zoom) < nearZoom(empireFar()));
      const target = { ...c, zoom: goal, table: empireZoomOn() ? tableAt(goal, c.table!.board) : c.table };
      zooming.current = { way, token: cameraDriver.enterZoom({ ...c }, { ...target, ...aimedAt(target, size.current, way.ground, way.at) }, performance.now(), () => {}) };
      dirty.current = true;
      return;
    }
    const base = cameraDriver.zoomTarget() ?? cam.current;
    const target = zoomCamera(base, size.current, { x: sx, y: sy }, { x: sx, y: sy }, factor, effectiveMinZoom(), effectiveMaxZoom());
    if (empireZoomOn() && cam.current.table) {
      // With animations off there is no way between the two maps, only the one or the other.
      const far = empireFar(), near = nearZoom(far);
      if (target.zoom < near && target.zoom > far) Object.assign(target, zoomCamera(base, size.current, { x: sx, y: sy }, { x: sx, y: sy }, (factor < 1 ? far : near) / base.zoom, 0, effectiveMaxZoom()));
    }
    movedByHand(target.zoom);
    if (!smooth || motionStill(frame.current.reducedMotion, frame.current.combatFx.enabled)) {
      cameraDriver.cancel();
      const under = cam.current.table?.empire ?? 0, v = useGame.getState().views?.[useGame.getState().seat];
      Object.assign(cam.current, target);
      relean({ x: sx, y: sy });
      if (v && !under && cam.current.table?.empire === 1) Object.assign(cam.current, empireHome(v, cam.current.table.board));
      dirty.current = true;
      return;
    }
    const from: Camera = { ...cam.current };
    const started = performance.now();
    const dur = 120;
    cameraDriver.enterZoom(from, target, started, (tok, setRaf, done) => {
      const step = (now: number) => {
        if (!cameraDriver.is(tok)) return;
        const k = Math.min(1, (now - started) / dur);
        const e = 1 - Math.pow(1 - k, 3);
        cam.current.x = from.x + (target.x - from.x) * e;
        cam.current.y = from.y + (target.y - from.y) * e;
        cam.current.zoom = from.zoom + (target.zoom - from.zoom) * e;
        dirty.current = true;
        if (k < 1) setRaf(requestAnimationFrame(step));
        else done();
      };
      setRaf(requestAnimationFrame(step));
    });
  };

  /**
   * Whether this click or tap is the second of a double click on the Empire map, which then zooms in to the tile of the first: what
   * the player saw there when they aimed. The first has done all that a click does, so that none waits. The second gives no order and
   * leaves none half given, and what was selected stays selected. A click that means something else, such as a target, is neither of the two.
   * Nor are two clicks with anything between them: another press or key (the listeners below), or a change of the game without one.
   */
  const gameNow = () => { const s = useGame.getState(); return [s.seat, s.views?.[s.seat], s.orders[s.seat], s.selection] as const; };
  const secondClick = (point: Point, hex: Hex): boolean => {
    const first = empireTap.current, tap = { point, time: releasedAt.current }, s = useGame.getState();
    const free = s.mode === 'normal' && !s.pingMode && !pinning && !pickerOpen() && !useMissionsUi.getState().live;
    empireTap.current = null;
    if (free && first && isDoubleTap(first, tap) && gameNow().every((v, i) => v === first.left?.[i])) {
      clearTouch();
      if (first.was) s.select(first.was);
      const goal = zoomGoal(), c = cam.current;
      // The map may have come all the way in since the first click.
      if (c.table?.empire || goal && goal / c.zoom > 1.05) crossNow.current(false, hexToPixel(first.hex, HEX_SIZE));
      else s.jumpTo(first.hex);
      return true;
    }
    if (free && visibleCamera().table?.empire) empireTap.current = { ...tap, hex };
    return false;
  };

  // The first click may open a panel under the pointer, and the second one then lands on it. It is still the second of a double
  // click: it zooms in, and presses nothing there. Every other press, key or wheel forgets the first.
  const pressed = useRef<(e: PointerEvent) => boolean>(() => false);
  pressed.current = (e) => {
    const first = empireTap.current, canvas = canvasRef.current;
    if (!first || !canvas) return false;
    const r = canvas.getBoundingClientRect(), point = { x: e.clientX - r.left, y: e.clientY - r.top };
    const second = !e.button && isDoubleTap(first, { point, time: e.timeStamp });
    // On the map itself it counts once it is let go of.
    if (second && e.target === canvas) return false;
    releasedAt.current = e.timeStamp;
    const taken = second && secondClick(point, first.hex);
    empireTap.current = null;
    return taken;
  };
  useEffect(() => {
    let taken = false;
    const stop = (e: Event) => { e.preventDefault(); e.stopPropagation(); };
    const down = (e: PointerEvent) => { taken = pressed.current(e); if (taken) stop(e); };
    // Its click is the last of it. A press let go of elsewhere has none, so a key ends it too.
    const rest = (e: Event) => { if (!taken) return; stop(e); if (e.type === 'click') taken = false; };
    const forget = () => { empireTap.current = null; };
    const key = () => { taken = false; forget(); };
    window.addEventListener('keydown', key, true);
    for (const type of ['wheel', 'contextmenu'] as const) window.addEventListener(type, forget, { capture: true, passive: true });
    window.addEventListener('pointerdown', down, true);
    const after = ['mousedown', 'pointerup', 'mouseup', 'click'] as const;
    for (const type of after) window.addEventListener(type, rest, true);
    return () => { for (const type of ['wheel', 'contextmenu'] as const) window.removeEventListener(type, forget, true); window.removeEventListener('keydown', key, true); window.removeEventListener('pointerdown', down, true); for (const type of after) window.removeEventListener(type, rest, true); };
  }, []);

  const clickHex = (h: Hex, allowRanged = true, unit?: number) => {
    const s = useGame.getState();
    const v = s.views?.[s.seat];
    if (!v || tileIndex(h, v.width, v.height) < 0) return;
    // Ping mode: this click marks the tile for the team instead of selecting or ordering.
    if (s.pingMode) { s.sendPing(h); return; }
    if (allowRanged && s.mode === 'ranged' && !v.finished && !isReadOnlyObserver(s)) {
      rangedSelected(h);
      return;
    }
    if (allowRanged && s.mode === 'move' && !v.finished && !isReadOnlyObserver(s)) {
      moveSelected(h);
      return;
    }
    // Placing a wonder or buying a tile, an aircraft's target, a selected city's improvable tile.
    if (pickerClick(h)) return;
    if (!v.tiles[tileIndex(h, v.width, v.height)]?.explored) return;
    const here = v.units.filter((u) => hexEq(u.pos, h));
    const lockedOwn = here.find((u) => u.owner === v.me && u.occupation_lock != null);
    // Cycle: selectable own units on the tile, then the city (a foreign city's card before its garrison), then other units.
    const cands = tileCycle(v, h);
    const ownSelectable = cands.filter((c) => c.kind === 'unit' && here.some((u) => u.id === c.id && u.owner === v.me));
    if (!cands.length) {
      if (lockedOwn) {
        s.select({ kind: 'unit', id: lockedOwn.id });
        return;
      }
      if (empireTap.current) empireTap.current.was = s.selection;
      s.select(null);
      return;
    }
    const cur = s.selection;
    const idx = cur ? cands.findIndex((c) => c.kind === cur.kind && c.id === cur.id) : -1;
    s.select(cands.find((c) => c.kind === 'unit' && c.id === unit) ?? cands[(idx + 1) % cands.length]);
    if (lockedOwn && ownSelectable.length === 0) {
      s.set({ error: occupationSelectionNotice(v, lockedOwn) });
    }
    feel.select();
  };

  const confirmOrder = (order: TapOrder) => {
    const s = useGame.getState();
    const u = selectedOwnUnit();
    const v = s.views?.[s.seat];
    if (!u || !v || s.busy || !sameOrderContext(order, { unit: u.id, seat: s.seat, turn: v.turn, mode: s.mode })) return;
    clearTouch();
    // The same command and validation pipeline as desktop right-click, including ranged mode.
    moveSelected(order.target);
  };

  /** While pinning, a click pins the tile for a city or takes its pin off. False for a tile that can't take one. */
  const pinClick = (hex: Hex): boolean => {
    if (!view || !mapLens.key) return false;
    if (pinAt(hex)) removePin(mapLens.key, hex);
    else if (siteAt(hex)) addPin(view, mapLens.key, hex);
    else return false;
    return true;
  };

  const touchHex = (point: Point, context: boolean) => {
    const hex = targetAtScreen(point.x, point.y);
    const s = useGame.getState();
    const v = s.views?.[s.seat];
    if (context) empireTap.current = null;
    else if (secondClick(point, hex)) { lastTap.current = null; return; }
    if (!v || s.busy || tileIndex(hex, v.width, v.height) < 0) { clearTouch(); return; }
    if (pinning && !context) {
      const pinned = pinClick(hex);
      if (pinned) feel.select();
      // A tile that can't take a pin says why.
      setTouch(pinned ? null : { hex, context, placement: point.y <= size.current.h / 2 ? 'bottom' : 'top' });
      return;
    }
    const unit = selectedOwnUnit();
    // Touch selects another own unit, but an empty own city remains a move destination.
    const selectsUnit = pointerIntent(v, unit, hex, s.mode) === 'select'
      && v.units.some((u) => u.owner === v.me && u.id !== unit?.id && hexEq(u.pos, hex));
    const result = selectsUnit ? { action: 'select' as const }
      : tapOrder(tapPreview, unit ? { unit: unit.id, seat: s.seat, turn: v.turn, mode: s.mode } : null, unit?.pos ?? null, hex);
    setHover(null);
    if (result.action !== 'select') {
      lastTap.current = null;
      if (result.action === 'confirm' && !context) confirmOrder(result.order);
      else {
        if (!context) feel.preview();
        setTouch({ hex, context, placement: point.y <= size.current.h / 2 ? 'bottom' : 'top' }, result.order);
      }
      return;
    }
    const tap = { point, time: performance.now() };
    // While a tile is being placed or bought, a second tap on the tile confirms it (tilePickers.ts): it never zooms.
    // On the Empire map `secondClick` alone says what a double tap is.
    if (!context && !s.place && !visibleCamera().table?.empire && isDoubleTap(lastTap.current, tap)) {
      zoomAt(point.x, point.y, 1.5);
      clearTouch();
      lastTap.current = null;
      return;
    }
    lastTap.current = context ? null : tap;
    if (s.mode === 'normal' && lens === 'settle' && siteAt(hex)) {
      // Inspect occupied sites too, without cycling away from the selected Settler.
      setTouch({ hex, context, placement: point.y <= size.current.h / 2 ? 'bottom' : 'top' });
      return;
    }
    // Long-press inspects without executing a ranged order or cycling away from the selected unit.
    const wanted = context ? null : useAdvisor.getState().tileTarget, before = s.selection;
    if (!context) clickHex(hex, false);
    // This tap has just selected the unit or city the advisor was asking for: a card of its tile would hide his next step.
    const picked = useGame.getState().selection;
    if (wanted && hexEq(wanted, hex) && picked && (picked.kind !== before?.kind || picked.id !== before.id)
      && (picked.kind === 'unit' ? v.units.filter((u) => u.owner === v.me) : v.cities).some((o) => o.id === picked.id && hexEq(o.pos, hex))) { clearTouch(); return; }
    setTouch({ hex, context, placement: point.y <= size.current.h / 2 ? 'bottom' : 'top' });
  };

  const stepGesture = (event: GestureEvent) => {
    const prevPhase = gesture.current.phase;
    const next = () => gestureStep(gesture.current, event, cam.current, size.current, effectiveMinZoom(), effectiveMaxZoom());
    let result = next();
    if (cam.current.table && prevPhase !== result.state.phase && (result.state.phase === 'pan' || result.state.phase === 'pinch')) {
      grabTable();
      result = next();
    }
    gesture.current = result.state;
    // Only a camera that moved needs a redraw: a plain mouse move over the map changes nothing drawn by itself.
    const c = cam.current;
    if (result.camera.x !== c.x || result.camera.y !== c.y || result.camera.zoom !== c.zoom) {
      movedByHand(result.camera.zoom === c.zoom ? undefined : result.camera.zoom);
      const zoomed = result.camera.zoom !== c.zoom || result.state.phase === 'pinch';
      Object.assign(c, result.camera);
      if (zoomed && empireZoomOn()) {
        const [a, b] = result.state.contacts.map((p) => p.point), point = a && b ? { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 } : null;
        zoomedAt.current = { at: performance.now(), point };
        if (point) relean(point);
      }
      dirty.current = true;
    }
    if (result.state.phase !== 'pending' || result.state.contacts.length !== 1) {
      if (holdTimer.current) {
        clearTimeout(holdTimer.current);
        holdTimer.current = null;
      }
    }
    if (result.state.phase === 'pan' || result.state.phase === 'pinch') {
      lastTap.current = empireTap.current = null;
      clearTouch();
      setHover(null);
    }
    if (result.state.phase === 'path') {
      const point = result.state.contacts[0]?.point;
      if (point) setDragTarget(hexAtScreen(point.x, point.y));
    } else if (prevPhase === 'path') {
      setDragTarget(null);
    }
    if (!result.state.contacts.length) releasePointerDriver();
    const intent = result.intent;
    if (!intent) return;
    if (intent.type === 'context') {
      feel.longPress();
      touchHex(intent.point, true);
    }
    else if (intent.type === 'path') {
      setDragTarget(null);
      moveSelected(hexAtScreen(intent.point.x, intent.point.y));
    } else if (intent.kind === 'mouse') {
      const hex = (mode === 'move' && ownSel ? orderAtScreen : targetAtScreen)(intent.point.x, intent.point.y);
      if (secondClick(intent.point, hex)) return;
      if (pinning) {
        clearTouch();
        pinClick(hex);
      } else if (mode === 'normal' && lens === 'settle' && siteAt(hex)) {
        setTouch({ hex, context: false, placement: intent.point.y <= size.current.h / 2 ? 'bottom' : 'top' });
      } else {
        clearTouch();
        clickHex(hex, true, badgeAt(intent.point.x, intent.point.y)?.id);
      }
    } else touchHex(intent.point, false);
    if (empireTap.current) empireTap.current.left = gameNow();
  };

  // An Option press leans and turns the 3D table and nothing else. Every pointer handler asks this first.
  const leansTable = (e: React.PointerEvent<HTMLCanvasElement>): boolean => {
    const drag = leaning.current;
    if (e.type === 'pointerdown') {
      if (!cam.current.table || !e.altKey) return !!drag;
      if (drag || gesture.current.contacts.length) return true;
      const { state } = cameraDriver;
      // The fights play on, and so does the glide to one.
      if (state.kind === 'zoom' || (state.kind === 'glide' && state.source !== 'queue')) cameraDriver.cancel();
      endCoast.current();
      grabTable();
      const table = empireZoomOn() ? tableBase.current : cam.current.table;
      leaning.current = { id: e.pointerId, from: local(e), stance: table };
      useStance.setState({ held: table });
      e.currentTarget.setPointerCapture(e.pointerId);
      setHover(null);
      return true;
    }
    if (!drag || drag.id !== e.pointerId) return !!drag;
    if (e.type === 'pointermove') {
      const next = dragged(drag.stance, drag.from, local(e));
      // Straight over the Empire map there is only its heading to change.
      setStance((cam.current.table?.empire ?? 0) > 0.5 ? { lean: drag.stance.lean, turn: next.turn } : next);
    }
    else {
      leaning.current = null;
      useStance.setState({ held: undefined });
      if (e.currentTarget.hasPointerCapture?.(e.pointerId)) e.currentTarget.releasePointerCapture(e.pointerId);
    }
    return true;
  };

  const onPointerDown = (e: React.PointerEvent<HTMLCanvasElement>) => {
    noteMapTaken();
    // A press stops a wheel's zoom, which then goes to the nearer end, not on the way the wheel was turned.
    if (zoomedAt.current.empire !== undefined) zoomedAt.current = { at: -Infinity, point: null };
    if (leansTable(e)) return;
    if (!pointerDriverToken.current || !cameraDriver.is(pointerDriverToken.current)) {
      pointerDriverToken.current = cameraDriver.enterPointer(interruptPointer);
    }
    canvasRef.current?.focus({ preventScroll: true });
    lastPointerType.current = e.pointerType || 'mouse';
    if (lastPointerType.current === 'mouse' && e.button === 2) {
      secondaryContextMenu.current = 'pending';
    }
    const point = local(e);
    e.currentTarget.setPointerCapture(e.pointerId);
    const u = selectedOwnUnit();
    stepGesture({ type: 'down', id: e.pointerId, point, kind: lastPointerType.current, button: e.button,
      pathDrag: e.button === 0 && !pinning && !!u && hexEq(u.pos, badgeAt(point.x, point.y)?.hex ?? hexAtScreen(point.x, point.y)) && useGame.getState().mode === 'normal' });
    if (holdTimer.current) {
      clearTimeout(holdTimer.current);
      holdTimer.current = null;
    }
    if (lastPointerType.current !== 'mouse' && gesture.current.contacts.length === 1) {
      const tok = pointerDriverToken.current;
      holdTimer.current = setTimeout(() => {
        holdTimer.current = null;
        if (!tok || !cameraDriver.is(tok)) return;
        stepGesture({ type: 'hold' });
      }, LONG_PRESS_MS);
    }
  };

  // A mouse move re-renders (and redraws) the map only when the hovered tile changes, never for each pixel
  // inside it: on a crowded late-game map that per-pixel work made hover and clicks lag.
  const updateMouseHover = (point: Point) => {
    mouseAt.current = point;
    const h = hoverAtScreen(point.x, point.y);
    if (!pointed || !hexEq(pointed.hex, h)) setHover({ hex: h });
  };

  const onPointerMove = (e: React.PointerEvent<HTMLCanvasElement>) => {
    // The browser also tells of a pointer that stands still over a page that changes.
    if (pointerAt.current.x !== e.clientX || pointerAt.current.y !== e.clientY) { pointerAt.current = { x: e.clientX, y: e.clientY }; pointerMoved.current = performance.now(); }
    if (leansTable(e)) return;
    const point = local(e);
    stepGesture({ type: 'move', id: e.pointerId, point });
    if ((e.pointerType || 'mouse') === 'mouse' && gesture.current.phase !== 'pan' && gesture.current.phase !== 'pinch') updateMouseHover(point);
  };

  const onPointerUp = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (leansTable(e)) return;
    if (!gesture.current.contacts.some((c) => c.id === e.pointerId)) {
      if (e.currentTarget.hasPointerCapture?.(e.pointerId)) e.currentTarget.releasePointerCapture(e.pointerId);
      return;
    }
    if (holdTimer.current) {
      clearTimeout(holdTimer.current);
      holdTimer.current = null;
    }
    if ((e.pointerType || 'mouse') !== 'mouse') lastTouchUp.current = { x: e.clientX, y: e.clientY, at: performance.now() };
    releasedAt.current = e.timeStamp;
    stepGesture({ type: 'up', id: e.pointerId, point: local(e) });
    if (e.currentTarget.hasPointerCapture?.(e.pointerId)) e.currentTarget.releasePointerCapture(e.pointerId);
  };

  const onPointerCancel = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (leansTable(e)) return;
    if (!gesture.current.contacts.some((c) => c.id === e.pointerId)) {
      if (e.currentTarget.hasPointerCapture?.(e.pointerId)) e.currentTarget.releasePointerCapture(e.pointerId);
      return;
    }
    if (holdTimer.current) {
      clearTimeout(holdTimer.current);
      holdTimer.current = null;
    }
    stepGesture({ type: 'cancel', id: e.pointerId });
    lastTap.current = null;
    setDragTarget(null);
    clearTouch();
    if (e.currentTarget.hasPointerCapture?.(e.pointerId)) e.currentTarget.releasePointerCapture(e.pointerId);
  };

  const onContextMenu = (e: React.MouseEvent) => {
    e.preventDefault();
    if (e.altKey && cam.current.table) return;
    // iPad/Android may synthesize contextmenu after a hold; only a real mouse right-click commits.
    if (lastPointerType.current !== 'mouse' || ('pointerType' in e.nativeEvent && e.nativeEvent.pointerType === 'touch')) return;
    if (secondaryContextMenu.current === 'suppressed') {
      secondaryContextMenu.current = 'idle';
      return;
    }
    secondaryContextMenu.current = 'idle';
    clearTouch();
    // Pinning plans cities: no click on the map gives an order until it ends.
    if (pinning) return;
    const p = local(e);
    // Shift+right-click adds a stop to the route; a plain right-click plans the whole route.
    if (e.shiftKey) addWaypointSelected(orderAtScreen(p.x, p.y));
    else moveSelected(orderAtScreen(p.x, p.y));
  };

  const lastPinchWheel = useRef(-Infinity);
  const onWheel = (e: React.WheelEvent) => {
    const p = local(e);
    if (e.ctrlKey) lastPinchWheel.current = performance.now();
    // Trackpad pinch arrives as ctrl+wheel with small deltas; mouse wheels as larger steps.
    const k = e.ctrlKey ? 0.012 : 0.0018;
    // Pixel-mode wheel events (trackpad two-finger scroll and pinch) arrive at 60–120 Hz. On the flat map they must
    // update synchronously: restarting a 120 ms ease on every tick starves and stutters them (#1322). The 3D table's zoom
    // follows them a frame at a time and keeps its speed from one to the next.
    zoomAt(p.x, p.y, Math.exp(-e.deltaY * k), !e.ctrlKey && e.deltaMode !== 0, e.ctrlKey);
    if (!e.ctrlKey && e.deltaY) zoomedAt.current.empire = e.deltaY > 0;
  };

  // A tap selects on pointerup, which can open a panel under the finger; the browser then sends that
  // tap's own click to whatever now stands there (an order button). Swallow that one click (#1623).
  useEffect(() => {
    const swallow = (e: MouseEvent) => {
      const up = lastTouchUp.current;
      if (!up) return;
      lastTouchUp.current = null;
      if (e.target === canvasRef.current || performance.now() - up.at > GHOST_CLICK_MS || Math.hypot(e.clientX - up.x, e.clientY - up.y) > GHOST_CLICK_PX) return;
      e.preventDefault();
      e.stopPropagation();
    };
    // A real press of its own (a later tap on a button) means the next click is not the map tap's: a drag or pinch
    // that ended without a click must not eat it.
    const pressed = () => { lastTouchUp.current = null; };
    document.addEventListener('click', swallow, true);
    document.addEventListener('pointerdown', pressed, true);
    return () => { document.removeEventListener('click', swallow, true); document.removeEventListener('pointerdown', pressed, true); };
  }, []);

  useEffect(() => {
    const c = canvasRef.current!;
    const prevent = (e: WheelEvent) => e.preventDefault();
    c.addEventListener('wheel', prevent, { passive: false });
    // Safari sends a trackpad pinch as gesture events, not ctrl+wheel; the page guard stops them zooming the page
    // (platform/pageZoom.ts, #2101), so the map zooms from them here. A touch pinch is already the pointer gesture's.
    let lastScale = 1;
    const start = (e: Event) => { lastScale = (e as Event & { scale?: number }).scale ?? 1; };
    const change = (e: Event) => {
      const g = e as Event & { scale?: number; clientX?: number; clientY?: number };
      if (!g.scale || g.clientX === undefined || g.clientY === undefined || gesture.current.contacts.length >= 2) return;
      // A Safari that also sends the pinch as ctrl+wheel is zoomed by onWheel already.
      if (performance.now() - lastPinchWheel.current < 250) { lastScale = g.scale; return; }
      const p = local({ clientX: g.clientX, clientY: g.clientY });
      zoomAt(p.x, p.y, g.scale / lastScale, false, true);
      lastScale = g.scale;
    };
    c.addEventListener('gesturestart', start);
    c.addEventListener('gesturechange', change);
    return () => {
      c.removeEventListener('wheel', prevent);
      c.removeEventListener('gesturestart', start);
      c.removeEventListener('gesturechange', change);
    };
  }, []);

  // Cards sit beside the hovered hex, clear of the selected unit and the docked panels.
  const toScreen = (h: Hex) => hexOnScreen(visibleCamera(), size.current.w, size.current.h, h);
  const cardAnchor: CardAnchor | null = hover ? (() => {
    const at = toScreen(hover.hex);
    const r = HEX_SIZE * visibleCamera().zoom;
    const rect = (p: Rect) => ({ left: p.x, top: p.y, right: p.x + p.w, bottom: p.y + p.h });
    const avoid = panels.current.map(rect);
    const u = ownSel ? toScreen(ownSel.pos) : null;
    const unit = u ? { left: u.x - r, top: u.y - r, right: u.x + r, bottom: u.y + r } : undefined;
    // The previewed route line from the unit to this tile stays visible under the card.
    const steps = ownSel && previewTarget && hexEq(previewTarget, hover.hex) ? pathInfo?.steps : null;
    const route = ownSel && steps?.length ? {
      from: toScreen(ownSel.pos),
      tiles: steps.slice(0, -1).map((s) => { const p = toScreen(s.hex); return { left: p.x - r, top: p.y - r, right: p.x + r, bottom: p.y + r }; }),
    } : undefined;
    return { x: at.x, y: at.y, r, avoid, banners: banners.current.map(rect), unit, route };
  })() : null;

  return (
    <div ref={wrapRef} className="map-wrap" onPointerDownCapture={(e) => { lastPointerType.current = e.pointerType || 'mouse'; }}>
      <canvas
        ref={canvasRef}
        tabIndex={0}
        data-game-map
        data-overlay-slot="map-viewport"
        aria-label={MAP_ARIA_LABEL}
        className={`map-canvas ${marking ? 'is-pinging' : ''} ${aim === 'ranged' ? 'is-ranged' : ''} ${intent === 'select' ? 'is-select' : ''} ${intent === 'peaceful' ? 'is-peaceful' : ''}`}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        // Safari/WKWebView can deliver a mouse move without a matching pointer move.
        // A touch screen also sends a compatibility mouse move after a tap: only a real mouse hovers (else the
        // hover tile card stands over the tapped tile's own card).
        onMouseMove={(e) => { if (!gesture.current.contacts.length && !leaning.current && lastPointerType.current === 'mouse') updateMouseHover(local(e)); }}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerCancel}
        onLostPointerCapture={(e) => { if (leaning.current?.id === e.pointerId || gesture.current.contacts.some((p) => p.id === e.pointerId)) onPointerCancel(e); }}
        onPointerLeave={() => setHover(null)}
        onMouseLeave={() => setHover(null)}
        onContextMenu={onContextMenu}
        onWheel={onWheel}
      />
      <canvas ref={empireRef} className="empire-layer" aria-hidden="true" />
      <canvas ref={flightRef} className="counter-flight-layer" data-overlay-slot="counter-flight" aria-hidden="true" />
      <CompassRose ref={compassRef} />
      {starting && (
        <p className="map-starting" role="status">
          Starting the 3D map
          {slowStart && <span>This takes longer the first time and after an update.</span>}
        </p>
      )}
      {previewEnabled && <MapStopped room={() => ({ w: wrapRef.current!.clientWidth, panels: panelFaces.current, plates: bannerHits.current.map((b) => b.cover) })} />}
      <MapLensBar view={view} ownSel={ownSel} lens={mapLens} desk={desk} onInspect={() => setHover(null)} />
      <MapCards preview={preview} view={view} ownSel={ownSel} seat={seat} mode={mode} hover={hover} anchor={cardAnchor}
        mouse={lastPointerType.current === 'mouse'} gesturing={!!gesture.current.contacts.length} tileHoverReady={tileHoverReady && !underEmpire}
        inspectorRef={inspectorRef} lens={lens} scoreUnit={scoreUnit} siteAt={siteAt} inspectedSite={inspectedSite} pinClick={pinning && hover ? (pinAt(hover.hex) ? 'remove' : 'add') : undefined} canPing={canPing}
        placeNote={placeNote} placeRefusal={placeRefusal} placeLost={placeLost} airForecast={airForecast} airShot={airShot} blockedSiteNote={blockedSiteNote}
        clickHex={clickHex} confirmOrder={confirmOrder} />
    </div>
  );
}
