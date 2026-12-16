// The deal table (Civ 6's two-column trade screen, in Legatum's look): pick the agreement both
// sides sign, put Gold, Gold a turn, or strategic resources on either side, and read live whether
// they would accept. "What would it take?" fills in their lowest price. Opened from the leader
// screen (Make a deal), Quick deals (a price) and Offer Peace.
import { useEffect, useRef, useState } from 'react';
import {
  clampDealGold,
  clampDealGpt,
  clampDealResource,
  DEAL_GOLD_STEP,
  DEAL_GPT_STEP,
  dealsOn,
  freeExportableResource,
  freeGold,
  freeGpt,
  GPT_DEAL_TURNS,
  MAX_DEAL_GOLD,
  MAX_DEAL_GPT,
  mutuallyRevealedResources,
  offerGoldForecast,
  offerGptForecast,
  offerResourcesForecast,
  RESOURCE_DEAL_TURNS,
  theirExportableResource,
  withDealTerms,
} from '../deals';
import { queueDiplomacy, relationWith, treatyLabel, withoutOrdersTo } from '../diplomacy';
import { empireTitle } from '../empires';
import { replacesText } from '../offerStatus';
import { DEAL_KINDS, firstDealKind, joinWarText, proposeAction, unavailableReason } from '../quickTrade';
import { useGame } from '../store';
import { treatyDefinition } from '../treaties';
import type { PlayerView, Resource, ResourceTerm, TeamId, TreatyKind } from '../types';
import { Amounts } from '../ui/Amounts';
import { actionLines, Terms } from '../ui/DiplomacyPanel';
import { acceptsAt, useDealQuote } from '../ui/dealQuotes';
import { GoldStepper } from '../ui/GoldStepper';
import { TreatyEmblem } from '../ui/ringMedallion';
import { armyLine, People, Plate, Top } from './PeaceTalks';
import './dealTable.css';
import { keepNameTogether } from '../ui/nameWrap';

interface SideResource {
  resource: Resource;
  amount: number;
  max: number;
}

interface AddableResource {
  resource: Resource;
  spare: number;
}

/** One term on one side of the table: its amount, a stepper and a remove button. */
function Term({ label, unit, value, max, step, resource, onChange, onRemove }: {
  label: string; unit: string; value: number; max: number; step: number; resource?: Resource; onChange(n: number): void; onRemove(): void;
}) {
  const [text, setText] = useState(String(value));
  const [shown, setShown] = useState(value);
  if (value !== shown) { setShown(value); setText(String(value)); }
  const set = (t: string) => {
    setText(t);
    const n = Math.trunc(Number(t));
    if (n >= 1) onChange(Math.min(max, n));
  };
  return <li className="dt-term" data-testid="deal-term">
    <GoldStepper value={text} onChange={set} onBlur={() => setText(String(value))} max={max} step={step} label={label} resource={resource} />
    <span className="dt-term-unit">{unit}</span>
    <button type="button" className="dt-remove" aria-label={`Remove ${label}`} onClick={onRemove}>×</button>
  </li>;
}

function Side({ title, gold, gpt, resources, addableResources, onGold, onGpt, onResource, testId, startGold, startGpt }: {
  title: string; gold: number; gpt: number; testId: string;
  resources: SideResource[];
  addableResources: AddableResource[];
  /** null: that term sits on the other side, so it can't be added here. */
  onGold: ((n: number) => void) | null; onGpt: ((n: number) => void) | null;
  onResource: (resource: Resource, amount: number) => void;
  /** What a new term starts at: on your side, no more than you can spare. */
  startGold: number; startGpt: number;
}) {
  const empty = gold <= 0 && gpt <= 0 && resources.length === 0;
  return <section className="dt-side" data-testid={testId} aria-label={title}>
    <h2>{title}</h2>
    <ul className="dt-terms">
      {gold > 0 && onGold && <Term label={`${title}: Gold`} unit="Gold" value={gold} max={MAX_DEAL_GOLD} step={DEAL_GOLD_STEP} onChange={onGold} onRemove={() => onGold(0)} />}
      {gpt > 0 && onGpt && <Term label={`${title}: Gold a turn`} unit={`Gold a turn, ${GPT_DEAL_TURNS} turns`} value={gpt} max={MAX_DEAL_GPT} step={DEAL_GPT_STEP} onChange={onGpt} onRemove={() => onGpt(0)} />}
      {resources.map((r) => (
        <Term
          key={r.resource}
          label={`${title}: ${r.resource}`}
          unit={`${r.resource}, ${RESOURCE_DEAL_TURNS} turns`}
          value={r.amount}
          max={r.max}
          step={1}
          resource={r.resource}
          onChange={(n) => onResource(r.resource, n)}
          onRemove={() => onResource(r.resource, 0)}
        />
      ))}
    </ul>
    {empty && <p className="dt-nothing">Nothing yet.</p>}
    <div className="dt-add">
      {gold <= 0 && onGold && <button type="button" className="dt-add-btn" onClick={() => onGold(startGold)}>+ Gold</button>}
      {gpt <= 0 && onGpt && <button type="button" className="dt-add-btn" onClick={() => onGpt(startGpt)}>+ Gold a turn</button>}
      {addableResources.map((r) => (
        <button key={r.resource} type="button" className="dt-add-btn dt-add-res" data-testid={`deal-add-${r.resource.toLowerCase()}`} onClick={() => onResource(r.resource, 1)}>
          + {r.resource} <span className="dt-spare">({r.spare} spare)</span>
        </button>
      ))}
    </div>
  </section>;
}

