// The score ledger: one table answers the questions a player opens this screen with. Who's winning: the empires are the
// columns, in rank order, with their VP. How close am I: your column is gilt wherever it falls. How do they score: the
// two ways, missions and rival capitals, are the rows, split by what is kept for good and what can be lost. A row
// expands in place for its rule and the public facts behind it; nothing here recommends a route (user, 2026-10-06).
import { RULES } from '../data';
import { isScoreGame, ledgerName } from '../score';
import { Fragment, useState, type ReactNode } from 'react';
import { holdBreakdown, lossToReset } from '../holdSources';
import { useGame } from '../store';
import { Icon } from './bits';
import { Tip } from './Tip';
import { Amount } from './Amounts';
import { Glyph } from './ringMedallion';
import { CrestMedallion, Star, roman } from '../brand/ornaments';
import { PortraitRoundel } from './premium';
import { EmpireCrest, VpPips, VpSeal, empireVars, subjectOf } from './vpParts';
import { holdWords } from '../raceView';
import { keepNameTogether } from './nameWrap';
import { type VpEmpire, type VpModel, type VpRow } from '../vpModel';
import { pluralName, verbFor } from '../plural';
import type { PlayerView } from '../types';
import './scoreLedger.css';

/** A point marker: the empire's ink and the source's icon. */
function Token({ e, icon, title }: { e: VpEmpire; icon: string; title: string }) {
  return <Tip hoverOnly content={title}><span className={`sl-token${e.isMe ? ' mine' : ''}`} style={empireVars(e)} role="img" aria-label={title}><Glyph name={icon} size={13} /></span></Tip>;
}

function Socket({ title }: { title: string }) {
  return <Tip hoverOnly content={title}><span className="sl-socket" role="img" aria-label={title} /></Tip>;
}

/** A missions row: what this empire's missions score now, kept or held. */
function MissionCell({ model, e, held }: { model: VpModel; e: VpEmpire; held: boolean }) {
  const mine = model.missions.filter((m) => m.owners.includes(e.id) && m.live === held);
  if (!mine.length) return <div className="sl-cell"><Socket title={`${subjectOf(e)}: no mission scored here yet`} /></div>;
  return <div className="sl-cell"><span className="sl-tokens"><Token e={e} icon={mine[0]!.icon} title={mine.map((m) => `${m.name} · +${m.vp} VP`).join('\n')} />{mine.length > 1 && <b className="sl-times">×{mine.length}</b>}</span><small className="sl-under">+{mine.reduce((n, m) => n + m.vp, 0)} VP</small></div>;
}

/** The capitals row: one token per rival first capital this empire holds now, in its ink. */
function CapitalCell({ model, e }: { model: VpModel; e: VpEmpire }) {
  const names = model.capitals.find((c) => c.owner === e.id)?.names ?? [];
  const who = subjectOf(e);
  const holds = e.isMe ? 'hold' : verbFor(e.name, 'hold');
  if (!names.length) return <div className="sl-cell"><Socket title={`${who} ${holds} no rival's first capital`} /><small className="sl-under">None held</small></div>;
  return <div className="sl-cell">
    <span className="sl-tokens">{names.map((n) => <Token key={n} e={e} icon="city" title={`${who} ${holds} ${n} · 1 VP while ${e.isMe ? 'you hold' : pluralName(e.name) ? 'they hold' : 'it holds'} it`} />)}</span>
    <small className="sl-under">{names.join(', ')}</small>
  </div>;
}

/** One line for the empires a detail list leaves out because you haven't met them. */
function UnmetNote({ model }: { model: VpModel }) {
  const n = model.empires.filter((e) => e.unmet).length;
  return n ? <p className="sl-detail-note">{n === 1 ? '1 empire' : `${n} empires`} not met yet. Explore to meet them.</p> : null;
}

