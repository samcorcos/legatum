// The score ledger (round 3 of "Every Way to Score", design mockup): one table answers the four
// questions a player opens this screen with. Who's winning: the empires are the columns, in rank
// order, with their VP. How close am I: your column is gilt wherever it falls. What's my next point:
// every way to score is a row, and your cell says held, open or not reached, with your progress
// where only you can see it. What can I take: the world wonder rows show who builds and holds each. A row expands in place for its rule and the public facts behind it; nothing here
// recommends a route (user, 2026-10-06).
import { GREAT_WORK_VP, ageName } from '../data';
import { Fragment, useEffect, useRef, useState, type ReactNode } from 'react';
import { holdBreakdown, lossToReset } from '../holdSources';
import { relationWith } from '../diplomacy';
import { coalitionTarget, pactAgainstYouLine } from '../rivalWin';
import { CoalitionStrip } from './RivalWin';
import { pendingDecisions } from '../turnFlow';
import { isReadOnlyObserver, useGame } from '../store';
import { feel } from '../feel';
import { Icon } from './bits';
import { Tip } from './Tip';
import { Amount } from './Amounts';
import { Glyph } from './ringMedallion';
import { CrestMedallion, Star, roman } from '../brand/ornaments';
import { PortraitRoundel } from './premium';
import { EmpireCrest, EraObjectives, FAMILY_ICON, Meter, VpPips, VpSeal, empireVars } from './vpParts';
import { holdWords } from './VpHoldings';
import { TWO_VP_AGE } from '../ageCards';
import { usePhoneLayout } from './usePhoneLayout';
import { unmetFolds, type Source, type VpEmpire, type VpModel, type VpRow } from '../vpModel';
import type { ObjectiveFamily, PlayerView } from '../types';
import './scoreLedger.css';

const fmt = (n: number) => n.toLocaleString('en-US');

/** A point marker: the empire's ink and the source's icon. */
function Token({ e, icon, of, title, dim }: { e: VpEmpire; icon: string; of?: VpEmpire; title?: string; dim?: boolean }) {
  const token = <span className={`sl-token${e.isMe ? ' mine' : ''}${dim ? ' dim' : ''}`} style={empireVars(e)} role="img" aria-label={title}>
    <Glyph name={icon} size={13} />
    {of && of.id !== e.id && <span className="sl-token-of"><EmpireCrest e={of} size={11} /></span>}
  </span>;
  return title ? <Tip hoverOnly content={title}>{token}</Tip> : token;
}

function Socket({ title, faint }: { title?: string; faint?: boolean }) {
  const socket = <span className={`sl-socket${faint ? ' faint' : ''}`} role="img" aria-label={title} />;
  return title ? <Tip hoverOnly content={title}>{socket}</Tip> : socket;
}

function WorkCell({ s, e }: { s: Source; e: VpEmpire }) {
  const f = s.facts.find((x) => x.id === e.id);
  if (s.owners.includes(e.id)) return <div className="sl-cell"><Token e={e} icon={s.icon} title={`${e.isMe ? 'You' : e.name}: ${f?.label ?? 'world wonder'} · +${s.vp} VP`} /><small className="sl-under">{f?.label}</small></div>;
  if (f?.label) {
    const [name, prog] = f.label.split(/ (?=\d)/);
    return <div className="sl-cell"><Socket title={`${e.isMe ? 'You are' : `${e.name} is`} building the ${f.label}`} /><small className="sl-under">{name}<span className="sl-building"> {prog}</span></small></div>;
  }
  return <div className="sl-cell"><Socket title={`${e.isMe ? 'You have' : `${e.name} has`} no world wonder`} /></div>;
}

