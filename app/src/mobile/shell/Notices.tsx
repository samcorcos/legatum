// The phone's one notice pattern (02-spec.md, section 6): what happened, or what the game is doing, as a line over the
// map just above the bottom surface, never over a tray's buttons or the top row. A notice is a one-line toast of 38 px;
// one that holds an action (Undo, Save to file) is a short plate whose action wraps under its line when both do not
// fit. Every notice the desktop draws as a toast or an overlay is here: a refused order, the G17 undo after a
// decision, the autosave failure, the engine at work (and the Training AI's search), and the Ping aim.
// MobileShell publishes where it sits (--m-note-bottom).
import { useEffect, useState } from 'react';
import { plainOrderError } from '../../format';
import { feel } from '../../feel';
import { undoNotice, useNoticeLifetime } from '../../notice';
import { useGame } from '../../store';
import { cardText } from '../../training';
import { Icon } from '../../ui/index';
import { LineIcon } from '../kit/lineIcons';
import { saveGameToFile } from '../legacy';

const Close = ({ label, onClose, testid }: { label: string; onClose: () => void; testid?: string }) => (
  <button type="button" className="m-x m-note-x" aria-label={label} data-testid={testid} onClick={() => { feel.select(); onClose(); }}><Icon name="ui-cross" size={14} /></button>
);

/** The Training AI's search after End Turn: what it studies, and how far along (training.ts::cardText, as on desktop). */
function TrainingWait() {
  const training = useGame((s) => s.training);
  const view = useGame((s) => (s.views ? s.views[s.seat] ?? null : null));
  const [now, setNow] = useState(() => performance.now());
  useEffect(() => { const id = setInterval(() => setNow(performance.now()), 500); return () => clearInterval(id); }, []);
  if (!training) return null;
  const { title, line, fraction } = cardText(training, view, now);
  return <>
    <span className="m-note-text"><b>{title}</b> · {line}</span>
    <span className="m-note-track" role="progressbar" aria-label={title} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(fraction * 100)}><i style={{ width: `${Math.round(fraction * 100)}%` }} /></span>
  </>;
}

/** G17's line steps back (legacy.css) while your city's tray is the bottom surface: its status line carries it and Undo. */
export function Notices() {
  const error = useGame((s) => s.error);
  const notice = useGame((s) => s.notice);
  const autosave = useGame((s) => s.autosaveNotice);
  const busy = useGame((s) => s.busy);
  const training = useGame((s) => !!s.training?.waiting);
  const resolvingToEnd = useGame((s) => s.resolvingToEnd);
  const pinging = useGame((s) => s.pingMode);
  const set = useGame((s) => s.set);
  // Another window holds this seat: its banner says so, and a refusal from here would only confuse it.
  const taken = useGame((s) => s.client?.kind === 'remote' && s.net?.conn === 'taken');
  useNoticeLifetime();
  const good = !!error?.startsWith('Save updated:');
  return <>
    {/* The engine is at work: the map takes no orders until it is done, as under the desktop's busy card. */}
    {busy && <div className="m-busy" data-testid="phone-busy-block" />}
    <div className="m-notes" data-testid="phone-notices">
      {busy && <div className={`m-fl m-note${training ? ' plate' : ''}`} role="status" data-testid="phone-busy">
        <span className="spinner" aria-hidden="true" />
        {training ? <TrainingWait /> : <span className="m-note-text">{busy}</span>}
        {resolvingToEnd && <button type="button" className="m-btn m-note-act" onClick={() => { feel.select(); useGame.getState().stopResolving(); }}>Stop after this turn</button>}
      </div>}
      {error && !taken && <div className={`m-fl m-note ${good ? 'good' : 'bad'}`} role="alert" data-testid="phone-error">
        <Icon name={good ? 'ui-check' : 'ui-alert'} size={16} />
        <span className="m-note-text wrap">{plainOrderError(error)}</span>
        <Close label="Dismiss" testid="phone-error-close" onClose={() => set({ error: null })} />
      </div>}
      {notice && <div className="m-fl m-note done" role="status" data-testid="phone-decision">
        <Icon name="ui-check" size={16} />
        <span className="m-note-text wrap">{notice.text}</span>
        <button type="button" className="m-btn m-note-act" aria-label="Undo" onClick={() => { feel.select(); undoNotice(); }}>Undo</button>
      </div>}
      {autosave && <div className="m-fl m-note plate" role="status" data-testid="save-notice">
        <Icon name="ui-alert" size={16} />
        <span className="m-note-text wrap">Not saved in this browser.</span>
        <button type="button" className="m-btn m-note-act" onClick={() => { feel.select(); saveGameToFile(); set({ autosaveNotice: false }); }}>Save to file</button>
        <Close label="Dismiss" onClose={() => set({ autosaveNotice: false })} />
      </div>}
      {pinging && <div className="m-fl m-note" role="status" data-testid="ping-hint">
        <LineIcon name="ping" size={18} />
        <span className="m-note-text">Tap a tile to ping it</span>
        <Close label="Cancel ping" onClose={() => useGame.getState().setPingMode(false)} />
      </div>}
    </div>
  </>;
}
