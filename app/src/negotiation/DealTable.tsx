// The deal table: what you get, what they get, the agreement both sign, and their live answer. With an open offer of theirs
// it opens on those terms to accept or decline; change anything and it is a counter-offer. The draft is `dealDraft.ts`.
import { useEffect, useRef } from 'react';
import { isNoGoldPlayer } from '../data';
import { ROAD_REQUIRED, type DealForecast, goldTerm } from '../deals';
import { useDealDraft, type DealDraft } from '../dealDraft';
import { queueDiplomacy, proposalCounterparty, relationWith, treatyLabel } from '../diplomacy';
import { goToNextAnswer, offerForecast, offerHeadline, respondToOffer, warLines, type ForYou } from '../diplomacyTerms';
import { describeLocation, empireLocation, empireMembers, empireOfPlayer, empireTitle, unmetTeam, upkeepPrice, upkeepWaiver } from '../empires';
import { actButton, askFront, ours, peaceCaptureWarning, warFront } from '../limitedWars';
import { answerDecision } from '../notice';
import { peaceScope } from '../peaceScope';
import { pluralName, upperFirst, verbFor } from '../plural';
import { withThe } from '../resources';
import { thousands } from '../score';
import { useGame } from '../store';
import { treatyDefinition } from '../treaties';
import type { DiplomaticAction, PeaceProposal, PlayerView, ResourceTerm, TeamId, TreatyKind } from '../types';
import { peaceOfferLine } from '../celebrate/greetings';
import { Amounts } from '../ui/Amounts';
import { Icon } from '../ui/bits';
import { Terms } from '../ui/diplomacyParts';
import { keepNameTogether } from '../ui/nameWrap';
import { Tip } from '../ui/Tip';
import { TreatyEmblem } from '../ui/ringMedallion';
import { UnitsInside, unitsInside } from '../ui/UnitsInside';
import { warFacts } from '../warPlate';
import { plannedView, replyAction, ReplyActs, sentence, useChangeTerms } from './offer';
import { Act, Answer, ArmyStat, CityRow, focusStep, GoldStat, useNextStep, Verdict } from './parts';
import { Table } from './Table';
import { canAskDealPrice, Goods, Stock, useMovedGood, useTermErrors } from './terms';

/** Their price beside the terms, in one short reason. */
function priceReason(d: Pick<DealDraft, 'price' | 'gold' | 'answer'>): string {
  const { price, gold, answer } = d;
  if (price === null) return '';
  if (answer === 'more') return price > 0 ? `They would sign for ${thousands(price)} Gold.` : price === 0 ? 'They won’t pay Gold for this.' : `They would pay ${thousands(-price)} Gold at most.`;
  if (price === gold) return gold ? 'This is their best price.' : '';
  return price > 0 ? `They would take ${thousands(price)} Gold.` : price === 0 ? 'They would do it for no Gold.' : `They would even pay you ${thousands(-price)} Gold.`;
}

/** What the agreement itself gives each side. A Trade is only its goods. */
const SIGNS: Partial<Record<TreatyKind, [ours: string, theirs: string]>> = {
  OpenBorders: ['They may enter your land', 'You may enter their land'],
  Alliance: ['You defend them', 'They defend you'],
  Peace: ['Your attacks stop', 'Their attacks stop'],
};

const NO_DEALS = 'Gold trades are off in this game.';

export interface AskedTerms { kind?: TreatyKind | null; gold?: number; gpt?: number; food?: number; resources?: ResourceTerm[] }

