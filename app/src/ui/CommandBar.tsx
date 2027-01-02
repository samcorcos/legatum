import { useMemo, useEffect, useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from 'react';
import { createPortal } from 'react-dom';
import { missionsLaid } from '../missions/model';
import { closeDismissibleOverlay, OVERLAY_DISMISS_ORDER } from '../gameplayKeys';
import { noteAsked } from '../platform/askedQuestions';
import { uploadsGames } from '../platform/gameUpload';
import { hostedGameId } from '../net/hosting';
import { gameId } from '../sendFeedback';
import { isReadOnlyObserver, useGame } from '../store';
import { useAdvisor, type Suggestion } from './advisorModel';
import { actions, type MenuAction } from './commandActions';
import { asksWhatIs, destinations, mustPick, searchDestinations, type Destination, type MenuPage } from './commandDestinations';
import { AdvisorFace, AdvisorTail } from './AdvisorFigure';
import { readScreen, stageLayout, useStage } from './advisorStage';
import { targetElement } from './Advisor';
import { Amounts } from './Amounts';
import { Kbd } from './bits';
import { framing } from './ask/advice';
import { useSettingRows } from './commandSettings';
import { useModalDialog } from './useModalDialog';
import { askClaude, canAskClaude, choiceNow, keep, MAX_QUESTION, unnamed, UNSAVED, useAskClaude, withoutNames, type Said } from './ask/askClaude';
import { conversationClosed, useIntroducing } from './empireIntro';
import { ASK_EVENT, chatOf, NO_CHAT, show, turnOf, useAsk, useChat, type AskRequest, type Chat } from './ask/askState';
import { isQuestion, matchQuestions, QUESTIONS, suggested, type Answer, type AskContext } from './ask/questions';
import { useEmpire } from '../map/empire';
import { useEmpirePanel } from '../map/empirePanelShown';
import { useWholeMap } from '../map/wholeMap';
import './commandBar.css';

const blockers = 'dialog[open]:not([data-dismissible]):not(.command-bar), [data-game-overlay]:not([data-dismissible]):not(.menu):not(.command-bar), .moment-card, .era-takeover, [role="alertdialog"]';

export function useCommandBar(openMenu: (page: MenuPage | 'none') => void) {
  const [seat, setSeat] = useState<string | null>(null);
  // The question a link asked for the player, if one opened the bar.
  const [ask, setAsk] = useState<string | null>(null);
  // Asked beside the advisor, or by him: the same questions and chat, with the map still in play.
  const [beside, setBeside] = useState<{ stage: 'talk' | 'audience'; moment?: Suggestion } | null>(null);
  // The game, turn and Ready belong to it: a bar left open over a new turn closes, or its Enter would answer the wrong one.
  const available = useGame((s) => !s.busy && !s.place && !!s.views?.[s.seat] && !s.views[s.seat]?.finished && !isReadOnlyObserver(s) ? [chatOf(s), s.views[s.seat]!.turn, !!s.ready[s.seat]].join() : null);
  const close = () => setSeat(null);
  const openOn = ({ id, moment }: AskRequest, person = false) => {
    if (available === null || document.querySelector(blockers)) return;
    const { enabled, quiet, markSeen } = useAdvisor.getState();
    // He may be hidden behind his own card, but he needs room to step out and answer.
    const screen = person && (enabled || moment) && !quiet && !useGame.getState().techOpen ? readScreen() : null;
    const here = !!screen && !!stageLayout(moment ? 'audience' : 'talk', screen).figure;
    // A big moment is his to bring up beside the map, never the bar's.
    if (moment && !here) return;
    // Asking something else puts it away too.
    if (!moment) conversationClosed();
    openMenu('none');
    setSeat(available);
    setAsk(QUESTIONS.find((q) => q.id === id)?.id ?? null);
    setBeside(!here ? null : moment ? { stage: 'audience', moment } : { stage: 'talk' });
    markSeen('commandBar');
  };
  const open = () => openOn({});
  useEffect(() => {
    const link = (e: Event) => openOn((e as CustomEvent<AskRequest>).detail, true);
    if (seat !== available) close();
    const key = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.isComposing || e.altKey || e.shiftKey || !(e.metaKey || e.ctrlKey) || e.key.toLowerCase() !== 'k') return;
      if (seat === null && (available === null || document.querySelector(blockers) ||
        (e.target instanceof Element && e.target.closest('input, textarea, select, [contenteditable]') && !e.target.closest('[data-guide-search]')))) return;
      e.preventDefault();
      e.stopPropagation();
      if (!e.repeat) { if (seat === null) open(); else { conversationClosed(); close(); } }
    };
    window.addEventListener('keydown', key, true);
    window.addEventListener(ASK_EVENT, link);
    return () => { window.removeEventListener('keydown', key, true); window.removeEventListener(ASK_EVENT, link); };
  }, [available, seat]);
  return { open: available !== null ? open : null, visible: seat !== null && seat === available, close, ask, beside };
}

