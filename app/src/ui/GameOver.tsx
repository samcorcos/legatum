import { useCallback, useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { canResolveToEnd, isSeatEliminated, seatPlayerId, seatSpectator, useGame } from '../store';
import { canStepBack } from '../observer';
import { hostingHere } from '../remote';
import { buildTracks } from '../vp';
import { HOLD_TURNS } from '../victoryHold';
import { useModalDialog } from './useModalDialog';
import { fellAtPeace } from '../celebrate/alarms';
import { canKeepPlaying, gameWonReason, outcomeFor } from '../gameOutcome';
import { hasPostGame, postGame } from '../postgame';
import { GameReveal } from './GameReveal';
import { PostGameReport } from './PostGameReport';
import './gameOver.css';
import { Cinematic } from '../celebrate/Cinematic';
import { useFilmScope } from '../celebrate/filmScope';
import { momentFilm, finishMomentFilm, type MomentFilm } from '../celebrate/momentFilms';
import { FILM_SETTLE_MS } from '../celebrate/EraUpTakeover';
import { useReducedMotion } from './useReducedMotion';
import { useCombatFx } from '../feel';
import { worldEra } from '../celebrate/eraArt';

export { winReason } from '../gameOutcome';

/**
 * The end of a game (legatum-ui "The end of a game is an event"): a staged reveal of who won and how, then the
 * post-game report (the VP race, empires over time, the timeline and the statistics). An empire eliminated while
 * the game goes on sees the Defeat reveal only; the report waits for the end. One native
 * modal holds both stages, so focus, Esc and the Tab loop behave the same throughout.
 */
export function GameOver() {
  const view = useGame((s) => (s.views ? s.views[s.seat] : null));
  const seatCount = useGame((s) => s.views?.length ?? 0);
  const seat = useGame((s) => s.seat);
  const observer = useGame((s) => s.observer);
  const rawSpectator = useGame((s) => s.spectator);
  const spectator = seatSpectator(rawSpectator, seat, seatCount);
  const observerActive = observer.active;
  const observerStepBack = useGame((s) => s.observerStepBack);
  const watchAsSpectator = useGame((s) => s.watchAsSpectator);
  const goto = useGame((s) => s.goto);
  const exitToTitle = useGame((s) => s.exitToTitle);
  const dismissed = useGame((s) => s.outcomeDismissed);
  const stage = useGame((s) => s.outcomeStage);
  const defeatDismissed = useGame((s) => s.defeatDismissed);
  const reportWon = useGame((s) => {
    const won = s.report?.events[s.seat]?.find((e) => e.type === 'GameWon');
    return won?.type === 'GameWon' ? won.reason : undefined;
  });
  const events = useGame((s) => s.report?.events[s.seat]);
  const eliminationTurns = useGame((s) => s.eliminationTurns);
  const eliminationRanks = useGame((s) => s.eliminationRanks);
  const resolveToEnd = useGame((s) => s.resolveToEnd);
  const continueAfterVictory = useGame((s) => s.continueAfterVictory);
  const client = useGame((s) => s.client);
  const disconnected = useGame((s) => s.client?.kind === 'remote' && s.net?.conn !== 'open');
  const net = useGame((s) => s.client?.kind === 'remote' ? s.net : null);
  const set = useGame((s) => s.set);
  const titleId = useId();
  const myId = view ? seatPlayerId(view, spectator) : null;
  const eliminationTurn = myId !== null ? eliminationTurns[myId] : undefined;
  const eliminationRank = myId !== null ? eliminationRanks[myId] : undefined;
  // In AI-vs-AI observer mode, an eliminated watched faction (or faction 0 under God view) never triggers human Defeat.
  const defeated = !observerActive && !!view && !view.finished && isSeatEliminated(view, spectator);
  const visible = !!view && (view.finished ? !dismissed : defeated && myId !== null && !defeatDismissed.includes(myId));
  const hasReport = Boolean(view?.finished && hasPostGame(view));
  const pg = useMemo(() => (hasReport && stage === 'report' && view ? postGame(view, { neutral: observerActive }) : null), [hasReport, stage, view, observerActive]);
  const reporting = visible && !!view?.finished && !!pg && stage === 'report';
  // The reveal settles (every animation finished) on a click, a key or its own timer; the report is always settled.
  const [settled, setSettled] = useState(false);
  const [revealKey, setRevealKey] = useState(0);
  const motionOff = useReducedMotion();
  const animationsOn = useCombatFx((s) => s.enabled);
  const [filmDoneFor, setFilmDoneFor] = useState<string | null>(null);
  const filmEnded = useRef(0);
  const filmScope = useFilmScope();
  const filmKind: MomentFilm | null = observerActive || view?.ended_early ? null : defeated ? 'defeat' : view?.finished && view.winner !== null
    ? (view.winner === view.team ? 'victory' : 'defeat') : null;
  const filmToken = filmKind ? `${filmScope}:${filmKind}` : null;
  const filmDone = filmToken !== null && filmDoneFor === filmToken;
  const film = visible && !reporting && !motionOff && animationsOn && !filmDone && filmKind ? momentFilm(filmKind, filmScope) : null;
  const endFilm = useCallback(() => {
    if (filmKind) finishMomentFilm(filmKind, filmScope);
    filmEnded.current = performance.now(); setFilmDoneFor(filmToken);
  }, [filmKind, filmScope, filmToken]);
  const dismiss = () => {
    if (defeated) watchAsSpectator();
    else set({ outcomeDismissed: true });
  };
  const { ref: dialog, dialogProps } = useModalDialog({
    open: visible, onClose: dismiss, restoreFocus: true,
    onCancel: (e) => { e.preventDefault(); if (film) endFilm(); else if (!filmEnded.current || performance.now() - filmEnded.current >= FILM_SETTLE_MS) dismiss(); },
    trapKeys: {
      onKeyDown: (e) => {
        if (film) return true;
        if (filmEnded.current && performance.now() - filmEnded.current < FILM_SETTLE_MS && (e.key === 'Escape' || e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); return true; }
        // While the reveal plays, Return and Space only finish it (a second press acts); Esc always closes.
        if (!reporting && !settled && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); setSettled(true); return true; }
      },
    },
  });
  // Each stage puts focus on its safe default: the reveal's primary, or the report's first tab (so a stray Return
  // there never leaves the game).
  useLayoutEffect(() => {
    if (!visible) return;
    const el = dialog.current;
    const target = el?.querySelector<HTMLElement>(film ? '.et-skip' : reporting ? '[role="tab"][aria-selected="true"]' : '[data-go-primary]');
    target?.focus({ preventScroll: true });
  }, [visible, reporting, revealKey, hasReport, film]);
  useEffect(() => { if (!visible) { setFilmDoneFor(null); setSettled(false); } }, [visible]);
  if (!visible || !view) return null;
  const tracks = buildTracks(view, { neutral: observerActive });
  const { winner: found, won, draw, title, ribbon, reason, finish, kicker, tone, hero } = outcomeFor(view, tracks, {
    myId, defeated, observer: observerActive, holdTurns: HOLD_TURNS, gameWon: gameWonReason(view, reportWon), eliminationTurn, eliminationRank,
    fell: events && !observerActive && isSeatEliminated(view, spectator) ? fellAtPeace(view, events) : null,
  });
  const winner = found ?? undefined;
  const canContinue = canKeepPlaying(view, client, { observer: observerActive, won, eliminated: isSeatEliminated(view, spectator), hosting: client?.kind === 'remote' && hostingHere() });
  const toTitle = () => exitToTitle();
  const openReport = () => { setSettled(true); set({ outcomeStage: 'report' }); };
  const replay = () => { setSettled(false); setRevealKey((k) => k + 1); set({ outcomeStage: 'reveal' }); };
  const rewindFromEnd = () => { dismiss(); observerStepBack(); };
  const newSetup = () => { dismiss(); goto('setup'); };
  return (
    <dialog {...dialogProps} className={`modal gameover go-end ${reporting ? 'go-report' : 'go-reveal'} ${won || (observerActive && !draw) ? 'won' : draw ? 'draw' : 'lost'} ${film ? 'go-filming' : ''}`}
      aria-labelledby={film ? undefined : titleId} aria-label={film ? title : undefined}
      data-stage={film ? 'film' : reporting ? 'report' : 'reveal'}>
      {film ? <Cinematic key={filmToken} src={film} title={title} kicker={kicker} note={reason ?? finish} done={endFilm} testId={`${filmKind}-cinematic`} /> : reporting && pg ? (
        <PostGameReport view={view} pg={pg} titleId={titleId} title={title} ribbon={ribbon} reason={reason} kicker={kicker} hero={hero} tone={tone}
          onTitle={toTitle} onMap={dismiss} onReplay={replay} onContinue={canContinue ? continueAfterVictory : undefined} />
      ) : (
        <GameReveal key={revealKey} tracks={tracks} winner={winner ?? null} hero={hero} era={worldEra(view, Math.max(1, ...hero.map((m) => m.era ?? 1)))} titleId={titleId} title={title} ribbon={ribbon}
          reason={reason} finish={finish} kicker={kicker} tone={tone} settled={settled} onSettle={() => setSettled(true)}
          actions={observerActive ? [
            ...(hasReport ? [{ label: 'See the game report', primary: true, onClick: openReport }] : []),
            ...(canStepBack(observer) ? [{ label: 'Rewind 1 turn', primary: !hasReport, onClick: rewindFromEnd }] : []),
            { label: 'Keep looking at the map', primary: !hasReport && !canStepBack(observer), onClick: dismiss },
            { label: 'Play again', onClick: newSetup },
            { label: 'Return to title', onClick: toTitle },
          ] : defeated ? [
            { label: 'Watch the rest of the game', primary: true, onClick: watchAsSpectator },
            ...(canResolveToEnd(view, net, spectator) ? [{ label: 'Resolve to the end', onClick: resolveToEnd, disabled: disconnected }] : []),
            { label: client?.kind === 'remote' ? 'Leave game' : 'Return to title', onClick: toTitle },
          ] : hasReport ? [
            { label: 'See the game report', primary: true, onClick: openReport },
            ...(canContinue ? [{ label: 'One more turn', onClick: continueAfterVictory }] : []),
            { label: 'Keep looking at the map', onClick: dismiss },
            { label: 'Return to title', onClick: toTitle },
          ] : [
            { label: 'View the map', primary: true, onClick: dismiss },
            ...(canContinue ? [{ label: 'One more turn', onClick: continueAfterVictory }] : []),
            { label: 'Back to title', onClick: toTitle },
          ]} />
      )}
    </dialog>
  );
}
