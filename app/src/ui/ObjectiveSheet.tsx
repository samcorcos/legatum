// The victory points dialog and the top-bar entry point. The ledger renders the score.
import { useRef } from 'react';
import { endTurn } from '../gameOutcome';
import { useGame } from '../store';
import { buildVpModel } from '../vpModel';
import { ScoreLedger } from './ScoreLedger';
import { useModalDialog } from './useModalDialog';
import './objectiveSheet.css';

/** The sheet itself: a modal dialog over the map, opened from the race panel. */
export function ObjectiveSheet() {
  const view = useGame((s) => (s.views ? s.views[s.seat] : null));
  const observerActive = useGame((s) => s.observer.active);
  const open = useGame((s) => s.vpExpanded);
  const set = useGame((s) => s.set);
  const closeButton = useRef<HTMLButtonElement>(null);
  const shown = open && !!view;
  const close = () => set({ vpExpanded: false });
  const { dialogProps } = useModalDialog({ open: shown, onClose: close, initialFocus: closeButton, backdrop: 'pointerdown', trapKeys: true });
  if (!shown || !view) return null;
  const model = buildVpModel(view, { neutral: observerActive });
  return (
    <dialog {...dialogProps} className="vh-sheet sl-sheet paper-grain" aria-labelledby="vh-sheet-title" data-dismissible="victory" data-testid="objective-sheet">
      <ScoreLedger model={model} turn={endTurn(view)} close={close} closeRef={closeButton} />
    </dialog>
  );
}
