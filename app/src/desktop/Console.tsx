// The console along the foot: the minimap's fixed corner, this turn's decisions as chips, and the turn block, the one
// primary on Return (docs/design/desktop-native/02-spec.md, section 5).
import type { ReactNode } from 'react';
import { connectionWord, turnHeld } from '../connectionWords';
import { endTurn } from '../gameOutcome';
import { CALENDAR_NOTE, calendarLabel, effectiveTurnLimit } from '../data';
import { counted } from '../plural';
import { nextWords } from '../decisionWords';
import { isPaused } from '../pause';
import { feel } from '../feel';
import { useGame } from '../store';
import { nextStep, pendingDecisions, type PendingDecision } from '../turnFlow';
import { readyAndPass, requestReady } from '../turnReady';
import type { PlayerView } from '../types';
import { openShortPayment } from '../openPayment';
import { shortPayments } from '../peacePayments';
import { shortAmount, shortReason } from '../market';
import { openMarket, shortPurchases } from '../marketAlerts';
import { openTrade, undeliveredTrades, undeliveredWhy } from '../undelivered';
import { openReportAt, urgentNews } from '../urgentNews';
import { Glyph } from '../ui/glyph';
import { Kbd } from '../ui/index';

/** The turn limit joins the turn number only this close to it. */
const FINAL_TURNS = 25;
const CHIPS = 3;
const KIND: Record<PendingDecision['kind'], string> = { unit: 'Unit', air: 'Aircraft', promotion: 'Promote', city: 'Production', research: 'Research', freeTechs: 'Research', diplomacy: 'Diplomacy', siege: 'Under attack', treasury: 'Out of Gold' };
const keyOf = (d: PendingDecision) => `${d.kind}-${'id' in d ? d.id : 'action' in d ? d.action : ''}`;

/** What the turn still waits for, in the order Return walks it, and the one the turn block names. */
function useTurn(view: PlayerView) {
  const seat = useGame((s) => s.seat);
  const humans = useGame((s) => s.humans);
  const orders = useGame((s) => s.orders);
  const errors = useGame((s) => s.errors);
  const selection = useGame((s) => s.selection);
  const siegeSeen = useGame((s) => s.siegeSeen);
  const airHeld = useGame((s) => s.airHeld);
  const report = useGame((s) => s.report);
  // An eliminated seat never gets the frame (GameScreen keeps observers on the older layout).
  const decisions = pendingDecisions(view, orders[seat] ?? [], errors[seat] ?? [], { humans, orders, errors, siegeSeen, airHeld, seat, report, selection });
  // The turn block names what a click on it opens: the store's own rule (`nextStep`). The Return key still walks the
  // whole list, so it can differ when this label wraps (issue 2076).
  const { next, wrap } = nextStep(decisions, selection, view);
  const words = (d: PendingDecision) => nextWords(view, d, undefined);
  return { seat, decisions, next, wrap, words };
}
type Turn = ReturnType<typeof useTurn>;

