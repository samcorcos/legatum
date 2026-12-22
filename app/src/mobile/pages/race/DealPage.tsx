// The deal table as a phone page (docs/design/phone-native/02-spec.md, section 11; prototype screen `deal`): the
// agreement as chips across the top, `You give` and `<empire> gives` stacked, each a list of terms with a stepper and
// ×, and `+` chips to add terms. Their live answer sits in the dock above `Offer deal`, the one filled button; when
// they want more, `What would it take?` fills in their price and is the filled one instead, unless their price is more
// Gold than you have free (the dock says so in red, and neither is filled). The draft, the answer and the forecasts are
// `dealDraft.ts`, shared with the desktop plate.
import { useEffect } from 'react';
import { resourceArtUrl } from '../../../icons';
import { DEAL_GOLD_STEP, DEAL_GPT_STEP, GPT_DEAL_TURNS, MAX_DEAL_GOLD, MAX_DEAL_GPT, RESOURCE_DEAL_TURNS } from '../../../deals';
import { dealName, dealSubject, useDealDraft, type AddableResource, type SideResource } from '../../../dealDraft';
import { relationWith, treatyLabel } from '../../../diplomacy';
import { agreeLines } from '../../../diplomacyTerms';
import { empireMembers } from '../../../empires';
import { continuingWars } from '../../../peaceScope';
import { feel } from '../../../feel';
import { treatyDefinition } from '../../../treaties';
import type { Faction, PlayerView, Resource, ResourceTerm, TeamId, TreatyKind } from '../../../types';
import { Icon } from '../../../ui/index';
import { PageNav, Portrait, TreatyMark } from './parts';

/** The first `n` sentences of a definition: the phone shows the rule, the Guide the rest. */
export const firstSentences = (text: string, n = 2) => text.split(/(?<=[.!?])\s+/).slice(0, n).join(' ');

