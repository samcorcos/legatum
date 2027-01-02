import { goTo, useEmpire } from '../map/empire';
import { closePanel, openSection, useEmpirePanel } from '../map/empirePanelShown';
import { AskIcon } from './ask/AskLink';
import { AskRing } from './ask/AskRing';
import { openAsk } from './ask/askState';
import { CommandBar, useCommandBar } from './CommandBar';
import type { MenuAction } from './commandActions';
import type { MenuPage } from './commandDestinations';

import { useEffect, useRef, useState, type MouseEvent } from 'react';
import { currentCampaign, hostedSaveText, isGodView, isReadOnlyObserver, needsOnlineHost, opensWatched, saveFile, useGame, type SaveFile } from '../store';
import { factionName } from '../data';
import { listAutosaves } from '../platform/autosaveStore';
import { EndGameDialog } from './EndGameDialog';
import { EarlierTurnDialog } from './EarlierTurnDialog';
import { AdvisorFace } from './AdvisorFigure';
import { useAdvisor } from './advisorModel';
import { openGuide } from './guideState';
import { ReplaceGameDialog } from './ReplaceGameDialog';
import { SettingsDialog } from './SettingsDialog';
import { AccountDialog } from './AccountDialog';
import { FeedbackDialog } from './FeedbackDialog';
import { accountRow, keptLine, WATCHED_LINE } from './menuLines';
import { accountsEnabled, getCampaignOwner, useAccount } from '../platform/accounts';
import { shownSync } from '../platform/accountFlow';
import { loadFromFile, saveToFile } from '../platform/files';
import { checkSaveText } from '../platform/saveLimits';
import { hostedRoomId } from '../net/hosting';
import { listedRoomName } from '../net/roomName';
import { loadErrorMessage, parseSaveFile, saveHasCurrentRules } from '../saveErrors';
import { exportRetainedHistories } from '../platform/archive';
import { onlinePlayTimeKey, startActivePlayClock } from '../activePlayTime';
import { RemoteClient } from '../remote';
import { liveFeedbackAccess } from '../liveFeedback';
import { canPause, isPaused, setPaused } from '../pause';
import { canSendFeedback } from '../sendFeedback';

export function saveGameToFile() {
  const { client, views } = useGame.getState();
  if (!client || !views) return;
  try {
    const s = saveFile(client, views);
    // Serialize the envelope only; s.game stays an opaque string.
    Promise.resolve(saveToFile(JSON.stringify(s), s.turn)).catch((e: unknown) => useGame.getState().set({ error: String(e) }));
  } catch (e) {
    useGame.getState().set({ error: String(e) });
  }
}

/** The online host's "Save to file…": the game as the host engine holds it now, so it can be hosted again. */
async function saveHostedGameToFile() {
  const { set, views } = useGame.getState();
  try {
    const text = hostedSaveText();
    const firstView = views?.[0];
    if (!text || !firstView) return set({ error: 'There is no game to save yet.' });
    await saveToFile(text, firstView.turn);
  } catch (e) {
    set({ error: String(e) });
  }
}

export async function pickSaveFile(onLoad: (s: SaveFile) => void | Promise<void>, onError: (msg: string) => void) {
  try {
    const contents = await loadFromFile();
    if (contents === null) return;
    checkSaveText(contents);
    const s = parseSaveFile(contents);
    await onLoad(s);
  } catch (e) {
    onError(loadErrorMessage(e));
  }
}

/**
 * "Load from file" during a game: asks before the file replaces the game, as Load Game on the title does. Someone
 * watching AI empires has no saved copy of that game, so the question is about the game saved here, if there is one.
 * A file of a watched game replaces no saved game, so it opens at once, unless the turn being played could not be saved.
 */
