// Turn-flow veteran promotion popup: opens automatically when an own combat unit or aircraft has an
// unpicked binary A/B specialization ready (free action — does not consume the unit's turn).
// Pressing 1 or 2 (or clicking a perk) queues PromoteUnit and advances to the next qualifying unit
// or focuses the promoted unit so the player can act with it immediately. Esc defers for this turn
// (still accessible from the TurnBar decision or UnitPanel fallback).
import { useCallback, useEffect, useId, useMemo, useRef, useState } from 'react';
import { useCelebration } from '../celebrate/MomentLane';
import { itemName } from '../data';
import { promoteUnit, releaseHeldUnit } from '../commands';
import { perkName, perkSummary } from '../promotion';
import { promotionNamesUnit, promotionOffered, promotionTier, readyPromotions, type Promotable } from '../promotionChoices';
import { pendingAlarms, useGame } from '../store';
import type { VeteranPerk } from '../types';
import { Star } from '../brand/ornaments';
import { Kbd } from './bits';
import { closeTips } from './Tip';
import { useConnectionOver } from './turnLead';
import { UnitBadge } from './UnitAction';
import { useCoarsePointer } from './useCoarsePointer';
import './PromotionModal.css';

const FOCUSABLE = 'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';
const DEFAULT_MODAL_Z = 68;
/** A window that comes up by itself as a card or an alarm closes takes no key and no perk this long: that press was for them. Later still works: it loses nothing. */
const PROMOTION_ARM_MS = 600;

const HIGHER_OVERLAY_TESTIDS = new Set([
  'unit-intro',
  'moment-film',
  'opening-cinematic',
  'people-intro',
  'alarm-screen',
  'free-techs-prompt',
  'war-takeover',
  'deal-table',
  'peace-talks',
]);

function parsedZIndex(el: Element): number | null {
  const raw = window.getComputedStyle(el).zIndex;
  if (!raw || raw === 'auto') return null;
  const n = Number(raw);
  return Number.isFinite(n) ? n : null;
}

/** True only when `modal` is the active topmost overlay (no <dialog open>, no higher-z-index or
 * higher-priority overlay earlier in DOM order, and no later equal-z-index overlay). */
function isActiveOverlay(modal: HTMLElement | null): boolean {
  if (!modal || !modal.isConnected) return false;
  if (document.querySelector('dialog[open]')) return false;
  const myZ = parsedZIndex(modal) ?? DEFAULT_MODAL_Z;
  const overlays = Array.from(document.querySelectorAll<HTMLElement>('[data-game-overlay]'));
  const myIdx = overlays.indexOf(modal);
  if (myIdx < 0) return false;
  for (let i = 0; i < overlays.length; i++) {
    const other = overlays[i];
    if (!other || other === modal || other.contains(modal) || modal.contains(other)) continue;
    const otherZ = parsedZIndex(other);
    if (otherZ !== null && otherZ > myZ) return false;
    if ((otherZ === null || otherZ === myZ) && i > myIdx) return false;
    const kind = other.getAttribute('data-game-overlay');
    const tid = other.getAttribute('data-testid');
    if (kind === 'film' || kind === 'wonder' || (tid !== null && HIGHER_OVERLAY_TESTIDS.has(tid))) {
      return false;
    }
  }
  return true;
}

type PromotionOverlayState = 'hidden' | 'covered' | 'active';