/** The middle of the console with nothing selected: the first decisions as chips, then the way to the full list. */
function ThisTurn({ view, turn, tools, onOpenList }: { view: PlayerView; turn: Turn; tools: ReactNode; onOpenList: () => void }) {
  const { decisions, next, words } = turn;
  const ready = useGame((s) => !!s.ready[s.seat]);
  // The host takes Ready back when it loses a player, so a dropped one is not told they are ready.
  const connected = useGame((s) => s.client?.kind !== 'remote' || s.net?.conn === 'open');
  const busy = useGame((s) => !!s.busy);
  // Goods a deal promises that don't arrive (#3695): no decision, so Return never stops here, but always in view.
  const trades = undeliveredTrades(view), cut = trades[0];
  // So is a Peace payment that fell short (#4506).
  const unpaid = shortPayments(view)[0];
  // So is a purchase at the world market that will be cut short (#4202).
  const seat = useGame((s) => s.seat);
  const orders = useGame((s) => s.orders[seat]);
  const errors = useGame((s) => s.errors[seat]);
  const market = shortPurchases(view, orders ?? [], errors ?? []), less = market[0];
  // News that needs the player and has no card of its own (#4132), named here because the report stays closed.
  const news = urgentNews(useGame((s) => s.report), turn.seat), first = news[0];
  // Beside two or more alerts the link to the rest of the news gives way: See why opens the same report.
  const second = unpaid && (cut || less) ? undefined : news[1];
  const shown = Math.max(1, CHIPS - (cut ? 1 : 0) - (unpaid ? 1 : 0) - (less ? 1 : 0) - (first ? 1 : 0) - (second ? 1 : 0));
  const more = decisions.length - shown;
  // An estimate, short enough to leave the material's name room: "≈41 of 100 Machines".
  const short = less && (market.length > 1 ? `${market.length} market orders` : `${shortAmount(less)} ${less.order.kind}`);
  // The row is full: where it is narrow, the links that a chip repeats give up their place (desktop.css).
  const alerts = [cut, unpaid, less].filter(Boolean).length;
  const full = !!second || alerts > 2 || (!!first && alerts > 0);
  return (
    <div className={`d-mid${full ? ' full' : ''}${alerts > 2 ? ' packed' : ''}`}>
      <div className="d-chips" data-pending-decisions={decisions.length}>
        {decisions.slice(0, shown).map((d) => {
          const w = words(d);
          // A chip says what kind of decision it is, in a word or two.
          const kind = d.kind === 'unit' && d.issue ? 'Fix order' : d.kind === 'siege' && d.occupied ? 'Occupied' : KIND[d.kind];
          return (
            <button key={keyOf(d)} type="button" className={`d-chip${d === next ? ' on' : ''}${d.kind === 'siege' || d.kind === 'treasury' ? ' alarm' : ''}`} title={w.what.toLowerCase().includes(kind.toLowerCase()) ? w.what : `${kind}: ${w.what}`} disabled={busy || ready}
              onClick={() => { useGame.getState().openDecision(d); feel.select(); }}>
              {w.art ? <img src={w.art} alt="" width={32} height={32} draggable={false} /> : <span className="d-chip-art"><Glyph name={w.icon ?? 'mark-move'} size={w.icon?.startsWith('treaty-') ? 28 : 20} /></span>}
              <span><small>{kind}</small><b>{w.what}</b></span>
            </button>
          );
        })}
        {cut && <button type="button" className="d-chip alarm" data-testid="desk-trade-alert" title={trades.map((t) => undeliveredWhy(view, t)).join(' ')} onClick={() => openTrade(cut.team)}>
          <span className="d-chip-art"><Glyph name="ui-alert" size={20} /></span>
          <span><small>Not arriving</small><b>{cut.goods[0]}{trades.length + cut.goods.length > 2 && ` +${trades.reduce((n, t) => n + t.goods.length, 0) - 1}`}</b></span>
        </button>}
        {unpaid && <button type="button" className="d-chip alarm" data-testid="desk-payment-alert" title={`${unpaid.title}. ${unpaid.text}`} onClick={() => openShortPayment(unpaid)}>
          <span className="d-chip-art"><Glyph name="ui-alert" size={20} /></span>
          <span><small>Payment short</small><b>{unpaid.title}</b></span>
        </button>}
        {less && <button type="button" className="d-chip alarm" data-testid="desk-market-alert" aria-label={`Cut short: ${short}`} title={market.map(shortReason).join(' ')} onClick={() => openMarket(less.order.kind)}>
          <span className="d-chip-art"><Glyph name="ui-alert" size={20} /></span>
          <span><small>Cut short</small><b>{short!.replace('about ', '≈').replace(' of ', '\u00a0of\u00a0')}</b></span>
        </button>}
        {first && <span className="d-news"><button type="button" className={`d-chip${first.tone === 'bad' ? ' alarm' : ''}`} data-testid="desk-urgent-news" title={first.text} onClick={() => openReportAt(first)}>
          <span className="d-chip-art"><Glyph name="ui-alert" size={20} /></span>
          <span><small>Last turn · See why</small><b>{first.urgent!.label}</b></span>
        </button>
        {second && <button type="button" className="d-more" data-testid="desk-urgent-more" aria-label={`${news.length - 1} more from last turn: open the turn report`} onClick={() => openReportAt(second)}>{news.length - 1} more in report</button>}</span>}
        {more > 0 && <button type="button" className="d-more" aria-label={`${more} more: open the list`} onClick={onOpenList}>{more} more</button>}
        {decisions.length === 0 && !view.finished && <p className="d-quiet">{ready && connected ? 'You are ready.' : 'Nothing is waiting for you.'}</p>}
      </div>
      <div className="d-tools">
        {tools}
        <button type="button" className="d-link" data-testid="desk-this-turn" onClick={onOpenList}>This Turn</button>
      </div>
    </div>
  );
}

