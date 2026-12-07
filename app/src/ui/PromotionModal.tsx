// Turn-flow veteran promotion popup: opens automatically when an own ground combat unit has an
// unpicked binary A/B specialization ready (free action — does not consume the unit's turn).
// Pressing 1 or 2 (or clicking a perk) queues PromoteUnit and advances to the next qualifying unit
// or focuses the promoted unit so the player can act with it immediately. Esc defers for this turn
// (still accessible from the TurnBar decision or UnitPanel fallback).
import { useEffect, useId, useMemo, useRef } from 'react';
import { itemName } from '../data';
import { promoteUnit } from '../commands';
import { pendingPromoteOrder } from '../orders';
import { PROMOTION_HEAL_HP, perkName, perkSummary } from '../promotion';
import { pendingAlarms, useGame } from '../store';
import type { VeteranPerk } from '../types';
import { Star } from '../brand/ornaments';
import { Kbd } from './bits';
import { closeTips } from './Tip';
import { UnitBadge } from './UnitAction';
import { useCoarsePointer } from './useCoarsePointer';
import './PromotionModal.css';

const FOCUSABLE = 'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

/** True only when this modal is the topmost game overlay and no native <dialog open> sits above it. */
function isTopmostOverlay(el: HTMLElement | null): boolean {
  if (!el) return false;
  if (document.querySelector('dialog[open]')) return false;
  const overlays = document.querySelectorAll('[data-game-overlay]');
  return overlays.length > 0 && overlays[overlays.length - 1] === el;
}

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
  const set = useGame((s) => s.set);
  const touch = useCoarsePointer();
  const titleId = useId();
  const modalRef = useRef<HTMLDivElement>(null);
  const sheetRef = useRef<HTMLDivElement>(null);
  const firstChoiceRef = useRef<HTMLButtonElement>(null);
  const prevFocusRef = useRef<HTMLElement | null>(null);

  const unpicked = useMemo(() => {
    if (!view) return [];
    return view.units
      .filter((u) => u.owner === view.me && u.promotion_choices != null && !pendingPromoteOrder(orders, u.id))
      .sort((a, b) => a.id - b.id);
  }, [view, orders]);

  const freeTechsPending = !!view?.actions?.free_techs
    && !orders.some((o) => o.type === 'Action' && o.action.action === 'ChooseFreeTechs');
  const freeTechsPromptUp = freeTechsPending && freeTechsPrompted !== view?.turn;

  const up = !observerActive
    && !!view
    && !view.finished
    && alarms.length === 0
    && !introOpen
    && !freeTechsOpen
    && !freeTechsPromptUp
    && unpicked.length > 0
    && (forcedOpen || dismissed !== view.turn);

  const unit = unpicked[0] ?? null;

  const dismiss = () => {
    if (!view) return;
    set({
      promotionModalOpen: false,
      promotionModalDismissed: { ...useGame.getState().promotionModalDismissed, [view.me]: view.turn },
    });
  };

  const choose = (perk: VeteranPerk) => {
    if (!unit) return;
    const last = unpicked.length <= 1;
    if (!promoteUnit(unit.id, perk)) return;
    if (last) {
      set({ promotionModalOpen: false });
      useGame.getState().select({ kind: 'unit', id: unit.id }, true);
    }
  };

  // Capture prior focus on open and restore it when the modal closes.
  useEffect(() => {
    if (!up) return;
    closeTips();
    const prior = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    prevFocusRef.current = prior;
    firstChoiceRef.current?.focus({ preventScroll: true });
    return () => {
      const target = prevFocusRef.current;
      prevFocusRef.current = null;
      if (target && target.isConnected) target.focus({ preventScroll: true });
    };
  }, [up, seat]);

  // Keep focus on the first perk when advancing from one qualifying unit to the next.
  useEffect(() => {
    if (up && isTopmostOverlay(modalRef.current)) {
      firstChoiceRef.current?.focus({ preventScroll: true });
    }
  }, [up, unit?.id]);

  useEffect(() => {
    if (!up || !unit?.promotion_choices) return;
    const choices = unit.promotion_choices;
    const onKey = (e: KeyboardEvent) => {
      if (!isTopmostOverlay(modalRef.current)) return;
      if (e.key === 'Tab') {
        const sheet = sheetRef.current;
        if (!sheet) return;
        const nodes = Array.from(sheet.querySelectorAll<HTMLElement>(FOCUSABLE));
        if (!nodes.length) return;
        const first = nodes[0];
        const last = nodes[nodes.length - 1];
        const active = document.activeElement as HTMLElement | null;
        if (!active || !sheet.contains(active)) {
          e.preventDefault();
          (e.shiftKey ? last : first).focus({ preventScroll: true });
        } else if (e.shiftKey && active === first) {
          e.preventDefault();
          last.focus({ preventScroll: true });
        } else if (!e.shiftKey && active === last) {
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
        dismiss();
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  });

  if (!up || !view || !unit || !unit.promotion_choices) return null;

  const faction = view.players.find((p) => p.id === unit.owner)?.faction;
  const unitName = itemName({ kind: 'Unit', unit: unit.kind }, faction);
  const tier = (unit.promotions?.length ?? 0) + 1;
  const heal = Math.min(PROMOTION_HEAL_HP, Math.max(0, 100 - unit.hp));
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
            <span><Star size={11} /> Veteran Promotion · Tier {tier}</span>
            {unpicked.length > 1 && <span className="promo-queue">1 of {unpicked.length} ready</span>}
          </div>
          <div className="promo-title-row">
            <UnitBadge unit={unit} size={44} faction={faction} />
            <div className="promo-title-copy">
              <h2 id={titleId}>{unitName}</h2>
              <div className="promo-meta">
                <span className="promo-heal-badge" data-testid="promo-modal-heal">
                  +{PROMOTION_HEAL_HP} health{heal === 0 ? ' (full)' : heal < PROMOTION_HEAL_HP ? ` (+${heal} to full)` : ''}
                </span>
                <span className="promo-free-note">Free action — this unit still acts this turn</span>
              </div>
            </div>
          </div>
        </div>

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
          <span className="promo-persist">Persists through unit upgrades.</span>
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
