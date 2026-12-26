import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react';
import { calendarLabel } from '../data';
import { earlierTurnForecast, earlierTurns, leavingTurn, NO_EARLIER_TURN, openEarlierTurn, ordersGiven, type AutosaveTurn } from '../earlierTurns';
import { useGame } from '../store';
import './EndTurnConfirmation.css';
import './ReplaceGameDialog.css';
import './EarlierTurnDialog.css';

type EarlierTurnState =
  | { phase: 'loading' }
  | { phase: 'empty' }
  | { phase: 'load-error'; problem: string }
  | { phase: 'ready'; turns: AutosaveTurn[]; chosen: string; problem: string | null }
  | { phase: 'opening'; turns: AutosaveTurn[]; chosen: string; fromTurn: number };

const LOAD_ERROR_PROBLEM = 'Could not read saved turns. Close this window and try again.';
const OPEN_ERROR_PROBLEM = 'Could not open that turn. Try again or choose another turn.';

/**
 * "Load an earlier turn" (local games only): the turns this browser kept for one game, newest first, below the turn
 * being left. Choosing one opens it at its start; the turns after it are discarded (store.ts rewindTo).
 */
export function EarlierTurnDialog({ campaign, current, onClose }: { campaign: string; /** The turn being left: shown turns are earlier. */ current: number; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const back = useRef<HTMLButtonElement>(null);
  const mountedRef = useRef(true);
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;
  const openSeqRef = useRef(0);
  const activeOpenRef = useRef<{ seq: number; campaign: string; targetTurn: number } | null>(null);
  const title = useId();
  const [state, setState] = useState<EarlierTurnState>({ phase: 'loading' });
  const displayCurrent = state.phase === 'opening' ? state.fromTurn : current;
  const leaving = useGame((s) => leavingTurn(s.views?.[s.seat], displayCurrent));
  const orders = useGame(ordersGiven);
  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      activeOpenRef.current = null;
      openSeqRef.current += 1;
    };
  }, []);
  useLayoutEffect(() => {
    const el = dialog.current;
    if (!el) return;
    el.showModal();
    back.current?.focus({ preventScroll: true });
    return () => el.close();
  }, []);
  useEffect(() => {
    const activeOpen = activeOpenRef.current;
    // Rewinding updates the store's live turn before openEarlierTurn resolves: keep the picker locked and wait for close.
    if (activeOpen && activeOpen.campaign === campaign && activeOpen.targetTurn === current) return;
    if (activeOpen) {
      activeOpenRef.current = null;
      openSeqRef.current += 1;
    }
    let live = true;
    setState({ phase: 'loading' });
    void (async () => {
      try {
        const earlier = await earlierTurns(campaign, current);
        if (!live) return;
        if (!earlier.length) {
          setState({ phase: 'empty' });
          return;
        }
        setState({ phase: 'ready', turns: earlier, chosen: earlier[0]!.id, problem: null });
      } catch {
        if (!live) return;
        setState({ phase: 'load-error', problem: LOAD_ERROR_PROBLEM });
      }
    })();
    return () => { live = false; };
  }, [campaign, current]);
  const opening = state.phase === 'opening';
  const turns = state.phase === 'ready' || state.phase === 'opening' ? state.turns : null;
  const chosen = state.phase === 'ready' || state.phase === 'opening' ? state.chosen : null;
  const pick = turns?.find((t) => t.id === chosen) ?? null;
  const problem = state.phase === 'ready' || state.phase === 'load-error' ? state.problem : null;
  const goBack = async () => {
    if (state.phase !== 'ready' || !pick) return;
    const { turns: currentTurns, chosen: currentChosen } = state;
    const seq = ++openSeqRef.current;
    activeOpenRef.current = { seq, campaign, targetTurn: pick.turn };
    setState({ phase: 'opening', turns: currentTurns, chosen: currentChosen, fromTurn: current });
    try {
      const result = await openEarlierTurn(campaign, pick);
      if (!mountedRef.current || openSeqRef.current !== seq) return;
      activeOpenRef.current = null;
      if (result.ok) { onCloseRef.current(); return; }
      setState({ phase: 'ready', turns: currentTurns, chosen: currentChosen, problem: result.problem });
    } catch {
      if (!mountedRef.current || openSeqRef.current !== seq) return;
      activeOpenRef.current = null;
      setState({ phase: 'ready', turns: currentTurns, chosen: currentChosen, problem: OPEN_ERROR_PROBLEM });
    }
  };
  return <dialog ref={dialog} className="modal end-turn-confirmation replace-game earlier-turn" data-testid="earlier-turn" data-phase={state.phase} data-game-overlay="" aria-labelledby={title}
    onCancel={(e) => { e.preventDefault(); if (!opening) onClose(); }}
    // A second Escape closes the window without asking (Chrome): show it again while the turn opens.
    onClose={(e) => { if (!e.currentTarget.open) { e.currentTarget.style.animation = 'none'; e.currentTarget.showModal(); if (!opening) onClose(); } }}>
    <h2 id={title}>Load an earlier turn</h2>
    {state.phase === 'loading' ? <p>Looking for saved turns…</p>
      : state.phase === 'empty' ? <p>{NO_EARLIER_TURN}</p>
      : turns ? <>
        <p>{leaving}</p>
        <div className="earlier-turn-list" role="radiogroup" aria-label="Saved turns">
          {turns.map((t) => (
            <label key={t.id} className={`earlier-turn-row ${t.id === chosen ? 'chosen' : ''}`}>
              <input type="radio" name="earlier-turn" checked={t.id === chosen} disabled={opening} onChange={() => setState((s) => (s.phase === 'ready' ? { ...s, chosen: t.id, problem: null } : s))} />
              <span className="earlier-turn-name">Turn {t.turn}</span>
              <span className="earlier-turn-when">{calendarLabel(t.turn)}</span>
            </label>
          ))}
        </div>
      </> : null}
    {pick && <p className="earlier-turn-forecast">{earlierTurnForecast(pick.turn, displayCurrent, orders)}</p>}
    {problem && <p className="earlier-turn-problem" role="alert">{problem}</p>}
    <div className="end-turn-actions">
      {pick && <button className="btn primary" disabled={opening} onClick={() => void goBack()}>{opening ? 'Opening…' : `Go back to turn ${pick.turn}`}</button>}
      <button ref={back} className="btn" disabled={opening} onClick={onClose}>Cancel</button>
    </div>
  </dialog>;
}
