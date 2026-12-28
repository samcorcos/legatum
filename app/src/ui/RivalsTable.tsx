import { Fragment, type ReactNode } from 'react';
import { possessiveName } from '../plural';
import type { PlayerView } from '../types';
import { unmetFolds, type VpModel, type VpRow } from '../vpModel';
import { empireOfPlayer, empireTitle } from '../empires';
import { CounterDelta } from '../celebrate/MomentLane';
import { Roll } from './settle';
import { PortraitRoundel } from './premium';
import { TreatyEmblem } from './ringMedallion';
import { bordersOpen } from '../deals';
import { empireVars } from './vpParts';
import { Icon } from './bits';
import { Tip } from './Tip';
import { HOLD_TURNS } from '../victoryHold';
import { inScoreOrder, isScoreGame, partText, scoreTurnLimit, teamScores, thousands, type ScoreRow } from '../score';
import { AgeEffectChips, CapitalChip, ClosedChip, DecadenceChip, LeadChip, TombChip, type RowRelation } from './VpHoldings';
import { STRONG_ARMY_RATIO, teamStats, type RivalStats } from '../raceView';
import './rivals.css';


/** A table number: "1,396", and "23k" from 10,000 up so five digits never overrun a narrow column. */
export function shortNumber(n: number): string {
  return Math.abs(n) >= 10_000 ? `${Math.round(n / 1000)}k` : exact(n);
}
const exact = (n: number) => n.toLocaleString('en-US');

/** Portraits a row shows before the rest fold into a "+N" roundel, so a big team never squeezes its name to one letter a line. */
export const MAX_CRESTS = 2;
const crests = <T,>(members: T[]) => members.length > MAX_CRESTS ? members.slice(0, MAX_CRESTS - 1) : members;

/** " · AI 2" tells twin rows apart, so a wrap may fall before the dot but never strands the number. */
const keepSuffix = (name: string) => name.replace(/ · AI (\d+)/g, ' ·\u00a0AI\u00a0$1');

/** Moved to `raceView.ts` (shared with the phone's empire page). */
export { STRONG_ARMY_RATIO, teamStats, type RivalStats };

/** What each column of the rivals table counts: the hover text on its icon (an icon alone never explains itself). */
export const COLUMN_TIPS = {
  vp: (target: number) => <><b>Victory points (VP)</b><div>Hold {target} VP for {HOLD_TURNS} turns to win.</div></>,
  gold: <><b>Gold</b><div>Gold in the treasury.</div></>,
  army: <><b>Army points</b><div>The fighting strength of all its units. Red: {STRONG_ARMY_RATIO} times yours or more.</div></>,
  cities: <><b>Cities</b><div>How many cities it owns.</div></>,
  score: (limit: number) => <><b>Score</b><div>The highest score after turn {limit} wins.</div></>,
  science: <><b>Science</b><div>Science per turn.</div></>,
};

/** A score game's row tip: the parts of the team's score, public for every empire met or not. */
function scoreTip(r: ScoreRow) {
  const parts = r.lines.filter((l) => l.count > 0);
  return <><b>Score {thousands(r.score)}</b>{parts.length ? parts.map((l) => <div key={l.part}>{partText(l)}</div>) : <div>Nothing scored yet.</div>}</>;
}

/**
 * The rivals table (user, 2026-11-25, after Civ 6's rival list): every empire at a glance, ranked by VP, with its
 * Peace or War and its public Gold, army, cities and Science per turn. An empire you haven't met shows only its VP.
 */
