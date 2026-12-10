import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { feel } from '../feel';

/**
 * The phone's bottom sheet: what is selected (or the turn's details) sits over the lower part of the map, above the
 * turn bar, so the map stays in view. The handle grows it to most of the screen and back; a downward swipe on the
 * handle closes it. With a peek, the short sheet shows only that (a unit's name and its main buttons), so the map
 * around the unit stays in view; the handle opens the full card. While `collapse` holds (the player is picking a tile on
 * the map, or a lesson needs the map tools above the sheet), the sheet stays in its short form and its handle is put
 * away, keeping the selection and any order being aimed.
 */
export function PhoneSheet({ label, onClose, peek, collapse = false, children }: { label: string; onClose: () => void; peek?: ReactNode; collapse?: boolean; children: ReactNode }) {
  const [tall, setTall] = useState(false);
  useEffect(() => { if (collapse) setTall(false); }, [collapse]);
  const start = useRef<number | null>(null);
  const toggle = () => { if (collapse) return; setTall((t) => !t); feel.sheet(); };
  // The map's corner tools (lens, world map) stand just above the sheet: publish its height.
  const box = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const el = box.current, game = el?.closest<HTMLElement>('.game');
    if (!el || !game) return;
    const publish = () => game.style.setProperty('--phone-sheet-h', `${el.offsetHeight}px`);
    publish();
    const watch = new ResizeObserver(publish);
    watch.observe(el);
    return () => { watch.disconnect(); game.style.removeProperty('--phone-sheet-h'); };
  }, []);
  return (
    <section ref={box} className="phone-sheet" data-held={collapse || undefined} data-tall={tall || undefined} data-peek={(!tall && !!peek) || undefined} aria-label={label}>
      <div className="phone-sheet-head"
        onPointerDown={(e) => { start.current = e.clientY; }}
        onPointerUp={(e) => {
          const from = start.current;
          start.current = null;
          if (from === null) return;
          const dy = e.clientY - from;
          if (dy > 48) { if (tall) setTall(false); else onClose(); }
          else if (dy < -48 && !tall && !collapse) setTall(true);
        }}>
        <button type="button" className="phone-sheet-grip" aria-expanded={tall} aria-disabled={collapse || undefined} aria-label={tall ? `Show less of ${label}` : `Show more of ${label}`} onClick={toggle}>
          <span aria-hidden="true" />
        </button>
        <button type="button" className="phone-sheet-close" aria-label={`Close ${label}`} onClick={onClose}>×</button>
      </div>
      <div className="phone-sheet-body" id="phone-sheet-content">{!tall && peek ? peek : children}</div>
    </section>
  );
}
