import { useId, useRef } from 'react';
import { useModalDialog } from './useModalDialog';
import './EndTurnConfirmation.css';
import './ReplaceGameDialog.css';

/** Asks before End game. Keep playing is the safe choice: it has focus and Esc means it. `everyone`: you host an online game. */
export function EndGameDialog({ everyone, onEnd, onCancel }: { everyone: boolean; onEnd(): void; onCancel(): void }) {
  const back = useRef<HTMLButtonElement>(null);
  const title = useId();
  const description = useId();
  const { dialogProps } = useModalDialog({ onClose: onCancel, initialFocus: back });
  return <dialog {...dialogProps} className="modal end-turn-confirmation replace-game" data-testid="end-game" data-game-overlay="" aria-labelledby={title} aria-describedby={description}>
    <h2 id={title}>{everyone ? 'End the game for everyone?' : 'End this game?'}</h2>
    <p id={description}>{everyone ? 'The game ends with no winner, and every player sees the game report. It cannot be resumed.'
      : 'The game ends with no winner, and you see the game report. To play on later, choose Exit to title instead.'}</p>
    <div className="end-turn-actions">
      <button className="btn primary" onClick={onEnd}>End game</button>
      <button ref={back} className="btn" onClick={onCancel}>Keep playing</button>
    </div>
  </dialog>;
}