export function DealTable({ view, team: asTeam, asked, offer, chain = false, close }: {
  view: PlayerView; team?: TeamId; /** Terms asked for from Trade or an empire's page: the table opens on them. */ asked?: AskedTerms;
  offer?: PeaceProposal; /** Go on to the next offer after answering; an offer that opened by itself doesn't. */ chain?: boolean; close(): void;
}) {
  const team = offer ? proposalCounterparty(view, offer, view.team) : asTeam!;
  const d = useDealDraft(view, team, { ...asked, offer });
  const { kind } = d;
  const terms = useTermErrors();
  const name = empireTitle(view, team), them = withThe(name), They = upperFirst(them);
  const war = relationWith(view, team)?.state === 'War';
  const invalid = terms.errors.length > 0;
  /** Their own offer, untouched, is there to accept. The heading, the fields and the buttons all follow this. */
  const reading = !!offer && !d.countering && !invalid;
  const { changing, change, stop } = useChangeTerms(reading);
  const blocked = d.blocked ?? terms.errors[0] ?? null;
  const accept = offer && replyAction(view, offer.id, true), decline = offer && replyAction(view, offer.id, false);
  const orders = useGame((s) => s.orders[s.seat]), orderErrors = useGame((s) => s.errors[s.seat]);
  const captureWarning = kind === 'Peace' && !(reading ? accept?.blocked_reason : blocked)
    ? peaceCaptureWarning(view, team, orders, orderErrors, reading ? { ...offer.settlement, offer: false } : { offer: true })
    : null;
  const answer = (a: DiplomaticAction) => { close(); respondToOffer(offer!, a, plannedView(view), chain); };
  const send = () => {
    const order = d.order;
    if (blocked || !order) return;
    if (!offer) { if (d.propose()) close(); return; }
    close();
    if (answerDecision(`Counter-offer to ${them}: sent when you end the turn`, (orders) => queueDiplomacy(orders, order, view), offer.id) && chain) goToNextAnswer();
  };
  const primary = useRef<HTMLButtonElement>(null), next = useNextStep(primary);
  // The one filled button follows their last answer; it doesn't flicker while they are asked again.
  const last = useRef(d.answer);
  if (d.quote.status !== 'asking') last.current = d.answer;
  const says = last.current;
  const canAsk = canAskDealPrice(d, terms.nonGoldError);
  // They refuse the treaty itself, but would trade these goods without it.
  const drop = invalid ? null : d.drop;
  const priced = says === 'more' && !d.bestIsTheirs && (canAsk || d.quote.status === 'asking');
  const futile = says === 'no' || d.bestIsTheirs;
  const takeIt = () => { if (canAsk) { next(); d.takeIt(); terms.syncGold(); } };
  const back = () => { d.reset(); terms.clear(); stop(); };

  useEffect(() => { if (!reading) focusStep(primary.current); }, [team]);
  const move = useMovedGood();
  // What Accept does while their own terms are on the table, else what your offer would.
  const now = reading ? accept : d.action;
  const upkeep = isNoGoldPlayer(view) ? 0 : now?.upkeep ?? 0, waiver = upkeep > 0 ? upkeepWaiver(view, team) : null, turn = now?.effective_turn;
  // Every War these terms start for you, beside the button that agrees to it.
  const wars = kind === 'Alliance' && now ? [...(d.joins && !reading ? [`${d.joins}`] : []), ...warLines(now, view, reading).filter((l) => l.tone === 'cost').map((l) => l.text)] : [];
  const signs = kind ? SIGNS[kind] : undefined;
  // At War a Peace can still ask for one of their cities: the first one opens the terms about cities (PeaceTable).
  const asks = war && kind === 'Peace' ? (askFront(view, team)?.cities ?? []).filter((c) => c.holder === c.legal && !ours(view, c.legal)) : [];
  /** Their offer can be signed, but no such offer of yours can be made now: its terms can only be read. */
  const readOnly = reading && !!d.engineBlocked, unopened = reading && !changing, fixed = readOnly || unopened;
  // Who gives their side's Gold: whoever made the offer, else whoever of them accepts yours, which nobody knows on a team.
  const purses = empireMembers(view, team).filter((p) => p.alive && p.gold !== undefined && !isNoGoldPlayer(view, p.id));
  const payer = reading ? purses.find((p) => p.id === offer.proposer) : purses.length === 1 ? purses[0] : undefined;
  const stock = (i: 0 | 1) => {
    if (fixed) return null;
    const closed = !d.deals ? NO_DEALS : !d.connected && !war ? `${ROAD_REQUIRED}.` : null;
    return <>
      {d.deals && <Stock side={i ? d.sides.theirs : d.sides.ours} testId={i ? 'deal-they-give' : 'deal-you-give'} move={move} gold={i ? payer?.gold : Math.max(0, d.freeGold)} noGold={d.goldBoth ? null : isNoGoldPlayer(view) ? 'You use no Gold.' : `${They} ${verbFor(name, 'use')} no Gold.`} />}
      {!!i && asks.map((c) => <CityRow key={c.city} view={view} c={c} fate="" does="Ask for it" mark="+" onClick={() => useGame.getState().set({ diplomacyTakeover: { mode: 'deal', team, kind: 'Peace', cities: true, ask: c.city } })} />)}
      {closed && !i && <p className="nt-closed">{closed}</p>}
    </>;
  };
  const bare = d.kinds.some((k) => k.kind === 'Trade' && !k.why);
  const sign = (i: 0 | 1) => {
    if (!kind || !signs) return undefined;
    const inside = <><span className="nt-pic"><TreatyEmblem kind={kind} size={58} /></span><span className="nt-what"><b>{treatyLabel(kind)}{!i && upkeep > 0 && <em className={waiver ? 'free' : undefined}> {waiver ? 'No upkeep for now' : `${upkeep} Gold a turn`}</em>}</b><small>{signs[i]}</small></span></>;
    const off = () => { d.setKind('Trade'); document.querySelector<HTMLElement>(`.nt [data-testid="deal-kind-${kind}"]`)?.focus({ preventScroll: true }); };
    return <li className="nt-sign">{bare && !unopened && kind !== 'Peace' ? <button type="button" className="nt-row" aria-label={`Remove ${treatyLabel(kind)}. ${signs[i]}`} onClick={off}>{inside}<i className="nt-mark" aria-hidden="true">×</i></button> : <div className="nt-row">{inside}</div>}</li>;
  };
  const side = (i: 0 | 1) => <Goods fixed={fixed} side={i ? d.sides.theirs : d.sides.ours} title={i ? 'You get' : 'You give'} testId={i ? 'deal-they-give' : 'deal-you-give'} sync={terms.sync} onInvalidChange={terms.onInvalidChange} move={move} tray={i ? 'You could ask for' : 'You could add'} stock={stock(i)}
    sign={sign(i)} />;
  // A treaty is on the table or beside it; without one the deal is only its goods. At War there is only Peace to sign, and nothing to choose.
  const pacts = d.kinds.filter((k) => (k.kind === 'OpenBorders' || k.kind === 'Alliance') && !war && (k.kind === kind || !offer || !k.why));
  const otherPact = pacts.some((k) => k.kind !== kind && !k.why) || (bare && kind !== 'Trade' && kind !== 'Peace');
  const goods = [d.sides.ours, d.sides.theirs].some((s) => !!s.onGold || !!s.onGpt || !!s.food || s.resources.length > 0 || s.addableResources.length > 0);
  /** A click on this table can change the terms. */
  const open = otherPact || (!readOnly && ((d.deals && goods) || asks.length > 0));
  const errors = [...terms.errors.map((text) => ({ text, id: 'deal-term-error' })), ...(invalid ? [] : [...new Set(d.forecasts.flatMap((f) => f.error ?? []))].map((text) => ({ text, id: 'deal-forecast' })))];

  const given = offer ? goldTerm(offer, view) : [];
  const effects: ForYou[] = reading && offer.kind !== 'Trade'
    ? offer.kind === 'OpenBorders' ? [{ tone: 'note', text: 'Either side can close the borders for free.' }]
      : offerForecast(offer, view, accept).filter((l) => !given.some((g) => g.text === l.text) && l.text !== 'Costs no Gold')
    : d.consequences;
  const scope = offer && kind === 'Peace' ? peaceScope(view, offer).reason : null;
  const verdict = d.verdict && d.price !== null && !d.bestIsTheirs && (d.answer === 'yes' || d.answer === 'more') ? { ...d.verdict, text: priceReason(d) } : d.verdict;
  // While an amount typed can't be read, the leaders' figures stay as they are now.
  const goldTo = invalid ? null : d.goldForecast, gptTo = invalid ? null : d.gptForecast;
  const spare = !invalid && !goldTo?.error, spareGpt = !invalid && !gptTo?.error;
  const front = kind === 'Peace' ? warFront(view, team) : undefined;
  const lead = empireMembers(view, team)[0];
  // Gold and resources change hands once; Gold or Food a turn, and any treaty, starts and lasts.
  const oneOff = kind === 'Trade' && !d.gpt && !d.sides.ours.food?.amount && !d.sides.theirs.food?.amount;
  const when = `Sent when you end the turn; ${them} ${pluralName(name) ? 'have' : 'has'} up to 3 turns to answer. If they accept, it can ${oneOff ? 'happen' : 'start'} on turn ${d.action?.effective_turn}.`;
  const headline = !offer ? <>{war ? 'Peace' : 'Deal'} with {keepNameTogether(them)}</> : reading ? offerHeadline(offer, view) : `Your counter-offer to ${them}`;
  const what = !reading && kind ? treatyDefinition(kind) : null;

  return <Table view={view} team={team} label={!offer ? `Deal with ${them}` : war ? `Peace talks with ${them}` : `Offer from ${them}`} testId={offer ? 'peace-talks' : 'deal-table'} tone={war ? 'peace' : 'deal'} onClose={close}
    title={headline} titleId="answer-headline"
    facts={<>{reading && war && lead && <blockquote>“{peaceOfferLine(lead.faction, front)}”</blockquote>}
      {(war ? warFacts(view, team) : []).map((f) => <span key={f} className="nt-fact">{f}</span>)}
      {reading && !war && <span className="nt-fact">{describeLocation(empireLocation(view, team), true)}</span>}
      {offer && !reading && <span className="nt-fact" data-testid="answer-theirs">Their offer: {treatyLabel(offer.kind)}. {given.map((t) => t.text).join(' ')}</span>}</>}
    us={<>
      {!isNoGoldPlayer(view) && <><GoldStat from={d.freeGold} to={spare ? d.freeGold - d.gold : undefined} unit="Gold" tip={<><p>The Gold you can promise: what your other orders already spend is taken off.</p>{goldTo && !goldTo.error && <p>{goldTo.text}</p>}</>}>{forecast(goldTo)}</GoldStat>
        <GoldStat plus from={d.freeGpt} to={spareGpt ? d.freeGpt - d.gpt - (waiver ? 0 : upkeep) : undefined} unit="Gold a turn" tip={<><p>What you can promise each turn.</p>{gptTo && !gptTo.error && <p>{gptTo.text}</p>}{upkeep > 0 && <p>Upkeep {upkeepPrice(upkeep, waiver)}</p>}</>}>{forecast(gptTo)}</GoldStat></>}
      <ArmyStat view={view} team={view.team} /></>}
    them={!unmetTeam(view, team) && <>
      {d.goldBoth && (payer ? [payer] : purses).map((p) => <GoldStat key={p.id} who={empireMembers(view, team).length > 1 ? empireOfPlayer(view, p.id) : undefined} from={p.gold!} to={payer && spare ? p.gold! + d.gold : undefined} unit="Gold" tip="Every treasury is public." />)}
      <ArmyStat view={view} team={team} /></>}>
    <div className="nt-deal" data-testid={offer && 'answer-table'} data-editing={(offer && !reading) || undefined}>
      {(!offer ? pacts.length > 0 : otherPact && !unopened) && <div className="nt-pacts" role="group" aria-label="Agreement">
        {pacts.map(({ kind: k, why }) => {
          const on = kind === k;
          return <button key={k} type="button" className={`nt-pact${on ? ' on' : ''}`} aria-pressed={on} disabled={!!why} title={why ?? undefined} data-testid={`deal-kind-${k}`} onClick={() => { if (!on) d.setKind(k); else if (bare) d.setKind('Trade'); }}>
            <TreatyEmblem kind={k} size={26} /><span><b>{treatyLabel(k)}</b>{why && <small>{why}</small>}</span>{!why && (!on || bare) && <i aria-hidden="true">{on ? '×' : '+'}</i>}</button>;
        })}
      </div>}
      <div className="nt-halves">{side(0)}{side(1)}</div>
      <section className="nt-foot" aria-label="Their answer">
        {reading ? <Answer head="This is their offer">Answer by turn {offer.respond_by}.{open && changing && ' Change anything to make a counter-offer.'}</Answer>
          : <Verdict verdict={invalid || errors.length ? null : drop && verdict ? { ...verdict, strong: verdict.strong ?? verdict.text, text: 'They would still trade without it.' } : verdict} retry={d.retry} />}
        {errors.map((e) => <p key={e.text} className="nt-blocked" role="alert" data-testid={e.id}><Amounts text={e.text} /></p>)}
        {!reading && d.engineBlocked && <p className="nt-blocked">{d.engineBlocked}</p>}
        {reading && accept?.blocked_reason && <p className="nt-blocked" data-testid="answer-blocked">{unitsInside(view, accept).length ? '' : 'Can’t accept now: '}{sentence(accept.blocked_reason)}</p>}
        {reading && <UnitsInside view={view} action={accept} />}
        {wars.map((line) => <p key={line} className="nt-joins" data-testid="join-war"><Icon name="ui-siege" size={14} />{line}.</p>)}
        {captureWarning && <p className="nt-joins" role="status" data-testid="peace-capture-warning"><Icon name="ui-alert" size={14} />{captureWarning}</p>}
        {scope && <p>{scope}</p>}
        {kind === 'Trade' && effects.map((e) => <p key={e.text}>{e.text}</p>)}
        {kind && !invalid && turn !== undefined && !d.engineBlocked && <Tip as="div" className="nt-starts-on" content={<>{what && <p>{what}</p>}{kind !== 'Trade' && <Terms items={effects} />}{!offer && <p>{when}</p>}</>}>
          <div className="sr-only">{what && <p>{what}</p>}{kind !== 'Trade' && effects.length > 0 && <Terms items={effects} className="nt-terms-list" />}{!offer && <p data-testid="deal-window">{when}</p>}</div>
          <span aria-hidden="true">{kind === 'Trade' ? 'Deal' : treatyLabel(kind)} {oneOff ? 'on' : 'from'} turn {turn}</span></Tip>}
        {reading ? <ReplyActs key={offer.id} accept={accept} decline={decline} onAnswer={answer} onLater={close} onChange={open && unopened ? change : undefined} />
          : <div className="nt-acts">
            {drop && <Act ref={primary} primary data-testid="deal-drop" onClick={() => { next(); d.setKind('Trade'); }}>Drop {treatyLabel(drop)}</Act>}
            {priced && <Act ref={primary} primary data-testid="deal-suggest" onClick={takeIt}>What would it take?</Act>}
            <Act ref={priced || drop ? undefined : primary} primary={!priced && !futile} className={`btn nt-act ${priced || drop ? 'nt-link' : futile ? '' : 'primary'}`} data-testid="deal-propose" disabled={!!blocked} onClick={send}>
              {kind === 'Peace' ? actButton(view, team, 'offer') : offer ? 'Send counter-offer' : !blocked && (priced || says === 'no') ? 'Offer anyway' : 'Propose deal'}</Act>
            {!priced && canAsk && (invalid || (says === 'yes' && d.price !== d.gold)) && <Act data-testid="deal-suggest" onClick={takeIt}>What would it take?</Act>}
            {offer && <Act primary={futile && d.canAcceptTheirs} data-testid="answer-back" onClick={back}>Back to their offer</Act>}
          </div>}
        {offer && !reading && <p className="nt-window" data-testid="answer-note">Sending a counter-offer ends their offer.</p>}
        {!offer && d.replaces && <p className="nt-window" data-testid="deal-replaces">{d.replaces}</p>}
      </section>
    </div>
  </Table>;
}

const forecast = (f: DealForecast | null) => f && !f.error && <span className="sr-only" data-testid="deal-forecast">{f.text}</span>;
