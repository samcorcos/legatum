// The deal table (Civ 6's two-column trade screen, in Legatum's look): pick the agreement both
// sides sign, put Gold, Gold a turn, or strategic resources on either side, and read live whether
// they would accept. "What would it take?" fills in their lowest price. Opened from the leader
// screen (Make a deal), Quick deals (a price) and Offer Peace.
import { useCallback, useEffect, useRef, useState } from 'react';
import { DEAL_GOLD_STEP, DEAL_GPT_STEP, FOOD_DEAL_TURNS, GPT_DEAL_TURNS, MAX_DEAL_GOLD, MAX_DEAL_GPT, MAX_DEAL_RESOURCE, RESOURCE_DEAL_TURNS } from '../deals';
import { kindReasons, useDealDraft, type AddableResource, type DealDraft, type DealVerdict, type SideFood, type SideResource } from '../dealDraft';
import { relationWith, treatyLabel } from '../diplomacy';
import { empireTitle } from '../empires';
import { withThe } from '../resources';
import { treatyDefinition } from '../treaties';
import { pluralName, upperFirst, verbFor } from '../plural';
import type { PlayerView, Resource, ResourceTerm, TeamId, TreatyKind } from '../types';
import { Amounts } from '../ui/Amounts';
import { Terms } from '../ui/DiplomacyPanel';
import { GoldStepper } from '../ui/GoldStepper';
import { TreatyEmblem } from '../ui/ringMedallion';
import { armyLine, People, Plate, Top } from './PeaceTalks';
import './dealTable.css';
import { keepNameTogether } from '../ui/nameWrap';

/** Explicit input state for a numeric deal term so uncommitted/invalid text can never submit a stale prior number. */
export type TermInputState =
  | { readonly status: 'synced'; readonly value: number }
  | { readonly status: 'invalid'; readonly text: string; readonly reason: 'empty' | 'not-integer' | 'too-low' | 'too-high' };

export function parseTermInput(text: string, max: number): TermInputState {
  const trimmed = text.trim();
  if (trimmed === '') return { status: 'invalid', text, reason: 'empty' };
  const n = Number(trimmed);
  if (!Number.isFinite(n) || !Number.isInteger(n)) return { status: 'invalid', text, reason: 'not-integer' };
  if (n < 1) return { status: 'invalid', text, reason: 'too-low' };
  if (n > max) return { status: 'invalid', text, reason: 'too-high' };
  return { status: 'synced', value: n };
}

export function termInputError(label: string, max: number, state: TermInputState): string | null {
  if (state.status === 'synced') return null;
  return `Enter a whole number from 1 to ${max} for ${label}, or remove it.`;
}

/**
 * Align "What would it take?" with `blocked` forecast checks: block asking when the agreement itself is blocked,
 * a non-Gold term has a forecast error (GPT/resources) that setting lump Gold cannot fix, or a non-Gold term
 * input currently holds uncommitted invalid text.
 */
export function canAskDealPrice(
  d: Pick<DealDraft, 'canAsk' | 'engineBlocked' | 'gptForecast' | 'supplyError'>,
  nonGoldTermError: string | null,
): boolean {
  return d.canAsk && !d.engineBlocked && !d.gptForecast?.error && !d.supplyError && nonGoldTermError === null;
}

/** One term on one side of the table: its amount, a stepper and a remove button. */
function Term({ termKey, label, unit, value, max, step, resource, syncVersion = 0, onChange, onRemove, onInvalidChange }: {
  termKey: string; label: string; unit: string; value: number; max: number; step: number; resource?: Resource; syncVersion?: number;
  onChange(n: number): void; onRemove(): void; onInvalidChange(key: string, error: string | null): void;
}) {
  const row = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (termKey === 'food') row.current?.scrollIntoView?.({ block: 'nearest' });
  }, [termKey]);
  const [input, setInput] = useState<TermInputState>({ status: 'synced', value });
  const [shown, setShown] = useState({ value, syncVersion });
  if (value !== shown.value || syncVersion !== shown.syncVersion) {
    setShown({ value, syncVersion });
    setInput({ status: 'synced', value });
  }
  const error = termInputError(label, max, input);
  useEffect(() => {
    onInvalidChange(termKey, error);
    return () => onInvalidChange(termKey, null);
  }, [termKey, error, onInvalidChange]);
  const set = (t: string) => {
    const parsed = parseTermInput(t, max);
    setInput(parsed);
    if (parsed.status === 'synced') onChange(parsed.value);
  };
  const onBlur = () => {
    // Normalize valid formatting (e.g. "050" -> "50"), but never silently revert invalid text to a stale prior number.
    if (input.status === 'synced') setInput({ status: 'synced', value });
  };
  const text = input.status === 'synced' ? String(input.value) : input.text;
  return <li ref={row} className="dt-term" data-testid="deal-term">
    <GoldStepper value={text} onChange={set} onBlur={onBlur} max={max} step={step} label={label} resource={resource} food={termKey === 'food'} />
    <span className="dt-term-unit">{unit}</span>
    <button type="button" className="dt-remove" aria-label={`Remove ${label}`} onClick={onRemove}>×</button>
  </li>;
}

