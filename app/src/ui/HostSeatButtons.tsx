import { useEffect, useRef, useState } from 'react';

interface SeatActionProps {
  label: string;
  /** What a screen reader calls the button: the label alone does not name the player. */
  hint: string;
  ask: string;
  keep: string;
  className: string;
  danger?: boolean;
  disabled: boolean;
  onConfirm: () => void;
}

/** The host's action on another player's seat. One click asks inline, with focus on the safe choice; Esc takes it too, and
 * either way the focus goes back to the button that asked. */
function SeatAction({ label, hint, ask, keep, className, danger = false, disabled, onConfirm }: SeatActionProps) {
  const [asking, setAsking] = useState(false);
  const opener = useRef<HTMLButtonElement>(null);
  const kept = useRef(false);
  const safe = useRef<HTMLButtonElement>(null);
  const confirm = useRef<HTMLSpanElement>(null);
  const btn = danger ? 'btn danger' : 'btn';
  useEffect(() => {
    if (!asking) {
      if (kept.current) opener.current?.focus({ preventScroll: true });
      kept.current = false;
      return;
    }
    safe.current?.focus({ preventScroll: true });
    // The whole question must be in view: a destructive button half under a pinned bar is a trap.
    confirm.current?.scrollIntoView?.({ block: 'nearest' });
  }, [asking]);
  const keepSeat = () => {
    kept.current = true;
    setAsking(false);
  };
  if (!asking) {
    return (
      <button ref={opener} className={`${btn} ${className}`} disabled={disabled} onClick={() => setAsking(true)} aria-label={hint}>
        {label}
      </button>
    );
  }
  return (
    <span
      ref={confirm}
      className="seat-confirm"
      role="alertdialog"
      aria-label={ask}
      onKeyDown={(e) => {
        if (e.key === 'Escape') {
          e.stopPropagation();
          e.preventDefault();
          keepSeat();
        }
      }}
    >
      <span className="seat-ask">{ask}</span>
      <span className="seat-answers">
        <button ref={safe} className="btn" onClick={keepSeat}>
          {keep}
        </button>
        <button
          className={`${btn} confirm`}
          disabled={disabled}
          onClick={() => {
            setAsking(false);
            onConfirm();
          }}
        >
          {label}
        </button>
      </span>
    </span>
  );
}

/** Take a connected player out of a seat. The seat stays closed until the host opens it. */
export function RemoveSeatButton({ name, onRemove, disabled = false }: { name: string; onRemove: () => void; disabled?: boolean }) {
  return <SeatAction label="Remove" hint={`Remove ${name}`} ask={`Remove ${name}?`} keep="Keep" className="remove-player" danger disabled={disabled} onConfirm={onRemove} />;
}

/** Give up the seat held for a player who is not connected, so anyone can take it. */
export function OpenSeatButton({ name, onOpen, disabled = false }: { name: string; onOpen: () => void; disabled?: boolean }) {
  return <SeatAction label="Open seat" hint={`Open seat: ${name}`} ask={`Open ${name}'s seat? Another player can then take it.`} keep="Keep it" className="open-seat" disabled={disabled} onConfirm={onOpen} />;
}
