// The command bar's questions: the open city's forecast they read, and the control an answer points at.
import { create } from 'zustand';
import { useGame } from '../../store';
import type { AdvisorTarget } from '../advisorModel';
import type { ProductionFacts } from '../productionAdvice';
import type { Reply, Said } from './askClaude';
import type { Show } from './questions';

/** `ring`: what "Show me" points at, until the next click or key. */
export const useAsk = create<{ production: ProductionFacts | null; ring: AdvisorTarget }>(() => ({ production: null, ring: null }));
/**
 * The chat in the command bar: earlier questions with their answers, then the one on show, written (`asked`) or typed for
 * Claude (`typed`: no `reply` yet, or null when there is none and `trouble` says why). It outlasts the bar, which closes
 * with the turn, but not the game (`game`: its `sessionResets`), and is never saved.
 */
export interface Chat { game: number; past: Said[]; asked: string | null; typed: { text: string; reply?: Reply | null; trouble?: string } | null }
export const NO_CHAT: Chat = { game: -1, past: [], asked: null, typed: null };
export const useChat = create<Chat>(() => NO_CHAT);
export const ASK_EVENT = 'legatum:ask';
/** Opens the bar, on the answer to one of its written questions if `id` names it. */
export const openAsk = (id?: string) => { window.dispatchEvent(new CustomEvent(ASK_EVENT, { detail: id })); };

/** Opens the place an answer names and points at its control. It never clicks one that gives an order. */
export function show({ go, ring }: Show) {
  go(useGame.getState());
  useAsk.setState({ ring: ring ?? null });
}
