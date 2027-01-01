import { useEffect, useRef, type ReactNode } from 'react';
import { useJustQueued } from '../useJustQueued';
import { Icon } from './bits';
import './DiplomacyPanel.css';

export { useJustQueued };

/** A queued diplomacy order's ready line, with one explicit way to cancel it. */
export function QueuedDiplomacyLine({ name, children, onCancel, testId, focus = false, lapses = false, refused = false }: { name: string; children: ReactNode; onCancel: () => void; testId: string; focus?: boolean; lapses?: boolean; /** The game refused it: in red, with the warning mark. */ refused?: boolean }) {
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => { if (focus) cancel.current?.focus(); }, [focus]);
  return <p className={`diplomacy-queued${refused ? ' bad' : ''}`} data-testid={testId}>
    {lapses || refused ? <Icon name="ui-alert" size={13} className="ui-mark" /> : <Icon name="ui-check" size={13} className="diplomacy-queued-check" fallback="✓" />}{' '}
    <strong>{name}:</strong> {children}{' '}
    <button ref={cancel} className="link" onClick={onCancel}>Cancel</button>
  </p>;
}
