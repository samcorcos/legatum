import { isReadOnlyObserver, useGame, type State } from './store';
import { useGuide } from './ui/guideState';
import { tipOpen } from './ui/Tip';
import { fightsLeft } from './observer';
import { noteTab, usingTab } from './lastInput';
import { closePanel, useEmpirePanel } from './map/empirePanelShown';
import { pendingDecisions } from './turnFlow';

const PAN_KEYS = ['w', 'a', 's', 'd', 'arrowup', 'arrowdown', 'arrowleft', 'arrowright'];
/** Keys a plain button has no native use for: panning, and Escape to hand focus back to the map. */
const CONTROL_PASS_KEYS = [...PAN_KEYS, 'escape'];

/** Where a key has its own meaning: typing, choosing from a list, or a widget that uses arrows. */
function ownsKeys(el: HTMLElement): boolean {
  return !!el.closest('input, textarea, select, [contenteditable=""], [contenteditable="true"], [role="listbox"], [role="menu"], [role="radiogroup"], [role="slider"], [role="tablist"]');
}

/**
 * Widgets that keep focus after a mouse click: text entry and lists. A clicked radio or tab (the
 * map lenses, report filters) is a one-shot choice; its arrow keys matter only to keyboard users.
 */
function keepsPointerFocus(el: HTMLElement): boolean {
  return !!el.closest('input, textarea, select, [contenteditable=""], [contenteditable="true"], [role="listbox"], [role="menu"], [role="slider"]');
}

/** No modal surface is up (research, guide, game menu, game over) and a live game is on screen. */
function gameplayOpen(doc: Document): boolean {
  const s = useGame.getState();
  return !!s.views && !s.busy && !s.views[s.seat]?.finished && !s.techOpen &&
    !useGuide.getState().open && !doc.querySelector('dialog[open], [data-game-overlay]');
}

/**
 * Who owns a key. Commands (Enter, Space, hotkeys) belong to the map and the unfocused page only,
 * so a focused control keeps its native Enter and Space. Panning keys (arrows, WASD) have no
 * meaning on a plain button or link, so they pan from there too, and Escape there returns focus to
 * the map; only text entry and widgets that use arrows (listboxes, menus, radio groups) keep them.
 * The non-modal turn report blocks nothing but the first Return or Escape, which close it
 * (`handleOverlayKey`).
 */
export function gameplayFocusAllowed(target: EventTarget | null, key?: string): boolean {
  const el = target as HTMLElement | null;
  const doc = el?.ownerDocument;
  if (!doc || !gameplayOpen(doc)) return false;
  // A sheet that holds focus on its own container is not a control: its keys are the game's (`data-keys-pass`).
  if (el === doc.body || el?.matches?.('[data-game-map], [data-keys-pass]')) return true;
  // After a mouse click a button in the panel of sections does not keep Return: it goes to the next decision.
  if (key === 'Enter' && !usingTab() && el!.closest('.empire-panel :is(button, summary)') && !ownsKeys(el!)) return true;
  return !!key && CONTROL_PASS_KEYS.includes(key.toLowerCase()) && !ownsKeys(el!);
}

/** Shared by game commands and arrow/WASD panning, including keys handled by another widget. */
export function gameplayKeyAllowed(e: KeyboardEvent): boolean {
  return !e.defaultPrevented && !e.isComposing && !e.metaKey && !e.ctrlKey && !e.altKey &&
    gameplayFocusAllowed(e.target, e.key);
}

/**
 * Surfaces that cover the map without asking for a decision, topmost first (G15). Each carries
 * `data-dismissible="<name>"` while it is shown. Decisions (the end-turn review, Declare War, game
 * over) and the game menu have no such mark and keep their own keys.
 *
 * Shared between capture-phase `handleOverlayKey` and bubble-phase `handleGameKey` so Escape always
 * peels overlays in one canonical order across normal, observer, and spectator modes.
 */
export type DismissibleOverlay = 'guide' | 'research' | 'cities' | 'diplomacy' | 'victory' | 'report' | 'panel';

export const OVERLAY_DISMISS_ORDER: readonly DismissibleOverlay[] = [
  'guide',
  'research',
  'cities',
  'diplomacy',
  'victory',
  'report',
  'panel',
];

export function closeDismissibleOverlay(name: DismissibleOverlay): void {
  switch (name) {
    case 'guide': useGuide.getState().close(); return;
    case 'research': useGame.getState().set({ techOpen: false }); return;
    case 'cities': useGame.getState().set({ citiesOpen: false }); return;
    case 'diplomacy': useGame.getState().set({ diplomacyOpen: false }); return;
    case 'victory': useGame.getState().set({ vpExpanded: false }); return;
    case 'report': useGame.getState().set({ reportOpen: false }); return;
    case 'panel': closePanel(); return;
  }
}

/** Topmost open dismissible overlay from store/guide state, in the canonical `OVERLAY_DISMISS_ORDER`. */
export function topOpenOverlay(
  s: Pick<State, 'techOpen' | 'citiesOpen' | 'diplomacyOpen' | 'vpExpanded' | 'reportOpen' | 'report'> = useGame.getState(),
  guideOpen = useGuide.getState().open,
): DismissibleOverlay | null {
  for (const name of OVERLAY_DISMISS_ORDER) {
    if (name === 'guide' && guideOpen) return name;
    if (name === 'research' && s.techOpen) return name;
    if (name === 'cities' && s.citiesOpen) return name;
    if (name === 'diplomacy' && s.diplomacyOpen) return name;
    if (name === 'victory' && s.vpExpanded) return name;
    if (name === 'report' && s.reportOpen && s.report) return name;
    if (name === 'panel' && useEmpirePanel.getState().beside) return name;
  }
  return null;
}