function Side({ title, gold, gpt, food, resources, addableResources, goldSync, onGold, onGpt, onResource, onInvalidChange, testId, startGold, startGpt }: {
  title: string; gold: number; gpt: number; food?: SideFood; testId: string;
  resources: SideResource[];
  addableResources: AddableResource[];
  goldSync: number;
  /** null: that term sits on the other side, so it can't be added here. */
  onGold: ((n: number) => void) | null; onGpt: ((n: number) => void) | null;
  onResource: (resource: Resource, amount: number) => void;
  onInvalidChange: (key: string, error: string | null) => void;
  /** What a new term starts at: on your side, no more than you can spare. */
  startGold: number; startGpt: number;
}) {
  const empty = gold <= 0 && gpt <= 0 && !food?.amount && resources.length === 0;
  return <section className="dt-side" data-testid={testId} aria-label={title}>
    <h2>{title}</h2>
    <ul className="dt-terms">
      {gold > 0 && onGold && <Term termKey="gold" label={`${title}: Gold`} unit="Gold" value={gold} max={MAX_DEAL_GOLD} step={DEAL_GOLD_STEP} syncVersion={goldSync} onChange={onGold} onRemove={() => onGold(0)} onInvalidChange={onInvalidChange} />}
      {gpt > 0 && onGpt && <Term termKey="gpt" label={`${title}: Gold a turn`} unit={`Gold a turn, ${GPT_DEAL_TURNS} turns`} value={gpt} max={MAX_DEAL_GPT} step={DEAL_GPT_STEP} onChange={onGpt} onRemove={() => onGpt(0)} onInvalidChange={onInvalidChange} />}
      {food && food.amount > 0 && <Term termKey="food" label={`${title}: Food a turn`} unit={`Food a turn, ${FOOD_DEAL_TURNS} turns`} value={food.amount} max={food.max} step={1} onChange={food.setAmount} onRemove={() => food.setAmount(0)} onInvalidChange={onInvalidChange} />}
      {resources.map((r) => (
        <Term
          key={r.resource}
          termKey={`res:${r.resource}`}
          label={`${title}: ${r.resource}`}
          unit={`${r.resource}, ${RESOURCE_DEAL_TURNS} turns`}
          value={r.amount}
          max={Math.min(r.max, MAX_DEAL_RESOURCE)}
          step={1}
          resource={r.resource}
          onChange={(n) => onResource(r.resource, n)}
          onRemove={() => onResource(r.resource, 0)}
          onInvalidChange={onInvalidChange}
        />
      ))}
    </ul>
    {empty && <p className="dt-nothing">Nothing yet.</p>}
    <div className="dt-add">
      {gold <= 0 && onGold && <button type="button" className="dt-add-btn" onClick={() => onGold(startGold)}>+ Gold</button>}
      {food && !food.amount && <button type="button" className="dt-add-btn" data-testid={`${testId}-add-food`} onClick={() => { food.setAmount(1); }}>+ Food a turn{food.spare !== undefined && ` (${food.spare} spare)`}</button>}
      {gpt <= 0 && onGpt && <button type="button" className="dt-add-btn" onClick={() => onGpt(startGpt)}>+ Gold a turn</button>}
      {addableResources.map((r) => (
        <button key={r.resource} type="button" className="dt-add-btn dt-add-res" data-testid={`deal-add-${r.resource.toLowerCase()}`} onClick={() => onResource(r.resource, 1)}>
          + {r.resource} <span className="dt-spare">({r.spare} spare)</span>
        </button>
      ))}
    </div>
  </section>;
}