/** The faction goal row: each empire's own goal (and any held goal its colours score for). */
function GoalCell({ model, e, held }: { model: VpModel; e: VpEmpire; held: boolean }) {
  const scoring = e.held.filter((s) => s.kind === 'goal' && Boolean(s.live || s.held) === held);
  const g = e.goal;
  const ownGoalHere = Boolean(g.live || g.held) === held;
  if (!ownGoalHere && !scoring.length) return <div className="sl-cell"><span className="sl-empty">—</span></div>;
  const of = (s: Source) => model.empires.find((x) => x.id === s.only);
  if (scoring.length) {
    const ownScored = scoring.some((s) => s.id === g.id);
    return <div className="sl-cell">
      <span className="sl-tokens">{scoring.map((s) => <Token key={s.id} e={e} icon={s.icon} of={of(s)} title={`${e.isMe ? 'You' : e.name}: ${s.name} · +${s.vp} VP${s.live || s.held ? ' · held, can be lost' : ''}`} />)}{ownGoalHere && !ownScored && <Socket title={`${e.isMe ? 'Your' : `${e.name}’s`} goal: ${g.name}. ${g.rule}. ${g.holdNote ?? 'Not yet scored'}`} />}</span>
      <small className="sl-under">{scoring.map((s) => s.name).join(', ')}</small>
      {e.isMe && ownGoalHere && !ownScored && g.progress && <span className="sl-mini-meter" role="progressbar" aria-valuemin={0} aria-valuemax={g.progress.target} aria-valuenow={Math.min(g.progress.value, g.progress.target)} aria-label={g.progress.label}><i style={{ width: `${Math.min(100, (g.progress.value / Math.max(1, g.progress.target)) * 100)}%` }} /><b>{fmt(Math.min(g.progress.value, g.progress.target))}/{fmt(g.progress.target)}</b></span>}
    </div>;
  }
  const publicLine = g.facts[0]?.label;
  return <div className="sl-cell" title={`${e.isMe ? 'Your goal' : `${e.name}’s goal`}: ${g.name}. ${g.rule}`}>
    <Socket title={`${e.isMe ? 'Your' : `${e.name}’s`} goal: ${g.name}. ${g.rule}. ${g.holdNote ?? 'Not yet scored'}`} />
    <small className="sl-under">{g.name}</small>
    {e.isMe && g.progress && <span className="sl-mini-meter" role="progressbar" aria-valuemin={0} aria-valuemax={g.progress.target} aria-valuenow={Math.min(g.progress.value, g.progress.target)} aria-label={g.progress.label}><i style={{ width: `${Math.min(100, (g.progress.value / Math.max(1, g.progress.target)) * 100)}%` }} /><b>{fmt(Math.min(g.progress.value, g.progress.target))}/{fmt(g.progress.target)}</b></span>}
    {!e.isMe && publicLine && <small className="sl-public">{publicLine.replace(/ \(public count\)$/, '')}</small>}
  </div>;
}

/** The capitals row: one token per rival first capital this empire holds now, in its ink. */
function CapitalCell({ model, e }: { model: VpModel; e: VpEmpire }) {
  const names = model.capitals.find((c) => c.owner === e.id)?.names ?? [];
  const who = e.isMe ? 'You' : e.name;
  if (!names.length) return <div className="sl-cell"><Socket title={`${who} ${e.isMe ? 'hold' : 'holds'} no rival's first capital`} /><small className="sl-under">None held</small></div>;
  return <div className="sl-cell">
    <span className="sl-tokens">{names.map((n) => <Token key={n} e={e} icon="city" title={`${who} ${e.isMe ? 'hold' : 'holds'} ${n} · 1 VP while ${e.isMe ? 'you hold' : 'it holds'} it`} />)}</span>
    <small className="sl-under">{names.join(', ')}</small>
  </div>;
}

function EraCell({ s, e }: { s: Source; e: VpEmpire }) {
  const info = s.era!;
  const who = e.isMe ? 'You' : e.name;
  // One check for the token and the row's status word: has this empire scored the Age (`info.scored`)?
  // The card it used names the token; a save whose card is no longer drawn gets the Age's own mark.
  if (!info.scored.includes(e.id)) return <div className="sl-cell"><Socket title={`${who} ${e.isMe ? 'have' : 'has'} not scored the ${ageName(info.eraName)} yet`} /></div>;
  const scoredWith = info.objectives.find((o) => o.scorers.includes(e.id));
  if (!scoredWith) return <div className="sl-cell"><Token e={e} icon={s.icon} title={`${who} scored the ${ageName(info.eraName)}`} /></div>;
  return <div className="sl-cell"><Token e={e} icon={FAMILY_ICON[scoredWith.family as ObjectiveFamily]} title={`${who} scored the ${ageName(info.eraName)} with: ${scoredWith.text}`} /></div>;
}

/** An Age's status for the viewer, in one line. */
function eraLine(s: Source): string {
  return s.era!.myScored ? 'You scored this Age.' : 'Pay this card’s price to take its VP. It never expires, but the price rises each time a new Age begins.';
}

/** One line for the empires a detail list leaves out because you haven't met them. */
function UnmetNote({ model }: { model: VpModel }) {
  const n = model.empires.filter((e) => e.unmet).length;
  return n ? <p className="sl-detail-note">{n === 1 ? '1 empire' : `${n} empires`} not met yet. Explore to meet them.</p> : null;
}

