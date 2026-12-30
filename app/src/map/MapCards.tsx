import { isWaterTerrain } from '../data';
// The cards the map shows over itself, shared by both maps (MapCanvas and the Rust map, app/src/rustmap/): the touch
// card a tap or a long press opens (Confirm move, the forecast, the tile's actions), the Peace hint, and the hover
// cards (the forecast card with a unit in hand, the tile card). `useMapPreview` works out what the selected unit would
// do at the hovered or tapped tile; the waiting tap and the open card live in `mapTouch.ts`.
import { useEffect, useMemo, useRef, useState, type RefObject } from 'react';
import { useGame } from '../store';
import type { Hex, Order, PlayerView, SettlementSite, UnitView } from '../types';
import { distance, hexEq, tileIndex } from '../hex';
import { cityFireIsLethal, routeCityFireText } from '../cityFire';
import { shelterNotice, chariotTerrainNote, joinRoute, planTurns, previewPath, previewRoute, routeMovesLeft, roadBonusNote, routeTurnsText, routeRiskText, routeDangerText, isCalmRouteNote, type PathStep, type RouteRisk } from '../path';
import { emptyCampAt, shootsOnTap } from '../rangedTargets';
import { campClearLine } from '../campPrize';
import { cancelSelected, enemyAt, peacefulAt, peacefulRangedAt, rangedEnemyAt, warQueuedNow, foundCitySelected, sleepSelected, skipSelected, routeClears, toggleRangedMode, finishWaypoints, queuedAttack, waypointRoute } from '../commands';
import { pointerIntent, previewDestination } from './intent';
import { foundCityBlocker, foundCityUnitBlocker, isFounderCandidate, isReadyFounder } from '../settlement';
import { settleTileNote } from './settleAdvice';
import { SettlementCard, SettlementDetails } from './SettlementCard';
import { UNIT_ACTIONS, orderUnit } from '../orders';
import { useMediaQuery } from '../ui/useCoarsePointer';
import { CombinedForecastCard, ForecastCard, ForecastSummary, forecastTargetName } from '../ui/ForecastCard';
import { civilianCaptureRace, reinforcementNote } from '../ui/forecastWarnings';
import type { CardAnchor } from '../ui/usePlacedCard';
import { Icon } from '../ui/bits';
import { Amounts } from '../ui/Amounts';
import { PeaceHint, peaceHintText } from '../ui/PeaceHint';
import { defenderAt } from '../combat';
import { possessiveName } from '../plural';
import { empireTitle, nameIfMet, placeName } from '../empires';
import { TileCard } from '../ui/TileCard';
import { turnMaxMoves, useBattlePreview } from './battlePreview';
import { gameplayKeyAllowed } from '../gameplayKeys';
import { allyCityRefusal, queuedWarTeams, relationWith, warQueuedLater, withQueuedWars } from '../diplomacy';
import { useForecastAim } from './forecastAim';
import { sameOrderContext, type TapOrder } from './tapOrders';
import { clearTouch, setTapPreview, useMapTouch } from './mapTouch';
import type { useMapLens } from './useMapLens';
import type { useAirPicker, usePlacePicker } from './tilePickers';

type State = ReturnType<typeof useGame.getState>;
type Hover = { hex: Hex };

export type MapPreviewInput = {
  view: PlayerView | null;
  /** The viewer's own selected unit, while the game goes on. */
  ownSel: UnitView | null;
  seat: number;
  mode: State['mode'];
  orders: Order[];
  orderErrors: State['errors'][number] | undefined;
  client: State['client'];
  forecastTick: number;
  pingMode: boolean;
  /** The tile under the mouse. */
  hover: Hover | null;
  /** Where a route dragged from the unit ends. */
  dragTarget: Hex | null;
  /** The phone shell. */
  shell: boolean;
};

