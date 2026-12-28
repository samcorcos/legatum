// The menu: the sheet the menu medallion opens (docs/design/phone-native/02-spec.md, section 13). Your people and the
// turn at its head, then one 52 px row per place to go. Nothing in it is the next action, so it has no filled button;
// leaving the game is a quiet row at the end. Rows that open a dialog or page put the sheet away first.
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { endTurn } from '../../gameOutcome';
import { leaderPortraitUrl } from '../../brand/ornaments';
import { calendarLabel, factionName } from '../../data';
import { empireOfPlayer, possessiveOf } from '../../empires';
import { feel } from '../../feel';
import { speechRecognitionSupported } from '../../liveFeedback';
import { hostedRoomId } from '../../net/hosting';
import { listedRoomName } from '../../net/roomName';
import { accountsEnabled, getCampaignOwner, useAccount } from '../../platform/accounts';
import { shownSync } from '../../platform/accountFlow';
import { exportRetainedHistories } from '../../platform/archive';
import { listCampaignTurns } from '../../platform/autosaveStore';
import { connectionWord } from '../../connectionWords';
import { canPause, isPaused, setPaused } from '../../pause';
import { canSendFeedback } from '../../sendFeedback';
import { currentCampaign, isGodView, isReadOnlyObserver, useGame } from '../../store';
import { Icon } from '../../ui/index';
import { LineIcon, type LineIconName } from '../kit/lineIcons';
import { openAsk, openGuide, saveGameToFile, saveHostedGameToFile } from '../shared';
import { accountRow, keptLine, menuRows, onlineLine, WATCHED_LINE, type MenuDialog, type MenuRowId, type MoreRowId } from './menuRows';

/** The menu medallion in the top row. */
export function MenuMedallion({ open, onOpen }: { open: boolean; onOpen: () => void }) {
  return (
    <button type="button" className="m-fl m-med m-menu" aria-label="Menu" aria-haspopup="dialog" aria-expanded={open} data-advisor-target="menu" data-testid="menu-medallion"
      onClick={() => { onOpen(); feel.select(); }}>
      <LineIcon name="menu" size={20} />
    </button>
  );
}

interface RowProps {
  icon: ReactNode; label: ReactNode; sub?: ReactNode; value?: ReactNode; onTap: () => void; className?: string; testid?: string; expanded?: boolean;
  /** Does its job at the tap and opens nothing, so it has no chevron. */
  acts?: boolean;
}

function Row({ icon, label, sub, value, onTap, className, testid, expanded, acts }: RowProps) {
  return (
    <li>
      <button type="button" className={`m-row${className ? ` ${className}` : ''}`} data-testid={testid} aria-expanded={expanded} onClick={onTap}>
        <span className="m-row-art m-emblem">{icon}</span>
        <span className="m-row-text"><span className="m-row-line"><b>{label}</b></span>{sub && <small>{sub}</small>}</span>
        {value != null && <span className="m-row-val">{value}</span>}
        {acts ? null : expanded === undefined ? <Icon name="ui-chevron-down" size={14} className="m-chev" />
          : <Icon name={expanded ? 'ui-chevron-up' : 'ui-chevron-down'} size={14} className="m-chev-v" />}
      </button>
    </li>
  );
}

const line = (name: LineIconName) => <LineIcon name={name} />;

