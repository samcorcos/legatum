import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { feel } from '../feel';

/** Open only the current peek for the lifetime of a ring. A later manual expansion belongs to the player. */
export function expandForAdvisor() {
  const sheet = document.querySelector('.phone-sheet[data-peek]:not([data-held])');
  if (!sheet) return;
  sheet.dispatchEvent(new Event('advisor-expand'));
  return () => { sheet.dispatchEvent(new Event('advisor-release')); };
}

/**
 * The phone's bottom sheet: what is selected (or the turn's details) sits over the lower part of the map, above the
 * turn bar, so the map stays in view. The handle grows it to most of the screen and back; a downward swipe on the
 * handle closes it. With a peek, the short sheet shows only that (a unit's name and its main buttons), so the map
 * around the unit stays in view; the handle opens the full card. While `collapse` holds (the player is picking a tile on
 * the map, or a lesson needs the map tools above the sheet), the sheet stays in its short form and its handle is put
 * away, keeping the selection and any order being aimed.
 */
export function PhoneSheet({ label, onClose, onBack, backLabel, peek, collapse = false, shrinkKey = null, children }: {
  label: string; onClose: () => void; onBack?: () => void; backLabel?: string; peek?: ReactNode; collapse?: boolean; shrinkKey?: string | null; children: ReactNode;
}) {
  const [expandedBy, setExpandedBy] = useState<'player' | 'advisor' | null>(null);
  const tall = expandedBy !== null;
  useEffect(() => { if (collapse) setExpandedBy(null); }, [collapse]);
  // A one-time reset to peek when entering a new plane/action aiming pair: keeps the handle usable so the player can
  // reopen the list, and preserves deliberate expansion across hover changes.
  const prevShrink = useRef(shrinkKey);
  useEffect(() => {
    if (shrinkKey && shrinkKey !== prevShrink.current) setExpandedBy(null);
    prevShrink.current = shrinkKey;
  }, [shrinkKey]);
  // A short sheet whose whole content already shows offers no taller form: the handle would open an empty sheet.
  const [fits, setFits] = useState(false);
  const body = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = body.current;
    if (!el || tall || peek) { setFits(false); return; }
    const check = () => setFits(el.scrollHeight <= el.clientHeight + 1);
    check();
    if (typeof ResizeObserver === 'undefined') return;
    const watch = new ResizeObserver(check);
    watch.observe(el);
    for (const child of el.children) watch.observe(child);
    return () => watch.disconnect();
  });
  const still = collapse || fits;
  const start = useRef<number | null>(null);
  const toggle = () => { if (still) return; setExpandedBy(tall ? null : 'player'); feel.sheet(); };
  const box = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const el = box.current!;
    const expand = () => setExpandedBy((owner) => owner ?? 'advisor');
    const release = () => setExpandedBy((owner) => owner === 'advisor' ? null : owner);
    el.addEventListener('advisor-expand', expand);
    el.addEventListener('advisor-release', release);
    return () => {
      el.removeEventListener('advisor-expand', expand);
      el.removeEventListener('advisor-release', release);
    };
  }, []);
  // The map's corner tools (lens, world map) stand just above the sheet: publish its height.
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
    <section ref={box} className="phone-sheet" data-held={collapse || undefined} data-tall={tall || undefined}
      data-advisor-expanded={expandedBy === 'advisor' || undefined} data-peek={(!tall && !!peek) || undefined} aria-label={label}>
      <div className="phone-sheet-head"
        onPointerDown={(e) => { start.current = e.clientY; }}
        onPointerUp={(e) => {
          const from = start.current;
          start.current = null;
          if (from === null) return;
          const dy = e.clientY - from;
          if (dy > 48) { if (tall) setExpandedBy(null); else onClose(); }
          else if (dy < -48 && !tall && !still) setExpandedBy('player');
        }}>
        {onBack && <button type="button" className="phone-sheet-back" onClick={onBack} aria-label={`Back to ${backLabel ?? 'the list'}`}>
          <span aria-hidden="true">‹</span> {backLabel}
        </button>}
        <button type="button" className="phone-sheet-grip" aria-expanded={tall} aria-disabled={still || undefined} data-fits={fits || undefined} aria-label={tall ? `Show less of ${label}` : `Show more of ${label}`} onClick={toggle}>
          <span aria-hidden="true" />
        </button>
        <button type="button" className="phone-sheet-close" aria-label={`Close ${label}`} onClick={onClose}>×</button>
      </div>
      <div ref={body} className="phone-sheet-body" id="phone-sheet-content">{!tall && peek ? peek : children}</div>
    </section>
  );
}
