// The end of the game on a phone (docs/design/phone-native/02-spec.md, section 15, `victory` and `defeat`): the film,
// then the plate. The hero's era painting (greyed for a loss), the turn, Victory or the winner's name, the reason in
// one sentence, a podium of the first three with their VP, Game report as the one filled button and the quiet ways
// out under it. An empire that falls while the game goes on gets the same plate with Watch the rest of the game.
// The words are the desktop reveal's own (`gameOutcome.ts`).
import { Fragment, useMemo } from 'react';
import { leaderPortraitUrl } from '../../brand/ornaments';
import { eraArt, worldEra } from '../../celebrate/eraArt';
import { useFilmScope } from '../../celebrate/filmScope';
import { finishMomentFilm, momentFilm, type MomentFilm } from '../../celebrate/momentFilms';
import { calendarLabel } from '../../data';
import { feel } from '../../feel';
import { canKeepPlaying, endTurn, finalPlace, gameWonReason, outcomeFor, winnerFirst } from '../../gameOutcome';
import { pluralName, upperFirst } from '../../plural';
import { hasPostGame, postGame } from '../../postgame';
import { hostingHere } from '../../remote';
import { withThe } from '../../resources';
import { canResolveToEnd, isSeatEliminated, seatPlayerId, seatSpectator, useGame } from '../../store';
import { HOLD_TURNS } from '../../victoryHold';
import { buildTracks } from '../../vp';
import { isScoreGame, ordinal, teamScores, thousands, type ScoreRow } from '../../score';
import { useCelebration } from '../shared';
import { ScoreParts } from '../../ui/ScoreParts';
import { GameReportPage } from './GameReportPage';
import { Plate, PlateButton, PlateFilm, PlateLink } from './Plate';
import './moments.css';

/** An empire two teams play carries its seat ("Switzerland · AI 2"): the seat stands on its own line, so no line ends on
 * the dot and a number is never left alone. A team's name ("Switzerland · AI 2 & Mongols") breaks between its empires;
 * `stack` (the podium's narrow column) gives each empire its own lines too. */
function SeatLines({ name, stack }: { name: string; stack?: boolean }) {
  const empires = name.replace(/ (\d+)/g, '\u00a0$1').split(' & ');
  if (empires.length > 1) return <>{empires.map((e, i) => <Fragment key={i}>{i > 0 && ' '}<span className="m-seat-of">{i > 0 && '& '}{stack ? <SeatLines name={e} /> : e}</span></Fragment>)}</>;
  const [empire, seat] = empires[0]!.split(' · ');
  if (!seat) return <>{empire}</>;
  return <>{empire}<span className="m-seat-dot"> · </span><span className="m-seat-line">{seat}</span></>;
}

