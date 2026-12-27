// The Victory race and diplomacy pages in the phone shell. The race pill (`vpExpanded`) opens the Race page; a rival's
// row, a city card or This turn (`diplomacyOpen` with a met team) opens that empire's page over it, so back returns to
// the race when you came from there and to the map otherwise. Diplomacy opened with no empire is the Race page, on
// Quick deals when an offer waits for your answer. An offer's Answer opens its sheet over whichever page is up, and
// Make a deal (`diplomacyTakeover` in deal mode) the deal table's page over everything. Declare War (`diplomacyTakeover`
// in war mode, or `warPrompt` from the coalition button or an attack at Peace) is the full-screen war plate.
import { useEffect, useLayoutEffect, useMemo, useState } from 'react';
import { cancelWarPrompt, declareWarAndAttack } from '../../../commands';
import { incomingCalls, incomingOffers, proposalCounterparty, queueDiplomacy } from '../../../diplomacy';
import { hiddenEmpire } from '../../../offerStatus';
import { useGame } from '../../../store';
import { useMissionsUi } from '../../../missions/state';
import type { PlayerView } from '../../../types';
import { markPeaceOfferSeen, usePeaceOffer } from '../../../usePeaceOffer';
import { warAction, warAttackOutcome, warPromptTerms } from '../../../warPlate';
import { DealPage } from './DealPage';
import { EmpirePage } from './EmpirePage';
import { OfferSheet } from './OfferSheet';
import { RacePage, type RaceTab } from './RacePage';
import { PeaceTalksPlate, WarPeacePlate } from './WarPeacePlate';
import './race.css';

/** Whether the shell shows a race or diplomacy page now (it then owns the bottom surface). */
export function useRaceLayerOpen(): boolean {
  return useGame((s) => s.vpExpanded || s.diplomacyOpen || s.diplomacyTakeover?.mode === 'deal' || s.diplomacyTakeover?.mode === 'war'
    || (!!s.warPrompt && s.views?.[s.warPrompt.seat] === s.warPrompt.view));
}

