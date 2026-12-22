import type { MouseEvent } from 'react';
import type { PlayerView } from '../types';
import type { VpModel, VpRow } from '../vpModel';
import { empireTitle } from '../empires';
import { CounterDelta } from '../celebrate/MomentLane';
import { PortraitRoundel } from './premium';
import { TreatyEmblem } from './ringMedallion';
import { bordersOpen } from '../deals';
import { empireVars, VpPips } from './vpParts';
import { Icon } from './bits';
import { Tip } from './Tip';
import { inScoreOrder, isBlitz, isScoreGame, ledgerName, ordinal, scoreChip, teamScores, thousands } from '../score';
import type { RowRelation } from './VpHoldings';
import { MAX_CRESTS, STRONG_ARMY_RATIO, shortNumber, teamStats } from './RivalsTable';
import './leaderRibbon.css';

const exact = (n: number) => n.toLocaleString('en-US');

/**
 * Civ 6-style horizontal leader ribbon at top-right (#992 Stage 2): met empires appear as
 * compact portrait medallions with stance rings and crisp VP badges; unmet 0-VP empires fold
 * into a single "+N" chip. Hover reveals full Gold/Army/Cities/Science stats; clicking a met
 * rival opens Diplomacy (or switches Observer perspective), while clicking your own medallion,
 * the "+N" chip, or the toggle button expands the full Rivals table popover on demand.
 */
