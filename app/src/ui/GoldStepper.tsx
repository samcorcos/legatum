// One way to enter an amount of Gold (or a strategic resource) in a panel (UI review of PR 184):
// − and + steppers around a number box, then the Gold coin (or resource icon).
import { useLayoutEffect, useRef, useState } from 'react';
import { resourceArtUrl } from '../icons';
import { thousands } from '../score';
import { YIELD_COLORS } from '../theme';
import type { SupplyKind } from '../types';
import { Icon } from './bits';
import './GoldStepper.css';

/**
 * `value` is the box's text, so a caller may let it be empty or out of range and say why beside it
 * (Give Gold), or keep its own text and clamp a typed amount (the offer field). The buttons and arrow keys
 * move by `step` within `min`..`max`; any whole number can be typed.
 */
export function GoldStepper({ value, onChange, onBlur, min = 1, max, step = 10, label, resource, food, showIcon = true, grouped = false, disabled = false }: {
  value: string; onChange: (text: string) => void; onBlur?: () => void; min?: number; max: number; step?: number; label: string; resource?: SupplyKind; food?: boolean; showIcon?: boolean; disabled?: boolean;
  /** "3,615" while it isn't being typed in. The screen then says what is wrong with a figure: the browser refuses none. */
  grouped?: boolean;
}) {
  const [typing, setTyping] = useState(false);
  const box = useRef<HTMLInputElement>(null);
  // Dropping the comma on focus loses the selection a Tab made, and the next digit would join the old figure.
  useLayoutEffect(() => { if (grouped && typing) box.current?.select(); }, [grouped, typing]);
  const n = Number(value);
  const at = Number.isFinite(n) && value.trim() !== '' ? Math.trunc(n) : min;
  const move = (by: number) => onChange(String(Math.max(min, Math.min(max, at + by))));
  const resUrl = resource ? resourceArtUrl(resource, 32) : null;
  return <span className="gold-stepper">
    <button type="button" className="gold-step" aria-label={resource ? `${step} ${resource} less` : food ? `${step} Food less` : `${step} Gold less`} disabled={disabled || at <= min} onClick={() => move(-step)}>−</button>
    <input ref={box} inputMode="numeric" aria-label={label} disabled={disabled} {...(grouped
      ? { type: 'text', autoComplete: 'off', role: 'spinbutton', 'aria-valuenow': at, 'aria-valuemin': min, 'aria-valuemax': Math.max(min, max), value: !typing && /^\d+$/.test(value) ? thousands(at) : value }
      : { type: 'number', min, max: Math.max(min, max), step: 1, value })}
      onFocus={() => setTyping(true)}
      onKeyDown={(e) => { if (e.key === 'ArrowUp' || e.key === 'ArrowDown') { e.preventDefault(); move(e.key === 'ArrowUp' ? step : -step); } }}
      onChange={(e) => onChange(grouped ? e.target.value.replace(/[,\s]/g, '') : e.target.value)} onBlur={() => { setTyping(false); onBlur?.(); }} />
    <button type="button" className="gold-step" aria-label={resource ? `${step} ${resource} more` : food ? `${step} Food more` : `${step} Gold more`} disabled={disabled || at >= max} onClick={() => move(step)}>+</button>
    {showIcon && (resUrl
      ? <img className="amt-icon" src={resUrl} alt="" aria-hidden="true" width={15} height={15} />
      : <Icon name={food ? "yield-food" : "yield-gold"} size={14} color={food ? YIELD_COLORS.food : YIELD_COLORS.gold} />)}
  </span>;
}