/** `under` names the sheet the race page was opened over (Cities, This turn, Menu): its back control returns there. */
export function RaceLayer({ view, under }: { view: PlayerView; under?: string }) {
  const vp = useGame((s) => s.vpExpanded);
  const diplomacy = useGame((s) => s.diplomacyOpen);
  const team = useGame((s) => s.diplomacyTeam);
  const takeover = useGame((s) => s.diplomacyTakeover);
  const prompt = useGame((s) => (s.warPrompt && s.views?.[s.warPrompt.seat] === s.warPrompt.view && !s.warPrompt.view.finished ? s.warPrompt : null));
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const client = useGame((s) => s.client);
  // An attack at Peace still shows its forecast on the plate (pillar 5): worked out once per prompt.
  const outcome = useMemo(() => (prompt && client ? warAttackOutcome(client, prompt, orders) : null), [prompt, client]); // eslint-disable-line react-hooks/exhaustive-deps
  const [tab, setTab] = useState<RaceTab>('race');
  // A link to the missions opens their tab.
  const wanted = useMissionsUi((s) => s.wanted);
  useLayoutEffect(() => { if (vp && wanted) { setTab('missions'); useMissionsUi.setState({ wanted: false }); } }, [vp, wanted]);
  const [answering, setAnswering] = useState<number | null>(null);
  const met = team !== null && team !== view.team && view.standings.some((s) => s.team === team) && !hiddenEmpire(view, team, orders, errors);
  const empire = diplomacy && met;
  const race = vp || (diplomacy && !met);
  const waiting = incomingOffers(view).length + incomingCalls(view).length > 0;
  // Diplomacy opened with no empire named: the offers awaiting an answer head Quick deals.
  useEffect(() => { if (diplomacy && !met && waiting) setTab('deals'); }, [diplomacy, met, waiting]);
  useEffect(() => { if (!vp && !diplomacy) { setTab('race'); setAnswering(null); } }, [vp, diplomacy]);
  // A valid incoming Peace offer opened through the phone OfferSheet counts as seen so closing the sheet
  // and Diplomacy does not immediately auto-open PeaceTalksPlate, while deliberate reopening still works.
  useEffect(() => { if (answering !== null) markPeaceOfferSeen(answering); }, [answering, view]);
  const deal = takeover?.mode === 'deal' && !view.finished && !hiddenEmpire(view, takeover.team, orders, errors) ? takeover : null;
  const theirs = deal ? incomingOffers(view).find((p) => proposalCounterparty(view, p, view.team) === deal.team) : undefined;
  const warTeam = takeover?.mode === 'war' && !view.finished ? takeover.team : null;
  if (!race && !empire && !deal && !prompt && warTeam === null) return null;
  const { set, editOrders } = useGame.getState();
  const promptTerms = prompt ? warPromptTerms(prompt, outcome) : null;
  return <>
    {race && <RacePage view={view} tab={tab} onTab={setTab} onAnswer={setAnswering} under={under}
      onClose={() => set({ vpExpanded: false, diplomacyOpen: false, diplomacyTeam: null })} />}
    {empire && team !== null && <EmpirePage key={team} view={view} team={team} onAnswer={setAnswering}
      onBack={() => set({ diplomacyOpen: false, diplomacyTeam: null })} />}
    {deal && <DealPage key={`${deal.team}:${deal.kind ?? ''}:${deal.gold ?? 0}:${deal.gpt ?? 0}`} view={view} team={deal.team} kind={deal.kind} gold={deal.gold} gpt={deal.gpt}
      resources={deal.resources} offer={theirs}
      onClose={(sent) => {
        // Back leads to their offer however the counter was opened: the Peace plate it came from, else its sheet.
        if (sent) setAnswering(null);
        else if (theirs && deal.from === undefined) setAnswering(theirs.id);
        set({ diplomacyTakeover: !sent && deal.from !== undefined ? { mode: 'offer', id: deal.from } : null });
      }} />}
    {/* A counter-offer covers the sheet it came from; going back shows it again. */}
    {answering !== null && !deal && <OfferSheet key={answering} view={view} id={answering} onClose={() => setAnswering(null)}
      onCounter={(from) => set({ diplomacyTakeover: { mode: 'deal', team: from } })} />}
    {prompt && promptTerms ? <WarPeacePlate view={prompt.view} team={prompt.team} attackText={promptTerms.attackText} confirmLabel={promptTerms.confirmLabel} allies={promptTerms.allies}
      orders={orders} onClose={cancelWarPrompt} onConfirm={() => declareWarAndAttack(prompt.unit, prompt.target, prompt.team, !!prompt.ranged, !!prompt.air, promptTerms.allies)} />
      : warTeam !== null && <WarPeacePlate view={view} team={warTeam} orders={orders} onClose={() => set({ diplomacyTakeover: null })} onConfirm={() => {
        const action = warAction(view, warTeam);
        if (!action || action.blocked_reason) return;
        editOrders((current) => queueDiplomacy(current, action.order, view));
        set({ diplomacyTakeover: null });
      }} />}
  </>;
}

/** Peace talks: each incoming Peace offer opens once as the full-screen plate, after the turn's story (`usePeaceOffer`). */
export function PeaceTalksLayer({ view, storyHolds }: { view: PlayerView; storyHolds: boolean }) {
  const { offer, close } = usePeaceOffer(storyHolds);
  if (!offer || view.finished || (offer.kind ?? 'Peace') !== 'Peace') return null;
  return <PeaceTalksPlate key={offer.id} view={view} proposal={offer} onClose={close}
    onCounter={() => useGame.getState().set({ diplomacyTakeover: { mode: 'deal', team: proposalCounterparty(view, offer, view.team), from: offer.id } })} />;
}
