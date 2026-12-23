// Watching a game on a phone (docs/design/phone-native/02-spec.md, section 12, "Watching a game"): the command
// cluster's plaque becomes one floating capsule at the foot, with step back, Play or Pause (filled, the one primary),
// step forward, the speed (a tap steps to the next) and whose eyes the map is seen through, as a portrait that opens a
// sheet of every empire and God view. The turn medallion stays at its left with no badge. An eliminated player
// watching a live game keeps the cluster's End turn and gets the portrait on its own (`PerspectiveMedallion`).
import { createPortal } from 'react-dom';
import { useEffect, useState } from 'react';
import { endTurn } from '../../gameOutcome';
import { leaderPortraitUrl } from '../../brand/ornaments';
import { empireOfPlayer } from '../../empires';
import { feel } from '../../feel';
import { OBSERVER_SPEEDS, canStepBack, type ObserverPerspective } from '../../observer';
import { useGame } from '../../store';
import type { PlayerView } from '../../types';
import { Icon } from '../../ui/index';
import { LineIcon } from '../kit/lineIcons';
import { Portrait } from '../kit/Page';

const speedWords = (speed: number) => `${speed === 0.5 ? '½' : speed}×`;

function usePerspective(): [ObserverPerspective, (p: ObserverPerspective) => void] {
  const value = useGame((s) => s.observer.active ? s.observer.perspective : s.spectator.perspective);
  const set = useGame((s) => s.observer.active ? s.observerSetPerspective : s.setSpectatorPerspective);
  return [value, set];
}

function faction(view: PlayerView, id: number) { return view.players.find((p) => p.id === id)?.faction; }

function PerspectiveButton({ view, className }: { view: PlayerView; className: string }) {
  const [perspective, setPerspective] = usePerspective();
  const [open, setOpen] = useState(false);
  const who = perspective === 'god' ? 'God view' : empireOfPlayer(view, perspective);
  const people = perspective === 'god' ? undefined : faction(view, perspective);
  return <>
    <button type="button" className={className} aria-label={`Seen by: ${who}`} aria-haspopup="dialog" data-testid="playback-perspective"
      onClick={() => { feel.select(); setOpen(true); }}>
      {people ? <Portrait url={leaderPortraitUrl(people, true)} size={36} /> : <span className="m-play-all"><LineIcon name="listed" size={22} /></span>}
    </button>
    {open && <PerspectiveSheet view={view} value={perspective} onPick={(p) => { setPerspective(p); setOpen(false); }} onClose={() => setOpen(false)} />}
  </>;
}

function PerspectiveSheet({ view, value, onPick, onClose }: { view: PlayerView; value: ObserverPerspective; onPick: (p: ObserverPerspective) => void; onClose: () => void }) {
  useEffect(() => {
    const close = (e: KeyboardEvent) => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); onClose(); } };
    window.addEventListener('keydown', close, true);
    return () => window.removeEventListener('keydown', close, true);
  }, [onClose]);
  const rows: { key: ObserverPerspective; name: string; sub: string; people?: PlayerView['players'][number]['faction'] }[] = [
    { key: 'god', name: 'God view', sub: 'The whole map, no fog' },
    ...view.players.map((p) => ({ key: p.id as ObserverPerspective, name: empireOfPlayer(view, p.id), sub: p.alive ? `${p.vp} VP` : 'Eliminated', people: p.faction })),
  ];
  const sheet = <>
    <div className="m-dim" aria-hidden="true" onClick={onClose} />
    <section className="m-fl m-sheet m-persp-sheet" role="dialog" aria-label="Seen by" data-testid="perspective-sheet" data-game-overlay="">
      <header className="m-sh"><h2>Seen by</h2><span className="m-grow" />
        <button type="button" className="m-x" aria-label="Close" onClick={onClose}><Icon name="ui-cross" size={16} /></button></header>
      <div className="m-sheet-body">
        <ul className="m-rows" role="radiogroup" aria-label="Seen by">
          {rows.map((r) => <li key={String(r.key)}>
            <button type="button" role="radio" aria-checked={value === r.key} className="m-row" onClick={() => { feel.select(); onPick(r.key); }}>
              {r.people ? <Portrait url={leaderPortraitUrl(r.people, true)} size={36} /> : <span className="m-play-all"><LineIcon name="listed" size={22} /></span>}
              <span className="m-row-text"><span className="m-row-line"><b>{r.name}</b></span><small>{r.sub}</small></span>
              {value === r.key && <Icon name="ui-check" size={16} />}
            </button>
          </li>)}
        </ul>
      </div>
    </section>
  </>;
  // The button's bar is positioned, so a sheet drawn inside it would be only as tall as the bar.
  const shell = document.querySelector('.m-shell');
  return shell ? createPortal(sheet, shell) : sheet;
}

