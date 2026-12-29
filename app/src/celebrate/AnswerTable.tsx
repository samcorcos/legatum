// An offer from another empire, opened to answer: first their terms, read as two columns with Accept, Counter-offer,
// Decline and Decide later; Counter-offer turns the same card into the deal table, and sending changed terms replaces
// their offer (core `diplomacy::COUNTERED`). A call to arms uses the same card with nothing to negotiate. The draft is
// `dealDraft.ts`, shared with the deal table and the phone.
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { AskForCity, canAskDealPrice, Side, useTermErrors, Verdict } from './DealTable';
import { armyLine, Plate, Top } from './PeaceTalks';
import { PEACE_OFFER } from './greetings';
import { useDealDraft } from '../dealDraft';
import { proposalCounterparty, queueDiplomacy, treatyLabel, withLocalDiplomacy } from '../diplomacy';
import { callHeadline, callLines, callOutlook, goldTerm, goToNextAnswer, offerForecast, offerHeadline, respondToCall, respondToOffer, type ForYou } from '../diplomacyTerms';
import { describeLocation, empireLocation, empireMembers, empireTitle } from '../empires';
import { answerDecision } from '../notice';
import { settlementFront } from '../limitedWars';
import { peaceScope } from '../peaceScope';
import { possessiveName, upperFirst, verbFor } from '../plural';
import { withThe } from '../resources';
import { useGame } from '../store';
import type { DiplomaticAction, PeaceProposal, PlayerView, ResourceTerm, TeamId, TreatyKind, WarCall } from '../types';
import { Amounts } from '../ui/Amounts';
import { Kbd } from '../ui/bits';
import { Terms } from '../ui/DiplomacyPanel';
import { PortraitFrame } from '../ui/premium';
import { TreatyEmblem } from '../ui/ringMedallion';
import { UnitsInside, unitsInside } from '../ui/UnitsInside';
import { useCoarsePointer } from '../ui/useCoarsePointer';
import './answerTable.css';

/** What the agreement itself has each side give, as the first line of its column. A Trade is only its terms. */
const SIGNS: Partial<Record<TreatyKind, [ours: string, theirs: string]>> = {
  OpenBorders: ['Their units may enter your land', 'Your units may enter their land'],
  Peace: ['Peace', 'Peace'],
  Alliance: ['You defend them and share your sight', 'They defend you and share their sight'],
};

/** The next offer opens in the same place with its buttons under the pointer: for a moment after one answer, another offer
 * takes none, so a double click or a repeated key can't answer an offer nobody has read. */
const SWAP_GUARD_MS = 400;
let answered = { id: -1, at: -Infinity };
const tooSoon = (id: number) => answered.id !== id && performance.now() - answered.at < SWAP_GUARD_MS;
const markAnswered = (id: number) => { answered = { id, at: performance.now() }; };

/** A sentence, whatever core's reason ends with. */
const sentence = (text: string) => (/[.!?]$/.test(text) ? text : `${text}.`);

/** Single-key answers while nothing is being typed: A accepts, D declines, C counters. Return never accepts. */
function useAnswerKeys(keys: Record<string, (() => void) | undefined>) {
  const live = useRef(keys);
  live.current = keys;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.repeat || e.isComposing || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
      if ((e.target as HTMLElement | null)?.closest?.('input, textarea, select')) return;
      const act = live.current[e.key.toLowerCase()];
      if (!act) return;
      e.preventDefault(); e.stopPropagation(); act();
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, []);
}

function AnswerButton({ hotkey, primary, children, ...rest }: { hotkey?: string; primary?: boolean; children: ReactNode } & React.ButtonHTMLAttributes<HTMLButtonElement>) {
  const touch = useCoarsePointer();
  return <button type="button" className={`btn ${primary ? 'primary' : 'quiet'}`} aria-keyshortcuts={touch ? undefined : hotkey} {...rest}><span>{children}</span>{hotkey && !touch && <span aria-hidden="true"><Kbd>{hotkey}</Kbd></span>}</button>;
}

const Face = ({ view, team }: { view: PlayerView; team: TeamId }) => {
  const faction = (team === view.team ? view.players.find((p) => p.id === view.me) : empireMembers(view, team)[0])?.faction;
  return faction ? <PortraitFrame faction={faction} crest={false} className="at-face" /> : null;
};