/** What the selected unit would do at the hovered, tapped or dragged-to tile: its route, the forecast, the Peace question. */
export function useMapPreview({ view, ownSel, seat, mode, orders, orderErrors, client, forecastTick, pingMode, hover, dragTarget, shell }: MapPreviewInput) {
  const tapPreview = useMapTouch((s) => s.tapPreview);
  const touchInfo = useMapTouch((s) => s.touchInfo);
  const selection = useGame((s) => s.selection);
  const busy = useGame((s) => s.busy);
  const activePreview = tapPreview && ownSel && view && sameOrderContext(tapPreview, { unit: ownSel.id, seat, turn: view.turn, mode }) ? tapPreview : null;
  useEffect(() => { setTapPreview(null); }, [selection, seat, view?.turn, mode, orders]);
  useEffect(() => { clearTouch(); }, [seat, view?.turn, busy]);
  useEffect(() => () => clearTouch(), []);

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
  const hoverTarget = pingMode ? null : previewDestination(intent, hover?.hex ?? null, (aim !== 'ranged' ? activePreview?.target : null) ?? dragTarget, pendingMove);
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
  // A modifier held never draws a route the click would refuse: over a queued attack (a route, or a move further off),
  // Shift keeps the queued order drawn.
  const stopRefused = !!(shiftHeld && ownSel && view && orders && queuedAttack(view, orders, ownSel.id));
  const shiftBase = shiftHeld && ownSel && orders && !stopRefused ? waypointRoute(orders, ownSel.id, ownSel.pos) : null;
  const waypointBase = shiftBase?.length ? shiftBase : null;
  const previewTarget = stopRefused ? pendingMove : hoverTarget;
  const reachFrom = useMemo(() => (view && ownSel && waypointBase?.length
    ? { pos: waypointBase[waypointBase.length - 1], moves: routeMovesLeft(view, ownSel, waypointBase) }
    : null), [view, ownSel, waypointBase]);
  // Walled enemy cities destroy the selected unit before anyone moves: the move preview drops its path line
  // and every line about what the unit would do afterwards (arrival, detours, captures).
  const previewDoomed = !!view && !!ownSel && aim !== 'ranged' && cityFireIsLethal(view, ownSel);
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

  // Battle forecast when hovering/inspecting an enemy (with a military unit selected, or showing combined queued attacks).
  const forecastTarget = pingMode ? undefined : activePreview?.target ?? touchInfo?.hex ?? hover?.hex;
  const { blockedShot, forecast, assault, combined, shotWhy, shotForecast, partners, attackView } = useBattlePreview(client, view, ownSel, forecastTarget, aim, orders, forecastTick, orderErrors);
  const shellForecast = shell && !!activePreview && !previewPeace && !!forecast && !!ownSel && !!touchInfo && !touchInfo.context;
  // The open touch preview's note: its path line already says "N turn path." for this tile.
  const previewReinforcement = touchInfo && activePreview && !previewPeace && hexEq(activePreview.target, touchInfo.hex) && !blockedShot && aim !== 'ranged' && !pathInfo?.unreachable && pathInfo?.steps
    ? reinforcementAt(touchInfo.hex, true) : undefined;
  const peaceHere = !hover || !warView ? null : intent === 'peaceful' ? peacefulAt(warView, hover.hex)
    : mode === 'ranged' && ownSel?.military ? rangedPeaceAt(warView, hover.hex) : null;
  return {
    tapPreview, touchInfo, activePreview, pendingMove, queuedWars, warView, aim, intent, previewTarget, shiftHeld, waypointBase, reachFrom,
    previewDoomed, pathInfo, reachTurnsAt, reinforcementAt, routeWarningAt, settlePreviewBlocker, pathAttack, rangedPeaceAt, previewPeace,
    blockedShot, forecast, assault, combined, shotWhy, shotForecast, partners, attackView, shellForecast, previewReinforcement, peaceHere,
  };
}
export type MapPreview = ReturnType<typeof useMapPreview>;

/** The touch card closes on a press outside the map (the shell's forecast strip belongs to it), on Escape, and when the window loses focus. */
export function useTouchDismiss(wrap: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const outside = (e: PointerEvent) => { if (!wrap.current?.contains(e.target as Node) && !(e.target as Element | null)?.closest?.('[data-map-aim]')) clearTouch(); };
    const escape = (e: KeyboardEvent) => { if (e.key === 'Escape' && gameplayKeyAllowed(e)) clearTouch(); };
    document.addEventListener('pointerdown', outside);
    window.addEventListener('keydown', escape);
    window.addEventListener('blur', clearTouch);
    return () => {
      document.removeEventListener('pointerdown', outside);
      window.removeEventListener('keydown', escape);
      window.removeEventListener('blur', clearTouch);
    };
  }, [wrap]);
}

/** Delay the hover tile card so it doesn't flicker while sweeping the mouse. */
export function useHoverReady(hover: Hex | null | undefined) {
  const [ready, setReady] = useState(false);
  useEffect(() => {
    setReady(false);
    if (!hover) return;
    const t = setTimeout(() => setReady(true), 650);
    return () => clearTimeout(t);
  }, [hover?.q, hover?.r]); // eslint-disable-line react-hooks/exhaustive-deps
  return ready;
}