/** The dismissible surface on top, or null when there is none or a decision modal is up. */
export function topDismissible(doc: Document): DismissibleOverlay | null {
  if (doc.querySelector('dialog[open]:not([data-dismissible]), [data-game-overlay]:not([data-dismissible])')) return null;
  return OVERLAY_DISMISS_ORDER.find((name) =>
    doc.querySelector(`dialog[open][data-dismissible="${name}"], :not(dialog)[data-dismissible="${name}"]`),
  ) ?? null;
}

export { notePointerDown } from './lastInput';

/** Whether Return has something to go to next. */
function decisionWaits(): boolean {
  const s = useGame.getState(), view = s.views?.[s.seat];
  return !!view && !view.finished && !isReadOnlyObserver(s) && !s.ready[s.seat] && pendingDecisions(view, s.orders[s.seat] ?? [], s.errors[s.seat] ?? [], s).length > 0;
}

/**
 * G15: while something covers the map, the first Return or Escape closes the top surface and is
 * consumed, so the map shows; the next Return is the turn's primary action again (next decision,
 * then End Turn). Installed on window in the capture phase, ahead of every panel's own key
 * handling. Escape defers to an open tooltip or a playing celebration, which each peel first, and
 * over an open Turn report it only skips your playing fights;
 * Return defers to text entry and to a control the player reached with Tab.
 */
export function handleOverlayKey(e: KeyboardEvent): void {
  if (e.key === 'Tab') { noteTab(); return; }
  if ((e.key !== 'Enter' && e.key !== 'Escape') || e.defaultPrevented || e.isComposing || e.repeat || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
  const target = e.target as HTMLElement | null;
  const doc = target?.ownerDocument ?? document;
  const name = topDismissible(doc);
  if (!name) return;
  // A pinned tip inside the modal peels first. Hover hints and celebrations cannot hold it open.
  const modal = doc.querySelector('dialog[open]');
  const tipAbove = modal ? !!modal.querySelector('.tip-bubble.tip-pinned, .unlock-card.pinned') : tipOpen();
  if (e.key === 'Escape' && (tipAbove || (!modal && doc.querySelector('.moment-lane .moment-card, .moment-lane .era-takeover')))) return;
  // While fights are left to play under an open report, Escape is theirs: it only skips them (`queueCamera.ts`, #2428).
  if (e.key === 'Escape' && name === 'report' && fightsLeft(useGame.getState().anim)) return;
  // A moment card (tech unlock, wonder, reward) or the era-up takeover owns Return (its primary action) until it ends.
  if (e.key === 'Enter' && doc.querySelector('.moment-lane .moment-card, .moment-lane .era-takeover')) return;
  if (e.key === 'Enter' && target && target !== doc.body) {
    // A focused target that acts on Return itself (a tech card: Return researches it) keeps it.
    if (ownsKeys(target) || target.closest('[data-enter-activates]')) return;
    if (usingTab() && target.closest('button, a[href], summary, [role="button"], [role="option"], [role="tab"], [role="checkbox"], [role="switch"]')) return;
  }
  // The panel beside the map leaves Return to the next decision. With none left it closes first, so that Return never ends the turn by accident.
  if (e.key === 'Enter' && name === 'panel' && decisionWaits()) return;
  e.preventDefault();
  e.stopPropagation();
  closeDismissibleOverlay(name);
  // Return must hand focus to the map even if the menu trigger still has it;
  // otherwise the next Return reopens that control instead of advancing the turn.
  requestAnimationFrame(() => {
    const active = doc.activeElement;
    if (e.key === 'Enter' || !active || active === doc.body || !active.isConnected) doc.querySelector<HTMLElement>('[data-game-map]')?.focus({ preventScroll: true });
  });
}

/**
 * Mouse and touch players keep working shortcuts: a control activated by the pointer hands focus
 * back to the map, so arrows pan and Return advances decisions or ends the turn instead of re-pressing that control.
 * Keyboard activation (click.detail === 0) keeps focus where it is. Text entry, and controls inside
 * modal surfaces or popovers, manage their own focus.
 */
export function returnFocusAfterPointer(e: MouseEvent): void {
  if (e.detail === 0) return;
  const target = e.target as HTMLElement | null;
  if (target && keepsPointerFocus(target)) return;
  const control = target?.closest?.<HTMLElement>('button, a[href], summary, [role="button"], [role="option"], [role="tab"], label');
  if (!control || keepsPointerFocus(control) || (control.tagName === 'LABEL' && control.querySelector('input, textarea, select')) || control.closest('dialog, [data-game-overlay], .faction-picker')) return;
  const map = control.ownerDocument.querySelector<HTMLElement>('[data-game-map]');
  if (!map) return;
  // Run before the control's own handler: a dialog it opens then restores focus to the map.
  const active = control.ownerDocument.activeElement as HTMLElement | null;
  if (active && keepsPointerFocus(active)) return;
  if (active === control || control.contains(active)) {
    map.focus({ preventScroll: true });
  }
}