/** An eliminated player's portrait medallion, over the turn medallion while they watch the rest of the game. */
export function PerspectiveMedallion({ view }: { view: PlayerView }) {
  return <PerspectiveButton view={view} className="m-fl m-persp" />;
}

export function PlaybackBar({ onOpenTurn }: { onOpenTurn: () => void }) {
  const view = useGame((s) => s.views?.[s.seat]);
  const observer = useGame((s) => s.observer);
  const togglePlay = useGame((s) => s.observerTogglePlay);
  const stepBack = useGame((s) => s.observerStepBack);
  const stepForward = useGame((s) => s.observerStepForward);
  const setSpeed = useGame((s) => s.observerSetSpeed);
  if (!view) return null;
  const atEnd = view.finished && observer.cursor >= observer.history.length - 1;
  const nextSpeed = OBSERVER_SPEEDS[(OBSERVER_SPEEDS.indexOf(observer.speed) + 1) % OBSERVER_SPEEDS.length]!;
  return <div data-overlay-slot="turn-dock" style={{ display: 'contents' }}>
    <button type="button" className="m-fl m-turn" aria-label={`Turn ${endTurn(view)}. Open Turn report`} aria-haspopup="dialog" onClick={() => { onOpenTurn(); feel.select(); }}>
      <span><small>Turn</small><b data-testid="turn-number">{endTurn(view)}</b></span>
    </button>
    <div className="m-fl m-play" role="toolbar" aria-label="Playback" data-testid="playback-bar">
      <button type="button" className="m-play-btn" aria-label="Step back 1 turn" disabled={!canStepBack(observer)} onClick={() => { feel.select(); stepBack(); }} data-testid="playback-back">
        <svg width="16" height="16" viewBox="0 0 12 12" fill="currentColor" aria-hidden="true"><rect x="1.5" y="2" width="1.6" height="8" rx="0.4" /><polygon points="10.5,2 4.2,6 10.5,10" /></svg>
      </button>
      <button type="button" className="m-play-btn m-play-main" aria-label={observer.playing ? 'Pause' : 'Play'} aria-pressed={observer.playing} disabled={atEnd}
        onClick={() => { feel.select(); togglePlay(); }} data-testid="playback-play">
        {observer.playing
          ? <svg width="18" height="18" viewBox="0 0 12 12" fill="currentColor" aria-hidden="true"><rect x="2.2" y="2" width="2.6" height="8" rx="0.5" /><rect x="7.2" y="2" width="2.6" height="8" rx="0.5" /></svg>
          : <svg width="18" height="18" viewBox="0 0 12 12" fill="currentColor" aria-hidden="true"><polygon points="2.5,1.8 10.5,6 2.5,10.2" /></svg>}
      </button>
      <button type="button" className="m-play-btn" aria-label="Step forward 1 turn" disabled={atEnd} onClick={() => { feel.select(); stepForward(); }} data-testid="playback-forward">
        <svg width="16" height="16" viewBox="0 0 12 12" fill="currentColor" aria-hidden="true"><polygon points="1.5,2 7.8,6 1.5,10" /><rect x="8.9" y="2" width="1.6" height="8" rx="0.4" /></svg>
      </button>
      <button type="button" className="m-play-btn m-play-speed" aria-label={`Speed ${speedWords(observer.speed)}, tap for ${speedWords(nextSpeed)}`}
        onClick={() => { feel.select(); setSpeed(nextSpeed); }} data-testid="playback-speed">{speedWords(observer.speed)}</button>
      <PerspectiveButton view={view} className="m-play-btn m-play-who" />
    </div>
  </div>;
}
