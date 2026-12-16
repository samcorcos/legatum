// The deal table as a phone page (docs/design/phone-native/02-spec.md, section 11; prototype screen `deal`): the
// agreement as chips across the top, `You give` and `<empire> gives` stacked, each a list of terms with a stepper and
// ×, and `+` chips to add terms. Their live answer sits in the dock above `Offer deal`, the one filled button; when
// they want more, `What would it take?` fills in their price and is the filled one instead. The draft, the answer and
// the forecasts are `dealDraft.ts`, shared with the desktop plate.
import { useEffect } from 'react';
import { resourceArtUrl } from '../../../icons';
import { DEAL_GOLD_STEP, DEAL_GPT_STEP, GPT_DEAL_TURNS, MAX_DEAL_GOLD, MAX_DEAL_GPT, RESOURCE_DEAL_TURNS } from '../../../deals';
import { useDealDraft, type AddableResource, type SideResource } from '../../../dealDraft';
import { treatyLabel } from '../../../diplomacy';
import { empireTitle } from '../../../empires';
import { feel } from '../../../feel';
import { treatyDefinition } from '../../../treaties';
import type { PlayerView, Resource, ResourceTerm, TeamId, TreatyKind } from '../../../types';
import { Icon } from '../../../ui/index';
import { PageNav, TreatyMark } from './parts';

export function DealPage({ view, team, kind, gold, gpt, resources, onClose }: {
  view: PlayerView; team: TeamId; kind?: TreatyKind | null; gold?: number; gpt?: number; resources?: ResourceTerm[]; onClose: () => void;
}) {
  const d = useDealDraft(view, team, { kind, gold, gpt, resources });
  const name = empireTitle(view, team);
  useEffect(() => { feel.sheet(); }, []);
  const offer = () => { if (d.propose()) { feel.queue(); onClose(); } };
  const blockedKinds = d.kinds.filter((k) => k.why);
  const more = d.answer === 'more';
  return <section className="m-rpage m-deal" role="dialog" aria-label={`Deal with ${name}`} data-testid="deal-page" data-game-overlay="">
    <PageNav title={`Deal with ${name}`} onBack={onClose} backLabel="Close the deal table" />
    <div className="m-rp-body">
      <div className="m-chips m-dl-kinds" role="group" aria-label="Agreement">
        {d.kinds.map(({ kind: k, why }) => <button key={k} type="button" className={`m-chip${d.kind === k ? ' on' : ''}`} aria-pressed={d.kind === k} disabled={!!why}
          data-testid={`deal-kind-${k}`} onClick={() => { d.setKind(k); feel.select(); }}>
          <TreatyMark kind={k} size={16} />{treatyLabel(k)}
        </button>)}
      </div>
      {blockedKinds.length > 0 && <p className="m-rp-why" data-testid="deal-kinds-why">{blockedKinds.map((k) => `${treatyLabel(k.kind)}: ${k.why}`).join(' ')}</p>}
      {d.deals ? <>
        <Side title="You give" testId="deal-you-give" gold={Math.max(0, d.gold)} gpt={Math.max(0, d.gpt)} resources={d.ours} addable={d.ourAddable}
          onGold={d.gold < 0 ? null : (n) => d.setGold(n)} onGpt={d.gpt < 0 ? null : (n) => d.setGpt(n)} onResource={(r, n) => d.setResource(r, n)}
          startGold={Math.max(1, Math.min(50, d.freeGold))} startGpt={Math.max(1, Math.min(5, d.freeGpt))}
          note={`You have ${d.freeGold.toLocaleString('en-US')} Gold free · +${d.freeGpt} a turn`} />
        <Side title={`${name} gives`} testId="deal-they-give" gold={Math.max(0, -d.gold)} gpt={Math.max(0, -d.gpt)} resources={d.theirs} addable={d.theirAddable}
          onGold={d.gold > 0 ? null : (n) => d.setGold(-n)} onGpt={d.gpt > 0 ? null : (n) => d.setGpt(-n)} onResource={(r, n) => d.setResource(r, -n)}
          startGold={50} startGpt={5} />
      </> : <p className="m-rp-why">Gold trades are off in this game.</p>}
      {d.kind && <div className="m-dl-explain">
        <p><b>{treatyLabel(d.kind)}:</b> {treatyDefinition(d.kind)}</p>
        {d.joins && <p data-testid="join-war">{d.joins}.</p>}
        {d.consequences.length > 0 && <ul className="m-offer-terms">
          {d.consequences.map((t) => <li key={t.text} className={t.tone}><span aria-hidden="true">{t.tone === 'cost' ? '−' : t.tone === 'gain' ? '+' : '·'}</span>{t.text}</li>)}
        </ul>}
      </div>}
      {d.replaces && <p className="m-rp-why" data-testid="deal-replaces">{d.replaces}</p>}
    </div>
    <footer className="m-rp-dock m-dl-dock">
      {d.forecasts.map((f, i) => <p key={i} className={`m-dl-line ${f.error ? 'error' : f.tone}`} role={f.error ? 'alert' : undefined} data-testid="deal-forecast">{f.error ?? f.text}</p>)}
      {d.verdict && <p className={`m-dl-verdict ${d.verdict.tone}`} role="status" data-testid="deal-verdict" data-verdict={d.verdict.tone === 'muted' ? undefined : d.verdict.tone}>
        {d.verdict.tone === 'yes' && <Icon name="ui-check" size={14} className="m-rp-check" />}
        {d.verdict.strong && <b>{d.verdict.strong} </b>}{d.verdict.text}
        {d.verdict.retry && <> <button type="button" className="m-link" onClick={d.retry}>Ask again</button></>}
      </p>}
      {d.engineBlocked && <p className="m-rp-why" data-testid="deal-blocked">{d.engineBlocked}</p>}
      <div className="m-rp-dock-row">
        {d.deals && <button type="button" className={`m-btn grow${more ? ' pri' : ''}`} data-testid="deal-suggest" disabled={!d.canAsk} onClick={() => { d.takeIt(); feel.select(); }}>What would it take?</button>}
        <button type="button" className={`m-btn grow${more || d.answer === 'no' ? '' : ' pri'}`} data-testid="deal-propose" disabled={!!d.blocked} onClick={offer}>Offer deal</button>
      </div>
      {d.action && !d.engineBlocked && <p className="m-dl-when">Sent when you end the turn; {name} answers within 3 turns.</p>}
    </footer>
  </section>;
}

