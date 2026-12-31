// Answering an offer or a call to arms, on whichever table shows it: Accept, Decline and Decide later, and their keys.
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { withLocalDiplomacy } from '../diplomacy';
import { useGame } from '../store';
import type { DiplomaticAction, PlayerView } from '../types';
import { freshPress } from './guard';
import { Act } from './parts';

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
      e.preventDefault(); e.stopPropagation();
      if (freshPress()) act();
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, []);
}

/**
 * An offer of theirs is read first: only its own terms show until the player asks to change them. Otherwise what each
 * side could add reads as part of the offer (#4611). Once a term differs the table stays open for changes, so typing an
 * amount back to theirs doesn't close it.
 */
export function useChangeTerms(reading: boolean) {
  const [changing, setChanging] = useState(!reading), pressed = useRef(false);
  if (!reading && !changing) setChanging(true);
  // The button that opened the terms is gone: the keyboard goes to the first one that can change.
  useLayoutEffect(() => {
    if (!changing || !pressed.current) return;
    pressed.current = false;
    document.querySelector<HTMLElement>('dialog.nt .nt-pacts button:not([disabled]), dialog.nt .nt-halves button:not([disabled]), dialog.nt .nt-halves input:not([disabled])')?.focus({ preventScroll: true });
  }, [changing]);
  return { changing, change: () => { pressed.current = true; setChanging(true); }, stop: () => setChanging(false) };
}

/** The answers. Key it by the offer. */
export function ReplyActs({ accept, decline, acceptLabel = 'Accept', primary = true, onAnswer, onLater, onChange }: {
  accept?: DiplomaticAction; decline?: DiplomaticAction; acceptLabel?: ReactNode; primary?: boolean;
  onAnswer(a: DiplomaticAction): void; onLater(): void; /** Opens the terms for a counter-offer. */ onChange?(): void;
}) {
  const later = useRef<HTMLButtonElement>(null);
  // After the dialog is open (Table's layout effect): opening it puts the focus on its first button.
  // An amount typed back to theirs keeps the keyboard.
  useEffect(() => { if (!document.activeElement?.closest('.nt-term')) later.current?.focus({ preventScroll: true }); }, []);
  const answer = (a: DiplomaticAction | undefined) => { if (a && !a.blocked_reason) onAnswer(a); };
  useAnswerKeys({ a: () => answer(accept), d: () => answer(decline) });
  return <div className="nt-acts nt-reply">
    {accept && <Act primary={primary && !accept.blocked_reason} hotkey="A" disabled={!!accept.blocked_reason} data-testid="answer-accept" onClick={() => answer(accept)}>{acceptLabel}</Act>}
    {decline && <Act hotkey="D" data-testid="answer-decline" onClick={() => answer(decline)}>Decline</Act>}
    <Act ref={later} data-testid="answer-later" onClick={onLater}>Decide later</Act>
    {onChange && <Act className="btn nt-act nt-link" data-testid="answer-change" onClick={onChange}>Change terms</Act>}
  </div>;
}