function RowDetail({ model, s, kind }: { model: VpModel; s?: Source; kind: 'work' | 'goal' | 'heldGoal' | 'capital' | 'era' }) {
  if (kind === 'goal' || kind === 'heldGoal') {
    return <div className="sl-detail">
      <p className="sl-detail-rule">{kind === 'heldGoal' ? 'These faction goals score 2 VP while their condition or item is held; they can be lost.' : 'These faction goals score 2 VP once and are kept for good.'}</p>
      <ul className="sl-goals">
        {model.empires.filter((e) => !e.unmet && Boolean(e.goal.live || e.goal.held) === (kind === 'heldGoal')).map((e) => {
          const g = e.goal;
          const done = g.owners.length > 0;
          return <li key={e.id} className={e.isMe ? 'me' : ''} style={empireVars(e)}>
            <CrestMedallion faction={e.faction} color={e.ink} size={18} />
            <div>
              <span className="sl-goal-title"><b>{e.isMe ? 'Your goal' : e.name}: {g.name}</b><VpSeal vp={g.vp} className="inline sl-seal" /></span>
              <span className="sl-goal-rule">{g.rule}.{g.live && !g.held ? ' Lost the turn it stops holding.' : ''}</span>
              {g.held && g.holdNote && <span className="sl-goal-note">{g.holdNote}</span>}
              {g.heldAt && <button type="button" className="btn quiet sl-locate" onClick={() => { useGame.getState().set({ vpExpanded: false }); useGame.getState().jumpTo(g.heldAt!); }}>Show on map</button>}
              {e.isMe && g.progress && !done && <Meter p={g.progress} color={e.ink} />}
            </div>
            <span className={`sl-goal-state${done ? ' done' : ''}`}>{done ? (g.held ? `Held by ${model.empires.find((x) => x.id === g.owners[0])?.name ?? 'another empire'}` : 'Done') : 'Not yet'}</span>
          </li>;
        })}
      </ul>
      <UnmetNote model={model} />
    </div>;
  }
  if (kind === 'capital') {
    return <div className="sl-detail">
      <p className="sl-detail-rule">Hold a rival's first capital: 1 VP while you hold it. You lose the point if anyone takes the city or you raze it. The Celts keep the point of a capital they sack.</p>
      <ul className="sl-goals">
        {model.empires.filter((e) => !e.unmet).map((e) => {
          const names = model.capitals.find((c) => c.owner === e.id)?.names ?? [];
          return <li key={e.id} className={e.isMe ? 'me' : ''} style={empireVars(e)}>
            <CrestMedallion faction={e.faction} color={e.ink} size={18} />
            <div><span className="sl-goal-title"><b>{e.isMe ? 'You' : e.name}</b></span><span className="sl-goal-rule">{names.length ? names.join(', ') : 'No rival capital held'}</span></div>
            <span className={`sl-goal-state${names.length ? ' done' : ''}`}>{names.length} VP</span>
          </li>;
        })}
      </ul>
      <UnmetNote model={model} />
    </div>;
  }
  if (!s) return null;
  if (kind === 'work') {
    const building = s.facts.filter((f) => f.label && !s.owners.includes(f.id));
    return <div className="sl-detail">
      <p className="sl-detail-rule">{s.rule}</p>
      <p className="sl-detail-note">A world wonder gives its builder {GREAT_WORK_VP} VP while they hold it. Capturing it takes that VP away, and the captor scores nothing.{building.length ? ` Known builders: ${building.map((f) => `${model.empires.find((e) => e.id === f.id)?.name} (${f.label})`).join(', ')}.` : ' No known wonder is under construction.'}</p>
    </div>;
  }
  const info = s.era!;
  // The capital and wonder exception belongs only to the two capture cards.
  const captureCard = info.objectives.some((o) => o.kind === 'HumbleTheMighty' || o.kind === 'Breach');
  return <div className={`sl-detail sl-era${info.myScored ? ' scored' : ''}`}>
    <p className="sl-detail-rule">{eraLine(s)} <span className="sl-detail-fine">{`${info.myScored ? '' : 'Every payment is public. '}${captureCard ? 'Humble the mighty and Breach are not paid: the captures score by themselves, and capitals and wonder cities never count.' : ''}`}</span></p>
    <EraObjectives model={model} s={s} />
  </div>;
}

type Row = { id: string; kind: 'work' | 'goal' | 'heldGoal' | 'capital' | 'era'; name: ReactNode; rule: string; vp: number; s?: Source; numeral?: string; dim?: boolean; status?: string };

/** The viewer's standing in an Age, as one or two words beside its name. */
function eraStatusWord(s: Source): string {
  return s.era!.myScored ? 'scored' : 'open to every empire';
}

