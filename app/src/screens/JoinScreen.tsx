import { useEffect } from 'react';
import { useGame } from '../store';
import { keptSeat, rememberSeat, rememberedSeatFor, serverBase } from '../remote';
import { FACTION_GOAL, FACTION_INFO, factionGoalTerms, factionGoalVp } from '../data';
import { FACTION_SHEETS } from '../factionSheets';
import { colorFactions, factionColor } from '../theme';
import { FactionMark } from '../ui/bits';
import { HexBackdrop } from './HexBackdrop';
import { ReclaimSeatButton } from '../ui/ReclaimSeatButton';
import { JoinCodeField } from '../ui/JoinCodeField';

/** An online game: pick which human seat this browser plays. */
export function JoinScreen() {
  const net = useGame((s) => s.net);
  const exitToTitle = useGame((s) => s.exitToTitle);
  const joinSeat = useGame((s) => s.joinSeat);
  const refresh = useGame((s) => s.refreshStatus);
  const busy = useGame((s) => s.busy);
  const error = useGame((s) => s.error);
  const codeText = useGame((s) => s.joinCodeText);
  useEffect(() => {
    refresh();
    const t = setInterval(() => refresh(), 2500);
    return () => clearInterval(t);
  }, [refresh]);
  if (!net) return null;
  // This tab's seat, or else the seat this device held before a restart or a closed tab.
  const saved = rememberedSeatFor(serverBase());
  const kept = saved ? null : keptSeat(serverBase());
  const mine = saved ?? (kept && { seat: kept.seat, name: kept.name, gameId: null, token: kept.token });
  const join = (seat: number, name: string) => {
    // Taking back a kept seat proves it with the kept credential, as a reload does.
    if (kept && kept.seat === seat) rememberSeat({ seat, name: kept.name, gameId: null, token: kept.token, room: kept.room });
    joinSeat(seat, name);
  };
  const seats = net.status.seats;
  const colored = colorFactions(seats.map((s) => s.faction));
  // This device's own seat, first in the list: on a phone it could be two screens down.
  const own = seats.find((s) => mine?.seat === s.seat && !!mine.token && !mine.roomId);
  // Taking it back needs no private code, unless the host has opened it to anyone since.
  const held = !!own && own.reserved !== false;
  // Seat 0 is the host's own: a guest never takes it.
  const isHost = (s: typeof seats[number]) => s.seat === 0 && !net.status.is_local && (s.connected || !!s.reserved);
  const isReserved = (s: typeof seats[number]) => !!s.reserved && s !== own && !net.status.is_local;
  const noneOpen = seats.every((s) => isHost(s) || isReserved(s));
  // The host can open only a seat nobody is playing.
  const hostCanOpen = seats.some((s) => !isHost(s) && !s.connected);
  const listed = own ? [own, ...seats.filter((s) => s !== own)] : seats;
  return (
    <div className="setup-screen">
      <HexBackdrop />
      <div className="setup-inner join">
        <div className="setup-top">
          <button className="btn quiet" onClick={exitToTitle}>
            ← Back
          </button>
          <h2>Choose your seat</h2>
          <div />
        </div>
        <p className="setup-lede">
          {own ? own.connected ? 'Take over your seat to play here.' : 'Rejoin your seat to keep playing.' : noneOpen ? hostCanOpen ? 'No seat is open. Ask the host to open one.' : 'Every seat is taken.' : 'Pick an open seat to command that empire.'} Turn {net.status.turn} is being planned.
        </p>
        {net.locked && !noneOpen && <JoinCodeField optional={held} />}
        {error && <div className="toast bad inline" role="alert">{error}</div>}
        <div className="join-seats">
          {listed.map((s) => {
            const info = FACTION_INFO[s.faction];
            const { pairs } = FACTION_SHEETS[s.faction];
            // The goal in the people picker's short form: its name and what it pays. The full rule is in the game.
            const goal = factionGoalVp(s.faction) > 0 && `${FACTION_GOAL[s.faction].name} · ${factionGoalTerms(s.faction)}`;
            const wasMine = s === own;
            const needsCode = !!net.locked && !codeText && !(wasMine && held);
            const reserved = isReserved(s);
            const host = isHost(s);
            const slotColor = colored[seats.indexOf(s)];
            return (
              <button
                key={s.seat}
                className={`join-seat ${s.connected ? 'taken' : ''} ${wasMine && !needsCode ? 'mine' : ''}`}
                style={{ ['--pc' as string]: slotColor ? factionColor(slotColor) : '#3a3f47' }}
                disabled={!!busy || host || reserved || needsCode}
                onClick={() => join(s.seat, s.name)}
              >
                <div className="join-top">
                  <FactionMark faction={s.faction} size={64} />
                  <div>
                    <div className="join-name">{s.name}</div>
                    <div className="faction-motto">{info.name} · {info.motto}</div>
                  </div>
                </div>
                <div className="join-rule">
                  {([['Strength', pairs.find((p) => p.strength)?.strength], ['Price', pairs.find((p) => p.price)?.price], ['Goal', goal]] as const).map(([label, text]) =>
                    text && <div key={label}><b>{label}:</b> {text}</div>)}
                </div>
                <div className="join-status">
                  <span className={`conn-dot ${s.connected ? 'on' : ''}`} />
                  {host ? 'Host' : s.connected ? wasMine ? 'Your seat, in use right now' : 'In use: someone is playing this seat right now' : reserved ? 'Reserved' : wasMine ? 'Your seat' : 'Open'}
                </div>
                {!host && !(reserved && s.connected) && <div className="join-cta">{reserved ? 'Ask the host to open this seat' : s.connected ? 'Take over' : `${wasMine ? 'Rejoin' : 'Play'} as ${s.name}`}</div>}
              </button>
            );
          })}
        </div>
        <ReclaimSeatButton />
      </div>
    </div>
  );
}
