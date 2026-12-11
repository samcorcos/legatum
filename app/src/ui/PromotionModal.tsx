// Turn-flow veteran promotion popup: opens automatically when an own ground combat unit has an
// unpicked binary A/B specialization ready (free action — does not consume the unit's turn).
// Pressing 1 or 2 (or clicking a perk) queues PromoteUnit and advances to the next qualifying unit
// or focuses the promoted unit so the player can act with it immediately. Esc defers for this turn
// (still accessible from the TurnBar decision or UnitPanel fallback).
import { useEffect, useId, useMemo, useRef, useState } from 'react';
import { itemName, unitClass } from '../data';
import { promoteUnit, renameUnit } from '../commands';
import { pendingPromoteOrder, pendingRenameOrder } from '../orders';
import { MAX_UNIT_NAME_CHARS, MAX_VETERAN_TIERS, defaultVeteranName, perkName, perkSummary } from '../promotion';
import { pendingAlarms, useGame } from '../store';
import type { VeteranPerk } from '../types';
import { Star } from '../brand/ornaments';
import { Kbd } from './bits';
import { closeTips } from './Tip';
import { UnitBadge } from './UnitAction';
import { useCoarsePointer } from './useCoarsePointer';
import './PromotionModal.css';

const FOCUSABLE = 'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';
const DEFAULT_MODAL_Z = 68;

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
  const [active, setActive] = useState(false);
  const [nameDraft, setNameDraft] = useState('');
  // A name typed before Later is kept for that unit when the popup comes back.
  // A draft remembers the name it started from: once another control (the unit card) queues a different name, it is dropped.
  const drafts = useRef(new Map<number, { text: string; from: string }>());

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
  const unitFaction = unit && view ? view.players.find((p) => p.id === unit.owner)?.faction : undefined;
  // The last veteran perk also earns the unit its regimental name: the picker offers the default to keep or replace.
  const naming = !!unit && (unit.promotions?.length ?? 0) + 1 === MAX_VETERAN_TIERS;
  // The name the unit will carry if nothing more is typed: a rename already queued (from the unit card), else its own or default name.
  const defaultName = unit && naming ? unit.name ?? defaultVeteranName(unitFaction, unitClass(unit.kind), unit.id) : '';
  const effectiveName = unit && naming ? pendingRenameOrder(orders, unit.id)?.name ?? defaultName : '';
  useEffect(() => {
    const draft = unit ? drafts.current.get(unit.id) : undefined;
    setNameDraft(draft && draft.from === effectiveName ? draft.text : effectiveName);
  }, [unit?.id, effectiveName]);

  // Observe DOM overlays / native dialogs so focus and keyboard ownership wait while a covering
  // overlay (e.g. UnitIntro, Cinematic, AlarmScreen) is mounted, even earlier in DOM order.
  useEffect(() => {
    if (!up) {
      setActive(false);
      return;
    }
    const sync = () => setActive(isActiveOverlay(modalRef.current));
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
    const name = nameDraft.trim().replace(/\s+/g, ' ');
    if (naming && name && name !== effectiveName && Array.from(name).length <= MAX_UNIT_NAME_CHARS) renameUnit(unit.id, name);
    if (last) {
      set({ promotionModalOpen: false });
      useGame.getState().select({ kind: 'unit', id: unit.id }, true);
    }
  };

  // Capture prior focus and move focus into the modal only when it becomes the active overlay,
  // and restore prior focus when it closes (not when covered by another modal).
  useEffect(() => {
    if (!active) return;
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

  useEffect(() => {
    if (!active || !unit?.promotion_choices) return;
    const choices = unit.promotion_choices;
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
        dismiss();
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  });

  if (!up || !view || !unit || !unit.promotion_choices) return null;

  const faction = unitFaction;
  const unitName = itemName({ kind: 'Unit', unit: unit.kind }, faction);
  const tier = (unit.promotions?.length ?? 0) + 1;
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
                <span className="promo-free-note">Free action — this unit still acts this turn</span>
              </div>
            </div>
          </div>
        </div>

        {naming && (
          <label className="promo-name" data-testid="promo-modal-name">
            <span className="promo-name-label">Name this veteran</span>
            <input
              type="text"
              className="promo-name-input"
              data-testid="promo-modal-name-input"
              value={nameDraft}
              maxLength={MAX_UNIT_NAME_CHARS * 2}
              spellCheck={false}
              autoComplete="off"
              onChange={(e) => {
                const next = e.target.value;
                if (Array.from(next.trim().replace(/\s+/g, ' ')).length > MAX_UNIT_NAME_CHARS) return;
                setNameDraft(next);
                drafts.current.set(unit.id, { text: next, from: effectiveName });
              }}
              onKeyDown={(e) => {
                if (e.key === 'Enter') { e.preventDefault(); firstChoiceRef.current?.focus({ preventScroll: true }); }
                else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); dismiss(); }
              }}
            />
            <span className="promo-name-hint">Keep this name or type your own. Then pick a perk.</span>
          </label>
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