function rowsOf(model: VpModel): { kept: Row[]; held: Row[]; eras: Row[] } {
  const kept: Row[] = [
    ...model.works.filter((s) => !s.live && !s.held).map((s): Row => ({ id: s.id, kind: 'work', name: s.name, rule: 'Complete a world wonder', vp: s.vp, s })),
    { id: 'goal', kind: 'goal', name: 'Faction goals', rule: 'Kept once scored', vp: 2 },
  ];
  const held: Row[] = [
    ...model.works.filter((s) => s.live || s.held).map((s): Row => ({ id: s.id, kind: 'work', name: s.name, rule: s.rule, vp: s.vp, s })),
    { id: 'held-goal', kind: 'heldGoal', name: 'Faction goals', rule: 'Lost when the condition or item is lost', vp: 2 },
    { id: 'capitals-held', kind: 'capital', name: 'Rival capitals', rule: "Hold a rival's first capital: 1 VP while you hold it", vp: 1 },
  ];
  const eras: Row[] = model.eras.map((s): Row => ({
    id: s.id, kind: 'era', name: s.era!.eraName, numeral: roman(s.era!.era), rule: '', vp: s.vp, s,
    dim: s.era!.entered.length === 0 && s.owners.length === 0, status: eraStatusWord(s),
  }));
  return { kept, held, eras };
}

/** The column head: the empire, its VP, a 10-pip track, the hold countdown and decadence when they apply. */
function ColumnHead({ row, e, span, showDecadence }: { row: VpRow; e: VpEmpire; span: number; showDecadence: boolean }) {
  const first = row.members[0]?.id === e.id;
  const shortName = e.name.replace(/^Switzerland · AI /, 'Swiss · AI ');
  // An empire you haven't met shows only its rank and VP, as in the rivals table: no portrait, name, AI level, Gold or decadence.
  const hide = e.unmet;
  return <th scope="col" className={`sl-col${e.isMe ? ' mine' : ''}${first ? ' first' : ''}${span > 1 ? ' team' : ''}${row.isMine && span > 1 ? ' own-team' : ''}${hide ? ' unmet' : ''}`} style={hide ? undefined : empireVars(e)}>
    <span className="sl-rank" aria-label={`Rank ${row.rank}`}>{first ? roman(row.rank) : ''}</span>
    {hide ? <EmpireCrest e={e} size={30} /> : <PortraitRoundel faction={e.faction} size={30} color={e.ink} />}
    <span className="sl-col-name" title={hide ? 'An unknown empire' : e.name}>{e.isMe ? 'You' : hide ? 'Unknown' : shortName}</span>
    {hide ? <small className="sl-ai-level sl-not-met">Not met yet</small> : e.aiLevel && <small className="sl-ai-level">AI · {e.aiLevel}</small>}
    <span className="sl-col-vp"><b>{row.vp}</b><small>/{row.target} VP</small></span>
    {!hide && <span className="sl-gold" title={`${e.isMe ? 'Your' : 'Its'} treasury: every empire's Gold is public`}><Amount n={e.gold} unit="Gold" /></span>}
    {first && <VpPips className="sl-pips" vp={row.vp} target={row.target} mine={e.isMe} />}
    {first && row.hold && <span className={`sl-hold${row.isMine ? ' mine' : ''}`} title={holdWords(row)}>{row.isMine ? (span > 1 ? 'Your team wins in' : 'You win in') : 'Wins in'} {row.hold.left}</span>}
    {showDecadence && !hide && e.decadence > 0 && <span className="sl-decadence" title={`Power ${e.power}; ${e.lead}% above the average empire. Decadence slows city growth ${e.decadence}% and cuts Production, Gold and Science ${e.decadence}%.`}>decadence −{e.decadence}%</span>}
  </th>;
}

const ORDINAL = ['1st', '2nd', '3rd', '4th', '5th', '6th', '7th', '8th'];