function RowDetail({ model, row }: { model: VpModel; row: Row }) {
  if (row.kind === 'mission') return <div className="sl-detail"><ul className="sl-goals">{model.empires.filter((e) => !e.unmet).map((e) => {
    const mine = model.missions.filter((m) => m.owners.includes(e.id) && m.live === row.held);
    return <li key={e.id} className={e.isMe ? 'me' : ''} style={empireVars(e)}><CrestMedallion faction={e.faction} color={e.ink} size={18} />
      <div><span className="sl-goal-title"><b>{e.isMe ? 'You' : e.name}</b></span><span className="sl-goal-rule">{mine.map((m) => m.name).join(', ') || 'None yet'}</span></div>
      <span className={`sl-goal-state${mine.length ? ' done' : ''}`}>{mine.reduce((n, m) => n + m.vp, 0)} VP</span></li>;
  })}</ul><UnmetNote model={model} /></div>;
  return <div className="sl-detail">
      <p className="sl-detail-rule">Hold a rival's first capital: 1 VP while you hold it. Original capitals cannot be razed; you lose the point if anyone takes the city.</p>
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

type Row = { id: string; kind: 'capital' | 'mission'; held: boolean; name: string; rule: string };
const MISSIONS_KEPT: Row = { id: 'missions-kept', kind: 'mission', held: false, name: 'Missions', rule: 'Kept once scored' };
const MISSIONS_HELD: Row = { id: 'missions-held', kind: 'mission', held: true, name: 'Missions', rule: 'Lost if the city is lost' };
const CAPITALS: Row = { id: 'capitals-held', kind: 'capital', held: true, name: 'Rival capitals', rule: "Hold a rival's first capital: 1 VP while you hold it" };

/** The column head: the empire, its VP, a 10-pip track, the hold countdown and decadence when they apply. */
function ColumnHead({ row, e, span, showDecadence }: { row: VpRow; e: VpEmpire; span: number; showDecadence: boolean }) {
  const first = row.members[0]?.id === e.id;
  // An empire you haven't met shows only its rank and VP, as in the rivals table: no portrait, name, AI level, Gold or decadence.
  const hide = e.unmet;
  // "Your team wins in 7" doesn't fit a column at 1000x600 with 8 empires.
  const alone = row.isMine && span === 1;
  return <th scope="col" className={`sl-col${e.isMe ? ' mine' : ''}${first ? ' first' : ''}${span > 1 ? ' team' : ''}${row.isMine && span > 1 ? ' own-team' : ''}${hide ? ' unmet' : ''}`} style={hide ? undefined : empireVars(e)}>
    <span className="sl-rank" aria-label={`Rank ${row.rank}`}>{first ? roman(row.rank) : ''}</span>
    {hide ? <EmpireCrest e={e} size={30} /> : <PortraitRoundel faction={e.faction} size={30} color={e.ink} />}
    <span className="sl-col-name" title={hide ? 'An unknown empire' : e.name}>{e.isMe ? 'You' : hide ? 'Unknown' : keepNameTogether(e.name)}</span>
    {hide ? <small className="sl-ai-level sl-not-met">Not met yet</small> : e.aiLevel && <small className="sl-ai-level">AI · {e.aiLevel}</small>}
    <span className="sl-col-vp"><b>{row.vp}</b><small>/{row.target} VP</small></span>
    {!hide && <span className="sl-gold" title={`${e.isMe ? 'Your' : 'Its'} treasury: every empire's Gold is public`}><Amount n={e.gold} unit="Gold" /></span>}
    {first && <VpPips className="sl-pips" vp={row.vp} target={row.target} mine={e.isMe} />}
    {first && row.hold && <span className={`sl-hold${row.isMine ? ' mine' : ''}`} title={holdWords(row)}>{row.hold.left === 0 ? (alone ? 'You win now' : 'Wins now') : <>{alone ? 'You win in' : 'Wins in'} {row.hold.left}</>}</span>}
    {showDecadence && !hide && e.decadence > 0 && <span className="sl-decadence" title={`Power ${e.power}; ${e.lead}% above the average empire. Decadence slows city growth ${e.decadence}% and cuts Production, Gold and Science ${e.decadence}%.`}>decadence −{e.decadence}%</span>}
  </th>;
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
  const [open, setOpen] = useState<string | null>(null);
  const toggle = (id: string) => setOpen((o) => (o === id ? null : id));
  const view = useGame((s) => s.views?.[s.seat]);
  const live = view && !view.finished && !view.continued_after_victory;
  const countdowns = live && model.holds.map((row) => <HoldDetails key={row.team} view={view} row={row} close={close} />);
  const columns = model.rows.flatMap((row) => row.members.map((e) => ({ row, e })));
  const n = columns.length;
  const target = (model.rows.find((r) => r.isMine) ?? model.rows[0])?.target ?? 10;

  const renderRow = (r: Row) => {
    const isOpen = open === r.id;
    const cells = columns.map(({ e }) => {
      let cell: ReactNode;
      if (e.unmet) cell = <div className="sl-cell" title="Not met yet"><span className="sl-unknown-cell"><EmpireCrest e={e} size={18} /></span></div>;
      else if (r.kind === 'mission') cell = <MissionCell model={model} e={e} held={r.held} />;
      else cell = <CapitalCell model={model} e={e} />;
      return <td key={e.id} className={`${e.isMe ? 'mine' : ''}${e.id === columns[0]?.e.id ? ' first' : ''}${e.unmet ? ' unmet' : ''}`} style={e.unmet ? undefined : empireVars(e)}>{cell}</td>;
    });
    return <Fragment key={r.id}>
      <tr key={r.id} className={`sl-row k-${r.kind}${isOpen ? ' open' : ''}`} data-row={r.id}>
        <th scope="row" className="sl-label">
          <button type="button" className="sl-row-btn" aria-expanded={isOpen} aria-controls={`sl-detail-${r.id}`} onClick={() => toggle(r.id)} title={r.rule}>
            <span className="sl-chev" aria-hidden="true"><i className="sl-chev-fallback" /></span>
            <span className="sl-label-text">
              <span className="sl-name">{r.name} <VpSeal vp={1} className="inline sl-seal" /></span>
              <span className="sl-rule">{r.rule}</span>
            </span>
          </button>
        </th>
        {cells}
      </tr>
      {isOpen && <tr key={`${r.id}-detail`} className="sl-row-detail" id={`sl-detail-${r.id}`}><td colSpan={n + 1}><RowDetail model={model} row={r} /></td></tr>}
    </Fragment>;
  };

  const subs = {
    kept: 'Classical, Medieval and Renaissance missions',
    held: 'You lose these points if you lose the city.',
  };
  const canLose = 'Rival capitals, and missions from the Industrial Age on, can be lost.';
  const head = <header className="sl-head">
    <div>
      <span className="sl-kick"><Star size={8} /> Victory points · turn {turn}</span>
      <h2 id="vh-sheet-title">{view ? ledgerName(view) : 'Score ledger'}</h2>
    </div>
    {view && isScoreGame(view)
      ? <p className="sl-win">Each VP adds <b>{RULES.blitz.score.Vp}</b> to your score. {canLose}</p>
      : <p className="sl-win">Hold <b>{target} VP</b> for 10 turns to win. {canLose}</p>}
    <button ref={closeRef} type="button" className="btn quiet vh-close" onClick={close} aria-label={view && isScoreGame(view) ? 'Close VP ledger' : 'Close score ledger'}>Close <kbd className="kbd">Esc</kbd></button>
  </header>;

  const section = (title: string, sub: string, icon: string) => <tr className="sl-section"><th scope="colgroup" colSpan={n + 1}><span className="sl-sec"><Icon name={icon} size={11} />{title}<span className="sl-sec-sub">{sub}</span></span><span className="sl-sec-rule" /></th></tr>;

  return <>
    {head}
    <div className="sl-body">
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
          {renderRow(MISSIONS_KEPT)}
          {section('Held', subs.held, 'vp')}
          {[MISSIONS_HELD, CAPITALS].map(renderRow)}
        </tbody>
      </table>
    </div>
  </>;
}