/** Their answer to the terms on the table, from their own price (pillar 5: no guessing). */
function Verdict({ view, team, kind, gold, gpt, hasResources, quote, retry }: {
  view: PlayerView; team: TeamId; kind: TreatyKind; gold: number; gpt: number; hasResources: boolean;
  quote: ReturnType<typeof useDealQuote>[0]; retry(): void;
}) {
  const name = empireTitle(view, team);
  if (kind === 'Trade' && gold === 0 && gpt === 0 && !hasResources) {
    return <p className="dt-verdict muted" role="status" data-testid="deal-verdict">Add Gold, Gold a turn, or a strategic resource to see their price.</p>;
  }
  if (quote.status === 'none') {
    const text = quote.reason === 'human' ? `${name} is a player: they answer for themselves.`
      : quote.reason === 'unsupported' ? `Live price quotes aren’t available for ${name} in this mode.`
        : quote.reason === 'gpt' ? 'This game can’t price Gold a turn. Remove it to see their answer.'
          : quote.reason === 'resources' ? 'This game can’t price strategic resources or Trade deals here.'
          : null;
    return text ? <p className="dt-verdict muted" role="status" data-testid="deal-verdict">{text}</p> : null;
  }
  if (quote.status === 'asking') return <p className="dt-verdict muted" role="status" data-testid="deal-verdict">Asking {name}…</p>;
  if (quote.status === 'failed') return <p className="dt-verdict muted" role="status" data-testid="deal-verdict">No reply yet. <button type="button" className="dt-link" onClick={retry}>Ask again</button></p>;
  const q = quote.quote;
  const treaty = treatyLabel(kind);
  if (q.no_answer) return <p className="dt-verdict no" role="status" data-testid="deal-verdict" data-verdict="no">{name} won’t answer any {treaty} offer this turn.</p>;
  if (!q.acceptable) {
    return <p className="dt-verdict no" role="status" data-testid="deal-verdict" data-verdict="no">
      {q.reason
        ? <><strong>{name} refuses {treaty} right now.</strong> {q.reason}</>
        : `${name} won’t take ${treaty} on these terms right now.`}
    </p>;
  }
  const price = q.gold > 0 ? `you pay ${q.gold} Gold` : q.gold < 0 ? `they pay you up to ${-q.gold} Gold` : 'no Gold either way';
  const withTerms = hasResources
    ? ', with the terms on the table'
    : gpt !== 0 ? ', with the Gold a turn on the table' : '';
  if (acceptsAt(q, gold)) {
    return <p className="dt-verdict yes" role="status" data-testid="deal-verdict" data-verdict="yes">
      <span className="dt-mark" aria-hidden="true">✓</span> <strong>{name} would accept these terms now.</strong> Their price: {price}{withTerms}.
    </p>;
  }
  return <p className="dt-verdict no" role="status" data-testid="deal-verdict" data-verdict="no">
    <strong>{name} wants more.</strong> They accept if {price}{withTerms}.
  </p>;
}

function normalizeInitialResources(list: readonly ResourceTerm[] | undefined): ResourceTerm[] {
  if (!list?.length) return [];
  return list
    .map((t) => ({ resource: t.resource, amount: clampDealResource(t.amount) }))
    .filter((t) => t.amount !== 0);
}