function Side({ title, testId, gold, gpt, resources, addable, onGold, onGpt, onResource, startGold, startGpt, note }: {
  title: string; testId: string; gold: number; gpt: number; resources: SideResource[]; addable: AddableResource[];
  /** null: that term sits on the other side, so it can't be added here. */
  onGold: ((n: number) => void) | null; onGpt: ((n: number) => void) | null; onResource: (r: Resource, n: number) => void;
  startGold: number; startGpt: number; note?: string;
}) {
  const empty = gold <= 0 && gpt <= 0 && resources.length === 0;
  return <section className="m-dl-side" data-testid={testId} aria-label={title}>
    <h2 className="m-rp-sec">{title}</h2>
    <ul className="m-rows">
      {gold > 0 && onGold && <Term label={`${title}: Gold`} unit="Gold" value={gold} max={MAX_DEAL_GOLD} step={DEAL_GOLD_STEP} onChange={onGold} />}
      {gpt > 0 && onGpt && <Term label={`${title}: Gold a turn`} unit={`Gold a turn, ${GPT_DEAL_TURNS} turns`} value={gpt} max={MAX_DEAL_GPT} step={DEAL_GPT_STEP} onChange={onGpt} />}
      {resources.map((r) => <Term key={r.resource} label={`${title}: ${r.resource}`} unit={`${r.resource}, ${RESOURCE_DEAL_TURNS} turns`} value={r.amount} max={r.max} step={1}
        resource={r.resource} onChange={(n) => onResource(r.resource, n)} />)}
      {empty && <li className="m-dl-nothing">Nothing yet.</li>}
    </ul>
    {note && <p className="m-mut m-dl-note">{note}</p>}
    <div className="m-chips m-dl-add">
      {gold <= 0 && onGold && <button type="button" className="m-chip" data-testid={`${testId}-add-gold`} onClick={() => { onGold(startGold); feel.select(); }}>+ Gold</button>}
      {gpt <= 0 && onGpt && <button type="button" className="m-chip" onClick={() => { onGpt(startGpt); feel.select(); }}>+ Gold a turn</button>}
      {addable.map((r) => <button key={r.resource} type="button" className="m-chip" data-testid={`deal-add-${r.resource.toLowerCase()}`} onClick={() => { onResource(r.resource, 1); feel.select(); }}>
        + {r.resource} ({r.spare} spare)
      </button>)}
    </div>
  </section>;
}

/** One term: what it is, − amount +, and × to take it off the table (0 removes it). */
function Term({ label, unit, value, max, step, resource, onChange }: { label: string; unit: string; value: number; max: number; step: number; resource?: Resource; onChange(n: number): void }) {
  const art = resource ? resourceArtUrl(resource, 32) : null;
  return <li className="m-dl-term" data-testid="deal-term">
    <span className="m-dl-unit">{art ? <img src={art} alt="" width={20} height={20} /> : <Icon name="yield-gold" size={18} />}{unit}</span>
    <span className="m-stepper m-dl-stepper" role="group" aria-label={label}>
      <button type="button" className="m-x" aria-label={`${step} less`} disabled={value <= 1} onClick={() => { onChange(Math.max(1, value - step)); feel.select(); }}><b>−</b></button>
      <b className="m-dl-amount" data-testid="deal-amount">{value}</b>
      <button type="button" className="m-x" aria-label={`${step} more`} disabled={value >= max} onClick={() => { onChange(Math.min(max, value + step)); feel.select(); }}><b>+</b></button>
    </span>
    <button type="button" className="m-x m-dl-remove" aria-label={`Remove ${label}`} onClick={() => { onChange(0); feel.select(); }}><Icon name="ui-cross" size={14} /></button>
  </li>;
}
