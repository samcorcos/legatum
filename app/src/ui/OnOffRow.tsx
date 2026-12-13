import { useId, type ReactNode } from 'react';

/**
 * Phone settings: one binary setting as a row, its name on the left and an On/Off segment on the right, like Map
 * animations and Full screen. A tap anywhere on the row flips it, so the target is the whole row, not a small box.
 */
export function OnOffRow({ label, on, set, disabled, children }: { label: string; on: boolean; set: (on: boolean) => void; disabled?: boolean; children?: ReactNode }) {
  const id = useId();
  return <div className="settings-row onoff-row" data-on={on || undefined}
    onClick={(e) => { if (!disabled && !(e.target as Element).closest('button, a, input')) set(!on); }}>
    <span id={id} className="lbl">{label}</span>
    <div className="seg small" role="group" aria-labelledby={id}>
      <button type="button" className={on ? 'on' : ''} aria-pressed={on} disabled={disabled} onClick={() => set(true)}>On</button>
      <button type="button" className={on ? '' : 'on'} aria-pressed={!on} disabled={disabled} onClick={() => set(false)}>Off</button>
    </div>
    {children}
  </div>;
}