const answers = (view: PlayerView, id: number, accept: boolean) =>
  view.diplomacy.actions.find((a) => a.order.type === 'RespondToProposal' && a.order.proposal === id && a.order.accept === accept);

const forecast = (view: PlayerView) => { const s = useGame.getState(); return withLocalDiplomacy(view, s.humans, s.orders, s.errors); };

/** Where the sender is, for an empire you deal with at Peace. */
const whereabouts = (view: PlayerView, team: TeamId) => describeLocation(empireLocation(view, team), true);

export function AnswerTable({ view, offer, asked, chain, close }: {
  view: PlayerView; offer: PeaceProposal;
  /** Terms asked for from Quick deals or the leader screen: the card opens on them as a counter-offer. */
  asked?: { kind?: TreatyKind | null; gold?: number; gpt?: number; food?: number; resources?: ResourceTerm[] };
  /** Go on to the next offer after answering; an offer that opened by itself doesn't. */
  chain: boolean; close(): void;
}) {
  const team = proposalCounterparty(view, offer, view.team);
  const d = useDealDraft(view, team, { ...asked, offer });
  const [editing, setEditing] = useState(d.countering);
  const terms = useTermErrors();
  const later = useRef<HTMLButtonElement>(null), sides = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => { if (!editing) later.current?.focus({ preventScroll: true }); }, [offer.id, editing]);
  useEffect(() => { if (editing) sides.current?.querySelector<HTMLElement>('button, input')?.focus({ preventScroll: true }); }, [editing]);
  const name = empireTitle(view, team), them = withThe(name);
  const accept = answers(view, offer.id, true), decline = answers(view, offer.id, false);
  const answer = (a: DiplomaticAction | undefined) => {
    if (!a || a.blocked_reason || tooSoon(offer.id)) return;
    markAnswered(offer.id);
    close();
    respondToOffer(offer, a, forecast(view), chain);
  };
  const blocked = d.blocked ?? terms.errors[0] ?? null;
  const send = () => {
    const order = d.order;
    if (blocked || !d.countering || !order) return;
    markAnswered(offer.id);
    close();
    if (answerDecision(`Counter-offer to ${them}: sent when you end the turn`, (orders) => queueDiplomacy(orders, order, view), offer.id) && chain) goToNextAnswer();
  };
  // Decide later takes the place of Back to their offer: the second click of a double click must not close the card.
  const backAt = useRef(-Infinity);
  const back = () => { backAt.current = performance.now(); d.reset(); terms.clear(); setEditing(false); };
  const decideLater = () => { if (!tooSoon(offer.id) && performance.now() - backAt.current >= SWAP_GUARD_MS) close(); };
  // Limited wars: while a city is occupied, a counter-offer moves cities, on the peace table.
  const settling = !!settlementFront(view, team, offer);
  const counter = () => {
    if (tooSoon(offer.id)) return;
    if (settling) useGame.getState().set({ diplomacyTakeover: { mode: 'deal', team, kind: 'Peace' } });
    else setEditing(true);
  };
  const takeIt = () => { d.takeIt(); terms.syncGold(); };
  useAnswerKeys(editing ? {} : { a: () => answer(accept), d: () => answer(decline), c: counter });

  const kind = offer.kind ?? 'Peace', war = kind === 'Peace';
  const lead = empireMembers(view, team)[0];
  const signs = d.kind ? SIGNS[d.kind] : undefined;
  const sign = (i: 0 | 1) => signs && <p className="at-sign"><TreatyEmblem kind={d.kind!} size={18} />{signs[i]}</p>;
  const given = goldTerm(offer, view);
  const read = (i: 0 | 1, title: string, tone: ForYou['tone']) => <section className="dt-side" aria-label={title}>
    <h2>{title}</h2>{sign(i)}
    {given.filter((t) => t.tone === tone).map((t) => <p key={t.text} className={`at-term ${tone}`}><Amounts text={t.text.replace(/\.$/, '')} /></p>)}
    {!signs && !given.some((t) => t.tone === tone) && <p className="dt-nothing">Nothing</p>}
  </section>;
  const theyGive = `${upperFirst(them)} ${verbFor(name, 'give')}`;
  // The columns already say the terms and what the agreement does; the rest of the offer's effects follow them.
  const effects: ForYou[] = d.kind !== kind && d.kind !== 'OpenBorders' ? d.consequences
    : d.kind === 'OpenBorders' ? [{ tone: 'note', text: 'Either side can close the borders for free.' }]
      : kind === 'Trade' ? []
        : offerForecast(offer, view, accept).filter((l) => !given.some((g) => g.text === l.text) && l.text !== 'Costs no Gold');
  const scope = war ? peaceScope(view, offer).reason : null;
  const offered = d.kinds.filter((k) => !k.why || k.kind === d.kind);
  const armies = war ? armyLine(view, team) : null;
  // One filled button: their price when they want more, back when no change would be taken, else send.
  const priced = !d.bestIsTheirs && canAskDealPrice(d, terms.nonGoldError) && d.answer === 'more';
  const futile = d.countering && (d.bestIsTheirs || d.answer === 'no');

  return <Plate view={view} team={team} mode="deal" label={war ? `Peace talks with ${them}` : `Offer from ${them}`} onClose={close}>
    <Top view={view} team={team} kicker={war ? 'Peace talks' : ''} extraFacts={war ? (armies ? [armies] : []) : [whereabouts(view, team)]} />
    <main className="at-main"><section className="pt-deal-card dt-card at-card" data-testid="answer-table" data-editing={editing || undefined} aria-labelledby="answer-headline">
      <div className="at-head">
        <h1 id="answer-headline">{editing ? `Your counter-offer to ${them}` : offerHeadline(offer, view)}</h1>
        {editing ? <p className="at-theirs" data-testid="answer-theirs">Their offer: {treatyLabel(kind)}. {given.map((t) => t.text).join(' ')}</p>
          : war && lead && <blockquote>“{PEACE_OFFER[lead.faction]}”</blockquote>}
      </div>
      <div className="dt-scroll">
        {editing && offered.length > 1 && <div className="dt-kinds at-kinds" role="group" aria-label="Agreement">
          {offered.map(({ kind: k }) => <button key={k} type="button" className={`dt-kind${d.kind === k ? ' on' : ''}`} aria-pressed={d.kind === k} data-testid={`deal-kind-${k}`} onClick={() => d.setKind(k)}>
            <TreatyEmblem kind={k} size={18} /><span>{treatyLabel(k)}{d.kind === k && ' ✓'}</span></button>)}
        </div>}
        <div className="at-sides" ref={sides}>
          <div className="at-party"><Face view={view} team={view.team} />{editing ? <Side {...d.sides.ours} title="You give" testId="deal-you-give" lead={sign(0)} goldSync={terms.goldSync} onInvalidChange={terms.onInvalidChange} /> : read(0, 'You give', 'cost')}</div>
          <div className="at-party"><Face view={view} team={team} />{editing ? <Side {...d.sides.theirs} title={theyGive} testId="deal-they-give" lead={sign(1)} goldSync={terms.goldSync} onInvalidChange={terms.onInvalidChange} /> : read(1, theyGive, 'gain')}</div>
        </div>
        {editing && <AskForCity view={view} team={team} />}
        {d.kind !== kind && d.joins && <p className="dt-note" data-testid="join-war">{d.joins}.</p>}
        {effects.length > 0 && <Terms items={effects} className="dt-consequences" />}
        {scope && <p className="dt-definition">{scope}</p>}
      </div>
      <footer className="pt-deal-foot dt-foot">
        {editing ? <>
          {!terms.errors.length && d.forecasts.filter((f) => f.error).map((f) => <p key={f.error} className="order-error dt-forecast" role="alert" data-testid="deal-forecast"><Amounts text={f.error!} /></p>)}
          {terms.errors.map((e) => <p key={e} className="order-error dt-forecast" role="alert" data-testid="deal-term-error">{e}</p>)}
          {d.engineBlocked && d.countering && <p className="pt-blocked">{d.engineBlocked}</p>}
          {d.countering && <Verdict verdict={terms.errors.length || d.forecasts.some((f) => f.error) ? null : d.verdict} retry={d.retry} />}
          <p className="dt-note" data-testid="answer-note">{d.countering || terms.errors.length ? 'Sending a counter-offer ends their offer.' : 'Change any term to make a counter-offer.'}</p>
          <div className="pt-actions">
            <AnswerButton primary={!priced && !futile} disabled={!!blocked || !d.countering} data-testid="deal-propose" onClick={send}>Send counter-offer</AnswerButton>
            {priced && <AnswerButton primary data-testid="deal-suggest" onClick={takeIt}>What would it take?</AnswerButton>}
            <AnswerButton primary={futile && d.canAcceptTheirs} data-testid="answer-back" onClick={back}>Back to their offer</AnswerButton>
          </div>
        </> : <>
          {accept?.blocked_reason && <p className="pt-blocked" data-testid="answer-blocked">{unitsInside(view, accept).length ? '' : 'Can’t accept now: '}{sentence(accept.blocked_reason)}</p>}
          <UnitsInside view={view} action={accept} />
          <p className="dt-note" data-testid="answer-note">Answer by turn {offer.respond_by}. Sending a counter-offer ends their offer.</p>
          <div className="pt-actions">
            {accept && <AnswerButton primary={!accept.blocked_reason} hotkey="A" disabled={!!accept.blocked_reason} data-testid="answer-accept" onClick={() => answer(accept)}>Accept</AnswerButton>}
            <AnswerButton hotkey="C" primary={!!accept?.blocked_reason} data-testid="answer-counter" onClick={counter}>Counter-offer</AnswerButton>
            {decline && <AnswerButton hotkey="D" data-testid="answer-decline" onClick={() => answer(decline)}>Decline</AnswerButton>}
            <button ref={later} type="button" className="btn quiet at-later" data-testid="answer-later" onClick={decideLater}>Decide later</button>
          </div>
        </>}
      </footer>
    </section></main>
  </Plate>;
}