function useLoadFromFile() {
  const [chosen, setChosen] = useState<{ save: SaveFile; saved: { label: string; turn: number }; during: 'play' | 'watch' } | null>(null);
  const load = (save: SaveFile) => useGame.getState().loadSave(save, true);
  const pick = () => void pickSaveFile(async (save) => {
    // A file with other players can't open here: loading only says so, and there is nothing to ask. One from older rules
    // may still open, in the build that made it, so it asks.
    if (needsOnlineHost(save) && saveHasCurrentRules(save.game)) return load(save);
    const { observer, views, seat } = useGame.getState();
    const view = views?.[seat];
    if (opensWatched(save) && (observer.active || (await listAutosaves()).some((r) => r.campaign === currentCampaign() && r.turn === view?.turn))) return load(save);
    if (view && !observer.active) {
      const me = view.players.find((p) => p.id === view.me)!;
      return setChosen({ save, saved: { label: factionName(me.faction), turn: view.turn }, during: 'play' });
    }
    const [newest] = await listAutosaves();
    if (!newest) return load(save);
    setChosen({ save, saved: { label: newest.faction || newest.label, turn: newest.turn }, during: 'watch' });
  }, (m) => useGame.getState().set({ error: `${m} Your current game is unchanged.` }));
  const question = chosen && <ReplaceGameDialog file saved={chosen.saved} during={chosen.during} onCancel={() => setChosen(null)}
    onStart={() => { setChosen(null); void load(chosen.save); }} />;
  return { pick, question };
}

/** The active-play clock feeds each turn's recorded play time (store.ts) and the post-game report; the menu runs it
 * and shows none of it. */
function useActivePlayClock() {
  const kind = useGame((s) => s.client?.kind);
  const playClock = useRef<ReturnType<typeof startActivePlayClock> | null>(null);
  const onlineKey = useGame((s) => s.client instanceof RemoteClient && s.client.gameId !== null
    ? onlinePlayTimeKey(s.client.gameId, s.client.seat) : undefined);
  const onlineConnected = useGame((s) => s.net?.conn === 'open');
  useEffect(() => {
    if (kind === 'remote' && !onlineKey) return;
    const clock = startActivePlayClock(onlineKey);
    playClock.current = clock;
    return () => {
      clock.dispose();
      playClock.current = null;
    };
  }, [kind, onlineKey]);
  useEffect(() => {
    if (onlineKey) playClock.current?.setPlaying(onlineConnected);
  }, [onlineKey, onlineConnected]);
}

// The normal sidebar owns these disclosures. The alternate desktop frame mounts them in a rail first.
function showSidebar(page: 'turn' | 'race', openRail?: (page: 'turn' | 'race') => void) {
  // The side panel takes the place of both. Beside a map it goes away. In the Empire view its Overview has This Turn, and only the
  // close map has the table of rivals.
  const { shown, beside } = useEmpirePanel.getState(), { empire } = useEmpire.getState();
  let leaving = page === 'race' && empire;
  // Beside a map the panel is `shown` until it has slid out, and what it holds goes with it.
  const inPanel = shown && empire && !leaving, wait = shown && !inPanel ? 5000 : 1000;
  if (leaving) goTo(false);
  else {
    openRail?.(page);
    if (beside) closePanel(); else if (inPanel) openSection('Overview');
  }
  const id = page === 'turn' ? 'pending-orders' : 'leader-ribbon-drawer', asked = performance.now();
  const find = () => {
    if (leaving && !useEmpire.getState().empire) { leaving = false; openRail?.(page); }
    const button = [...document.querySelectorAll<HTMLButtonElement>(`button[aria-controls="${id}"]`)].find((b) => inPanel || !b.closest('.empire-panel'));
    // They come back once a panel that closes has slid out, or the map has zoomed in. The desktop rail's This Turn
    // is whole at once, and leaves out an empty list; its race waits for the panel like the rest.
    if (!button && !(page === 'turn' && document.querySelector('.d-rail[data-list="turn"]')) && performance.now() - asked < wait) { requestAnimationFrame(find); return; }
    const details = button?.closest('details');
    if (details) details.open = true;
    if (button?.getAttribute('aria-expanded') === 'false') button.click();
    requestAnimationFrame(() => {
      const first = page === 'race' ? document.querySelector<HTMLButtonElement>('#leader-ribbon-drawer button') : button;
      (first ?? document.querySelector<HTMLButtonElement>('.d-rail header button'))?.focus();
    });
  };
  requestAnimationFrame(find);
}