export function MenuSheet({ onClose, onDialog, onLoadFile }: { onClose: () => void; onDialog: (which: MenuDialog) => void; onLoadFile: () => void }) {
  const view = useGame((s) => s.views?.[s.seat]);
  const kind = useGame((s) => s.client?.kind);
  const net = useGame((s) => (s.client?.kind === 'remote' ? s.net : null));
  const hostHere = !!net?.status.is_local;
  // God view has no Research medallion, so the menu is its way in (as on desktop).
  const godView = useGame(isGodView);
  const watching = useGame((s) => s.observer.active);
  const readOnly = useGame(isReadOnlyObserver);
  const pausable = useGame(canPause);
  const liveFeedbackEnabled = useGame((s) => s.liveFeedbackEnabled);
  const setLiveFeedbackEnabled = useGame((s) => s.setLiveFeedbackEnabled);
  const hash = useGame((s) => s.lastHash);
  const accountNow = useAccount();
  const { session } = accountNow;
  const syncState = shownSync(accountNow);
  const [moreOpen, setMoreOpen] = useState(false);
  const [armed, setArmed] = useState(false);
  const disarm = useRef<number | undefined>(undefined);
  const armedAt = useRef(0);
  const lastMore = useRef<HTMLLIElement>(null);
  // The earliest turn Load an earlier turn can go back to, so its line says what is true in this game.
  const [earliest, setEarliest] = useState<number | null | undefined>(undefined);
  const turnNow = view?.turn;
  useEffect(() => () => window.clearTimeout(disarm.current), []);
  useEffect(() => {
    const close = (e: KeyboardEvent) => { if (e.key === 'Escape') onClose(); };
    window.addEventListener('keydown', close);
    return () => window.removeEventListener('keydown', close);
  }, [onClose]);
  useEffect(() => {
    if (kind !== 'wasm' || turnNow === undefined || turnNow < 2) return;
    let live = true;
    void listCampaignTurns(currentCampaign()).then((list) => {
      const turns = list.map((t) => t.turn).filter((t) => t < turnNow);
      if (live) setEarliest(turns.length ? Math.min(...turns) : null);
    }).catch(() => { if (live) setEarliest(null); });
    return () => { live = false; };
  }, [kind, turnNow]);
  useEffect(() => { if (moreOpen) lastMore.current?.scrollIntoView?.({ block: 'nearest' }); }, [moreOpen]);
  if (!view) return null;

  const s = useGame.getState;
  const room = kind === 'remote' && hostHere ? hostedRoomId() : null;
  const listed = room ? listedRoomName(room) : null;
  const signedIn = !!session && accountsEnabled();
  const { rows, more } = menuRows({
    kind, hostHere, finished: view.finished, turn: view.turn, godView, watching, accounts: accountsEnabled(), listed: !!listed, hash: !!hash, pause: pausable, ask: !readOnly && !view.finished, feedback: canSendFeedback(),
    liveFeedback: !readOnly && (kind !== 'remote' || hostHere) && speechRecognitionSupported(),
  });
  // God view is nobody's: no empire's name or portrait in the head.
  const faction = godView ? undefined : view.players.find((p) => p.id === view.me)?.faction;
  const portrait = faction ? leaderPortraitUrl(faction, true) : null;
  const large = faction ? leaderPortraitUrl(faction) : null;
  const cities = view.cities.filter((c) => c.owner === view.me).length;
  const go = (then: () => void) => () => { onClose(); then(); feel.select(); };
  const dialog = (which: MenuDialog) => () => { onDialog(which); feel.select(); };
  const fail = (e: unknown) => s().set({ error: String(e) });
  const owned = getCampaignOwner(currentCampaign()) === session?.account.id;
  const account = accountRow(signedIn, owned, syncState);
  const moreLabel: Record<MoreRowId, string> = { load: 'Load from file', history: 'Export game history' };

  const row = (id: MenuRowId): ReactNode => {
    switch (id) {
      case 'pause': return isPaused(net)
        ? <Row key={id} acts testid="menu-pause" icon={line('play')} label="Resume the game" sub="For every player" onTap={go(() => setPaused(false))} />
        : <Row key={id} acts testid="menu-pause" icon={line('pause')} label="Pause the game" sub="For every player" onTap={go(() => setPaused(true))} />;
      case 'settings': return <Row key={id} testid="menu-settings" icon={line('settings')} label="Settings" sub="Sound, advisor, display" onTap={dialog('settings')} />;
      case 'liveFeedback': return <Row key={id} testid="menu-live-feedback" icon={line('mic')} label="Live game feedback"
        sub="Voice notes saved with this game" value={liveFeedbackEnabled ? 'On' : 'Off'}
        onTap={go(() => setLiveFeedbackEnabled(!liveFeedbackEnabled))} />;
      case 'account': return <Row key={id} testid="menu-account" icon={line('account')} label={account.label} sub={account.sub} onTap={dialog('account')} />;
      case 'ask': return <Row key={id} testid="menu-ask" icon={line('guide')} label="Ask a question" sub="Answers from your own game" onTap={go(() => requestAnimationFrame(openAsk))} />;
      case 'guide': return <Row key={id} testid="menu-guide" icon={line('guide')} label="How to Play" sub="The rulebook" onTap={go(openGuide)} />;
      case 'feedback': return <Row key={id} testid="menu-feedback" icon={line('feedback')} label="Send feedback" sub="Ideas and problems, posted publicly" onTap={dialog('feedback')} />;
      case 'research': return <Row key={id} icon={<Icon name="milestone-six-techs" size={20} />} label="Research" sub={`${possessiveOf(empireOfPlayer(view, view.me))} technologies`} onTap={go(() => s().set({ techOpen: true }))} />;
      case 'cities': return <Row key={id} testid="menu-cities" icon={<Icon name="city" size={20} />} label="Cities" sub={readOnly ? 'Cities and army' : 'Your cities and army'} value={cities} onTap={go(() => s().set({ citiesOpen: true }))} />;
      case 'earlier': return <Row key={id} testid="menu-earlier" icon={line('earlier')} label="Load an earlier turn" sub={earliest === undefined ? null : earliest === null ? 'None saved yet' : `Back as far as turn ${earliest}`} onTap={dialog('earlier')} />;
      case 'save': return <Row key={id} testid="menu-save" icon={line('save')} label="Save to file" onTap={go(saveGameToFile)} />;
      case 'saveHosted': return <Row key={id} testid="menu-save" icon={line('save')} label="Save to file" sub="To host this game again later" onTap={go(() => void saveHostedGameToFile())} />;
      case 'listed': return <li key={id}><div className="m-row" data-testid="menu-listed">
        <span className="m-row-art m-emblem">{line('listed')}</span>
        <span className="m-row-text"><span className="m-row-line">Listed as <b>“{listed}”</b></span><small>The name players see in the game list</small></span>
      </div></li>;
      case 'more': return <li key={id} className="m-menu-more" ref={lastMore}>
        <ul className="m-rows">
          <Row icon={line('more')} className="quiet" testid="menu-more" label="More" expanded={moreOpen}
            sub={moreOpen || !more.length ? null : more.map((m) => moreLabel[m]).join(', ')} onTap={() => setMoreOpen(!moreOpen)} />
          {moreOpen && more.map((m) => <Row key={m} icon={line(m)} label={moreLabel[m]} testid={`menu-${m}`}
            sub={m === 'load' ? 'Opens in place of this game' : 'A record for bug reports'}
            onTap={m === 'load'
              ? go(onLoadFile)
              : go(() => void exportRetainedHistories(s().client?.archive?.()).catch(fail))} />)}
        </ul>
        {moreOpen && (hash || kind === 'remote') && <p className="m-menu-state">{kind === 'remote' && 'Online game'}{kind === 'remote' && hash && ' · '}{hash && <span className="mono">Check code {hash.slice(0, 10)}…</span>}</p>}
      </li>;
      case 'exit': return <Row key={id} testid="menu-exit" className="quiet" icon={line('exit')} label="Exit to title" onTap={go(() => s().goto('title'))} />;
      case 'leave': return <Row key={id} testid="menu-leave" className="quiet" icon={line('exit')} label="Leave the game" sub="Frees your seat" onTap={go(() => s().leaveOnline())} />;
      case 'close': return <Row key={id} testid="menu-close" className="quiet" icon={line('exit')} label="Close the game" onTap={go(() => s().leaveOnline())} />;
      case 'end': return <Row key={id} testid="menu-end" className={`quiet${armed ? ' armed' : ''}`} icon={line('exit')}
        label={armed ? 'Tap again to end the game' : kind === 'remote' ? 'End the game for everyone' : 'End game'}
        sub={armed ? 'Nobody wins, and it cannot be resumed.' : kind === 'remote' ? 'Everyone sees the game report' : 'See the game report'}
        onTap={() => {
          // Ending a game asks first, as the desktop menu does: here the first tap arms it, the second ends it.
          if (!armed) { setArmed(true); armedAt.current = performance.now(); feel.select(); window.clearTimeout(disarm.current); disarm.current = window.setTimeout(() => setArmed(false), 4000); return; }
          // The second half of a double tap is not an answer.
          if (performance.now() - armedAt.current < 350) return;
          onClose(); s().endGame(); feel.commit();
        }} />;
    }
  };

  return <>
    <div className="m-dim" aria-hidden="true" onClick={onClose} />
    <section className="m-fl m-sheet m-menu-sheet" role="dialog" aria-label="Menu" data-testid="menu-sheet" data-game-overlay="">
      <header className="m-menu-head">
        {portrait ? <img className="m-menu-portrait" src={portrait} srcSet={large && large !== portrait ? `${portrait} 112w, ${large} 360w` : undefined} sizes="52px" alt="" width={52} height={52} draggable={false} />
          : !godView && <span className="m-menu-portrait" />}
        <span className="m-menu-who">
          <h2>{godView ? 'God view' : faction ? factionName(faction) : 'Menu'}</h2>
          <span className="m-mut">Turn {endTurn(view)} · {calendarLabel(endTurn(view))}</span>
          <span className="m-mut" data-testid="menu-kept">{net ? onlineLine(connectionWord(net), hostHere) : watching ? WATCHED_LINE : keptLine(signedIn, owned, syncState)}</span>
        </span>
        <button type="button" className="m-x" aria-label="Close menu" onClick={onClose}><Icon name="ui-cross" size={16} /></button>
      </header>
      <div className="m-sheet-body">
        <ul className="m-rows">{rows.map(row)}</ul>
      </div>
    </section>
  </>;
}
