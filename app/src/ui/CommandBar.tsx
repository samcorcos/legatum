import { useMemo, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { closeDismissibleOverlay, OVERLAY_DISMISS_ORDER } from '../gameplayKeys';
import { isReadOnlyObserver, useGame } from '../store';
import { useAdvisor } from './advisorModel';
import { actions, type MenuAction } from './commandActions';
import { asksWhatIs, destinations, searchDestinations, type Destination, type MenuPage } from './commandDestinations';
import { Amounts } from './Amounts';
import { AskRing } from './ask/AskRing';
import { useSettingRows } from './commandSettings';
import { useModalDialog } from './useModalDialog';
import { ASK_EVENT, show, useAsk } from './ask/askState';
import { isQuestion, matchQuestions, QUESTIONS, suggested, type AskContext } from './ask/questions';
import './commandBar.css';

const blockers = 'dialog[open]:not([data-dismissible]):not(.command-bar), [data-game-overlay]:not([data-dismissible]):not(.menu):not(.command-bar), .moment-card, .era-takeover, .campaign-launch, .campaign-dispatch, [role="alertdialog"]';

export function useCommandBar(openMenu: (page: MenuPage | 'none') => void) {
  const [seat, setSeat] = useState<string | null>(null);
  // The turn and Ready belong to it: a bar left open over a new turn closes, or its Enter would answer the wrong one.
  const available = useGame((s) => !s.busy && !s.place && !!s.views?.[s.seat] && !s.views[s.seat]?.finished && !isReadOnlyObserver(s) ? [s.seat, s.views[s.seat]!.turn, !!s.ready[s.seat]].join() : null);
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
    window.addEventListener(ASK_EVENT, open);
    return () => { window.removeEventListener('keydown', key, true); window.removeEventListener(ASK_EVENT, open); };
  }, [available, seat]);
  return { open: available !== null ? open : null, visible: seat !== null && seat === available, close };
}

/** The seat's own view, as the questions read it. */
function useAskContext(): AskContext | null {
  const view = useGame((s) => s.views?.[s.seat]);
  const orders = useGame((s) => s.orders[s.seat]), errors = useGame((s) => s.errors[s.seat]);
  const selected = useGame((s) => s.selection?.kind === 'city' ? s.selection.id : null);
  const production = useAsk((s) => s.production);
  const local = useGame();
  if (!view) return null;
  const own = view.cities.filter((c) => c.owner === view.me && c.detail);
  const city = own.find((c) => c.id === selected) ?? own.find((c) => c.is_capital) ?? own[0];
  return { view, orders: orders ?? [], errors: errors ?? [], city, production: production?.cityId === city?.id ? production : null,
    local, ready: local.ready[local.seat] };
}

