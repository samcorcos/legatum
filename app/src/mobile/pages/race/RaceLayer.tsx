// The Victory race and diplomacy pages in the phone shell. The race pill (`vpExpanded`) opens the Race page; a rival's
// row, a city card or This turn (`diplomacyOpen` with a met team) opens that empire's page over it, so back returns to
// the race when you came from there and to the map otherwise. Diplomacy opened with no empire is the Race page, on
// Quick deals when an offer waits for your answer. An offer's Answer opens its sheet over whichever page is up.
import { useEffect, useState } from 'react';
import { incomingCalls, incomingOffers } from '../../../diplomacy';
import { hiddenEmpire } from '../../../offerStatus';
import { useGame } from '../../../store';
import type { PlayerView } from '../../../types';
import { EmpirePage } from './EmpirePage';
import { OfferSheet } from './OfferSheet';
import { RacePage, type RaceTab } from './RacePage';
import './race.css';

/** Whether the shell shows a race or diplomacy page now (it then owns the bottom surface). */
export function useRaceLayerOpen(): boolean {
  return useGame((s) => s.vpExpanded || s.diplomacyOpen);
}

export function RaceLayer({ view }: { view: PlayerView }) {
  const vp = useGame((s) => s.vpExpanded);
  const diplomacy = useGame((s) => s.diplomacyOpen);
  const team = useGame((s) => s.diplomacyTeam);
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const [tab, setTab] = useState<RaceTab>('race');
  const [answering, setAnswering] = useState<number | null>(null);
  const met = team !== null && team !== view.team && view.standings.some((s) => s.team === team) && !hiddenEmpire(view, team, orders);
  const empire = diplomacy && met;
  const race = vp || (diplomacy && !met);
  const waiting = incomingOffers(view).length + incomingCalls(view).length > 0;
  // Diplomacy opened with no empire named: the offers awaiting an answer head Quick deals.
  useEffect(() => { if (diplomacy && !met && waiting) setTab('deals'); }, [diplomacy, met, waiting]);
  useEffect(() => { if (!vp && !diplomacy) { setTab('race'); setAnswering(null); } }, [vp, diplomacy]);
  if (!race && !empire) return null;
  const set = useGame.getState().set;
  return <>
    {race && <RacePage view={view} tab={tab} onTab={setTab} onAnswer={setAnswering}
      onClose={() => set({ vpExpanded: false, diplomacyOpen: false, diplomacyTeam: null })} />}
    {empire && team !== null && <EmpirePage key={team} view={view} team={team} onAnswer={setAnswering}
      onBack={() => set({ diplomacyOpen: false, diplomacyTeam: null })} />}
    {answering !== null && <OfferSheet key={answering} view={view} id={answering} onClose={() => setAnswering(null)} />}
  </>;
}
