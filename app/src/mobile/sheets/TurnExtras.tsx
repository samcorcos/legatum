// Rows This turn adds under the decisions (docs/design/phone-native/02-spec.md, section 9): the faction goal's action and,
// online, each player's seat. Each is the spec's row: a picture, three to six words with the subject in bold, a second
// line with where or the one fact that matters. The rules are shared with desktop (goalActionModel.ts, onlineSeats.ts).
import { useEffect, useRef, useState } from 'react';
import { leaderPortraitUrl } from '../../brand/ornaments';
import { awayLine, awayPlayers, type AwayPlayer } from '../../awayPlayers';
import { empireOfPlayer } from '../../empires';
import { feel } from '../../feel';
import { clearAction } from '../../goalActions';
import { goalRow } from '../../goalActionModel';
import { seatRows, type SeatRow } from '../../onlineSeats';
import { useGame } from '../../store';
import type { PendingDecision } from '../../turnFlow';
import type { PlayerView } from '../../types';
import { Icon } from '../../ui/index';
import { Portrait } from '../kit/Page';
import './turn.css';

const Emblem = ({ icon, done }: { icon: string; done?: boolean }) =>
  <span className={`m-row-art m-emblem${done ? ' good' : ''}`}><Icon name={icon} size={22} /></span>;

/**
 * The faction goal's one-time action as one row: a tap opens its plate (mobile/sheets/GoalPlate.tsx), where it is
 * ordered. Hidden while the goal is a decision row above it (the same tap, said once).
 */
export function GoalTurnRow({ view, decisions, onLeave }: { view: PlayerView; decisions: readonly PendingDecision[]; onLeave: () => void }) {
  const orders = useGame((s) => s.orders[s.seat]);
  const busy = useGame((s) => !!s.busy || !!s.ready[s.seat]);
  const row = goalRow(view, orders ?? []);
  if (!row || decisions.some((d) => d.kind === 'goal' && d.action !== 'Colonia')) return null;
  const seen = () => ({ goalDecisionSeen: { ...useGame.getState().goalDecisionSeen, [view.me]: true } });
  const vp = <span className="m-row-vp"> · +{row.vp} VP</span>;
  if (row.type === 'standing') {
    return <li data-testid="goal-row" data-goal-row="standing">
      <button type="button" className="m-row" onClick={() => { onLeave(); useGame.getState().jumpTo(row.at, true); feel.select(); }}>
        <Emblem icon={row.icon} done={row.held} />
        <span className="m-row-text"><span className="m-row-line"><b>{row.goalName}</b>{vp}</span><small>{row.line}</small></span>
        <Icon name="ui-chevron-down" size={14} className="m-chev" />
      </button>
    </li>;
  }
  if (row.type === 'retire') {
    const label = row.again ? 'Retire another veteran' : 'Retire a veteran';
    const sub = row.why ?? `${row.retired} of ${row.target} veterans retired`;
    if (row.unit === null) return <li data-testid="goal-row" data-goal-row="retire">
      <div className="m-row"><Emblem icon={row.icon} /><span className="m-row-text"><span className="m-row-line"><b>{row.goalName}</b>{vp}</span><small>{sub}</small></span></div>
    </li>;
    const unit = row.unit;
    return <li data-testid="goal-row" data-goal-row="retire">
      <button type="button" className="m-row" disabled={busy} onClick={() => { onLeave(); useGame.getState().set({ ...seen(), goalDialog: 'RetireVeteran', goalDialogUnit: unit }); feel.select(); }}>
        <Emblem icon={row.icon} />
        <span className="m-row-text"><span className="m-row-line"><b>{label}</b>{vp}</span><small>{row.retired} of {row.target} veterans retired</small></span>
        <Icon name="ui-chevron-down" size={14} className="m-chev" />
      </button>
    </li>;
  }
  if (row.ordered) {
    return <li data-testid="goal-row" data-goal-row="ordered">
      <div className="m-row">
        <Emblem icon={row.icon} done />
        <span className="m-row-text"><span className="m-row-line"><b>{row.label}</b> ordered</span><small>Happens when the turn ends</small></span>
        <button type="button" className="m-x" aria-label="Cancel the order" disabled={busy}
          onClick={() => { useGame.getState().editOrders((o) => clearAction(o, row.kind)); feel.select(); }}><Icon name="ui-cross" size={14} /></button>
      </div>
    </li>;
  }
  const scores = row.scores ? vp : null;
  if (row.why) {
    return <li data-testid="goal-row" data-goal-row="blocked">
      <div className="m-row"><Emblem icon={row.icon} /><span className="m-row-text"><span className="m-row-line"><b>{row.label}</b>{scores}</span><small>{row.why}</small></span></div>
    </li>;
  }
  return <li data-testid="goal-row" data-goal-row="action">
    <button type="button" className="m-row" disabled={busy} onClick={() => { onLeave(); useGame.getState().set({ ...seen(), goalDialog: row.dialog }); feel.select(); }}>
      <Emblem icon={row.icon} />
      <span className="m-row-text"><span className="m-row-line"><b>{row.label}</b>{scores}</span><small>{row.progress ?? `${row.goalName}: your faction goal`}</small></span>
      <Icon name="ui-chevron-down" size={14} className="m-chev" />
    </button>
  </li>;
}

