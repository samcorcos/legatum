// Which incoming Peace offer opens its full-screen talks now, shared by the desktop plate (celebrate/PeaceTalks.tsx)
// and the phone's (mobile/pages/race/PeaceTalksPlate.tsx). The turn's story owns the screen first; each pending Peace
// offer then opens once for this seat, unless a war prompt, Diplomacy or another dialog is up. A new turn closes any
// deal or war plate (`diplomacyTakeover`), and an offer request whose offer has gone is dropped.
import { useEffect, useRef, useState } from 'react';
import { incomingOffers } from './diplomacy';
import { useGame } from './store';
import { pendingDecisions } from './turnFlow';
import type { PeaceProposal } from './types';

/** `storyHolds`: the turn's story is on screen or about to be (celebrate's `useCelebration`: holding or active). */
export function usePeaceOffer(storyHolds: boolean): { offer: PeaceProposal | undefined; close(): void } {
  const view = useGame((s) => s.views?.[s.seat]);
  const seat = useGame((s) => s.seat);
  const client = useGame((s) => s.client);
  const warPrompt = useGame((s) => s.warPrompt);
  const diplomacyOpen = useGame((s) => s.diplomacyOpen);
  const request = useGame((s) => s.diplomacyTakeover);
  const orders = useGame((s) => s.orders);
  const errors = useGame((s) => s.errors);
  const humans = useGame((s) => s.humans);
  const [automatic, setAutomatic] = useState<number | null>(null);
  const seen = useRef(new Set<string>());
  const lastTurn = useRef(view?.turn);
  useEffect(() => { seen.current.clear(); setAutomatic(null); }, [client]);
  useEffect(() => { setAutomatic(null); }, [seat]);
  useEffect(() => {
    if (view && lastTurn.current !== undefined && lastTurn.current !== view.turn) {
      setAutomatic(null);
      useGame.getState().set({ diplomacyTakeover: null });
    }
    lastTurn.current = view?.turn;
  }, [view?.turn]);
  const pending = view && !view.finished ? pendingDecisions(view, orders[seat] ?? [], errors[seat] ?? [], { humans, orders, errors }) : [];
  const offers = view ? incomingOffers(view).filter((p) => (p.kind ?? 'Peace') === 'Peace' && pending.some((d) => d.kind === 'diplomacy' && d.id === p.id)) : [];
  useEffect(() => {
    if (automatic !== null && !offers.some((p) => p.id === automatic)) setAutomatic(null);
    if (request?.mode === 'offer' && !offers.some((p) => p.id === request.id)) useGame.getState().set({ diplomacyTakeover: null });
  }, [automatic, request, offers]);
  useEffect(() => {
    if (!view || request || automatic !== null || storyHolds || warPrompt || diplomacyOpen || document.querySelector('dialog[open]')) return;
    const next = offers.find((p) => !seen.current.has(`${seat}:${p.id}`));
    if (next) { seen.current.add(`${seat}:${next.id}`); setAutomatic(next.id); }
  }, [view, request, automatic, storyHolds, seat, offers, warPrompt, diplomacyOpen]);
  const close = () => { setAutomatic(null); useGame.getState().set({ diplomacyTakeover: null }); };
  const id = request?.mode === 'offer' ? request.id : automatic;
  return { offer: id === null ? undefined : offers.find((p) => p.id === id), close };
}
