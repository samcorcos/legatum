import { useEffect, useRef } from 'react';
import { useGame } from '../store';
import { keptSeat, rememberSeat, rememberedSeatFor, serverBase } from '../remote';
import { FACTION_GOAL, FACTION_INFO, factionGoalTerms, factionGoalVp } from '../data';
import { FACTION_SHEETS } from '../factionSheets';
import { colorFactions, factionColor } from '../theme';
import { missionTree, useMissionTree } from '../missions/catalog';
import { FactionMark } from '../ui/bits';
import { HexBackdrop } from './HexBackdrop';
import { ReclaimSeatButton } from '../ui/ReclaimSeatButton';
import { JoinCodeField } from '../ui/JoinCodeField';

/** Explicit UI phase for the Join screen. */
export type JoinUiPhase =
  | { kind: 'loading' }
  | { kind: 'ready' };

/** An online game: pick which human seat this browser plays. */
export function JoinScreen() {
  const net = useGame((s) => s.net);
  const exitToTitle = useGame((s) => s.exitToTitle);
  const joinSeat = useGame((s) => s.joinSeat);
  const refresh = useGame((s) => s.refreshStatus);
  const busy = useGame((s) => s.busy);
  const error = useGame((s) => s.error);
  const codeText = useGame((s) => s.joinCodeText);
  const placed = useRef<{ key: string; seats: number[] }>({ key: '', seats: [] });
  useEffect(() => {
    refresh();
    const t = setInterval(() => refresh(), 2500);
    return () => clearInterval(t);
  }, [refresh]);
  // A game under way under the old scoring keeps its goals; every new game plays missions.
  const missions = !net?.status.has_game || !!net.status.missions;
  // Draws again once the engine's words are in.
  useMissionTree(missions ? net?.status.seats[0]?.faction : undefined);
  const phase: JoinUiPhase = net ? { kind: 'ready' } : { kind: 'loading' };
  if (phase.kind === 'loading' || !net) {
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
          {error && <div className="toast bad inline" role="alert">{error}</div>}
          <div className="waiting-host staging-wait">
            <div className="spinner" />
            Connecting to the game…
          </div>
        </div>
      </div>
    );
  }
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
  // This device's own seat.
  const own = seats.find((s) => mine?.seat === s.seat && !!mine.token && !mine.roomId);
  // Taking it back needs no private code, unless the host has opened it to anyone since.
  const held = !!own && own.reserved !== false;
  // Seat 0 is the host's own: a guest is always refused it, even before the host has taken it.
  const isHost = (s: typeof seats[number]) => s.seat === 0 && !net.status.is_local;
  const isReserved = (s: typeof seats[number]) => !!s.reserved && s !== own && !net.status.is_local;
  const isShut = (s: typeof seats[number]) => isHost(s) || isReserved(s);
  const noneOpen = seats.every(isShut);
  // The host can open only a seat nobody is playing.
  const hostCanOpen = seats.some((s) => !isHost(s) && !s.connected);
  // This device's own seat first, then the open ones: on a phone they could be two screens down. A seat someone takes
  // keeps its place while others are open, so the cards a guest can press don't move.
  const key = `${own?.seat}|${noneOpen}|${seats.length}`;
  if (placed.current.key !== key) {
    const rank = (s: typeof seats[number]) => s === own ? 0 : isShut(s) ? 2 : 1;
    placed.current = { key, seats: [...seats].sort((a, b) => rank(a) - rank(b)).map((s) => seats.indexOf(s)) };
  }
  const listed = placed.current.seats.flatMap((i) => seats[i] ?? []);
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
          {own ? own.connected ? 'Take over your seat to play here.' : 'Rejoin your seat to keep playing.' : noneOpen ? hostCanOpen ? 'No seat is open. Ask the host to open one.' : 'Every seat is taken.' : 'Pick a seat to command that empire.'} Turn {net.status.turn} is being planned.
        </p>
        {net.locked && !noneOpen && <JoinCodeField optional={held} />}
        {error && <div className="toast bad inline" role="alert">{error}</div>}
        <div className="join-seats">
          {listed.map((s) => {
            const info = FACTION_INFO[s.faction];
            const { pairs } = FACTION_SHEETS[s.faction];
            // The goal in the people picker's short form: its name and what it pays. The full rule is in the game.
            const goal = !missions && factionGoalVp(s.faction) > 0 && `${FACTION_GOAL[s.faction].name} · ${factionGoalTerms(s.faction)}`;
            const wasMine = s === own;
            const needsCode = !!net.locked && !codeText && !(wasMine && held);
            const reserved = isReserved(s);
            const host = isHost(s);
            const slotColor = colored[seats.indexOf(s)];
            return (
              <button
                key={s.seat}
                className={`join-seat ${host || reserved ? 'shut' : ''} ${wasMine && !needsCode ? 'mine' : ''}`}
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
                  {([['Strength', pairs.find((p) => p.strength)?.strength], ['Price', pairs.find((p) => p.price)?.price], ['Goal', goal], ['Missions', missions && missionTree(s.faction)?.title]] as const).map(([label, text]) =>
                    text && <div key={label}><b>{label}:</b> {text}</div>)}
                </div>
                <div className="join-status">
                  <span className={`conn-dot ${s.connected ? 'on' : ''}`} />
                  {host ? 'Host' : s.connected ? wasMine ? 'Your seat, in use right now' : 'In use' : reserved ? 'Reserved' : wasMine ? 'Your seat' : 'Open'}
                </div>
                {/* A seat in use has nothing to say here, but keeps the line: the cards below must not move up under a finger. */}
                {!host && <div className="join-cta">{reserved ? s.connected ? '\u00a0' : 'Ask the host to open this seat' : s.connected ? 'Take over' : `${wasMine ? 'Rejoin' : 'Play'} as ${s.name}`}</div>}
              </button>
            );
          })}
        </div>
        <ReclaimSeatButton />
      </div>
    </div>
  );
}
