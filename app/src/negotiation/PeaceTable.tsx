// Limited wars (Beta): the desktop peace table. At War the only deal is a Peace, and what it settles is cities: each one
// stands on its rightful owner's shelf until a click puts it on the board, where it changes hands. It is the same draft the
// phone uses (settlementDraft.ts). With an offer of theirs open it is your counter-offer; with no free city left to them, it
// imposes Peace.
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { answerWindow, backlashText, imposeText, noDealText, ours, settlementSpeaker, settlementTerms, type Backlash } from '../limitedWars';
import { IMPOSE_WHEN, settlementVerdict, useSettlementDraft, type SettlementAnswer } from '../settlementDraft';
import { goldTerm, offerForecast, offerHeadline, respondToOffer } from '../diplomacyTerms';
import { empireMembers, empireTitle } from '../empires';
import { counted, upperFirst } from '../plural';
import { withThe } from '../resources';
import { useGame } from '../store';
import type { CityId, ClaimView, DiplomaticAction, PeaceProposal, PlayerView, WarFront } from '../types';
import { PEACE_OFFER } from '../celebrate/greetings';
import { Icon } from '../ui/bits';
import { Terms } from '../ui/DiplomacyPanel';
import { keepNameTogether } from '../ui/nameWrap';
import { Tip } from '../ui/Tip';
import { warFacts } from '../warPlate';
import { markAnswered, plannedView, replyAction, ReplyActs, sentence } from './offer';
import { Act, Answer, ArmyStat, CityTile, ConquestStat, focusStep, WearinessStat } from './parts';
import { quickTreaties, settlementFixes } from './settlementFixes';
import { Face, Shelf, Table } from './Table';

/** What these terms do with a city, in two or three words, and what a click changes it to. A city on the board changes hands; one left off it is its owner's. */
export function cityFate(view: PlayerView, c: ClaimView, on: boolean, impose = false): { text: string; change: string } {
  const held = c.holder !== c.legal, mine = ours(view, held ? c.holder : c.legal);
  if (!held) return on ? { text: mine ? 'They get it' : 'You get it', change: 'Leave it' } : { text: '', change: 'Ask for it' };
  if (mine) return on ? { text: 'You keep it', change: 'Give it back' } : { text: 'Goes back', change: 'Keep it' };
  return on && !impose ? { text: 'They keep it', change: 'Get it back' } : { text: 'Comes home', change: 'Let them keep it' };
}

/** Neighbours who might turn on a side over these terms, in one strip of faces: red only when it is against you. Each
 *  side's whole sentence is its hover. */
export function BacklashNote({ view, sides }: { view: PlayerView; sides: readonly Backlash[] }) {
  const near = sides.filter((b) => b.after >= b.target && b.joiners.length > 0), room = near.length > 1 ? 3 : 5;
  if (!near.length) return null;
  return <div className="nt-strip nt-backlash">{near.map((b) => {
    const mine = b.team === view.team, text = backlashText(view, b), rest = b.joiners.length - room;
    return <Tip key={b.team} as="div" className={mine ? 'hot' : undefined} content={text}><span data-testid="settle-backlash"><span className="sr-only">{text}</span>
      <span aria-hidden="true" className="nt-faces">{b.joiners.slice(0, room).map((t) => <Face key={t} view={view} team={t} size={26} />)}{rest > 0 && <b>+{rest}</b>}</span>
      <span aria-hidden="true">{near.length > 1 ? 'may unite' : `${counted(b.joiners.length, 'neighbour')} may unite`} against {mine ? 'you' : 'them'}</span></span></Tip>;
  })}</div>;
}

/** The War's own end, in the title's second line; the whole rule is its hover. */
export function NoDealFact({ view, front, draft }: { view: PlayerView; front: WarFront; draft?: readonly CityId[] }) {
  const last = front.ends_turn ?? front.due_turn, text = noDealText(view, front, draft);
  return <Tip className="nt-fact" content={text}><span data-testid="settle-no-deal"><span className="sr-only">{text}</span>
    <span aria-hidden="true">{front.waits ? 'No deal: the War goes on' : last != null ? `No deal: Peace on turn ${last}` : 'No deal: Peace at 100 weariness'}</span></span></Tip>;
}