type OpenDialog = 'none' | MenuPage;

export function GameMenu({ openRail }: { openRail?: (page: 'turn' | 'race') => void } = {}) {
  const [openDialog, setOpenDialog] = useState<OpenDialog>('none');
  const open = openDialog === 'menu';
  const commands = useCommandBar(setOpenDialog);
  const accountNow = useAccount();
  const { session } = accountNow;
  const syncState = shownSync(accountNow);
  const signedIn = !!session && accountsEnabled();
  const owned = getCampaignOwner(currentCampaign()) === session?.account.id;
  const account = accountRow(signedIn, owned, syncState);
  const ref = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const loadFile = useLoadFromFile();
  const set = useGame((s) => s.set);
  const goto = useGame((s) => s.goto);
  const hash = useGame((s) => s.lastHash);
  const kind = useGame((s) => s.client?.kind);
  const leaveOnline = useGame((s) => s.leaveOnline);
  const hostHere = useGame((s) => !!s.net?.status.is_local);
  const turn = useGame((s) => s.views?.[s.seat]?.turn);
  const finished = useGame((s) => !!s.views?.[s.seat]?.finished);
  // God view hides the top bar's Research slot (and T), so the menu is its way into the read-only tree.
  const godView = useGame(isGodView);
  const watching = useGame((s) => s.observer.active);
  const readOnly = useGame(isReadOnlyObserver);
  const advisor = useAdvisor((s) => s.enabled);
  const over = useGame((s) => !!s.views?.[s.seat]?.finished);
  const liveFeedbackEnabled = useGame((s) => s.liveFeedbackEnabled);
  const setLiveFeedbackEnabled = useGame((s) => s.setLiveFeedbackEnabled);
  // In an online game only the host is offered it: the notes go in the game record, which the host's browser keeps.
  const feedbackOffered = useGame((s) => (s.client?.kind === 'remote' ? !!s.net?.status.is_local : s.net === null)) && !readOnly && liveFeedbackAccess(accountNow) === true;
  const pausable = useGame(canPause);
  const paused = useGame((s) => isPaused(s.net));
  useActivePlayClock();
  useEffect(() => {
    if (!open) return;
    const close = (e: PointerEvent) => {
      if (!ref.current?.contains(e.target as Node)) setOpenDialog((cur) => (cur === 'menu' ? 'none' : cur));
    };
    window.addEventListener('pointerdown', close);
    ref.current?.querySelector<HTMLElement>('.menu-pop button')?.focus();
    return () => window.removeEventListener('pointerdown', close);
  }, [open]);
  // A closing <dialog> gives focus back to whatever held it when it opened, and the menu row is gone by then. So the
  // Menu button takes focus first, or the map after a click, as in returnFocusAfterPointer: Return then plays on.
  const focusOpener = (e: MouseEvent) => {
    const opener = e.detail === 0 ? trigger.current : document.querySelector<HTMLElement>('[data-game-map]');
    opener?.focus({ preventScroll: true });
  };
  const openDialogFromMenu = (dialog: Exclude<OpenDialog, 'none' | 'menu'>) => (e: MouseEvent) => {
    focusOpener(e);
    setOpenDialog(dialog);
  };
  const openWindow = (show: () => void) => (e: MouseEvent) => {
    focusOpener(e);
    setOpenDialog('none');
    show();
  };
  const toggleFeedback = () => setLiveFeedbackEnabled(!liveFeedbackEnabled);
  const actions: MenuAction[] = [];
  if (kind !== 'remote') actions.push(
    { id: 'save', label: 'Save to file…', aliases: 'save game download export', run: saveGameToFile },
    { id: 'load', label: 'Load from file…', aliases: 'load game open import', run: loadFile.pick });
  else if (hostHere) actions.push({ id: 'save', label: 'Save to file…', aliases: 'save game download export', run: saveHostedGameToFile });
  if (pausable) actions.push({ id: 'pause', label: paused ? 'Resume the game' : 'Pause the game', aliases: paused ? 'unpause continue timer' : 'stop break timer', run: () => setPaused(!paused) });
  if (feedbackOffered) actions.push({ id: 'feedback', label: `Turn ${liveFeedbackEnabled ? 'off' : 'on'} live game feedback`,
    aliases: 'voice microphone speak', run: toggleFeedback });
  if (canSendFeedback()) actions.push({ id: 'sendFeedback', label: 'Send feedback…', aliases: 'give us feedback suggestion suggest idea improve report bug problem issue github contact', run: () => setOpenDialog('feedback') });
  const leaving = 'exit quit leave main menu title new game restart';
  // A host leaves by ending the game for everyone; once it is over, by closing it.
  if (!finished && (kind !== 'remote' ? !watching : hostHere)) actions.push({ id: 'end', label: kind === 'remote' ? 'End the game for everyone…' : 'End game…',
    aliases: (kind === 'remote' ? leaving : '') + ' finish stop retire surrender resign concede charts statistics report', run: () => setOpenDialog('endGame') });
  if (kind !== 'remote') actions.push({ id: 'exit', label: 'Exit to title', aliases: leaving, run: () => goto('title') });
  else if (!hostHere || finished) actions.push(hostHere ? { id: 'exit', label: 'Close the game', aliases: leaving, run: leaveOnline } : { id: 'exit', label: 'Leave the game (free this seat)', aliases: leaving, run: leaveOnline });
  const item = (id: MenuAction['id']) => {
    const action = actions.find((a) => a.id === id);
    return action && <button onClick={openWindow(action.run)}>{action.label}</button>;
  };
  return (
    <div className="menu" ref={ref} data-game-overlay={open ? '' : undefined}
      onKeyDown={(e) => {
        if (!open) return;
        e.stopPropagation();
        if (e.key === 'Escape') {
          e.preventDefault();
          setOpenDialog('none');
          trigger.current?.focus();
        }
      }}
      onBlur={(e) => {
        // Safari and other WebKit views do not focus a <button> on click: mousedown moves focus
        // from the previously focused element to <body>, so blur fires with relatedTarget null in the
        // middle of every click on a menu item. Closing on that blur (even after a rAF check of
        // activeElement) unmounts the item before mouseup and the click never fires. Only keyboard
        // focus moving to a real element outside the menu closes it here; a mouse press outside is the
        // window pointerdown listener, and Escape is above.
        const to = e.relatedTarget;
        if (open && to instanceof Node && !e.currentTarget.contains(to)) setOpenDialog('none');
      }}
    >
      {!readOnly && !over && <button type="button" className="ask-top" aria-label={advisor ? 'Ask your advisor' : 'Ask a question'} title={advisor ? 'Ask your advisor' : 'Ask a question (⌘K / Ctrl+K)'} onClick={() => { setOpenDialog('none'); if (advisor) openAsk(); else commands.open?.(); }}>{advisor ? <AdvisorFace size={26} /> : <AskIcon />}<span className="ask-label">Ask</span></button>}
      <button ref={trigger} className="icon-btn" onClick={() => setOpenDialog((cur) => (cur === 'menu' ? 'none' : 'menu'))} aria-label="Menu" title="Menu" aria-expanded={open} aria-controls={open ? 'game-menu' : undefined}>
        <svg width="18" height="18" viewBox="0 0 18 18">
          <path d="M3 5h12M3 9h12M3 13h12" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" />
        </svg>
      </button>
      {commands.visible && <CommandBar key={commands.beside?.stage ?? 'bar'} close={commands.close} ask={commands.ask} beside={commands.beside} places={{ menu: setOpenDialog, sidebar: (page) => showSidebar(page, openRail), actions }} />}
      <AskRing />
      {loadFile.question}
      {openDialog === 'earlier' && turn !== undefined && <EarlierTurnDialog campaign={currentCampaign()} current={turn} onClose={() => setOpenDialog('none')} />}
      {open && (
        <div className="menu-pop" id="game-menu">
          {kind !== 'remote' && (
            <>
              {item('save')}
              {item('load')}
              {/* Going back is for games on this screen only: an online game's host would rewind everyone.
                  A watched game keeps no earlier turns. */}
              {kind === 'wasm' && !watching && turn !== undefined && turn > 1 &&
                <button onClick={openDialogFromMenu('earlier')}>Load an earlier turn…</button>}
              <hr />
            </>
          )}
          {item('pause')}
          {kind === 'remote' && hostHere && (
            <>
              {item('save')}
              <hr />
            </>
          )}
          {accountsEnabled() && (
            <button onClick={openDialogFromMenu('account')}>
              {signedIn ? [account.label, account.sub].filter(Boolean).join(' · ') : 'Sign in…'}
            </button>
          )}
          {commands.open && <button onClick={openWindow(commands.open)}>Ask or search <span className="menu-key">⌘K / Ctrl+K</span></button>}
          <button onClick={openDialogFromMenu('settings')}>Settings</button>
          {feedbackOffered && (
            <button
              role="menuitemcheckbox"
              aria-checked={liveFeedbackEnabled}
              data-testid="menu-live-feedback"
              onClick={() => { toggleFeedback(); setOpenDialog('none'); }}
            >
              Live game feedback · {liveFeedbackEnabled ? 'On' : 'Off'}
            </button>
          )}
          <button onClick={openWindow(() => openGuide())}>How to Play <span className="menu-key">(?)</span></button>
          {canSendFeedback() && <button onClick={openDialogFromMenu('feedback')}>Send feedback…</button>}
          {godView && <button onClick={openWindow(() => set({ techOpen: true }))}>Research</button>}
          <hr />
          {item('end')}
          {item('exit')}
          <div className="menu-foot">
            {kind !== 'remote'
              ? watching ? WATCHED_LINE : keptLine(signedIn, owned, syncState)
              : hostHere
                ? 'Online game · you host it: keep this tab open, or save to a file'
                : 'Online game · the host keeps the game'}
          </div>
          {kind === 'remote' && hostHere && hostedRoomId() && (
            <div className="menu-foot menu-listed">In the game list, this game is “{listedRoomName(hostedRoomId()!)}”.</div>
          )}
          {/* Troubleshooting only: reachable, but out of the player's way. */}
          <details className="menu-advanced">
            <summary>Advanced</summary>
            {kind === 'wasm' && <>
              <button onClick={() => {
                setOpenDialog('none');
                void exportRetainedHistories(useGame.getState().client?.archive?.()).catch((e) => set({ error: String(e) }));
              }}>Export game history</button>
            </>}
            <div className="menu-foot">
              {kind === 'remote' && 'Online player'}
              {hash && <div className="mono">state {hash.slice(0, 10)}…</div>}
            </div>
          </details>
        </div>
      )}
      {openDialog === 'endGame' && !finished && <EndGameDialog everyone={kind === 'remote'} onCancel={() => setOpenDialog('none')} onEnd={() => { setOpenDialog('none'); useGame.getState().endGame(); }} />}
      {openDialog === 'settings' && <SettingsDialog inGame={!readOnly} onClose={() => setOpenDialog('none')} />}
      {openDialog === 'account' && <AccountDialog onClose={() => setOpenDialog('none')} />}
      {openDialog === 'feedback' && <FeedbackDialog onClose={() => setOpenDialog('none')} />}
    </div>
  );
}