/** Their answer to the terms on the table (`dealDraft.ts::dealVerdict`, shared with the phone's deal page). */
function Verdict({ verdict, retry }: { verdict: DealVerdict | null; retry(): void }) {
  if (!verdict) return null;
  return <p className={`dt-verdict ${verdict.tone}`} role="status" data-testid="deal-verdict" data-verdict={verdict.tone === 'muted' ? undefined : verdict.tone}>
    {verdict.tone === 'yes' && <><span className="dt-mark" aria-hidden="true">✓</span> </>}
    {verdict.strong ? <><strong>{verdict.strong}</strong> {verdict.text}</> : verdict.text}
    {verdict.retry && <> <button type="button" className="dt-link" onClick={retry}>Ask again</button></>}
  </p>;
}

export function DealTable({ view, team, initialKind, initialGold = 0, initialGpt = 0, initialResources, close }: {
  view: PlayerView; team: TeamId; initialKind?: TreatyKind | null; initialGold?: number; initialGpt?: number; initialResources?: ResourceTerm[]; close(): void;
}) {
  const d = useDealDraft(view, team, { kind: initialKind, gold: initialGold, gpt: initialGpt, resources: initialResources });
  const { kind, gold, gpt, action, engineBlocked, blocked, deals } = d;
  const [invalidTerms, setInvalidTerms] = useState<Record<string, string>>({});
  const [goldSync, setGoldSync] = useState(0);
  const onInvalidChange = useCallback((key: string, error: string | null) => {
    setInvalidTerms((prev) => {
      if (error === null) {
        if (!(key in prev)) return prev;
        const next = { ...prev };
        delete next[key];
        return next;
      }
      if (prev[key] === error) return prev;
      return { ...prev, [key]: error };
    });
  }, []);
  const termErrors = Object.values(invalidTerms);
  const hasInvalidTerms = termErrors.length > 0;
  const nonGoldTermError = Object.entries(invalidTerms).find(([k]) => k !== 'gold')?.[1] ?? null;
  const effectiveBlocked = blocked ?? termErrors[0] ?? null;
  const canAsk = canAskDealPrice(d, nonGoldTermError);
  // A reason three or more agreements share is said once, under the row; any other stays on its own button.
  const shared = kindReasons(d.kinds).filter((r) => r.kinds.length >= 3);
  const send = useRef<HTMLButtonElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  const name = empireTitle(view, team);
  const atWar = relationWith(view, team)?.state === 'War';
  const armies = atWar ? armyLine(view, team) : null;
  useEffect(() => { (effectiveBlocked ? cancel.current : send.current)?.focus({ preventScroll: true }); }, [team]);
  const propose = () => { if (!effectiveBlocked && d.propose()) close(); };
  const takeIt = () => {
    if (!canAsk) return;
    d.takeIt();
    onInvalidChange('gold', null);
    setGoldSync((n) => n + 1);
  };
  // The primary follows their answer: What would it take? when they want more, nothing filled when they refuse.
  const proposeTone = d.answer === 'more' || d.answer === 'no' ? 'quiet' : 'primary';

  return <Plate view={view} team={team} mode="deal" onClose={close}>
    <Top view={view} team={team} kicker={`Deal with ${keepNameTogether(withThe(name))}`} extraFacts={armies ? [armies] : []} />
    <main className="pt-terms-main">
      <People view={view} team={view.team} own />
      <section className="pt-deal-card dt-card" aria-label={`Deal with ${withThe(name)}`}>
        <div className="dt-scroll">
        <div className="pt-deal-head dt-head">
          <h1>Deal with {keepNameTogether(withThe(name))}</h1>
          <p className="pt-deal-sub">You have {d.freeGold} Gold free · +{d.freeGpt} a turn</p>
        </div>

        <div className="dt-agreement" role="group" aria-labelledby="dt-agreement-label">
          <span id="dt-agreement-label" className="dt-label">Agreement</span>
          <div className="dt-kinds">
            {d.kinds.map(({ kind: k, why }) => {
              const below = shared.some((r) => r.kinds.includes(k));
              return <button key={k} type="button" className={`dt-kind${kind === k ? ' on' : ''}`} aria-pressed={kind === k} disabled={!!why}
                title={why ?? undefined} aria-describedby={below ? 'dt-kinds-why' : undefined} data-testid={`deal-kind-${k}`} onClick={() => d.setKind(k)}>
                <TreatyEmblem kind={k} size={18} />
                <span>{treatyLabel(k)}</span>
                {why && !below && <small className="dt-kind-why">{why}</small>}
              </button>;
            })}
          </div>
          {shared.length > 0 && <p id="dt-kinds-why" className="dt-kinds-why" data-testid="deal-kinds-why">{shared.map((r) => r.text).join(' ')}</p>}
        </div>

        {deals ? <div className="dt-sides">
          <Side title="You give" testId="deal-you-give" food={d.ourFood} gold={Math.max(0, gold)} gpt={Math.max(0, gpt)}
            resources={d.ours} addableResources={d.ourAddable} goldSync={goldSync}
            onGold={gold < 0 || (!gold && (!d.goldBoth || (!d.connected && d.kind !== 'Peace'))) ? null : (n) => d.setGold(n)} onGpt={gpt < 0 || (!gpt && (!d.goldBoth || (!d.connected))) ? null : (n) => d.setGpt(n)}
            onResource={(r, n) => d.setResource(r, n)} onInvalidChange={onInvalidChange}
            startGold={Math.max(1, Math.min(50, d.freeGold))} startGpt={Math.max(1, Math.min(5, d.freeGpt))} />
          <Side title={`${upperFirst(withThe(name))} ${verbFor(name, 'give')}`} testId="deal-they-give" food={d.theirFood} gold={Math.max(0, -gold)} gpt={Math.max(0, -gpt)}
            resources={d.theirs} addableResources={d.theirAddable} goldSync={goldSync}
            onGold={gold > 0 || (!gold && (!d.goldBoth || (!d.connected && d.kind !== 'Peace'))) ? null : (n) => d.setGold(-n)} onGpt={gpt > 0 || (!gpt && (!d.goldBoth || (!d.connected))) ? null : (n) => d.setGpt(-n)}
            onResource={(r, n) => d.setResource(r, -n)} onInvalidChange={onInvalidChange}
            startGold={50} startGpt={5} />
        </div> : <p className="pt-deal-none">Gold trades are off in this game.</p>}

        {/* What the agreement means comes after the terms you edit. */}
        {kind && <div className="dt-explain">
            {kind && <p className="dt-definition"><strong>{treatyLabel(kind)}:</strong> {treatyDefinition(kind)}</p>}
            {d.joins && <p className="dt-note" data-testid="join-war">{d.joins}.</p>}
            {d.consequences.length > 0 && <Terms items={d.consequences} className="dt-consequences" />}
        </div>}
        </div>

        <footer className="pt-deal-foot dt-foot">
        {!hasInvalidTerms && d.forecasts.map((f, i) => (f.error
          ? <p key={i} className="order-error dt-forecast" role="alert" data-testid="deal-forecast"><Amounts text={f.error} /></p>
          : <p key={i} className={`dt-forecast ${f.tone}`} data-testid="deal-forecast"><Amounts text={f.text} /></p>))}
        {termErrors.map((err, i) => (
          <p key={`term-err-${i}`} className="order-error dt-forecast" role="alert" data-testid="deal-term-error">{err}</p>
        ))}

        <Verdict verdict={hasInvalidTerms ? null : d.verdict} retry={d.retry} />
          {engineBlocked && <p className="pt-blocked">{engineBlocked}</p>}
          {d.replaces && <p className="dt-note" data-testid="deal-replaces">{d.replaces}</p>}
          <div className="pt-actions">
            <button ref={cancel} className="btn quiet" onClick={close}>Cancel</button>
            {deals && <button type="button" className={`btn ${canAsk && d.answer === 'more' ? 'primary' : 'quiet'}`} data-testid="deal-suggest" disabled={!canAsk} onClick={takeIt}>What would it take?</button>}
            <button ref={send} className={`btn ${proposeTone}`} data-testid="deal-propose" disabled={!!effectiveBlocked} onClick={propose}>Propose deal</button>
          </div>
          {action && !engineBlocked && <p className="pt-deal-window" data-testid="deal-window">Sent when you end the turn; {withThe(name)} {pluralName(name) ? 'have' : 'has'} up to 3 turns to answer. If they accept, it can start on turn {action.effective_turn}.</p>}
        </footer>
      </section>
      <People view={view} team={team} />
    </main>
  </Plate>;
}
