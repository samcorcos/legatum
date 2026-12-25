import { useId, useLayoutEffect, useRef } from 'react';
import './EndTurnConfirmation.css';
import './ReplaceGameDialog.css';

/**
 * Starting a new game, or choosing a file with Load Game, when a saved game exists: asks once. It says "saved game", not "in progress": the newest autosave may be a finished game, and the record does not say. Go back is the safe
 * choice: it has focus and Esc means it, so a stray Return or Esc keeps the game. Start new game (or Load the file) is the one primary.
 * With `playing`, the game it replaces is the one on screen (Load from file in the game's menu).
 */
export function ReplaceGameDialog({ saved, file = false, playing = false, onStart, onCancel }: { saved: { label: string; turn: number }; /** A game chosen from a file, not a new game. */ file?: boolean; playing?: boolean; onStart: () => void; onCancel: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const back = useRef<HTMLButtonElement>(null);
  const title = useId();
  const description = useId();
  useLayoutEffect(() => {
    const el = dialog.current;
    if (!el) return;
    el.showModal();
    back.current?.focus({ preventScroll: true });
    return () => el.close();
  }, []);
  return <dialog ref={dialog} className="modal end-turn-confirmation replace-game" data-testid="replace-game" data-game-overlay="" aria-labelledby={title} aria-describedby={description}
    onCancel={(e) => { e.preventDefault(); onCancel(); }}>
    <h2 id={title}>{playing ? 'Replace this game?' : 'Replace your saved game?'}</h2>
    <p id={description}>{playing ? `Loading this file replaces your game: ${saved.label}, turn ${saved.turn}.`
      : `You have a saved game${saved.label ? `: ${saved.label}` : ''}, turn ${saved.turn}. ${file ? 'Loading this file replaces it.' : 'Starting a new game replaces it.'}`}</p>
    <p>To keep it, choose Go back, {playing ? '' : 'then Continue, '}then Menu → Save to file.</p>
    <div className="end-turn-actions">
      <button className="btn primary" onClick={onStart}>{file ? 'Load the file' : 'Start new game'}</button>
      <button ref={back} className="btn" onClick={onCancel}>Go back</button>
    </div>
  </dialog>;
}
