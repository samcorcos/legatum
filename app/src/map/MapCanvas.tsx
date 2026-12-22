import { chooseMap, useMapDisplay } from '../platform/mapDisplay';
import { setMapProjector } from './screenPos';
import { retirePreview, swarmPreview, wildPreview } from '../goalActions';
import { useCelebration } from '../celebrate/MomentLane';
import { drawCounterFlights, EFFECT_MS, FLIGHT_MS, type MapCelebration } from '../celebrate/mapEffect';
import { visibleTilePoint } from '../celebrate/visibleTile';
import { attacksInMelee, itemName } from '../data';
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { isReadOnlyObserver, useGame } from '../store';
import type { Hex, Order, PlayerView, UnitView } from '../types';
import { distance, hexEq, hexToPixel, pixelToHex, tileIndex, within } from '../hex';
import { cityFireIsLethal, routeCityFireText, upgradeSaves } from '../cityFire';
import { chariotTerrainNote, joinRoute, planTurns, previewPath, previewRoute, routeMovesLeft, roadBonusNote, routeTurnsText, routeRiskText, routeDangerText, isCalmRouteNote, type PathStep, type RouteRisk } from '../path';
import { draw, HEX_SIZE, perf, recoverTerrainCaches, clearPerspectiveTerrain, releaseSurfaceMarks, screenToWorld, stepTerrain, terrainLanded, terrainStats, worldBounds, ambientClipRects, fogRevealClipBoxes, hoverClipBoxes, idleClipBoxes, orderConfirmClipBoxes, type Camera, type RenderInput, type SelectionRing, type TerritoryOverlay } from './render';
import { fontEpoch } from './sprites';
import { onIconLoad } from '../icons';
import { tileCycle } from './tileCycle';
import { onMapFeatureLoad } from './mapFeatures';
import { onCityArtLoad } from './cityArt';
import { onReliefLoad } from './reliefJobs';
import { onImprovementArtLoad } from './improvementArt';
import { onLandmarkArtLoad } from './landmarks';
import { onWonderArtLoad } from './wonderArt';
import { onWaterArtLoad } from './groundTerrain';
import { shootsOnTap } from '../rangedTargets';
import { cancelSelected, enemyAt, peacefulAt, peacefulRangedAt, rangedEnemyAt, warQueuedNow, foundCitySelected, sleepSelected, skipSelected, moveSelected, rangedSelected, routeClears, selectedOwnUnit, toggleRangedMode, addWaypointSelected, finishWaypoints, routeStops, waypointRoute } from '../commands';
import { pointerIntent, previewDestination } from './intent';
import { foundCityBlocker, foundCityUnitBlocker, isFounderCandidate, isReadyFounder, settlementSite } from '../settlement';
import { settleTileNote } from './settleAdvice';
import { LensSwitcher } from './LensSwitcher';
import { Minimap } from './Minimap';
import { isColoniaFounder } from '../goalCities';
import { cancelBattleSounds, playBattleSounds } from '../feel/sound';
import { useLandSound } from './useLandSound';
import { battleSoundCues } from '../feel/battleSound';
import { SettlementCard, SettlementDetails } from './SettlementCard';
import { clearBand, MIN_CARD_BAND } from './clearBand';
import { PING_PULSE_MS, pingsFor } from '../teamPing';
import { UNFURL_MS, newlyNamed, unfurlAt } from './ribbonUnfurl';
import type { PingMark } from './pingDraw';
import { arrowAt, battleCues, cuesAt, ARROW_FADE_MS, ARROW_HOLD_MS, CUE_FADE_MS, CUE_HOLD_MS, type MapCue, type ReportArrow } from './cues';
import { UNIT_ACTIONS, orderUnit } from '../orders';
import { CombinedForecastCard, ForecastCard, ForecastSummary, forecastTargetName } from '../ui/ForecastCard';
import { civilianCaptureRace, occupationSelectionNotice, reinforcementNote } from '../ui/forecastWarnings';
import type { CardAnchor } from '../ui/usePlacedCard';
import { Icon } from '../ui/bits';
import { Amounts } from '../ui/Amounts';
import { PeaceHint, peaceHintText } from '../ui/PeaceHint';
import { defenderAt } from '../combat';
import { possessiveName } from '../offerStatus';
import { empireTitle, placeName } from '../empires';
import { TileCard } from '../ui/TileCard';
import { mapPlayerColor } from './style';
import { shotBlockReason } from '../los';
import { turnMaxMoves, useBattlePreview } from './battlePreview';
import { useMapLens } from './useMapLens';
import { pickerClick, pickerOpen, useAirPicker, useImproveOverlay, usePlacePicker, useQueuedBuys } from './tilePickers';
import { airOrderLines, campaignArrowsFor, cityBuildsFor, cityFocusesFor, pendingMarksFor, wingMarksFor } from './orderMarks';
import { campaignOf } from '../campaigns';
import { CompassRose } from './CompassRose';
import { COMPASS_CLIMB, placeCompass as compassPlace, type CompassObstacle, type Rect } from './compass';
import { observeHudLayout } from './hudObserver';
import { gameplayFocusAllowed, gameplayKeyAllowed } from '../gameplayKeys';
import { useReducedMotion } from '../ui/useReducedMotion';
import { motionStill } from '../ui/motion';
import { observerAnimElapsedMs, rebaseCueStart } from '../observer';
import { feel, useCombatFx } from '../feel';
import { captureTime, fxLive, fxUnits, glideMoveMotion, stepPos, type FxGhost, type FxUnitMotion } from './combatFx';
import { IDLE_FPS } from './idleLife';
import { resolveUnitSpriteConfig } from '../unitAnim';
import { hasVisibleSmoulder } from './smoulder';
import { holdAt, marchOf, momentTime, momentsLive, type March } from './momentFx';
import { atWar, queuedWarTeams, relationWith, warQueuedLater, withQueuedWars } from '../diplomacy';

import { emptyGesture, fitWorldCamera, gestureStep, isDoubleTap, LONG_PRESS_MS, MIN_ZOOM, zoomCamera, type GestureEvent, type Point, type Tap } from './gestures';
import { retapsPreview, sameOrderContext, tapOrder, type PreviewTap, type TapOrder } from './tapOrders';
import { deskShellOn } from '../desktop/flag';
import { pendingRenameOrder, setUnitOrder } from '../orders';
import { ORDER_CONFIRM_MS, SELECT_BURST_MS, queuedConfirmTargets } from './selectionMark';
import { FOG_REVEAL_MS, newlyExploredHexes } from './fogReveal';
import { notifyMapCamera, registerMapCamera } from './camera';
import { followQueue } from './queueCamera';
import { alarmedCities } from '../siege';
import { useCityAlarms } from '../ui/useCityAlarms';
import { setBorderVariant, type BorderVariant } from './borderVariant';
import { strikeTags, unitTags, warForecast, type DrawnTag } from './targetTags';
import { useForecastAim } from './forecastAim';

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

/** Whether a non-ambient animation just finished and needs one full unclipped settle frame. */
export function fullMotionEnding(hadFullMotion: boolean, fullMotion: boolean): boolean {
  return hadFullMotion && !fullMotion;
}

interface Hover {
  hex: Hex;
}


/** A tap with your military unit on a unit or city of an empire at Peace (no War queued on it): the phone shell opens
 * the war plate for it at once. `shot`: a unit that fights only at range, with the target in range (or aiming a shot);
 * `attack`: any other. A War declared this turn already counts as War. */
