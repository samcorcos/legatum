// The deal table (Civ 6's two-column trade screen, in Legatum's look): pick the agreement both
// sides sign, put Gold or Gold a turn on either side, and read live whether they would accept.
// "What would it take?" fills in their lowest price. Opened from the leader screen (Make a deal),
// Quick deals (a price) and Offer Peace.
import { useEffect, useRef, useState } from 'react';
import { clampDealGold, clampDealGpt, DEAL_GOLD_STEP, DEAL_GPT_STEP, dealsOn, freeGold, freeGpt, GPT_DEAL_TURNS, MAX_DEAL_GOLD, MAX_DEAL_GPT, offerGoldForecast, offerGptForecast, withDealTerms } from '../deals';
import { queueDiplomacy, relationWith, treatyLabel, withoutOrdersTo } from '../diplomacy';
import { empireTitle } from '../empires';
import { replacesText } from '../offerStatus';
import { firstDealKind, joinWarText, proposeAction, TRADE_TREATIES, unavailableReason } from '../quickTrade';
import { useGame } from '../store';
import { treatyDefinition } from '../treaties';
import type { PlayerView, TeamId, TreatyKind } from '../types';
import { Amounts } from '../ui/Amounts';
import { actionLines, Terms } from '../ui/DiplomacyPanel';
import { acceptsAt, useDealQuote } from '../ui/dealQuotes';
import { GoldStepper } from '../ui/GoldStepper';
import { TreatyEmblem } from '../ui/ringMedallion';
import { armyLine, People, Plate, Top } from './PeaceTalks';
import './dealTable.css';

/** One term on one side of the table: its amount, a stepper and a remove button. */
function Term({ label, value, max, step, onChange, onRemove }: { label: string; value: number; max: number; step: number; onChange(n: number): void; onRemove(): void }) {
  const [text, setText] = useState(String(value));
  const [shown, setShown] = useState(value);
  if (value !== shown) { setShown(value); setText(String(value)); }
  const set = (t: string) => {
    setText(t);
    const n = Math.trunc(Number(t));
    if (n >= 1) onChange(Math.min(max, n));
  };
  return <li className="dt-term" data-testid="deal-term">
    <GoldStepper value={text} onChange={set} onBlur={() => setText(String(value))} max={max} step={step} label={label} />
    <span className="dt-term-unit">{step === DEAL_GPT_STEP ? `Gold a turn, ${GPT_DEAL_TURNS} turns` : 'Gold'}</span>
    <button type="button" className="dt-remove" aria-label={`Remove ${label}`} onClick={onRemove}>×</button>
  </li>;
}

function Side({ title, gold, gpt, onGold, onGpt, testId, startGold, startGpt }: {
  title: string; gold: number; gpt: number; testId: string;
  /** null: that term sits on the other side, so it can't be added here. */
  onGold: ((n: number) => void) | null; onGpt: ((n: number) => void) | null;
  /** What a new term starts at: on your side, no more than you can spare. */
  startGold: number; startGpt: number;
}) {
  return <section className="dt-side" data-testid={testId} aria-label={title}>
    <h2>{title}</h2>
    <ul className="dt-terms">
      {gold > 0 && onGold && <Term label={`${title}: Gold`} value={gold} max={MAX_DEAL_GOLD} step={DEAL_GOLD_STEP} onChange={onGold} onRemove={() => onGold(0)} />}
      {gpt > 0 && onGpt && <Term label={`${title}: Gold a turn`} value={gpt} max={MAX_DEAL_GPT} step={DEAL_GPT_STEP} onChange={onGpt} onRemove={() => onGpt(0)} />}
    </ul>
    {gold <= 0 && gpt <= 0 && <p className="dt-nothing">Nothing yet.</p>}
    <div className="dt-add">
      {gold <= 0 && onGold && <button type="button" className="dt-add-btn" onClick={() => onGold(startGold)}>+ Gold</button>}
      {gpt <= 0 && onGpt && <button type="button" className="dt-add-btn" onClick={() => onGpt(startGpt)}>+ Gold a turn</button>}
    </div>
  </section>;
}

