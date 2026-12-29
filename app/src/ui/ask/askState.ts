// The command bar's questions: the open city's forecast they read, and the control an answer points at.
import { create } from 'zustand';
import { useGame } from '../../store';
import type { AdvisorTarget } from '../advisorModel';
import type { ProductionFacts } from '../productionAdvice';
import type { Show } from './questions';

/** `ring`: what "Show me" points at, until the next click or key. */
export const useAsk = create<{ production: ProductionFacts | null; ring: AdvisorTarget }>(() => ({ production: null, ring: null }));
export const ASK_EVENT = 'legatum:ask';
/** Opens the bar, on the answer to one of its written questions if `id` names it. */
export const openAsk = (id?: string) => { window.dispatchEvent(new CustomEvent(ASK_EVENT, { detail: id })); };

/** Opens the place an answer names and points at its control. It never clicks one that gives an order. */
export function show({ go, ring }: Show) {
  go(useGame.getState());
  useAsk.setState({ ring: ring ?? null });
}