/** An ally's call to arms on the same card: join their war or decline and keep the Alliance. Nothing to negotiate. */
export function CallTable({ view, call, close }: { view: PlayerView; call: WarCall; close(): void }) {
  const later = useRef<HTMLButtonElement>(null);
  useLayoutEffect(() => { later.current?.focus({ preventScroll: true }); }, [call.id]);
  const orders = useGame((s) => s.orders), humans = useGame((s) => s.humans), errors = useGame((s) => s.errors);
  const planned = withLocalDiplomacy(view, humans, orders, errors);
  const join = answers(view, call.id, true), decline = answers(view, call.id, false);
  const { ended, line } = callOutlook(call, view, planned, false);
  const answer = (a: DiplomaticAction | undefined) => {
    if (!a || a.blocked_reason || tooSoon(call.id)) return;
    markAnswered(call.id);
    close();
    respondToCall(call, a, planned);
  };
  const canJoin = !ended && !!join;
  const inside = unitsInside(view, join).length > 0;
  useAnswerKeys({ a: canJoin ? () => answer(join) : undefined, d: () => answer(decline) });
  const ally = withThe(empireTitle(view, call.ally));
  return <Plate view={view} team={call.ally} mode="deal" label={callHeadline(call, view)} onClose={close}>
    <Top view={view} team={call.ally} kicker="Call to arms" extraFacts={[whereabouts(view, call.ally)]} />
    <main className="at-main"><section className="pt-deal-card dt-card at-card at-call" data-testid="answer-call" aria-labelledby="answer-headline">
      <div className="at-head"><h1 id="answer-headline">{callHeadline(call, view)}</h1></div>
      <div className="dt-scroll"><div className="at-party"><Face view={view} team={call.ally} />
        <div className="at-lines">
          <p className="dt-note">{line ?? `${upperFirst(ally)} declared this war.`}</p>
          {!ended && <Terms items={callLines(call, view, planned)} className="dt-consequences" />}
        </div>
      </div></div>
      <footer className="pt-deal-foot dt-foot">
        {join?.blocked_reason && <p className="pt-blocked" data-testid="answer-blocked">{inside ? '' : 'Can’t join now: '}{sentence(join.blocked_reason)}</p>}
        {!ended && <UnitsInside view={view} action={join} />}
        <p className="dt-note" data-testid="answer-note">Answer by turn {call.respond_by}. If you don’t answer, you decline.</p>
        <div className="pt-actions">
          {canJoin && <AnswerButton primary={!line} hotkey="A" disabled={!!join.blocked_reason} data-testid="answer-accept" onClick={() => answer(join)}>Join {possessiveName(ally)} war</AnswerButton>}
          {decline && <AnswerButton hotkey="D" data-testid="answer-decline" onClick={() => answer(decline)}>Decline</AnswerButton>}
          <button ref={later} type="button" className="btn quiet at-later" data-testid="answer-later" onClick={() => { if (!tooSoon(call.id)) close(); }}>Decide later</button>
        </div>
      </footer>
    </section></main>
  </Plate>;
}
