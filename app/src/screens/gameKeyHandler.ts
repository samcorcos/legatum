import { activeMapTool, canResolveToEnd, isReadOnlyObserver, mapToolFields, stepReport, toggleLastTurnReport, useGame, type State } from '../store';
import { connectionOver } from '../connectionWords';
import { closeDismissibleOverlay, gameplayKeyAllowed, topOpenOverlay } from '../gameplayKeys';
import { readyAndPass } from '../ui/SeatBar';
import { pendingDecisions } from '../turnFlow';
import { useAdvisor } from '../ui/advisorModel';
import { leadingAsk, returnAnswers } from '../governorAnswer';
import { toggleWholeMap } from '../map/camera';
import { toggleOverlay } from '../map/overlays';
import { airState, isFighter, rebaseOptions, reconBlocker } from '../airWing';
import { cityAutomationFocus, setCityAutomation } from '../automation';
import { isOccupied } from '../limitedWars';
import { provincesOn } from '../provinces';
import { pendingAirOrder } from '../orders';
import {
  toggleAutoExploreSelected,
  cancelSelected,
  disbandSelected,
  foundCitySelected,
  sleepSelected,
  healSelected,
  toggleAutoFireSelected,
  skipSelected,
  toggleRangedMode,
  upgradeSelected,
  pillageSelected,
} from '../commands';

/**
 * Aircraft keys: with an aircraft selected, Space skips, F waits on guard, S opens Strike and R opens Rebase.
 * Installed on window in the capture phase after `handleOverlayKey`, so these four keys beat
 * map panning (S) and the ground ranged attack and Fortify (R, F) without moving the rest of the game keys out of the
 * bubble phase, where panels and celebrations still consume their keys first.
 */
export function handleAircraftKey(e: KeyboardEvent) {
  if (!gameplayKeyAllowed(e) || e.repeat) return;
  const s = useGame.getState();
  if (isReadOnlyObserver(s)) return;
  const view = s.views?.[s.seat];
  const selectedPlane = s.selection?.kind === 'air' ? view?.aircraft?.find((plane) => plane.id === s.selection!.id && plane.owner === view.me) : undefined;
  const selectedCity = selectedPlane ? view?.cities.find((city) => city.id === selectedPlane.city) : undefined;
  if (view && selectedCity && selectedPlane) {
    const orders = s.orders[s.seat] ?? [];
    const errors = s.errors[s.seat] ?? [];
    const validOrders = orders.filter((_, index) => !errors.some((error) => error.index === index));
    const plane = selectedPlane;
    if (plane) {
      const key = e.key.toLowerCase();
      const hasOrder = !!pendingAirOrder(validOrders, plane.id);
      if (key === ' ' || key === 'f') {
        e.preventDefault();
        e.stopPropagation();
        if (!hasOrder) {
          const state = airState(view, selectedCity, plane, validOrders, s.airHeld[view.me]);
          (key === 'f' && (isFighter(plane.kind) || state.kind !== 'ready') ? s.sleepAir : s.holdAir)(plane.id);
        }
        return;
      }
      if (key === 'h') {
        e.preventDefault();
        e.stopPropagation();
        if (!hasOrder) s.healAir(plane.id);
        return;
      }
      if (key === 's') {
        e.preventDefault();
        e.stopPropagation();
        if (!hasOrder) s.set({ air: { plane: plane.id, what: s.air.plane === plane.id && s.air.what === 'strike' ? null : 'strike', hover: null } });
        return;
      }
      if (key === 'a') {
        e.preventDefault();
        e.stopPropagation();
        if (!hasOrder && !reconBlocker(view, selectedCity, plane, orders)) {
          s.set({ air: { plane: plane.id, what: s.air.plane === plane.id && s.air.what === 'recon' ? null : 'recon', hover: null } });
        }
        return;
      }
      if (key === 'r') {
        e.preventDefault();
        e.stopPropagation();
        if (!hasOrder && rebaseOptions(view, selectedCity, orders, errors).some((option) => option.available)) {
          s.set({ air: { plane: plane.id, what: s.air.plane === plane.id && s.air.what === 'rebase' ? null : 'rebase', hover: null } });
        }
        return;
      }
    }
  }
}


/**
 * Unified bubble-phase Escape dismissal across active, observer, and spectator modes:
 * 1. Observer clean HUD restores chrome first.
 * 2. Top open overlay closes in the canonical `OVERLAY_DISMISS_ORDER` (matching capture-phase `handleOverlayKey`).
 * 3. Active targeting map tool (`ping | place | air | ranged | move`) returns to idle (active players only).
 * 4. Focused controls hand focus back to the map so Return works again before deselecting.
 * 5. Selection clears.
 */
function handleEscapeKey(s: State, e: KeyboardEvent, readOnly: boolean): void {
  if (s.observer.active && s.observer.cleanHud) {
    s.observerSetCleanHud(false);
    return;
  }
  const overlay = topOpenOverlay(s);
  if (overlay) {
    e.preventDefault();
    closeDismissibleOverlay(overlay);
    return;
  }
  const map = document.querySelector<HTMLElement>('[data-game-map]');
  if (!readOnly) {
    const tool = activeMapTool(s);
    if (tool.kind !== 'idle' && tool.kind !== 'improve') {
      e.preventDefault();
      s.set(mapToolFields({ kind: 'idle' }));
      if (map && e.target !== map && e.target !== document.body) map.focus({ preventScroll: true });
      return;
    }
  }
  if (map && e.target !== map && e.target !== document.body) {
    map.focus({ preventScroll: true });
    return;
  }
  s.select(null);
}

