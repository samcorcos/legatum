import { useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore, type ReactNode } from 'react';
import { feel } from '../feel';

// Where an open selection tray shows the turn's walking primary (SeatBar renders it there, so the dock can step aside).
let walkSlot: HTMLElement | null = null;
const walkSlotWatchers = new Set<() => void>();
const setWalkSlot = (el: HTMLElement | null) => { walkSlot = el; walkSlotWatchers.forEach((notify) => notify()); };
const watchWalkSlot = (notify: () => void) => { walkSlotWatchers.add(notify); return () => { walkSlotWatchers.delete(notify); }; };
/** The open selection tray's place for Next / End turn, or null when no tray is open. */
export const usePhoneWalkSlot = () => useSyncExternalStore(watchWalkSlot, () => walkSlot);

/** Open only the current peek for the lifetime of a ring. A later manual expansion belongs to the player. */
export function expandForAdvisor() {
  const sheet = document.querySelector('.phone-sheet[data-peek]:not([data-held])');
  if (!sheet) return;
  sheet.dispatchEvent(new Event('advisor-expand'));
  return () => { sheet.dispatchEvent(new Event('advisor-release')); };
}

/**
 * The phone's bottom sheet: what is selected (or the turn's details) sits over the lower part of the map, so the map
 * stays in view. The handle grows it to most of the screen and back; a downward swipe on the handle closes it. With a
 * peek, the short tray shows only that (a unit's name and its main buttons): its controls (show more, close) join the
 * peek's title row, with no handle row above it. With `walk`, the tray stands in the turn dock's place and carries the
 * dock's primary. While `collapse` holds (the player is picking a tile on the map, or a lesson needs the map tools
 * above the sheet), the sheet stays in its short form and its handle is put away, keeping the selection and any order
 * being aimed.
 */
export function PhoneSheet({ label, onClose, onBack, backLabel, peek, collapse = false, walk = false, children }: {
  label: string; onClose: () => void; onBack?: () => void; backLabel?: string; peek?: ReactNode | ((expand: () => void) => ReactNode); collapse?: boolean; walk?: boolean; children: ReactNode;
}) {
  const [expandedBy, setExpandedBy] = useState<'player' | 'advisor' | null>(null);
  const tall = expandedBy !== null;
  useEffect(() => { if (collapse) setExpandedBy(null); }, [collapse]);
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
  // A lesson can put away the handle, but an explicit All builds tap belongs to the player.
  const expandPanel = () => { setExpandedBy('player'); feel.sheet(); };
  const toggle = () => { if (still && !tall) return; setExpandedBy(tall ? null : 'player'); feel.sheet(); };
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
    <section ref={box} className="phone-sheet" data-held={collapse && !tall || undefined} data-tall={tall || undefined}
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
        <button type="button" className="phone-sheet-grip" aria-expanded={tall} aria-disabled={still && !tall || undefined} data-fits={fits || undefined} aria-label={tall ? `Show less of ${label}` : `Show more of ${label}`} onClick={toggle}>
          <span aria-hidden="true" />
        </button>
        <div className="phone-sheet-end">
          {walk && <div className="phone-sheet-walk" ref={setWalkSlot} />}
          <button type="button" className="phone-sheet-close" aria-label={`Close ${label}`} onClick={onClose}>×</button>
        </div>
      </div>
      <div ref={body} className="phone-sheet-body" id="phone-sheet-content">{!tall && peek
        ? typeof peek === 'function' ? peek(expandPanel) : peek
        : children}</div>
    </section>
  );
}