function peaceTapAsksWar(v: PlayerView, orders: Order[], unit: UnitView, hex: Hex, aiming: boolean): 'shot' | 'attack' | null {
  const wv = withQueuedWars(v, queuedWarTeams(v, orders));
  const inRange = unit.ranged > 0 && distance(unit.pos, hex) <= unit.range && !rangedEnemyAt(wv, hex);
  const shoots = aiming || (inRange && !attacksInMelee(unit.kind));
  const peace = shoots ? (inRange ? peacefulRangedAt(wv, hex) : null) : peacefulAt(wv, hex);
  if (!peace || warQueuedLater(v, orders, peace.team)) return null;
  return shoots ? 'shot' : 'attack';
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

/** `shell`: drawn under the phone-native shell (GameScreen passes it; every phone gets the shell). */
export function MapCanvas({ inspectRequest, shell = false }: { inspectRequest?: Hex | null; shell?: boolean }) {
  // Every phone draws the shell, so a phone's map rules and the shell's are one.
  const phone = shell;
  // The desktop-native frame (GameScreen chooses it the same way): the lens is one label on the minimap.
  const desk = !useGame((st) => isReadOnlyObserver(st) || st.spectator.unlocked) && !phone && deskShellOn();
  const reducedMotion = useReducedMotion();
  const combatFx = useCombatFx();
  const still = motionStill(reducedMotion, combatFx.enabled);
  const celebration = useCelebration();
  const celebrationTargets = useRef<MapCelebration['targets']>({});
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const flightRef = useRef<HTMLCanvasElement>(null);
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
  const panels = useRef<CompassObstacle[]>([]);
  const labels = useRef<Rect[]>([]);
  const banners = useRef<Rect[]>([]);
  const bannerHits = useRef<ReturnType<typeof draw>['bannerHits']>([]);
  const liftedHits = useRef<ReturnType<typeof draw>['liftedHits']>([]);
  const cam = useRef<Camera>({ x: 0, y: 0, zoom: 0.9 });
  // While GPU work drains, gestures can advance the requested camera.
  // Anchors and picks must stay on the last frame the player can see.
  const presented = useRef<Camera | null>(null);
  const visibleCamera = () => presented.current ?? cam.current;
  /** The last jump-to (focus.seq) this map has acted on. */
  const appliedSeq = useRef(0);
  const size = useRef({ w: 800, h: 600, dpr: 1 });
  const dirty = useRef(true);
  const hoverDirty = useRef(false);
  const focusAnimation = useRef(0);
  const zoomAnim = useRef<{ raf: number; from: Camera; target: Camera; started: number } | null>(null);
  const cancelZoom = () => {
    if (!zoomAnim.current) return;
    cancelAnimationFrame(zoomAnim.current.raf);
    zoomAnim.current = null;
  };
  const [hover, setHover] = useState<Hover | null>(null);
  const [dragTarget, setDragTarget] = useState<Hex | null>(null);
  const [tileHoverReady, setTileHoverReady] = useState(false);
  const gesture = useRef(emptyGesture());
  const holdTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const lastTap = useRef<Tap | null>(null);
  const previewTap = useRef<PreviewTap | null>(null);
  const lastPointerType = useRef('mouse');
  const lastTouchUp = useRef<{ x: number; y: number; at: number } | null>(null);
  const [tapPreview, setTapPreview] = useState<TapOrder | null>(null);
  const [touchInfo, setTouchInfo] = useState<{ hex: Hex; context: boolean; placement: 'top' | 'bottom' } | null>(null);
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
    // A held playback is waiting for its sprite sheets: the sounds start with its first frame.
    if (!anim?.plan || still || anim.hold) return;
    playBattleSounds(
      battleSoundCues(anim.plan),
      observerAnimElapsedMs(anim, performance.now()),
      anim.rate ?? 1,
      anim.offset !== undefined,
    );
    return cancelBattleSounds;
  }, [anim, still]);
  useLandSound();
  const focus = useGame((s) => s.focus);
  const fitWorldSeq = useGame((s) => s.observer.fitWorldSeq);
  const client = useGame((s) => s.client);
  const forecastTick = useGame((s) => s.forecastTick);
  const report = useGame((s) => s.report);
  const territory = useGame((s) => s.territory);
  // Battle results of the turn just resolved, shown on the map for a few seconds.
  const cues = useMemo(() => {
    const v = views?.[seat];
    if (!report || !v) return null;
    const list = battleCues(report.events[seat] ?? [], v);
    return list.length ? { list, start: performance.now() } : null;
  }, [report, seat]); // eslint-disable-line react-hooks/exhaustive-deps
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
  const requested3d = useMapDisplay(s => s.enabled) && !shell;
  const failed = useMapDisplay(s => s.failed);
  useLayoutEffect(() => {
    useMapDisplay.setState({ desktop: !shell });
    return () => { useMapDisplay.setState({ desktop: false }); };
  }, [shell]);
  const surface = useRef<((input: RenderInput) => boolean | 'defer') | null>(null);
  useEffect(() => {
    const toggle = (e: Event) => {
      const mode = (e as CustomEvent<unknown>).detail;
      if (mode === '3d' || mode === '2d') chooseMap(mode, false);
    };
    window.addEventListener('legatum-map-mode', toggle);
    return () => window.removeEventListener('legatum-map-mode', toggle);
  }, []);
  const paintRecording = useRef<(() => void) | null>(null);
  const recordingGround = useRef<(() => void) | null>(null);
  const viewer = view?.me;
  // Omniscient and player zero can share the same seat and PlayerView.me.
  const perspective = useGame(s => s.observer.active ? 'observe:' + s.observer.perspective
    : s.spectator.watching ? 'spectate:' + s.spectator.perspective : 'play');
  useLayoutEffect(() => {
    const canvas = canvasRef.current!;
    canvas.dataset.mapMode = '2d';
    canvas.dataset.mapStatus = failed ? 'failed' : 'off';
    if (!requested3d || viewer == null) return;

    // A fresh canvas per request prevents a late device callback from painting
    // another seat. Only a synchronous draw of the current frame can reveal it.
    const layer = document.createElement('canvas');
    layer.setAttribute('aria-hidden', 'true');
    layer.style.cssText = 'position:absolute;inset:0;width:100%;height:100%;pointer-events:none';
    const activation = new AbortController();
    let disposed = false;
    let renderer: import('./mapSurface').MapSurface | undefined;
    function retire(status: 'off' | 'failed') {
      if (disposed) return;
      disposed = true;
      activation.abort();
      clearTimeout(timer);
      surface.current = null;
      releaseSurfaceMarks();
      recordingGround.current = null;
      layer.remove();
      canvas.dataset.mapMode = '2d';
      canvas.dataset.mapStatus = status;
      dirty.current = true;
      renderer?.dispose();
    }
    const lost = () => {
      if (disposed) return;
      retire('failed');
      chooseMap('failed');
    };
    let timer = window.setTimeout(lost, 15000);
    canvas.dataset.mapStatus = 'loading';
    layer.width = canvas.width;
    layer.height = canvas.height;
    void import('./mapSurface').then(async ({ createMapSurface }) => {
      if (disposed) return;
      renderer = await createMapSurface(layer, lost, activation.signal);
      if (disposed) { renderer.dispose(); return; }
      const active = renderer;
      surface.current = (input) => {
        if (layer.width !== canvas.width) layer.width = canvas.width;
        if (layer.height !== canvas.height) layer.height = canvas.height;
        let presented: boolean | 'defer';
        try { presented = active.draw(input); }
        catch { lost(); return false; }
        if (disposed) return false;
        if (presented === 'defer' && layer.isConnected) return 'defer';
        if (presented !== true) {
          if (layer.isConnected) {
            recordingGround.current = null;
            layer.remove();
            timer = window.setTimeout(lost, 15000);
            canvas.dataset.mapMode = '2d';
            canvas.dataset.mapStatus = 'loading';
          }
          dirty.current = true;
          return false;
        }
        if (!layer.isConnected) {
          clearTimeout(timer);
          layer.dataset.mapSurface = '3d';
          canvas.before(layer);
          recordingGround.current = composite;
          canvas.dataset.mapMode = '3d';
          canvas.dataset.mapStatus = 'active';
        }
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
      catch { lost(); }
    };
    const recordingChanged = () => {
      dirty.current = true;
    };
    canvas.addEventListener('legatum-map-recording', recordingChanged);
    return () => {
      canvas.removeEventListener('legatum-map-recording', recordingChanged);
      retire('off');
    };
  }, [requested3d, client, seat, viewer, perspective, failed]);

  // Renderer switches preserve hit targets. Only a change of authority
  // invalidates them before the next draw.
  useLayoutEffect(() => {
    const canvas = canvasRef.current, flights = flightRef.current;
    // The prior seat's pixels were just wiped. Paint the authorized view
    // before captureStream can encode that cleared canvas as a black frame.
    if (canvas?.hasAttribute('data-map-recording')) paintRecording.current?.();
    return () => {
      clearPerspectiveTerrain();
      presented.current = null;
      labels.current = [];
      banners.current = [];
      bannerHits.current = [];
      liftedHits.current = [];
      // On seat or match replacement, even the transparent marks belong to
      // the previous player. Wipe them before the browser can composite again.
      for (const target of [canvas, flights]) {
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
  // A goal action, while it is weighed or ordered: the Great Migration's shrinking cities and released tiles,
  // the warbands's cities and camps. A veteran's retirement marks the valid Agoge cities (below).
  const swarmOpen = useGame((s) => s.goalDialog === 'Swarm' || !!(s.orders[s.seat] ?? []).find((o) => o.type === 'Action' && o.action.action === 'Swarm'));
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
    if (swarmOpen) return swarmPreview(view);
    if (wildOpen) return wildPreview(view);
    return retirePreview(view, ownSel, retireWeighing);
  }, [swarmOpen, wildOpen, retireWeighing, view, ownSel]);
  const { lens, setLens, overlays, settleUnit, scoreUnit, scoreView, reserved, sites, sitesByHex, siteAt, lensTiles, overlayTiles } = useMapLens(view, ownSel, seat, orders);
  const inspectedHex = touchInfo?.hex ?? (tileHoverReady ? hover?.hex : null);
  const inspectedScore = inspectedHex ? siteAt(inspectedHex) : undefined;
  const inspectedSite = useMemo(() => {
    if (!scoreView || !scoreUnit || !inspectedScore) return null;
    const site = settlementSite(scoreView, scoreUnit, inspectedScore.pos, reserved);
    return site ? { ...site, rank: inspectedScore.rank } : null;
  }, [scoreView, scoreUnit, inspectedScore, reserved]);
  const placeInspector = useRef<(() => void) | null>(null);
  useLayoutEffect(() => {
    const inspector = inspectorRef.current, wrap = wrapRef.current;
    placeInspector.current = null;
    if (phone || !touchInfo || !inspectedSite || !inspector || !wrap) return;
    const hex = touchInfo.hex;
    // Desktop: beside the inspected hex (over it or its units only as a last resort), in a band clear of the
    // story above and the command dock below. Only when neither side fits (a cramped iPad
    // layout), fall back to the centred slot between the story and the dock, or, when that is too
    // short as well (a 1000x600 laptop with the advisor card up), to the tallest clear band.
    const above = [...document.querySelectorAll('.topbar, .advisor-card, .d-strip')];
    const below = [...document.querySelectorAll('.unit-panel, .up-hints, .seatbar, .d-console, .minimap, .minimap .lens-legend, .map-lenses')];
    const sides = [...document.querySelectorAll('.game .panel, .game .report, .vp')];
    const shown = (el: Element) => el.getBoundingClientRect().height > 0 && getComputedStyle(el).visibility !== 'hidden' && !el.contains(inspector);
    const measure = () => {
      const area = wrap.getBoundingClientRect(), origin = (inspector.offsetParent ?? wrap).getBoundingClientRect();
      const width = inspector.offsetWidth, r = HEX_SIZE * cam.current.zoom, at = toScreen(hex);
      const hx = area.left + at.x, hy = area.top + at.y;
      const obstacles = [...above, ...below, ...sides].filter(shown).map((el) => el.getBoundingClientRect());
      const fit = (left: number) => {
        const right = left + width;
        if (left < area.left + 8 || right > area.right - 8) return null;
        let top = area.top + 8, bottom = area.bottom - 16;
        for (const o of obstacles) {
          if (o.right <= left || o.left >= right) continue;
          if (o.bottom <= hy) top = Math.max(top, o.bottom + 12);
          else if (o.top >= hy) bottom = Math.min(bottom, o.top - 12);
          else return null;
        }
        return bottom - top >= MIN_CARD_BAND ? { left, top, bottom } : null;
      };
      const spot = hy > area.top && hy < area.bottom ? fit(hx + r + 10) ?? fit(hx - r - 10 - width) : null;
      if (spot) {
        const height = Math.min(inspector.scrollHeight, spot.bottom - spot.top);
        const y = Math.max(spot.top, Math.min(spot.bottom - height, hy - height / 2));
        inspector.dataset.beside = 'true';
        inspector.style.setProperty('--settle-inspector-left', `${spot.left - origin.left}px`);
        inspector.style.setProperty('--settle-inspector-top', `${y - origin.top}px`);
        inspector.style.setProperty('--settle-inspector-height', `${spot.bottom - y}px`);
        return;
      }
      const left = area.left + area.width / 2 - width / 2, right = left + width;
      const inColumn = (el: Element) => { const b = el.getBoundingClientRect(); return shown(el) && b.left < right && b.right > left; };
      const top = Math.max(area.top + 8, ...above.filter(inColumn).map((el) => el.getBoundingClientRect().bottom + 12));
      const bottom = Math.min(area.bottom - 16, ...below.filter(inColumn).map((el) => el.getBoundingClientRect().top - 12));
      if (bottom - top < MIN_CARD_BAND) {
        // The centre column is blocked too (a short laptop window: the advisor card and the Settle
        // legend fill it). Use the tallest clear band anywhere on the map, off the hex if one fits;
        // otherwise over the hex (its tint stays), which beats a card too short to show its button.
        const hexBox = { left: hx - r, right: hx + r, top: hy - r, bottom: hy + r };
        // The seat bar's box is a tall invisible column on the right: only its drawn children block.
        const drawn = [...above, ...below, ...sides].flatMap((el) => el.classList.contains('seatbar') ? [...el.children] : [el]);
        const blocks = [...new Set(drawn)].filter(shown).map((el) => el.getBoundingClientRect());
        const band = clearBand(area, width, [...blocks, hexBox], hx) ?? clearBand(area, width, blocks, hx);
        if (band) {
          const height = Math.min(inspector.scrollHeight, band.bottom - band.top);
          const y = Math.max(band.top, Math.min(band.bottom - height, hy - height / 2));
          inspector.dataset.beside = 'true';
          inspector.style.setProperty('--settle-inspector-left', `${band.left - origin.left}px`);
          inspector.style.setProperty('--settle-inspector-top', `${y - origin.top}px`);
          inspector.style.setProperty('--settle-inspector-height', `${band.bottom - y}px`);
          return;
        }
      }
      inspector.dataset.beside = 'false';
      inspector.style.setProperty('--settle-inspector-bottom', `${area.bottom - bottom}px`);
      inspector.style.setProperty('--settle-inspector-height', `${Math.max(0, bottom - top)}px`);
    };
    measure();
    // The camera moves the hex (a recommendation jumps there): the draw loop re-places the card.
    placeInspector.current = measure;
    const resize = new ResizeObserver(measure);
    [wrap, inspector, ...above, ...below, ...sides].forEach((el) => resize.observe(el));
    return () => { resize.disconnect(); placeInspector.current = null; };
  }, [phone, touchInfo?.hex.q, touchInfo?.hex.r, !!inspectedSite]);
  const activePreview = tapPreview && ownSel && view && sameOrderContext(tapPreview, { unit: ownSel.id, seat, turn: view.turn, mode }) ? tapPreview : null;
  const clearTouch = () => { setTapPreview(null); setTouchInfo(null); };
  useEffect(() => {
    if (!inspectRequest) return;
    setHover(null);
    setTapPreview(null);
    setTouchInfo({ hex: inspectRequest, context: true, placement: phone ? 'bottom' : 'top' });
  }, [inspectRequest]);
  useEffect(() => { setTapPreview(null); }, [selection, seat, view?.turn, mode, orders]);
  useEffect(() => {
    clearTouch();
    gesture.current = emptyGesture();
    lastTap.current = null;
    if (holdTimer.current) clearTimeout(holdTimer.current);
  }, [seat, view?.turn, busy]);
  useEffect(() => {
    // The phone shell's forecast strip and its breakdown stand outside the map but belong to the aimed attack.
    const outside = (e: PointerEvent) => { if (!wrapRef.current?.contains(e.target as Node) && !(e.target as Element | null)?.closest?.('[data-map-aim]')) clearTouch(); };
    const stop = () => {
      if (holdTimer.current) clearTimeout(holdTimer.current);
      gesture.current = emptyGesture();
      lastTap.current = null;
      setDragTarget(null);
      clearTouch();
    };
    const escape = (e: KeyboardEvent) => { if (e.key === 'Escape' && gameplayKeyAllowed(e)) clearTouch(); };
    document.addEventListener('pointerdown', outside);
    window.addEventListener('keydown', escape);
    window.addEventListener('blur', stop);
    return () => {
      if (holdTimer.current) clearTimeout(holdTimer.current);
      document.removeEventListener('pointerdown', outside);
      window.removeEventListener('keydown', escape);
      window.removeEventListener('blur', stop);
    };
  }, []);

  // Path preview target: drag target, else hover (Civ shows the path on hover while a unit
  // is selected), else the unit's pending/persistent destination.
  const pendingMove = useMemo(() => {
    if (!ownSel) return null;
    const o = orders.find((x) => UNIT_ACTIONS.has(x.type) && orderUnit(x) === ownSel.id);
    if (o?.type === 'MoveUnit' || o?.type === 'MoveUnitPath') return o.to;
    return o ? null : ownSel.goto;
  }, [ownSel, orders]);

  // Hovering a tile only previews a path when the command there is a move or an attack; over the
  // player's own unit or city it shows a select ring instead (see map/intent.ts).
  // A unit that fights only at range previews a shot at an enemy it can hit (commands.moveSelected shoots there), so the
  // preview, the forecast and the cursor read as in ranged mode without entering it.
  const shotTarget = activePreview?.target ?? touchInfo?.hex ?? hover?.hex ?? null;
  // A War declared this turn opens before the attacks resolve (#2099): hovering its target is an attack with a forecast, not a Peace hint,
  // and a unit that fights only at range shoots it (the shot is tested on the war view too).
  const queuedWars = useMemo(() => (view ? queuedWarTeams(view, orders ?? []) : []), [view, orders]);
  const warView = useMemo(() => (view ? withQueuedWars(view, queuedWars) : view), [view, queuedWars]);
  const aim: typeof mode = warView && ownSel && shotTarget && shootsOnTap(warView, ownSel, shotTarget, mode) ? 'ranged' : mode;
  const intent = warView && hover && !pingMode ? pointerIntent(warView, ownSel, hover.hex, aim) : 'none';
  // Armed Ping owns the hover: no route, no move forecast, no select ring (a ghost ping ring is drawn instead).
  const previewTarget = pingMode ? null : previewDestination(intent, hover?.hex ?? null, (aim !== 'ranged' ? activePreview?.target : null) ?? dragTarget, pendingMove);
  // Holding Shift plans the next waypoint: the preview and the reach start from the end of the queued route.
  const [shiftHeld, setShiftHeld] = useState(false);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key !== 'Shift') return;
      setShiftHeld(e.type === 'keydown');
      if (e.type === 'keyup') finishWaypoints();
    };
    const clear = () => { setShiftHeld(false); finishWaypoints(); };
    window.addEventListener('keydown', key);
    window.addEventListener('keyup', key);
    window.addEventListener('blur', clear);
    return () => { window.removeEventListener('keydown', key); window.removeEventListener('keyup', key); window.removeEventListener('blur', clear); };
  }, []);
  const waypointBase = shiftHeld && ownSel && orders ? waypointRoute(orders, ownSel.id) : null;
  const reachFrom = useMemo(() => (view && ownSel && waypointBase?.length
    ? { pos: waypointBase[waypointBase.length - 1], moves: routeMovesLeft(view, ownSel, waypointBase) }
    : null), [view, ownSel, waypointBase]);
  // Walled enemy cities destroy the selected unit before anyone moves: the move preview drops its path line
  // and every line about what the unit would do afterwards (arrival, detours, captures).
  const previewDoomed = !!view && !!ownSel && aim !== 'ranged' && cityFireIsLethal(view, ownSel);
  // Own units walled-city fire destroys before anyone moves (unless a valid queued upgrade saves them): shown with a red cue on the map (#1632 item 15).
  const doomedUnits = useMemo(() => {
    const ids = new Set<number>();
    if (!view) return ids;
    const failed = new Set(orderErrors?.map((e) => e.index));
    for (const u of view.units) {
      if (u.owner !== view.me || !u.military) continue;
      if (!cityFireIsLethal(view, u)) continue;
      if (upgradeSaves(view, u) && orders.some((o, i) => o.type === 'UpgradeUnit' && o.unit === u.id && !failed.has(i))) continue;
      ids.add(u.id);
    }
    return ids;
  }, [view, orders, orderErrors]);
  // The route follows a War declared this turn too (#2099): its target's units are enemies to path to, not Peace blockers.
  const pathInfo = useMemo(() => {
    if (!warView || !ownSel || !previewTarget || hexEq(previewTarget, ownSel.pos)) return null;
    if (waypointBase?.length) {
      const end = waypointBase[waypointBase.length - 1];
      const others = (orders ?? []).filter((o) => !('unit' in o && o.unit === ownSel.id));
      const leg = hexEq(end, previewTarget) ? [] : previewPath(warView, end, previewTarget, others, ownSel.id, { clears: routeClears(warView, queuedWars) });
      if (leg) {
        const p = joinRoute(ownSel.pos, waypointBase, leg);
        if (p.length) {
          // The exact route keeps the normal route's warnings: a blocked unit waits, so they matter most here.
          const to = p[p.length - 1];
          const { risk, danger, crossed } = previewRoute(warView, ownSel.pos, to, orders, ownSel.id, { avoidEnemyReach: true, clears: routeClears(warView, queuedWars), exact: p });
          const steps = planTurns(warView, p, ownSel.pos, turnMaxMoves(ownSel, orders ?? []), (h) => !!crossed?.some((c) => hexEq(c, h)), ownSel);
          return { steps, unreachable: null, risk, warning: [routeCityFireText(warView, ownSel, steps, (steps.at(-1)?.turn ?? 1) <= 1 ? to : null), ...(previewDoomed ? [] : [civilianCaptureRace(warView, ownSel, to, steps.length), risk && routeRiskText(warView, risk), danger && routeDangerText(danger)])].filter(Boolean).join(' ') || null };
        }
      }
    }
    const { path: p, risk, danger, crossed } = previewRoute(warView, ownSel.pos, previewTarget, orders, ownSel.id, { avoidEnemyReach: true, clears: routeClears(warView, queuedWars) });
    if (!p) return { steps: null as PathStep[] | null, unreachable: previewTarget, risk: null as RouteRisk | null, warning: null as string | null };
    // Friends the route passes through are never where a turn ends (core `path::hop`).
    const steps = planTurns(warView, p, ownSel.pos, turnMaxMoves(ownSel, orders ?? []), (h) => !!crossed?.some((c) => c.q === h.q && c.r === h.r), ownSel);
    return { steps, unreachable: null, risk, warning: [routeCityFireText(warView, ownSel, steps, (steps.at(-1)?.turn ?? 1) <= 1 ? previewTarget : null), ...(previewDoomed ? [] : [civilianCaptureRace(warView, ownSel, previewTarget, steps.length), risk && routeRiskText(warView, risk), danger && routeDangerText(danger)])].filter(Boolean).join(' ') || null };
  }, [warView, queuedWars, ownSel, previewTarget, orders, waypointBase, previewDoomed]);
  /** The turn the previewed route reaches `h` (1 = this turn): a melee attack that lands later shows no fight this turn (#1551). */
  const reachTurnsAt = (h: Hex | null | undefined) => (h && previewTarget && hexEq(h, previewTarget) ? pathInfo?.steps?.at(-1)?.turn : undefined);
  /** Route turns to each hovered own city, for the reinforcement note: hovering your own city with a unit selected
   * plans no preview route, so the arrival is planned here (#1647). Cleared whenever the unit, orders or view change. */
  const reinforceTurns = useMemo(() => new Map<string, number | null>(), [warView, ownSel, orders]);
  const routeTurnsTo = (h: Hex): number | null => {
    const known = reachTurnsAt(h);
    if (known !== undefined) return known;
    if (!warView || !ownSel) return null;
    const key = `${h.q},${h.r}`;
    if (!reinforceTurns.has(key)) {
      const { path: p, crossed } = previewRoute(warView, ownSel.pos, h, orders, ownSel.id, { avoidEnemyReach: true, clears: routeClears(warView, queuedWars) });
      reinforceTurns.set(key, p ? (planTurns(warView, p, ownSel.pos, turnMaxMoves(ownSel, orders ?? []), (x) => !!crossed?.some((c) => hexEq(c, x)), ownSel).at(-1)?.turn ?? 1) : null);
    }
    return reinforceTurns.get(key)!;
  };
  /** The reinforcement note for a move into your own threatened, ungarrisoned city. A unit the city fire
   * destroys before it moves never arrives, so it promises no garrison or support; with no route, no note.
   * `late`: it arrives on a later turn, so the note is a caution, not a promise.
   * `turnsShown`: the card's path line already gives the turn count, so the note doesn't repeat it. */
  const reinforcementAt = (h: Hex | null | undefined, turnsShown = false) => {
    if (!h || !view || !ownSel || previewDoomed || !reinforcementNote(view, ownSel, h)) return undefined;
    const turns = routeTurnsTo(h);
    const text = turns == null ? null : reinforcementNote(view, ownSel, h, turns, turnsShown);
    return text ? { text, late: turns! > 1 } : undefined;
  };
  /** A route warning belongs to the tile it previews (hover or the open preview card). */
  const routeWarningAt = (h: Hex | null | undefined) => (h && previewTarget && hexEq(h, previewTarget) ? pathInfo?.warning ?? undefined : undefined);
  const settlePreviewBlocker = view && ownSel && isReadyFounder(view, ownSel) && previewTarget
    && view.tiles[tileIndex(previewTarget, view.width, view.height)]?.explored
    ? foundCityBlocker(view, previewTarget) : null;

  const pathAttack = !!(warView && previewTarget && ownSel?.military && enemyAt(warView, previewTarget));
  /** Ranged targeting: a unit or city of a team at Peace in range, with no War queued on them yet. */
  const rangedPeaceAt = (v: PlayerView, h: Hex) => {
    if (!ownSel || distance(ownSel.pos, h) > ownSel.range || rangedEnemyAt(v, h)) return null;
    const peace = peacefulRangedAt(v, h);
    return peace && !warQueuedNow(v, orders, peace.team) ? peace : null;
  };
  const previewPeace = warView && activePreview && ownSel?.military
    ? aim !== 'ranged' ? peacefulAt(warView, activePreview.target)
      : rangedPeaceAt(warView, activePreview.target)
    : null;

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
      if (!u || u.id === ownSel?.id) continue;
      seen.add(u.id);
      // A campaign's members march under its arrow, not on lines of their own.
      if (campaignOf(u, orders) !== null) continue;
      const to = o.type === 'RangedAttack' ? o.target : o.to;
      lines.push({ from: u.pos, to, attack: o.type === 'RangedAttack' || !!enemyAt(view, to) });
    }
    for (const u of view.units) {
      if (u.owner !== view.me || !u.goto || seen.has(u.id) || u.id === ownSel?.id || campaignOf(u, orders) !== null) continue;
      if (orders.some((o) => UNIT_ACTIONS.has(o.type) && orderUnit(o) === u.id)) continue;
      lines.push({ from: u.pos, to: u.goto, attack: u.attack_target !== undefined });
    }
    return lines;
  }, [view, orders, orderErrors, ownSel]);

  const pendingMarks = useMemo(() => pendingMarksFor(view, orders, orderErrors), [orders, orderErrors, view]);
  const wingMarks = useMemo(() => wingMarksFor(view, orders, orderErrors, view ? airHeld[view.me] : undefined), [orders, orderErrors, view, airHeld]);
  // A rename queued this turn shows on the unit's map ribbon at once, as it does on its unit card.
  const drawnView = useMemo(() => {
    if (!view || !orders.some((o) => o.type === 'RenameUnit')) return view;
    return { ...view, units: view.units.map((u) => { const r = u.owner === view.me ? pendingRenameOrder(orders, u.id) : undefined; return r ? { ...u, name: r.name } : u; }) };
  }, [view, orders]);
  const campaigns = useMemo(() => campaignArrowsFor(view, orders), [orders, view]);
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
  const cityFocuses = useMemo(() => cityFocusesFor(view, orders), [view, orders]);
  const cityBuilds = useMemo(() => cityBuildsFor(view, orders), [view, orders]);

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
  const { placeOverlay, placeNote, placeRefusal } = usePlacePicker(view, selection, orders, orderErrors, hover?.hex);
  const { airOverlay, airShot, airForecast } = useAirPicker(client, view, selection, orders, orderErrors, hover?.hex, forecastTick, pingMode);

  // Battle forecast when hovering/inspecting an enemy (with a military unit selected, or showing combined queued attacks).
  const forecastTarget = pingMode ? undefined : activePreview?.target ?? touchInfo?.hex ?? hover?.hex;
  const { blockedShot, forecast, assault, combined, shotWhy, shotForecast, partners, attackView } = useBattlePreview(client, view, ownSel, forecastTarget, aim, orders, forecastTick, orderErrors);
  // The phone shell: tags on what the selected unit (or an aircraft aiming a strike) can hit, worked out once per
  // selection and order change (map/targetTags.ts); and the attack a tap aimed goes to the shell's forecast strip.
  const airPick = useGame((s) => s.air);
  const targetTags = useMemo((): DrawnTag[] | null => {
    if (!shell || !client || !view || pingMode || view.finished) return null;
    // A War declared this turn opens before the attacks resolve, so its targets are tagged too (#2099).
    const w = warForecast(client, view, orders ?? []);
    const tags = selection?.kind === 'air' && airPick.what === 'strike' && airPick.plane === selection.id ? strikeTags(w.view, selection.id, orders, w.forecast, w.assault)
      : ownSel && mode !== 'move' ? unitTags(w.view, ownSel, orders, w.forecast, w.assault) : [];
    return tags.length ? tags : null;
  }, [shell, client, view, ownSel, selection, airPick.what, airPick.plane, orders, mode, pingMode, forecastTick]); // eslint-disable-line react-hooks/exhaustive-deps
  const shellForecast = shell && !!activePreview && !previewPeace && !!forecast && !!ownSel && !!touchInfo && !touchInfo.context;
  // The open touch preview's note: its path line already says "N turn path." for this tile.
  const previewReinforcement = touchInfo && activePreview && !previewPeace && hexEq(activePreview.target, touchInfo.hex) && !blockedShot && aim !== 'ranged' && !pathInfo?.unreachable && pathInfo?.steps
    ? reinforcementAt(touchInfo.hex, true) : undefined;

  // Everything the draw loop reads, kept in a ref so the loop never re-subscribes.
  const frame = useRef({
    anchoringPreview: !!activePreview,
    view,
    selUnit,
    selection,
    pathInfo,
    pathAttack,
    pathDoomed: previewDoomed,
    pendingLines,
    pendingMarks,
    wingMarks,
    doomedUnits,
    campaigns,
    stops: [] as Hex[],
    cityFocuses,
    cityBuilds,
    rangedTiles,
    reachFrom: null as { pos: Hex; moves: number } | null,
    territoryOverlay,
    tileBuys,
    improveOverlay,
    placeOverlay,
    airOverlay,
    targetTags,
    goalPreview,
    hover,
    hoverSelect: false,
    pingArmed: pingMode,
    lens,
    lensTiles,
    overlays,
    yieldTiles: overlayTiles.yields,
    cues: null as { list: MapCue[]; start: number } | null,
    arrow: null as { from: Hex | null; to: Hex; start: number } | null,
    pings: livePings,
    anim,
    seat,
    reducedMotion,
    combatFx: { enabled: combatFx.enabled },
    celebration,
    siege,
  });
  const nextFrame = { anchoringPreview: !!activePreview, lens, lensTiles, overlays, yieldTiles: overlayTiles.yields, view: drawnView, selUnit, selection, pathInfo, pathAttack, pathDoomed: previewDoomed, pendingLines, pendingMarks, wingMarks, doomedUnits, campaigns, stops, cityFocuses, cityBuilds, rangedTiles, reachFrom, goalPreview, territoryOverlay, tileBuys, improveOverlay, placeOverlay, airOverlay, targetTags, hover, hoverSelect: intent === 'select', pingArmed: pingMode, cues, arrow, pings: livePings, anim, seat, reducedMotion, combatFx: { enabled: combatFx.enabled }, celebration, siege };
  // Redraw only when something the map draws changed: a render for a card or a panel leaves the canvas alone.
  // A change of the tile under the pointer alone repaints only the hover mark and the route (hoverClipBoxes).
  if (hoverOnlyChange(frame.current, nextFrame)) hoverDirty.current = true;
  else if (frameChanged(frame.current, nextFrame)) dirty.current = true;
  frame.current = nextFrame;

  // The panels that can cover a tile: a tile the player is sent to must be left clear of them.
  const hudObstacles = (canvas: HTMLCanvasElement, game: Element) => {
    const r = canvas.getBoundingClientRect();
    // The docked Settle legend floats above the minimap, outside the dock's bounds.
    // A pinned breakdown (the supply chip's Show on map) stays open over the map: what it shows lands beside it.
    // In the phone shell: its floating parts (.m-fl) and the advisor's line, which stays in its slot there.
    return [...game.querySelectorAll('.moment-lane, .report, .vp, .topbar, .d-chrome, .left-dock > *, .seatbar, .minimap, .minimap .lens-legend, .map-lenses, .m-fl, .m-menu-slot'), ...document.querySelectorAll(phone ? '.tip-bubble.tip-pinned, .advisor-card, .game .toast' : '.tip-bubble.tip-pinned')]
      .map((el) => el.getBoundingClientRect()).filter((b) => b.width && b.height)
      .map((b) => ({ left: b.left - r.left - 10, right: b.right - r.left + 10, top: b.top - r.top - 10, bottom: b.bottom - r.top + 10 }));
  };

  // The shell's chrome over the map, measured when target tags appear (and on a resize): tags keep out from under it.
  const tagKeepOut = useRef<{ left: number; top: number; right: number; bottom: number }[]>([]);
  useEffect(() => {
    if (!targetTags) { tagKeepOut.current = []; return; }
    const measure = () => {
      const canvas = canvasRef.current, game = canvas?.closest('.game');
      if (!canvas || !game) return;
      const r = canvas.getBoundingClientRect();
      const stats = [...game.querySelectorAll('.m-extras .stat')].map((el) => el.getBoundingClientRect()).filter((b) => b.width && b.height)
        .map((b) => ({ left: b.left - r.left, right: b.right - r.left, top: b.top - r.top, bottom: b.bottom - r.top }));
      tagKeepOut.current = [...hudObstacles(canvas, game).map((b) => ({ left: b.left + 6, right: b.right - 6, top: b.top + 6, bottom: b.bottom - 6 })), ...stats];
      dirty.current = true;
    };
    const raf = requestAnimationFrame(measure);
    window.addEventListener('resize', measure);
    return () => { cancelAnimationFrame(raf); window.removeEventListener('resize', measure); };
  }, [targetTags]); // eslint-disable-line react-hooks/exhaustive-deps

  // Center on focus requests; a `clear` request (a turn report line) settles on the nearest tile position no panel covers.
  useEffect(() => {
    if (!focus) return;
    appliedSeq.current = focus.seq;
    let p = hexToPixel(focus.hex, HEX_SIZE);
    const canvas = canvasRef.current, game = canvas?.closest('.game');
    if ((focus.clear || selection) && canvas && game) {
      const r = canvas.getBoundingClientRect(), zoom = cam.current.zoom;
      if (r.width && r.height) {
        const origin = { x: r.width / 2, y: r.height / 2 };
        const bounds = { left: 8, top: 8, right: r.width - 8, bottom: r.height - 8 }, obstacles = hudObstacles(canvas, game);
        // A small phone's clear band can be too short for the roomy margin: the tile itself in view still beats none.
        const visible = visibleTilePoint(origin, Math.max(selection ? 100 : 48, HEX_SIZE * zoom + 24), bounds, obstacles)
          ?? visibleTilePoint(origin, HEX_SIZE * zoom + 8, bounds, obstacles);
        if (visible) p = { x: p.x + (origin.x - visible.x) / zoom, y: p.y + (origin.y - visible.y) / zoom };
      }
    }
    const start = { ...cam.current };
    const t0 = performance.now();
    const step = (t: number) => {
      const k = Math.min(1, (t - t0) / 380);
      const e = 1 - Math.pow(1 - k, 3);
      cam.current.x = start.x + (p.x - start.x) * e;
      cam.current.y = start.y + (p.y - start.y) * e;
      dirty.current = true;
      if (k < 1) focusAnimation.current = requestAnimationFrame(step);
    };
    // First focus of a game snaps instead of flying across the planet.
    if (still || focus.seq <= 1 || (start.x === 0 && start.y === 0)) {
      cam.current.x = p.x;
      cam.current.y = p.y;
      dirty.current = true;
    } else focusAnimation.current = requestAnimationFrame(step);
    return () => cancelAnimationFrame(focusAnimation.current);
  }, [focus, still]);

  // The engagement queue (#2097): the camera glides to each of your fights in turn; Esc or a map click skips (queueCamera.ts).
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!anim || still || !canvas) return;
    return followQueue(anim, { canvas, cam: cam.current, glide: focusAnimation, redraw: () => { dirty.current = true; } });
  }, [anim, still]);

  // Fit entire map in viewport when Observer "Fit world" (F) is triggered.
  useEffect(() => {
    if (!fitWorldSeq) return;
    const v = useGame.getState().views?.[useGame.getState().seat];
    if (!v || !size.current.w || !size.current.h) return;
    cancelAnimationFrame(focusAnimation.current);
    const fitted = fitWorldCamera(worldBounds(v), size.current);
    cam.current.x = fitted.x;
    cam.current.y = fitted.y;
    cam.current.zoom = fitted.zoom;
    dirty.current = true;
  }, [fitWorldSeq]);

  // A click can open the left panel over its own unit. Once selection/focus motion settles,
  // reveal the unit and its adjacent destinations; resize follows the same measured HUD bounds.
  useEffect(() => {
    if (!selection || !view) return;
    const at = selection.kind === 'unit' ? view.units.find((u) => u.id === selection.id)?.pos
      : view.cities.find((c) => c.id === (selection.kind === 'air'
        ? view.aircraft?.find((p) => p.id === selection.id)?.city : selection.id))?.pos;
    const canvas = canvasRef.current, game = canvas?.closest('.game');
    if (!at || !canvas || !game) return;
    let timer: ReturnType<typeof setTimeout>;
    const reveal = () => {
      const r = canvas.getBoundingClientRect(), camera = cam.current;
      if (!r.width || !r.height) return;
      const world = hexToPixel(at, HEX_SIZE);
      const origin = { x: (world.x - camera.x) * camera.zoom + r.width / 2, y: (world.y - camera.y) * camera.zoom + r.height / 2 };
      const bounds = { left: 8, top: 8, right: r.width - 8, bottom: r.height - 8 };
      // A unit already off screen is one the player panned or jumped away from: a panel opening is no reason to fly back.
      if (origin.x < 0 || origin.y < 0 || origin.x > r.width || origin.y > r.height) return;
      const obstacles = hudObstacles(canvas, game);
      const tile = visibleTilePoint(origin, HEX_SIZE * camera.zoom + 12, bounds, obstacles);
      // A phone tap selects what is under the finger. While that tile is in view, keep it there, so the next tap
      // at the same spot reaches it again (a garrison first, then its city).
      if (phone && tile?.x === origin.x && tile.y === origin.y) return;
      const visible = visibleTilePoint(origin, Math.max(100, HEX_SIZE * camera.zoom * 2.5), bounds, obstacles) ?? tile;
      if (!visible) return;
      camera.x += (origin.x - visible.x) / camera.zoom;
      camera.y += (origin.y - visible.y) / camera.zoom;
      dirty.current = true;
    };
    const schedule = () => { clearTimeout(timer); timer = setTimeout(reveal, 420); };
    const observer = new ResizeObserver(schedule);
    observer.observe(canvas);
    for (const el of game.querySelectorAll('.left-dock, .unit-panel, .minimap, .map-lenses, .m-tray')) observer.observe(el);
    // The phone shell swaps its bottom surface for the same selection (the unit tray for the taller promotion tray,
    // later the forecast strip): watch the new tray too, and reveal again once it is in place.
    const shell = game.querySelector('.m-shell');
    const swaps = new MutationObserver(() => {
      for (const el of game.querySelectorAll('.m-tray')) observer.observe(el);
      schedule();
    });
    if (shell) swaps.observe(shell, { childList: true, attributes: true, attributeFilter: ['data-bottom'] });
    // Explicit map navigation wins over an outstanding layout nudge.
    const cancel = () => clearTimeout(timer);
    // A player already moving the mouse to the next click keeps the map still under the cursor.
    let aimFrom: Point | null = null;
    const aim = (e: PointerEvent) => {
      aimFrom ??= { x: e.clientX, y: e.clientY };
      if (Math.hypot(e.clientX - aimFrom.x, e.clientY - aimFrom.y) > 8) cancel();
    };
    canvas.addEventListener('pointermove', aim);
    canvas.addEventListener('pointerdown', cancel);
    canvas.addEventListener('wheel', cancel);
    canvas.addEventListener('keydown', cancel);
    schedule();
    return () => {
      clearTimeout(timer); observer.disconnect(); swaps.disconnect();
      canvas.removeEventListener('pointermove', aim);
      canvas.removeEventListener('pointerdown', cancel);
      canvas.removeEventListener('wheel', cancel);
      canvas.removeEventListener('keydown', cancel);
    };
  }, [selection?.kind, selection?.id, phone]);

  // Legendary moments keep their tile clear of the banner/report and live controls,
  // including after fonts or viewport sizes change.
  useEffect(() => {
    const moment = celebration.active;
    if (moment?.tier !== 'legendary' || !moment.at) return;
    const world = hexToPixel(moment.at, HEX_SIZE);
    let measureFrame = 0;
    const reveal = () => {
      const canvas = canvasRef.current, game = canvas?.closest('.game');
      if (!canvas || !game) return;
      const r = canvas.getBoundingClientRect();
      if (!r.width || !r.height) return;
      cancelAnimationFrame(focusAnimation.current);
      const start = { ...cam.current };
      const origin = { x: (world.x - start.x) * start.zoom + r.width / 2, y: (world.y - start.y) * start.zoom + r.height / 2 };
      const visible = visibleTilePoint(origin, Math.max(48, HEX_SIZE * start.zoom + 24),
        { left: 8, top: 8, right: r.width - 8, bottom: r.height - 8 }, hudObstacles(canvas, game));
      if (!visible) return;
      const target = { x: start.x + (origin.x - visible.x) / start.zoom, y: start.y + (origin.y - visible.y) / start.zoom };
      if (Math.abs(target.x - start.x) + Math.abs(target.y - start.y) < .5) return;
      const t0 = performance.now();
      const step = (t: number) => {
        const k = still ? 1 : Math.min(1, (t - t0) / 380);
        const ease = 1 - (1 - k) ** 3;
        cam.current.x = start.x + (target.x - start.x) * ease;
        cam.current.y = start.y + (target.y - start.y) * ease;
        dirty.current = true;
        if (k < 1) focusAnimation.current = requestAnimationFrame(step);
      };
      step(t0);
    };
    const schedule = () => { cancelAnimationFrame(measureFrame); measureFrame = requestAnimationFrame(reveal); };
    const observer = new ResizeObserver(schedule);
    const game = canvasRef.current?.closest('.game');
    for (const el of game?.querySelectorAll('.map-canvas, .moment-lane, .report') ?? []) observer.observe(el);
    schedule();
    return () => { observer.disconnect(); cancelAnimationFrame(measureFrame); cancelAnimationFrame(focusAnimation.current); };
  }, [celebration.active, celebration.holding, focus, still]);

  // On a phone the tapped tile's card (Confirm move, attack) always stands in one place, at the foot above the turn
  // bar where the thumb is; the map glides once so the tapped tile stays in view above it, never under it.
  const touchKey = phone && touchInfo ? `${touchInfo.hex.q},${touchInfo.hex.r}` : null;
  useEffect(() => {
    if (!touchKey || !touchInfo) return;
    const world = hexToPixel(touchInfo.hex, HEX_SIZE);
    const frameId = requestAnimationFrame(() => {
      const canvas = canvasRef.current, game = canvas?.closest('.game'), card = inspectorRef.current;
      // The phone shell shows an aimed attack on its forecast strip, not this card: the strip is among the HUD's obstacles.
      if (!canvas || !game) return;
      const r = canvas.getBoundingClientRect(), b = card?.getBoundingClientRect();
      if (!r.width || !r.height) return;
      const start = { ...cam.current };
      const origin = { x: (world.x - start.x) * start.zoom + r.width / 2, y: (world.y - start.y) * start.zoom + r.height / 2 };
      const obstacles = [...hudObstacles(canvas, game), ...(b ? [{ left: b.left - r.left - 10, right: b.right - r.left + 10, top: b.top - r.top - 10, bottom: b.bottom - r.top + 10 }] : [])];
      const visible = visibleTilePoint(origin, HEX_SIZE * start.zoom + 8, { left: 8, top: 8, right: r.width - 8, bottom: r.height - 8 }, obstacles);
      if (!visible) return;
      const target = { x: start.x + (origin.x - visible.x) / start.zoom, y: start.y + (origin.y - visible.y) / start.zoom };
      if (Math.abs(target.x - start.x) + Math.abs(target.y - start.y) < .5) return;
      cancelAnimationFrame(focusAnimation.current);
      const t0 = performance.now();
      const step = (t: number) => {
        const k = still ? 1 : Math.min(1, (t - t0) / 300);
        const ease = 1 - (1 - k) ** 3;
        cam.current.x = start.x + (target.x - start.x) * ease;
        cam.current.y = start.y + (target.y - start.y) * ease;
        dirty.current = true;
        if (k < 1) focusAnimation.current = requestAnimationFrame(step);
      };
      step(t0);
    });
    return () => cancelAnimationFrame(frameId);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [touchKey]);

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
      size.current = { w: r.width, h: r.height, dpr };
      for (const layer of [canvas, flightRef.current!]) {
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
    const offRelief = onReliefLoad(() => (dirty.current = true));
    const offImprovementArt = onImprovementArtLoad(() => (dirty.current = true));
    const offLandmarkArt = onLandmarkArtLoad(() => (dirty.current = true));
    const offWonderArt = onWonderArtLoad(() => (dirty.current = true));
    const offWaterArt = onWaterArtLoad(() => (dirty.current = true));
    void document.fonts?.ready.then(() => (dirty.current = true));
    // Where a tile is in the viewport, for DOM overlays that point at the map (the advisor's ring).
    setMapProjector((h: Hex) => {
      const canvas = canvasRef.current;
      if (!canvas) return null;
      const rect = canvas.getBoundingClientRect(), p = hexToPixel(h, HEX_SIZE), c = visibleCamera();
      return { x: rect.left + (p.x - c.x) * c.zoom + size.current.w / 2, y: rect.top + (p.y - c.y) * c.zoom + size.current.h / 2, radius: HEX_SIZE * c.zoom };
    });
    // Debug/testing hook: where a hex is on screen (CSS pixels, relative to the canvas).
    (window as unknown as { legatumMap: unknown }).legatumMap = {
      toScreen: (h: Hex) => {
        const p = hexToPixel(h, HEX_SIZE);
        const c = visibleCamera();
        return { x: (p.x - c.x) * c.zoom + size.current.w / 2, y: (p.y - c.y) * c.zoom + size.current.h / 2 };
      },
      /** Frame timing: { frames, drawMs, maxMs, workMs } since the last reset(). */
      perf,
      /** Terrain chunk bookkeeping after the last draw: cached, renders so far, visible chunks missing or stale. */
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
      /** The phone shell's target tags as last built (map/targetTags.ts): each target's hex, text and tone, or null. */
      get targetTags() { return frame.current.targetTags; },
      camera: cam.current,
      redraw: () => (dirty.current = true),
      /** Dev switch for the territory border look (`current`, `a`, `b`, `c`); also `?borders=` in the URL. */
      setBorderVariant: (v: BorderVariant) => { setBorderVariant(v); dirty.current = true; },
    };
    // A look change swaps the map palette: redraw.
    const unregister = registerMapCamera({
      viewport: () => ({ ...visibleCamera(), w: size.current.w, h: size.current.h }),
      center: (x, y, smooth) => {
        cancelZoom();
        cancelAnimationFrame(focusAnimation.current);
        if (!smooth || motionStill(frame.current.reducedMotion, frame.current.combatFx.enabled)) {
          cam.current.x = x;
          cam.current.y = y;
          dirty.current = true;
          return;
        }
        const from = { x: cam.current.x, y: cam.current.y };
        if (Math.hypot(x - from.x, y - from.y) < 1) {
          cam.current.x = x;
          cam.current.y = y;
          dirty.current = true;
          return;
        }
        const t0 = performance.now();
        const dur = 200;
        const step = (now: number) => {
          const k = Math.min(1, (now - t0) / dur);
          const e = 1 - Math.pow(1 - k, 3);
          cam.current.x = from.x + (x - from.x) * e;
          cam.current.y = from.y + (y - from.y) * e;
          dirty.current = true;
          if (k < 1) focusAnimation.current = requestAnimationFrame(step);
        };
        focusAnimation.current = requestAnimationFrame(step);
      },
    });
    return () => {
      cancelZoom();
      setMapProjector(null);
      unregister();
      offCityArt();
      offRelief();
      offImprovementArt();
      offLandmarkArt();
      offWonderArt();
      offWaterArt();
      ro.disconnect();
      cancelAnimationFrame(resizeFrame);
    };
  }, []);

  // Compass: keep clear of panels and the labels actually drawn in the current frame.
  // Panel rects are updated when panels mount, resize, or toggle rather than polled on an interval.
  const placeCompass = () => {
    const el = compassRef.current;
    const v = frame.current.view;
    if (!el || !v) return;
    // The phone shell's Turn medallion and notices hold the corner: the rose may step up past them a short way (#2131).
    const shell = !!el.closest('.game')?.querySelector('.m-shell');
    const { x, y, covered } = compassPlace(worldBounds(v), visibleCamera(), size.current.w, size.current.h, [...panels.current, ...labels.current], undefined, shell ? COMPASS_CLIMB : 0);
    const transform = `translate(${Math.round(x)}px, ${Math.round(y)}px)`;
    if (el.style.transform !== transform) el.style.transform = transform;
    if (el.classList.contains('covered') !== covered) el.classList.toggle('covered', covered);
  };
  useEffect(() => {
    const wrap = wrapRef.current;
    if (!wrap) return;
    // The phone shell's top row (.m-top) too: a range ring's label or the compass never sits under it. Its floating
    // chrome (.m-fl) keeps the rose out from under it: the Turn medallion and a notice are corner pieces it may step up
    // past; a tray or sheet fades it (#2131).
    const selector = '.game .panel, .game .vp, .game .report, .map-lenses, .advisor-card, .topbar, .d-chrome, .m-top, .m-shell .m-fl';
    const sample = () => {
      const o = wrap.getBoundingClientRect();
      panels.current = [...document.querySelectorAll(selector)].map((e) => {
        const r = e.getBoundingClientRect();
        return { x: r.left - o.left, y: r.top - o.top, w: r.width, h: r.height, climb: e.matches('.m-turn, .m-notes > *') };
      });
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
    let lastSmoulder = 0;
    let lastFonts = -1;
    let reported = '';
    let lastCam = { x: NaN, y: NaN, zoom: NaN };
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
    // Idle life's clock, and where it painted last (an idle tick repaints those boxes and the new ones).
    let lastIdleT = 0;
    let lastIdleBoxes: Rect[] = [];
    // Where the last frame drew the hover mark and the route preview.
    let lastHoverBoxes: Rect[] = [];
    let lastBannerCovers: Rect[] = [];
    let lastFullT = 0;
    let flightDrawn = false;
    // Whether the last drawn frame had anything for idle life to move (water glints) in view.
    let idleInView = true;
    let spriteIdleInView = false;
    // The last frame left terrain chunks to paint and nothing else to draw (see `stepTerrain`).
    let terrainWaiting = false;
    // Resolve opt-in spritesheet experiment config once per mount so default-off static frames do zero extra work.
    const spriteCfg = resolveUnitSpriteConfig();
    const spriteEnabled = spriteCfg.mode !== 'off';
    const loop = (t: number) => {
      raf = requestAnimationFrame(loop);
      if (typeof document !== 'undefined' && document.hidden) return;
      const f = frame.current;
      if (!f.view) return;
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
      const fogRevealLive = !still && activeFogs.length > 0;
      const fogRevealClean = lastFogBoxes.length > 0 && !fogRevealLive;
      const plan = !still ? f.anim?.plan ?? null : null;
      const fxT = plan && f.anim ? animT : -1;
      const fxRunning = !!plan && fxLive(plan, fxT);
      // Map animations Off is the reduced-motion map: units step straight to where they ended.
      // Payoff moments (momentFx.ts) on the same speed-scaled clock as the combat playback.
      const mplan = !still ? f.anim?.moments ?? null : null;
      const mT = mplan && f.anim ? animT : -1;
      const momentsRunning = !!mplan && momentsLive(mplan, mT);
      const glideRunning = !plan && !still && !!f.anim && f.anim.paths.size > 0 && animT < f.anim.duration + 50;
      const animating = fxRunning || momentsRunning || glideRunning;
      const pulse = !still && !!f.selection && t - lastPulse > 33;
      const cueDelay = plan ? (hex: Hex) => plan.cueDelay.get(`${hex.q},${hex.r}`) ?? 0 : undefined;
      const cueSpan = CUE_HOLD_MS + CUE_FADE_MS + 100 + (plan ? Math.max(0, ...plan.cueDelay.values()) : 0);
      // When combat playback is active, evaluate battle cues on the same rate-scaled clock as `plan.cueDelay`
      // so damage/destroyed tags pop in on impact even at 2×/4× speed or across mid-combat speed changes.
      const cueElapsed = f.cues ? (plan && f.anim ? animT : t - f.cues.start) : 0;
      const cueLive = !!f.cues && cueElapsed < cueSpan;
      const arrowLive = !!f.arrow && t - f.arrow.start < ARROW_HOLD_MS + ARROW_FADE_MS + 100;
      // A captured city's celebration waits for the capture in the playback (the taker's unit arriving), not before it.
      // A founded city's or a finished building's celebration waits for its moment on the map too.
      const at = f.celebration.active?.at;
      const capT = at && f.anim ? (plan ? captureTime(plan, at) : null) ?? (mplan ? momentTime(mplan, at) : null) : null;
      // On the playback clock (speed-scaled, and waiting while the playback is held for its sprite sheets).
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
      const celebrating = !still && !!f.celebration.active && t - celebStarted < EFFECT_MS + 50;
      // One full unclipped frame after any full-frame animation/effect ends so movement reach
      // (suppressed while unitPos.size > 0) and cleared overlays repaint across the whole map.
      const fullMotion = animating || celebrating || cueLive || arrowLive || pingLive || ribbonLive;
      const motionEnding = fullMotionEnding(hadFullMotion, fullMotion);
      hadFullMotion = fullMotion;
      const siegePulse = !still && f.siege.size > 0 && t - lastPulse > 33;
      // Idle life (idleLife.ts) redraws the map a few times a second, never every frame, with map animations on.
      const idleLife = !still;
      const spriteIdleActive = idleLife && spriteEnabled && spriteCfg.idle && spriteIdleInView;
      const idleTick = idleLife && (idleInView || spriteIdleActive) && t - lastIdle > 1000 / IDLE_FPS;
      if (idleTick) lastIdle = t;
      // Damaged cities smoulder while Map animations are on (about 20 frames a second is enough for smoke).
      let smoulderTick = false;
      if (!still && t - lastSmoulder > 50) {
        lastSmoulder = t;
        smoulderTick = hasVisibleSmoulder(f.view.cities, cam.current, size.current.w, size.current.h);
      }
      const hoverMoved = hoverDirty.current && !dirty.current;
      if (!dirty.current && !hoverMoved && !animating && !motionEnding && !pulse && !cueLive && !arrowLive && !pingLive && !ribbonLive && !celebrating && !orderConfirmLive && !confirmClean && !fogRevealLive && !fogRevealClean && !siegePulse && !smoulderTick && !idleTick) {
        // Only the terrain wants this frame: paint a stage of it and draw the map once a chunk is whole. Redrawing
        // the whole map for every stage cost a slow machine more than the painting did.
        if (!terrainWaiting || !stepTerrain()) return;
        dirty.current = true;
      }
      terrainWaiting = false;
      if (pulse || siegePulse) lastPulse = t;
      // Nothing but the ambient motion wants a frame (the selection pulse, a siege ring breathing, a damaged city's
      // smoke, idle life): repaint just their boxes, with the rest of the map's clock held. A full redraw of a crowded
      // late-game map 20 to 30 times a second only for these kept the main thread busy and made hover and clicks lag.
      // The pointer reaching a new tile is the same kind of frame: the old and new hover marks and routes are a few boxes.
      // WebGPU discards the presented texture. Only a fresh draw in this
      // same animation callback can be composited into an observer video.
      const recording3d = !!surface.current && canvas.hasAttribute('data-map-recording');
      const pulseOnly = !recording3d && !(spriteIdleActive && idleTick) && (pulse || siegePulse || smoulderTick || idleTick || hoverMoved || orderConfirmLive || confirmClean || fogRevealLive || fogRevealClean) && !dirty.current && !animating && !motionEnding && !cueLive && !arrowLive && !pingLive && !ribbonLive && !celebrating
        && (!pulse || !!lastRing) && (!(siegePulse || smoulderTick) || lastAmbient.length > 0);
      const drawT = pulseOnly ? lastFullT : t;
      if (!pulseOnly) lastFullT = t;
      // Idle life keeps its own clock: it moves on a full frame or an idle tick, and holds through the other clipped frames.
      const idleT = !pulseOnly || idleTick ? t : lastIdleT;
      lastIdleT = idleT;
      const idleNow = !idleLife ? [] : idleTick || !pulseOnly ? idleClipBoxes(f.view, cam.current, size.current.w, size.current.h, idleT) : lastIdleBoxes;
      const confirmNow = orderConfirmLive ? orderConfirmClipBoxes(activeConfirms, cam.current, size.current.w, size.current.h) : [];
      const fogNow = fogRevealLive ? fogRevealClipBoxes(activeFogs, cam.current, size.current.w, size.current.h) : [];
      const hoverNow = hoverClipBoxes({ view: f.view, cam: cam.current, width: size.current.w, height: size.current.h, hover: f.hover?.hex ?? null,
        path: f.pathInfo?.steps ?? null, pathRisk: f.pathInfo?.risk?.hex ?? null, pathUnreachable: f.pathInfo?.unreachable ?? null,
        selectedUnit: f.selection?.kind === 'unit' ? f.selection.id : null, pendingMarks: f.pendingMarks });
      // Hovering/unhovering a unit behind a city banner changes the whole banner's opacity: repaint any touched banner in full.
      const hoverBanners = hoverMoved ? lastBannerCovers
        .filter((b) => [...lastHoverBoxes, ...hoverNow].some((h) => h.x < b.x + b.w && h.x + h.w > b.x && h.y < b.y + b.h && h.y + h.h > b.y))
        .map((b) => ({ x: b.x - 16, y: b.y - 16, w: b.w + 32, h: b.h + 32 })) : [];
      const clipBoxes = pulseOnly ? ambientClipRects(lastRing, [...lastAmbient, ...(idleTick ? [...lastIdleBoxes, ...idleNow] : []), ...(orderConfirmLive || confirmClean ? [...lastConfirmBoxes, ...confirmNow] : []), ...(fogRevealLive || fogRevealClean ? [...lastFogBoxes, ...fogNow] : []), ...(hoverMoved ? [...lastHoverBoxes, ...hoverNow, ...hoverBanners] : [])], size.current.dpr) : [];
      lastIdleBoxes = idleNow;
      lastConfirmBoxes = confirmNow;
      lastFogBoxes = fogNow;
      lastHoverBoxes = hoverNow;
      hoverDirty.current = false;
      dirty.current = false;
      clampCamera(cam.current, f.view, size.current.w, size.current.h);
      let unitPos = new Map<number, { x: number; y: number }>();
      let unitShift: Map<number, { x: number; y: number }> | undefined;
      let unitMotion: Map<number, FxUnitMotion> | undefined;
      let ghosts: FxGhost[] | undefined;
      // Marching (momentFx.ts): a stride in the step and dust off the heels, with map animations on.
      let march: Map<number, March> | undefined;
      const marching = !still;
      if (plan && fxRunning) {
        const u = fxUnits(plan, fxT, spriteEnabled);
        unitPos = u.pos; unitShift = u.shift; ghosts = u.ghosts; unitMotion = u.motion;
        if (marching) {
          march = new Map();
          for (const [id, steps] of plan.moves) {
            const m = marchOf((tt) => stepPos(steps, tt), fxT, steps.findIndex((s) => fxT >= s.t0 && fxT <= s.t1) >= 0);
            if (m) march.set(id, m);
          }
        }
      } else if (!plan && f.anim && animating) {
        const k = Math.min(1, Math.max(0, animT / f.anim.duration));
        const e = k < 0.5 ? 2 * k * k : 1 - Math.pow(-2 * k + 2, 2) / 2;
        if (spriteEnabled) unitMotion = new Map();
        for (const [id, path] of f.anim.paths) {
          if (path.length < 2) continue;
          const pos = e * (path.length - 1);
          const i = Math.min(path.length - 2, Math.floor(pos));
          const fr = pos - i;
          const a = hexToPixel(path[i], HEX_SIZE);
          const b = hexToPixel(path[i + 1], HEX_SIZE);
          unitPos.set(id, { x: a.x + (b.x - a.x) * fr, y: a.y + (b.y - a.y) * fr });
          if (unitMotion && k > 0 && k < 1) {
            unitMotion.set(id, glideMoveMotion(a, b, animT));
          }
        }
        if (marching && k > 0 && k < 1) {
          const anim = f.anim;
          march = new Map();
          for (const [id, path] of anim.paths) {
            if (path.length < 2) continue;
            const at = (tt: number) => {
              const kk = Math.min(1, Math.max(0, tt / anim.duration));
              const ee = kk < 0.5 ? 2 * kk * kk : 1 - Math.pow(-2 * kk + 2, 2) / 2;
              const pos = ee * (path.length - 1);
              const i = Math.min(path.length - 2, Math.floor(pos));
              const a = hexToPixel(path[i], HEX_SIZE), b = hexToPixel(path[i + 1], HEX_SIZE);
              return { x: a.x + (b.x - a.x) * (pos - i), y: a.y + (b.y - a.y) * (pos - i) };
            };
            const m = marchOf(at, animT, true);
            if (m) march.set(id, m);
          }
        }
      }
      const gift = f.celebration.active;
      if (!still && gift?.at && gift.scout) {
        const k = Math.min(1, Math.max(0, (t - celebStarted) / FLIGHT_MS));
        const e = 1 - Math.pow(1 - k, 3);
        const a = hexToPixel(gift.at, HEX_SIZE), b = hexToPixel(gift.scout.to, HEX_SIZE);
        unitPos.set(gift.scout.unit, { x: a.x + (b.x - a.x) * e, y: a.y + (b.y - a.y) * e });
      }
      if (pulseOnly) {
        perf.partialFrames++;
        ctx.save();
        ctx.setTransform(1, 0, 0, 1, 0, 0);
        ctx.beginPath();
        for (const box of clipBoxes) ctx.rect(box.x, box.y, box.w, box.h);
        ctx.clip();
      }
      const input: RenderInput = {
        view: f.view,
        cam: cam.current,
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
        selectedUnit: f.selection?.kind === 'unit' ? f.selection.id : null,
        selectedAir: f.selection?.kind === 'air' ? f.selection.id : null,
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
        campaigns: f.campaigns,
        routeStops: f.stops,
        cityFocuses: f.cityFocuses,
        cityBuilds: f.cityBuilds,
        cues: f.cues ? cuesAt(plan?.intercepts?.length ? f.cues.list.filter((c) => !c.air) : f.cues.list, cueElapsed, still, cueDelay) : [],
        pings: pingMarks,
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
        targetTags: f.targetTags,
        tagKeepOut: f.targetTags ? tagKeepOut.current : undefined,
        unitPos,
        unitShift,
        unitMotion,
        spriteMode: spriteCfg.mode,
        spriteIdle: spriteCfg.idle,
        ghosts,
        march,
        idle: idleLife,
        fx: plan && fxRunning ? { plan, t: fxT } : null,
        moments: mplan && momentsRunning ? { plan: mplan, t: mT, hold: holdAt(mplan, mT) } : null,
        ambientT: still ? null : t,
        idleT,
        seatColor: mapPlayerColor(f.view?.me),
        siege: f.siege,
        reducedMotion: still,
      };
      // A clipped frame only repaints marks. Surface lifecycle changes and
      // camera moves always request a full frame.
      const underlay = pulseOnly ? canvas.dataset.mapMode === '3d' : surface.current?.(input) ?? false;
      if (underlay === 'defer') {
        // No clip or pixels have changed on a deferred full frame. Redraw
        // both layers at the latest camera and playback time on the next tick.
        dirty.current = true;
        return;
      }
      const { pending, labelRects, bannerRects, bannerHits: hits, liftedHits: lifted, idle: idleSeen, spriteIdle: spriteIdleSeen, ring, ambient, ribbonIds } = draw(ctx, input, underlay);
      if (!pulseOnly) presented.current = underlay ? { ...cam.current } : null;
      // Tell the minimap where the map looks, only when that changed.
      const where = `${cam.current.x},${cam.current.y},${cam.current.zoom},${size.current.w},${size.current.h}`;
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
          const origin = { x: (from.x - cam.current.x) * cam.current.zoom + w / 2 + flight.x, y: (from.y - cam.current.y) * cam.current.zoom + h / 2 + flight.y };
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
      labels.current = labelRects;
      idleInView = idleSeen;
      spriteIdleInView = !!spriteIdleSeen;
      banners.current = bannerRects ?? [];
      bannerHits.current = hits ?? [];
      liftedHits.current = lifted ?? [];
      const c = cam.current;
      const camMoved = c.x !== lastCam.x || c.y !== lastCam.y || c.zoom !== lastCam.zoom;
      if (!pulseOnly || camMoved) placeCompass();
      if (camMoved) {
        lastCam = { x: c.x, y: c.y, zoom: c.zoom };
        placeInspector.current?.();
      }
      // Terrain chunks still rendering, or fonts and icons arriving: keep drawing.
      // A clipped frame that finished a chunk, or settled on another zoom level, has shown it in its boxes only.
      if (fontEpoch() !== lastFonts || (pulseOnly && terrainLanded())) dirty.current = true;
      if (pending) terrainWaiting = true;
      lastFonts = fontEpoch();
    };
    // Do not call preventDefault() on Canvas 2D `contextlost`: canceling it disables automatic restoration.
    const onContextRestored = () => {
      recoverTerrainCaches(true);
      dirty.current = true;
    };
    const onVisibilityChange = () => {
      if (document.hidden) return;
      const lost = typeof (ctx as CanvasRenderingContext2D & { isContextLost?: () => boolean }).isContextLost === 'function'
        && (ctx as CanvasRenderingContext2D & { isContextLost?: () => boolean }).isContextLost!();
      if (recoverTerrainCaches(lost) || lost) dirty.current = true;
    };
    canvas.addEventListener('contextrestored', onContextRestored);
    document.addEventListener('visibilitychange', onVisibilityChange);
    raf = requestAnimationFrame(loop);
    paintRecording.current = () => {
      cancelAnimationFrame(raf);
      loop(performance.now());
    };
    return () => {
      paintRecording.current = null;
      cancelAnimationFrame(raf);
      canvas.removeEventListener('contextrestored', onContextRestored);
      document.removeEventListener('visibilitychange', onVisibilityChange);
    };
  }, []);

  // Keyboard panning.
  useEffect(() => {
    const keys = new Set<string>();
    let raf = 0;
    const stop = () => {
      keys.clear();
      cancelAnimationFrame(raf);
    };
    const tick = () => {
      // Focus or an overlay may change while a pan key is still held down.
      if (!gameplayFocusAllowed(document.activeElement, 'arrowup')) { stop(); return; }
      const sp = 14 / cam.current.zoom;
      if (keys.has('w') || keys.has('arrowup')) cam.current.y -= sp;
      if (keys.has('s') || keys.has('arrowdown')) cam.current.y += sp;
      if (keys.has('a') || keys.has('arrowleft')) cam.current.x -= sp;
      if (keys.has('d') || keys.has('arrowright')) cam.current.x += sp;
      dirty.current = true;
      if (keys.size) raf = requestAnimationFrame(tick);
    };
    const panKeys = ['w', 'a', 's', 'd', 'arrowup', 'arrowdown', 'arrowleft', 'arrowright'];
    const down = (e: KeyboardEvent) => {
      if (!gameplayKeyAllowed(e)) return;
      const k = e.key.toLowerCase();
      if (!panKeys.includes(k)) return;
      e.preventDefault();
      if (!keys.size) raf = requestAnimationFrame(tick);
      keys.add(k);
    };
    const up = (e: KeyboardEvent) => {
      keys.delete(e.key.toLowerCase());
      if (!keys.size) stop();
    };
    const focusChanged = () => { if (!gameplayFocusAllowed(document.activeElement, 'arrowup')) stop(); };
    window.addEventListener('keydown', down);
    window.addEventListener('keyup', up);
    window.addEventListener('blur', stop);
    window.addEventListener('focusin', focusChanged);
    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener('keydown', down);
      window.removeEventListener('keyup', up);
      window.removeEventListener('blur', stop);
      window.removeEventListener('focusin', focusChanged);
    };
  }, []);

  // Delay the tile info card so it doesn't flicker while sweeping the mouse.
  useEffect(() => {
    setTileHoverReady(false);
    if (!hover) return;
    const t = setTimeout(() => setTileHoverReady(true), 650);
    return () => clearTimeout(t);
  }, [hover?.hex.q, hover?.hex.r]); // eslint-disable-line react-hooks/exhaustive-deps

  const hexAtScreen = (sx: number, sy: number): Hex => {
    const w = screenToWorld(visibleCamera(), size.current.w, size.current.h, sx, sy);
    return pixelToHex(w.x, w.y, HEX_SIZE);
  };
  // What a click or hover at a screen point acts on: a token raised clear of a banner (its head pokes
  // above its own hex) wins first, then the hex underneath (except while picking a tile or a plane's target).
  // City title banners are full pass-through so overhanging banners never capture clicks, orders, or hover.
  const targetAtScreen = (sx: number, sy: number): Hex => {
    if (pickerOpen()) return hexAtScreen(sx, sy);
    return liftedHits.current.findLast(({ rect: r }) => sx >= r.x && sx <= r.x + r.w && sy >= r.y && sy <= r.y + r.h)?.hex
      ?? hexAtScreen(sx, sy);
  };

  const local = (e: { clientX: number; clientY: number }) => {
    const r = canvasRef.current!.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };

  const effectiveMinZoom = () => {
    const s = useGame.getState();
    const v = s.views?.[s.seat];
    if (!v || !size.current.w || !size.current.h) return MIN_ZOOM;
    return Math.min(MIN_ZOOM, fitWorldCamera(worldBounds(v), size.current).zoom);
  };

  const zoomAt = (sx: number, sy: number, factor: number, smooth = false) => {
    cancelAnimationFrame(focusAnimation.current);
    const base = zoomAnim.current?.target ?? cam.current;
    const target = zoomCamera(base, size.current, { x: sx, y: sy }, { x: sx, y: sy }, factor, effectiveMinZoom());
    if (!smooth || motionStill(frame.current.reducedMotion, frame.current.combatFx.enabled)) {
      cancelZoom();
      Object.assign(cam.current, target);
      dirty.current = true;
      return;
    }
    const from: Camera = { ...cam.current };
    cancelZoom();
    const started = performance.now();
    const dur = 120;
    const state = { raf: 0, from, target, started };
    zoomAnim.current = state;
    const step = (now: number) => {
      if (zoomAnim.current !== state) return;
      const k = Math.min(1, (now - state.started) / dur);
      const e = 1 - Math.pow(1 - k, 3);
      cam.current.x = state.from.x + (state.target.x - state.from.x) * e;
      cam.current.y = state.from.y + (state.target.y - state.from.y) * e;
      cam.current.zoom = state.from.zoom + (state.target.zoom - state.from.zoom) * e;
      dirty.current = true;
      if (k < 1) state.raf = requestAnimationFrame(step);
      else zoomAnim.current = null;
    };
    state.raf = requestAnimationFrame(step);
  };

  const clickHex = (h: Hex, allowRanged = true) => {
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
    if (pickerClick(h, shell)) return;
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
      s.select(null);
      return;
    }
    const cur = s.selection;
    const idx = cur ? cands.findIndex((c) => c.kind === cur.kind && c.id === cur.id) : -1;
    s.select(cands[(idx + 1) % cands.length]);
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

  const touchHex = (point: Point, context: boolean) => {
    // The phone shell: tapping the same spot again confirms the preview even after the map glided under the finger.
    const again = !context && shell && tapPreview && retapsPreview(previewTap.current, point, cam.current);
    const hex = again ? tapPreview.target : targetAtScreen(point.x, point.y);
    const s = useGame.getState();
    const v = s.views?.[s.seat];
    if (!v || s.busy || tileIndex(hex, v.width, v.height) < 0) { clearTouch(); return; }
    const unit = selectedOwnUnit();
    // Touch selects another own unit, but an empty own city remains a move destination.
    const selectsUnit = pointerIntent(v, unit, hex, s.mode) === 'select'
      && v.units.some((u) => u.owner === v.me && u.id !== unit?.id && hexEq(u.pos, hex));
    const result = selectsUnit ? { action: 'select' as const }
      : tapOrder(tapPreview, unit ? { unit: unit.id, seat: s.seat, turn: v.turn, mode: s.mode } : null, unit?.pos ?? null, hex);
    setHover(null);
    if (result.action !== 'select') {
      lastTap.current = null;
      // The phone shell: a tap on an empire at Peace asks about War at once, with the war plate (what it costs, who
      // joins), never a tile card; the attack goes in with the declaration (02-spec.md, "Attack and the forecast").
      const war = result.action === 'preview' && !context && shell && unit?.military ? peaceTapAsksWar(v, s.orders[s.seat] ?? [], unit, hex, s.mode === 'ranged') : null;
      if (war) {
        clearTouch();
        // A unit that fights only at range shoots, as it would once the War is on (moveSelected's shootsOnTap rule).
        if (war === 'shot') rangedSelected(hex); else confirmOrder(result.order);
        return;
      }
      if (result.action === 'confirm' && !context) confirmOrder(result.order);
      else {
        if (!context) feel.preview();
        previewTap.current = { point, cam: { ...cam.current } };
        setTapPreview(result.order);
        setTouchInfo({ hex, context, placement: phone || point.y <= size.current.h / 2 ? 'bottom' : 'top' });
      }
      return;
    }
    const tap = { point, time: performance.now() };
    // While a tile is being placed or bought, a second tap on the tile confirms it (tilePickers.ts): it never zooms.
    if (!context && !s.place && isDoubleTap(lastTap.current, tap)) {
      zoomAt(point.x, point.y, 1.5);
      clearTouch();
      lastTap.current = null;
      return;
    }
    lastTap.current = context ? null : tap;
    setTapPreview(null);
    if (s.mode === 'normal' && lens === 'settle' && siteAt(hex)) {
      // Inspect occupied sites too, without cycling away from the selected Settler.
      setTouchInfo({ hex, context, placement: phone || point.y <= size.current.h / 2 ? 'bottom' : 'top' });
      return;
    }
    // Long-press inspects without executing a ranged order or cycling away from the selected unit.
    if (!context) clickHex(hex, false);
    setTouchInfo(context || !phone ? { hex, context, placement: phone || point.y <= size.current.h / 2 ? 'bottom' : 'top' } : null);
  };

  const stepGesture = (event: GestureEvent) => {
    if (event.type === 'down') cancelZoom();
    const result = gestureStep(gesture.current, event, cam.current, size.current, effectiveMinZoom());
    gesture.current = result.state;
    // Only a camera that moved needs a redraw: a plain mouse move over the map changes nothing drawn by itself.
    const c = cam.current;
    if (result.camera.x !== c.x || result.camera.y !== c.y || result.camera.zoom !== c.zoom) dirty.current = true;
    Object.assign(c, result.camera);
    if (result.state.phase !== 'pending' || result.state.contacts.length !== 1) {
      if (holdTimer.current) clearTimeout(holdTimer.current);
    }
    if (result.state.phase === 'pan' || result.state.phase === 'pinch') {
      lastTap.current = null;
      clearTouch();
      setHover(null);
    }
    if (result.state.phase === 'path') {
      const point = result.state.contacts[0]?.point;
      if (point) setDragTarget(hexAtScreen(point.x, point.y));
    }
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
      clearTouch();
      const hex = targetAtScreen(intent.point.x, intent.point.y);
      if (mode === 'normal' && lens === 'settle' && siteAt(hex)) {
        setTouchInfo({ hex, context: false, placement: phone || intent.point.y <= size.current.h / 2 ? 'bottom' : 'top' });
      } else clickHex(hex, true);
    } else touchHex(intent.point, false);
  };

  const onPointerDown = (e: React.PointerEvent<HTMLCanvasElement>) => {
    cancelAnimationFrame(focusAnimation.current);
    canvasRef.current?.focus({ preventScroll: true });
    lastPointerType.current = e.pointerType || 'mouse';
    const point = local(e);
    e.currentTarget.setPointerCapture(e.pointerId);
    const u = selectedOwnUnit();
    stepGesture({ type: 'down', id: e.pointerId, point, kind: lastPointerType.current, button: e.button,
      pathDrag: e.button === 0 && !!u && hexEq(u.pos, hexAtScreen(point.x, point.y)) && useGame.getState().mode === 'normal' });
    if (holdTimer.current) clearTimeout(holdTimer.current);
    if (lastPointerType.current !== 'mouse' && gesture.current.contacts.length === 1) {
      holdTimer.current = setTimeout(() => stepGesture({ type: 'hold' }), LONG_PRESS_MS);
    }
  };

  // The map re-renders (and redraws) only when the hovered tile changes, never for each pixel the mouse
  // moves inside it: on a crowded late-game map that per-pixel work made hover and clicks lag.
  const updateMouseHover = (point: Point) => {
    const h = targetAtScreen(point.x, point.y);
    if (!hover || !hexEq(hover.hex, h)) setHover({ hex: h });
  };

  const onPointerMove = (e: React.PointerEvent) => {
    const point = local(e);
    stepGesture({ type: 'move', id: e.pointerId, point });
    if ((e.pointerType || 'mouse') === 'mouse') updateMouseHover(point);
  };

  const onPointerUp = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (holdTimer.current) clearTimeout(holdTimer.current);
    if ((e.pointerType || 'mouse') !== 'mouse') lastTouchUp.current = { x: e.clientX, y: e.clientY, at: performance.now() };
    stepGesture({ type: 'up', id: e.pointerId, point: local(e) });
    if (e.currentTarget.hasPointerCapture?.(e.pointerId)) e.currentTarget.releasePointerCapture(e.pointerId);
  };

  const onPointerCancel = (e: React.PointerEvent) => {
    if (holdTimer.current) clearTimeout(holdTimer.current);
    stepGesture({ type: 'cancel', id: e.pointerId });
    lastTap.current = null;
    setDragTarget(null);
    clearTouch();
  };

  const onContextMenu = (e: React.MouseEvent) => {
    e.preventDefault();
    // iPad/Android may synthesize contextmenu after a hold; only a real mouse right-click commits.
    if (lastPointerType.current !== 'mouse' || ('pointerType' in e.nativeEvent && e.nativeEvent.pointerType === 'touch')) return;
    clearTouch();
    const p = local(e);
    // Shift+right-click adds a stop to the route; a plain right-click plans the whole route.
    if (e.shiftKey) addWaypointSelected(targetAtScreen(p.x, p.y));
    else moveSelected(targetAtScreen(p.x, p.y));
  };

  const lastPinchWheel = useRef(-Infinity);
  const onWheel = (e: React.WheelEvent) => {
    const p = local(e);
    if (e.ctrlKey) lastPinchWheel.current = performance.now();
    // Trackpad pinch arrives as ctrl+wheel with small deltas; mouse wheels as larger steps.
    const k = e.ctrlKey ? 0.012 : 0.0018;
    // Pixel-mode wheel events (trackpad two-finger scroll and pinch) arrive at 60–120 Hz and must
    // update synchronously; restarting a 120 ms ease on every tick starves and stutters them (#1322).
    zoomAt(p.x, p.y, Math.exp(-e.deltaY * k), !e.ctrlKey && e.deltaMode !== 0);
  };

  // A tap selects on pointerup, which can open the phone's unit sheet under the finger; the browser then sends that
  // tap's own click to whatever now stands there (the sheet's handle or an order button). Swallow that one click (#1623).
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
      zoomAt(p.x, p.y, g.scale / lastScale);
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

  const hoverTile = view && hover ? view.tiles[tileIndex(hover.hex, view.width, view.height)] : null;
  // Settle lens: explored land that is not tinted says why (the core's rule, not a local copy), so no legal-looking tile is a mystery.
  const blockedSiteNote = useMemo(() => {
    if (lens !== 'settle' || !view || !hover || !hoverTile?.explored || !hoverTile.terrain || !scoreUnit || siteAt(hover.hex)) return undefined;
    return settleTileNote(view, hover.hex);
  }, [lens, view, hover?.hex.q, hover?.hex.r, hoverTile, scoreUnit, sitesByHex]);
  // Cards sit beside the hovered hex, clear of the selected unit and the docked panels.
  const toScreen = (h: Hex) => {
    const p = hexToPixel(h, HEX_SIZE);
    const c = visibleCamera();
    return { x: (p.x - c.x) * c.zoom + size.current.w / 2, y: (p.y - c.y) * c.zoom + size.current.h / 2 };
  };
  const peaceHere = !hover || !warView ? null : intent === 'peaceful' ? peacefulAt(warView, hover.hex)
    : mode === 'ranged' && ownSel?.military ? rangedPeaceAt(warView, hover.hex) : null;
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

  // The phone shell's forecast strip (mobile/trays/ForecastStrip.tsx) shows the aimed attack instead of this tile card:
  // publish it, with the same order a second tap on the target gives.
  const aimConfirm = useRef<() => void>(() => {});
  aimConfirm.current = () => { if (activePreview) confirmOrder(activePreview); };
  const aimCancel = useRef<() => void>(() => {});
  aimCancel.current = () => clearTouch();
  useEffect(() => {
    if (!shellForecast || !activePreview || !forecast || !ownSel) {
      if (useForecastAim.getState().aim) useForecastAim.setState({ aim: null });
      return;
    }
    useForecastAim.setState({ aim: {
      target: activePreview.target, unit: ownSel, forecast, ranged: forecast.ranged, assault, combined, partners, view: attackView ?? null,
      reachTurns: reachTurnsAt(activePreview.target), doomed: previewDoomed, shot: shotForecast ?? null, blocked: blockedShot || null,
      routeWarning: aim !== 'ranged' ? routeWarningAt(activePreview.target) ?? null : null, bowNote: shotWhy ?? null,
      confirm: () => aimConfirm.current(), cancel: () => aimCancel.current(),
    } });
  }, [shellForecast, activePreview, forecast, ownSel, assault, combined, partners, attackView, previewDoomed, shotForecast, blockedShot, shotWhy, pathInfo, aim]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => () => useForecastAim.setState({ aim: null }), []);

  // A later-turn attack only confirms an order; a unit city fire destroys before anyone moves gets no Confirm button (#1632 item 19).
  const confirmVerb = aim === 'ranged' ? 'attack' : pathAttack && activePreview ? ((reachTurnsAt(activePreview.target) ?? 1) > 1 ? 'order' : 'attack') : 'move';
  const confirmButton = activePreview && !previewPeace && !previewDoomed && (
    <button className="btn primary confirm-order" disabled={!!blockedShot} title={blockedShot ?? undefined} onClick={() => confirmOrder(activePreview)}>Confirm {confirmVerb}</button>
  );

  return (
    <div ref={wrapRef} className="map-wrap" onPointerDownCapture={(e) => { lastPointerType.current = e.pointerType || 'mouse'; }}>
      <canvas
        ref={canvasRef}
        tabIndex={0}
        data-game-map
        data-overlay-slot="map-viewport"
        aria-label="World map. Drag to pan, pinch to zoom. Tap a destination twice to order; hold for actions. Arrow keys or WASD pan. Return selects the next decision, or ends the turn when none remain. Space skips the selected unit this turn. Shift+Return requests End Turn. F fortifies military units or makes civilians wait. H heals a damaged unit until it is whole. Use Cities seen to select known cities."
        className={`map-canvas ${pingMode ? 'is-pinging' : ''} ${aim === 'ranged' ? 'is-ranged' : ''} ${intent === 'select' ? 'is-select' : ''} ${intent === 'peaceful' ? 'is-peaceful' : ''}`}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        // Safari/WKWebView can deliver a mouse move without a matching pointer move.
        // A touch screen also sends a compatibility mouse move after a tap: only a real mouse hovers (on a phone the
        // hover tile card stood over the tapped tile's own card).
        onMouseMove={(e) => { if (!gesture.current.contacts.length && lastPointerType.current === 'mouse') updateMouseHover(local(e)); }}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerCancel}
        onLostPointerCapture={(e) => { if (gesture.current.contacts.some((p) => p.id === e.pointerId)) onPointerCancel(e); }}
        onPointerLeave={() => setHover(null)}
        onMouseLeave={() => setHover(null)}
        onContextMenu={onContextMenu}
        onWheel={onWheel}
      />
      <canvas ref={flightRef} className="counter-flight-layer" data-overlay-slot="counter-flight" aria-hidden="true" />
      <CompassRose ref={compassRef} />
      {(() => {
        const lensEl = <LensSwitcher players={view?.players ?? []} me={view?.me} lens={lens} collapsed={!!selection || desk} docked={!phone && !desk} shell={phone} onChange={(next) => { clearTouch(); setLens(next); }} sites={sites} settlerId={settleUnit?.id ?? null} coloniaFounder={!!view && !!settleUnit && isColoniaFounder(view, settleUnit.id)} founderName={settleUnit ? itemName({ kind: 'Unit', unit: settleUnit.kind }, view?.players.find((p) => p.id === settleUnit.owner)?.faction) : undefined} onInspect={(hex) => {
          useGame.getState().jumpTo(hex);
          setHover(null);
          setTapPreview(null);
          setTouchInfo({ hex, context: false, placement: 'bottom' });
        }} />;
        return phone ? lensEl : <Minimap lenses={lensEl} />;
      })()}
      {touchInfo && view && !shellForecast && (
        <section ref={inspectorRef} className={`map-touch-card at-${touchInfo.placement}`} data-settlement={!!inspectedSite} data-overlay-slot="map-preview" aria-label={touchInfo.context ? 'Tile actions' : 'Destination preview'}>
          <div className="touch-card-content">
          <div className="map-touch-head">
            {/* Attacks name their target ("Attack Sunken India"), never raw coordinates. */}
            <b>{inspectedSite && !activePreview ? 'Place for a city' : (() => {
              // An order names where it goes: "Attack Sparta's Archer", "Move to Bern", "Move to 3 tiles E of Bern".
              const target = activePreview && (aim === 'ranged' || pathAttack || previewPeace) ? forecastTargetName(view, touchInfo.hex) : null;
              const place = placeName(view, touchInfo.hex);
              if (!activePreview) return place ?? 'Tile';
              if (aim === 'ranged') return `Ranged strike ${target ?? place ?? 'here'}`;
              // No attack this turn (a later-turn attack, or a unit city fire destroys first): the title promises none (#1632).
              if (pathAttack && !previewPeace && (previewDoomed || (reachTurnsAt(activePreview.target) ?? 1) > 1)) return `Move toward ${target ?? place ?? 'here'}`;
              // A War that starts next turn (on an ally) allows no attack now: the title names the unit, not an attack.
              if (previewPeace && warQueuedLater(view, orders ?? [], previewPeace.team)) {
                const d = defenderAt(view, touchInfo.hex);
                return d.unit && (!d.city || d.unit.military) ? `${possessiveName(empireTitle(view, previewPeace.team))} ${d.name}` : d.name;
              }
              if (pathAttack || previewPeace) return `Attack ${target ?? place ?? 'here'}`;
              return place ? `Move to ${place}` : 'Move here';
            })()}</b>
            <button className="btn quiet" aria-label="Close tile actions" onClick={clearTouch}>Close</button>
          </div>
          {inspectedSite && <div className="settlement-details" aria-label="Settlement suitability"><SettlementDetails faction={view?.players.find((p) => p.id === view.me)?.faction} key={`${inspectedSite.pos.q},${inspectedSite.pos.r}`} site={inspectedSite} /></div>}
          {siteAt(touchInfo.hex) && ownSel && isReadyFounder(view, ownSel) && !activePreview && !hexEq(ownSel.pos, touchInfo.hex) && <div className="settle-preview"><button className="btn primary" onClick={() => {
            setTapPreview({ unit: ownSel.id, seat, turn: view.turn, mode, target: touchInfo.hex });
          }}>Preview move to this site</button></div>}
          {activePreview && previewPeace && <>
            <p className="peace-hint-text">{peaceHintText(empireTitle(view, previewPeace.team), relationWith(view, previewPeace.team)?.state === 'Alliance', warQueuedLater(view, orders ?? [], previewPeace.team))}</p>
            {!warQueuedLater(view, orders ?? [], previewPeace.team) && <button className="btn primary confirm-order" onClick={() => confirmOrder(activePreview)}>Declare War…</button>}
          </>}
          {activePreview && !previewPeace && <>
            {/* The forecast's headline sits where you confirm; its full breakdown follows below. */}
            {forecast && ownSel && <ForecastSummary forecast={forecast} ranged={forecast.ranged} view={attackView ?? view} unit={ownSel} target={activePreview.target} assault={assault} combined={combined} partners={partners} reachTurns={reachTurnsAt(activePreview.target)} doomed={previewDoomed} canShoot={!!shotForecast} />}
            {aim !== 'ranged' && routeWarningAt(activePreview.target) && <p className={isCalmRouteNote(routeWarningAt(activePreview.target)) ? 'route-note' : 'route-warning'} role={isCalmRouteNote(routeWarningAt(activePreview.target)) ? undefined : 'alert'} data-testid="route-warning">{routeWarningAt(activePreview.target)}</p>}
            {settlePreviewBlocker && <p className="route-warning" role="status" data-testid="settle-preview-blocker">{settlePreviewBlocker}</p>}
            {/* A unit the city fire destroys before anyone moves gets no path promise (the warning above says why). */}
            {(blockedShot || !previewDoomed) && <p>{blockedShot ?? (aim === 'ranged' ? `Range ${ownSel?.range}` : pathInfo?.unreachable ? 'No known path to this tile.' : `${pathInfo?.steps && ownSel && previewTarget ? [routeTurnsText(pathInfo.steps, ownSel.pos, previewTarget), roadBonusNote(view, pathInfo.steps, ownSel.pos, ownSel.max_moves, ownSel)].filter(Boolean).join(' ') : '1 turn path.'} Orders resolve when everyone is ready.`)}</p>}
            {/* The reinforcement note decides the move, so it sits above Confirm, not in the folded tile details below (#1651). */}
            {previewReinforcement && (previewReinforcement.late
              ? <p className="route-warning" role="status" data-testid="reinforcement-note"><Icon name="ui-alert" size={13} className="ui-mark" /> <Amounts text={previewReinforcement.text} /></p>
              : <p className="reinforce-good" role="status" data-testid="reinforcement-note"><Amounts text={previewReinforcement.text} /></p>)}
            {confirmButton}
            {!blockedShot && !previewDoomed && <p className="muted">{lastPointerType.current === 'mouse' ? (confirmVerb === 'order' ? 'Or right-click to give this order here.' : `Or right-click to ${confirmVerb} here.`) : 'Or tap this tile again to confirm.'}</p>}
          </>}
          {forecast && activePreview && ownSel && <ForecastCard forecast={forecast} ranged={forecast.ranged} view={attackView ?? view} unit={ownSel} target={activePreview.target} bowNote={shotWhy ?? undefined} shot={shotForecast ?? undefined} touch={lastPointerType.current !== 'mouse'} assault={assault} combined={combined} partners={partners} reachTurns={reachTurnsAt(activePreview.target)} doomed={previewDoomed} />}
          {!activePreview && combined && <CombinedForecastCard combined={combined} view={view} />}
          {!inspectedSite && (() => {
            const tile = <TileCard view={view} hex={touchInfo.hex} reinforcement={activePreview ? undefined : reinforcementAt(touchInfo.hex)}
              note={lens === 'settle' && scoreUnit && view.tiles[tileIndex(touchInfo.hex, view.width, view.height)]?.explored
                ? settleTileNote(view, touchInfo.hex) : undefined} />;
            // In an order preview the tile's details are reference, not the decision: folded, the card fits at 1000x600
            // instead of cutting the nested tile card off mid-row (#1651 item 3, #1632 item 5).
            return activePreview ? <details className="touch-tile-details" data-testid="touch-tile-details"><summary>Tile details</summary>{tile}</details> : tile;
          })()}
          {canPing && <button className="btn" data-testid="touch-ping" onClick={() => { useGame.getState().sendPing(touchInfo.hex); clearTouch(); }}>Ping this tile</button>}
          {(touchInfo.context || view.units.some((u) => hexEq(u.pos, touchInfo.hex)) || view.cities.some((c) => hexEq(c.pos, touchInfo.hex))) && <div className="map-context-actions">
            <button className="btn" onClick={() => { useGame.getState().setMode('normal'); clickHex(touchInfo.hex); clearTouch(); }}>Select here</button>
            {ownSel && hexEq(ownSel.pos, touchInfo.hex) && <>
        {isFounderCandidate(view, ownSel) && <button className="btn" disabled={!!foundCityUnitBlocker(view, ownSel)} aria-describedby={foundCityUnitBlocker(view, ownSel) ? 'map-found-why' : undefined} title={foundCityUnitBlocker(view, ownSel) ?? (ownSel.kind !== 'Settler' ? 'Consumes this veteran; combat can wound it before founding' : undefined)} onClick={() => { foundCitySelected(); clearTouch(); }}>Found City</button>}
              <button className="btn" onClick={() => { sleepSelected(); clearTouch(); }}>{ownSel.military && ownSel.kind !== 'Scout' && view.tiles[tileIndex(ownSel.pos, view.width, view.height)]?.terrain !== 'Coast' ? 'Fortify' : 'Sleep'}</button>
              <button className="btn" onClick={() => { skipSelected(); clearTouch(); }}>Skip this turn</button>
              {ownSel.ranged > 0 && <button className="btn" onClick={() => { toggleRangedMode(); clearTouch(); }}>Ranged Attack</button>}
              <button className="btn" onClick={() => { cancelSelected(); clearTouch(); }}>Cancel order</button>
              {isFounderCandidate(view, ownSel) && foundCityUnitBlocker(view, ownSel) && <p className="act-reason map-context-why" id="map-found-why">{foundCityUnitBlocker(view, ownSel)}</p>}
            </>}
          </div>}
          </div>
        </section>
      )}
      {!touchInfo && peaceHere && <PeaceHint anchor={cardAnchor!} team={empireTitle(view!, peaceHere.team)} mouse={lastPointerType.current === 'mouse'} allied={relationWith(view!, peaceHere.team)?.state === 'Alliance'} later={warQueuedLater(view!, orders ?? [], peaceHere.team)} />}
      {!touchInfo && forecast && hover && ownSel && view && (
        <ForecastCard forecast={forecast} anchor={cardAnchor!} ranged={forecast.ranged} view={attackView ?? view} unit={ownSel} target={hover.hex} routeWarning={forecast.ranged ? undefined : routeWarningAt(hover.hex)} bowNote={shotWhy ?? undefined} shot={shotForecast ?? undefined} assault={assault} combined={combined} partners={partners} reachTurns={reachTurnsAt(hover.hex)} doomed={previewDoomed} />
      )}
      {!touchInfo && !forecast && airForecast && airShot && hover && view && (
        <ForecastCard forecast={airForecast} anchor={cardAnchor!} ranged view={attackView ?? view} unit={airShot.unit} target={hover.hex} combined={combined} />
      )}
      {!touchInfo && !forecast && !airForecast && !peaceHere && combined && hover && view && !gesture.current.contacts.length && (
        <CombinedForecastCard combined={combined} anchor={cardAnchor!} view={view} />
      )}
      {/* One card at a time: the Peace hint is the decision here, so the tile card waits (both used the same spot). */}
      {!touchInfo && !forecast && !airForecast && !peaceHere && !combined && hover && hoverTile && hoverTile.explored && tileHoverReady && view && !gesture.current.contacts.length && (
        inspectedSite ? <SettlementCard site={inspectedSite} anchor={cardAnchor!} faction={view?.players.find((p) => p.id === view.me)?.faction} /> : <TileCard view={view} hex={hover.hex} anchor={cardAnchor!} blockedReason={blockedShot || undefined} routeWarning={ownSel ? routeWarningAt(hover.hex) : undefined} reinforcement={reinforcementAt(hover.hex)} note={placeNote ?? blockedSiteNote ?? (ownSel ? chariotTerrainNote(view, ownSel, hover.hex) : undefined)} refusal={placeRefusal} />
      )}
    </div>
  );
}

function clampCamera(c: Camera, view: PlayerView, w: number, h: number) {
  const b = worldBounds(view);
  const halfW = w / 2 / c.zoom;
  const halfH = h / 2 / c.zoom;
  const clamp = (v: number, lo: number, hi: number) => (lo > hi ? (lo + hi) / 2 : Math.max(lo, Math.min(hi, v)));
  // Allow panning a bit past the edge so edge tiles can be centered under panels.
  c.x = clamp(c.x, b.minX - halfW * 0.6 + 40, b.maxX + halfW * 0.6 - 40);
  c.y = clamp(c.y, b.minY - halfH * 0.6 + 40, b.maxY + halfH * 0.6 - 40);
}