export function PromotionModal() {
  const view = useGame((s) => (s.views ? s.views[s.seat] : null));
  const orders = useGame((s) => s.orders[s.seat] ?? []);
  const observerActive = useGame((s) => s.observer.active);
  const seat = useGame((s) => s.seat);
  const introOpen = useGame((s) => s.introSeats.includes(s.seat));
  const freeTechsOpen = useGame((s) => s.freeTechsOpen);
  const freeTechsPrompted = useGame((s) => s.freeTechsPrompted[s.views?.[s.seat]?.me ?? -1]);
  const forcedOpen = useGame((s) => s.promotionModalOpen);
  const dismissed = useGame((s) => s.promotionModalDismissed[s.views?.[s.seat]?.me ?? -1]);
  const alarms = useGame(pendingAlarms);
  // Your fights, the alarms and the story cards come first (#4450); a Promote button or This Turn asks for it sooner.
  const { telling } = useCelebration();
  const waits = alarms.length > 0 || (telling && !forcedOpen);
  const set = useGame((s) => s.set);
  // Once an online connection is over, the banner's Rejoin leads: the popup closes and comes back with the connection. The unit's card still offers the perks.
  const connectionOver = useConnectionOver();
  const touch = useCoarsePointer();
  const titleId = useId();
  const modalRef = useRef<HTMLDivElement>(null);
  const sheetRef = useRef<HTMLDivElement>(null);
  const firstChoiceRef = useRef<HTMLButtonElement>(null);
  const prevFocusRef = useRef<HTMLElement | null>(null);
  const prevContextRef = useRef<{ seat: number; turn: number | undefined } | null>(null);
  const [overlayState, setOverlayState] = useState<PromotionOverlayState>('hidden');
  const active = overlayState === 'active';

  // Land units, then based aircraft, in the order This Turn names them (promotionChoices.ts::readyPromotions).
  const unpicked = useMemo((): Promotable[] => {
    return view ? readyPromotions(view, orders) : [];
  }, [view, orders]);

  const freeTechsPending = !!view?.actions?.free_techs
    && !orders.some((o) => o.type === 'Action' && o.action.action === 'ChooseFreeTechs');
  const freeTechsPromptUp = freeTechsPending && freeTechsPrompted !== view?.turn;

  const up = !observerActive
    && !connectionOver
    && !!view
    && !view.finished
    && !waits
    && !introOpen
    && !freeTechsOpen
    && !freeTechsPromptUp
    && unpicked.length > 0
    && promotionOffered(forcedOpen, dismissed, view.turn);

  // Opened from a This Turn prompt (which selects that unit or aircraft): show the one it named.
  const selection = useGame((s) => s.selection);
  const asked = forcedOpen && selection
    ? unpicked.find((p) => p.id === selection.id && selection.kind === (p.air ? 'air' : 'unit'))
    : undefined;
  const unit = asked ?? unpicked[0] ?? null;
  const unitFaction = unit && view ? view.players.find((p) => p.id === unit.owner)?.faction : undefined;
  // The last veteran perk also earns an unnamed unit its name (promotionChoices.ts::promotionNamesUnit).
  const naming = !!unit && promotionNamesUnit(unit);

  // Clear a stale forced-open flag if no promotable units remain, the game finishes or enters
  // observer mode, or the active seat/turn changes so a later promotion on the same dismissed turn
  // does not unexpectedly pop the modal back open.
  useEffect(() => {
    const prev = prevContextRef.current;
    const contextChanged = prev !== null && (prev.seat !== seat || prev.turn !== view?.turn);
    prevContextRef.current = { seat, turn: view?.turn };
    if (!forcedOpen) return;
    if (observerActive || !view || view.finished || unpicked.length === 0 || contextChanged) {
      set({ promotionModalOpen: false });
    }
  }, [forcedOpen, observerActive, view, seat, unpicked.length, set]);

  // Observe DOM overlays / native dialogs so focus and keyboard ownership wait while a covering
  // overlay (e.g. UnitIntro, Cinematic, AlarmScreen) is mounted, even earlier in DOM order.
  useEffect(() => {
    if (!up) {
      setOverlayState('hidden');
      return;
    }
    const sync = () => setOverlayState(isActiveOverlay(modalRef.current) ? 'active' : 'covered');
    sync();
    const observer = new MutationObserver(sync);
    observer.observe(document.body, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ['open', 'data-game-overlay', 'style', 'class'],
    });
    return () => observer.disconnect();
  }, [up, seat, unit?.id]);

  const waited = useRef(false);
  const armedAt = useRef(0);
  useEffect(() => {
    if (waits) { waited.current = true; return; }
    // Only a window that opens by itself, straight after another screen: one the player asked for answers at once.
    if (forcedOpen) armedAt.current = 0;
    else if (up && waited.current) armedAt.current = performance.now() + PROMOTION_ARM_MS;
    waited.current = false;
  }, [waits, up, forcedOpen]);

  const dismiss = useCallback(() => {
    if (!view) return;
    set({
      promotionModalOpen: false,
      promotionModalDismissed: { ...useGame.getState().promotionModalDismissed, [view.me]: view.turn },
    });
    releaseHeldUnit();
  }, [view, set]);

  const choose = useCallback((perk: VeteranPerk) => {
    if (!unit || performance.now() < armedAt.current) return;
    const last = unpicked.length <= 1;
    if (!promoteUnit(unit.id, perk)) return;
    if (last) {
      set({ promotionModalOpen: false });
      if (unit.occupation_lock == null) useGame.getState().select({ kind: unit.air ? 'air' : 'unit', id: unit.id }, true);
    }
    releaseHeldUnit();
  }, [unit, unpicked.length, set]);

  // Capture prior focus and move focus into the modal only when it becomes the active overlay,
  // and restore prior focus when it closes (not when covered by another modal).
  useEffect(() => {
    // A film from the turn's report can mount in the same update that activates this card, before the observer above
    // has seen it: check again, so focus is not taken from the film.
    if (!active || !isActiveOverlay(modalRef.current)) return;
    closeTips();
    const prior = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    if (prior && !modalRef.current?.contains(prior)) {
      prevFocusRef.current = prior;
    }
    firstChoiceRef.current?.focus({ preventScroll: true });
  }, [active, seat, unit?.id]);

  useEffect(() => {
    if (!up) return;
    return () => {
      const target = prevFocusRef.current;
      prevFocusRef.current = null;
      if (target && target.isConnected) target.focus({ preventScroll: true });
    };
  }, [up, seat]);

  const unitChoices = unit?.promotion_choices;
  useEffect(() => {
    if (!active || !unitChoices) return;
    const choices = unitChoices;
    const onKey = (e: KeyboardEvent) => {
      if (!isActiveOverlay(modalRef.current)) return;
      if (e.key === 'Tab') {
        const sheet = sheetRef.current;
        if (!sheet) return;
        const nodes = Array.from(sheet.querySelectorAll<HTMLElement>(FOCUSABLE));
        if (!nodes.length) return;
        const first = nodes[0];
        const last = nodes[nodes.length - 1];
        if (!first || !last) return;
        const focused = document.activeElement as HTMLElement | null;
        if (!focused || !sheet.contains(focused)) {
          e.preventDefault();
          (e.shiftKey ? last : first).focus({ preventScroll: true });
        } else if (e.shiftKey && focused === first) {
          e.preventDefault();
          last.focus({ preventScroll: true });
        } else if (!e.shiftKey && focused === last) {
          e.preventDefault();
          first.focus({ preventScroll: true });
        }
        return;
      }
      if (e.repeat || e.isComposing || e.metaKey || e.ctrlKey || e.altKey) return;
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable)) return;
      if (e.key === '1') {
        e.preventDefault();
        e.stopPropagation();
        choose(choices[0]);
      } else if (e.key === '2') {
        e.preventDefault();
        e.stopPropagation();
        choose(choices[1]);
      } else if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        if (performance.now() >= armedAt.current) dismiss();
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [active, unitChoices, choose, dismiss]);

  if (!up || !view || !unit || !unit.promotion_choices) return null;

  const faction = unitFaction;
  const unitName = itemName({ kind: 'Unit', unit: unit.kind }, faction);
  const tier = promotionTier(unit);
  const choices = unit.promotion_choices;

  return (
    <div
      ref={modalRef}
      className="promo-modal"
      role="dialog"
      aria-modal="true"
      aria-labelledby={titleId}
      data-game-overlay
      data-testid="promotion-modal"
    >
      <div ref={sheetRef} className="promo-sheet">
        <div className="promo-head">
          <div className="promo-eyebrow">
            <span><Star size={11} /> {unit.air ? 'Air' : 'Veteran'} Promotion · Tier {tier}</span>
            {unpicked.length > 1 && <span className="promo-queue">1 of {unpicked.length} ready</span>}
          </div>
          <div className="promo-title-row">
            <UnitBadge unit={unit} size={44} faction={faction} />
            <div className="promo-title-copy">
              <h2 id={titleId}>{unitName}</h2>
              <div className="promo-meta">
                <span className="promo-free-note">{unit.air ? 'Free action: this aircraft still flies this turn.' : unit.occupation_lock != null ? 'Free action.' : 'Free action: this unit still acts this turn.'}</span>
              </div>
            </div>
          </div>
        </div>

        {naming && (
          <p className="promo-name-teaser" data-testid="promo-modal-name">
            <Star size={11} /> {unit.air ? 'This promotion gives the aircraft its name.' : 'This promotion names the unit after its battles.'}
          </p>
        )}

        <div className="promo-choices">
          {choices.map((perk, idx) => (
            <button
              key={perk}
              ref={idx === 0 ? firstChoiceRef : undefined}
              type="button"
              className="promo-card"
              data-testid={`promo-modal-choice-${perk}`}
              onClick={() => choose(perk)}
            >
              <span className="promo-card-top">
                {!touch && <Kbd>{idx + 1}</Kbd>}
                <span className="promo-card-name">{perkName(perk)}</span>
              </span>
              <span className="promo-card-effect">{perkSummary(perk)}</span>
            </button>
          ))}
        </div>

        <div className="promo-foot">
          <span className="promo-persist">Kept when it upgrades.</span>
          <button
            type="button"
            className="btn quiet"
            data-testid="promo-modal-dismiss"
            onClick={dismiss}
          >
            Later{!touch && <> <Kbd>Esc</Kbd></>}
          </button>
        </div>
      </div>
    </div>
  );
}
