// Answering an offer or a call to arms, on whichever table shows it: Accept, Decline and Decide later, their keys, and the
// guard that keeps a double click from answering the next offer unread.
import { useEffect, useLayoutEffect, useRef, type ReactNode } from 'react';
import { withLocalDiplomacy } from '../diplomacy';
import { useGame } from '../store';
import type { DiplomaticAction, PlayerView } from '../types';
import { Act } from './parts';

/** The next offer opens in the same place with its buttons under the pointer: for a moment after one answer, another offer
 * takes none, so a double click or a repeated key can't answer an offer nobody has read. */
const SWAP_GUARD_MS = 400;
let answered = { id: -1, at: -Infinity };
const tooSoon = (id: number) => answered.id !== id && performance.now() - answered.at < SWAP_GUARD_MS;
export const markAnswered = (id: number) => { answered = { id, at: performance.now() }; };
/** Their terms came back to the table: the answers take the place of other buttons, on this table or another. */
let returnedAt = -Infinity;
export const markReturned = () => { returnedAt = performance.now(); };
/** Marks a table that goes back to showing their own offer, however it does. */
export function useReturnGuard(reading: boolean) {
  const was = useRef(reading);
  useLayoutEffect(() => { if (reading && !was.current) markReturned(); was.current = reading; }, [reading]);
}

export const replyAction = (view: PlayerView, id: number, accept: boolean) =>
  view.diplomacy.actions.find((a) => a.order.type === 'RespondToProposal' && a.order.proposal === id && a.order.accept === accept);
/** The view with every order queued so far. */
export const plannedView = (view: PlayerView) => { const s = useGame.getState(); return withLocalDiplomacy(view, s.humans, s.orders, s.errors); };
/** A sentence, whatever core's reason ends with. */
export const sentence = (text: string) => (/[.!?]$/.test(text) ? text : `${text}.`);

/** Single-key answers while nothing is being typed: A accepts, D declines. Return never accepts. */
function useAnswerKeys(keys: Record<string, (() => void) | undefined>) {
  const live = useRef(keys);
  live.current = keys;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.repeat || e.isComposing || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
      if ((e.target as HTMLElement | null)?.closest?.('input, textarea, select')) return;
      const act = live.current[e.key.toLowerCase()];
      if (!act) return;
      e.preventDefault(); e.stopPropagation(); act();
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, []);
}

/** The three answers. The second click of a double click must not press one (`tooSoon`, `markReturned`). Key it by the offer. */
export function ReplyActs({ id, accept, decline, acceptLabel = 'Accept', primary = true, onAnswer, onLater }: {
  id: number; accept?: DiplomaticAction; decline?: DiplomaticAction; acceptLabel?: ReactNode; primary?: boolean;
  onAnswer(a: DiplomaticAction): void; onLater(): void;
}) {
  const later = useRef<HTMLButtonElement>(null);
  // After the dialog is open (Table's layout effect): opening it puts the focus on its first button.
  // An amount typed back to theirs keeps the keyboard.
  useEffect(() => { if (!document.activeElement?.closest('.nt-term')) later.current?.focus({ preventScroll: true }); }, []);
  const early = () => tooSoon(id) || performance.now() - returnedAt < SWAP_GUARD_MS;
  const answer = (a: DiplomaticAction | undefined) => {
    if (!a || a.blocked_reason || early()) return;
    markAnswered(id);
    onAnswer(a);
  };
  useAnswerKeys({ a: () => answer(accept), d: () => answer(decline) });
  return <div className="nt-acts nt-reply">
    {accept && <Act primary={primary && !accept.blocked_reason} hotkey="A" disabled={!!accept.blocked_reason} data-testid="answer-accept" onClick={() => answer(accept)}>{acceptLabel}</Act>}
    {decline && <Act hotkey="D" data-testid="answer-decline" onClick={() => answer(decline)}>Decline</Act>}
    <Act ref={later} data-testid="answer-later" onClick={() => { if (!early()) onLater(); }}>Decide later</Act>
  </div>;
}
