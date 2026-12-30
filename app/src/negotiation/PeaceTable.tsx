// Limited wars (Beta): the desktop peace table. At War the only deal is a Peace, and what it settles is cities: each one
// waits on its rightful owner's tray until a click puts it in the deal, where it changes hands. It is the same draft the
// phone uses (settlementDraft.ts). With an offer of theirs open it is your counter-offer; with no free city left to them, it
// imposes Peace.
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { answerWindow, backlashText, fallenLines, garrisonsText, IMPOSE_WHEN, imposeText, noDealText, offerBacklash, offerClaims, ours, type Backlash } from '../limitedWars';
import { settlementVerdict, useSettlementDraft } from '../settlementDraft';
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
import { markAnswered, markReturned, plannedView, replyAction, ReplyActs, sentence, useReturnGuard } from './offer';
import { Act, Answer, ArmyStat, CityRow, ConquestStat, focusStep, useNextStep, WearinessStat } from './parts';
import { quickTreaties, settlementFixes } from './settlementFixes';
import { Face, Half, Table } from './Table';

/** What these terms do with a city, in two or three words, and what a click changes it to. A city in the deal changes hands; one left out of it is its owner's. */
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
  // A plain Peace offer moves no city: the table opens on that, as it does on any offer of theirs.
  const d = useSettlementDraft(view, front, offer && !offer.settlement ? { ...offer, settlement: { claims: [], cities: [] } } : offer, first);
  const name = empireTitle(view, team), them = withThe(name), They = upperFirst(them);
  // Their offer is read from the offer itself: it can ask for a free city of yours, which no draft of yours can hold.
  const claims = useMemo(() => (offer ? offerClaims(view, offer) : []), [view, offer]);
  const known = [...d.held, ...d.lost, ...d.others], asked = claims.filter((c) => !known.some((k) => k.city === c.city));
  const same = (a: readonly CityId[], b: readonly CityId[]) => a.length === b.length && a.every((id) => b.includes(id));
  // What a draft can hold of their terms.
  const theirCities = (offer?.settlement?.cities ?? []).filter((id) => known.some((c) => c.city === id));
  const [changed, setChanged] = useState(() => !same(d.cities, theirCities));
  /** Their own offer, untouched, is there to accept. One opened to ask for a city goes back to that offer's own table. */
  const reading = !!offer && !asking && !d.impose && (!changed || d.unchanged);
  useReturnGuard(reading);
  const onTable = reading ? offer.settlement?.cities ?? [] : d.cities;
  const change = (cities: readonly CityId[]) => { setChanged(true); d.set(cities); };
  const terms = `${reading}:${d.cities.join()}`;
  const refused = d.answer === 'no' && !d.impose && !reading && !d.unchanged && !d.blocked;
  const fixes = useMemo(() => (refused ? settlementFixes(d, d.ask) : []), [refused, terms, d.ask]);
  const starts = useMemo(() => quickTreaties(view, d, d.ask), [view, terms, d.ask]);

  const on = (c: ClaimView) => onTable.includes(c.city);
  // A city that changes place is a new button: the keyboard goes with it.
  const moved = useRef<CityId | null>(null);
  const toggle = (c: ClaimView) => {
    // The last city asked for, taken off again: back to the ordinary Peace, where Gold can be part of it.
    if (asking && on(c) && d.cities.length === 1) { markReturned(); useGame.getState().set({ diplomacyTakeover: offer ? { mode: 'offer', id: offer.id } : { mode: 'deal', team, kind: 'Peace' } }); return; }
    moved.current = c.city;
    setChanged(true);
    if (!asked.includes(c)) d.toggle(c.city);
  };
  useLayoutEffect(() => {
    const id = moved.current;
    moved.current = null;
    if (id !== null && (!document.activeElement || document.activeElement === document.body)) (document.querySelector<HTMLElement>(`.nt button[data-testid="settle-${id}"]`) ?? document.querySelector<HTMLElement>('.nt .nt-close'))?.focus({ preventScroll: true });
  }, [terms]);
  const all = [...asked, ...known];
  const row = (c: ClaimView) => {
    // You can't offer them a free city yourself: once the terms are yours it stays with you.
    if (!reading && asked.includes(c)) return <CityRow key={c.city} view={view} c={c} fate="You keep it" mark="+" />;
    const { text, change } = cityFate(view, c, on(c), d.impose);
    return <CityRow key={c.city} view={view} c={c} fate={d.impose && !on(c) && !ours(view, c.holder) ? '' : text} does={change} mark={on(c) ? '×' : '+'} onClick={d.impose && d.lost.includes(c) ? undefined : () => toggle(c)} />;
  };

  const effect = reading && offer.settlement ? offerBacklash(view, offer) : d.backlash;
  const mine = effect.find((b) => b.team === view.team), theirs = effect.find((b) => b.team !== view.team);
  const accept = offer && replyAction(view, offer.id, true), decline = offer && replyAction(view, offer.id, false);
  const reply = (a: DiplomaticAction) => { close(); respondToOffer(offer!, a, plannedView(view), chain); };
  const back = () => {
    if (asking) { markReturned(); useGame.getState().set({ diplomacyTakeover: { mode: 'offer', id: offer!.id } }); }
    else { d.set(theirCities); setChanged(false); }
  };
  const verdict = reading ? null : settlementVerdict(d, They), imposing = imposeText(view, front), garrisons = garrisonsText(view, front);
  // The empires these terms put out of the game: theirs as they wrote them, or yours.
  const fallen = reading ? (offer.settlement ? fallenLines(view, team, { ...offer.settlement, proposer: offer.proposer }).map((l) => l.text) : []) : d.fallen;
  const at = d.title.indexOf(them);
  const primary = useRef<HTMLButtonElement>(null), next = useNextStep(primary);
  useEffect(() => { if (!reading) focusStep(primary.current); }, []);
  const send = () => { if (!d.propose()) return; if (offer) markAnswered(offer.id); close(); };
  const facts = warFacts(view, team), lead = empireMembers(view, team)[0], gold = offer ? goldTerm(offer, view) : [];
  const effects = reading ? offerForecast(offer, view, accept) : [];
  const half = (get: boolean) => {
    const side = all.filter((c) => !ours(view, c.legal) === get), list = side.filter(on);
    return <Half title={get ? 'You get' : 'You give'} tray={get ? (d.impose ? 'You could take' : 'You could ask for') : d.impose ? 'Comes home' : 'You could give'} stock={side.filter((c) => !on(c)).map(row)}>
      {list.length ? <div className="nt-rows">{list.map(row)}</div> : <p className="nt-none">No city</p>}
    </Half>;
  };

  return <Table view={view} team={team} tone="peace" label={offer ? `Peace talks with ${them}` : `Peace with ${them}`} testId={offer ? 'peace-talks' : 'deal-table'} onClose={close}
    titleId="answer-headline" title={reading ? offerHeadline(offer, view) : at < 0 ? d.title : <>{d.title.slice(0, at)}{keepNameTogether(them)}{d.title.slice(at + them.length)}</>}
    facts={<>{reading && lead && <blockquote>“{PEACE_OFFER[lead.faction]}”</blockquote>}{facts.map((f) => <span key={f} className="nt-fact">{f}</span>)}<NoDealFact view={view} front={front} draft={d.blocked || reading || d.unchanged || d.impose ? undefined : d.cities} />
      {reading && <Tip className="nt-fact" content={<Terms items={effects} />}><span>What Peace does</span></Tip>}
      {!reading && gold.length > 0 && <span className="nt-fact" data-testid="answer-theirs">Their offer: Peace. {gold.map((t) => t.text).join(' ')}</span>}</>}
    us={<><WearinessStat who="You" w={front.mine} /><ArmyStat view={view} team={view.team} /><ConquestStat view={view} team={view.team} b={mine} /></>}
    them={<><WearinessStat who={They} w={front.theirs} /><ArmyStat view={view} team={team} /><ConquestStat view={view} team={team} b={theirs} /></>}>
    <div className="nt-deal" data-testid={offer ? 'answer-table' : 'settlement-table'} data-editing={(offer && !reading) || undefined}>
      {starts.length > 1 && <div className="nt-pacts nt-starts" role="group" aria-label="Quick treaties">{starts.map((t) => <Tip key={t.label} as="div" content={`Your conquests would count ${t.conquests}.`}><button type="button" className={`nt-pact${same(t.cities, onTable) ? ' on' : ''}`} aria-pressed={same(t.cities, onTable)} onClick={() => change(t.cities)}>
        <span><b>{t.label}</b>{(t.answer === 'yes' || t.answer === 'no') && <small className={t.answer}>{t.answer === 'yes' ? 'They would sign' : 'They refuse'}</small>}</span></button></Tip>)}</div>}
      <div className="nt-halves">{half(false)}{half(true)}</div>
      {imposing && !d.impose && <p className="nt-strip hot long"><Icon name="ui-alert" size={14} /><span><span data-testid="settle-impose">{imposing}</span>{garrisons && <small data-testid="settle-garrisons">{garrisons}</small>}</span></p>}
      <BacklashNote view={view} sides={[mine, theirs].filter((b) => !!b)} />
      <section className="nt-foot" aria-label="Their answer">
        {d.impose ? <Answer tone="yes" head="They can’t refuse"><span data-testid="settle-impose">All their cities are occupied.</span></Answer>
          : verdict ? <Answer tone={verdict.tone === 'muted' ? undefined : verdict.tone} testId="deal-verdict" head={verdict.text}>
            {refused ? fixes[0]?.reason ?? 'They won’t sign any Peace this turn.' : undefined}</Answer>
            : (reading || d.unchanged) && <Answer head="This is their offer">{gold.map((t) => `${t.text} `)}{offer && `Answer by turn ${offer.respond_by}. `}Move a city to make a counter-offer.</Answer>}
        {fallen.map((line) => <p key={line} className="nt-fallen" data-testid="settle-fallen">{line}</p>)}
        {reading && accept?.blocked_reason && <p className="nt-blocked" data-testid="answer-blocked">Can’t accept now: {sentence(accept.blocked_reason)}</p>}
        {d.blocked && <p className="nt-blocked">{d.blocked}</p>}
        {reading ? <ReplyActs id={offer.id} accept={accept} decline={decline} onAnswer={reply} onLater={close} /> : <div className="nt-acts">
          {fixes.map((f, i) => <Act key={f.label} ref={i ? undefined : primary} primary={!i} data-testid="settle-fix" onClick={() => { next(); change(f.cities); }}>{f.label}</Act>)}
          <Act ref={fixes.length ? undefined : primary} primary={!refused} className={`btn nt-act ${!refused ? 'primary' : fixes.length ? 'nt-link' : ''}`} data-testid="settlement-propose" disabled={!!d.blocked || d.unchanged} onClick={send}>
            {d.button}</Act>
          {offer && !d.impose && <Act data-testid="answer-back" onClick={back}>Back to their offer</Act>}
        </div>}
        {!d.blocked && !reading && !d.unchanged && <Tip as="div" className="nt-window" content={d.impose ? IMPOSE_WHEN : answerWindow(front, them)}><span data-testid="deal-window">{d.impose ? IMPOSE_WHEN : offer ? 'Sending a counter-offer ends their offer.' : <>Sent when you end the turn.<span className="sr-only"> {answerWindow(front, them)}</span></>}</span></Tip>}
      </section>
    </div>
  </Table>;
}