/** Phone: one empire's card in the race — who, its VP against the target, then each way it scores, in words. */
function PhoneEmpireCard({ model, row, e, showDecadence, ranked, diplomacy }: {
  model: VpModel; row: VpRow; e: VpEmpire; showDecadence: boolean; ranked: boolean;
  diplomacy?: { relation: string; incoming: number; onOpen: () => void } | null;
}) {
  const who = e.isMe ? 'You' : e.unmet ? 'Unknown empire' : e.name;
  const team = row.members.length > 1;
  const first = row.members[0]?.id === e.id;
  const line = (key: string, icon: string, label: string, value: ReactNode, vp: number, extra?: ReactNode) => <li key={key} className={`slp-line${vp ? ' scored' : ''}`}>
    <span className="slp-line-icon" aria-hidden="true"><Glyph name={icon} size={16} /></span>
    <span className="slp-line-text"><b>{label}</b><span>{value}</span>{extra}</span>
    {vp > 0 && <VpSeal vp={vp} className="inline sl-seal" />}
  </li>;
  const lines: ReactNode[] = [];
  if (!e.unmet) {
    // Faction goals: the ones it scores now (its own, or a held goal it holds), then its own if not yet scored.
    const goals = e.held.filter((s) => s.kind === 'goal');
    const g = e.goal;
    const ownScored = goals.some((s) => s.id === g.id);
    goals.forEach((s) => lines.push(line(s.id, s.icon, s.only && s.only !== e.id ? 'Held goal' : 'Faction goal', `${s.name}${s.live || s.held ? ' · held, can be lost' : ' · done'}`, s.vp)));
    if (!ownScored) {
      const done = g.owners.length > 0;
      const status = done ? `held by ${model.empires.find((x) => x.id === g.owners[0])?.name ?? 'another empire'}` : 'not yet';
      lines.push(line(g.id, g.icon, 'Faction goal', `${g.name} · ${status}`, 0, e.isMe && g.progress && !done ? <Meter p={g.progress} color={e.ink} /> : null));
    }
    // World wonders: held, then under way.
    model.works.forEach((s) => {
      const f = s.facts.find((x) => x.id === e.id);
      if (s.owners.includes(e.id)) lines.push(line(s.id, s.icon, 'World wonder', f?.label ?? s.name, s.vp));
      else if (f?.label) lines.push(line(s.id, s.icon, 'World wonder', `Building ${f.label}`, 0));
    });
    if (!model.works.some((s) => s.owners.includes(e.id) || s.facts.some((f) => f.id === e.id && f.label))) lines.push(line('work', 'vp', 'World wonder', 'None', 0));
    const caps = model.capitals.find((c) => c.owner === e.id)?.names ?? [];
    lines.push(line('caps', 'city', 'Rival capitals', caps.length ? caps.join(', ') : 'None held', caps.length));
    const ages = model.eras.filter((s) => s.era!.scored.includes(e.id));
    if (model.eras.length) lines.push(line('ages', 'milestone-six-techs', 'Ages', ages.length ? ages.map((s) => s.era!.eraName).join(', ') : 'None scored yet', ages.reduce((n, s) => n + s.vp, 0)));
  }
  return <li className={`slp-card${e.isMe ? ' mine' : ''}${e.unmet ? ' unmet' : ''}`} style={e.unmet ? undefined : empireVars(e)} aria-label={`${who}: ${row.vp} of ${row.target} VP`}>
    <div className="slp-card-head">
      {e.unmet ? <EmpireCrest e={e} size={40} /> : <PortraitRoundel faction={e.faction} size={40} color={e.ink} eager />}
      <span className="slp-who">
        <b>{who}</b>
        <small>{[ranked ? ORDINAL[row.rank - 1] ?? `#${row.rank}` : null, team ? (row.isMine ? 'your team' : 'team') : null, e.unmet ? 'not met yet' : e.aiLevel ? `AI ${e.aiLevel}` : null].filter(Boolean).join(' · ')}</small>
      </span>
      <span className="slp-vp"><b>{row.vp}</b><small>/ {row.target} VP</small></span>
    </div>
    <VpPips className="slp-pips" vp={row.vp} target={row.target} perRow={10} mine={row.isMine} />
    {first && row.hold && <p className={`slp-hold${row.isMine ? ' mine' : ''}`}>{row.isMine ? (team ? 'Your team wins in' : 'You win in') : 'Wins in'} {row.hold.left}</p>}
    {showDecadence && !e.unmet && e.decadence > 0 && <p className="slp-note">Decadence −{e.decadence}%: slower growth and less Production, Gold and Science.</p>}
    {!e.unmet && <ul className="slp-lines">{lines}</ul>}
    {!e.unmet && <p className="slp-gold"><Amount n={e.gold} unit="Gold" /> in the treasury</p>}
    {diplomacy && <div className="slp-actions">
      <button
        type="button"
        className="btn slp-diplomacy"
        data-testid={`ledger-diplomacy-${row.team}`}
        data-rival-team={String(row.team)}
        onClick={diplomacy.onOpen}
      >
        <span>Diplomacy · {diplomacy.relation}{diplomacy.incoming > 0 ? ` · ${diplomacy.incoming} ${diplomacy.incoming === 1 ? 'offer' : 'offers'}` : ''}</span>
      </button>
    </div>}
  </li>;
}