export function PeaceTable({ view, front, offer, asking = false, ask: first, chain = false, close }: { view: PlayerView; front: WarFront; offer?: PeaceProposal;
  /** Opened from an ordinary Peace to ask for a city, though none is occupied. */ asking?: boolean; /** That city. */ ask?: CityId; /** Go on to the next offer after answering. */ chain?: boolean; close(): void }) {
  const team = front.enemy;
  const d = useSettlementDraft(view, front, offer, first);
  const client = useGame((s) => s.client);
  const name = empireTitle(view, team), them = withThe(name), They = upperFirst(them);
  const speaker = settlementSpeaker(view, team);
  const ask = useCallback((cities: CityId[]): SettlementAnswer => {
    if (!speaker) return 'human';
    const says = client?.settlementAnswer?.(view.me, speaker.id, cities);
    return says == null ? 'unknown' : says ? 'yes' : 'no';
  }, [client, view, speaker?.id]);
  const terms = d.cities.join();
  const refused = d.answer === 'no' && !d.impose && !d.unchanged && !d.blocked;
  const fixes = useMemo(() => (refused ? settlementFixes(d, ask) : []), [refused, terms, ask]);
  const starts = useMemo(() => quickTreaties(view, d, ask), [view, terms, ask]);

  const on = (c: ClaimView) => d.cities.includes(c.city);
  // A city that changes place is a new button: the keyboard goes with it.
  const moved = useRef<CityId | null>(null);
  const toggle = (c: ClaimView) => {
    // The last city asked for, taken off again: back to the ordinary Peace, where Gold can be part of it.
    if (asking && on(c) && d.cities.length === 1) { useGame.getState().set({ diplomacyTakeover: offer ? { mode: 'offer', id: offer.id } : { mode: 'deal', team, kind: 'Peace' } }); return; }
    moved.current = c.city;
    d.toggle(c.city);
  };
  useLayoutEffect(() => {
    const id = moved.current;
    moved.current = null;
    if (id !== null && (!document.activeElement || document.activeElement === document.body)) document.querySelector<HTMLElement>(`.nt [data-testid="settle-${id}"]`)?.focus({ preventScroll: true });
  }, [terms]);
  const all = [...d.held, ...d.lost, ...d.others];
  const tile = (c: ClaimView, small?: boolean) => {
    const { text, change } = cityFate(view, c, on(c), d.impose);
    return <CityTile key={c.city} view={view} c={c} fate={text} does={change} small={small} onClick={d.impose && d.lost.includes(c) ? undefined : () => toggle(c)} />;
  };
  const shelf = (mine: boolean) => <Shelf title={mine ? 'Yours after Peace' : d.impose ? 'Theirs after Peace' : 'You could ask for'}>{all.filter((c) => ours(view, c.legal) === mine).map((c) => (on(c) ? <CityTile key={c.city} view={view} c={c} fate="in the deal" away /> : tile(c)))}</Shelf>;

  const mine = d.backlash.find((b) => b.team === view.team), theirs = d.backlash.find((b) => b.team !== view.team);
  // Their own offer, untouched, is there to accept. One opened to ask for a city goes back to that offer's own table.
  const reading = !!offer && d.unchanged && !asking;
  const [returned, setReturned] = useState(false);
  const accept = offer && replyAction(view, offer.id, true), decline = offer && replyAction(view, offer.id, false);
  const reply = (a: DiplomaticAction) => { close(); respondToOffer(offer!, a, plannedView(view), chain); };
  const back = () => {
    if (asking) useGame.getState().set({ diplomacyTakeover: { mode: 'offer', id: offer!.id } });
    else { d.set(offer!.settlement?.cities ?? []); setReturned(true); }
  };
  const verdict = settlementVerdict(d, They), imposing = imposeText(view, front);
  const primary = useRef<HTMLButtonElement>(null);
  useEffect(() => { if (!reading) focusStep(primary.current); }, []);
  const send = () => { if (!d.propose()) return; if (offer) markAnswered(offer.id); close(); };
  const facts = warFacts(view, team), lead = empireMembers(view, team)[0], gold = offer ? goldTerm(offer, view) : [];
  const effects = reading ? offerForecast(offer, view, accept).filter((l) => !settlementTerms(view, offer).some((t) => t.text === l.text)) : [];
  const half = (get: boolean) => {
    const list = all.filter((c) => on(c) && !ours(view, c.legal) === get), title = get ? 'You get' : 'You give';
    return <section className="nt-side" aria-label={title}>
      <h2>{title}</h2>
      {list.length ? <div className={`nt-tiles${list.length > 4 ? ' many' : ''}`}>{list.map((c) => tile(c, list.length > 4))}</div> : <p className="nt-none">No city</p>}
    </section>;
  };

  return <Table view={view} team={team} tone="peace" label={offer ? `Peace talks with ${them}` : `Peace with ${them}`} testId={offer ? 'peace-talks' : 'deal-table'} onClose={close}
    titleId="answer-headline" title={reading ? offerHeadline(offer, view) : <>{d.impose ? 'Impose Peace on' : offer ? 'Your counter-offer to' : 'Peace with'} {keepNameTogether(them)}</>}
    facts={<>{reading && lead && <blockquote>“{PEACE_OFFER[lead.faction]}”</blockquote>}{facts.map((f) => <span key={f} className="nt-fact">{f}</span>)}<NoDealFact view={view} front={front} draft={d.blocked || d.unchanged || d.impose ? undefined : d.cities} />
      {reading && <Tip className="nt-fact" content={<Terms items={effects} />}><span>What Peace does</span></Tip>}</>}
    us={{ shelf: shelf(true), figures: <><WearinessStat who="You" w={front.mine} /><ArmyStat view={view} team={view.team} /><ConquestStat view={view} team={view.team} b={mine} /></> }}
    them={{ shelf: shelf(false), figures: <><WearinessStat who={They} w={front.theirs} /><ArmyStat view={view} team={team} /><ConquestStat view={view} team={team} b={theirs} /></> }}>
    <div className="nt-deal" data-testid={offer ? 'answer-table' : 'settlement-table'} data-editing={(offer && !reading) || undefined}>
      {starts.length > 1 && <div className="nt-pacts nt-starts" role="group" aria-label="Quick treaties">{starts.map((t) => <Tip key={t.label} as="div" content={`Your conquests would count ${t.conquests}.`}><button type="button" className={`nt-pact${t.on ? ' on' : ''}`} aria-pressed={t.on} onClick={() => d.set(t.cities)}>
        <span><b>{t.label}</b>{(t.answer === 'yes' || t.answer === 'no') && <small className={t.answer}>{t.answer === 'yes' ? 'They would sign' : 'They refuse'}</small>}</span></button></Tip>)}</div>}
      <div className="nt-halves">{half(false)}{half(true)}</div>
      {imposing && !d.impose && <p className="nt-strip hot long" data-testid="settle-impose"><Icon name="ui-alert" size={14} />{imposing}</p>}
      <BacklashNote view={view} sides={[mine, theirs].filter((b) => !!b)} />
      <section className="nt-foot" aria-label="Their answer">
        {d.impose ? <Answer tone="yes" head="They can’t refuse"><span data-testid="settle-impose">All their cities are occupied.</span></Answer>
          : verdict ? <Answer tone={verdict.tone === 'muted' ? undefined : verdict.tone} testId="deal-verdict" head={verdict.text}>
            {refused ? fixes[0]?.reason ?? 'They won’t sign any Peace this turn.' : undefined}</Answer>
            : d.unchanged && <Answer head="This is their offer">{gold.map((t) => `${t.text} `)}{offer && `Answer by turn ${offer.respond_by}. `}Move a city to make a counter-offer.</Answer>}
        {reading && accept?.blocked_reason && <p className="nt-blocked" data-testid="answer-blocked">Can’t accept now: {sentence(accept.blocked_reason)}</p>}
        {d.blocked && <p className="nt-blocked">{d.blocked}</p>}
        {reading ? <ReplyActs id={offer.id} accept={accept} decline={decline} returned={returned} onAnswer={reply} onLater={close} /> : <div className="nt-acts">
          {fixes.map((f, i) => <Act key={f.label} ref={i ? undefined : primary} primary={!i} data-testid="settle-fix" onClick={() => { d.set(f.cities); primary.current?.focus({ preventScroll: true }); }}>{f.label}</Act>)}
          <Act ref={fixes.length ? undefined : primary} primary={!refused} className={`btn nt-act ${refused ? 'nt-link' : 'primary'}`} data-testid="settlement-propose" disabled={!!d.blocked || d.unchanged} onClick={send}>
            {d.impose ? 'Impose Peace' : refused ? 'Offer anyway' : offer ? 'Send counter-offer' : 'Offer Peace'}</Act>
          {offer && !d.impose && <Act data-testid="answer-back" onClick={back}>Back to their offer</Act>}
        </div>}
        {!d.blocked && !d.unchanged && <Tip as="div" className="nt-window" content={d.impose ? IMPOSE_WHEN : answerWindow(front, them)}><span data-testid="deal-window">{d.impose ? IMPOSE_WHEN : offer ? 'Sending a counter-offer ends their offer.' : <>Sent when you end the turn.<span className="sr-only"> {answerWindow(front, them)}</span></>}</span></Tip>}
      </section>
    </div>
  </Table>;
}
