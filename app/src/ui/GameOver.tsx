import { useCallback, useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { canResolveToEnd, isSeatEliminated, seatPlayerId, seatSpectator, useGame } from '../store';
import { canStepBack } from '../observer';
import { hostingHere } from '../remote';
import { buildTracks, type TeamTrack } from '../vp';
import { closeTips } from './Tip';
import { FACTION_INFO } from '../data';
import type { PlayerPublic } from '../types';
import { HOLD_TURNS, turnsWord } from '../victoryHold';
import { postGame } from '../postgame';
import { GameReveal, type RevealTone } from './GameReveal';
import { PostGameReport } from './PostGameReport';
import { pluralPeople } from '../plural';
import './gameOver.css';
import { Cinematic } from '../celebrate/Cinematic';
import { momentFilm, finishMomentFilm, type MomentFilm } from '../celebrate/momentFilms';
import { FILM_SETTLE_MS } from '../celebrate/EraUpTakeover';
import { useReducedMotion } from './useReducedMotion';
import { useCombatFx } from '../feel';

/** How the game was won: the last team standing, the last original capital, holding the VP target, or the most VP at the turn limit. */
export function winReason(winner: TeamTrack, tracks: TeamTrack[], holdTurns: number, gameWon?: string, neutral = false): string {
  const you = winner.members.length > 1 ? 'Your team' : 'You';
  const name = !neutral && winner.isMine ? you : winner.label;
  if (tracks.every((t) => t === winner || !t.alive)) {
    const plural = name === 'You' || name.includes(' & ') || pluralPeople(name);
    return `${name} ${plural ? 'are' : 'is'} the last empire standing.`;
  }
  if (gameWon !== undefined && /\bholds the last capital\b/.test(gameWon)) {
    const plural = name === 'You' || name.includes(' & ') || pluralPeople(name);
    return `${name} ${plural ? 'hold' : 'holds'} the last original capital: every rival's has been taken or destroyed.`;
  }
  // The GameWon event's own reason says whether a hold completed ("X held 10 of 10 VP for 10 turns");
  // a loaded save has no event, so a team at its target is taken to have held it.
  const held = gameWon === undefined ? winner.vp >= winner.target : /\bheld \d+ of \d+ VP for \d+ turns?\b/.test(gameWon);
  if (held) return `${name} held the ${winner.target} VP target for ${turnsWord(holdTurns)}.`;
  return `${name} had the most VP at the turn limit.`;
}

/**
 * The end of a game (legatum-ui "The end of a game is an event"): a staged reveal of who won and how, then the
 * post-game report (the VP race, empires over time, the timeline and the statistics). An empire eliminated while
 * the game goes on sees the Defeat reveal only: rivals' records stay hidden until the game is over. One native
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
  const eliminationTurns = useGame((s) => s.eliminationTurns);
  const eliminationRanks = useGame((s) => s.eliminationRanks);
  const resolveToEnd = useGame((s) => s.resolveToEnd);
  const continueAfterVictory = useGame((s) => s.continueAfterVictory);
  const client = useGame((s) => s.client);
  const disconnected = useGame((s) => s.client?.kind === 'remote' && s.net?.conn !== 'open');
  const net = useGame((s) => s.client?.kind === 'remote' ? s.net : null);
  const set = useGame((s) => s.set);
  const dialog = useRef<HTMLDialogElement>(null);
  const closing = useRef(false);
  const titleId = useId();
  const myId = view ? seatPlayerId(view, spectator) : null;
  const eliminationTurn = myId !== null ? eliminationTurns[myId] : undefined;
  const eliminationRank = myId !== null ? eliminationRanks[myId] : undefined;
  // In AI-vs-AI observer mode, an eliminated watched faction (or faction 0 under God view) never triggers human Defeat.
  const defeated = !observerActive && !!view && !view.finished && isSeatEliminated(view, spectator);
  const visible = !!view && (view.finished ? !dismissed : defeated && myId !== null && !defeatDismissed.includes(myId));
  const pg = useMemo(() => (view?.finished ? postGame(view, { neutral: observerActive }) : null), [view, observerActive]);
  const reporting = visible && !!view?.finished && !!pg && stage === 'report';
  // The reveal settles (every animation finished) on a click, a key or its own timer; the report is always settled.
  const [settled, setSettled] = useState(false);
  const [revealKey, setRevealKey] = useState(0);
  const motionOff = useReducedMotion();
  const animationsOn = useCombatFx((s) => s.enabled);
  const [filmDone, setFilmDone] = useState(false);
  const filmEnded = useRef(0);
  const filmKind: MomentFilm | null = observerActive ? null : defeated ? 'defeat' : view?.finished && view.winner !== null
    ? (view.winner === view.team ? 'victory' : 'defeat') : null;
  const film = visible && !reporting && !motionOff && animationsOn && !filmDone && filmKind ? momentFilm(filmKind) : null;
  const endFilm = useCallback(() => {
    if (filmKind) finishMomentFilm(filmKind);
    filmEnded.current = performance.now(); setFilmDone(true);
  }, [filmKind]);
  const dismiss = () => {
    if (defeated) watchAsSpectator();
    else set({ outcomeDismissed: true });
  };
  useLayoutEffect(() => {
    const el = dialog.current;
    if (!visible || !el) return;
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    closeTips();
    el.showModal();
    return () => {
      // Cleanup (including StrictMode replay) is not a user dismissal.
      closing.current = true;
      el.close();
      closing.current = false;
      if (opener?.isConnected) opener.focus({ preventScroll: true });
    };
  }, [visible]);
  // Each stage puts focus on its safe default: the reveal's primary, or the report's first tab (so a stray Return
  // there never leaves the game).
  useLayoutEffect(() => {
    if (!visible) return;
    const el = dialog.current;
    const target = el?.querySelector<HTMLElement>(film ? '.et-skip' : reporting ? '[role="tab"][aria-selected="true"]' : '[data-go-primary]');
    target?.focus({ preventScroll: true });
  }, [visible, reporting, revealKey, !!pg, film]);
  useEffect(() => { if (!visible) { setSettled(false); setFilmDone(false); } }, [visible]);
  if (!visible || !view) return null;
  const tracks = buildTracks(view, { neutral: observerActive });
  const winner = tracks.find((t) => t.team === view.winner);
  const myTeam = myId !== null ? view.players.find((p) => p.id === myId)?.team ?? view.team : view.team;
  const won = !observerActive && !defeated && view.winner === myTeam;
  const draw = !defeated && view.finished && view.winner === null;
  const resumable = !observerActive && view.finished && !view.continued_after_victory;
  // Online, the host continues for everyone, whichever living human's team won.
  const canContinue = resumable && (client?.kind === 'wasm'
    ? typeof client.continueAfterVictory === 'function'
      && won
      && !isSeatEliminated(view, spectator)
      && view.players.filter((p) => p.is_human).length === 1
    : client?.kind === 'remote' && hostingHere()
      && view.players.some((p) => p.is_human && p.alive && p.team === view.winner));
  const mine = observerActive ? undefined : tracks.find((t) => myId !== null ? t.members.some((m) => m.id === myId) : t.isMine);
  const chronicleWon = pg && view.history?.chronicle?.find((c) => c.kind === 'Won');
  const gameWon = reportWon ?? (chronicleWon && chronicleWon.kind === 'Won' ? chronicleWon.reason : undefined);
  // The hero is whoever the moment is about: the winner's leaders, or your own when you have fallen or nobody won.
  const hero: PlayerPublic[] = defeated || !winner ? (mine?.members ?? tracks[0]?.members ?? []).slice(0, 3) : winner.members.slice(0, 3);
  const heroTitle = hero.map((m) => FACTION_INFO[m.faction].name).join(' & ');
  const ribbon = defeated ? 'Fallen'
    : observerActive ? (winner ? 'Game complete' : 'No victor')
    : winner ? (won ? heroTitle : `Victor: ${heroTitle}`) : 'No victor';
  const title = defeated ? 'Defeat'
    : observerActive ? (draw ? 'Draw' : winner ? `${heroTitle} wins` : 'Game over')
    : won ? 'Victory' : draw ? 'Draw' : 'Defeat';
  const reason = defeated
    ? null
    : winner ? winReason(winner, tracks, HOLD_TURNS, gameWon, observerActive) : 'No team prevailed.';
  const tone: RevealTone = defeated ? 'fallen' : observerActive ? (draw ? 'draw' : 'victory') : won ? 'victory' : draw ? 'draw' : 'lost';
  // A loss says where you finished and by how much, so a close defeat reads as a story.
  // For mid-game defeat, only show rank when recorded at the actual elimination transition (never infer from a later turn).
  const ordinal = (n: number) => `${n}${n % 100 >= 11 && n % 100 <= 13 ? 'th' : ['th', 'st', 'nd', 'rd'][n % 10] ?? 'th'}`;
  const tiedWithMine = !!mine && tracks.some((t) => t.team !== mine.team && t.vp === mine.vp);
  const finish = !observerActive && mine
    ? (tone === 'lost' && winner
        ? `${mine.members.length > 1 ? 'Your team' : 'You'} finished ${tiedWithMine ? 'tied for ' : ''}${ordinal(mine.rank)}${winner.vp > mine.vp ? `, ${winner.vp - mine.vp} VP short` : ''}.`
        : defeated && eliminationRank
          ? `${mine.members.length > 1 ? 'Your team' : 'You'} stood ${eliminationRank.tied ? 'tied for ' : ''}${ordinal(eliminationRank.rank)} at elimination.`
          : null)
    : null;
  const kicker = defeated && eliminationTurn !== undefined ? `Eliminated on turn ${eliminationTurn}` : `Turn ${view.turn}`;
  const toTitle = () => exitToTitle();
  const openReport = () => { setSettled(true); set({ outcomeStage: 'report' }); };
  const replay = () => { setSettled(false); setRevealKey((k) => k + 1); set({ outcomeStage: 'reveal' }); };
  const rewindFromEnd = () => { dismiss(); observerStepBack(); };
  const newSetup = () => { dismiss(); goto('setup'); };
  return (
    <dialog ref={dialog} className={`modal gameover go-end ${reporting ? 'go-report' : 'go-reveal'} ${won || (observerActive && !draw) ? 'won' : draw ? 'draw' : 'lost'} ${film ? 'go-filming' : ''}`}
      aria-labelledby={film ? undefined : titleId} aria-label={film ? title : undefined}
      data-stage={film ? 'film' : reporting ? 'report' : 'reveal'}
      onCancel={(e) => { e.preventDefault(); if (film) endFilm(); else if (!filmEnded.current || performance.now() - filmEnded.current >= FILM_SETTLE_MS) dismiss(); }}
      onClose={(e) => { if (!closing.current && !e.currentTarget.open) dismiss(); }}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (film) return;
        if (filmEnded.current && performance.now() - filmEnded.current < FILM_SETTLE_MS && (e.key === 'Escape' || e.key === 'Enter' || e.key === ' ')) {
          e.preventDefault(); return;
        }
        // While the reveal plays, Return and Space only finish it (a second press acts); Esc always closes.
        if (!reporting && !settled && (e.key === 'Enter' || e.key === ' ')) {
          e.preventDefault();
          setSettled(true);
          return;
        }
        if (e.key === 'Escape') { e.preventDefault(); dismiss(); }
        if (e.key !== 'Tab') return;
        const stops = [...e.currentTarget.querySelectorAll<HTMLElement>('button:not(:disabled), input:not(:disabled), [tabindex="0"]')];
        const first = stops[0], last = stops.at(-1);
        if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last?.focus(); }
        else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first?.focus(); }
      }}>
      {film ? <Cinematic src={film} title={title} kicker={kicker} done={endFilm} testId={`${filmKind}-cinematic`} /> : reporting && pg ? (
        <PostGameReport view={view} pg={pg} titleId={titleId} title={title} ribbon={ribbon} reason={reason} kicker={kicker} hero={hero} tone={tone}
          onTitle={toTitle} onMap={dismiss} onReplay={replay} onContinue={canContinue ? continueAfterVictory : undefined} />
      ) : (
        <GameReveal key={revealKey} tracks={tracks} winner={winner ?? null} hero={hero} titleId={titleId} title={title} ribbon={ribbon}
          reason={reason} finish={finish} kicker={kicker} tone={tone} settled={settled} onSettle={() => setSettled(true)}
          actions={observerActive ? [
            ...(pg ? [{ label: 'See the game report', primary: true, onClick: openReport }] : []),
            ...(canStepBack(observer) ? [{ label: 'Rewind 1 turn', primary: !pg, onClick: rewindFromEnd }] : []),
            { label: 'Keep looking at the map', primary: !pg && !canStepBack(observer), onClick: dismiss },
            { label: 'Play again', onClick: newSetup },
            { label: 'Return to title', onClick: toTitle },
          ] : defeated ? [
            { label: 'Watch the rest of the game', primary: true, onClick: watchAsSpectator },
            ...(canResolveToEnd(view, net, spectator) ? [{ label: 'Resolve to the end', onClick: resolveToEnd, disabled: disconnected }] : []),
            { label: client?.kind === 'remote' ? 'Leave game' : 'Return to title', onClick: toTitle },
          ] : pg ? [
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
