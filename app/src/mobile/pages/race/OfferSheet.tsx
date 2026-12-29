// A proposal or a call to arms awaiting your answer (docs/design/phone-native/02-spec.md, section 11; prototype screen
// `offer`): a sheet over the dimmed map, the two peoples' portraits on its top edge with the treaty's mark between, the
// offer in one serif line, what the treaty is, what it means for you (green +, red −), and Decline and
// Accept, Accept the one filled button unless a plan already brings the war. Counter-offer opens the deal page on their terms. Answering
// queues it quietly (no notice over the page): the empire page and Quick deals then show the queued answer with its own
// Cancel.
import { useEffect, useRef } from 'react';
import { incomingCalls, offerEnding, plannedByTeammate, proposalCounterparty, queueDiplomacy, sameDiplomaticAction, withLocalDiplomacy } from '../../../diplomacy';
import { callHeadline, callLines, callOutlook, endingText, offerForecast, offerHeadline, queuedCallText, treatyName, type ForYou } from '../../../diplomacyTerms';
import { empireMembers, empireTitle } from '../../../empires';
import { upperFirst } from '../../../plural';
import { feel } from '../../../feel';
import { peaceScope } from '../../../peaceScope';
import { withThe } from '../../../resources';
import { isReadOnlyObserver, useGame } from '../../../store';
import { ALLIANCE_SHARES, treatyDefinition } from '../../../treaties';
import type { DiplomaticAction, PeaceProposal, PlayerView, TeamId, TreatyKind, WarCall } from '../../../types';
import { Icon } from '../../../ui/index';
import { UnitsInside, unitsInside } from '../../../ui/UnitsInside';
import { firstSentences } from './DealPage';
import { Portrait, QueuedLine, TreatyMark, useJustQueued } from './parts';

/**
 * Your answer to an offer or a call, queued: its line with Cancel, in the place of the Answer button. A Join that
 * another of your plans has already settled says so, and why unless the page has `explained` it.
 */
export function AnsweredLine({ view, action, name, testId, focus, explained = false }: { view: PlayerView; action: DiplomaticAction; name: (accepting: boolean) => string; testId: string; focus?: boolean; explained?: boolean }) {
  const humans = useGame((s) => s.humans);
  const orders = useGame((s) => s.orders);
  const errors = useGame((s) => s.errors);
  const editOrders = useGame((s) => s.editOrders);
  const { order } = action;
  const accepting = order.type === 'RespondToProposal' && !!order.accept;
  const call = accepting && incomingCalls(view).find((c) => c.id === order.proposal);
  const outlook = call ? callOutlook(call, view, withLocalDiplomacy(view, humans, orders, errors), false) : null;
  const lapses = !!outlook?.ended;
  return <QueuedLine name={name(accepting)} testId={testId} focus={focus} lapses={lapses}
    onCancel={() => editOrders((os) => os.filter((o) => !sameDiplomaticAction(o, order)))}>{lapses ? `won’t happen.${explained ? '' : ` ${outlook!.why}`}` : 'when you end the turn'}</QueuedLine>;
}

/** An offer that a queued war or exit already ends, in one line. */
const endedOfferLine = (view: PlayerView, forecastView: PlayerView, p: PeaceProposal): string | null => {
  const ending = offerEnding(view, forecastView.diplomacy.queued, p);
  return ending ? `${endingText(ending, empireTitle(view, proposalCounterparty(view, p, view.team)), plannedByTeammate(forecastView, ending))}. You don’t need to reply.` : null;
};

/** For each call to arms or offer: the line that says one of your plans already ends it, or null while it still waits for you. */
export function useEnded(view: PlayerView): { call: (call: WarCall) => string | null; offer: (p: PeaceProposal) => string | null } {
  const humans = useGame((s) => s.humans);
  const orders = useGame((s) => s.orders);
  const errors = useGame((s) => s.errors);
  const forecast = () => withLocalDiplomacy(view, humans, orders, errors);
  return {
    call: (call) => { const outlook = callOutlook(call, view, forecast(), false); return outlook.ended ? outlook.line : null; },
    offer: (p) => endedOfferLine(view, forecast(), p),
  };
}

/** A call or an offer one of your plans already ends: a note, with nothing to press. */
export function EndedNote({ kind, headline, line, testId }: { kind: TreatyKind | 'War'; headline: string; line: string; testId: string }) {
  return <p className="m-ep-sent" data-testid={testId}><TreatyMark kind={kind} size={18} /><span>{headline}. {line}</span></p>;
}