/** Their answer to the terms on the table, from their own price (pillar 5: no guessing). */
function Verdict({ view, team, kind, gold, gpt, quote, retry }: {
  view: PlayerView; team: TeamId; kind: TreatyKind; gold: number; gpt: number;
  quote: ReturnType<typeof useDealQuote>[0]; retry(): void;
}) {
  const name = empireTitle(view, team);
  if (quote.status === 'none') {
    const text = quote.reason === 'human' ? `${name} is a player: they answer for themselves.`
      : quote.reason === 'gpt' ? 'This game can’t price Gold a turn. Remove it to see their answer.'
        : null;
    return text ? <p className="dt-verdict muted" role="status" data-testid="deal-verdict">{text}</p> : null;
  }
  if (quote.status === 'asking') return <p className="dt-verdict muted" role="status" data-testid="deal-verdict">Asking {name}…</p>;
  if (quote.status === 'failed') return <p className="dt-verdict muted" role="status" data-testid="deal-verdict">No reply yet. <button type="button" className="dt-link" onClick={retry}>Ask again</button></p>;
  const q = quote.quote;
  const treaty = treatyLabel(kind);
  if (q.no_answer) return <p className="dt-verdict no" role="status" data-testid="deal-verdict" data-verdict="no">{name} won’t answer any {treaty} offer this turn.</p>;
  if (!q.acceptable) return <p className="dt-verdict no" role="status" data-testid="deal-verdict" data-verdict="no">{name} refuses {treaty} right now, whatever the Gold.</p>;
  const price = q.gold > 0 ? `you pay ${q.gold} Gold` : q.gold < 0 ? `they pay you up to ${-q.gold} Gold` : 'no Gold either way';
  const withGpt = gpt !== 0 ? ', with the Gold a turn on the table' : '';
  if (acceptsAt(q, gold)) {
    return <p className="dt-verdict yes" role="status" data-testid="deal-verdict" data-verdict="yes">
      <span className="dt-mark" aria-hidden="true">✓</span> <strong>{name} accepts these terms.</strong> Their price: {price}{withGpt}.
    </p>;
  }
  return <p className="dt-verdict no" role="status" data-testid="deal-verdict" data-verdict="no">
    <strong>{name} wants more.</strong> They accept if {price}{withGpt}.
  </p>;
}