export function handleGameKey(e: KeyboardEvent) {
  if (!gameplayKeyAllowed(e) || e.repeat) return;
  const s = useGame.getState();
  // Observer mode: Space toggles Play/Pause, F fits world, H toggles clean HUD, L toggles Turn Report, Esc restores HUD or closes overlays.
  if (s.observer.active) {
    if (e.key === ' ') {
      e.preventDefault();
      s.observerTogglePlay();
      return;
    }
    if (e.key === 'f' || e.key === 'F') {
      e.preventDefault();
      s.observerFitWorld();
      return;
    }
    if (e.key === 'h' || e.key === 'H') {
      e.preventDefault();
      s.observerToggleCleanHud();
      return;
    }
    if (e.key === 'l' || e.key === 'L') {
      if (!s.observer.cleanHud) toggleLastTurnReport();
      return;
    }
    if ((e.key === '[' || e.key === ']') && s.reportOpen && s.report) {
      stepReport(e.key === '[' ? -1 : 1);
      return;
    }
    if (e.key === 'Escape') {
      handleEscapeKey(s, e, true);
    }
    return;
  }
  // Eliminated human spectator: allow read-only inspection, Turn Report, Yields overlay, Esc,
  // and advancing turns once all humans are out; block every order/unit/city/diplomacy shortcut.
  if (isReadOnlyObserver(s)) {
    if (e.key === 'l' || e.key === 'L') {
      toggleLastTurnReport();
      return;
    }
    if (e.key === 'y' || e.key === 'Y') {
      toggleOverlay('yields');
      return;
    }
    if (e.key === 'm' || e.key === 'M') {
      toggleWholeMap();
      return;
    }
    if ((e.key === '[' || e.key === ']') && s.reportOpen && s.report) {
      stepReport(e.key === '[' ? -1 : 1);
      return;
    }
    if (e.key === 'Enter') {
      e.preventDefault();
      const view = s.views?.[s.seat];
      if (view?.finished) { if (view.history) s.openGameReport(); return; }
      if (view && canResolveToEnd(view, s.client?.kind === 'remote' ? s.net : null, s.spectator)) readyAndPass();
      return;
    }
    if (e.key === 'Escape') {
      handleEscapeKey(s, e, true);
    }
    return;
  }
  // Choosing a build tile is the only decision until the map receives a tile or Esc cancels.
  if (s.place && e.key !== 'Escape') return;
  switch (e.key) {
    case ' ':
      e.preventDefault();
      skipSelected();
      break;
    case 'Enter': {
      e.preventDefault();
      if (document.querySelector('[data-advisor-id="welcome"]')) { useAdvisor.getState().markSeen('welcome'); break; }
      const finished = s.views?.[s.seat];
      // A finished game's one action: reopen its report.
      if (finished?.finished) { if (finished.history) s.openGameReport(); break; }
      // Once an online game's connection is over the turn button is off, and so is its key.
      if (s.client?.kind === 'remote' && s.net && connectionOver(s.net)) break;
      if (e.shiftKey) readyAndPass();
      else if (!s.ready[s.seat]) {
        // The open city's governor asks to build a Forge: Return says yes, but never a quick or repeated press.
        const asking = leadingAsk(s);
        if (asking) { returnAnswers(asking); break; }
        const view = s.views?.[s.seat];
        if (view && pendingDecisions(view, s.orders[s.seat] ?? [], s.errors[s.seat] ?? [], s).length) s.nextDecision();
        else if (view) readyAndPass();
      }
      break;
    }
    case 'Escape': {
      handleEscapeKey(s, e, false);
      break;
    }
    case 'e':
    case 'E':
      toggleAutoExploreSelected();
      break;
    case 'i':
    case 'I': {
      const view = s.views?.[s.seat];
      const curOrders = s.orders[s.seat] ?? [];
      const city = s.selection?.kind === 'city' ? view?.cities.find((c) => c.id === s.selection?.id && c.owner === view.me) : undefined;
      if (view && city && !provincesOn(view) && !isOccupied(city) && !city.detail?.colony && city.occupation_lock == null) {
        e.preventDefault();
        const focus = cityAutomationFocus(city.id, view, curOrders);
        s.editOrders((orders) => setCityAutomation(orders, city.id, focus ? null : 'Economy'));
      }
      break;
    }
    case 'f':
    case 'F':
      sleepSelected();
      break;
    case 'h':
    case 'H':
      healSelected();
      break;
    case 'b':
    case 'B':
      foundCitySelected();
      break;
    case 'r':
    case 'R':
      toggleRangedMode();
      break;
    case 'v':
    case 'V':
      toggleAutoFireSelected();
      break;
    case 'u':
    case 'U':
      upgradeSelected();
      break;
    case 't':
    case 'T':
      s.set({ techOpen: true });
      break;
    case 'c':
    case 'C':
      s.set({ citiesOpen: !s.citiesOpen });
      break;
    case 'l':
    case 'L':
      toggleLastTurnReport();
      break;
    // Yields overlay.
    case 'y':
    case 'Y':
      toggleOverlay('yields');
      break;
    // The whole known map, and back.
    case 'm':
    case 'M':
      toggleWholeMap();
      break;
    case '[':
    case ']':
      if (s.reportOpen && s.report) stepReport(e.key === '[' ? -1 : 1);
      break;
    case 'Backspace':
    case 'Delete':
      e.preventDefault();
      cancelSelected();
      break;
    case 'x':
    case 'X':
      if (e.shiftKey) disbandSelected();
      break;
    case 'n':
    case 'N':
      if (!e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey) s.setPinMode(!s.pinMode);
      break;
    case 'p':
    case 'P':
      if (e.shiftKey) pillageSelected();
      else if (!e.ctrlKey && !e.metaKey && !e.altKey && s.canPing()) s.setPingMode(!s.pingMode);
      break;
  }
}
