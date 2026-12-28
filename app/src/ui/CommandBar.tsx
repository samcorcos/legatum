import { useMemo, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { closeDismissibleOverlay, OVERLAY_DISMISS_ORDER } from '../gameplayKeys';
import { isReadOnlyObserver, useGame } from '../store';
import { useAdvisor } from './advisorModel';
import { destinations, searchDestinations, type Destination, type MenuPage } from './commandDestinations';
import { Amounts } from './Amounts';
import { AskRing } from './ask/AskRing';
import { useSettingRows } from './commandSettings';
import { useModalDialog } from './useModalDialog';
import { askClaude, canAskClaude, MAX_QUESTION, useAskClaude, type Reply } from './ask/askClaude';
import { ASK_EVENT, show, useAsk } from './ask/askState';
import { isQuestion, matchQuestions, QUESTIONS, suggested, type Answer, type AskContext } from './ask/questions';
import type { PlayerView } from '../types';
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
export function CommandBar({ close, places }: { close(): void; places?: { menu(page: MenuPage): void; sidebar(page: 'turn' | 'race'): void } }) {
  const input = useRef<HTMLInputElement>(null);
  const { dialogProps } = useModalDialog({ onClose: close, initialFocus: places ? input : undefined, restoreFocus: true, backdrop: 'pointerdown', trapKeys: true });
  const [query, setQuery] = useState('');
  const [index, setIndex] = useState(0);
  const [asked, setAsked] = useState<string | null>(null);
  // A question typed for Claude: waiting for the player's yes (`consent`: the view it was asked in), for the reply, or answered (null: it couldn't be).
  const [typedAsk, setTypedAsk] = useState<{ text: string; reply?: Reply | null; consent?: PlayerView } | null>(null);
  const latest = useRef(0);
  const claude = useAskClaude();
  const state = useGame();
  const context = useAskContext();
  const menu = places?.menu, sidebar = places?.sidebar;
  const rows = useMemo(() => menu && sidebar ? destinations(state, menu, sidebar) : [], [state, menu, sidebar]);
  const settings = useSettingRows(() => menu?.('settings'));
  const questions = (ids: string[]): Destination[] => ids.flatMap((id) => QUESTIONS.filter((q) => q.id === id)).map((q) => ({
    label: q.ask(context!), detail: 'Ask', aliases: '', stays: true, go: () => {
      // The city's own panel holds the forecast this answer reads.
      if (q.id === 'production' && context!.city && !context!.production) state.select({ kind: 'city', id: context!.city.id }, true);
      restart(q.id); setQuery('');
    },
  }));
  /** Leaves what is on show; a reply still on its way is then dropped. */
  const restart = (id: string | null = null) => { latest.current++; setAsked(id); setTypedAsk(null); setIndex(0); };
  /** The game may have changed since the row was drawn: still one played alone, and still this view. */
  const current = (view: PlayerView) => { const s = useGame.getState(); return canAskClaude(s) && s.views?.[s.seat] === view; };
  const send = async (text: string) => {
    if (!current(context!.view)) return restart();
    restart(); setQuery(''); setTypedAsk({ text });
    const id = latest.current, { seat, views } = useGame.getState();
    const reply = await askClaude(text, context!);
    const now = useGame.getState();
    if (id === latest.current) setTypedAsk({ text, reply: now.seat === seat && now.views?.[seat] === views?.[seat] ? reply : null });
  };
  const row = (label: string, detail: string, go: () => void): Destination => ({ label, detail, aliases: '', stays: true, go });
  const reply = typedAsk?.reply;
  // Claude couldn't answer: the written answer closest to the words, if there is one.
  const question = context && QUESTIONS.find((q) => q.id === (reply === null ? matchQuestions(typedAsk!.text)[0] : asked));
  const answer: Answer | undefined = reply?.answer
    ? { text: [reply.answer], show: QUESTIONS.find((q) => q.id === reply.show)?.answer(context!).show, next: reply.next } : question?.answer(context!);
  const found = searchDestinations(places ? [...rows, ...settings] : [], query);
  const typed = context && query.trim() ? questions(matchQuestions(query)) : [];
  // A phone's forecast lives on the city page, over the tray: open it, as an advisor step that needs it does.
  const waiting = asked === 'production' && !places && !context?.production;
  useEffect(() => {
    if (!waiting) return;
    const open = () => document.querySelector('.m-city-host')?.dispatchEvent(new Event('advisor-expand'));
    const again = window.setInterval(open, 50), stop = window.setTimeout(() => clearInterval(again), 2000);
    return () => { clearInterval(again); clearTimeout(stop); };
  }, [waiting]);
  const toClaude = context && query.trim() && claude.allowed !== false && canAskClaude(state) && (isQuestion(query) || !found.length)
    ? [row(`Ask “${query.trim()}”`, 'Claude', () => {
      if (claude.allowed) return void send(query);
      restart(); setQuery(''); setTypedAsk({ text: query, consent: context.view });
    })] : [];
  const unanswered = typedAsk ? reply !== undefined && !answer : !!query.trim() && !found.length && !typed.length && !toClaude.length;
  const stale = !!typedAsk?.consent && (typedAsk.consent !== context?.view || !canAskClaude(state));
  useEffect(() => { if (stale) restart(); }, [stale]);
  const matches: Destination[] = typedAsk?.consent ? [
    row('Yes, turn on and ask', '', () => {
      if (!current(typedAsk.consent!)) return restart();
      claude.allow(true); void send(typedAsk.text);
    }),
    row('No, keep questions here', '', () => { claude.allow(false); setTypedAsk({ text: typedAsk.text, reply: null }); setIndex(0); })]
    : typedAsk && reply === undefined ? []
    : answer ? [
    ...(answer.show ? [{ label: answer.show.label, detail: '', aliases: '', go: () => show(answer.show!) }] : []), ...questions(answer.next)]
    : !context ? found
    : !query.trim() || unanswered ? [...questions(suggested(context)), ...(unanswered ? [] : found)]
    : isQuestion(query) ? [...toClaude, ...typed, ...found] : [...found, ...toClaude, ...typed];
  // Questions offered in place of an answer are not one, and a yes must be meant: Enter takes one only once it is picked.
  const unpicked = unanswered || typedAsk?.consent ? 1 : 0;
  const active = Math.min(index - unpicked, matches.length - 1);
  useLayoutEffect(() => {
    document.getElementById('destination-' + active)?.scrollIntoView?.({ block: 'nearest' });
  }, [active, query, asked, typedAsk]);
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
      <input ref={input} role="combobox" aria-label={places ? 'Ask a question, or find a screen, place or setting' : 'Ask a question'} aria-controls="destinations" aria-expanded="true"
        aria-autocomplete="list" aria-activedescendant={active >= 0 ? 'destination-' + active : undefined}
        placeholder={places ? 'Ask a question, or find a city, unit or screen' : 'Ask a question'} value={query} autoComplete="off" spellCheck={false}
        maxLength={MAX_QUESTION} onChange={(e) => { setQuery(e.target.value); restart(); }}
        onKeyDown={(e) => {
          if (e.nativeEvent.isComposing) return;
          if (e.key === 'Enter') { e.preventDefault(); if (!e.repeat) choose(matches[active]); }
          if (e.key === 'Backspace' && !query && (asked || typedAsk)) restart();
          if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
            e.preventDefault();
            if (matches.length) setIndex((Math.max(active, e.key === 'ArrowDown' ? -1 : 0) + (e.key === 'ArrowDown' ? 1 : -1) + matches.length) % matches.length + unpicked);
          }
        }} />
      <button onClick={close} aria-label="Close command bar">{places ? 'Esc' : 'Close'}</button>
    </div>
    <div className="command-answer" role="status">
      {typedAsk && <h3 className="command-typed">{typedAsk.text.trim()}</h3>}
      {typedAsk?.consent && <><p>Send this and future typed questions to Claude, an AI made by Anthropic? They include facts from your game, such as city names, units and Gold.</p>
        <p>Leave out private details. You can change this in Settings.</p></>}
      {typedAsk && !typedAsk.consent && reply === undefined && <p>Thinking…</p>}
      {reply === null && claude.allowed && <p>Claude can’t answer right now.</p>}
      {answer && <>{question && !reply && <h3>{question.ask(context!)}</h3>}{answer.text.map((t) => <p key={t}><Amounts text={t} /></p>)}
        {reply && <p className="command-by">Answered by Claude. It can be wrong.</p>}</>}
      {unanswered && <p>I don’t know that one yet. You can ask me these.</p>}
    </div>
    <div role="listbox" id="destinations" aria-label="Results">
      {matches.map((entry, i) => <div key={i} id={'destination-' + i} role="option" aria-selected={i === active}
        onMouseDown={(e) => e.preventDefault()} onClick={() => { setIndex(i + unpicked); choose(entry); }}>
        <strong>{entry.label}</strong><span>{entry.detail}</span>
      </div>)}
    </div>
    {places && <footer>↑ ↓ Move　 Enter Choose　 {answer || typedAsk ? 'Backspace Back　 ' : ''}Esc Close</footer>}
  </dialog>;
}

/** The phone's way in: no screens or settings, only questions. */
export function AskBar() {
  const bar = useCommandBar(noMenu);
  return <>{bar.visible && <CommandBar close={bar.close} />}<AskRing /></>;
}
const noMenu = () => {};
