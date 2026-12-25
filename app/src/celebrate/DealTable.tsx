// The deal table (Civ 6's two-column trade screen, in Legatum's look): pick the agreement both
// sides sign, put Gold, Gold a turn, or strategic resources on either side, and read live whether
// they would accept. "What would it take?" fills in their lowest price. Opened from the leader
// screen (Make a deal), Quick deals (a price) and Offer Peace.
import { useEffect, useRef, useState } from 'react';
import { DEAL_GOLD_STEP, DEAL_GPT_STEP, GPT_DEAL_TURNS, MAX_DEAL_GOLD, MAX_DEAL_GPT, RESOURCE_DEAL_TURNS } from '../deals';
import { kindReasons, useDealDraft, type AddableResource, type DealVerdict, type SideResource } from '../dealDraft';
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
  // A reason three or more agreements share is said once, under the row; any other stays on its own button.
  const shared = kindReasons(d.kinds).filter((r) => r.kinds.length >= 3);
  const send = useRef<HTMLButtonElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  const name = empireTitle(view, team);
  const atWar = relationWith(view, team)?.state === 'War';
  const armies = atWar ? armyLine(view, team) : null;
  useEffect(() => { (blocked ? cancel.current : send.current)?.focus({ preventScroll: true }); }, [team]);
  const propose = () => { if (d.propose()) close(); };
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
          <Side title="You give" testId="deal-you-give" gold={Math.max(0, gold)} gpt={Math.max(0, gpt)}
            resources={d.ours} addableResources={d.ourAddable}
            onGold={gold < 0 ? null : (n) => d.setGold(n)} onGpt={gpt < 0 ? null : (n) => d.setGpt(n)}
            onResource={(r, n) => d.setResource(r, n)}
            startGold={Math.max(1, Math.min(50, d.freeGold))} startGpt={Math.max(1, Math.min(5, d.freeGpt))} />
          <Side title={`${upperFirst(withThe(name))} ${verbFor(name, 'give')}`} testId="deal-they-give" gold={Math.max(0, -gold)} gpt={Math.max(0, -gpt)}
            resources={d.theirs} addableResources={d.theirAddable}
            onGold={gold > 0 ? null : (n) => d.setGold(-n)} onGpt={gpt > 0 ? null : (n) => d.setGpt(-n)}
            onResource={(r, n) => d.setResource(r, -n)}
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
        {d.forecasts.map((f, i) => (f.error
          ? <p key={i} className="order-error dt-forecast" role="alert" data-testid="deal-forecast"><Amounts text={f.error} /></p>
          : <p key={i} className={`dt-forecast ${f.tone}`} data-testid="deal-forecast"><Amounts text={f.text} /></p>))}

        <Verdict verdict={d.verdict} retry={d.retry} />
          {engineBlocked && <p className="pt-blocked">{engineBlocked}</p>}
          {d.replaces && <p className="dt-note" data-testid="deal-replaces">{d.replaces}</p>}
          <div className="pt-actions">
            <button ref={cancel} className="btn quiet" onClick={close}>Cancel</button>
            {deals && <button type="button" className={`btn ${d.answer === 'more' ? 'primary' : 'quiet'}`} data-testid="deal-suggest" disabled={!d.canAsk} onClick={d.takeIt}>What would it take?</button>}
            <button ref={send} className={`btn ${proposeTone}`} data-testid="deal-propose" disabled={!!blocked} onClick={propose}>Propose deal</button>
          </div>
          {action && !engineBlocked && <p className="pt-deal-window" data-testid="deal-window">Sent when you end the turn; {withThe(name)} {pluralName(name) ? 'have' : 'has'} up to 3 turns to answer. If they accept, it can start on turn {action.effective_turn}.</p>}
        </footer>
      </section>
      <People view={view} team={team} />
    </main>
  </Plate>;
}