/** The seat's own view, as the questions read it. */
function useAskContext(began: Suggestion | null | undefined): AskContext | null {
  const standing = useGame((s) => s.views?.[s.seat]);
  const orders = useGame((s) => s.orders[s.seat]), errors = useGame((s) => s.errors[s.seat]);
  const view = standing && missionsLaid(standing, orders ?? []);
  const selected = useGame((s) => s.selection?.kind === 'city' ? s.selection.id : null);
  const production = useAsk((s) => s.production);
  const advice = useAsk((s) => s.advice), advised = useAdvisor((s) => s.enabled);
  const local = useGame();
  if (!view) return null;
  const own = view.cities.filter((c) => c.owner === view.me && c.detail);
  const city = own.find((c) => c.id === selected) ?? own.find((c) => c.is_capital) ?? own[0];
  return { view, orders: orders ?? [], errors: errors ?? [], city, production: production?.cityId === city?.id ? production : null,
    local, ready: local.ready[local.seat], advice: began ?? (advised && advice?.at === turnOf(local) ? advice.said : null) };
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

interface FrameProps { close(): void; input: RefObject<HTMLInputElement | null>; children: ReactNode }
function ModalFrame({ close, input, children }: FrameProps) {
  const { dialogProps } = useModalDialog({ onClose: close, initialFocus: input, restoreFocus: true, backdrop: 'pointerdown', trapKeys: true });
  return <dialog {...dialogProps} className="command-bar" aria-label="Command bar" data-game-overlay>{children}</dialog>;
}

/** Beside the advisor. The game stays in play round it, so it gives way to anything that opens over it. */
function BesideFrame({ close, input, stage, children }: FrameProps & { stage: 'talk' | 'audience' }) {
  const frame = useRef<HTMLElement>(null), layout = useStage(stage), started = useRef(useGame.getState().selection), view = useRef(useEmpire.getState().empire), had = useRef(useEmpirePanel.getState().beside);
  const quiet = useAdvisor((s) => s.quiet), left = useEmpire((s) => s.empire !== view.current), covered = useGame((s) => s.techOpen || stage === 'audience' && (left || s.selection !== started.current));
  // The panel beside the map takes the place he stands in: left open, he would be there unseen.
  const opened = useEmpirePanel((s) => s.beside && !had.current);
  useEffect(() => {
    const from = document.activeElement;
    useAsk.setState({ talking: stage });
    return () => {
      useAsk.setState({ talking: null });
      // Back to what opened it, or to what has taken its place, once he and his card are drawn again.
      const back = (tries: number) => requestAnimationFrame(() => {
        if (document.activeElement && document.activeElement !== document.body) return;
        // The face is on the ordinary card only: his bubble hides it.
        const face = from?.matches('.advisor-seal') ? ['.advisor-card:not(.beside) .advisor-seal'] : [];
        const to = [from, ...[...face, '.advisor-reply', '.advisor-figure', '.ask-top'].map((s) => document.querySelector(s))]
          .find((el): el is HTMLElement => el instanceof HTMLElement && el !== document.body && el.isConnected && !el.matches(':disabled') && !el.closest('.settling'));
        if (tries && (!to || to !== from)) back(tries - 1); else to?.focus({ preventScroll: true });
      });
      if (stage === 'talk') back(20);
    };
  }, []);
  const placed = !!layout, introducing = useIntroducing();
  // He steps forward by himself for a big moment, so he leaves the keys to the game, and brings what it is about into view.
  useEffect(() => {
    if (!placed) return;
    if (stage === 'talk') return input.current?.focus({ preventScroll: true });
    const said = useChat.getState().advice, at = said?.steps[0]?.target;
    if (said && at?.kind === 'tile') useGame.getState().jumpTo(framing(said, at.hex), true);
  }, [placed]);
  useEffect(() => { if (quiet || covered || opened) close(); }, [quiet, covered, opened]);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented || e.isComposing || document.querySelector('dialog[open]') || document.querySelector(blockers)) return;
      e.preventDefault(); e.stopImmediatePropagation(); conversationClosed(); close();
    };
    const timer = window.setInterval(() => {
      if (document.querySelector(blockers)) return close();
      // What "Show me" rings may be under the panel itself.
      const ring = useAsk.getState().ring, at = ring?.kind === 'control' && targetElement(ring)?.getBoundingClientRect(), r = frame.current?.getBoundingClientRect();
      if (at && r && at.width && at.left < r.right && at.right > r.left && at.top < r.bottom && at.bottom > r.top) close();
    }, 200);
    window.addEventListener('keydown', key, true);
    return () => { window.removeEventListener('keydown', key, true); clearInterval(timer); };
  }, []);
  const panel = layout?.panel;
  return createPortal(<>
    <section ref={frame} role="dialog" aria-label="Your advisor" className={`command-bar beside ${stage}${introducing ? ` introducing${layout?.overMap ? ' over-map' : ''}` : ''}`} data-testid="advisor-talk" onKeyDown={(e) => e.stopPropagation()}
      style={panel ? { left: panel.left, width: panel.width, bottom: innerHeight - panel.bottom, maxHeight: panel.maxHeight, paddingLeft: stage === 'audience' && layout.figure ? layout.figure.width + 14 : undefined } : { visibility: 'hidden' }}>{children}</section>
    {stage === 'talk' && <AdvisorTail of={frame} />}
  </>, document.body);
}