export function DealTable({ view, team, initialKind, initialGold = 0, initialGpt = 0, initialResources, close }: {
  view: PlayerView; team: TeamId; initialKind?: TreatyKind | null; initialGold?: number; initialGpt?: number; initialResources?: ResourceTerm[]; close(): void;
}) {
  const orders = useGame((s) => s.orders[s.seat] ?? []);
  const [kind, setKind] = useState<TreatyKind | null>(() => {
    const asked = initialKind ? proposeAction(view, team, initialKind) : undefined;
    return asked && !asked.blocked_reason ? initialKind! : firstDealKind(view, team);
  });
  const [gold, setGold] = useState(() => clampDealGold(initialGold));
  const [gpt, setGpt] = useState(() => clampDealGpt(initialGpt));
  const [resources, setResources] = useState<ResourceTerm[]>(() => normalizeInitialResources(initialResources));
  const send = useRef<HTMLButtonElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  const [quote, retry] = useDealQuote(view, team, kind, gpt, resources);
  const action = kind ? proposeAction(view, team, kind) : undefined;
  const rest = withoutOrdersTo(view, orders, team);
  const goldForecast = offerGoldForecast(view, gold, rest);
  const gptForecast = offerGptForecast(view, gpt, rest);
  const resForecasts = offerResourcesForecast(view, team, resources, rest);
  const emptyTradeError = kind === 'Trade' && gold === 0 && gpt === 0 && resources.length === 0
    ? 'Add Gold, Gold a turn, or a strategic resource to propose a Trade deal.'
    : null;
  const engineBlocked = !kind ? 'You can’t offer an agreement to them right now.' : action?.blocked_reason ?? (!action ? `${treatyLabel(kind)} is unavailable now.` : null);
  const blocked = engineBlocked ?? emptyTradeError ?? goldForecast?.error ?? gptForecast?.error ?? resForecasts.find((f) => f.error)?.error ?? null;
  const name = empireTitle(view, team);
  const deals = dealsOn(view);
  const atWar = relationWith(view, team)?.state === 'War';
  const armies = atWar ? armyLine(view, team) : null;
  useEffect(() => { (blocked ? cancel.current : send.current)?.focus({ preventScroll: true }); }, [team]);

  const setResourceAmount = (resource: Resource, signedAmount: number) => {
    const clamped = clampDealResource(signedAmount);
    setResources((prev) => {
      const next = prev.filter((t) => t.resource !== resource);
      if (clamped !== 0) next.push({ resource, amount: clamped });
      return next;
    });
  };

  const revealed = deals ? mutuallyRevealedResources(view, team, resources) : [];
  const inDeal = new Set(resources.map((t) => t.resource));
  const ourResources: SideResource[] = resources
    .filter((t) => t.amount > 0)
    .map((t) => ({ resource: t.resource, amount: t.amount, max: Math.max(t.amount, freeExportableResource(view, rest, t.resource), 1) }));
  const theirResources: SideResource[] = resources
    .filter((t) => t.amount < 0)
    .map((t) => {
      const otherTerms = resources.filter((x) => x.resource !== t.resource);
      return { resource: t.resource, amount: -t.amount, max: Math.max(-t.amount, theirExportableResource(view, team, t.resource, otherTerms), 1) };
    });
  const ourAddable: AddableResource[] = revealed
    .filter((r) => !inDeal.has(r))
    .map((r) => ({ resource: r, spare: freeExportableResource(view, rest, r) }))
    .filter((r) => r.spare > 0);
  const theirAddable: AddableResource[] = revealed
    .filter((r) => !inDeal.has(r))
    .map((r) => ({ resource: r, spare: theirExportableResource(view, team, r, resources) }))
    .filter((r) => r.spare > 0);

  const takeIt = () => {
    if (quote.status !== 'done' || !quote.quote.acceptable || quote.quote.no_answer) return;
    setGold(clampDealGold(quote.quote.gold));
  };
  const propose = () => {
    if (!action || blocked) return;
    useGame.getState().editOrders((current) => queueDiplomacy(current, withDealTerms(action.order, gold, gpt, resources), view));
    close();
  };
  // What it brings with it: the wars an Alliance joins, its upkeep, the war a Peace ends.
  const consequences = action && !action.blocked_reason ? actionLines(action, view) : [];
  const joins = joinWarText(action, view);
  const queuedSameKindTrade = action && kind === 'Trade'
    ? orders.find((o) => o.type === 'ProposeTreaty' && o.to === team && o.kind === 'Trade')
    : undefined;
  const currentTermsKey = `${gold}:${gpt}:${[...resources].sort((a, b) => a.resource.localeCompare(b.resource)).map((t) => `${t.resource}=${t.amount}`).join(',')}`;
  const queuedTermsKey = queuedSameKindTrade && queuedSameKindTrade.type === 'ProposeTreaty'
    ? `${queuedSameKindTrade.gold ?? 0}:${queuedSameKindTrade.gold_per_turn ?? 0}:${[...(queuedSameKindTrade.resources ?? [])].sort((a, b) => a.resource.localeCompare(b.resource)).map((t) => `${t.resource}=${t.amount}`).join(',')}`
    : null;
  const replaces = action && !action.blocked_reason
    ? (replacesText(view, orders, action.order) ?? (queuedTermsKey !== null && queuedTermsKey !== currentTermsKey ? 'Replaces your queued Trade offer' : null))
    : null;
  const supplyError = resForecasts.some((f) => !!f.error);
  const canAsk = quote.status === 'done' && quote.quote.acceptable && !quote.quote.no_answer && !emptyTradeError && !supplyError;
  // The primary follows their answer: What would it take? when they want more, nothing filled when they refuse.
  const answer = quote.status !== 'done' || supplyError ? null : canAsk ? (acceptsAt(quote.quote, gold) ? 'yes' : 'more') : 'no';
  const proposeTone = answer === 'more' || answer === 'no' ? 'quiet' : 'primary';

  return <Plate view={view} team={team} mode="deal" onClose={close}>
    <Top view={view} team={team} kicker={`Deal with ${keepNameTogether(name)}`} extraFacts={armies ? [armies] : []} />
    <main className="pt-terms-main">
      <People view={view} team={view.team} own />
      <section className="pt-deal-card dt-card" aria-label={`Deal with ${name}`}>
        <div className="dt-scroll">
        <div className="pt-deal-head dt-head">
          <h1>Deal with {keepNameTogether(name)}</h1>
          <p className="pt-deal-sub">You have {freeGold(view, rest)} Gold free · +{freeGpt(view, rest)} a turn</p>
        </div>

        <div className="dt-agreement" role="group" aria-labelledby="dt-agreement-label">
          <span id="dt-agreement-label" className="dt-label">Agreement</span>
          <div className="dt-kinds">
            {DEAL_KINDS.map((k) => {
              if ((k === 'OpenBorders' || k === 'Trade') && !deals) return null;
              const a = proposeAction(view, team, k);
              const why = !a || a.blocked_reason ? unavailableReason(view, team, k, relationWith(view, team), a) : null;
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
            resources={ourResources} addableResources={ourAddable}
            onGold={gold < 0 ? null : (n) => setGold(n)} onGpt={gpt < 0 ? null : (n) => setGpt(n)}
            onResource={(r, n) => setResourceAmount(r, n)}
            startGold={Math.max(1, Math.min(50, freeGold(view, rest)))} startGpt={Math.max(1, Math.min(5, freeGpt(view, rest)))} />
          <Side title={`${name} gives`} testId="deal-they-give" gold={Math.max(0, -gold)} gpt={Math.max(0, -gpt)}
            resources={theirResources} addableResources={theirAddable}
            onGold={gold > 0 ? null : (n) => setGold(-n)} onGpt={gpt > 0 ? null : (n) => setGpt(-n)}
            onResource={(r, n) => setResourceAmount(r, -n)}
            startGold={50} startGpt={5} />
        </div> : <p className="pt-deal-none">Gold trades are off in this game.</p>}

        {/* What the agreement means comes after the terms you edit. */}
        {kind && <div className="dt-explain">
            {kind && <p className="dt-definition"><strong>{treatyLabel(kind)}:</strong> {treatyDefinition(kind)}</p>}
            {joins && <p className="dt-note" data-testid="join-war">{joins}.</p>}
            {consequences.length > 0 && <Terms items={consequences} className="dt-consequences" />}
        </div>}
        </div>

        <footer className="pt-deal-foot dt-foot">
        {[goldForecast, gptForecast, ...resForecasts].map((f, i) => f && (f.error
          ? <p key={i} className="order-error dt-forecast" role="alert" data-testid="deal-forecast"><Amounts text={f.error} /></p>
          : <p key={i} className={`dt-forecast ${f.tone}`} data-testid="deal-forecast"><Amounts text={f.text} /></p>))}

        {kind && !engineBlocked && !supplyError && <Verdict view={view} team={team} kind={kind} gold={gold} gpt={gpt} hasResources={resources.length > 0} quote={quote} retry={retry} />}
          {engineBlocked && <p className="pt-blocked">{engineBlocked}</p>}
          {replaces && <p className="dt-note" data-testid="deal-replaces">{replaces}</p>}
          <div className="pt-actions">
            <button ref={cancel} className="btn quiet" onClick={close}>Cancel</button>
            {deals && <button type="button" className={`btn ${answer === 'more' ? 'primary' : 'quiet'}`} data-testid="deal-suggest" disabled={!canAsk} onClick={takeIt}>What would it take?</button>}
            <button ref={send} className={`btn ${proposeTone}`} data-testid="deal-propose" disabled={!!blocked} onClick={propose}>Propose deal</button>
          </div>
          {action && !engineBlocked && <p className="pt-deal-window" data-testid="deal-window">{quote.status === 'none' && quote.reason === 'human'
            ? <>Sent when you end the turn. {name} has up to 3 turns to answer; if they accept, it starts on turn {action.effective_turn}.</>
            // An AI answers from what it holds when it answers: this turn's battles and its own spending can change its price (issue 2100).
            : <>Sent when you end the turn. {name} has up to 3 turns to answer, and battles and spending before then can change the answer. If they accept, it starts on turn {action.effective_turn}.</>}</p>}
        </footer>
      </section>
      <People view={view} team={team} />
    </main>
  </Plate>;
}