/** A seat's second line: its empire, its connection and its orders this turn. */
export function seatLine(row: SeatRow, view: PlayerView): string {
  const empire = view.players.some((p) => p.id === row.player) ? empireOfPlayer(view, row.player) : null;
  const conn = row.me ? (row.connected ? row.ownName : row.conn) : row.conn;
  return [empire, conn, `${row.orders} ${row.orders === 1 ? 'order' : 'orders'}`].filter(Boolean).join(' · ');
}

/** The host's admin action on a seat, asked by a second tap (the first names what the second does). */
function SeatAction({ row, onDo, disabled }: { row: SeatRow; onDo: () => void; disabled: boolean }) {
  const [armed, setArmed] = useState(false);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const open = row.canOpen;
  const label = armed ? 'Tap again' : open ? 'Open seat' : 'Remove';
  return <button type="button" className={`m-link m-seat-act${open ? '' : ' m-danger'}${armed ? ' armed' : ''}`} disabled={disabled}
    aria-label={armed ? (open ? `Tap again to let another device take ${row.name}'s seat` : `Tap again to remove ${row.name}`) : open ? `Open ${row.name}'s seat` : `Remove ${row.name}`}
    onClick={() => {
      if (!armed) { setArmed(true); feel.select(); window.clearTimeout(timer.current); timer.current = window.setTimeout(() => setArmed(false), 4000); return; }
      setArmed(false); onDo(); feel.commit();
    }}>{label}</button>;
}

/** Online: every player's seat, yours first as the relay lists them, with whether each is ready or away. */
export function SeatRows({ view }: { view: PlayerView }) {
  const net = useGame((s) => (s.client?.kind === 'remote' ? s.net : null));
  const ready = useGame((s) => !!s.ready[s.seat]);
  const orders = useGame((s) => s.orders[s.seat]?.length ?? 0);
  if (!net) return null;
  const rows = seatRows(net, view, ready, orders);
  if (!rows.length) return null;
  const s = useGame.getState();
  return <>
    <h3 className="m-sec">Players</h3>
    <ul className="m-rows" aria-label="Players">{rows.map((r) => {
      const away = r.status.startsWith('Away');
      return <li key={r.seat} data-testid={`online-seat-${r.seat}`}>
        <div className={`m-row m-seat${r.me ? ' me' : ''}`}>
          <Portrait url={r.faction ? leaderPortraitUrl(r.faction) : null} size={40} className="m-row-art" />
          <span className="m-row-text">
            <span className="m-row-line"><b>{r.name}</b> <span className={`m-seat-status${r.ready ? ' ready' : ''}${away ? ' away' : ''}`}>{r.ready && <Icon name="ui-check" size={12} />}{r.status}</span></span>
            <small>{seatLine(r, view)}</small>
          </span>
          {(r.canOpen || r.canRemove) && <SeatAction row={r} disabled={net.conn !== 'open'} onDo={() => (r.canOpen ? s.releaseOnlineSeat(r.seat) : s.removeOnlinePlayer(r.seat))} />}
        </div>
      </li>;
    })}</ul>
  </>;
}

/**
 * Online: who is away, as a plaque on the supply rail (the map is never silent about a player who dropped). A tap opens
 * This turn, where each seat is a row. The desktop's floating banner does not fit a phone.
 */
export function AwayPlaque({ onOpen }: { onOpen: () => void }) {
  const key = useGame((s) => JSON.stringify(awayPlayers(s)));
  const away = JSON.parse(key) as AwayPlayer[];
  if (!away.length) return null;
  const label = away.length === 1 ? `${away[0]!.name} away` : `${away.length} players away`;
  return <button type="button" className="stat m-away" data-testid="away-plaque" aria-label={`${awayLine(away, 'until')} Tap to see the players.`}
    onClick={() => { onOpen(); feel.select(); }}>
    <i className="m-away-dot" aria-hidden="true" />{label}
  </button>;
}