export function RivalsTable({ view, model, relationOf, onOpen, observerPerspective, below }: {
  view: PlayerView;
  model: VpModel;
  relationOf: (row: VpRow) => RowRelation | null;
  onOpen: (team: number) => void;
  observerPerspective?: 'god' | number;
  /** Shown right under one team's row: the coalition strip under a runaway leader (`CoalitionStrip`). */
  below?: { team: number; node: ReactNode } | null;
}) {
  const observing = observerPerspective !== undefined;
  const mine = model.rows.find((r) => r.isMine);
  const myArmy = mine ? teamStats(view, mine).army : 0;
  const target = (mine ?? model.rows[0])?.target ?? 10;
  // A score game: one list, best score first, each row's number is its score and its tip the parts.
  const scores = isScoreGame(view) ? teamScores(view, { neutral: observing }) : null;
  const scoreOf = (team: number) => scores?.find((r) => r.team === team);
  const rows = scores ? inScoreOrder(model.rows, scores) : model.rows;
  // Unmet empires with no VP fold together, but only with others that share their target (team sizes can differ).
  const foldOf = observing ? () => null : unmetFolds(model.rows, (row) => !!relationOf(row)?.declared);
  return (
    <div className={`rivals${scores ? ' scored' : ''}`} role="table" aria-label="Rivals">
      <div className="rv-grid rv-head" role="row">
        <span role="columnheader">Empire</span>
        <span role="columnheader"><Tip hoverOnly placement="top" className="rv-head-tip" content={scores ? COLUMN_TIPS.score(view.turn_limit ?? scoreTurnLimit()) : COLUMN_TIPS.vp(target)}>{scores ? 'Score' : 'VP'}</Tip></span>
        <span role="columnheader" aria-label="Gold" className="rv-x"><Tip hoverOnly placement="top" className="rv-head-tip" content={COLUMN_TIPS.gold}><Icon name="yield-gold" size={13} /></Tip></span>
        <span role="columnheader" aria-label="Army points" className="rv-x"><Tip hoverOnly placement="top" className="rv-head-tip" content={COLUMN_TIPS.army}><Icon name="title-strongest-army" size={13} /></Tip></span>
        <span role="columnheader" aria-label="Cities" className="rv-x"><Tip hoverOnly placement="top" className="rv-head-tip" content={COLUMN_TIPS.cities}><Icon name="city" size={13} /></Tip></span>
        <span role="columnheader" aria-label="Science per turn" className="rv-x"><Tip hoverOnly placement="top" className="rv-head-tip" content={COLUMN_TIPS.science}><Icon name="yield-science" size={13} /></Tip></span>
      </div>
      {rows.map((row) => {
        // Unmet empires with no VP say nothing apart: they fold into one line where the first of them ranks.
        const folded = foldOf(row);
        if (folded) {
          if (row !== rows.find((r) => folded.includes(r))) return null;
          const best = scores ? Math.max(...folded.map((r) => scoreOf(r.team)?.score ?? 0)) : 0;
          return <div key={`unmet-fold-${row.target}`} className="rv-grid rv-row unmet rv-unmet-fold" role="row" data-testid="rivals-unmet-fold"
            aria-label={scores ? `${folded.length} empires not met yet: best score ${thousands(best)}` : `${folded.length} empires not met yet: 0 of ${row.target} VP each`}>
            <span className="rv-who" role="cell">{scores && <span className="rv-rank" aria-hidden="true">{scoreOf(folded.find((r) => scoreOf(r.team)?.score === best)?.team ?? row.team)?.rank}</span>}<span className="rv-crests"><span className="rv-unknown" aria-hidden="true">?</span></span><span className="rv-name-col"><span className="rv-name">{folded.length} empires</span></span></span>
            {scores ? <span className="rv-num rv-vp" role="cell"><b>{thousands(best)}</b></span>
              : <span className="rv-num rv-vp" role="cell"><b>0</b><small>/{row.target}</small></span>}
            <span className="rv-hidden rv-x" role="cell">Not met yet</span>
          </div>;
        }
        const s = teamStats(view, row);
        const rel = row.isMine ? null : relationOf(row);
        // A War names the enemy even before contact (`unmetTeam`), and so does your own declaration queued this turn.
        const unmet = row.unmet && !rel?.declared;
        const inspected = observing && observerPerspective !== 'god' && row.members.some((m) => m.id === observerPerspective);
        const strong = !observing && !row.isMine && !unmet && myArmy >= 0 && s.army > 0 && s.army >= myArmy * STRONG_ARMY_RATIO;
        const label = observing
          ? (unmet ? 'Unknown' : empireTitle(view, row.team))
          : row.isMine ? (row.members.length > 1 ? 'Your team' : 'You') : unmet ? 'Unknown' : row.unmet ? empireTitle(view, row.team) : row.label;
        const sc = scoreOf(row.team);
        const vp = sc
          ? <span className="rv-num rv-vp rv-score" role="cell" data-testid={`rivals-score-${row.team}`} data-celebration-counter={row.isMine ? 'vp' : undefined}><Tip hoverOnly placement="top" content={scoreTip(sc)}><b><Roll value={sc.score} format={thousands} /></b></Tip>{row.isMine && !observing && <CounterDelta counter="vp" />}</span>
          : <span className="rv-num rv-vp" role="cell" data-celebration-counter={row.isMine ? 'vp' : undefined}><b>{row.vp}</b><small>/{row.target}</small>{row.isMine && !observing && <CounterDelta counter="vp" />}</span>;
        const cells = unmet
          ? <span className="rv-hidden rv-x" role="cell">Not met yet</span>
          : <>
            <span className="rv-num rv-x" role="cell"><Tip hoverOnly content={`Gold in the treasury: ${exact(s.gold)}`}>{shortNumber(s.gold)}</Tip></span>
            <span className={`rv-num rv-x${strong ? ' strong' : ''}`} role="cell"><Tip hoverOnly content={strong ? `Army points ${exact(s.army)}: ${STRONG_ARMY_RATIO} times yours or more` : `Army points: ${exact(s.army)}`}>{shortNumber(s.army)}</Tip></span>
            <span className="rv-num rv-x" role="cell"><Tip hoverOnly content={`Cities: ${exact(s.cities)}`}>{shortNumber(s.cities)}</Tip></span>
            <span className="rv-num rv-x" role="cell"><Tip hoverOnly content={`Science per turn: ${exact(s.science)}`}>{shortNumber(s.science)}</Tip></span>
          </>;
        // A rival's name says its AI level and that the row opens Diplomacy (or switches perspective in Observer Mode).
        const nameTip = observing
          ? (inspected ? 'Click to return to God view.' : `Click to inspect ${possessiveName(empireTitle(view, row.team))} view.`)
          : row.isMine || unmet ? null : `${row.members.filter((m) => m.aiLevel).map((m) => `${row.members.length > 1 ? `${empireOfPlayer(view, m.id)}: ` : ''}AI · ${m.aiLevel}. `).join('')}Click to open Diplomacy.`;
        const who = <span className="rv-who" role="cell">
          {sc && <span className="rv-rank" aria-hidden="true">{sc.alive ? sc.rank : '–'}</span>}
          <span className="rv-crests">
            {unmet ? <span className="rv-unknown" aria-hidden="true">?</span>
              : crests(row.members).map((m) => <PortraitRoundel key={m.id} faction={m.faction} size={22} color={m.ink} />)}
            {!unmet && row.members.length > MAX_CRESTS && <Tip hoverOnly className="rv-more" content={row.members.map((m) => empireOfPlayer(view, m.id)).join(', ')}>+{row.members.length - MAX_CRESTS + 1}</Tip>}
          </span>
          <span className="rv-name-col">
            {nameTip ? <Tip hoverOnly placement="top" content={nameTip}><span className="rv-name">{keepSuffix(label)}</span></Tip> : <span className="rv-name">{keepSuffix(label)}</span>}
            {rel && !unmet && <Tip hoverOnly content={rel.title}><span className={`rv-rel ${rel.kind}${rel.declared ? ' declared' : ''}${rel.isNew ? ' new' : ''}`} data-relation={rel.text}>
              <TreatyEmblem kind={rel.kind === 'war' ? 'War' : rel.kind === 'alliance' ? 'Alliance' : 'Peace'} size={12} /><span className="rv-rel-text">{rel.text}</span>
            </span></Tip>}
          </span>
        </span>;
        // Public chips get their own line across the row, so a long one never runs into the numbers.
        const chips = !unmet && <span className="rv-status">
          {!observing && !row.isMine && bordersOpen(view, row.team) && <Tip hoverOnly content="Open Borders: your units may enter each other’s land."><span className="rv-borders" data-testid="rivals-open-borders"
            ><TreatyEmblem kind="OpenBorders" size={12} />Open Borders</span></Tip>}
          <ClosedChip members={row.members} />
          <TombChip members={row.members} />
          <AgeEffectChips members={row.members} />
          <LeadChip members={row.members} rules={model.raceRules.rules} />
          <DecadenceChip members={row.members} rules={model.raceRules.rules} />
          {!row.capitalStands && <CapitalChip row={row} nameOf={(e) => !observing && e.isMe ? 'You' : empireOfPlayer(view, e.id)} />}
        </span>;
        const highlight = observing ? inspected : row.isMine;
        const cls = `rv-grid rv-row${highlight ? ' mine' : ''}${unmet ? ' unmet' : ''}${rel?.kind === 'war' ? ' at-war' : ''}${row.hold ? ' holding' : ''}`;
        const aria = `${label}: ${sc ? `${sc.alive ? `rank ${sc.rank}, ` : ''}score ${thousands(sc.score)}` : `${row.vp} of ${row.target} VP`}${rel && !unmet ? `, ${rel.text}` : ''}${unmet ? '' : `, Gold ${s.gold}, army points ${s.army}, ${s.cities} cities, Science ${s.science} per turn`}`;
        const style = unmet ? undefined : empireVars(row.members[0]);
        if (observing) {
          return <button key={row.team} type="button" className={cls} style={style} role="row" aria-label={`${aria}. ${inspected ? 'Return to God view' : 'Inspect view'}`} onClick={() => onOpen(row.team)}>{who}{vp}{cells}{chips}</button>;
        }
        // A met rival's row opens Diplomacy with it; your own row and an unmet one are not buttons.
        const el = row.isMine || unmet
          ? <div className={cls} style={style} role="row" aria-label={aria}>{who}{vp}{cells}{chips}</div>
          : <button type="button" className={cls} style={style} role="row" data-rival-team={String(row.team)} aria-label={`${aria}. Open Diplomacy`} onClick={() => onOpen(row.team)}>{who}{vp}{cells}{chips}</button>;
        return <Fragment key={row.team}>{el}{below?.team === row.team && below.node}</Fragment>;
      })}
    </div>
  );
}
