// A turn that will not finish, on a phone: a plate, never the desktop dialog (docs/design/phone-native/02-spec.md,
// section 12's shape, with legatum-ui's dialog rules). The safe choice comes first and is the one filled button (Save
// and report); the destructive one is quiet and says what it does (End the turn with my orders cleared). × and Escape
// put it away; the next failure opens it again. Same store state and save path as desktop (ui/TurnFailureDialog.tsx).
import { useEffect, useState } from 'react';
import { worldEra } from '../../celebrate/eraArt';
import { feel } from '../../feel';
import { useGame } from '../../store';
import { Icon } from '../../ui/index';
import { useReducedMotion } from '../../ui/useReducedMotion';
import { saveAndReport } from '../shared';
import { eraPic } from '../moments/PhoneMoment';
import { Plate, PlateButton, PlateLink } from '../moments/Plate';
import '../moments/moments.css';
import './turn.css';

export function TurnFailurePlate() {
  const failure = useGame((s) => s.turnFailure);
  const view = useGame((s) => s.views?.[s.seat] ?? null);
  const reduced = useReducedMotion();
  const [note, setNote] = useState<string | null>(null);
  // A note from an earlier state (Saved.) must not carry into the next failure.
  useEffect(() => setNote(null), [failure]);
  useEffect(() => {
    if (!failure) return;
    const esc = (e: KeyboardEvent) => { if (e.key === 'Escape' && !e.defaultPrevented) { e.preventDefault(); useGame.getState().set({ turnFailure: null }); } };
    window.addEventListener('keydown', esc);
    return () => window.removeEventListener('keydown', esc);
  }, [failure]);
  if (!failure) return null;
  const close = () => { feel.select(); useGame.getState().set({ turnFailure: null }); };
  const save = async () => {
    feel.commit();
    const ok = await saveAndReport();
    setNote(ok ? 'Saved. Your game file and its history are in your downloads.' : 'Could not save the file.');
  };
  return <div className="m-failure-plate">
    <Plate testId="turn-failure" label="This turn will not finish" reduced={reduced} className="failure" art={eraPic(worldEra(view))}
      kicker={view ? `Turn ${view.turn}` : 'Ending the turn'} title="This turn will not finish"
      actions={<div className="m-end-acts">
        <PlateButton testId="failure-save" onClick={() => void save()}>Save and report</PlateButton>
        {!failure.cleared && <div className="m-end-links"><PlateLink testId="failure-clear" danger onClick={() => { feel.commit(); useGame.getState().endTurnWithoutOrders(); }}>End the turn with my orders cleared</PlateLink></div>}
      </div>}>
      <button type="button" className="m-plate-x" aria-label="Close" onClick={close}><Icon name="ui-cross" size={16} /></button>
      <p className="m-plate-lines">{failure.cleared
        ? 'It failed again, even without your orders. Your game is safe at the start of this turn.'
        : 'The game stopped while ending this turn, twice. Your game is safe at the start of this turn.'}</p>
      <ul className="m-plate-rows">
        <li><Icon name="ui-check" size={16} />Save and report puts your game file and its history in your downloads, to send with a bug report.</li>
        {!failure.cleared && <li className="cost"><Icon name="ui-cross" size={16} />Clearing your orders drops what you planned this turn.</li>}
      </ul>
      <p className="m-plate-lines one" role="status" data-testid="failure-note">{note}</p>
    </Plate>
  </div>;
}
