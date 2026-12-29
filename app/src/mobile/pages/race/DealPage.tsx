// The deal table as a phone page (docs/design/phone-native/02-spec.md, section 11; prototype screen `deal`): the
// agreement as chips across the top, `You give` and `<empire> gives` stacked, each a list of terms with a stepper and
// ×, and `+` chips to add terms, with what a term means under it. The dock matches the iPhone app's (`NativeDeals.swift`):
// their answer, at most two terms that can't go, when it starts, then `Offer deal`, the one filled button. Only when they
// want more does `What would it take?` show, filled, with a quiet `Offer deal` beside it. A doomed offer (they refuse, or
// want more Gold than you have) leaves `Offer deal` quiet under the red answer; when countering, a filled `Back to their
// offer` sits beside it. When they would take less than you put on the
// table, or pay you, a quiet `Use their price` sits beside it. The draft, the answer and the forecasts are
// `dealDraft.ts`, shared with the desktop plate.
import { useEffect, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import { resourceArtUrl } from '../../../icons';
import { clampDealGold, DEAL_GOLD_STEP, DEAL_GPT_STEP, FOOD_DEAL_TURNS, MAX_DEAL_GOLD, MAX_DEAL_GPT, RESOURCE_DEAL_TURNS, type DealForecast } from '../../../deals';
import { dealName, dealSubject, kindReasons, useDealDraft, type AddableResource, type SideFood, type SideResource } from '../../../dealDraft';
import { relationWith, treatyLabel } from '../../../diplomacy';
import { agreeLines, goldTerm } from '../../../diplomacyTerms';
import { empireMembers } from '../../../empires';
import { continuingWars } from '../../../peaceScope';
import { feel } from '../../../feel';
import { treatyDefinition } from '../../../treaties';
import type { Faction, PeaceProposal, PlayerView, Resource, ResourceTerm, TeamId, TreatyKind } from '../../../types';
import { Icon } from '../../../ui/index';
import { PageNav, Portrait, TreatyMark } from './parts';
import { SettlementPage } from './SettlementPage';
import { answerWindow, askFront, settlementFront, warFront } from '../../../limitedWars';
import { useGame } from '../../../store';

/** What would it take? and Use their price put Offer deal under the finger that tapped them: it ignores taps for this long after. */
const SWAP_GUARD_MS = 400;

/** The first `n` sentences of a definition: the phone shows the rule, the Guide the rest. */
export const firstSentences = (text: string, n = 2) => text.split(/(?<=[.!?])\s+/).slice(0, n).join(' ');

type DealPageProps = {
  view: PlayerView; team: TeamId; kind?: TreatyKind | null; gold?: number; gpt?: number; resources?: ResourceTerm[];
  /** Their open offer to you: the page opens on its terms, and sending changed ones is a counter-offer that ends it. */
  offer?: PeaceProposal; onClose: (sent: boolean) => void;
};
/** Limited wars: while a city is occupied, Peace is about cities, on its own page. */
export function DealPage(props: DealPageProps) {
  const front = settlementFront(props.view, props.team, props.offer);
  // With no city occupied you may still ask for one. The page opens there on a demand already queued.
  const [asking, setAsking] = useState(() => { const s = useGame.getState(); return (s.orders[s.seat] ?? []).some((o) => o.type === 'ProposeSettlement' && o.to === props.team && o.cities.length > 0); });
  const open = askFront(props.view, props.team);
  if (front) return <SettlementPage view={props.view} front={front} offer={props.offer} onClose={props.onClose} />;
  return open && asking ? <SettlementPage view={props.view} front={open} offer={props.offer} onClose={props.onClose} onBack={() => setAsking(false)} />
    : <TermsPage {...props} ask={open && (() => setAsking(true))} />;
}

function TermsPage({ view, team, kind, gold, gpt, resources, offer: theirs, onClose, ask }: DealPageProps & { ask?: () => void }) {
  const d = useDealDraft(view, team, { kind, gold, gpt, resources, offer: theirs });
  const name = dealName(view, team);
  const they = dealSubject(view, team);
  const title = theirs ? 'Your counter-offer' : `Deal with ${name}`;
  // Their own terms still on the table: nothing to send yet.
  const unchanged = !!theirs && !d.countering;
  useEffect(() => { feel.sheet(); }, []);
  const page = useRef<HTMLElement>(null), offerButton = useRef<HTMLButtonElement>(null);
  const takenAt = useRef(-Infinity);
  const offer = () => {
    if (performance.now() - takenAt.current < SWAP_GUARD_MS) return;
    if (d.propose()) { feel.queue(); onClose(true); }
  };
  const takeIt = () => {
    takenAt.current = performance.now();
    // The tapped button goes away: focus passes to Offer deal, or to the page while another term still blocks it.
    flushSync(() => d.takeIt());
    (offerButton.current?.disabled ? page : offerButton).current?.focus({ preventScroll: true });
    feel.select();
  };
  const atWar = relationWith(view, team)?.state === 'War';
  // Peace is a chip only while at War: at Peace or allied it can't be offered, and saying so is noise.
  const kinds = d.kinds.filter((k) => k.kind !== 'Peace' || atWar);
  // Countering a Peace: nothing else can be agreed first, so there is no agreement to choose.
  const peaceOnly = theirs?.kind === 'Peace';
  // Why an agreement can't be offered, once per reason: at War every one but Peace has the same.
  const whyLines = kindReasons(kinds).map((r) => r.text);
  // Their price is more Gold than you have: What would it take? can't meet it, so it isn't shown.
  const short = d.overBudget && d.price !== null;
  const more = d.answer === 'more' && !short && !d.bestIsTheirs;
  // They would take less than you put on the table, or pay you: the quiet button beside Offer deal sets their price.
  const usePrice = !unchanged && d.deals && d.goldBoth && !d.engineBlocked && !short && d.answer === 'yes' && d.price !== null && clampDealGold(d.price) < d.gold;
  // Their yes reads green only while the offer can go: a forecast error (more Gold than you have) speaks instead.
  const verdict = unchanged || (d.verdict?.tone === 'yes' && d.blocked) ? null : d.verdict;
  const shortText = short ? `${they} want ${d.price!.toLocaleString('en-US')} Gold from you; you have ${d.freeGold.toLocaleString('en-US')}.` : null;
  const doomed = short || d.answer === 'no' || d.bestIsTheirs;
  const errors = [...new Set(d.forecasts.flatMap((f) => f.error ?? []))].slice(0, 2);
  const sent = d.action && !d.blocked && !unchanged;
  const front = d.kind === 'Peace' ? warFront(view, team) : undefined;
  // What a screen reader hears on Offer deal: why it is quiet or greyed, then when it is sent and answered.
  const hint = [d.blocked ?? (doomed ? shortText ?? [d.verdict?.strong, d.verdict?.text].filter(Boolean).join(' ') : null),
    sent && `Sent when you end the turn${front ? `. ${answerWindow(front, name)}` : `; ${name} answer within 3 turns.`} If they accept, it can start on turn ${d.action!.effective_turn}.`].filter(Boolean).join(' ');
  const definition = d.kind ? treatyDefinition(d.kind) : null;
  // A Peace says only what it ends, and that your other wars go on (the Guide names them).
  const peaceNote = d.action ? new Set(agreeLines(d.action, view).map((t) => t.text)) : new Set<string>();
  const consequences = d.consequences.filter((t) => !peaceNote.has(t.text));
  const otherWars = d.kind === 'Peace' && continuingWars(view, view.team, team).length > 0;
  const face = (t: TeamId): Faction | undefined => (t === view.team ? view.players.find((p) => p.id === view.me)?.faction : empireMembers(view, t)[0]?.faction);
  return <section ref={page} tabIndex={-1} className="m-rpage m-deal" role="dialog" aria-label={title} data-testid="deal-page" data-game-overlay="">
    <PageNav title={title} onBack={() => onClose(false)} backLabel={theirs ? 'Back to their offer' : 'Close the deal'} />
    <div className="m-vr-body">
      {theirs && <p className="m-dl-theirs" data-testid="deal-theirs">{they} offer: {[`${treatyLabel(theirs.kind)}.`, ...goldTerm(theirs, view).map((t) => t.text)].join(' ')}</p>}
      {!peaceOnly && <div className="m-chips m-dl-kinds" role="group" aria-label="Agreement">
        {kinds.map(({ kind: k, why }) => <button key={k} type="button" className={`m-chip${d.kind === k ? ' on' : ''}`} aria-pressed={d.kind === k} disabled={!!why}
          data-testid={`deal-kind-${k}`} onClick={() => { d.setKind(k); feel.select(); }}>
          <TreatyMark kind={k} size={16} />{treatyLabel(k)}
        </button>)}
      </div>}
      {!peaceOnly && whyLines.length > 0 && <p className="m-vr-why" data-testid="deal-kinds-why">{whyLines.join(' ')}</p>}
      {d.engineBlocked && !(atWar && whyLines.length && d.kind !== 'Peace') && <p className="m-vr-why" data-testid="deal-blocked">{d.engineBlocked}</p>}
      {ask && d.kind === 'Peace' && <div className="m-chips m-dl-add"><button type="button" className="m-chip" data-testid="deal-ask-city" onClick={() => { ask(); feel.select(); }}>+ Ask for a city</button></div>}
      {d.deals ? <>
        <Side title="You give" treaty={!!d.kind && d.kind !== 'Trade'} faction={face(view.team)} testId="deal-you-give" food={d.ourFood} gold={Math.max(0, d.gold)} gpt={Math.max(0, d.gpt)} resources={d.ours} addable={d.ourAddable} goldForecast={d.goldForecast} gptForecast={d.gptForecast}
          onGold={d.gold < 0 || (!d.gold && (!d.goldBoth || (!d.connected && d.kind !== 'Peace'))) ? null : (n) => d.setGold(n)} onGpt={d.gpt < 0 || (!d.gpt && (!d.goldBoth || (!d.connected))) ? null : (n) => d.setGpt(n)} onResource={(r, n) => d.setResource(r, n)}
          startGold={Math.max(1, Math.min(50, d.freeGold))} startGpt={Math.max(1, Math.min(5, d.freeGpt))}
          note={d.goldBoth ? `You have ${d.freeGold.toLocaleString('en-US')} Gold to spend${d.freeGpt > 0 ? ` · +${d.freeGpt} a turn` : ''}` : undefined} />
        <Side title={`${they} give`} treaty={!!d.kind && d.kind !== 'Trade'} faction={face(team)} testId="deal-they-give" food={d.theirFood} gold={Math.max(0, -d.gold)} gpt={Math.max(0, -d.gpt)} resources={d.theirs} addable={d.theirAddable} goldForecast={d.goldForecast} gptForecast={d.gptForecast}
          onGold={d.gold > 0 || (!d.gold && (!d.goldBoth || (!d.connected && d.kind !== 'Peace'))) ? null : (n) => d.setGold(-n)} onGpt={d.gpt > 0 || (!d.gpt && (!d.goldBoth || (!d.connected))) ? null : (n) => d.setGpt(-n)} onResource={(r, n) => d.setResource(r, -n)}
          startGold={50} startGpt={5} />
      </> : <p className="m-vr-why">Gold trades are off in this game.</p>}
      {d.kind && <div className="m-dl-explain">
        {definition && <p><b>{treatyLabel(d.kind)}:</b> {firstSentences(definition)}</p>}
        {d.kind === 'Peace' && d.action && !d.action.blocked_reason && <p data-testid="deal-peace-scope">Ends only your war with {name}.{otherWars ? ' Your other wars continue.' : ''}</p>}
        {d.joins && <p data-testid="join-war">{d.joins}.</p>}
        {consequences.length > 0 && <ul className="m-offer-terms">
          {consequences.map((t) => <li key={t.text} className={t.tone}><span aria-hidden="true">{t.tone === 'cost' ? '−' : t.tone === 'gain' ? '+' : '·'}</span>{t.text}</li>)}
        </ul>}
      </div>}
      {d.replaces && !theirs && <p className="m-vr-why" data-testid="deal-replaces">{d.replaces}</p>}
    </div>
    <footer className="m-vr-dock m-dl-dock">
      {short && !unchanged ? <p className="m-dl-verdict no" role="status" data-testid="deal-verdict" data-verdict="short">{shortText}</p>
        : verdict && <p className={`m-dl-verdict ${verdict.tone}`} role="status" data-testid="deal-verdict" data-verdict={verdict.tone === 'muted' ? undefined : verdict.tone}>
          {verdict.tone === 'yes' && <Icon name="ui-check" size={14} className="m-vr-check" />}
          {verdict.strong && <b>{verdict.strong} </b>}{verdict.text}
          {verdict.retry && <> <button type="button" className="m-link" onClick={d.retry}>Ask again</button></>}
        </p>}
      {errors.map((e) => <p key={e} className="m-dl-line error" role="alert" data-testid="deal-error">{e}</p>)}
      {sent && !doomed && !theirs && <p className="m-dl-when">If accepted, can start on turn {d.action!.effective_turn}.</p>}
      {theirs && <p className="m-dl-when" data-testid="deal-ends-theirs">{unchanged ? 'Change any term to make a counter-offer.' : 'Sending a counter-offer ends their offer.'}</p>}
      <div className="m-vr-dock-row">
        {usePrice && <button type="button" className="m-btn grow" data-testid="deal-use-price" onClick={takeIt}>Use their price</button>}
        <button type="button" className={`m-btn grow${(more && !unchanged) || doomed || d.blocked || unchanged ? '' : ' pri'}`} data-testid="deal-propose" disabled={!!d.blocked || unchanged} aria-describedby="deal-hint" ref={offerButton}
          onKeyDown={(e) => { if (e.repeat) e.preventDefault(); }} onClick={offer}>{theirs ? 'Send counter-offer' : 'Offer deal'}</button>
        {theirs && !unchanged && doomed && <button type="button" className={`m-btn grow${d.canAcceptTheirs ? ' pri' : ''}`} data-testid="deal-back-to-offer" onClick={() => onClose(false)}>Back to their offer</button>}
        {d.deals && more && !unchanged && <button type="button" className="m-btn grow pri" data-testid="deal-suggest" onClick={takeIt}>What would it take?</button>}
      </div>
      <span id="deal-hint" hidden>{hint}</span>
    </footer>
  </section>;
}

function Side({ title, faction, testId, gold, gpt, food, resources, addable, goldForecast, gptForecast, onGold, onGpt, onResource, startGold, startGpt, note, treaty }: {
  title: string; faction?: Faction; testId: string; gold: number; gpt: number; food?: SideFood; resources: SideResource[]; addable: AddableResource[];
  goldForecast: DealForecast | null; gptForecast: DealForecast | null;
  /** null: that term sits on the other side, so it can't be added here. */
  onGold: ((n: number) => void) | null; onGpt: ((n: number) => void) | null; onResource: (r: Resource, n: number) => void;
  startGold: number; startGpt: number; note?: string;
  /** The agreement itself is on the table, so an empty side isn't "Nothing". */ treaty: boolean;
}) {
  const empty = gold <= 0 && gpt <= 0 && !food?.amount && resources.length === 0;
  return <section className="m-dl-side" data-testid={testId} aria-label={title}>
    <h2 className="m-vr-sec m-dl-head"><Portrait faction={faction} size={28} />{title}</h2>
    <ul className="m-rows">
      {gold > 0 && onGold && <Term label={`${title}: Gold`} unit="Gold" value={gold} max={MAX_DEAL_GOLD} step={DEAL_GOLD_STEP} forecast={goldForecast} onChange={onGold} />}
      {gpt > 0 && onGpt && <Term label={`${title}: Gold a turn`} unit="Gold a turn" value={gpt} max={MAX_DEAL_GPT} step={DEAL_GPT_STEP} forecast={gptForecast} onChange={onGpt} />}
      {food && food.amount > 0 && <Term label={`${title}: Food a turn`} unit={`Food a turn, ${FOOD_DEAL_TURNS} turns`} value={food.amount} max={food.max} step={1} food forecast={food.forecast} onChange={food.setAmount} />}
      {resources.map((r) => <Term key={r.resource} label={`${title}: ${r.resource}`} unit={`${r.resource}, ${RESOURCE_DEAL_TURNS} turns`} value={r.amount} max={r.max} step={1}
        resource={r.resource} forecast={r.forecast} onChange={(n) => onResource(r.resource, n)} />)}
      {empty && !treaty && <li className="m-dl-nothing">Nothing yet.</li>}
    </ul>
    {note && <p className="m-mut m-dl-note">{note}</p>}
    <div className="m-chips m-dl-add">
      {gold <= 0 && onGold && <button type="button" className="m-chip" data-testid={`${testId}-add-gold`} onClick={() => { onGold(startGold); feel.select(); }}>+ Gold</button>}
      {food && !food.amount && <button type="button" className="m-chip" data-testid={`${testId}-add-food`} onClick={() => { food.setAmount(1); feel.select(); }}>+ Food a turn{food.spare !== undefined && ` (${food.spare} spare)`}</button>}
      {gpt <= 0 && onGpt && <button type="button" className="m-chip" onClick={() => { onGpt(startGpt); feel.select(); }}>+ Gold a turn</button>}
      {addable.map((r) => <button key={r.resource} type="button" className="m-chip" data-testid={`deal-add-${r.resource.toLowerCase()}`} onClick={() => { onResource(r.resource, 1); feel.select(); }}>
        + {r.resource} ({r.spare} spare)
      </button>)}
    </div>
  </section>;
}

/** One term: what it is, − amount +, × to take it off the table (0 removes it), and what it means under it. */
function Term({ label, unit, value, max, step, resource, food, forecast, onChange }: { label: string; unit: string; value: number; max: number; step: number; resource?: Resource; food?: boolean; forecast?: DealForecast | null; onChange(n: number): void }) {
  const art = resource ? resourceArtUrl(resource, 32) : null;
  return <li className="m-dl-term" data-testid="deal-term">
    <span className="m-dl-unit">{art ? <img src={art} alt="" width={20} height={20} /> : <Icon name={food ? "yield-food" : "yield-gold"} size={18} />}{unit}</span>
    <span className="m-stepper m-dl-stepper" role="group" aria-label={label}>
      <button type="button" className="m-x" aria-label={`${step} less`} disabled={value <= 1} onClick={() => { onChange(Math.max(1, value - step)); feel.select(); }}><b>−</b></button>
      <b className="m-dl-amount" data-testid="deal-amount">{value}</b>
      <button type="button" className="m-x" aria-label={`${step} more`} disabled={value >= max} onClick={() => { onChange(Math.min(max, value + step)); feel.select(); }}><b>+</b></button>
    </span>
    <button type="button" className="m-x m-dl-remove" aria-label={`Remove ${label}`} onClick={() => { onChange(0); feel.select(); }}><Icon name="ui-cross" size={14} /></button>
    {forecast && <p className={`m-dl-line ${forecast.tone}`} data-testid="deal-forecast">{forecast.text}</p>}
  </li>;
}