export function DealPage({ view, team, kind, gold, gpt, resources, onClose }: {
  view: PlayerView; team: TeamId; kind?: TreatyKind | null; gold?: number; gpt?: number; resources?: ResourceTerm[]; onClose: () => void;
}) {
  const d = useDealDraft(view, team, { kind, gold, gpt, resources, phone: true });
  const name = dealName(view, team);
  const they = dealSubject(view, team);
  useEffect(() => { feel.sheet(); }, []);
  const offer = () => { if (d.propose()) { feel.queue(); onClose(); } };
  const atWar = relationWith(view, team)?.state === 'War';
  // Peace is a chip only while at War: at Peace or allied it can't be offered, and saying so is noise.
  const kinds = d.kinds.filter((k) => k.kind !== 'Peace' || atWar);
  // Why an agreement can't be offered, once per reason: at War every one but Peace has the same.
  const whys = new Map<string, TreatyKind[]>();
  for (const k of kinds) if (k.why) whys.set(k.why, [...(whys.get(k.why) ?? []), k.kind]);
  const whyLines = [...whys].map(([why, ks]) => (/^At War\b/.test(why) ? 'At War: make Peace first.' : `${ks.map(treatyLabel).join(', ')}: ${why}`));
  // Their price is more Gold than you have: What would it take? can't meet it, and nothing is filled.
  const short = d.overBudget && d.price !== null;
  const canAsk = d.canAsk && !short;
  const more = d.answer === 'more' && !short;
  // Their yes reads green only while the offer can go: a forecast error (more Gold than you have) speaks instead.
  const verdict = d.verdict?.tone === 'yes' && d.blocked ? null : d.verdict;
  const definition = d.kind ? treatyDefinition(d.kind) : null;
  // A Peace says only what it ends, and that your other wars go on (the Guide names them).
  const peaceNote = d.action ? new Set(agreeLines(d.action, view).map((t) => t.text)) : new Set<string>();
  const consequences = d.consequences.filter((t) => !peaceNote.has(t.text));
  const otherWars = d.kind === 'Peace' && continuingWars(view, view.team, team).length > 0;
  const face = (t: TeamId): Faction | undefined => (t === view.team ? view.players.find((p) => p.id === view.me)?.faction : empireMembers(view, t)[0]?.faction);
  return <section className="m-rpage m-deal" role="dialog" aria-label={`Deal with ${name}`} data-testid="deal-page" data-game-overlay="">
    <PageNav title={`Deal with ${name}`} onBack={onClose} backLabel="Close the deal" />
    <div className="m-vr-body">
      <div className="m-chips m-dl-kinds" role="group" aria-label="Agreement">
        {kinds.map(({ kind: k, why }) => <button key={k} type="button" className={`m-chip${d.kind === k ? ' on' : ''}`} aria-pressed={d.kind === k} disabled={!!why}
          data-testid={`deal-kind-${k}`} onClick={() => { d.setKind(k); feel.select(); }}>
          <TreatyMark kind={k} size={16} />{treatyLabel(k)}
        </button>)}
      </div>
      {whyLines.length > 0 && <p className="m-vr-why" data-testid="deal-kinds-why">{whyLines.join(' ')}</p>}
      {d.deals ? <>
        <Side title="You give" faction={face(view.team)} testId="deal-you-give" gold={Math.max(0, d.gold)} gpt={Math.max(0, d.gpt)} resources={d.ours} addable={d.ourAddable}
          onGold={d.gold < 0 || !d.goldBoth ? null : (n) => d.setGold(n)} onGpt={d.gpt < 0 || !d.goldBoth ? null : (n) => d.setGpt(n)} onResource={(r, n) => d.setResource(r, n)}
          startGold={Math.max(1, Math.min(50, d.freeGold))} startGpt={Math.max(1, Math.min(5, d.freeGpt))}
          note={d.goldBoth ? `You have ${d.freeGold.toLocaleString('en-US')} Gold to spend${d.freeGpt > 0 ? ` · +${d.freeGpt} a turn` : ''}` : undefined} />
        <Side title={`${they} give`} faction={face(team)} testId="deal-they-give" gold={Math.max(0, -d.gold)} gpt={Math.max(0, -d.gpt)} resources={d.theirs} addable={d.theirAddable}
          onGold={d.gold > 0 || !d.goldBoth ? null : (n) => d.setGold(-n)} onGpt={d.gpt > 0 || !d.goldBoth ? null : (n) => d.setGpt(-n)} onResource={(r, n) => d.setResource(r, -n)}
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
      {d.replaces && <p className="m-vr-why" data-testid="deal-replaces">{d.replaces}</p>}
    </div>
    <footer className="m-vr-dock m-dl-dock">
      {d.forecasts.map((f, i) => <p key={i} className={`m-dl-line ${f.error ? 'error' : f.tone}`} role={f.error ? 'alert' : undefined} data-testid="deal-forecast">{f.error ?? f.text}</p>)}
      {short ? <p className="m-dl-verdict no" role="status" data-testid="deal-verdict" data-verdict="short">{they} want {d.price!.toLocaleString('en-US')} Gold from you; you have {d.freeGold.toLocaleString('en-US')}.</p>
        : verdict && <p className={`m-dl-verdict ${verdict.tone}`} role="status" data-testid="deal-verdict" data-verdict={verdict.tone === 'muted' ? undefined : verdict.tone}>
          {verdict.tone === 'yes' && <Icon name="ui-check" size={14} className="m-vr-check" />}
          {verdict.strong && <b>{verdict.strong} </b>}{verdict.text}
          {verdict.retry && <> <button type="button" className="m-link" onClick={d.retry}>Ask again</button></>}
        </p>}
      {d.engineBlocked && !(atWar && whyLines.length && d.kind !== 'Peace') && <p className="m-vr-why" data-testid="deal-blocked">{d.engineBlocked}</p>}
      <div className="m-vr-dock-row">
        {d.deals && <button type="button" className={`m-btn grow${more ? ' pri' : ''}`} data-testid="deal-suggest" disabled={!canAsk} onClick={() => { d.takeIt(); feel.select(); }}>What would it take?</button>}
        <button type="button" className={`m-btn grow${more || short || d.answer === 'no' || d.blocked ? '' : ' pri'}`} data-testid="deal-propose" disabled={!!d.blocked} onClick={offer}>Offer deal</button>
      </div>
      {d.action && !d.engineBlocked && <p className="m-dl-when">Sent when you end the turn; {name} answer within 3 turns. If they accept, it starts on turn {d.action.effective_turn}.</p>}
    </footer>
  </section>;
}

function Side({ title, faction, testId, gold, gpt, resources, addable, onGold, onGpt, onResource, startGold, startGpt, note }: {
  title: string; faction?: Faction; testId: string; gold: number; gpt: number; resources: SideResource[]; addable: AddableResource[];
  /** null: that term sits on the other side, so it can't be added here. */
  onGold: ((n: number) => void) | null; onGpt: ((n: number) => void) | null; onResource: (r: Resource, n: number) => void;
  startGold: number; startGpt: number; note?: string;
}) {
  const empty = gold <= 0 && gpt <= 0 && resources.length === 0;
  return <section className="m-dl-side" data-testid={testId} aria-label={title}>
    <h2 className="m-vr-sec m-dl-head"><Portrait faction={faction} size={28} />{title}</h2>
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