type Lens = ReturnType<typeof useMapLens>;
export type MapCardsProps = {
  preview: MapPreview;
  view: PlayerView | null;
  orders: Order[];
  ownSel: UnitView | null;
  seat: number;
  mode: State['mode'];
  hover: Hover | null;
  /** Where a hover card sits (the hovered hex on screen, and what it keeps clear of). */
  anchor: CardAnchor | null;
  /** The last pointer was a mouse. */
  mouse: boolean;
  /** A finger or the mouse is down on the map. */
  gesturing: boolean;
  tileHoverReady: boolean;
  inspectorRef: RefObject<HTMLElement | null>;
  lens: Lens['lens'];
  scoreUnit: Lens['scoreUnit'];
  siteAt: Lens['siteAt'];
  inspectedSite: SettlementSite | null;
  /** While pinning cities: what a click on the hovered site does. */
  pinClick?: 'add' | 'remove';
  canPing: boolean;
  placeNote?: ReturnType<typeof usePlacePicker>['placeNote'];
  placeRefusal?: ReturnType<typeof usePlacePicker>['placeRefusal'];
  placeLost?: ReturnType<typeof usePlacePicker>['placeLost'];
  airForecast?: ReturnType<typeof useAirPicker>['airForecast'];
  airShot?: ReturnType<typeof useAirPicker>['airShot'];
  blockedSiteNote?: string;
  /** Select what stands on the tile (the map's click). */
  clickHex: (h: Hex) => void;
  /** Give the previewed order, as a second tap on its tile does. */
  confirmOrder: (order: TapOrder) => void;
};

