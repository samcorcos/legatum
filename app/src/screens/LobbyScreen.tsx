// The game lobby: a staging room like any 4X's. A seats table (who plays, which
// faction, which team, how hard each AI plays), game settings and the victory targets beside it.
// Hosting a network game, the same screen is the room: every edit is
// sent to the server, and network players take the open seats and Ready up before the host starts.
import { useEffect, type ReactNode } from 'react';
import { warmOpeningFilm } from '../celebrate/openingFilm';
import { useMapDisplay } from '../platform/mapDisplay';
import { ReplaceGameDialog } from '../ui/ReplaceGameDialog';
import { factionColor } from '../theme';
import { Tip } from '../ui/Tip';
import { HexBackdrop } from './HexBackdrop';
import { activeCount, mapSizeLabel, slotColorFactions, teams, type Lobby, type LobbyMode } from '../lobby';
import { useLobbyFlow } from '../lobbyFlow';
import { RULES } from '../data';
import { blitzCardLines } from '../score';
import { HOLD_TURNS, turnsWord } from '../victoryHold';
import { Amount } from '../ui/Amounts';
import { Icon } from '../ui/bits';
import { SeatsTable } from './lobby/SeatsTable';
import { Settings } from './lobby/Settings';
import { HOST_AWAY } from '../platform/relayLobby';
import { hostedJoinCode, hostedRoomId } from '../net/hosting';
import { InviteCard } from '../ui/InviteCard';
import '../lobby.css';

const TITLES: Record<LobbyMode, string> = { solo: 'Single Player', host: 'Game room' };

/** The desktop setup and game room (a phone has its own: mobile/pregame/, chosen in App.tsx). */
export function LobbyScreen() {
  const { mode, phase, lobby, setLobby, shown, staging, room, blockers, busy, error, back, start, replacing, confirmReplace, cancelReplace } = useLobbyFlow();

  useEffect(() => {
    warmOpeningFilm();
    if (import.meta.env.VITE_LEGATUM_MAP_PREVIEW !== '1' || !useMapDisplay.getState().enabled) return;
    const ctrl = new AbortController();
    void import('../map/mapSurface').then((m) => m.warmMapSurface(ctrl.signal)).catch(() => {});
    return () => ctrl.abort();
  }, []);

  if (phase.kind === 'restoring' || !lobby || !shown) {
    return (
      <LobbyFrame title={TITLES[mode]} onBack={back} backDisabled={!!busy || phase.kind === 'closing'} error={error}>
        <div className="waiting-host staging-wait">
          <div className="spinner" />
          Restoring the game room…
        </div>
      </LobbyFrame>
    );
  }

  // The Start button lives in a dock below the scrolling lobby, never on top of its settings.
  const dock = (
    <>
      <div className="lobby-dock-status" role="status">
        {blockers.map((p) => (
          <div key={p} className="lobby-problem">
            {p}
          </div>
        ))}
      </div>
      <button className="btn big primary lobby-go" disabled={blockers.length > 0 || !!busy} onClick={start}>
        {busy ? busy : mode === 'host' && !room ? 'Host the game' : lobby.observer ? 'Watch AI vs AI' : 'Start game'}
        <span className="btn-sub">
          {lobby.blitz ? 'Blitz · ' : ''}{activeCount(lobby)} empires · {mapSizeLabel(lobby.mapSize).toLowerCase()} map
        </span>
      </button>
      {replacing && <ReplaceGameDialog saved={replacing} onCancel={cancelReplace} onStart={confirmReplace} />}
    </>
  );

  const invite = mode === 'host' && room && staging ? hostedRoomId() : null;
  return (
    <LobbyFrame
      title={TITLES[mode]}
      subtitle={mode === 'host' ? 'You are the host. Players who join take the Online player seats and choose their own faction.' : undefined}
      onBack={back} backDisabled={!!busy} error={error} dock={dock}
    >
      {/* Once the host's room is open, the first thing under the title is how friends find it, at every window size. */}
      {invite && <InviteCard room={invite} code={hostedJoinCode()} />}
      <div className="lobby-body">
        <SeatsTable lobby={lobby} shown={shown} onChange={setLobby} room={staging ? { state: staging, guest: false } : undefined} />
        <aside className="lobby-side">
          <Settings lobby={lobby} onChange={setLobby} />
          <Victory lobby={shown} />
        </aside>
      </div>
    </LobbyFrame>
  );
}