/** Phone: two or more unmet empires at 0 VP with the same target, as one card (the Rivals table's fold). */
function PhoneUnmetFold({ count, target }: { count: number; target: number }) {
  return <li className="slp-card unmet slp-unmet-fold" data-testid="ledger-unmet-fold" aria-label={`${count} empires not met yet: 0 of ${target} VP each`}>
    <div className="slp-card-head">
      <span className="vh-unknown" style={{ ['--us' as string]: '40px' }} aria-hidden="true">?</span>
      <span className="slp-who"><b>{count} empires</b><small>not met yet</small></span>
      <span className="slp-vp"><b>0</b><small>/ {target} VP</small></span>
    </div>
  </li>;
}

function HoldDetails({ view, row, close }: { view: PlayerView; row: VpRow; close: () => void }) {
  const { sources, exposed, known, permanent } = holdBreakdown(view, row);
  const needed = lossToReset(row);
  return <section className={`sl-countdown${row.isMine ? ' mine' : ''}`} aria-label={holdWords(row)}>
    <h3>{holdWords(row)} <small>{row.vp}/{row.target} VP</small></h3>
    <p>{permanent
      ? 'Enough VP are permanent to keep the count going.'
      : `The count resets with a net loss of ${needed} VP by turn’s end.`}
      {known && sources && <> <b>{sources.secured} permanent · {exposed} at risk</b></>}
    </p>
    {sources && sources.stakes.length > 0 && <div className="sl-stakes">
      {sources.stakes.map(({ name, vp, at }, i) => at
        ? <button type="button" key={i} onClick={() => { close(); useGame.getState().jumpTo(at, true); }}>
          {name} · {vp} VP <span>Show on map</span>
        </button>
        : <span key={i}>{name} · {vp} VP</span>)}
    </div>}
  </section>;
}