export function MapCards({ preview, view, orders, ownSel, seat, mode, hover, anchor, mouse, gesturing, tileHoverReady, inspectorRef, lens, scoreUnit, siteAt, inspectedSite, pinClick, canPing, placeNote, placeRefusal, placeLost, airForecast, airShot, blockedSiteNote, clickHex, confirmOrder }: MapCardsProps) {
  const { touchInfo, activePreview, aim, previewDoomed, pathInfo, previewTarget, reachTurnsAt, reinforcementAt, routeWarningAt, settlePreviewBlocker, pathAttack, previewPeace,
    blockedShot, forecast, assault, combined, shotWhy, shotForecast, partners, attackView, shellForecast, previewReinforcement, peaceHere } = preview;
  const shortTablet = useMediaQuery('(pointer: coarse) and (max-height: 730px)');
  const hoverTile = view && hover ? view.tiles[tileIndex(hover.hex, view.width, view.height)] : null;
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
  // A move that would end in an ally's city (Limited Wars): the card says why it can't, and offers no War.
  const allyRefusal = (hex: Hex, team: number) => view && aim !== 'ranged' && !warQueuedLater(view, orders ?? [], team) ? allyCityRefusal(view, hex) : null;
  const previewAlly = activePreview && previewPeace ? allyRefusal(activePreview.target, previewPeace.team) : null;
  const confirmButton = activePreview && !previewPeace && !previewDoomed && (
    <div className="touch-card-foot"><button className="btn primary confirm-order" disabled={!!blockedShot} title={blockedShot ?? undefined} onClick={() => confirmOrder(activePreview)}>Confirm {confirmVerb}</button></div>
  );

  // A soldier's move onto an empty camp clears it on arrival: the preview names the camp and what clearing it gives.
  const clearsCamp = !!view && !!activePreview && !!ownSel?.military && !previewPeace && aim !== 'ranged' && !previewDoomed && !pathInfo?.unreachable
    && emptyCampAt(view, activePreview.target);

  return (
    <>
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
            if (previewAlly) return place ?? 'Tile';
            if (pathAttack || previewPeace) return `Attack ${target ?? place ?? 'here'}`;
            if (clearsCamp) return 'Move into the Barbarian camp';
            return place ? `Move to ${place}` : 'Move here';
          })()}</b>
          <button className="btn quiet" aria-label="Close tile actions" onClick={clearTouch}>Close</button>
        </div>
        {inspectedSite && <div className="settlement-details" aria-label="Settlement suitability"><SettlementDetails faction={view?.players.find((p) => p.id === view.me)?.faction} key={`${inspectedSite.pos.q},${inspectedSite.pos.r}`} site={inspectedSite} /></div>}
        {siteAt(touchInfo.hex) && ownSel && isReadyFounder(view, ownSel) && !activePreview && !hexEq(ownSel.pos, touchInfo.hex) && <div className="settle-preview"><button className="btn primary" onClick={() => {
          setTapPreview({ unit: ownSel.id, seat, turn: view.turn, mode, target: touchInfo.hex });
        }}>Preview move to this site</button></div>}
        {activePreview && previewPeace && previewAlly && <p className="peace-hint-text" data-testid="ally-city-refusal">{previewAlly}</p>}
        {activePreview && previewPeace && !previewAlly && <>
          <p className="peace-hint-text">{peaceHintText(nameIfMet(view, previewPeace.team), relationWith(view, previewPeace.team)?.state === 'Alliance', warQueuedLater(view, orders ?? [], previewPeace.team))}</p>
          {!warQueuedLater(view, orders ?? [], previewPeace.team) && <div className="touch-card-foot"><button className="btn primary confirm-order" onClick={() => confirmOrder(activePreview)}>Declare War…</button></div>}
        </>}
        {activePreview && !previewPeace && <>
          {/* The forecast's headline sits where you confirm; its full breakdown follows below. */}
          {forecast && ownSel && <ForecastSummary compact={shortTablet && touchInfo.placement === 'top'} forecast={forecast} ranged={forecast.ranged} view={attackView ?? view} unit={ownSel} target={activePreview.target} assault={assault} combined={combined} partners={partners} reachTurns={reachTurnsAt(activePreview.target)} doomed={previewDoomed} canShoot={!!shotForecast} />}
          {aim !== 'ranged' && routeWarningAt(activePreview.target) && <p className={isCalmRouteNote(routeWarningAt(activePreview.target)) ? 'route-note' : 'route-warning'} role={isCalmRouteNote(routeWarningAt(activePreview.target)) ? undefined : 'alert'} data-testid="route-warning">{routeWarningAt(activePreview.target)}</p>}
          {settlePreviewBlocker && <p className="route-warning" role="status" data-testid="settle-preview-blocker">{settlePreviewBlocker}</p>}
          {/* A unit the city fire destroys before anyone moves gets no path promise (the warning above says why). */}
          {(blockedShot || !previewDoomed) && <p>{blockedShot ?? (aim === 'ranged' ? `Range ${ownSel?.range}` : pathInfo?.unreachable ? shelterNotice(view, pathInfo.unreachable) ?? 'No known path to this tile.' : `${pathInfo?.steps && ownSel && previewTarget ? [routeTurnsText(pathInfo.steps, ownSel.pos, previewTarget), roadBonusNote(view, pathInfo.steps, ownSel.pos, ownSel.max_moves, ownSel)].filter(Boolean).join(' ') : '1 turn path.'} Orders resolve when everyone is ready.`)}</p>}
          {/* The reinforcement note decides the move, so it sits above Confirm, not in the folded tile details below (#1651). */}
          {previewReinforcement && (previewReinforcement.late
            ? <p className="route-warning" role="status" data-testid="reinforcement-note"><Icon name="ui-alert" size={13} className="ui-mark" /> <Amounts text={previewReinforcement.text} /></p>
            : <p className="reinforce-good" role="status" data-testid="reinforcement-note"><Amounts text={previewReinforcement.text} /></p>)}
          {clearsCamp && <p className="reinforce-good" data-testid="camp-clear-note"><Amounts text={campClearLine(view, activePreview.target, ownSel!.kind)} /></p>}
          {confirmButton}
          {!blockedShot && !previewDoomed && <p className="muted">{mouse ? (confirmVerb === 'order' ? 'Or right-click to give this order here.' : `Or right-click to ${confirmVerb} here.`) : 'Or tap this tile again to confirm.'}</p>}
        </>}
        {forecast && activePreview && ownSel && <ForecastCard forecast={forecast} ranged={forecast.ranged} view={attackView ?? view} unit={ownSel} target={activePreview.target} bowNote={shotWhy ?? undefined} shot={shotForecast ?? undefined} touch={!mouse} assault={assault} combined={combined} partners={partners} reachTurns={reachTurnsAt(activePreview.target)} doomed={previewDoomed} />}
        {!activePreview && combined && <CombinedForecastCard combined={combined} view={attackView ?? view} />}
        {!inspectedSite && (() => {
          const tile = <TileCard view={view} hex={touchInfo.hex} reinforcement={activePreview ? undefined : reinforcementAt(touchInfo.hex)}
            note={lens === 'settle' && scoreUnit && view.tiles[tileIndex(touchInfo.hex, view.width, view.height)]?.explored
              ? settleTileNote(view, touchInfo.hex) ?? blockedSiteNote : lens === 'air' ? blockedSiteNote : undefined} />;
          // In an order preview the tile's details are reference, not the decision: folded, the card fits at 1000x600
          // instead of cutting the nested tile card off mid-row (#1651 item 3, #1632 item 5).
          return activePreview ? <details className="touch-tile-details" data-testid="touch-tile-details"><summary>Tile details</summary>{tile}</details> : tile;
        })()}
        {canPing && <button className="btn" data-testid="touch-ping" onClick={() => { useGame.getState().sendPing(touchInfo.hex); clearTouch(); }}>Ping this tile</button>}
        {(touchInfo.context || view.units.some((u) => hexEq(u.pos, touchInfo.hex)) || view.cities.some((c) => hexEq(c.pos, touchInfo.hex))) && <div className="map-context-actions">
          <button className="btn" onClick={() => { useGame.getState().setMode('normal'); clickHex(touchInfo.hex); clearTouch(); }}>Select here</button>
          {ownSel && hexEq(ownSel.pos, touchInfo.hex) && <>
      {isFounderCandidate(view, ownSel) && <button className="btn" disabled={!!foundCityUnitBlocker(view, ownSel)} aria-describedby={foundCityUnitBlocker(view, ownSel) ? 'map-found-why' : undefined} title={foundCityUnitBlocker(view, ownSel) ?? (ownSel.kind !== 'Settler' ? 'Consumes this veteran; combat can wound it before founding' : undefined)} onClick={() => { foundCitySelected(); clearTouch(); }}>Found City</button>}
            <button className="btn" onClick={() => { sleepSelected(); clearTouch(); }}>{ownSel.military && ownSel.kind !== 'Scout' && !isWaterTerrain(view.tiles[tileIndex(ownSel.pos, view.width, view.height)]?.terrain) ? 'Fortify' : 'Sleep'}</button>
            <button className="btn" onClick={() => { skipSelected(); clearTouch(); }}>Skip this turn</button>
            {ownSel.ranged > 0 && <button className="btn" onClick={() => { toggleRangedMode(); clearTouch(); }}>Ranged Attack</button>}
            <button className="btn" onClick={() => { cancelSelected(); clearTouch(); }}>Cancel order</button>
            {isFounderCandidate(view, ownSel) && foundCityUnitBlocker(view, ownSel) && <p className="act-reason map-context-why" id="map-found-why">{foundCityUnitBlocker(view, ownSel)}</p>}
          </>}
        </div>}
        </div>
      </section>
    )}
    {!touchInfo && peaceHere && <PeaceHint anchor={anchor!} team={nameIfMet(view!, peaceHere.team)} mouse={mouse} allied={relationWith(view!, peaceHere.team)?.state === 'Alliance'} later={warQueuedLater(view!, orders ?? [], peaceHere.team)} refusal={allyRefusal(hover!.hex, peaceHere.team)} />}
    {!touchInfo && forecast && hover && ownSel && view && (
      <ForecastCard forecast={forecast} anchor={{ ...anchor!, hoverBattle: mouse }} ranged={forecast.ranged} view={attackView ?? view} unit={ownSel} target={hover.hex} routeWarning={forecast.ranged ? undefined : routeWarningAt(hover.hex)} bowNote={shotWhy ?? undefined} shot={shotForecast ?? undefined} assault={assault} combined={combined} partners={partners} reachTurns={reachTurnsAt(hover.hex)} doomed={previewDoomed} />
    )}
    {!touchInfo && !forecast && airForecast && airShot && hover && view && (
      <ForecastCard forecast={airForecast} assault={airForecast.air_assault} anchor={anchor!} ranged view={attackView ?? view} unit={airShot.unit} target={hover.hex} combined={combined} />
    )}
    {!touchInfo && !forecast && !airForecast && !peaceHere && combined && hover && view && !gesturing && (
      <CombinedForecastCard combined={combined} anchor={anchor!} view={attackView ?? view} />
    )}
    {/* One card at a time: the Peace hint is the decision here, so the tile card waits (both used the same spot). */}
    {!touchInfo && !forecast && !airForecast && !peaceHere && !combined && hover && hoverTile && hoverTile.explored && tileHoverReady && view && !gesturing && (
      inspectedSite ? <SettlementCard pinClick={pinClick} site={inspectedSite} anchor={anchor!} faction={view?.players.find((p) => p.id === view.me)?.faction} /> : <TileCard view={view} hex={hover.hex} anchor={anchor!} blockedReason={blockedShot || undefined} routeWarning={ownSel ? routeWarningAt(hover.hex) : undefined} reinforcement={reinforcementAt(hover.hex)} note={placeNote ?? blockedSiteNote ?? (ownSel ? chariotTerrainNote(view, ownSel, hover.hex) : undefined)} refusal={placeRefusal} givesUp={placeLost} />
    )}
    </>
  );
}