export default function EndGamePlate() {
  const view = useGame((s) => (s.views ? s.views[s.seat] : null));
  const seatCount = useGame((s) => s.views?.length ?? 0);
  const seat = useGame((s) => s.seat);
  const spectator = seatSpectator(useGame((s) => s.spectator), seat, seatCount);
  const dismissed = useGame((s) => s.outcomeDismissed);
  const stage = useGame((s) => s.outcomeStage);
  const defeatDismissed = useGame((s) => s.defeatDismissed);
  const reportWon = useGame((s) => {
    const won = s.report?.events[s.seat]?.find((e) => e.type === 'GameWon');
    return won?.type === 'GameWon' ? won.reason : undefined;
  });
  const eliminationTurns = useGame((s) => s.eliminationTurns);
  const eliminationRanks = useGame((s) => s.eliminationRanks);
  const client = useGame((s) => s.client);
  const net = useGame((s) => s.client?.kind === 'remote' ? s.net : null);
  const disconnected = useGame((s) => s.client?.kind === 'remote' && s.net?.conn !== 'open');
  // Someone watching AI empires has no side: no defeat, no film of one, and nobody is "You" (as on the desktop, GameOver.tsx).
  const watching = useGame((s) => s.observer.active);
  const { reduced } = useCelebration();
  const filmScope = useFilmScope();
  const myId = view ? seatPlayerId(view, spectator) : null;
  const defeated = !watching && !!view && !view.finished && isSeatEliminated(view, spectator);
  const visible = !!view && (view.finished ? !dismissed : defeated && myId !== null && !defeatDismissed.includes(myId));
  const hasReport = Boolean(view?.finished && hasPostGame(view));
  const pg = useMemo(() => (hasReport && stage === 'report' && view ? postGame(view, { neutral: watching }) : null), [hasReport, stage, view, watching]);
  const filmKind: MomentFilm | null = !visible || !view || watching || view.ended_early ? null : defeated ? 'defeat' : view.winner !== null ? (view.winner === view.team ? 'victory' : 'defeat') : null;
  // One film token per game & outcome: dismissing and reopening in the same game never replays, while a new game replays cleanly.
  const filmId = useMemo(() => ({}), [filmScope, filmKind]);
  if (!visible || !view) return null;
  const s = useGame.getState();
  const leave = client?.kind === 'remote' ? 'Leave game' : 'Back to title';
  if (view.finished && pg && stage === 'report') return <GameReportPage view={view} pg={pg} leave={leave} onBack={() => s.set({ outcomeStage: 'reveal' })} onTitle={() => s.exitToTitle()} onMap={() => s.set({ outcomeDismissed: true })} />;

  const tracks = buildTracks(view, { neutral: watching });
  const scores = isScoreGame(view) ? teamScores(view, { neutral: watching, tracks }) : null;
  const o = outcomeFor(view, tracks, {
    myId, defeated, observer: watching, holdTurns: HOLD_TURNS, gameWon: gameWonReason(view, reportWon),
    eliminationTurn: myId !== null ? eliminationTurns[myId] : undefined, eliminationRank: myId !== null ? eliminationRanks[myId] : undefined, scores,
  });
  const film = !reduced && filmKind ? momentFilm(filmKind, filmScope) : null;
  const canContinue = canKeepPlaying(view, client, { observer: watching, won: o.won, eliminated: isSeatEliminated(view, spectator), hosting: client?.kind === 'remote' && hostingHere() });
  // One name per empire: the race's own label ("Switzerland · AI 5"), never the people's name, which two empires can share.
  const winnerName = o.winner?.label ?? null;
  // "The Mongols & Rome win": the " & " stays, since the title breaks between its empires there.
  // The winner is the title of a loss (spec section 15) and of a watched game; a fallen empire's plate says Defeat.
  const title = (watching || o.tone === 'lost') && winnerName ? `${upperFirst(winnerName.split(' & ').map(withThe).join(' & '))} ${pluralName(winnerName) ? 'win' : 'wins'}` : o.title;
  // The world's era, as every phone plate paints it (the core's own era lags: `worldEra`).
  const art = eraArt(worldEra(view, Math.max(1, ...o.hero.map((m) => m.era ?? 1))));
  const byScore = scores ? scores.map((r) => tracks.find((t) => t.team === r.team)!).filter(Boolean) : tracks;
  const ranked = winnerFirst(byScore, o.winner);
  const podium = ranked.filter((t) => t.alive || t.isMine || t === o.winner).slice(0, 3);
  const top = o.winner ?? podium[0];
  // The winner (or first) stands in the middle, a step up.
  const order = podium.length === 3 ? [podium[1]!, podium[0]!, podium[2]!] : podium;
  // A score game ranks by score: the winner first, then the rest as the score table has them; the number is the score.
  const scoreOf = (t: { team: number }): ScoreRow | undefined => scores?.find((r) => r.team === t.team);
  // The podium shows its totals, so a line under it repeats none: only a score it cuts (you, 4th or lower) keeps its own.
  const onPodium = (r: ScoreRow) => order.length > 1 && podium.some((t) => t.team === r.team);
  const breakdown = (scores ?? []).filter((r) => (r.team === o.winner?.team || r.isMine) && !(onPodium(r) && r.score === 0));
  const kicker = o.kicker.startsWith('Turn ') ? `${o.kicker} · ${calendarLabel(endTurn(view))}` : o.kicker;
  const toTitle = () => s.exitToTitle();
  const go = (act: () => void) => () => { feel.select(); act(); };
  return <PlateFilm key={`${filmScope}:${filmKind ?? 'end'}`} id={filmId} url={film} title={o.title} kicker={o.kicker} note={o.reason ?? o.finish} testId={`${filmKind ?? 'end'}-cinematic`} onStart={() => filmKind && finishMomentFilm(filmKind, filmScope)}>
    <Plate testId="end-plate" label={title} reduced={reduced} grey={o.tone === 'lost' || o.tone === 'fallen'} className={`end ${o.tone}${title.includes(' & ') ? ' team' : ''}`}
      art={art ? { src: art.small, x2: art.large, wide: true } : null}
      kicker={kicker} title={<SeatLines name={title} />}
      actions={defeated ? <div className="m-end-acts">
        <PlateButton testId="end-watch" onClick={go(() => s.watchAsSpectator())}>Watch the rest of the game</PlateButton>
        <div className="m-end-links">
          {canResolveToEnd(view, net, spectator) && !disconnected && <PlateLink onClick={go(() => s.resolveToEnd())}>Resolve to the end</PlateLink>}
          <PlateLink onClick={go(toTitle)}>{leave}</PlateLink>
        </div>
      </div> : <div className="m-end-acts">
        {hasReport ? <PlateButton testId="end-report" onClick={go(() => s.set({ outcomeStage: 'report' }))}>Game report</PlateButton>
          : <PlateButton testId="end-map" onClick={go(() => s.set({ outcomeDismissed: true }))}>View the map</PlateButton>}
        <div className="m-end-links">
          {hasReport && <PlateLink testId="end-map" onClick={go(() => s.set({ outcomeDismissed: true }))}>View the map</PlateLink>}
          {canContinue && <PlateLink testId="end-continue" onClick={go(() => s.continueAfterVictory())}>One more turn</PlateLink>}
          <PlateLink testId="end-title" onClick={go(toTitle)}>{leave}</PlateLink>
        </div>
      </div>}>
      {o.reason && <p className="m-plate-lines one" data-testid="end-reason">{o.reason}</p>}
      {o.finish && <p className="m-plate-lines one" data-testid="end-finish">{o.finish}</p>}
      {!defeated && order.length > 1 && <ol className="m-podium" aria-label="Final standings" data-testid="end-podium">
        {order.map((t) => {
          const lead = t.members[0]!;
          const small = leaderPortraitUrl(lead.faction, true), big = leaderPortraitUrl(lead.faction);
          return <li key={t.team} className={`${t === top ? 'first' : ''}${t.isMine ? ' mine' : ''}${t.alive ? '' : ' fallen'}`} aria-label={`${t.label}: ${scoreOf(t) ? `score ${thousands(scoreOf(t)!.score)}` : `${t.vp} VP`}, ${ordinal(finalPlace(scores ?? tracks, o.winner, scoreOf(t) ?? t))}`}>
            {small ? <img src={small} srcSet={big && big !== small ? `${small} 1x, ${big} 2x` : undefined} alt="" loading="eager" draggable={false} /> : <span className="m-podium-blank" />}
            <b>{scoreOf(t) ? thousands(scoreOf(t)!.score) : t.vp}</b><small>{t.isMine ? 'You' : <SeatLines name={t.label} stack />}</small>
          </li>;
        })}
      </ol>}
      {!defeated && scores && breakdown.length > 0 && <ul className="m-end-parts" aria-label="Score by part" data-testid="score-breakdown">
        {breakdown.map((r) => <li key={r.team}><ScoreParts lead={<><b>{r.isMine ? (r.members.length > 1 ? 'Your team' : 'You') : r.label}</b>{!onPodium(r) && <> {thousands(r.score)}</>}</>} lines={r.lines} /></li>)}
      </ul>}
    </Plate>
  </PlateFilm>;
}
