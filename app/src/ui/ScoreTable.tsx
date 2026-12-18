// The Score table of a Blitz game (decision 2026-12/18): one row per team, best first, with the five parts of its
// score. First section of the race panel on the desktop (VpTrack) and the phone (the Victory race page).
import { useMemo } from 'react';
import { scoreTurnLimit, teamScores, thousands, type ScoreRow } from '../score';
import type { PlayerView } from '../types';
import { PortraitRoundel } from './premium';
import './scoreTable.css';

export function rowName(r: Pick<ScoreRow, 'isMine' | 'unmet' | 'label' | 'members'>): string {
  return r.isMine ? (r.members.length > 1 ? 'Your team' : 'You') : r.unmet ? 'Unknown empire' : r.label;
}

export function ScoreTable({ view, neutral = false }: { view: PlayerView; neutral?: boolean }) {
  const rows = useMemo(() => teamScores(view, { neutral }), [view, neutral]);
  const limit = view.turn_limit ?? scoreTurnLimit();
  return (
    <section className="score-table" data-testid="score-table" aria-label="Score">
      <h3 className="st-head">Score</h3>
      <p className="st-note">The highest score after turn {limit} wins.</p>
      <ol className="st-rows">
        {rows.map((r) => (
          <li key={r.team} className={`st-row${r.isMine ? ' mine' : ''}${r.alive ? '' : ' out'}`} data-testid={`score-row-${r.team}`}
            aria-label={`${r.alive ? `${r.rank}.` : 'Eliminated.'} ${rowName(r)}: score ${thousands(r.score)}. ${r.lines.map((l) => `${l.label} ${l.points}`).join(', ')}`}>
            <span className="st-rank" aria-hidden="true">{r.alive ? r.rank : '–'}</span>
            <span className="st-who" aria-hidden="true">
              <span className="st-faces">
                {r.unmet ? <span className="st-unknown">?</span> : r.members.slice(0, 2).map((m) => <PortraitRoundel key={m.id} faction={m.faction} size={26} fallen={!m.alive} />)}
              </span>
              <span className="st-name">{rowName(r)}</span>
              {!r.alive && <small className="st-out">Eliminated</small>}
            </span>
            <b className="st-total" aria-hidden="true">{thousands(r.score)}</b>
            <span className="st-parts" aria-hidden="true">
              {r.lines.map((l, i) => <span key={l.part}>{i > 0 && ' · '}<span className="st-part">{l.label} {thousands(l.points)}</span></span>)}
            </span>
          </li>
        ))}
      </ol>
    </section>
  );
}

