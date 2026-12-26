// Which incoming Peace offer or manual diplomacy takeover opens now, shared by the desktop plate
// (celebrate/PeaceTalks.tsx) and the phone's (mobile/pages/race/RaceLayer.tsx). The turn's story owns the screen first;
// each pending Peace offer then opens once for this seat, unless a war prompt, Diplomacy or another dialog is up.
// Valid manually shown offers are also marked seen for this seat so deferring them ("Decide later") does not
// immediately trigger an automatic reopen, while still allowing deliberate manual reopening. A new game, seat switch,
// or new turn clears active takeovers, and an offer request whose offer has gone is dropped.
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { incomingOffers } from './diplomacy';
import { useGame } from './store';
import { pendingDecisions } from './turnFlow';
import type { PeaceProposal, ResourceTerm, TeamId, TreatyKind } from './types';

/** Explicit arbitration between manual `diplomacyTakeover` requests and automatic incoming Peace offers. */
export type PeaceTalksScreen =
  | { kind: 'idle' }
  | { kind: 'deal'; team: TeamId; initialKind?: TreatyKind | null; initialGold?: number; initialGpt?: number; initialResources?: ResourceTerm[] }
  | { kind: 'war'; team: TeamId }
  | { kind: 'offer'; proposal: PeaceProposal; source: 'manual' | 'automatic' };

const externalDialogQuery = () => !!document.querySelector('dialog[open]:not(.peace-talks)');

/** Reactively observe any non-PeaceTalks modal dialog so pending Peace offers open as soon as it closes. */
function useExternalDialogOpen(): boolean {
  const [open, setOpen] = useState(externalDialogQuery);
  useEffect(() => {
    const check = () => setOpen(externalDialogQuery());
    const observer = new MutationObserver(check);
    observer.observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ['open'] });
    check();
    return () => observer.disconnect();
  }, []);
  return open;
}

/** `storyHolds`: the turn's story is on screen or about to be (celebrate's `useCelebration`: holding or active). */
export function usePeaceOffer(storyHolds: boolean): {
  offer: PeaceProposal | undefined;
  screen: PeaceTalksScreen;
  close(): void;
  closeManual(): void;
  closeAutomatic(): void;
} {
  const view = useGame((s) => s.views?.[s.seat]);
  const seat = useGame((s) => s.seat);
  const client = useGame((s) => s.client);
  const warPrompt = useGame((s) => s.warPrompt);
  const diplomacyOpen = useGame((s) => s.diplomacyOpen);
  const request = useGame((s) => s.diplomacyTakeover);
  const orders = useGame((s) => s.orders);
  const errors = useGame((s) => s.errors);
  const humans = useGame((s) => s.humans);
  const externalDialogOpen = useExternalDialogOpen();

  const [automatic, setAutomatic] = useState<number | null>(null);
  const seen = useRef(new Set<string>());
  const prevClient = useRef(client);
  const prevSeat = useRef(seat);
  const lastTurn = useRef(view?.turn);

  useEffect(() => {
    if (prevClient.current === client) return;
    prevClient.current = client;
    seen.current.clear();
    setAutomatic(null);
    if (useGame.getState().diplomacyTakeover !== null) useGame.getState().set({ diplomacyTakeover: null });
  }, [client]);

  useEffect(() => {
    if (prevSeat.current === seat) return;
    prevSeat.current = seat;
    setAutomatic(null);
    if (useGame.getState().diplomacyTakeover !== null) useGame.getState().set({ diplomacyTakeover: null });
  }, [seat]);

  useEffect(() => {
    if (view && lastTurn.current !== undefined && lastTurn.current !== view.turn) {
      setAutomatic(null);
      if (useGame.getState().diplomacyTakeover !== null) useGame.getState().set({ diplomacyTakeover: null });
    }
    lastTurn.current = view?.turn;
  }, [view?.turn]);

  // A manual diplomacy takeover supersedes any automatic offer cleanly instead of leaving a stale offer behind it.
  useEffect(() => {
    if (request && automatic !== null) setAutomatic(null);
  }, [request, automatic]);

  const offers = useMemo(() => {
    if (!view || view.finished) return [];
    const pending = pendingDecisions(view, orders[seat] ?? [], errors[seat] ?? [], { humans, orders, errors });
    return incomingOffers(view).filter((p) => (p.kind ?? 'Peace') === 'Peace' && pending.some((d) => d.kind === 'diplomacy' && d.id === p.id));
  }, [view, orders, errors, humans, seat]);

  useEffect(() => {
    if (automatic !== null && !offers.some((p) => p.id === automatic)) setAutomatic(null);
    if (request?.mode === 'offer' && !offers.some((p) => p.id === request.id)) {
      useGame.getState().set({ diplomacyTakeover: null });
    }
  }, [automatic, request, offers]);

  // A valid manually shown offer counts as seen for this seat so deferring it ("Decide later") does not
  // immediately auto-open it again when Diplomacy closes, while still allowing deliberate manual reopening.
  useEffect(() => {
    if (request?.mode === 'offer' && offers.some((p) => p.id === request.id)) {
      seen.current.add(`${seat}:${request.id}`);
    }
  }, [request, offers, seat]);

  useEffect(() => {
    // Recheck the live dialog query immediately before auto-opening: a sibling's layout effect can open
    // a modal dialog in the same commit before the MutationObserver state update reaches this effect.
    if (!view || view.finished || request || automatic !== null || storyHolds || warPrompt || diplomacyOpen || externalDialogOpen || externalDialogQuery()) return;
    const next = offers.find((p) => !seen.current.has(`${seat}:${p.id}`));
    if (next) {
      seen.current.add(`${seat}:${next.id}`);
      setAutomatic(next.id);
    }
  }, [view, request, automatic, storyHolds, seat, offers, warPrompt, diplomacyOpen, externalDialogOpen]);

  const closeManual = useCallback(() => {
    useGame.getState().set({ diplomacyTakeover: null });
  }, []);
  const closeAutomatic = useCallback(() => {
    setAutomatic(null);
  }, []);
  const close = useCallback(() => {
    setAutomatic(null);
    if (useGame.getState().diplomacyTakeover?.mode === 'offer') {
      useGame.getState().set({ diplomacyTakeover: null });
    }
  }, []);

  const screen: PeaceTalksScreen = (() => {
    if (!view || view.finished) return { kind: 'idle' };
    if (request?.mode === 'deal') {
      return { kind: 'deal', team: request.team, initialKind: request.kind, initialGold: request.gold, initialGpt: request.gpt, initialResources: request.resources };
    }
    if (request?.mode === 'war') return { kind: 'war', team: request.team };
    if (request?.mode === 'offer') {
      const proposal = offers.find((p) => p.id === request.id);
      return proposal ? { kind: 'offer', proposal, source: 'manual' } : { kind: 'idle' };
    }
    if (automatic !== null) {
      const proposal = offers.find((p) => p.id === automatic);
      return proposal ? { kind: 'offer', proposal, source: 'automatic' } : { kind: 'idle' };
    }
    return { kind: 'idle' };
  })();

  return {
    offer: screen.kind === 'offer' ? screen.proposal : undefined,
    screen,
    close,
    closeManual,
    closeAutomatic,
  };
}