export function OfferSheet({ view, id, onClose, onCounter }: { view: PlayerView; id: number; onClose: () => void; /** Open the deal page on their terms. */ onCounter: (team: TeamId) => void }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const humans = useGame((s) => s.humans);
  const localOrders = useGame((s) => s.orders);
  const localErrors = useGame((s) => s.errors);
  const readOnly = useGame(isReadOnlyObserver);
  const editOrders = useGame((s) => s.editOrders);
  const sheet = useRef<HTMLElement>(null);
  useEffect(() => { sheet.current?.focus({ preventScroll: true }); feel.sheet(); }, []);
  const p = view.diplomacy.proposals.find((x) => x.id === id);
  const call = incomingCalls(view).find((c) => c.id === id);
  const responses = view.diplomacy.actions.filter((a) => a.order.type === 'RespondToProposal' && a.order.proposal === id);
  const accept = responses.find((a) => a.order.type === 'RespondToProposal' && a.order.accept);
  const decline = responses.find((a) => a.order.type === 'RespondToProposal' && !a.order.accept);
  const answered = [accept, decline].find((a) => a && orders.some((o) => sameDiplomaticAction(o, a.order)));
  const just = useJustQueued(!!answered);
  if (!p && !call) return null;
  const forecast = () => withLocalDiplomacy(view, humans, localOrders, localErrors);
  const them = call ? call.ally : proposalCounterparty(view, p!, view.team);
  const face = empireMembers(view, them)[0]?.faction;
  const mine = view.players.find((x) => x.id === view.me)?.faction;
  const kind = call ? 'War' : p!.kind ?? 'Peace';
  const scope = p && kind === 'Peace' ? peaceScope(view, p) : null;
  const ally = call && upperFirst(withThe(empireTitle(view, call.ally)));
  const headline = call ? callHeadline(call, view) : offerHeadline(p!, view);
  // A plan of yours may already end it: then there is nothing to accept, and no terms to weigh.
  const outlook = call ? callOutlook(call, view, forecast(), !!answered && answered === decline) : null;
  const offerEnded = p ? endedOfferLine(view, forecast(), p) : null;
  const ended = !!outlook?.ended || !!offerEnded;
  // Another plan already brings this call's war: joining changes little, so it is no longer the filled button.
  const planned = !ended && !!outlook?.line;
  const status = outlook?.line ?? offerEnded;
  const definition = kind === 'Alliance' ? ALLIANCE_SHARES : treatyDefinition(kind);
  const meaning = call ? `${ally} declared this war.${answered ? '' : ' If you don’t answer, you decline.'}`
    // Open Borders: the terms below already say all of it, with what each side gains.
    : definition && kind !== 'OpenBorders' ? firstSentences(definition) : null;
  const terms: ForYou[] = ended ? [] : call ? callLines(call, view, forecast()) : offerForecast(p!, view, accept)
    // Trade: the definition above already says what its notes say.
    .filter((t) => !(t.tone === 'note' && kind === 'Trade' && t.text !== 'No terms specified'));
  const inside = unitsInside(view, accept).length > 0;
  const live = !view.finished && !readOnly;
  const answer = (a: NonNullable<typeof accept>) => {
    const f = forecast();
    editOrders((os) => queueDiplomacy(os, a.order, f));
    feel.commit();
    onClose();
  };
  return <>
    <div className="m-dim" onClick={onClose} aria-hidden="true" />
    <section ref={sheet} tabIndex={-1} className="m-fl m-sheet m-offer" role="dialog" aria-label={headline} data-testid="offer-sheet" data-game-overlay="" data-dismissible="diplomacy">
      <div className="m-offer-faces" aria-hidden="true">
        <Portrait faction={face} size={64} />
        <span className="m-offer-mark"><TreatyMark kind={kind} size={30} /></span>
        <Portrait faction={mine} size={64} />
      </div>
      <button type="button" className="m-x m-offer-x" aria-label="Close" onClick={onClose}><Icon name="ui-cross" size={18} /></button>
      <div className="m-sheet-body">
        <h2 className="m-offer-head">{headline}</h2>
        {scope && !ended && <p className="m-offer-def">{[`Ends your war with ${withThe(empireTitle(view, them))}.`, scope.reason].filter(Boolean).join(' ')} Both teams must agree.</p>}
        {status && <p className="m-offer-def" role="status" data-testid="offer-outlook">{status}</p>}
        {meaning && !ended && <p className="m-offer-def">{meaning}</p>}
        {!ended && <ul className="m-offer-terms">
          {terms.map((t) => <li key={t.text} className={t.tone}>
            <span aria-hidden="true">{t.tone === 'cost' ? '−' : t.tone === 'gain' ? '+' : '·'}</span>
            <span className="sr-only">{t.tone === 'cost' ? 'Cost: ' : t.tone === 'gain' ? 'Gain: ' : ''}</span>{t.text}
          </li>)}
        </ul>}
        {!ended && <p className="m-mut m-offer-when">{accept?.blocked_reason && !inside ? null : `${planned || inside ? 'Answer' : 'Takes effect when you end the turn · answer'} by turn ${call?.respond_by ?? p!.respond_by}`}</p>}
        {p && !ended && !answered && <p className="m-mut m-offer-when" data-testid="offer-counter-note">Sending a counter-offer ends their offer.</p>}
        {!ended && accept?.blocked_reason && <p className="m-vr-why" data-testid="offer-blocked">{inside ? `${accept.blocked_reason}.` : <>Can’t {call ? 'join' : 'accept'} now: {accept.blocked_reason}</>}</p>}
        {!ended && <UnitsInside view={view} action={accept} />}
      </div>
      {live && !(offerEnded && !answered) && <footer className="m-sheet-foot m-offer-foot">
        {answered ? <AnsweredLine view={view} action={answered} name={(yes) => (call ? queuedCallText(yes, call, view) : `${yes ? 'Accept' : 'Decline'} ${treatyName(p!)}`)} testId="offer-queued" focus={just} explained />
          : <>
            {decline && <button type="button" className="m-btn grow" data-testid="offer-decline" disabled={!!decline.blocked_reason} onClick={() => answer(decline)}>Decline</button>}
            {p && <button type="button" className="m-btn grow" data-testid="offer-counter" onClick={() => { onCounter(them); feel.select(); }}>Counter-offer</button>}
            {accept && !ended && <button type="button" className={`m-btn${planned ? '' : ' pri'} grow`} data-testid="offer-accept" disabled={!!accept.blocked_reason} onClick={() => answer(accept)}>{call ? 'Join the war' : 'Accept'}</button>}
          </>}
      </footer>}
    </section>
  </>;
}