/** `places`: the desktop's screens, settings and names. Without it (a phone) the bar only answers questions. */
export function CommandBar({ close, places }: { close(): void; places?: { menu(page: MenuPage): void; sidebar(page: 'turn' | 'race'): void; actions?: readonly MenuAction[] } }) {
  const input = useRef<HTMLInputElement>(null);
  const { dialogProps } = useModalDialog({ onClose: close, initialFocus: places ? input : undefined, restoreFocus: true, backdrop: 'pointerdown', trapKeys: true });
  const [query, setQuery] = useState('');
  const [index, setIndex] = useState(0);
  const [asked, setAsked] = useState<string | null>(null);
  const state = useGame();
  const context = useAskContext();
  const menu = places?.menu, sidebar = places?.sidebar;
  const rows = useMemo(() => menu && sidebar ? destinations(state, menu, sidebar) : [], [state, menu, sidebar]);
  const settings = useSettingRows(() => menu?.('settings'));
  // After the places, so Enter in a bar just opened never ends the turn. Read from the card on the screen, so after it is drawn.
  const [doing, setDoing] = useState<Destination[]>([]);
  useLayoutEffect(() => { if (places) setDoing(actions(useGame.getState(), places.actions ?? [])); },
    [state.views?.[state.seat], state.selection, state.orders[state.seat], places?.actions?.map((a) => a.label).join()]);
  // The Guide's text is a large file of its own: it arrives while the player types.
  const [guide, setGuide] = useState<Destination[]>([]);
  useEffect(() => {
    if (!places) return;
    let shown = true;
    import('./guideIndex').then((m) => { if (shown) setGuide(m.guideTopics()); }, () => {});
    return () => { shown = false; };
  }, [!places]);
  // The switches' rows are new on each draw, but change only when a label does: moving the highlight searches nothing again.
  const switches = settings.map((r) => r.label).join();
  const all = useMemo(() => [
    ...rows.map((r) => r.detail === 'Guide' ? { ...guide.find((g) => g.detail === 'Guide' && g.label === r.label), ...r } : r),
    ...doing, ...guide.filter((g) => g.detail !== 'Guide'), ...settings], [rows, doing, guide, switches]);
  const questions = (ids: string[]): Destination[] => ids.flatMap((id) => QUESTIONS.filter((q) => q.id === id)).map((q) => ({
    label: q.ask(context!), detail: 'Ask', aliases: '', stays: true, go: () => {
      // The city's own panel holds the forecast this answer reads.
      if (q.id === 'production' && context!.city && !context!.production) state.select({ kind: 'city', id: context!.city.id }, true);
      setAsked(q.id); setQuery(''); setIndex(0);
    },
  }));
  const question = context && QUESTIONS.find((q) => q.id === asked);
  const answer = question?.answer(context!);
  const found = useMemo(() => searchDestinations(places ? all : [], query), [all, query, !places]);
  // A Guide paragraph that only mentions the words comes after everything named by them.
  const named = found.filter((r) => !r.mention), mentions = found.filter((r) => r.mention);
  const typed = context && query.trim() ? questions(matchQuestions(query)) : [];
  const unanswered = !!query.trim() && !found.length && !typed.length;
  // A phone's forecast lives on the city page, over the tray: open it, as an advisor step that needs it does.
  const waiting = asked === 'production' && !places && !context?.production;
  useEffect(() => {
    if (!waiting) return;
    const open = () => document.querySelector('.m-city-host')?.dispatchEvent(new Event('advisor-expand'));
    const again = window.setInterval(open, 50), stop = window.setTimeout(() => clearInterval(again), 2000);
    return () => { clearInterval(again); clearTimeout(stop); };
  }, [waiting]);
  const matches: Destination[] = answer ? [
    ...(answer.show ? [{ label: answer.show.label, detail: '', aliases: '', go: () => show(answer.show!) }] : []), ...questions(answer.next)]
    : !context ? found
    : !query.trim() || unanswered ? [...questions(suggested(context)), ...(unanswered ? [] : found)]
    : isQuestion(query) && !asksWhatIs(query, named[0]) ? [...typed, ...named, ...mentions] : [...named, ...typed, ...mentions];
  // Questions offered in place of an answer are not one, and "how do I disband?" is not an order: Enter takes one only once it is picked.
  const unpicked = unanswered || (isQuestion(query) && matches[0]?.order) ? 1 : 0;
  const active = Math.min(index - unpicked, matches.length - 1);
  const text = matches[active]?.text;
  useLayoutEffect(() => {
    document.getElementById('destination-' + active)?.scrollIntoView?.({ block: 'nearest' });
  }, [active, query, asked]);
  const choose = (entry?: Destination) => {
    if (!entry || document.querySelector(blockers)) return;
    if (entry.stays) return entry.go();
    close();
    // An answer about the open city points into its panel, so nothing over the map is in its way either.
    for (const overlay of OVERLAY_DISMISS_ORDER) closeDismissibleOverlay(overlay);
    entry.go();
  };
  return <dialog {...dialogProps} className="command-bar" aria-label="Command bar" data-game-overlay>
    <div className="command-search">
      <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
        <circle cx="10" cy="10" r="7" /><path d="m15 15 6 6" />
      </svg>
      <input ref={input} role="combobox" aria-label={places ? 'Ask a question, or find anything in the game' : 'Ask a question'} aria-controls="destinations" aria-expanded="true"
        aria-autocomplete="list" aria-activedescendant={active >= 0 ? 'destination-' + active : undefined}
        placeholder={places ? 'Ask a question, or find or do anything' : 'Ask a question'} value={query} autoComplete="off" spellCheck={false}
        onChange={(e) => { setQuery(e.target.value); setAsked(null); setIndex(0); }}
        onKeyDown={(e) => {
          if (e.nativeEvent.isComposing) return;
          if (e.key === 'Enter') { e.preventDefault(); if (!e.repeat) choose(matches[active]); }
          if (e.key === 'Backspace' && !query && asked) { setAsked(null); setIndex(0); }
          if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
            e.preventDefault();
            if (matches.length) setIndex((Math.max(active, e.key === 'ArrowDown' ? -1 : 0) + (e.key === 'ArrowDown' ? 1 : -1) + matches.length) % matches.length + unpicked);
          }
        }} />
      <button onClick={close} aria-label="Close command bar">{places ? 'Esc' : 'Close'}</button>
    </div>
    <div className="command-answer" role="status">
      {answer && question && <><h3>{question.ask(context!)}</h3>{answer.text.map((t) => <p key={t}><Amounts text={t} /></p>)}</>}
      {unanswered && <p>I don’t know that one yet. You can ask me these.</p>}
    </div>
    <div role="listbox" id="destinations" aria-label="Results" data-text={text ? '' : undefined}>
      {matches.map((entry, i) => <div key={i} id={'destination-' + i} role="option" aria-selected={i === active} aria-describedby={i === active && text ? 'destination-text' : undefined}
        onMouseMove={() => setIndex(i + unpicked)} onMouseDown={(e) => e.preventDefault()} onClick={() => { setIndex(i + unpicked); choose(entry); }}>
        <strong>{entry.label}</strong><span>{entry.detail}</span>
      </div>)}
    </div>
    {text && <div className="command-text" id="destination-text">{text.map((line, i) => <p key={i}><Amounts text={line} /></p>)}</div>}
    {places && <footer>↑ ↓ Move　 Enter Choose　 {answer ? 'Backspace Back　 ' : ''}Esc Close</footer>}
  </dialog>;
}

/** The phone's way in: no screens or settings, only questions. */
export function AskBar() {
  const bar = useCommandBar(noMenu);
  return <>{bar.visible && <CommandBar close={bar.close} />}<AskRing /></>;
}
const noMenu = () => {};