/** `places`: the game's screens, settings and names. */
export function CommandBar({ close, places, ask = null, beside = null }: { close(): void; ask?: string | null; beside?: { stage: 'talk' | 'audience'; moment?: Suggestion } | null; places: { menu(page: MenuPage): void; sidebar(page: 'turn' | 'race'): void; actions?: readonly MenuAction[] } }) {
  const input = useRef<HTMLInputElement>(null);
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
  const context = useAskContext(talking ? chat.advice : null);
  const advisor = useAdvisor((s) => s.enabled);
  const { menu, sidebar } = places;
  const wholeMap = useWholeMap((w) => w.on), empire = useEmpire();
  const rows = useMemo(() => destinations(state, menu, sidebar), [state, menu, sidebar, wholeMap, empire.ready, empire.empire]);
  const settings = useSettingRows(() => menu('settings'));
  // After the places, so Enter in a bar just opened never ends the turn. Read from the card on the screen, so after it is drawn.
  const [doing, setDoing] = useState<Destination[]>([]);
  useLayoutEffect(() => setDoing(actions(useGame.getState(), places.actions ?? [])),
    [state.views?.[state.seat], state.selection, state.orders[state.seat], places.actions?.map((a) => a.label).join()]);
  // The Guide's text is a large file of its own: it arrives while the player types.
  const [guide, setGuide] = useState<Destination[] | null>(null);
  useEffect(() => {
    let shown = true;
    import('./guideIndex').then((m) => { if (shown) setGuide(m.guideTopics()); }, () => {});
    return () => { shown = false; };
  }, []);
  // The switches' rows are new on each draw, but change only when a label does: moving the highlight searches nothing again.
  const switches = settings.map((r) => r.label).join();
  const all = useMemo(() => [
    ...rows.map((r) => r.detail === 'Guide' ? { ...guide?.find((g) => g.detail === 'Guide' && g.label === r.label), ...r } : r),
    ...doing, ...(guide ?? []).filter((g) => g.detail !== 'Guide'), ...settings], [rows, doing, guide, switches]);
  /** The thing a question asks about by name, in its card's own words. */
  const things = useMemo(() => all.filter((r) => r.topic), [all]);
  const cardOf = (words: string) => searchDestinations(things, words).find((r) => asksWhatIs(words, r));
  /** The game whose uploaded record the player's questions join, if it has one. */
  const recorded = () => !uploadsGames() ? null : state.client?.kind === 'remote' ? hostedGameId() : gameId(state.client);
  const notePicked = (id: string) => noteAsked(recorded(), { turn: context!.view.turn, id,
    // What kind of advice, without the unit or city it was about.
    ...(id === 'advice' && context!.advice && { about: /^((tip|moment):)?[a-z]+/i.exec(context!.advice.id)?.[0] }) });
  /** Typed words are kept only under the yes that says so. */
  const noteTyped = (game: string | null, text: string, answer: 'claude' | 'unknown' | 'failed' | 'card', reply: string | null) =>
    noteAsked(game, { turn: context!.view.turn, text: withoutNames(text.trim(), context!.view, true), answer, ...(reply && { reply: withoutNames(reply, context!.view, true).slice(0, 1000) }) });
  /** A card needs no request, so the words may have been begun before the yes, or under one since taken back. */
  const noteCard = (words: string, lines: string[]) => {
    const now = choiceNow();
    if (now.allowed && draft.allowed && draft.can && draft.changes === now.changes && current(turnOf(state))) noteTyped(recorded(), words, 'card', lines.join(' '));
  };
  const questions = (ids: string[]): Destination[] => ids.flatMap((id) => QUESTIONS.filter((q) => q.id === id)).map((q) => ({
    label: q.ask(context!), detail: beside ? '' : 'Ask', aliases: '', stays: true, go: () => {
      // The city's own panel holds the forecast this answer reads.
      if (q.id === 'production' && context!.city && !context!.production) state.select({ kind: 'city', id: context!.city.id }, true);
      notePicked(q.id);
      next({ asked: q.id });
    },
  }));
  /** The question on show with its answer, once it has one. */
  const said = (): Said[] => {
    const text = answer?.text.join(' '), of = typedAsk?.text.trim() ?? question?.ask(context!);
    const told = reply || !question ? undefined : withoutNames(question.answer(unnamed(context!)).text.join(' '), context!.view);
    return [...past, ...(text && of ? [{ question: of, answer: text, told, claude: !!reply, kept }] : [])];
  };
  /** The next question of the chat, or the first of a new one. */
  const next = (change: Partial<Chat>) => {
    const now = choiceNow(), off = now.allowed === false || now.withdrawals !== claude.withdrawals, past = talking ? said() : [];
    const following: Chat = { ...NO_CHAT, of: chatOf(state), past: off ? keep(past) : past, kept: off || !!query && (draft.allowed === false || draft.changes !== now.changes),
      // His suggestion heads the chat it began, and what is asked on from there; any other question stands alone.
      advice: change.asked === 'advice' ? context?.advice : talking ? chat.advice : undefined, ...change };
    useChat.setState(following);
    setTalking(true); setConsent(null); setPicked(null); setQuery('');
    return following;
  };
  /** Back to the list. The chat is kept; a reply still on its way joins it. */
  const leave = () => { setTalking(false); setConsent(null); setPicked(null); };
  /** The game may have changed since the row was drawn: still the same one, still this turn, and Claude may answer in it. */
  const current = (at: string) => { const s = useGame.getState(); return canAskClaude(s) && turnOf(s) === at; };
  const send = async (text: string) => {
    if (!current(turnOf(state))) return leave();
    const typed = { text }, { past, of } = next({ typed, kept: false });
    const game = recorded(), { changes } = choiceNow();
    const reply = await askClaude(text, context!, past);
    if (reply && choiceNow().changes === changes) {
      if ('trouble' in reply) noteTyped(game, text, 'failed', reply.trouble);
      else noteTyped(game, text, reply.answer === null ? 'unknown' : 'claude', reply.answer);
    }
    // Another question, game or player has taken its place.
    if (useChat.getState().typed !== typed || chatOf(useGame.getState()) !== of) return;
    useChat.setState((c) => ({ typed: reply && 'trouble' in reply ? { text, reply: null, trouble: reply.trouble } : { text, reply }, kept: c.kept || !reply }));
  };
  /** Beside him there is room for a few, and none he has just answered. */
  const followUps = (ids: string[]) => beside ? questions(ids).filter((q) => !past.some((p) => p.question === q.label)).slice(0, beside.stage === 'audience' || innerHeight <= 700 ? 2 : 3) : questions(ids);
  const row = (label: string, detail: string, go: () => void): Destination => ({ label, detail, aliases: '', stays: true, go });
  const reply = typedAsk?.reply;
  // Not Claude's to answer, or it couldn't: the card of the thing asked about, else the written answer closest to the words.
  const card = context && reply === null ? cardOf(typedAsk!.text) : undefined;
  const question = card ? undefined : context && QUESTIONS.find((q) => q.id === (reply === null ? matchQuestions(typedAsk!.text)[0] : asked));
  const answer: Answer | undefined = reply?.answer
    ? { text: [reply.answer], show: QUESTIONS.find((q) => q.id === reply.show)?.answer(context!).show, next: reply.next } : card ? { text: card.text!, show: { label: 'Show me', go: card.go }, next: [] } : question?.answer(context!);
  const found = useMemo(() => searchDestinations(all, query), [all, query]);
  // A Guide paragraph that only mentions the words comes after everything named by them.
  // Asked in a question, a thing is explained here, and the chat can go on from it. By its name alone it is a place to go.
  const named = found.filter((r) => !r.mention).map((r) => r.topic && r.text && isQuestion(query) && asksWhatIs(query, r)
    ? { ...r, stays: true, go: () => { noteCard(query, r.text!); next({ typed: { text: query, reply: null } }); } } : r), mentions = found.filter((r) => r.mention);
  const typed = context && query.trim() ? questions(matchQuestions(query)) : [];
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
      claude.allow(true);
      if (useAskClaude.getState().allowed) void send(consent.text);
      else next({ typed: { text: consent.text, reply: null, trouble: UNSAVED.yes } });
    }),
    row('No, keep questions here', '', () => {
      claude.allow(false);
      next({ typed: { text: consent.text, reply: null, ...(useAskClaude.getState().unsaved && { trouble: UNSAVED.no }) } });
    })]
    : waits ? []
    : answer && !query.trim() ? [
    ...(answer.show ? [{ label: answer.show.label, detail: '', aliases: '', stays: !!beside && !beside.moment?.show, go: () => { if (beside) clearMap(); show(answer.show!); } }] : []), ...followUps(answer.next)]
    : !context ? found
    : !query.trim() || unanswered ? [...(!chatting && !unanswered && (chat.asked || chat.typed) ? [row('Back to your chat', '', () => { setTalking(true); setPicked(null); })] : []), ...questions(suggested(context)), ...(unanswered || beside && !query.trim() ? [] : found)]
    // A named thing asked for by name comes first; Claude comes before a Guide paragraph that only mentions the words.
    : chatting || isQuestion(query) && !asksWhatIs(query, named[0]) ? [...toClaude, ...typed, ...named, ...mentions] : [...named, ...toClaude, ...typed, ...mentions];
  // Without the Guide, a word it explains looks unknown: that is no reason to send it.
  const unsure = !guide && !isQuestion(query) && matches[0] === toClaude[0];
  // Questions offered in place of an answer are not one, and a yes must be meant: Enter takes one only once it is picked.
  const mustChoose = unanswered || !!beside && !query.trim() || !!consent || !!query && (draft.changes !== claude.changes || draft.can !== canAskClaude(state)) || unsure || mustPick(query, matches);
  const ids = idsOf(matches);
  const active = picked !== null ? ids.indexOf(picked) : mustChoose ? -1 : Math.min(0, matches.length - 1);
  const pick = (at: number) => setPicked(ids[at] ?? null);
  const text = matches[active]?.text;
  useLayoutEffect(() => {
    document.getElementById('destination-' + active)?.scrollIntoView?.({ block: 'nearest' });
  }, [active, query, asked, typedAsk, consent]);
  useLayoutEffect(() => {
    // A big moment is his to bring up: the player asked nothing.
    if (ask && !beside?.moment) notePicked(ask);
    if (ask) next({ past: [], asked: ask, ...(beside?.moment && { advice: beside.moment }) });
    if (beside?.moment) useAdvisor.getState().noteTip(beside.moment.id, context!.view.turn); }, []);
  // The newest question at the top of what shows, with its answer under it.
  const talk = useRef<HTMLDivElement>(null), newest = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (talk.current && newest.current) talk.current.scrollTop = past.length ? newest.current.offsetTop - talk.current.offsetTop - 14 : 0;
  }, [past.length, asked, typedAsk, consent]);
  // An answer about the open city points into its panel, so nothing over the map is in its way either.
  const clearMap = () => { for (const overlay of OVERLAY_DISMISS_ORDER) closeDismissibleOverlay(overlay); };
  const choose = (entry?: Destination) => {
    if (!entry || document.querySelector(blockers)) return;
    if (entry.stays) return entry.go();
    close();
    clearMap();
    entry.go();
  };
  const title = chatting && !consent ? chat.advice?.title : 'What would you like to know?';
  /** His heading already says it. */
  const isTitle = (question: string) => !!beside && plain(question) === plain(title);
  const search = <>
    <div className="command-search">
      {beside ? null : advisor ? <AdvisorFace size={40} /> : <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
        <circle cx="10" cy="10" r="7" /><path d="m15 15 6 6" />
      </svg>}
      <input ref={input} role="combobox" aria-label="Ask a question, or find anything in the game" aria-controls="destinations" aria-expanded="true"
        aria-autocomplete="list" aria-activedescendant={active >= 0 ? 'destination-' + active : undefined}
        placeholder={chatting && (canFollow || beside) ? 'Ask a follow-up' : beside ? 'Ask your own question' : 'Ask a question, or find or do anything'} value={query} autoComplete="off" spellCheck={false}
        maxLength={MAX_QUESTION} onChange={(e) => {
          const { allowed, changes } = choiceNow(), can = canAskClaude(state);
          if (!query) setDraft({ allowed, changes, can });
          setQuery(e.target.value); setPicked(null);
          if (beside) setConsent(null);
          else if (consent || allowed === false || !can) leave();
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
      {!beside && <button onClick={close} aria-label="Close command bar">Esc</button>}
    </div>
  </>;
  const replies = <>
    <div className="command-answer" role="status" ref={talk}>
      {!consent && past.length > 0 && <div className="command-past" aria-live="off">{past.map((p, i) => <div key={i}>
        {!(i === 0 && isTitle(p.question)) && <h3 className="command-typed">{p.question}</h3>}<p><Amounts text={p.answer} /></p>{p.claude && BY_CLAUDE}</div>)}</div>}
      {consent ? <><h3 className="command-typed">{consent.text.trim()}</h3>
        <p>Send this and future typed questions to Claude, an AI made by Anthropic, in solo and online games? They include the chat so far and facts from your game, such as city names, units and Gold.</p>
        <p>In solo games and games you host, we may save your typed questions and answers to improve the game. Leave out private details. You can change this in Settings.</p></>
        : (chatting || unanswered) && <div ref={newest} key={`${past.length} ${asked} ${waits}`} className="command-new">
          {typedAsk && <h3 className="command-typed">{typedAsk.text.trim()}</h3>}
          {waits && <p className="command-waits">Thinking…</p>}
          {typedAsk?.trouble && <p>{typedAsk.trouble}</p>}
          {answer && <>{question && !reply && plain(question.ask(context!)) !== plain(typedAsk?.text) && !(!past.length && isTitle(question.ask(context!))) && <h3 className={beside ? 'command-typed' : undefined}>{question.ask(context!)}</h3>}{answer.text.map((t) => <p key={t}><Amounts text={t} /></p>)}
            {reply && BY_CLAUDE}</>}
          {(unanswered || typedAsk && !waits && !answer) && <p>I don’t know that one yet. You can ask me these.</p>}
        </div>}
    </div>
  </>;
  const results = <>
    <div role="listbox" id="destinations" aria-label="Results" data-text={text ? '' : undefined}>
      {matches.map((entry, i) => <div key={ids[i]} className={beside && answer?.show && !query.trim() && !consent && i === 0 ? 'command-show' : undefined} id={'destination-' + i} role="option" aria-selected={i === active} aria-describedby={i === active && text ? 'destination-text' : undefined}
        onMouseMove={() => pick(i)} onMouseDown={(e) => e.preventDefault()} onClick={() => { pick(i); choose(entry); }}>
        <strong>{entry.label}</strong><span>{entry.detail}</span>
      </div>)}
    </div>
    {text && <div className="command-text" id="destination-text">{text.map((line, i) => <p key={i}><Amounts text={line} /></p>)}</div>}
  </>;
  if (beside) return <BesideFrame close={close} input={input} stage={beside.stage}>
    <header>{title && <h2>{title}</h2>}<button type="button" onClick={() => { conversationClosed(); close(); }} aria-label="Close">Close <Kbd>Esc</Kbd></button></header>
    {replies}{results}{search}
  </BesideFrame>;
  return <ModalFrame close={close} input={input}>
    {search}{replies}{results}
    <footer>↑ ↓ Move　 Enter Choose　 {chatting || consent ? 'Backspace Back　 ' : ''}Esc Close</footer>
  </ModalFrame>;
}

const BY_CLAUDE = <p className="command-by">Answered by Claude. It can be wrong.</p>;

/** The question as typed is already the heading, so its written twin is not repeated. */
const plain = (t = '') => t.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, ' ').trim();
