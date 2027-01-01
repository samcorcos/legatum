// Answering a governor who asks for a Forge, from the city's build list or with Return.
import { useLayoutEffect } from 'react';
import { connectionOver } from './connectionWords';
import { itemName } from './data';
import { openForgeAsk } from './governorAsk';
import { nextInCities } from './map/empirePanelShown';
import { answerDecision } from './notice';
import { beforeRunByHand, FORGE, withForge } from './provinces';
import { isReadOnlyObserver, useGame, type State } from './store';
import { pendingDecisions } from './turnFlow';
import type { CityView } from './types';
import { closeTips } from './ui/Tip';
import { unitCardLeads } from './ui/turnLead';

/** How long the question must be on screen, with no other press of Return, before an answer counts. */
export const ASK_PAUSE_MS = 600;
let openedAt = 0, pressedAt = 0, deliberate = false;
const now = () => performance.now();

/** The question on the city panel. */
const askRow = () => document.querySelector<HTMLElement>('.city-panel .cp-ask .prod');
const showAsk = () => askRow()?.closest('.cp-ask')!.scrollIntoView?.({ block: 'nearest' });
/** Whether the Forge's row stands in the open part of the panel, under its fixed heading. */
function askVisible(): boolean {
  const row = askRow(), panel = row?.closest('.city-panel');
  if (!row || !panel) return false;
  const at = row.getBoundingClientRect(), box = panel.getBoundingClientRect(), head = panel.querySelector('.cp-head')?.getBoundingClientRect().bottom ?? box.top;
  const middle = at.top + at.height / 2;
  return at.height > 0 && middle > Math.max(box.top, head) && middle < Math.min(box.bottom, window.innerHeight);
}

/**
 * The panel shows the question: bring it into view, count it as asked, and start its pause. Return builds the Forge, so
 * tapping or holding it to run through the queue must never do so: a press counts only after a pause, on the map and
 * on the question's own buttons. Every press starts the pause again, and so does the question appearing.
 */
export function useForgeAsk(city: number | null, me: number): void {
  useLayoutEffect(() => {
    if (city === null) return;
    showAsk();
    const asked = useGame.getState().forgeAsked;
    if (!asked[me]?.includes(city)) useGame.getState().set({ forgeAsked: { ...asked, [me]: [...(asked[me] ?? []), city] } });
    openedAt = pressedAt = now();
    deliberate = false;
    const press = (e: KeyboardEvent) => {
      if (e.key !== 'Enter') return;
      const at = now();
      deliberate = !e.repeat && at - pressedAt >= ASK_PAUSE_MS;
      pressedAt = at;
      // A focused button clicks by itself on every press, held ones included.
      if (!deliberate && (e.target as Element | null)?.closest?.('.cp-ask')) e.preventDefault();
    };
    // Every button of the question, whoever presses it. The next city's buttons can land under a pointer that has just
    // clicked, so that second click is not an answer; and a key can press a focused button that is scrolled out of view.
    const click = (e: MouseEvent) => {
      if (!(e.target as Element | null)?.closest?.('.cp-ask')) return;
      const hidden = e.detail === 0 && !askVisible();
      if (hidden) showAsk();
      if (hidden || now() - openedAt < ASK_PAUSE_MS) { e.preventDefault(); e.stopPropagation(); }
    };
    window.addEventListener('keydown', press, true);
    window.addEventListener('click', click, true);
    return () => { window.removeEventListener('keydown', press, true); window.removeEventListener('click', click, true); };
  }, [city, me]);
}
/** Return on the map: yes, if the press came after a pause and the question is in view. Out of view, it comes back first. */
export function returnAnswers(city: CityView): void {
  if (!deliberate) return;
  if (askVisible()) answerForge(city, true);
  else showAsk();
}

/** The open city's question while it owns Return. An offer, an attacked city, an empty treasury or a broken order comes first. */
export function leadingAsk(s: State): CityView | null {
  const view = s.views?.[s.seat];
  if (!view || s.ready[s.seat] || s.place || isReadOnlyObserver(s) || (s.client?.kind === 'remote' && s.net && connectionOver(s.net))) return null;
  const orders = s.orders[s.seat] ?? [], errors = s.errors[s.seat] ?? [];
  const city = openForgeAsk(view, orders, errors, s.selection);
  if (!city) return null;
  const decisions = pendingDecisions(view, orders, errors, s);
  return !decisions.length || unitCardLeads(decisions, s.selection, view) ? city : null;
}

/** Give the governor its answer, with Undo, and go on to the next decision as any choice of a build does. */
export function answerForge(city: CityView, build: boolean): void {
  const before = useGame.getState(), view = before.views![before.seat]!;
  const forge = itemName(FORGE, view.players.find((p) => p.id === view.me)?.faction);
  const text = build ? `${city.name} builds a ${forge}.` : `No ${forge} in ${city.name}. You can still build one there yourself.`;
  if (!answerDecision(text, (list) => (build ? withForge(list, city) : beforeRunByHand(list, { type: 'DeclineForge', city: city.id })), undefined, 'commit')) return;
  // Undoing the answer puts the question back in the queue.
  const asked = useGame.getState().forgeAsked;
  useGame.getState().set({ forgeAsked: { ...asked, [view.me]: (asked[view.me] ?? []).filter((id) => id !== city.id) } });
  closeTips();
  document.querySelector<HTMLElement>('[data-game-map]')?.focus({ preventScroll: true });
  const s = useGame.getState();
  const pending = pendingDecisions(view, s.orders[s.seat] ?? [], s.errors[s.seat] ?? [], s);
  if (nextInCities(pending)) return;
  if (pending.length) s.nextDecision();
  else s.select(null);
}
