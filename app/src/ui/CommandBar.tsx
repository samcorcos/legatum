import { useMemo, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { closeDismissibleOverlay, OVERLAY_DISMISS_ORDER } from '../gameplayKeys';
import { isReadOnlyObserver, useGame } from '../store';
import { useAdvisor } from './advisorModel';
import { actions, type MenuAction } from './commandActions';
import { destinations, searchDestinations, type Destination, type MenuPage } from './commandDestinations';
import { Amounts } from './Amounts';
import { useSettingRows } from './commandSettings';
import { useModalDialog } from './useModalDialog';
import './commandBar.css';

const blockers = 'dialog[open]:not([data-dismissible]):not(.command-bar), [data-game-overlay]:not([data-dismissible]):not(.menu):not(.command-bar), .moment-card, .era-takeover, .campaign-launch, .campaign-dispatch';

export function useCommandBar(openMenu: (page: MenuPage | 'none') => void) {
  const [seat, setSeat] = useState<number | null>(null);
  const available = useGame((s) => !s.busy && !s.place && !!s.views?.[s.seat] && !s.views[s.seat]?.finished && !isReadOnlyObserver(s) ? s.seat : null);
  const close = () => setSeat(null);
  const open = () => {
    if (available === null || document.querySelector(blockers)) return;
    openMenu('none');
    setSeat(available);
    useAdvisor.getState().markSeen('commandBar');
  };
  useEffect(() => {
    if (seat !== available) close();
    const key = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.isComposing || e.altKey || e.shiftKey || !(e.metaKey || e.ctrlKey) || e.key.toLowerCase() !== 'k') return;
      if (seat === null && (available === null || document.querySelector(blockers) ||
        (e.target instanceof Element && e.target.closest('input, textarea, select, [contenteditable]')))) return;
      e.preventDefault();
      e.stopPropagation();
      if (!e.repeat) { if (seat === null) open(); else close(); }
    };
    window.addEventListener('keydown', key, true);
    return () => window.removeEventListener('keydown', key, true);
  }, [available, seat]);
  return { open: available !== null ? open : null, visible: seat !== null && seat === available, close };
}

export function CommandBar({ close, menu, sidebar, actions: menuActions = [] }: { close(): void; actions?: readonly MenuAction[]; menu(page: MenuPage): void; sidebar(page: 'turn' | 'race'): void }) {
  const input = useRef<HTMLInputElement>(null);
  const { dialogProps } = useModalDialog({ onClose: close, initialFocus: input, restoreFocus: true, backdrop: 'pointerdown', trapKeys: true });
  const [query, setQuery] = useState('');
  const [index, setIndex] = useState(0);
  const state = useGame();
  const rows = useMemo(() => destinations(state, menu, sidebar), [state, menu, sidebar]);
  // After the places, so Enter in a bar just opened never ends the turn. Read as the bar opens, while the card it reads is on the screen.
  const [doing] = useState(() => actions(state, menuActions));
  const settings = useSettingRows(() => menu('settings'));
  // The Guide's text is a large file of its own: it arrives while the player types.
  const [guide, setGuide] = useState<Destination[]>([]);
  useEffect(() => {
    let shown = true;
    import('./guideIndex').then((m) => { if (shown) setGuide(m.guideTopics()); }, () => {});
    return () => { shown = false; };
  }, []);
  // The switches' rows are new on each draw, but change only when a label does: moving the highlight searches nothing again.
  const switches = settings.map((r) => r.label).join();
  const all = useMemo(() => [
    ...rows.map((r) => r.detail === 'Guide' ? { ...guide.find((g) => g.detail === 'Guide' && g.label === r.label), ...r } : r),
    ...doing, ...guide.filter((g) => g.detail !== 'Guide'), ...settings], [rows, doing, guide, switches]);
  const matches = useMemo(() => searchDestinations(all, query), [all, query]);
  const active = Math.min(index, matches.length - 1);
  const text = matches[active]?.text;
  useLayoutEffect(() => {
    document.getElementById('destination-' + active)?.scrollIntoView?.({ block: 'nearest' });
  }, [active, query]);
  const choose = (entry?: Destination) => {
    if (!entry || document.querySelector(blockers)) return;
    if (entry.stays) return entry.go();
    close();
    for (const overlay of OVERLAY_DISMISS_ORDER) closeDismissibleOverlay(overlay);
    entry.go();
  };
  return <dialog {...dialogProps} className="command-bar" aria-label="Command bar" data-game-overlay>
    <div className="command-search">
      <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
        <circle cx="10" cy="10" r="7" /><path d="m15 15 6 6" />
      </svg>
      <input ref={input} role="combobox" aria-label="Find anything in the game" aria-controls="destinations" aria-expanded="true"
        aria-autocomplete="list" aria-activedescendant={active >= 0 ? 'destination-' + active : undefined}
        placeholder="Find or do anything: Steel, end turn, a city…" value={query} autoComplete="off" spellCheck={false}
        onChange={(e) => { setQuery(e.target.value); setIndex(0); }}
        onKeyDown={(e) => {
          if (e.nativeEvent.isComposing) return;
          if (e.key === 'Enter') { e.preventDefault(); if (!e.repeat) choose(matches[active]); }
          if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
            e.preventDefault();
            if (matches.length) setIndex((active + (e.key === 'ArrowDown' ? 1 : -1) + matches.length) % matches.length);
          }
        }} />
      <button onClick={close} aria-label="Close command bar">Esc</button>
    </div>
    <div role="listbox" id="destinations" aria-label="Results" data-text={text ? '' : undefined}>
      {matches.map((entry, i) => <div key={i} id={'destination-' + i} role="option" aria-selected={i === active} aria-describedby={i === active && text ? 'destination-text' : undefined}
        onMouseMove={() => setIndex(i)} onMouseDown={(e) => e.preventDefault()} onClick={() => { setIndex(i); choose(entry); }}>
        <strong>{entry.label}</strong><span>{entry.detail}</span>
      </div>)}
    </div>
    {!matches.length && <p role="status">No matches. Try one word, such as “steel” or “save”.</p>}
    {text && <div className="command-text" id="destination-text">{text.map((line, i) => <p key={i}><Amounts text={line} /></p>)}</div>}
    <footer>↑ ↓ Move　 Enter Choose　 Esc Close</footer>
  </dialog>;
}