export function LeaderRibbon({
  view,
  model,
  relationOf,
  onOpen,
  observerPerspective,
  rivalsOpen,
  onToggleRivals,
  onOpenScoreLedger,
  incomingDiplomacy,
}: {
  view: PlayerView;
  model: VpModel;
  relationOf: (row: VpRow) => RowRelation | null;
  onOpen: (team: number) => void;
  observerPerspective?: 'god' | number;
  rivalsOpen: boolean;
  onToggleRivals: (trigger?: HTMLElement | null) => void;
  onOpenScoreLedger: () => void;
  incomingDiplomacy: number;
}) {
  const observing = observerPerspective !== undefined;
  const mine = model.rows.find((r) => r.isMine);
  const myArmy = mine ? teamStats(view, mine).army : 0;
  // Blitz: the number under each medallion is the team's score, and yours says where you stand.
  const scoreRows = isScoreGame(view) ? teamScores(view, { neutral: observing }) : null;
  // Blitz breaks a VP tie on score, so an empire's hover card says it.
  const tieScores = isBlitz(view) ? teamScores(view, { neutral: observing }) : null;
  const scoreOf = (team: number) => scoreRows?.find((r) => r.team === team);

  const visibleRows: VpRow[] = [];
  const unmetZeroRows: VpRow[] = [];
  for (const row of scoreRows ? inScoreOrder(model.rows, scoreRows) : model.rows) {
    if (!row.members.length) continue;
    // In Observer God view, there is no personal seat: drop an eliminated Seat 0 just like any other fallen AI.
    if (observerPerspective === 'god' && !row.members.some((m) => view.players.find((p) => p.id === m.id)?.alive)) {
      continue;
    }
    const rel = row.isMine ? null : relationOf(row);
    const unmet = row.unmet && !rel?.declared;
    // In a score game every empire's score is public, so unmet empires stay in rank order as "?" medallions.
    if (!observing && !scoreRows && unmet && row.vp === 0 && !row.isMine) {
      unmetZeroRows.push(row);
    } else {
      visibleRows.push(row);
    }
  }

  const unmetTarget = unmetZeroRows[0]?.target ?? model.rows[0]?.target ?? 10;

  return (
    <div className="leader-ribbon" data-testid="leader-ribbon" role="group" aria-label="Leader ribbon">
      <div className="lr-track">
        {visibleRows.map((row) => {
          const s = teamStats(view, row);
          const rel = row.isMine ? null : relationOf(row);
          const unmet = row.unmet && !rel?.declared;
          const inspected = observing && observerPerspective !== 'god' && row.members.some((m) => m.id === observerPerspective);
          const strong = !observing && !row.isMine && !unmet && myArmy >= 0 && s.army > 0 && s.army >= myArmy * STRONG_ARMY_RATIO;
          const label = observing
            ? (unmet ? 'Unknown' : empireTitle(view, row.team))
            : row.isMine ? (row.members.length > 1 ? 'Your team' : 'You') : unmet ? 'Unknown' : row.unmet ? empireTitle(view, row.team) : row.label;
          const stanceClass = row.isMine && !observing
            ? 'mine'
            : rel?.kind === 'war' ? 'war'
            : rel?.kind === 'alliance' ? 'alliance'
            : unmet ? 'unmet'
            : 'peace';
          const multi = !unmet && row.members.length > 1;
          const shownMembers = row.members.length > MAX_CRESTS ? row.members.slice(0, MAX_CRESTS - 1) : row.members;
          const openBorders = !observing && !row.isMine && !unmet && bordersOpen(view, row.team);
          const sc = scoreOf(row.team);

          const tipContent = unmet ? (
            <div className="lr-tip">
              <div className="lr-tip-head"><b>Unknown empire</b><span>{sc ? `Score ${thousands(sc.score)}` : `${row.vp}/${row.target} VP`}</span></div>
              <div className="lr-tip-sub">Not met yet · Click to toggle Rivals ledger</div>
            </div>
          ) : (
            <div className="lr-tip">
              <div className="lr-tip-head">
                <b>{label}</b>
                {rel && <span className={`lr-tip-rel ${rel.kind}`}>{rel.text}</span>}
              </div>
              <div className="lr-tip-stats">
                {scoreOf(row.team) && <span>Score <b>{thousands(scoreOf(row.team)!.score)}</b></span>}
                <span>VP <b>{row.vp}/{row.target}</b></span>
                {tieScores && <span>Score <b>{thousands(tieScores.find((r) => r.team === row.team)?.score ?? 0)}</b></span>}
                <span><Icon name="yield-gold" size={11} /> <b>{exact(s.gold)}</b></span>
                <span className={strong ? 'strong' : undefined}><Icon name="title-strongest-army" size={11} /> <b>{exact(s.army)}</b></span>
                <span><Icon name="city" size={11} /> <b>{exact(s.cities)}</b></span>
                <span><Icon name="yield-science" size={11} /> <b>{exact(s.science)}</b></span>
              </div>
              {openBorders && <div className="lr-tip-note">Open Borders active</div>}
              {!row.capitalStands && <div className="lr-tip-note bad">Capital fallen</div>}
              <div className="lr-tip-sub">
                {observing
                  ? (inspected ? 'Click to return to God view' : `Click to inspect ${empireTitle(view, row.team)}`)
                  : row.isMine ? 'Click to toggle Rivals ledger'
                  : 'Click to open Diplomacy'}
              </div>
            </div>
          );

          const handleClick = (e: MouseEvent<HTMLButtonElement>) => {
            if (observing) {
              onOpen(row.team);
            } else if (row.isMine || unmet) {
              onToggleRivals(e.currentTarget);
            } else {
              onOpen(row.team);
            }
          };

          const scored = sc ? `score ${thousands(sc.score)}${row.isMine && !observing ? `, ${ordinal(sc.rank)}` : ''}, ` : '';
          const ariaLabel = observing
            ? `${label}: ${scored}${row.vp} of ${row.target} VP. ${inspected ? 'Return to God view' : 'Inspect view'}`
            : row.isMine
            ? `${label}: ${scored}${row.vp} of ${row.target} VP, Gold ${s.gold}, army ${s.army}, ${s.cities} cities, Science ${s.science}. Toggle Rivals ledger`
            : unmet
            ? `Unknown empire: ${scored}${row.vp} of ${row.target} VP. Toggle Rivals ledger`
            : `${label}: ${scored}${row.vp} of ${row.target} VP${rel ? `, ${rel.text}` : ''}, Gold ${s.gold}, army ${s.army}, ${s.cities} cities, Science ${s.science}. Open Diplomacy`;

          return (
            <Tip key={row.team} hoverOnly placement="bottom" content={tipContent}>
              <button
                type="button"
                className={`lr-medallion ${stanceClass}${inspected ? ' inspected' : ''}${row.hold ? ' holding' : ''}${rel?.isNew ? ' is-new' : ''}`}
                style={unmet ? undefined : empireVars(row.members[0])}
                data-testid={row.isMine ? 'leader-ribbon-mine' : unmet ? 'leader-ribbon-unknown' : `leader-ribbon-team-${row.team}`}
                data-rival-team={!row.isMine && !unmet ? String(row.team) : undefined}
                aria-label={ariaLabel}
                onClick={handleClick}
              >
                <span className={`lr-ring${multi ? ' multi' : ''}`}>
                  {unmet ? (
                    <span className="lr-unknown" aria-hidden="true">?</span>
                  ) : multi ? (
                    <span className="lr-multi-crests">
                      {shownMembers.map((m) => <PortraitRoundel key={m.id} faction={m.faction} size={22} color={m.ink} />)}
                      {row.members.length > MAX_CRESTS && <span className="lr-multi-more">+{row.members.length - MAX_CRESTS + 1}</span>}
                    </span>
                  ) : row.members[0] ? (
                    <PortraitRoundel faction={row.members[0].faction} size={30} color={row.members[0].ink} />
                  ) : null}
                  {rel && !unmet && (rel.kind === 'war' || rel.kind === 'alliance') && (
                    <span className={`lr-stance-badge ${rel.kind}`} aria-hidden="true">
                      <TreatyEmblem kind={rel.kind === 'war' ? 'War' : 'Alliance'} size={13} />
                    </span>
                  )}
                  {strong && !rel?.declared && rel?.kind !== 'war' && (
                    <span className="lr-threat-dot" aria-hidden="true" />
                  )}
                </span>
                <span
                  className="lr-vp"
                  data-celebration-counter={row.isMine && !observing ? 'vp' : undefined}
                >
                  {scoreOf(row.team) ? <b className="lr-score" data-testid="lr-score">{row.isMine && !observing ? scoreChip(scoreOf(row.team)!) : thousands(scoreOf(row.team)!.score)}</b>
                    : <VpPips vp={row.vp} target={row.target} perRow={row.target > 10 ? 10 : 5} mine={row.isMine && !observing} />}
                  {row.isMine && !observing && <CounterDelta counter="vp" />}
                </span>
              </button>
            </Tip>
          );
        })}

        {unmetZeroRows.length > 0 && (
          <Tip
            hoverOnly
            placement="bottom"
            content={
              <div className="lr-tip">
                <div className="lr-tip-head">
                  <b>{unmetZeroRows.length} unmet {unmetZeroRows.length === 1 ? 'empire' : 'empires'}</b>
                  <span>0/{unmetTarget} VP</span>
                </div>
                <div className="lr-tip-sub">Explore the map to meet them · Click to toggle Rivals ledger</div>
              </div>
            }
          >
            <button
              type="button"
              className="lr-unmet"
              data-testid="leader-ribbon-unmet"
              aria-label={`${unmetZeroRows.length} unmet ${unmetZeroRows.length === 1 ? 'empire' : 'empires'}: 0 of ${unmetTarget} VP each. Toggle Rivals ledger`}
              onClick={(e) => onToggleRivals(e.currentTarget)}
            >
              <span className="lr-unmet-ring" aria-hidden="true">+{unmetZeroRows.length}</span>
              <span className="lr-unmet-sub">unmet</span>
            </button>
          </Tip>
        )}
      </div>

      <div className="lr-controls">
        <Tip hoverOnly placement="bottom" content={rivalsOpen ? 'Hide Rivals table' : 'Expand full Rivals table (Gold, Army, Cities, Science)'}>
          <button
            type="button"
            className={`lr-ctrl-btn lr-toggle${rivalsOpen ? ' open' : ''}`}
            data-testid="leader-ribbon-toggle"
            aria-expanded={rivalsOpen}
            aria-controls="leader-ribbon-drawer"
            aria-label={rivalsOpen ? 'Hide Rivals table' : 'Expand Rivals table'}
            onClick={(e) => onToggleRivals(e.currentTarget)}
          >
            <span className="lr-toggle-chev" aria-hidden="true">{rivalsOpen ? '▴' : '▾'}</span>
            {incomingDiplomacy > 0 && <span className="lr-diplo-badge" aria-label={`${incomingDiplomacy} incoming offers`}>{incomingDiplomacy}</span>}
          </button>
        </Tip>
        <Tip hoverOnly placement="bottom" content={`Open full ${ledgerName(view)}`}>
          <button
            type="button"
            className="lr-ctrl-btn lr-ledger"
            data-testid="leader-ribbon-ledger"
            aria-haspopup="dialog"
            aria-label={ledgerName(view)}
            onClick={onOpenScoreLedger}
          >
            Ledger
          </button>
        </Tip>
      </div>
    </div>
  );
}

/** Re-export for compact number formatting in tooltips/tests if needed. */
export { shortNumber };
