import { useId, useLayoutEffect, useRef } from 'react';
import './EndTurnConfirmation.css';
import './ReplaceGameDialog.css';

/**
 * Starting a new game, or choosing a file with Load Game, when a saved game exists: asks once. It says "saved game", not "in progress": the newest autosave may be a finished game, and the record does not say. Go back is the safe
 * choice: it has focus and Esc means it, so a stray Return or Esc keeps the game. Start new game (or Load the file) is the one primary.
 * Load from file in a game's menu asks too. `during` 'play': the game it replaces is the one on screen, saved or not. 'watch': someone
 * watching AI empires has a saved game, which is not the one on screen. The title may offer it as Continue or not, so no button is named.
 */
export function ReplaceGameDialog({ saved, file = false, during, onStart, onCancel }: { saved: { label: string; turn: number }; /** A game chosen from a file, not a new game. */ file?: boolean; during?: 'play' | 'watch'; onStart: () => void; onCancel: () => void }) {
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
    <h2 id={title}>{during === 'play' ? 'Replace this game?' : 'Replace your saved game?'}</h2>
    <p id={description}>{during === 'play' ? `Loading this file replaces this game: ${saved.label}, turn ${saved.turn}.`
      : `You have a saved game${saved.label ? `: ${saved.label}` : ''}, turn ${saved.turn}. ${file ? 'Loading this file replaces it.' : 'Starting a new game replaces it.'}`}</p>
    <p>To keep it, choose Go back, {during === 'play' ? '' : during === 'watch' ? 'open it from the title screen, ' : 'then Continue, '}then {'Menu\u00a0→\u00a0Save\u00a0to\u00a0file.'}</p>
    <div className="end-turn-actions">
      <button className="btn primary" onClick={onStart}>{file ? 'Load the file' : 'Start new game'}</button>
      <button ref={back} className="btn" onClick={onCancel}>Go back</button>
    </div>
  </dialog>;
}
