import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react';
import { calendarLabel } from '../data';
import { earlierTurnForecast, earlierTurns, leavingTurn, NO_EARLIER_TURN, openEarlierTurn, ordersGiven, type AutosaveTurn } from '../earlierTurns';
import { useGame } from '../store';
import './EndTurnConfirmation.css';
import './ReplaceGameDialog.css';
import './EarlierTurnDialog.css';

/**
 * "Load an earlier turn" (local games only): the turns this browser kept for one game, newest first, below the turn
 * being left. Choosing one opens it at its start; the turns after it are discarded (store.ts rewindTo).
 */
export function EarlierTurnDialog({ campaign, current, onClose }: { campaign: string; /** The turn being left: shown turns are earlier. */ current: number; onClose: () => void }) {
  const leaving = useGame((s) => leavingTurn(s.views?.[s.seat], current));
  const orders = useGame(ordersGiven);
  const dialog = useRef<HTMLDialogElement>(null);
  const back = useRef<HTMLButtonElement>(null);
  const title = useId();
  const [turns, setTurns] = useState<AutosaveTurn[] | null>(null);
  const [chosen, setChosen] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [opening, setOpening] = useState(false);
  useLayoutEffect(() => {
    const el = dialog.current;
    if (!el) return;
    el.showModal();
    back.current?.focus({ preventScroll: true });
    return () => el.close();
  }, []);
  useEffect(() => {
    let live = true;
    void earlierTurns(campaign, current).then((earlier) => {
      if (!live) return;
      setTurns(earlier);
      setChosen(earlier[0]?.id ?? null);
    });
    return () => { live = false; };
  }, [campaign, current]);
  const pick = turns?.find((t) => t.id === chosen) ?? null;
  const goBack = async () => {
    if (!pick) return;
    setOpening(true);
    setProblem(null);
    const { ok, problem } = await openEarlierTurn(campaign, pick);
    if (ok) { onClose(); return; }
    setOpening(false);
    setProblem(problem);
  };
  return <dialog ref={dialog} className="modal end-turn-confirmation replace-game earlier-turn" data-testid="earlier-turn" data-game-overlay="" aria-labelledby={title}
    onCancel={(e) => { e.preventDefault(); if (!opening) onClose(); }}
    // A second Escape closes the window without asking (Chrome): show it again while the turn opens.
    onClose={(e) => { if (!e.currentTarget.open) { e.currentTarget.style.animation = 'none'; e.currentTarget.showModal(); if (!opening) onClose(); } }}>
    <h2 id={title}>Load an earlier turn</h2>
    {turns === null ? <p>Looking for saved turns…</p>
      : !turns.length ? <p>{NO_EARLIER_TURN}</p>
      : <>
        <p>{leaving}</p>
        <div className="earlier-turn-list" role="radiogroup" aria-label="Saved turns">
          {turns.map((t) => (
            <label key={t.id} className={`earlier-turn-row ${t.id === chosen ? 'chosen' : ''}`}>
              <input type="radio" name="earlier-turn" checked={t.id === chosen} disabled={opening} onChange={() => setChosen(t.id)} />
              <span className="earlier-turn-name">Turn {t.turn}</span>
              <span className="earlier-turn-when">{calendarLabel(t.turn)}</span>
            </label>
          ))}
        </div>
      </>}
    {pick && <p className="earlier-turn-forecast">{earlierTurnForecast(pick.turn, current, orders)}</p>}
    {problem && <p className="earlier-turn-problem" role="alert">{problem}</p>}
    <div className="end-turn-actions">
      {pick && <button className="btn primary" disabled={opening} onClick={() => void goBack()}>{opening ? 'Opening…' : `Go back to turn ${pick.turn}`}</button>}
      <button ref={back} className="btn" disabled={opening} onClick={onClose}>Cancel</button>
    </div>
  </dialog>;
}