export function ScoreLedger({ model, turn, close, closeRef }: { model: VpModel; turn: number; close: () => void; closeRef: React.RefObject<HTMLButtonElement | null> }) {
  // The Age in focus is the newest one you have not scored: every empire can score it from the turn it begins. It opens
  // with the ledger, so its card is in view.
  const current = [...model.eras].reverse().find((s) => !s.era!.myScored);
  const [open, setOpen] = useState<string | null>(() => current?.id ?? null);
  const toggle = (id: string) => setOpen((o) => (o === id ? null : id));
  const phone = usePhoneLayout();
  const body = useRef<HTMLDivElement>(null);
  const view = useGame((s) => s.views?.[s.seat]);
  const seat = useGame((s) => s.seat);
  const orders = useGame((s) => s.orders);
  const errors = useGame((s) => s.errors);
  const humans = useGame((s) => s.humans);
  const readOnly = useGame(isReadOnlyObserver);
  const live = view && !view.finished && !view.continued_after_victory;
  const countdowns = live && model.holds.map((row) => <HoldDetails key={row.team} view={view} row={row} close={close} />);
  const diplomacy = phone && live && !readOnly;
  const rival = diplomacy && coalitionTarget(view);
  const pact = diplomacy && view.diplomacy?.pact && pactAgainstYouLine(view, view.diplomacy.pact);
  const incomingByTeam = diplomacy
    ? pendingDecisions(view, orders[seat] ?? [], errors[seat] ?? [], { humans, orders, errors })
      .filter((d): d is Extract<ReturnType<typeof pendingDecisions>[number], { kind: 'diplomacy' }> => d.kind === 'diplomacy')
      .reduce((acc, d) => acc.set(d.team, (acc.get(d.team) ?? 0) + 1), new Map<number, number>())
    : null;
  const seatOrders = orders[seat] ?? [];
  const seatErrors = errors[seat] ?? [];
  const phoneDiplomacyFor = (row: VpRow, e: VpEmpire) => {
    if (!diplomacy || !view || e.isMe || e.unmet || row.team === view.team) return null;
    if (!view.players.some((p) => p.id === e.id && p.alive)) return null;
    const rel = relationWith(view, row.team);
    const declaredWar = rel?.state !== 'War' && seatOrders.some((o, i) =>
      o.type === 'DeclareWar' && o.against === row.team && !seatErrors.some((err) => err.index === i));
    const allianceOffered = rel?.state === 'Peace' && seatOrders.some((o) =>
      o.type === 'ProposeTreaty' && o.kind === 'Alliance' && o.to === row.team);
    const relation = declaredWar ? 'War declared' : allianceOffered ? 'Alliance offered' : rel?.state ?? 'War';
    return {
      relation,
      incoming: incomingByTeam?.get(row.team) ?? 0,
      onOpen: () => {
        feel.select();
        useGame.getState().set({ vpExpanded: false, diplomacyOpen: true, diplomacyTeam: row.team });
      },
    };
  };
  // The ledger opens on the open Age, so its cards and claims are in view, not below the held rows.
  useEffect(() => {
    if (!current || (live && model.holds.length)) return;
    // The sheet's dialog opens in its own effect, which runs after this one: until then the body has no layout, so wait a frame.
    const frame = requestAnimationFrame(() => {
      const box = body.current;
      const row = box?.querySelector<HTMLElement>(`[data-row="${current.id}"]`);
      if (!box || !row) return;
      // Scroll so the Ages heading is the first thing under the column heads.
      const sections = [...box.querySelectorAll<HTMLElement>('tr.sl-section')].filter((t) => t.offsetTop <= row.offsetTop);
      const lastSection = sections[sections.length - 1];
      const top = lastSection ? lastSection.offsetTop : row.offsetTop;
      box.scrollTop = Math.max(0, top - (box.querySelector('thead')?.getBoundingClientRect().height ?? 0));
    });
    return () => cancelAnimationFrame(frame);
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
  const columns = model.rows.flatMap((row) => row.members.map((e) => ({ row, e })));
  const n = columns.length;
  const { kept, held, eras } = rowsOf(model);
  const target = model.rows[0]?.target ?? 10;

  const renderRow = (r: Row) => {
    const isOpen = open === r.id;
    const cells = columns.map(({ e }) => {
      let cell: ReactNode;
      if (e.unmet) cell = <div className="sl-cell" title="Not met yet"><span className="sl-unknown-cell"><EmpireCrest e={e} size={18} /></span></div>;
      else if (r.kind === 'work') cell = <WorkCell s={r.s!} e={e} />;
      else if (r.kind === 'capital') cell = <CapitalCell model={model} e={e} />;
      else if (r.kind === 'goal' || r.kind === 'heldGoal') cell = <GoalCell model={model} e={e} held={r.kind === 'heldGoal'} />;
      else cell = <EraCell s={r.s!} e={e} />;
      return <td key={e.id} className={`${e.isMe ? 'mine' : ''}${e.id === columns[0]?.e.id ? ' first' : ''}${e.unmet ? ' unmet' : ''}`} style={e.unmet ? undefined : empireVars(e)}>{cell}</td>;
    });
    return <Fragment key={r.id}>
      <tr key={r.id} className={`sl-row k-${r.kind}${isOpen ? ' open' : ''}${r.dim ? ' dim' : ''}`} data-row={r.id}>
        <th scope="row" className="sl-label">
          <button type="button" className="sl-row-btn" aria-expanded={isOpen} aria-controls={`sl-detail-${r.id}`} onClick={() => toggle(r.id)} title={r.rule || undefined}>
            <span className="sl-chev" aria-hidden="true"><i className="sl-chev-fallback" /></span>
            {r.numeral && <span className="sl-numeral">{r.numeral}</span>}
            <span className="sl-label-text">
              <span className="sl-name">{r.name} <VpSeal vp={r.vp} className="inline sl-seal" />{r.status && <span className="sl-status">{r.status}</span>}</span>
              {r.rule && <span className="sl-rule">{r.rule}</span>}
            </span>
          </button>
        </th>
        {cells}
      </tr>
      {isOpen && <tr key={`${r.id}-detail`} className="sl-row-detail" id={`sl-detail-${r.id}`}><td colSpan={n + 1}><RowDetail model={model} s={r.s} kind={r.kind} /></td></tr>}
    </Fragment>;
  };

  const subs = {
    kept: 'Faction goals +2 each',
    held: 'You lose these points if you lose the city, tile or goal. Faction goals +2. World wonders and rival capitals +1.',
    eras: `+1 each, +2 from the ${TWO_VP_AGE} · kept for good · pay an Age’s card any time after it begins`,
  };
  const head = <header className="sl-head">
    <div>
      {/* A phone's top bar already names the turn. */}
      <span className="sl-kick"><Star size={8} /> Victory points{phone ? '' : ` · turn ${turn}`}</span>
      <h2 id="vh-sheet-title">Score ledger</h2>
    </div>
    <p className="sl-win">The first team to hold <b>{target} VP</b> for 10 turns wins. World wonders, rival capitals and goals can be lost; Age points stay earned.</p>
    <button ref={closeRef} type="button" className="btn quiet vh-close" onClick={close} aria-label="Close score ledger">Close <kbd className="kbd">Esc</kbd></button>
  </header>;

  if (phone) {
    const wayRow = (r: Row) => {
      const isOpen = open === r.id;
      return <li key={r.id} className={`slp-way k-${r.kind}${isOpen ? ' open' : ''}${r.dim ? ' dim' : ''}`} data-way={r.id}>
        <button type="button" className="slp-way-btn" aria-expanded={isOpen} aria-controls={`sl-detail-${r.id}`} onClick={() => toggle(r.id)}>
          <span className="sl-chev" aria-hidden="true"><i className="sl-chev-fallback" /></span>
          {r.numeral && <span className="sl-numeral">{r.numeral}</span>}
          <span className="slp-way-text">
            <span className="slp-way-name">{r.name} <VpSeal vp={r.vp} className="inline sl-seal" /></span>
            {(r.status || r.rule) && <span className="slp-way-rule">{r.status ?? r.rule}</span>}
          </span>
        </button>
        {isOpen && <div id={`sl-detail-${r.id}`}><RowDetail model={model} s={r.s} kind={r.kind} /></div>}
      </li>;
    };
    const waySection = (title: string, sub: string, rows: Row[]) => rows.length ? <section className="slp-ways-group">
      <h4>{title}</h4><p>{sub}</p>
      <ul>{rows.map(wayRow)}</ul>
    </section> : null;
    // Yours first, then the race in rank order. Unmet empires at 0 VP fold into one card; a rank means nothing while
    // the VP it ranks are tied at 0.
    const cards = [...columns].sort((a, b) => Number(b.e.isMe) - Number(a.e.isMe));
    const foldOf = unmetFolds(model.rows);
    const tiedAtZero = (row: VpRow) => row.vp === 0 && model.rows.filter((r) => r.vp === 0).length > 1;
    // On a phone the two "Faction goals" rows say which is which in their names.
    const named = (r: Row): Row => r.kind === 'goal' ? { ...r, name: 'Goals you keep once scored', rule: '' } : r.kind === 'heldGoal' ? { ...r, name: 'Goals you must keep holding', rule: '' } : r;
    return <>
      {head}
      <div className="sl-body slp-body" ref={body}>
        {countdowns}
        {rival && <CoalitionStrip view={view} rival={rival} />}
        {pact && <div className="rv-coalition" role="status">{pact.head} {pact.detail}</div>}
        <ol className="slp-cards" aria-label="The race">
          {cards.map(({ row, e }) => {
            const folded = foldOf(row);
            if (folded) {
              if (row !== folded[0] || e !== row.members[0]) return null;
              return <PhoneUnmetFold key={`unmet-fold-${row.target}`} count={folded.reduce((n, r) => n + r.members.length, 0)} target={row.target} />;
            }
            return <PhoneEmpireCard key={e.id} model={model} row={row} e={e} showDecadence={model.raceRules.rules.decadenceSlope > 0} ranked={!tiedAtZero(row)} diplomacy={phoneDiplomacyFor(row, e)} />;
          })}
        </ol>
        <h3 className="slp-ways-title">How to score</h3>
        {waySection('Kept for good', subs.kept, kept.map(named))}
        {waySection('Held', subs.held, held.map(named))}
        {waySection('Ages', subs.eras, eras)}
      </div>
    </>;
  }

  const section = (title: string, sub: string, icon: string) => <tr className="sl-section"><th scope="colgroup" colSpan={n + 1}><span className="sl-sec"><Icon name={icon} size={11} />{title}<span className="sl-sec-sub">{sub}</span></span><span className="sl-sec-rule" /></th></tr>;

  return <>
    {head}
    <div className="sl-body" ref={body}>
      {countdowns}
      <table className="sl-table">
        <thead>
          <tr className="sl-cols">
            <th scope="col" className="sl-corner"><span className="sl-corner-text">How to score</span><span className="sl-corner-sub">{columns.some(({ e }) => e.isMe) ? 'The race, best first. Your column is gilt.' : 'The race, best first.'}</span></th>
            {columns.map(({ row, e }) => <ColumnHead key={e.id} row={row} e={e} span={row.members.length} showDecadence={model.raceRules.rules.decadenceSlope > 0} />)}
          </tr>
        </thead>
        <tbody>
          {section('Kept for good', subs.kept, 'vp')}
          {kept.map(renderRow)}
          {section('Held', subs.held, 'vp')}
          {held.map(renderRow)}
          {section('Ages', subs.eras, 'milestone-six-techs')}
          {eras.map(renderRow)}
        </tbody>
      </table>
    </div>
  </>;
}
