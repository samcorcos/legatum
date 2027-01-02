// Limited wars: the peace table. At War the only deal is a Peace, and it settles cities: one list, a switch each, then what is
// paid for the ones handed back, the coalition risk, and their answer (settlementDraft.ts, peaceParts.tsx).
// With an offer of theirs open it is your counter-offer; with no free city left to them, it imposes Peace.
import { useEffect, useLayoutEffect, useMemo, useRef, type ReactNode } from 'react';
import { concessionText, dealText, fallenLines, garrisonsText, IMPOSE_WHEN, imposeText, offerBacklash, offerClaims, ours, riskOf, wearinessCost } from '../limitedWars';
import { peaceCaptureWarning } from '../peaceCaptureWarning';
import { useSettlementDraft } from '../settlementDraft';
import { goldTerm } from '../deals';
import { offerForecast, offerHeadline, respondToOffer } from '../diplomacyTerms';
import { empireMembers, empireOfPlayer, empireTitle } from '../empires';
import { peaceTerms } from '../missions/model';
import { pluralName, possessiveName, upperFirst } from '../plural';
import { withThe } from '../resources';
import { sameConcession, type Payment } from '../settlementPayment';
import { useGame } from '../store';
import type { CityId, ClaimView, DiplomaticAction, PeaceProposal, PlayerView, WarFront } from '../types';
import { peaceOfferLine } from '../celebrate/greetings';
import { Icon } from '../ui/bits';
import { Terms } from '../ui/diplomacyParts';
import { keepNameTogether } from '../ui/nameWrap';
import { Tip } from '../ui/Tip';
import { warFacts } from '../warPlate';
import { plannedView, replyAction, ReplyActs, sentence, useChangeTerms } from './offer';
import { Act, Answer, ArmyStat, focusStep, useNextStep, WearinessStat } from './parts';
import { CityList, PaymentRows, RiskBand } from './peaceParts';
import { quickTreaties, searchSettlementFix } from './settlementFixes';
import { Table } from './Table';
import { useTermErrors } from './terms';

const ASK = 'What else can I get in payment?';

