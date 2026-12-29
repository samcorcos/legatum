import { useMemo, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { closeDismissibleOverlay, OVERLAY_DISMISS_ORDER } from '../gameplayKeys';
import { isReadOnlyObserver, useGame, type State } from '../store';
import { useAdvisor } from './advisorModel';
import { actions, type MenuAction } from './commandActions';
import { asksWhatIs, destinations, mustPick, searchDestinations, type Destination, type MenuPage } from './commandDestinations';
import { Amounts } from './Amounts';
import { AskRing } from './ask/AskRing';
import { useSettingRows } from './commandSettings';
import { topics } from './commandTopics';
import { useModalDialog } from './useModalDialog';
import { askClaude, canAskClaude, choiceNow, keep, MAX_QUESTION, unnamed, useAskClaude, type Said } from './ask/askClaude';
import { ASK_EVENT, chatOf, NO_CHAT, show, useAsk, useChat, type Chat } from './ask/askState';
import { isQuestion, matchQuestions, QUESTIONS, suggested, type Answer, type AskContext } from './ask/questions';
import './commandBar.css';

const blockers = 'dialog[open]:not([data-dismissible]):not(.command-bar), [data-game-overlay]:not([data-dismissible]):not(.menu):not(.command-bar), .moment-card, .era-takeover, [role="alertdialog"]';

export function useCommandBar(openMenu: (page: MenuPage | 'none') => void) {
  const [seat, setSeat] = useState<string | null>(null);
  // The question a link asked for the player, if one opened the bar.
  const [ask, setAsk] = useState<string | null>(null);
  // The game, turn and Ready belong to it: a bar left open over a new turn closes, or its Enter would answer the wrong one.
  const available = useGame((s) => !s.busy && !s.place && !!s.views?.[s.seat] && !s.views[s.seat]?.finished && !isReadOnlyObserver(s) ? [chatOf(s), s.views[s.seat]!.turn, !!s.ready[s.seat]].join() : null);
  const close = () => setSeat(null);
  const openOn = (id: unknown) => {
    if (available === null || document.querySelector(blockers)) return;
    openMenu('none');
    setSeat(available);
    setAsk(QUESTIONS.find((q) => q.id === id)?.id ?? null);
    useAdvisor.getState().markSeen('commandBar');
  };
  const open = () => openOn(null);
  useEffect(() => {
    const link = (e: Event) => openOn((e as CustomEvent).detail);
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
    window.addEventListener(ASK_EVENT, link);
    return () => { window.removeEventListener('keydown', key, true); window.removeEventListener(ASK_EVENT, link); };
  }, [available, seat]);
  return { open: available !== null ? open : null, visible: seat !== null && seat === available, close, ask };
}

const turnOf = (s: State) => `${chatOf(s)}/${s.views?.[s.seat]?.turn}`;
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

/** What each row is, wherever it moves to in the list. A switch keeps its name when it is turned; rows that read the same are numbered. */
function idsOf(rows: Destination[]): string[] {
  const ids = rows.map((r) => r.id ?? (r.stays && r.name ? r.name : r.label + '\n' + r.detail));
  const count = new Map<string, number>(), seen = new Map<string, number>();
  for (const id of ids) count.set(id, (count.get(id) ?? 0) + 1);
  return ids.map((id) => {
    const of = count.get(id)!, nth = (seen.get(id) ?? 0) + 1;
    seen.set(id, nth);
    return of === 1 ? id : `${id}\n${nth}/${of}`;
  });
}

/** `places`: the desktop's screens, settings and names. Without it (a phone) the bar only answers questions. */
export function CommandBar({ close, places, ask = null }: { close(): void; ask?: string | null; places?: { menu(page: MenuPage): void; sidebar(page: 'turn' | 'race'): void; actions?: readonly MenuAction[] } }) {
  const input = useRef<HTMLInputElement>(null);
  const { dialogProps } = useModalDialog({ onClose: close, initialFocus: places ? input : undefined, restoreFocus: true, backdrop: 'pointerdown', trapKeys: true });
  const [query, setQuery] = useState('');
  // The row the player moved to. Rows come and go under it (the Guide arrives, another tab turns Claude off), and Enter must not take another.
  const [picked, setPicked] = useState<string | null>(null);
  // The player's choice about Claude, and whether it could answer, when the words were begun. If either changes before the field is
  // empty again, Enter takes no row unpicked, and an answer given here stays here, as for words begun while Claude was off.
  const [draft, setDraft] = useState<{ allowed: boolean | null; changes: number; can: boolean }>({ allowed: null, changes: 0, can: false });
  // The bar opens on its list; a chat left earlier in this game is one row away.
  const [talking, setTalking] = useState(false);
  // A question waiting for the player's yes to Claude, with the game, the turn and the choice it was asked under.
  const [consent, setConsent] = useState<{ text: string; at: string; changes: number } | null>(null);
  const claude = useAskClaude();
  const state = useGame();
  const chat = useChat((c) => c.of === chatOf(state) ? c : NO_CHAT);
  const { past, asked, typed: typedAsk, kept } = talking ? chat : NO_CHAT;
  const context = useAskContext();
  const menu = places?.menu, sidebar = places?.sidebar;
  const rows = useMemo(() => menu && sidebar ? destinations(state, menu, sidebar) : [], [state, menu, sidebar]);
  const settings = useSettingRows(() => menu?.('settings'));
  // After the places, so Enter in a bar just opened never ends the turn. Read from the card on the screen, so after it is drawn.
  const [doing, setDoing] = useState<Destination[]>([]);
  useLayoutEffect(() => { if (places) setDoing(actions(useGame.getState(), places.actions ?? [])); },
    [state.views?.[state.seat], state.selection, state.orders[state.seat], places?.actions?.map((a) => a.label).join()]);
  // The Guide's text is a large file of its own: it arrives while the player types.
  const [guide, setGuide] = useState<Destination[] | null>(null);
  useEffect(() => {
    if (!places) return;
    let shown = true;
    import('./guideIndex').then((m) => { if (shown) setGuide(m.guideTopics()); }, () => {});
    return () => { shown = false; };
  }, [!places]);
  // The switches' rows are new on each draw, but change only when a label does: moving the highlight searches nothing again.
  const switches = settings.map((r) => r.label).join();
  const all = useMemo(() => [
    ...rows.map((r) => r.detail === 'Guide' ? { ...guide?.find((g) => g.detail === 'Guide' && g.label === r.label), ...r } : r),
    ...doing, ...(guide ?? []).filter((g) => g.detail !== 'Guide'), ...settings], [rows, doing, guide, switches]);
  /** The thing a question asks about by name, in its card's own words. A phone, which has no places, still explains it. */
  const things = useMemo(() => (places ? all : topics(state)).filter((r) => r.topic), [all, state.views?.[state.seat], !places]);
  const cardOf = (words: string) => searchDestinations(things, words).find((r) => asksWhatIs(words, r));
  const questions = (ids: string[]): Destination[] => ids.flatMap((id) => QUESTIONS.filter((q) => q.id === id)).map((q) => ({
    label: q.ask(context!), detail: 'Ask', aliases: '', stays: true, go: () => {
      // The city's own panel holds the forecast this answer reads.
      if (q.id === 'production' && context!.city && !context!.production) state.select({ kind: 'city', id: context!.city.id }, true);
      next({ asked: q.id });
    },
  }));
  /** The question on show with its answer, once it has one. */
  const said = (): Said[] => {
    const text = answer?.text.join(' '), of = typedAsk?.text.trim() ?? question?.ask(context!);
    const told = reply || !question ? undefined : question.answer(unnamed(context!)).text.join(' ');
    return [...past, ...(text && of ? [{ question: of, answer: text, told, claude: !!reply, kept }] : [])];
  };
  /** The next question of the chat, or the first of a new one. */
  const next = (change: Partial<Chat>) => {
    const now = choiceNow(), off = now.allowed === false || now.withdrawals !== claude.withdrawals, past = talking ? said() : [];
    const chat: Chat = { ...NO_CHAT, of: chatOf(state), past: off ? keep(past) : past, kept: off || !!query && (draft.allowed === false || draft.changes !== now.changes), ...change };
    useChat.setState(chat);
    setTalking(true); setConsent(null); setPicked(null); setQuery('');
    return chat;
  };
  /** Back to the list. The chat is kept; a reply still on its way joins it. */
  const leave = () => { setTalking(false); setConsent(null); setPicked(null); };
  /** The game may have changed since the row was drawn: still the same one, still this turn, and Claude may answer in it. */
  const current = (at: string) => { const s = useGame.getState(); return canAskClaude(s) && turnOf(s) === at; };
  const send = async (text: string) => {
    if (!current(turnOf(state))) return leave();
    const typed = { text }, { past, of } = next({ typed, kept: false });
    const reply = await askClaude(text, context!, past);
    // Another question, game or player has taken its place.
    if (useChat.getState().typed !== typed || chatOf(useGame.getState()) !== of) return;
    useChat.setState((c) => ({ typed: reply && 'trouble' in reply ? { text, reply: null, trouble: reply.trouble } : { text, reply }, kept: c.kept || !reply }));
  };
  const row = (label: string, detail: string, go: () => void): Destination => ({ label, detail, aliases: '', stays: true, go });
  const reply = typedAsk?.reply;
  // Not Claude's to answer, or it couldn't: the card of the thing asked about, else the written answer closest to the words.
  const card = context && reply === null ? cardOf(typedAsk!.text) : undefined;
  const question = card ? undefined : context && QUESTIONS.find((q) => q.id === (reply === null ? matchQuestions(typedAsk!.text)[0] : asked));
  const answer: Answer | undefined = reply?.answer
    ? { text: [reply.answer], show: QUESTIONS.find((q) => q.id === reply.show)?.answer(context!).show, next: reply.next } : card ? { text: card.text!, show: { label: 'Show me', go: card.go }, next: [] } : question?.answer(context!);
  const found = useMemo(() => places ? searchDestinations(all, query) : query.trim() ? [cardOf(query)].flatMap((r) => r ?? []) : [], [all, things, query, !places]);
  // A Guide paragraph that only mentions the words comes after everything named by them.
  // Asked in a question, a thing is explained here, and the chat can go on from it. By its name alone it is a place to go.
  const named = found.filter((r) => !r.mention).map((r) => r.topic && r.text && (!places || isQuestion(query)) && asksWhatIs(query, r)
    ? { ...r, stays: true, go: () => { next({ typed: { text: query, reply: null } }); } } : r), mentions = found.filter((r) => r.mention);
  const typed = context && query.trim() ? questions(matchQuestions(query)) : [];
  // A phone's forecast lives on the city page, over the tray: open it, as an advisor step that needs it does.
  const waiting = asked === 'production' && !places && !context?.production;
  useEffect(() => {
    if (!waiting) return;
    const open = () => document.querySelector('.m-city-host')?.dispatchEvent(new Event('advisor-expand'));
    const again = window.setInterval(open, 50), stop = window.setTimeout(() => clearInterval(again), 2000);
    return () => { clearInterval(again); clearTimeout(stop); };
  }, [waiting]);
  /** Claude can follow on from what is on show, so typing leaves it there. */
  const canFollow = claude.allowed !== false && canAskClaude(state);
  const chatting = talking && !!(asked || typedAsk), waits = !!typedAsk && reply === undefined;
  const toClaude = context && query.trim() && canFollow && (chatting || isQuestion(query) || !named.length)
    // Its own row after each change of choice, so one picked before is picked no more.
    ? [{ ...row(`Ask “${query.trim()}”`, 'Claude', () => {
      const now = choiceNow();
      if (now.allowed === false) return void next({ typed: { text: query, reply: null } });
      if (claude.allowed) return void send(query);
      setQuery(''); setPicked(null); setConsent({ text: query, at: turnOf(state), changes: now.changes });
    }), id: `claude ${claude.changes}` }] : [];
  const unanswered = query.trim() ? !found.length && !typed.length && !toClaude.length : !!typedAsk && !waits && !answer;
  const stale = !!consent && (!current(consent.at) || consent.changes !== claude.changes);
  useEffect(() => { if (stale) leave(); }, [stale]);
  const matches: Destination[] = consent ? [
    row('Yes, turn on and ask', '', () => {
      if (choiceNow().changes !== consent.changes || !current(consent.at)) return leave();
      claude.allow(true); void send(consent.text);
    }),
    row('No, keep questions here', '', () => {
      claude.allow(false);
      next({ typed: { text: consent.text, reply: null } });
    })]
    : waits ? []
    : answer && !query.trim() ? [
    ...(answer.show ? [{ label: answer.show.label, detail: '', aliases: '', go: () => show(answer.show!) }] : []), ...questions(answer.next)]
    : !context ? found
    : !query.trim() || unanswered ? [...(!chatting && !unanswered && (chat.asked || chat.typed) ? [row('Back to your chat', '', () => { setTalking(true); setPicked(null); })] : []), ...questions(suggested(context)), ...(unanswered ? [] : found)]
    // A named thing asked for by name comes first; Claude comes before a Guide paragraph that only mentions the words.
    : chatting || isQuestion(query) && !asksWhatIs(query, named[0]) ? [...toClaude, ...typed, ...named, ...mentions] : [...named, ...toClaude, ...typed, ...mentions];
  // Without the Guide, a word it explains looks unknown: that is no reason to send it.
  const unsure = !!places && !guide && !isQuestion(query) && matches[0] === toClaude[0];
  // Questions offered in place of an answer are not one, and a yes must be meant: Enter takes one only once it is picked.
  const mustChoose = unanswered || !!consent || !!query && (draft.changes !== claude.changes || draft.can !== canAskClaude(state)) || unsure || mustPick(query, matches);
  const ids = idsOf(matches);
  const active = picked !== null ? ids.indexOf(picked) : mustChoose ? -1 : Math.min(0, matches.length - 1);
  const pick = (at: number) => setPicked(ids[at] ?? null);
  const text = matches[active]?.text;
  useLayoutEffect(() => {
    document.getElementById('destination-' + active)?.scrollIntoView?.({ block: 'nearest' });
  }, [active, query, asked, typedAsk, consent]);
  useLayoutEffect(() => { if (ask) next({ past: [], asked: ask }); }, []);
  // The newest question at the top of what shows, with its answer under it.
  const talk = useRef<HTMLDivElement>(null), newest = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (talk.current && newest.current) talk.current.scrollTop = past.length ? newest.current.offsetTop - talk.current.offsetTop - 14 : 0;
  }, [past.length, asked, typedAsk, consent]);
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
        placeholder={chatting && canFollow ? 'Ask a follow-up' : places ? 'Ask a question, or find or do anything' : 'Ask a question'} value={query} autoComplete="off" spellCheck={false}
        maxLength={MAX_QUESTION} onChange={(e) => {
          const { allowed, changes } = choiceNow(), can = canAskClaude(state);
          if (!query) setDraft({ allowed, changes, can });
          setQuery(e.target.value); setPicked(null);
          if (consent || allowed === false || !can) leave();
        }}
        onKeyDown={(e) => {
          if (e.nativeEvent.isComposing) return;
          if (e.key === 'Enter') { e.preventDefault(); if (!e.repeat) choose(matches[active]); }
          if (e.key === 'Backspace' && !query && (chatting || consent)) leave();
          if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
            e.preventDefault();
            if (matches.length) pick((Math.max(active, e.key === 'ArrowDown' ? -1 : 0) + (e.key === 'ArrowDown' ? 1 : -1) + matches.length) % matches.length);
          }
        }} />
      <button onClick={close} aria-label="Close command bar">{places ? 'Esc' : 'Close'}</button>
    </div>
    <div className="command-answer" role="status" ref={talk}>
      {!consent && past.length > 0 && <div className="command-past" aria-live="off">{past.map((p, i) => <div key={i}>
        <h3 className="command-typed">{p.question}</h3><p><Amounts text={p.answer} /></p>{p.claude && BY_CLAUDE}</div>)}</div>}
      {consent ? <><h3 className="command-typed">{consent.text.trim()}</h3>
        <p>Send this and future typed questions to Claude, an AI made by Anthropic, in solo and online games? They include the chat so far and facts from your game, such as city names, units and Gold.</p>
        <p>Leave out private details. You can change this in Settings.</p></>
        : (chatting || unanswered) && <div ref={newest}>
          {typedAsk && <h3 className="command-typed">{typedAsk.text.trim()}</h3>}
          {waits && <p>Thinking…</p>}
          {typedAsk?.trouble && <p>{typedAsk.trouble}</p>}
          {answer && <>{question && !reply && plain(question.ask(context!)) !== plain(typedAsk?.text) && <h3>{question.ask(context!)}</h3>}{answer.text.map((t) => <p key={t}><Amounts text={t} /></p>)}
            {reply && BY_CLAUDE}</>}
          {(unanswered || typedAsk && !waits && !answer) && <p>I don’t know that one yet. You can ask me these.</p>}
        </div>}
    </div>
    <div role="listbox" id="destinations" aria-label="Results" data-text={text ? '' : undefined}>
      {matches.map((entry, i) => <div key={ids[i]} id={'destination-' + i} role="option" aria-selected={i === active} aria-describedby={i === active && text ? 'destination-text' : undefined}
        onMouseMove={() => pick(i)} onMouseDown={(e) => e.preventDefault()} onClick={() => { pick(i); choose(entry); }}>
        <strong>{entry.label}</strong><span>{entry.detail}</span>
      </div>)}
    </div>
    {text && <div className="command-text" id="destination-text">{text.map((line, i) => <p key={i}><Amounts text={line} /></p>)}</div>}
    {places && <footer>↑ ↓ Move　 Enter Choose　 {chatting || consent ? 'Backspace Back　 ' : ''}Esc Close</footer>}
  </dialog>;
}

const BY_CLAUDE = <p className="command-by">Answered by Claude. It can be wrong.</p>;

/** The phone's way in: no screens or settings, only questions. */
export function AskBar() {
  const bar = useCommandBar(noMenu);
  return <>{bar.visible && <CommandBar close={bar.close} ask={bar.ask} />}<AskRing /></>;
}
const noMenu = () => {};
/** The question as typed is already the heading, so its written twin is not repeated. */
const plain = (t = '') => t.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, ' ').trim();
