import { useEffect } from 'react';
import { declaredWarTeams } from './empires';
import { useGame } from './store';
import type { MissionStop } from './missions/stops';
import type { Order, PlayerView, TeamId } from './types';

/** How long the confirmation stays over the map (G17): a few seconds, or until the next action. */
export const NOTICE_MS = 6000;
let seq = 0;
type Feedback = Parameters<ReturnType<typeof useGame.getState>['editOrders']>[1];

/**
 * G17: queue a decision's orders and confirm it over the map, with Undo. `reopenOffer` reopens the
 * diplomacy inbox at that empire on Undo, so the restored offer can be answered again. `declaredWarTeam`
 * gates and tracks a War declaration notice so a rejected declaration never confirms or names a stranger (#2805).
 * Returns false when the edit changed nothing or its declaration failed validation.
 */
export function answerDecision(
  text: string | (() => string),
  edit: (orders: Order[], view: PlayerView, stops: MissionStop[]) => Order[],
  reopenOffer?: number,
  feedback?: Feedback,
  declaredWarTeam?: TeamId,
): boolean {
  const s = useGame.getState();
  const before = s.orders[s.seat], stops = s.missionStops[s.seat] ?? [];
  s.editOrders(edit, feedback);
  const next = useGame.getState();
  const after = next.orders[s.seat];
  if (after === before) return false;
  if (declaredWarTeam !== undefined && !declaredWarTeams(after, next.errors[s.seat]).includes(declaredWarTeam)) return false;
  // The answer may have left a queued market purchase less Gold (`store.ts::editOrders`).
  const also = next.notice?.after === after ? next.notice : null;
  const message = `${typeof text === 'function' ? text() : text}${also ? ` ${also.text}` : ''}`;
  next.set({ notice: { id: ++seq, text: message, ...(also?.tone ? { tone: also.tone } : {}), seat: s.seat, before, stops, after, reopenOffer, ...(declaredWarTeam !== undefined ? { declaredWarTeam } : {}) } });
  return true;
}

/** Undo the confirmed decision: restore the orders from before it, and reopen its offer. */
export function undoNotice(): void {
  const s = useGame.getState();
  const n = s.notice;
  if (!n) return;
  if (n.seat !== s.seat || s.orders[s.seat] !== n.after) { s.set({ notice: null }); return; }
  s.editOrders((_, __, stops) => { stops.splice(0, stops.length, ...n.stops); return n.before; });
  // Undoing an answer puts the offer or call back in front of you, not the list it came from.
  s.set({ notice: null, ...(n.reopenOffer !== undefined ? { diplomacyTakeover: { mode: 'offer', id: n.reopenOffer } } : {}) });
}

/** G19: Z (or Ctrl/Cmd+Z) undoes the last answer while its notice shows, except in text entry. */
function undoKey(e: KeyboardEvent) {
  if (e.defaultPrevented || e.isComposing || e.repeat || e.altKey || e.shiftKey || e.key.toLowerCase() !== 'z') return;
  if ((e.target as HTMLElement | null)?.closest?.('input, textarea, select, [contenteditable=""], [contenteditable="true"]')) return;
  e.preventDefault();
  e.stopPropagation();
  undoNotice();
}

/**
 * The notice's lifetime (ui/DecisionNotice.tsx): it goes after NOTICE_MS, and Z undoes it while it shows.
 */
export function useNoticeLifetime(): void {
  const notice = useGame((s) => s.notice);
  useEffect(() => {
    if (!notice) return;
    const timer = setTimeout(() => { if (useGame.getState().notice?.id === notice.id) useGame.getState().set({ notice: null }); }, NOTICE_MS);
    window.addEventListener('keydown', undoKey, true);
    return () => { clearTimeout(timer); window.removeEventListener('keydown', undoKey, true); };
  }, [notice]);
}