export function PeaceTable({ view, front, offer, asking = false, ask: first, chain = false, close }: { view: PlayerView; front: WarFront; offer?: PeaceProposal;
  /** Opened from an ordinary Peace to ask for a city, though none is occupied. */ asking?: boolean; /** The city it was opened from, or one asked for: it starts as yours. */ ask?: CityId; /** Go on to the next offer after answering. */ chain?: boolean; close(): void }) {
  const team = front.enemy;
  // A plain Peace offer moves no city: the table opens on that, as it does on any offer of theirs.
  const d = useSettlementDraft(view, front, offer && !offer.settlement ? { ...offer, settlement: { claims: [], cities: [] } } : offer, first);
  const typed = useTermErrors();
  const name = empireTitle(view, team), them = withThe(name), They = upperFirst(them);
  // Their offer is read from the offer itself: it can ask for a free city of yours, which no draft of yours can hold.
  const claims = useMemo(() => (offer ? offerClaims(view, offer) : []), [view, offer]);
  // The losing side answers what is asked of it: their free cities are no part of that.
  const beaten = !!offer?.settlement && !d.held.length && !d.others.some((c) => d.cities.includes(c.city));
  const known = [...d.held, ...d.lost, ...(d.impose || beaten ? [] : d.others)], asked = d.impose ? [] : claims.filter((c) => !known.some((k) => k.city === c.city));
  /** Their own offer, untouched, is there to accept. The heading, the rows and the buttons all follow this. */
  const invalid = typed.errors.length > 0, reading = !!offer && d.unchanged && !invalid;
  /** The deal's own table: their offer, or an ordinary Peace, where Gold can be part of it. */
  const toDeal = () => useGame.getState().set({ diplomacyTakeover: offer ? { mode: 'offer', id: offer.id } : { mode: 'deal', team, kind: 'Peace' } });
  /** Every change to the cities. When the table was opened to ask for some and none is left, there is nothing to settle here. */
  const change = (cities: readonly CityId[], payment?: Payment, one?: CityId) => (asking && !cities.length ? toDeal() : d.set(cities, payment, one));
  /** Their offer can be signed, but no Peace of yours can be offered now. */
  const readOnly = reading && !!d.blocked, { changing, change: changeTerms, stop } = useChangeTerms(reading), fixed = readOnly || (reading && !changing);
  /** The empire that answers these terms: whoever pays. */
  const payer = d.concession && !ours(view, d.concession.payer) ? withThe(empireOfPlayer(view, d.concession.payer)) : them;
  const primary = useRef<HTMLButtonElement>(null), next = useNextStep(primary);
  const refused = d.answer === 'no' && !d.impose && !d.blocked, blocked = d.blocked ?? typed.errors[0] ?? null;
  const pays = d.side === 'pay', theirPay = offer?.settlement?.concession ?? null;
  // Refused, but only because of a payment nobody locked: asking can change that.
  const canRefit = refused && d.canFill && !d.lockedTooMuch && !d.lockedState && ((!d.payment.goldLock && d.payment.gold > 0) || (!d.payment.resourceLock && !!d.payment.resource));
  const refitAnswer = canRefit ? d.ask(d.cities, null) : null;
  const refit = refitAnswer === 'yes';
  const terms = JSON.stringify([reading, d.cities, d.concession]);
  const fixSearch = useMemo(() => (refused && !refit && !d.lockedState && refitAnswer !== 'asking' ? searchSettlementFix(d, d.ask) : null), [refused, refit, d.lockedState, refitAnswer, terms, d.ask]);
  const fix = fixSearch?.status === 'found' ? fixSearch.fix : null;

  // Read-only, a free city is listed only when their terms hold it: the others are what you could ask for (#4611).
  const free = known.slice(d.held.length + d.lost.length), listed = [...d.held, ...d.lost, ...asked, ...(fixed ? free.filter((c) => d.cities.includes(c.city)) : free)];
  const effect = reading && offer.settlement ? offerBacklash(view, offer) : d.backlash;
  // Your own risk, or theirs when only they gain.
  const riskTeam = pays || (!d.side && !d.held.length && !effect.some((b) => b.team === view.team) && (d.lost.length > 0 || asked.length > 0)) ? team : view.team;
  const risk = riskOf(view, front, riskTeam, effect.find((b) => b.team === riskTeam), d.impose || reading ? 'at_signing' : 'at_answer'), crosses = risk.over && risk.now < risk.line && riskTeam === view.team;

  const accept = offer && replyAction(view, offer.id, true), decline = offer && replyAction(view, offer.id, false);
  const orders = useGame((s) => s.orders[s.seat]), errors = useGame((s) => s.errors[s.seat]);
  const captureWarning = (reading ? !accept?.blocked_reason : d.impose && !blocked)
    ? peaceCaptureWarning(view, team, orders, errors) : null;
  const reply = (a: DiplomaticAction) => { close(); respondToOffer(offer!, a, plannedView(view), chain); };
  const back = () => { typed.clear(); next(); if (asking) toDeal(); else { d.reset(); stop(); } };
  const mission = peaceTerms(view, team);
  const imposing = imposeText(view, front), garrisons = garrisonsText(view, front);
  // The empires these terms put out of the game: theirs as they wrote them, or yours.
  const fallen = reading ? (offer.settlement ? fallenLines(view, team, { ...offer.settlement, proposer: offer.proposer }).map((l) => l.text) : []) : d.fallen;
  const at = d.title.indexOf(them), answers = `${They} ${pluralName(name) ? 'have' : 'has'} up to 3 turns to answer.`;
  useEffect(() => { if (!reading) focusStep(primary.current); }, []);
  const filling = useRef(false);
  useLayoutEffect(() => {
    const was = filling.current;
    filling.current = d.filling;
    if (!was || d.filling) return;
    const active = document.activeElement;
    const closeBtn = primary.current?.closest('dialog')?.querySelector('.nt-close') ?? null;
    if (!active || active === document.body || active === closeBtn) focusStep(primary.current);
  }, [d.filling]);
  const send = () => { if (!invalid && d.propose()) close(); };
  const lead = empireMembers(view, team)[0], gold = offer ? goldTerm(offer, view) : [];

  const added = d.filled?.added.length ? `${d.filled.added.join(' and ')} added.` : '';
  const stopped = d.filled?.line ? 'More payment would take you over the coalition line.' : '';
  const nothing = !d.cities.some((id) => [...d.held, ...d.others].some((c) => c.city === id)) && !d.concession;
  const changedPay = !!offer && pays && !sameConcession(theirPay, d.concession);
  const offered = () => {
    const a = d.concession?.resource, b = theirPay?.resource;
    if (a && b && a.resource === b.resource && !!d.concession!.at_once === !!theirPay!.at_once && sameConcession({ ...d.concession!, resource: b }, theirPay)) return `You offer ${concessionText({ ...d.concession!, gold: 0, gold_per_turn: 0 }).replace(/ for 30 turns$/, '')} instead of ${b.amount}.`;
    return d.concession ? `You offer ${concessionText(d.concession)}.` : 'You offer no payment.';
  };
  const says = (): { tone?: 'yes' | 'no'; head: ReactNode; text?: ReactNode; retry?: true } | null => {
    if (reading) return { head: `Answer by turn ${offer.respond_by}`, text: fixed ? undefined : 'Change any term to make a counter-offer.' };
    if (d.impose) {
      if (d.filling) return { head: `Asking ${them}…` };
      if (d.fillError === 'no_reply') return { head: 'No reply yet.', retry: true };
      return { tone: 'yes', head: 'They can’t refuse', text: ['All their cities are occupied.', added || (d.filled && !stopped ? 'Nothing more to add.' : ''), stopped].filter(Boolean).join(' ') };
    }
    if (d.blocked || invalid) return null;
    if (d.answer === 'human') return { head: `Another player leads ${payer}`, text: 'They decide whether to accept.' };
    if (d.filling || d.answer === 'asking') return { head: `Asking ${them}…` };
    if (d.fillError === 'no_reply' || d.answer === 'no_reply') return { head: 'No reply yet.', retry: true };
    if (d.answer === 'unsupported') return { head: `Live answers aren’t available for ${them} in this mode.` };
    if (d.lockedTooMuch) return { tone: 'no', head: 'Your locked terms are already too much', text: `${They} won’t sign them, so nothing was added.` };
    if (refused) {
      if (d.lockedState === 'asking') return { tone: 'no', head: `${They} won’t sign this now`, text: 'Looking for terms they would sign…' };
      if (d.lockedState === 'no_reply') return { tone: 'no', head: `${They} won’t sign this now`, text: 'Couldn’t find terms they would sign.', retry: true };
      if (refit) return { tone: 'no', head: `${They} won’t sign this now`, text: 'Asking can change what you did not lock.' };
      if (refitAnswer === 'asking' || fixSearch?.status === 'asking') return { tone: 'no', head: `${They} won’t sign this now`, text: 'Looking for terms they would sign…' };
      if (refitAnswer === 'no_reply' || fixSearch?.status === 'no_reply') return { tone: 'no', head: `${They} won’t sign this now`, text: 'Couldn’t find terms they would sign.', retry: true };
      if (fix) return { tone: 'no', head: `${They} won’t sign this now`, text: changedPay && fix.reason === 'They want more.' ? `${offered()} They want more.` : fix.reason };
      // Only claim they won't sign any Peace when the search completed cleanly.
      return { tone: 'no', head: `${They} won’t sign this now`, text: fixSearch?.status === 'none' ? 'They won’t sign any Peace this turn.' : undefined };
    }
    if (d.answer === 'yes') {
      return { tone: crosses ? undefined : 'yes', head: `${They} would sign this now`, text: d.filled ? [added || (stopped ? '' : 'Nothing more to add.'), stopped].filter(Boolean).join(' ')
        : changedPay ? offered() : nothing && !pays ? 'You ask for nothing yet.' : d.canFill ? 'They may agree to more.' : undefined };
    }
    return { head: `Couldn’t check whether ${them} would sign this now.` };
  };
  const answer = says();
  // The whole deal in words, above its parts (#5029).
  const deal = reading ? [...gold.map((t) => t.text), dealText(view, offer)].filter(Boolean).join(' ') : '';

  // Two places: the question on the left, sending on the right. One is filled at a time.
  const open = !d.payment.goldLock || !d.payment.resourceLock;
  const question = !reading && !invalid && d.canFill && !d.filled && (d.impose || d.answer === 'yes' || refit);
  const step: 'fix' | 'ask' | 'send' = fix && !invalid ? 'fix' : question && open ? 'ask' : 'send';
  const left = step === 'fix' ? <Act ref={primary} primary data-testid="settle-fix" onClick={() => { next(); change(fix!.cities, fix!.payment); }}>{fix!.label}</Act>
    : step === 'ask' ? <Act ref={primary} primary data-testid="settle-ask" disabled={d.filling} onClick={() => { next(); d.fill(); }}>{ASK}</Act>
      : question ? <p className="pt-most">Unlock a payment to ask for more</p>
        : d.filled && !invalid ? <p className="pt-most" data-testid="settle-most">{d.filled.line ? 'Stopped below the coalition line' : d.impose ? 'You can’t take more' : 'They won’t pay more'}</p> : null;
  const countering = !!offer && !d.impose;

  return <Table view={view} team={team} tone="peace" label={offer ? `Peace talks with ${them}` : `Peace with ${them}`} testId={offer ? 'peace-talks' : 'deal-table'} onClose={close}
    titleId="answer-headline" title={reading ? offerHeadline(offer, view) : at < 0 ? d.title : <>{d.title.slice(0, at)}{keepNameTogether(them)}{d.title.slice(at + them.length)}</>}
    facts={<><Tip className="nt-fact pt-end" content={<>{reading && lead && <p>“{peaceOfferLine(lead.faction, front)}”</p>}{warFacts(view, team).map((f) => <p key={f}>{f}.</p>)}</>}><span data-testid="settle-no-deal">Without a deal, the War goes on.</span></Tip>
      {!reading && gold.length > 0 && <span className="nt-fact" data-testid="answer-theirs">Their offer: Peace. {gold.map((t) => t.text).join(' ')}</span>}</>}
    us={<><WearinessStat w={front.mine} cost={wearinessCost(view, front)} /><ArmyStat view={view} team={view.team} /></>}
    them={<><WearinessStat w={front.theirs} /><ArmyStat view={view} team={team} /></>}>
    <div className="nt-deal" data-testid={offer ? 'answer-table' : 'settlement-table'} data-editing={(offer && !reading) || undefined}>
      {imposing && !d.impose && <p className="nt-strip hot long"><Icon name="ui-alert" size={14} /><span><span data-testid="settle-impose">{imposing}</span>{garrisons && <small data-testid="settle-garrisons">{garrisons}</small>}</span></p>}
      {deal && <p className="pt-deal" data-testid="offer-deal">{deal}</p>}
      <div className="pt-terms">
        <CityList view={view} d={d} cities={listed} name={name} fixed={fixed} quick={pays ? [] : quickTreaties(d)}
          onSwitch={(c: ClaimView, on) => change(on ? [...d.cities, c.city] : d.cities.filter((id) => id !== c.city), undefined, c.city)} onQuick={(t) => change(t.cities)} />
        {mission && <p className="pt-mission" data-testid="settle-mission">{mission}</p>}
        {fixed && !listed.length && !theirPay && <p className="pt-note">Peace only. No city changes hands.</p>}
        {d.side && !d.undecided.length && (!fixed || theirPay) && <PaymentRows view={view} d={d} theirs={offer && !reading && pays ? theirPay : null} They={They} fixed={fixed} sync={typed.sync.all} onInvalidChange={typed.onInvalidChange} />}
      </div>
      <RiskBand view={view} r={risk} name={name} them={them} />
      <section className="nt-foot pt-foot" aria-label="Their answer">
        {answer && <Answer tone={answer.tone} testId={reading ? undefined : 'deal-verdict'} head={reading ? <Tip content={<Terms items={offerForecast(offer, view, accept)} />}><span>{answer.head}</span></Tip> : answer.head}>
          {(answer.text || answer.retry) && <>{answer.text}{answer.text && answer.retry && ' '}{answer.retry && <button type="button" className="nt-link" onClick={d.retry}>Ask again</button>}</>}
        </Answer>}
        {fallen.map((line) => <p key={line} className="nt-fallen" data-testid="settle-fallen">{line}</p>)}
        {reading && accept?.blocked_reason && <p className="nt-blocked" data-testid="answer-blocked">Can’t accept now: {sentence(accept.blocked_reason)}</p>}
        {!reading && blocked && <p className="nt-blocked" role={invalid ? 'alert' : undefined}>{sentence(blocked)}</p>}
        {captureWarning && <p className="nt-joins" role="status" data-testid="peace-capture-warning"><Icon name="ui-alert" size={14} />{captureWarning}</p>}
        {reading ? <ReplyActs key={offer.id} accept={accept} decline={decline} onAnswer={reply} onLater={close} onChange={!readOnly && !changing && (known.length > 0 || asked.length > 0) ? changeTerms : undefined} /> : <div className={`nt-acts${left ? ' pt-acts' : ''}`}>
          {left}
          <Act ref={step === 'send' ? primary : undefined} primary={step === 'send' && !refused} data-testid="settlement-propose" disabled={!!blocked} onClick={send}>{d.button}</Act>
          {countering && !left && <Act data-testid="answer-back" onClick={back}>Back to their offer</Act>}
        </div>}
        {!reading && (!blocked || (countering && !!left)) && <div className="nt-window">{crosses && !d.blocked && <b className="pt-over">This deal takes you over the coalition line. </b>}
          {!blocked && <Tip content={d.impose ? IMPOSE_WHEN : answers}><span data-testid="deal-window">{d.impose ? IMPOSE_WHEN : <>Sent when you end the turn.{countering && ` It replaces ${possessiveName(them)} offer.`}<span className="sr-only"> {answers}</span></>}</span></Tip>}
          {countering && left && <button type="button" className="nt-link" data-testid="answer-back" onClick={back}>Back to their offer</button>}</div>}
      </section>
    </div>
  </Table>;
}
