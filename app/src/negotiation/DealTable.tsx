// The deal table: what you get, what they get, the agreement both sign, and their live answer. With an open offer of theirs
// it opens on those terms to accept or decline; change anything and it is a counter-offer. The draft is `dealDraft.ts`,
// shared with the phone's deal page.
import { useEffect, useMemo, useRef, useState } from 'react';
import { isNoGoldPlayer } from '../data';
import { ROAD_REQUIRED } from '../deals';
import { kindReasons, useDealDraft, type DealDraft } from '../dealDraft';
import { queueDiplomacy, proposalCounterparty, relationWith, treatyLabel } from '../diplomacy';
import { goldTerm, goToNextAnswer, offerForecast, offerHeadline, respondToOffer, type ForYou } from '../diplomacyTerms';
import { describeLocation, empireLocation, empireMembers, empireTitle, unmetTeam } from '../empires';
import { answerWindow, askFront, warFront } from '../limitedWars';
import { answerDecision } from '../notice';
import { peaceScope } from '../peaceScope';
import { pluralName, upperFirst, verbFor } from '../plural';
import { withThe } from '../resources';
import { thousands } from '../score';
import { useGame } from '../store';
import { treatyDefinition } from '../treaties';
import type { DiplomaticAction, PeaceProposal, PlayerView, ResourceTerm, TeamId, TreatyKind } from '../types';
import { PEACE_OFFER } from '../celebrate/greetings';
import { Amounts } from '../ui/Amounts';
import { Icon } from '../ui/bits';
import { Terms } from '../ui/DiplomacyPanel';
import { keepNameTogether } from '../ui/nameWrap';
import { Tip } from '../ui/Tip';
import { TreatyEmblem } from '../ui/ringMedallion';
import { warFacts } from '../warPlate';
import { markAnswered, plannedView, replyAction, ReplyActs, sentence } from './offer';
import { Act, Answer, ArmyStat, focusStep, GoldStat, SideCrest, Verdict } from './parts';
import { Table } from './Table';
import { meetingCities } from './tableMap';
import { canAskDealPrice, Goods, useTermErrors } from './terms';

/** Their price beside the terms, in one short reason. */
function priceReason(d: Pick<DealDraft, 'price' | 'gold' | 'answer'>): string {
  const { price, gold, answer } = d;
  if (price === null) return '';
  if (answer === 'more') return price > 0 ? `They would sign for ${thousands(price)} Gold.` : price === 0 ? 'They won’t pay Gold for this.' : `They would pay ${thousands(-price)} Gold at most.`;
  if (price === gold) return gold ? 'This is their best price.' : '';
  return price > 0 ? `They would take ${thousands(price)} Gold.` : price === 0 ? 'They would do it for no Gold.' : `They would even pay you ${thousands(-price)} Gold.`;
}

/** What the agreement itself gives each side, under its name. A Trade is only its goods. */
const SIGNS: Partial<Record<TreatyKind, [ours: string, theirs: string]>> = {
  OpenBorders: ['Your units may enter their land', 'Their units may enter your land'],
  Alliance: ['They defend you and share their sight', 'You defend them and share your sight'],
};

const NO_DEALS = 'Gold trades are off in this game.';

export interface AskedTerms { kind?: TreatyKind | null; gold?: number; gpt?: number; food?: number; resources?: ResourceTerm[] }

