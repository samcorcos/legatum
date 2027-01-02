// The advisor's introduction to the Empire view (#4798, #5377): once in each game for each player when the Industrial Age unlocks the 3D zoomed-out map, even with the advisor turned off for that game.
import { create } from 'zustand';
import { useEffect } from 'react';
import { useEmpireOpen } from '../empireUnlock';
import { goTo, useEmpire } from '../map/empire';
import { managed } from '../map/EmpirePanel';
import { joinWords } from '../map/settleAdvice';
import { isReadOnlyObserver, pinKey, useGame } from '../store';
import { pendingDecisions, type PendingDecision } from '../turnFlow';
import { EMPIRE_INTRO } from './advisorTips';
import type { PlayerView } from '../types';
import type { Suggestion } from './advisorModel';
import { NO_CHAT, useAsk, useChat } from './ask/askState';

const STORE = 'legatum.empireIntro.v1', KEPT = 60;
/** On the screen this long, it has been seen, however it goes away. */
export const READ_MS = 5000;

function load(): string[] {
  try { const list: unknown = JSON.parse(localStorage.getItem(STORE) ?? '[]'); return Array.isArray(list) ? list.filter((k) => typeof k === 'string') : []; } catch { return []; }
}
/** The games and players who have seen it (`pinKey`), newest last. Kept in this browser, so a game loaded from an earlier turn does not repeat it. */
export const useEmpireIntroduced = create<{ seen: string[] }>(() => ({ seen: load() }));
export function markIntroduced(key: string | null) {
  const { seen } = useEmpireIntroduced.getState();
  if (!key || seen.includes(key)) return;
  const next = [...seen, key].slice(-KEPT);
  useEmpireIntroduced.setState({ seen: next });
  try { localStorage.setItem(STORE, JSON.stringify(next)); } catch { /* Without storage it may come again after a reload. */ }
}

/** Browser tests open games whose id they cannot know before. */
const shownBefore = (seen: string[], key: string): boolean => !!(globalThis as { __legatumEmpireIntroSeen?: boolean }).__legatumEmpireIntroSeen || seen.includes(key);

/** Decisions he never stands in front of: an offer, a call to arms, a city under attack, an order that needs fixing. */
export const cantWait = (d: PendingDecision): boolean => d.kind === 'diplomacy' || d.kind === 'siege' || !!d.issue;

export const empireIntro = (touch: boolean): Suggestion => ({
  id: EMPIRE_INTRO, title: 'You can now use the Empire view', current: 0, steps: [], next: [],
  why: `It shows all the land you have explored on a flat map. The panel beside it has an overview of your empire, and your ${joinWords(managed())}.`,
  detail: `Zoom all the way out to go there, or ${touch ? 'tap' : 'click'} Empire. Zoom in or ${touch ? 'tap' : 'click'} Tactical to come back.`,
  show: { label: 'Go to the Empire view', go: () => goTo(true) },
});

/** Whether the view has opened for a player who has not been shown it yet. Its button glows until then. */
export function useEmpireNew(): boolean {
  const ready = useEmpire((s) => s.ready), open = useEmpireOpen();
  const key = useGame(pinKey), watching = useGame(isReadOnlyObserver), finished = useGame((s) => !!s.views?.[s.seat]?.finished);
  const seen = useEmpireIntroduced((s) => s.seen);
  return ready && open && !watching && !finished && !!key && !shownBefore(seen, key);
}

/** The introduction, when nothing that can't wait is in front of it and no unit's or city's panel is open, which he would cover. */
export function useEmpireIntro(view: PlayerView | undefined, touch: boolean): Suggestion | null {
  const view3d = useEmpireNew(), busy = useGame((s) => {
    const v = view3d && s.views?.[s.seat];
    return !!v && pendingDecisions(v, s.orders[s.seat] ?? [], s.errors[s.seat], s).some(cantWait);
  }), free = useGame((s) => !s.selection && s.mode === 'normal' && !s.air.what && !s.pingMode);
  const empire = useEmpire((s) => s.empire), introducing = useIntroducing();
  // Found without him, it needs no introduction.
  useEffect(() => { if (view3d && empire) markIntroduced(pinKey(useGame.getState())); }, [view3d, empire]);
  useEffect(() => {
    if (!introducing) return;
    const key = pinKey(useGame.getState()), step = 250;
    let left = READ_MS;
    // Time in a hidden browser tab does not count.
    const timer = setInterval(() => { if (!document.hidden && (left -= step) <= 0) markIntroduced(key); }, step);
    return () => clearInterval(timer);
  }, [introducing]);
  return !view || !view3d || busy || !free || empire ? null : empireIntro(touch);
}
/** He is giving it now. */
export function useIntroducing(): boolean {
  const audience = useAsk((s) => s.talking === 'audience'), about = useChat((s) => s.advice?.id);
  return audience && about === EMPIRE_INTRO;
}
/** Every way the player closes the conversation themselves, rather than the turn going on without it. */
export function conversationClosed() {
  const { advice, past } = useChat.getState(), id = advice?.id;
  if (useAsk.getState().talking !== 'audience' || id !== EMPIRE_INTRO) return;
  markIntroduced(pinKey(useGame.getState()));
  // The player asked nothing yet, so there is no chat to go back to.
  if (!past.length) useChat.setState(NO_CHAT, true);
}