export function DealTable({ view, team, initialKind, initialGold = 0, initialGpt = 0, close }: {
  view: PlayerView; team: TeamId; initialKind?: TreatyKind | null; initialGold?: number; initialGpt?: number; close(): void;
}) {
  const orders = useGame((s) => s.orders[s.seat] ?? []);
  const [kind, setKind] = useState<TreatyKind | null>(() => {
    const asked = initialKind ? proposeAction(view, team, initialKind) : undefined;
    return asked && !asked.blocked_reason ? initialKind! : firstDealKind(view, team);
  });
  const [gold, setGold] = useState(() => clampDealGold(initialGold));
  const [gpt, setGpt] = useState(() => clampDealGpt(initialGpt));
  const send = useRef<HTMLButtonElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  const [quote, retry] = useDealQuote(view, team, kind, gpt);
  const action = kind ? proposeAction(view, team, kind) : undefined;
  const rest = withoutOrdersTo(view, orders, team);
  const goldForecast = offerGoldForecast(view, gold, rest);
  const gptForecast = offerGptForecast(view, gpt, rest);
  const engineBlocked = !kind ? 'You can’t offer an agreement to them right now.' : action?.blocked_reason ?? (!action ? `${treatyLabel(kind)} is unavailable now.` : null);
  const blocked = engineBlocked ?? goldForecast?.error ?? gptForecast?.error ?? null;
  const name = empireTitle(view, team);
  const deals = dealsOn(view);
  const atWar = relationWith(view, team)?.state === 'War';
  const armies = atWar ? armyLine(view, team) : null;
  useEffect(() => { (blocked ? cancel.current : send.current)?.focus({ preventScroll: true }); }, [team]);

  const takeIt = () => {
    if (quote.status !== 'done' || !quote.quote.acceptable || quote.quote.no_answer) return;
    setGold(clampDealGold(quote.quote.gold));
  };
  const propose = () => {
    if (!action || blocked) return;
    useGame.getState().editOrders((current) => queueDiplomacy(current, withDealTerms(action.order, gold, gpt), view));
    close();
  };
  // What it brings with it: the wars an Alliance joins, its upkeep, the war a Peace ends.
  const consequences = action && !action.blocked_reason ? actionLines(action, view) : [];
  const joins = joinWarText(action, view);
  const replaces = action && !action.blocked_reason ? replacesText(view, orders, action.order) : null;
  const canAsk = quote.status === 'done' && quote.quote.acceptable && !quote.quote.no_answer;
  // The primary follows their answer: What would it take? when they want more, nothing filled when they refuse.
  const answer = quote.status !== 'done' ? null : canAsk ? (acceptsAt(quote.quote, gold) ? 'yes' : 'more') : 'no';
  const proposeTone = answer === 'more' || answer === 'no' ? 'quiet' : 'primary';

  return <Plate view={view} team={team} mode="deal" onClose={close}>
    <Top view={view} team={team} kicker={`Deal with ${name}`} extraFacts={armies ? [armies] : []} />
    <main className="pt-terms-main">
      <People view={view} team={view.team} own />
      <section className="pt-deal-card dt-card" aria-label={`Deal with ${name}`}>
        <div className="dt-scroll">
        <div className="pt-deal-head dt-head">
          <h1>Deal with {name}</h1>
          <p className="pt-deal-sub">You have {freeGold(view, rest)} Gold free · +{freeGpt(view, rest)} a turn</p>
        </div>

        <div className="dt-agreement" role="group" aria-labelledby="dt-agreement-label">
          <span id="dt-agreement-label" className="dt-label">Agreement</span>
          <div className="dt-kinds">
            {TRADE_TREATIES.map((k) => {
              const a = proposeAction(view, team, k);
              const why = !a || a.blocked_reason ? unavailableReason(view, team, k, relationWith(view, team), a) : null;
              if (k === 'OpenBorders' && !deals) return null;
              return <button key={k} type="button" className={`dt-kind${kind === k ? ' on' : ''}`} aria-pressed={kind === k} disabled={!!why}
                title={why ?? undefined} data-testid={`deal-kind-${k}`} onClick={() => setKind(k)}>
                <TreatyEmblem kind={k} size={18} />
                <span>{treatyLabel(k)}</span>
                {why && <small className="dt-kind-why">{why}</small>}
              </button>;
            })}
          </div>
        </div>

        {deals ? <div className="dt-sides">
          <Side title="You give" testId="deal-you-give" gold={Math.max(0, gold)} gpt={Math.max(0, gpt)}
            onGold={gold < 0 ? null : (n) => setGold(n)} onGpt={gpt < 0 ? null : (n) => setGpt(n)}
            startGold={Math.max(1, Math.min(50, freeGold(view, rest)))} startGpt={Math.max(1, Math.min(5, freeGpt(view, rest)))} />
          <Side title={`${name} gives`} testId="deal-they-give" gold={Math.max(0, -gold)} gpt={Math.max(0, -gpt)}
            onGold={gold > 0 ? null : (n) => setGold(-n)} onGpt={gpt > 0 ? null : (n) => setGpt(-n)}
            startGold={50} startGpt={5} />
        </div> : <p className="pt-deal-none">This game has no Gold in deals.</p>}

        {/* What the agreement means comes after the terms you edit. */}
        {kind && <div className="dt-explain">
            {kind && <p className="dt-definition"><strong>{treatyLabel(kind)}:</strong> {treatyDefinition(kind)}</p>}
            {joins && <p className="dt-note" data-testid="join-war">{joins}.</p>}
            {consequences.length > 0 && <Terms items={consequences} className="dt-consequences" />}
        </div>}
        </div>

        <footer className="pt-deal-foot dt-foot">
        {[goldForecast, gptForecast].map((f, i) => f && (f.error
          ? <p key={i} className="order-error dt-forecast" role="alert" data-testid="deal-forecast"><Amounts text={f.error} /></p>
          : <p key={i} className={`dt-forecast ${f.tone}`} data-testid="deal-forecast"><Amounts text={f.text} /></p>))}

        {kind && !engineBlocked && <Verdict view={view} team={team} kind={kind} gold={gold} gpt={gpt} quote={quote} retry={retry} />}
          {engineBlocked && <p className="pt-blocked">{engineBlocked}</p>}
          {replaces && <p className="dt-note" data-testid="deal-replaces">{replaces}</p>}
          <div className="pt-actions">
            <button ref={cancel} className="btn quiet" onClick={close}>Cancel</button>
            {deals && <button type="button" className={`btn ${answer === 'more' ? 'primary' : 'quiet'}`} data-testid="deal-suggest" disabled={!canAsk} onClick={takeIt}>What would it take?</button>}
            <button ref={send} className={`btn ${proposeTone}`} data-testid="deal-propose" disabled={!!blocked} onClick={propose}>Propose deal</button>
          </div>
          {action && !engineBlocked && <p className="pt-deal-window">Sent when you end the turn. {name} has up to 3 turns to answer; if they accept, it starts on turn {action.effective_turn}.</p>}
        </footer>
      </section>
      <People view={view} team={team} />
    </main>
  </Plate>;
}

/** The text for a filled-in price, as Quick deals and the leader screen say it. */
export const priceText = (gold: number): string => gold > 0 ? `−${gold} Gold` : gold < 0 ? `+${-gold} Gold` : 'Free';