export function DealTable({ view, team: asTeam, asked, offer, chain = false, close }: {
  view: PlayerView; team?: TeamId; /** Terms asked for from Quick deals or the leader screen: the table opens on them. */ asked?: AskedTerms;
  offer?: PeaceProposal; /** Go on to the next offer after answering; an offer that opened by itself doesn't. */ chain?: boolean; close(): void;
}) {
  const team = offer ? proposalCounterparty(view, offer, view.team) : asTeam!;
  const d = useDealDraft(view, team, { ...asked, offer });
  const { kind } = d;
  const terms = useTermErrors();
  const name = empireTitle(view, team), them = withThe(name), They = upperFirst(them), get = verbFor(name, 'get');
  const war = relationWith(view, team)?.state === 'War';
  const invalid = terms.errors.length > 0;
  /** Their own offer, untouched: there is something to accept. */
  const reading = !!offer && !d.countering && !invalid;
  const [returned, setReturned] = useState(false);
  const blocked = d.blocked ?? terms.errors[0] ?? null;
  const accept = offer && replyAction(view, offer.id, true), decline = offer && replyAction(view, offer.id, false);
  const answer = (a: DiplomaticAction) => { close(); respondToOffer(offer!, a, plannedView(view), chain); };
  const send = () => {
    const order = d.order;
    if (blocked || !order) return;
    if (!offer) { if (d.propose()) close(); return; }
    if (!d.countering) return;
    markAnswered(offer.id);
    close();
    if (answerDecision(`Counter-offer to ${them}: sent when you end the turn`, (orders) => queueDiplomacy(orders, order, view), offer.id) && chain) goToNextAnswer();
  };
  // The one filled button follows their last answer; it doesn't flicker while they are asked again.
  const last = useRef(d.answer);
  if (d.quote.status !== 'asking') last.current = d.answer;
  const says = last.current;
  const canAsk = canAskDealPrice(d, terms.nonGoldError);
  const priced = says === 'more' && !d.bestIsTheirs && (canAsk || d.quote.status === 'asking');
  const futile = says === 'no' || d.bestIsTheirs;
  const takeIt = () => { if (canAsk) { d.takeIt(); terms.syncGold(); } };
  const back = () => { d.reset(); terms.clear(); setReturned(true); };

  const primary = useRef<HTMLButtonElement>(null);
  useEffect(() => { if (!reading) focusStep(primary.current); }, [team]);
  const show = useMemo(() => meetingCities(view, team), [view, team]);
  const signs = kind ? SIGNS[kind] : undefined, goods = d.gold !== 0 || d.gpt !== 0 || d.resources.length > 0;
  const side = (i: 0 | 1) => {
    const title = i ? `${They} ${get}` : 'You get';
    return <Goods side={i ? d.sides.ours : d.sides.theirs} title={title} testId={i ? 'deal-you-give' : 'deal-they-give'} goldSync={terms.goldSync} onInvalidChange={terms.onInvalidChange}
      stockTitle={i ? 'You could add' : 'You could ask for'} noGold={d.deals && !d.goldBoth ? isNoGoldPlayer(view) ? 'You use no Gold.' : `${They} ${verbFor(name, 'use')} no Gold.` : null}
      heading={<h3><SideCrest view={view} team={i ? team : view.team} />{title}</h3>}
      sign={signs && <div className="nt-term nt-sign"><span className="nt-tile-art"><TreatyEmblem kind={kind!} size={34} /></span><span>{signs[i]}</span></div>}
      closed={!d.deals ? i ? '' : NO_DEALS : d.connected ? null : i ? '' : `${ROAD_REQUIRED}.`} />;
  };
  // A reason three or more agreements share is said once, under the row; any other stays on its own button.
  // At War only Peace can be signed, and at Peace there is none to sign: those that can't be meant are left out.
  const kinds = d.kinds.filter((k) => k.kind === kind || (offer ? !k.why : (k.kind === 'Peace') === war));
  const shared = offer ? [] : kindReasons(kinds).filter((r) => r.kinds.length >= 3);
  const errors = [...terms.errors.map((text) => ({ text, id: 'deal-term-error' })), ...(invalid ? [] : [...new Set(d.forecasts.flatMap((f) => f.error ?? []))].map((text) => ({ text, id: 'deal-forecast' })))];

  const given = offer ? goldTerm(offer, view) : [];
  const effects: ForYou[] = reading && offer.kind !== 'Trade'
    ? offer.kind === 'OpenBorders' ? [{ tone: 'note', text: 'Either side can close the borders for free.' }]
      : offerForecast(offer, view, accept).filter((l) => !given.some((g) => g.text === l.text) && l.text !== 'Costs no Gold')
    : d.consequences;
  const scope = offer && kind === 'Peace' ? peaceScope(view, offer).reason : null;
  const verdict = d.verdict && d.price !== null && !d.bestIsTheirs && (d.answer === 'yes' || d.answer === 'more') ? { ...d.verdict, text: priceReason(d) } : d.verdict;
  const upkeep = isNoGoldPlayer(view) ? 0 : (reading ? accept : d.action)?.upkeep ?? 0, turn = (reading ? accept : d.action)?.effective_turn;
  const nets = [
    { key: 'gold', forecast: d.goldForecast, on: d.gold !== 0, from: d.freeGold, to: d.freeGold - d.gold, unit: '' },
    { key: 'gpt', forecast: d.gptForecast, on: d.gpt !== 0 || upkeep > 0, from: d.freeGpt, to: d.freeGpt - d.gpt - upkeep, unit: ' a turn' },
  ].filter((n) => n.on && !n.forecast?.error);
  const front = kind === 'Peace' ? warFront(view, team) : undefined;
  const lead = empireMembers(view, team)[0];
  const when = `Sent when you end the turn${front ? `. ${answerWindow(front, them)}` : `; ${them} ${pluralName(name) ? 'have' : 'has'} up to 3 turns to answer.`} If they accept, it can start on turn ${d.action?.effective_turn}.`;
  const headline = !offer ? <>{war ? 'Peace' : 'Deal'} with {keepNameTogether(them)}</> : reading ? offerHeadline(offer, view) : `Your counter-offer to ${them}`;
  const theirGold = lead?.gold;

  return <Table view={view} team={team} label={!offer ? `Deal with ${them}` : war ? `Peace talks with ${them}` : `Offer from ${them}`} testId={offer ? 'peace-talks' : 'deal-table'} tone="deal" onClose={close}
    title={headline} titleId="answer-headline"
    facts={<>{reading && war && lead && <blockquote>“{PEACE_OFFER[lead.faction]}”</blockquote>}
      {(war ? warFacts(view, team) : offer ? [describeLocation(empireLocation(view, team), true)] : []).map((f) => <span key={f} className="nt-fact">{f}</span>)}
      {offer && !reading && <span className="nt-fact" data-testid="answer-theirs">Their offer: {treatyLabel(offer.kind)}. {given.map((t) => t.text).join(' ')}</span>}</>}
    scene={{ show }}
    us={<>{!isNoGoldPlayer(view) && <GoldStat text={`${thousands(d.freeGold)} Gold, +${d.freeGpt} a turn`} tip="The Gold you can promise: what your other orders already spend is taken off." />}<ArmyStat view={view} team={view.team} /></>}
    them={unmetTeam(view, team) ? undefined : <>{theirGold !== undefined && d.goldBoth && <GoldStat text={`${thousands(theirGold)} Gold`} tip="Every treasury is public." />}<ArmyStat view={view} team={team} /></>}
    tray={<div className="nt-cols nt-deal" data-testid={offer && 'answer-table'} data-editing={(offer && !reading) || undefined}>
      {kinds.length > 1 && <div className="nt-agree" role="group" aria-label="Agreement">
        <div className="nt-kinds">{kinds.map(({ kind: k, why }) => {
          const below = shared.some((r) => r.kinds.includes(k));
          return <button key={k} type="button" className="nt-kind" aria-pressed={kind === k} disabled={!!why} title={why ?? undefined} aria-describedby={below ? 'nt-kinds-why' : undefined} data-testid={`deal-kind-${k}`} onClick={() => d.setKind(k)}>
            <TreatyEmblem kind={k} size={24} /><span>{treatyLabel(k)}{why && !below && <small>{why}</small>}</span></button>;
        })}</div>
        {shared.length > 0 && <p id="nt-kinds-why" data-testid="deal-kinds-why">{shared.map((r) => r.text).join(' ')}</p>}
      </div>}
      {d.deals || signs || goods ? <>{side(0)}{side(1)}</> : <p className="nt-none nt-nogoods">{NO_DEALS}</p>}
      <section className="nt-answer-col" aria-label="Their answer">
        {reading ? <Answer view={view} team={team} head="This is their offer">Answer by turn {offer.respond_by}.{(d.deals || kinds.length > 1) && ' Change anything to make a counter-offer.'}</Answer>
          : <Verdict view={view} team={team} verdict={invalid || errors.length ? null : verdict} retry={d.retry} />}
        {errors.map((e) => <p key={e.text} className="nt-blocked" role="alert" data-testid={e.id}><Amounts text={e.text} /></p>)}
        {!reading && d.engineBlocked && <p className="nt-blocked">{d.engineBlocked}</p>}
        {reading && accept?.blocked_reason && <p className="nt-blocked" data-testid="answer-blocked">Can’t accept now: {sentence(accept.blocked_reason)}</p>}
        <div className="nt-more">
          {d.joins && !reading && <p className="nt-joins" data-testid="join-war"><Icon name="ui-siege" size={14} />{d.joins}.</p>}
          {scope && <p>{scope}</p>}
          {kind === 'Trade' && effects.map((e) => <p key={e.text}>{e.text}</p>)}
          {!invalid && <div className="nt-net">
            {nets.map((n) => <Tip key={n.key} as="div" className="nt-chip" content={<>{n.forecast && <p>{n.forecast.text}</p>}{n.key === 'gpt' && upkeep > 0 && <p>Upkeep {upkeep} Gold a turn</p>}</>}>
              {n.forecast && <span className="sr-only" data-testid="deal-forecast">{n.forecast.text}</span>}
              <span aria-hidden="true"><Icon name="yield-gold" size={15} />{n.key === 'gpt' && n.from >= 0 ? '+' : ''}{thousands(n.from)} → <b className={n.to < n.from ? 'cost' : 'gain'}>{n.key === 'gpt' && n.to >= 0 ? '+' : ''}{thousands(n.to)}</b>{n.unit}</span></Tip>)}
            {kind && turn !== undefined && !d.engineBlocked && <Tip as="div" className="nt-chip" content={<>{!reading && <p>{treatyDefinition(kind)}</p>}{kind !== 'Trade' && <Terms items={effects} />}{!offer && <p>{when}</p>}</>}>
              <div className="sr-only">{!reading && <p>{treatyDefinition(kind)}</p>}{kind !== 'Trade' && effects.length > 0 && <Terms items={effects} className="nt-terms-list" />}{!offer && <p data-testid="deal-window">{when}</p>}</div>
              <span aria-hidden="true">{kind === 'Trade' ? 'Deal' : treatyLabel(kind)} from <b>turn {turn}</b></span></Tip>}
          </div>}
        </div>
        {reading ? <ReplyActs key={offer.id} id={offer.id} accept={accept} decline={decline} returned={returned} onAnswer={answer} onLater={close} />
          : <div className="nt-acts">
            {priced && <Act ref={primary} primary data-testid="deal-suggest" onClick={takeIt}>What would it take?</Act>}
            <Act ref={priced ? undefined : primary} primary={!priced && !futile} className={`btn nt-act ${priced ? 'nt-link' : futile ? '' : 'primary'}`} data-testid="deal-propose" disabled={!!blocked || (!!offer && !d.countering)} onClick={send}>
              {offer ? 'Send counter-offer' : !blocked && (priced || says === 'no') ? 'Offer anyway' : 'Propose deal'}</Act>
            {!priced && canAsk && (invalid || (says === 'yes' && d.price !== d.gold)) && <Act data-testid="deal-suggest" onClick={takeIt}>What would it take?</Act>}
            {offer && <Act primary={futile && d.canAcceptTheirs} data-testid="answer-back" onClick={back}>Back to their offer</Act>}
          </div>}
        {askFront(view, team) && kind === 'Peace' && <button type="button" className="nt-link nt-askcity" data-testid="deal-ask-city"
          onClick={() => useGame.getState().set({ diplomacyTakeover: { mode: 'deal', team, kind: 'Peace', cities: true } })}>Ask for a city instead</button>}
        {offer && !reading && <p className="nt-window" data-testid="answer-note">Sending a counter-offer ends their offer.</p>}
        {!offer && d.replaces && <p className="nt-window" data-testid="deal-replaces">{d.replaces}</p>}
      </section>
    </div>} />;
}
