import { useEffect, useRef, type ReactNode } from 'react';
import { refusalLine } from '../orders';
import { upperFirst } from '../plural';
import { useJustQueued } from '../useJustQueued';
import { Amounts } from './Amounts';
import { Icon } from './bits';
import './diplomacyParts.css';

export { useJustQueued };

/** A queued diplomacy order's ready line, with one explicit way to cancel it. Refused, it says so and why, in red, and nothing of `children`, which says what the order will do. */
export function QueuedDiplomacyLine({ name, children, onCancel, action = 'Cancel', testId, focus = false, lapses = false, warn = false, refused, offer = false }: { name: string; children?: ReactNode; onCancel: () => void; action?: string; testId: string; focus?: boolean; lapses?: boolean; /** Another order of yours could cancel this one. */ warn?: boolean; /** Why the game refuses it. */ refused?: string; /** It asks for an answer, so it is sent. */ offer?: boolean }) {
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => { if (focus) cancel.current?.focus(); }, [focus]);
  return <p className={`diplomacy-queued${refused ? ' bad' : ''}`} data-testid={testId}>
    {lapses || refused || warn ? <Icon name="ui-alert" size={13} className="ui-mark" /> : <Icon name="ui-check" size={13} className="diplomacy-queued-check" fallback="✓" />}{' '}
    <strong>{name}:</strong> {refused ? <>{offer ? 'can’t be sent.' : 'not possible.'} <Amounts text={upperFirst(refusalLine(refused))} /></> : children}{' '}
    <button ref={cancel} className={action === 'Cancel' ? 'link' : 'link tall'} onClick={onCancel}>{action}</button>
  </p>;
}