export function LobbyFrame({ title, subtitle, onBack, backDisabled = false, error, dock, children }: { title: string; subtitle?: string; onBack: () => void; backDisabled?: boolean; error: string | null; dock?: ReactNode; children: ReactNode }) {
  return (
    <div className="setup-screen lobby-screen">
      <HexBackdrop />
      <div className="lobby-inner">
        <div className="setup-top">
          <button className="btn quiet" onClick={onBack} disabled={backDisabled}>
            ← Back
          </button>
          <h2>{title}</h2>
          <div />
        </div>
        {subtitle && <p className="setup-lede lobby-role">{subtitle}</p>}
        {error === HOST_AWAY ? (
          <div className="toast bad inline host-away" role="status">
            <div>{error}</div>
            <div className="host-away-wait"><span className="spinner" /> Waiting for the host to come back…</div>
          </div>
        ) : error && <div className="toast bad inline" role="alert">{error}</div>}
        {children}
      </div>
      {dock && (
        <footer className="lobby-dock">
          <div className="lobby-dock-inner">{dock}</div>
        </footer>
      )}
    </div>
  );
}


export function Victory({ lobby }: { lobby: Lobby }) {
  const ts = teams(lobby);
  const colored = slotColorFactions(lobby);
  const firstTeam = ts[0];
  const uniform = !!firstTeam && ts.every((t) => t.target === firstTeam.target);
  if (lobby.blitz) {
    const icons = ['vp', 'unit-settler'] as const;
    return (
      <section className="lobby-card">
        <div className="lobby-card-head"><h3>Victory</h3></div>
        <ul className="lobby-blitz-rows">
          {blitzCardLines().map((line, i) => (
            <li key={line} className="lobby-blitz-row">
              <Icon name={icons[i] ?? 'vp'} size={16} className="lobby-blitz-icon" />
              <span>{line}</span>
            </li>
          ))}
        </ul>
      </section>
    );
  }
  const lastTurn = RULES.defaultTurnLimit;
  return (
    <section className="lobby-card">
      <div className="lobby-card-head">
        <h3>Victory</h3>
      </div>
      {/* Equal targets (every team the same size) make the per-team list a copy of the seats table: one line says it. */}
      {uniform && firstTeam ? (
        <p className="lobby-victory-lede">
          A team wins by reaching <Amount n={firstTeam.target} unit="VP" /> and holding it for {HOLD_TURNS} turns. If nobody does, the team with the most VP at turn {lastTurn} wins. Teammates share vision and victory.
        </p>
      ) : <>
      <p className="lobby-victory-lede">
        A team wins by reaching its VP target and holding it for {HOLD_TURNS} turns. If nobody does, the team with the most VP at turn {lastTurn} wins. Teammates share vision and victory.
      </p>
      <div className="team-targets">
        {ts.map((t) => (
          <div key={t.lobbyTeam} className="team-target">
            <span className="team-name">Team {t.lobbyTeam + 1}</span>
            <span className="team-members">
              {t.slots.map((s) => (
                <span key={s} className="team-member" style={{ ['--pc' as string]: colored[s] ? factionColor(colored[s]!) : '#3a3f47' }}>
                  {lobby.slots[s]?.name || `Seat ${s + 1}`}
                </span>
              ))}
            </span>
            <Tip content={`${t.slots.length === 1 ? 'A one-empire team needs 10 VP.' : `A team needs 10 VP per empire: ${t.slots.length} empires need ${t.target}.`} Hold it for ${turnsWord(HOLD_TURNS)} to win.`}>
              <b className="team-vp"><Amount n={t.target} unit="VP" /></b>
            </Tip>
          </div>
        ))}
      </div>
      </>}
    </section>
  );
}