/** The ink block at the right end: the turn's next step, or End turn when nothing is left. */
function TurnBlock({ view, turn, extra }: { view: PlayerView; turn: Turn; extra?: ReactNode }) {
  const { seat, decisions, next, wrap, words } = turn;
  const ready = useGame((s) => !!s.ready[s.seat]);
  const busy = useGame((s) => !!s.busy);
  const resolvingToEnd = useGame((s) => s.resolvingToEnd);
  const net = useGame((s) => (s.client?.kind === 'remote' ? s.net : null));
  const solo = useGame((s) => s.client?.kind !== 'remote' && s.humans.length === 1);
  const disconnected = !!net && net.conn !== 'open';
  const held = !!net && !view.finished && turnHeld(net, !!next && !ready);
  const waiting = (net?.seats ?? []).filter((x) => x.seat !== net?.mySeat && !x.ready && view.players.find((p) => p.id === x.player)?.alive !== false).map((x) => x.name);
  const clock = net && !view.finished && net.turnSecondsLeft != null
    ? disconnected ? '—' : `${Math.floor(net.turnSecondsLeft / 60)}:${String(net.turnSecondsLeft % 60).padStart(2, '0')}` : null;
  const last = effectiveTurnLimit(view.turn_limit);

  let top: ReactNode, what: string, act: () => void, target: string | undefined, disabled = busy || held, label: string | undefined;
  if (view.finished) {
    top = 'Game over'; what = 'Game report'; act = () => useGame.getState().openGameReport(); disabled = busy || !view.history;
  } else if (held) {
    top = null; what = connectionWord(net); act = () => {};
  } else if (ready) {
    top = isPaused(net) ? 'Game paused' : waiting.length ? `Waiting for ${waiting.join(', ')}…` : 'Resolving…'; what = 'Keep planning'; act = () => requestReady(seat);
  } else if (next) {
    const w = words(next), at = decisions.indexOf(next) + 1;
    top = <><span>{w.kicker}</span><span>{at} of {decisions.length} <Kbd>Return</Kbd></span></>;
    what = w.what; target = 'turn-next';
    // The advisor names the block by this label: a bare city name would read as the city on the map.
    label = `Next decision: ${w.kicker === 'Next' ? w.what : `${w.what} (${w.kicker.charAt(0).toLowerCase()}${w.kicker.slice(1)})`}`;
    act = () => { useGame.getState().nextDecision(wrap); feel.select(); };
  } else {
    top = <span>All done <Kbd>Return</Kbd></span>; what = solo ? 'End turn' : 'Ready'; target = 'turn-end'; act = readyAndPass; disabled = disabled || resolvingToEnd;
  }
  const shownTurn = endTurn(view);
  const left = Math.max(0, last - shownTurn);
  const dateTip = view.continued_after_victory ? `After victory, VP and the turn limit no longer end play. ${CALENDAR_NOTE}`
    : `${counted(left, 'turn')} until turn ${last}, when the most VP wins, among teams that have fought a rival. ${CALENDAR_NOTE}`;
  const early = !!next && !ready && !view.finished;
  return (
    <div className={`d-turnbox${ready ? ' waiting' : ''}${held ? ' off' : ''}`}>
      <button type="button" className="d-turn" data-testid="desk-turn-block" data-advisor-target={target} aria-label={label} disabled={disabled} onClick={act}>
        {top && <small className="d-turn-top">{top}</small>}
        <b>{what}</b>
        <span className="d-turn-date" title={dateTip}>
          <span data-testid="turn-year">{calendarLabel(shownTurn)}</span> · Turn <span data-testid="turn-number">{shownTurn}</span>
          {!view.continued_after_victory && left <= FINAL_TURNS && <span data-testid="turn-of"> of {last}</span>}
          {view.continued_after_victory && <span data-testid="continued-badge"> · Post-victory</span>}
          {clock && <> · <span role="timer">{isPaused(net) && !disconnected ? 'Paused' : clock}</span></>}
        </span>
        {extra}
      </button>
      {/* Ending early stays one click away, under the block as it sits under today's turn button; it still asks first. */}
      {early && !held && <button type="button" className="d-anyway" disabled={busy || disconnected} onClick={readyAndPass}>{solo ? 'End turn anyway' : 'Ready anyway'}{!disconnected && <> <Kbd>Shift+Return</Kbd></>}</button>}
    </div>
  );
}

/** `tools` (the last report, Ping) and `turnExtra` (the training line) are still the game's own parts. */
export function Console({ view, tools, turnExtra, onOpenList }: { view: PlayerView; tools: ReactNode; turnExtra?: ReactNode; onOpenList: () => void }) {
  const turn = useTurn(view);
  return (
    <footer className="d-console d-chrome" data-overlay-slot="turn-dock">
      <div className="d-mini" aria-hidden="true" />
      <ThisTurn view={view} turn={turn} tools={tools} onOpenList={onOpenList} />
      <TurnBlock view={view} turn={turn} extra={turnExtra} />
    </footer>
  );
}
