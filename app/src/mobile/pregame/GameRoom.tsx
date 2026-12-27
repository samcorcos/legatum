// The game room on a phone (docs/design/phone-native/02-spec.md, section 14): the invite band first (the private
// code if the game has one, Copy invite link), the seats as rows with a ready check, the settings in one line, and Ready or
// Start in the dock. The host edits the room through the desktop lobby's own state and rules (lobbyFlow.ts, lobby.ts);
// a guest's seat, name and Ready go through the store as on desktop (StagingScreen).
import { useEffect, useState, type ReactNode } from 'react';
import { FACTION_INFO } from '../../data';
import { touchHaptic } from '../../feel/haptics';
import { MAX_PLAYERS } from '../../gameSetup';
import { leaderPortraitUrl } from '../../brand/ornaments';
import { addSlot, INDUSTRY_DESCRIPTION, LEVEL_LABEL, levelOf, lockedFor, mapSizeLabel, MAP_SIZES, MISSIONS_DESCRIPTION, MOBILIZATION_DESCRIPTION, offeredLevels, PROVINCES_DESCRIPTION, setDifficulty, setIndustry, setMapSize, setMissions, setMobilization, setProvinces, setSlot, type Lobby, type MapSizeId, type Slot, type SlotKind } from '../../lobby';
import { useLobbyFlow } from '../../lobbyFlow';
import { teamLabels } from '../../lobbySeats';
import { hostedJoinCode, hostedRoomId } from '../../net/hosting';
import { inviteLink } from '../../net/invite';
import { JOIN_CODE_MAX, typedJoinCode } from '../../net/joinCode';
import { listedRoomName } from '../../net/roomName';
import { rememberPlayerName, savedPlayerName } from '../../platform/online';
import { connectionFirst, HOST_AWAY } from '../../platform/relayLobby';
import { canTakeSeat, everyoneReady, lobbyFromStaging, type StagingState } from '../../staging';
import { useGame } from '../../store';
import { Icon } from '../../ui/index';
import { Page, Portrait, SwitchRow } from '../kit/Page';
import { PeopleRoster } from './PeopleRoster';
import './pregame.css';

const TIMERS = [0, 60, 120, 300, 600];
const timerText = (s: number) => s === 0 ? 'no turn timer' : s < 60 ? `${s} s turns` : `${s / 60} min turns`;
const timerShort = (s: number) => s === 0 ? 'Off' : s < 60 ? `${s} s` : `${s / 60} min`;
/** The room's settings in one line: "Standard map · Hard AI · no turn timer". */
const settingsLine = (l: Lobby) => {
  const beta = [l.industry ? 'Industry' : null, l.provinces ? 'Provinces' : null, l.mobilization ? 'Mobilization' : null, l.missions ? 'Missions' : null].filter(Boolean);
  return `${beta.length ? `${beta.join(' + ')} (Beta) · ` : ''}${mapSizeLabel(l.mapSize)} map · ${LEVEL_LABEL[levelOf(l)]} AI · ${timerText(l.turnTimerSeconds ?? 0)}`;
};
const people = (s: Slot) => s.faction === 'Random' ? 'Random people' : FACTION_INFO[s.faction].name;
const art = (s: Slot) => s.faction === 'Random' ? null : leaderPortraitUrl(s.faction, true);
type Occupant = StagingState['occupants'][number];

/** One seat, worded the same for the host and a guest: an online seat nobody holds yet is an open seat with a dashed
 * portrait, never a people (whoever takes it picks their own). `mine`: the viewer's own seat. */
function seatText(s: Slot, o: Occupant | undefined, i: number, mine: boolean): { title: string; who: string; open: boolean } {
  if (s.kind === 'closed') return { title: 'Closed seat', who: 'Closed', open: false };
  const open = s.kind === 'human' && !o && !mine;
  const who = mine ? (i === 0 ? 'You · host' : 'You') : i === 0 ? `${o?.name ?? 'The host'} · host` : s.kind === 'ai' ? 'AI'
    : o ? (o.connected ? o.name : `${o.name} · not connected`) : 'Waiting for a player';
  return { title: open ? 'Open seat' : people(s), who, open };
}

/** The host's room: every seat and setting is theirs to change. */
export function HostRoom() {
  const { lobby, setLobby, shown, staging, blockers, busy, error, back, start } = useLobbyFlow();
  const [seat, setSeat] = useState<number | null>(null);
  const [picking, setPicking] = useState<number | null>(null);
  const [settings, setSettings] = useState(false);
  const room = hostedRoomId();
  if (!lobby || !shown) {
    return <Page title="Game room" onBack={() => void back()} className="m-room" testid="game-room">
      <p className="m-empty" role="status">Restoring the game room…</p>
    </Page>;
  }
  if (picking !== null) {
    return <PeopleRoster value={lobby.slots[picking]!.faction} seat={{ title: picking === 0 ? 'Your people' : 'Choose an empire', own: picking === 0, locked: lockedFor(lobby.slots[picking]!), missions: lobby.missions && !lobby.blitz }}
      onPick={(faction) => { setLobby(setSlot(lobby, picking, { faction })); setPicking(null); }} onClose={() => setPicking(null)} />;
  }
  const label = teamLabels(lobby);
  const open = shown.slots.filter((s) => s.kind === 'human').length;
  const ready = staging ? staging.config.seats.filter((s, i) => s.kind === 'open' && staging.occupants[i]?.ready && staging.occupants[i]?.connected).length : 0;
  const problem = blockers[0];
  return (
    <Page title={room ? listedRoomName(room) : 'Game room'} onBack={() => void back()} className="m-room" testid="game-room"
      over={<>
        {seat !== null && <SeatSheet lobby={lobby} shown={shown} staging={staging} seat={seat} label={label} onChange={setLobby} onPeople={() => { setPicking(seat); setSeat(null); }} onClose={() => setSeat(null)} />}
        {settings && <SettingsSheet lobby={lobby} onChange={setLobby} onClose={() => setSettings(false)} />}
      </>}
      dock={<>
        {problem && <p className="m-dock-note" role="status">{problem}</p>}
        <button type="button" className="m-go" disabled={!!busy || blockers.length > 0} data-testid="room-start" onClick={() => { touchHaptic('commit'); start(); }}>
          {busy ?? (room ? 'Start game' : 'Host the game')}<small>{shown.slots.filter((s) => s.kind !== 'closed').length} empires · {mapSizeLabel(lobby.mapSize).toLowerCase()} map</small>
        </button>
      </>}>
      {error && <p className={`m-alert${error === HOST_AWAY ? ' info' : ''}`} role="alert">{error}</p>}
      {room && staging && <InviteBand room={room} code={hostedJoinCode()} />}
      <h2 className="m-sec">Seats{open > 0 && <small>{ready} of {open} online {open === 1 ? 'player' : 'players'} ready</small>}</h2>
      <ul className="m-rows" data-testid="room-seats">
        {shown.slots.map((s, i) => {
          const o = staging?.occupants[i] ?? undefined;
          const t = seatText(s, o, i, s.kind === 'you');
          return <li key={i}>
            <button type="button" className={`m-row${s.kind === 'closed' ? ' quiet' : ''}`} data-testid="room-seat" onClick={() => { touchHaptic('select'); if (i === 0) setPicking(0); else setSeat(i); }}>
              <Portrait url={s.kind === 'closed' || t.open ? null : art(s)} large={s.faction === 'Random' || t.open ? null : leaderPortraitUrl(s.faction)} size={40} />
              <span className="m-row-text"><span className="m-row-line"><b>{t.title}</b></span>
                <small>{t.who}{s.kind !== 'closed' && ` · team ${label(s.team)}`}</small></span>
              {o?.ready && o.connected ? <Icon name="ui-check" size={18} className="m-good" /> : null}
              <Icon name="ui-chevron-down" size={14} className="m-chev" />
            </button>
          </li>;
        })}
        {lobby.slots.length < MAX_PLAYERS && <li><button type="button" className="m-row quiet" onClick={() => { touchHaptic('select'); setLobby(addSlot(lobby)); }}>
          <span className="m-row-art m-emblem">+</span><span className="m-row-text"><span className="m-row-line">Add an AI empire</span></span>
        </button></li>}
      </ul>
      <ul className="m-rows">
        <li><button type="button" className="m-row" data-testid="room-settings" onClick={() => { touchHaptic('select'); setSettings(true); }}>
          <span className="m-row-text"><span className="m-row-line">{settingsLine(lobby)}</span></span>
          <Icon name="ui-chevron-down" size={14} className="m-chev" />
        </button></li>
      </ul>
    </Page>
  );
}

/** How friends find the game: the private code if it has one, and a link to send. The page title already says the
 * game's listed name, so a game without a code shows the link button alone. */
function InviteBand({ room, code }: { room: string; code: string | null }) {
  const [copy, setCopy] = useState<'idle' | 'copied' | 'failed'>('idle');
  useEffect(() => { if (copy !== 'copied') return; const t = setTimeout(() => setCopy('idle'), 4000); return () => clearTimeout(t); }, [copy]);
  const link = inviteLink(room);
  return (
    <section className={`m-invite${code ? '' : ' bare'}`} aria-label="Invite" data-testid="room-invite">
      {code && <div className="m-grow"><small>Private code</small><b className="m-code">{code}</b></div>}
      <button type="button" className="m-btn" onClick={async () => { touchHaptic('select'); try { await navigator.clipboard.writeText(link); setCopy('copied'); } catch { setCopy('failed'); } }}>
        {copy === 'copied' ? 'Link copied' : 'Copy invite link'}
      </button>
      {copy === 'failed' && <input className="m-input m-invite-link" readOnly value={link} aria-label="Invite link" onFocus={(e) => e.currentTarget.select()} />}
    </section>
  );
}

const KIND_WORD: Partial<Record<SlotKind, string>> = { human: 'Online player', ai: 'AI', closed: 'Closed' };

/** One seat: who plays it, its people and its team. */
function SeatSheet({ lobby, shown, staging, seat, label, onChange, onPeople, onClose }: { lobby: Lobby; shown: Lobby; staging: StagingState | null; seat: number; label: (t: number) => number; onChange: (l: Lobby) => void; onPeople: () => void; onClose: () => void }) {
  const s = lobby.slots[seat]!;
  const o = staging?.occupants[seat];
  const busy = useGame((st) => st.busy);
  const g = useGame.getState;
  const teams = [...new Set(lobby.slots.map((x) => x.team))];
  let fresh = 0;
  while (teams.includes(fresh)) fresh++;
  return <Sheet title={`Seat ${seat + 1}`} onClose={onClose}>
    <div className="m-sec">Who plays it</div>
    <div className="m-seg" role="radiogroup" aria-label="Who plays it">
      {(['human', 'ai', 'closed'] as const).map((k) => <button key={k} type="button" role="radio" aria-checked={s.kind === k} className={s.kind === k ? 'on' : ''}
        onClick={() => { touchHaptic('select'); onChange(setSlot(lobby, seat, { kind: k })); }}>{KIND_WORD[k]}</button>)}
    </div>
    {s.kind !== 'closed' && <ul className="m-rows">
      <li><button type="button" className="m-row" disabled={s.kind === 'human'} onClick={onPeople}>
        <Portrait url={art(shown.slots[seat]!)} size={40} />
        <span className="m-row-text"><span className="m-row-line"><b>{people(shown.slots[seat]!)}</b></span>
          <small>{s.kind === 'human' ? 'Each online player picks their own people' : 'Change'}</small></span>
        {s.kind !== 'human' && <Icon name="ui-chevron-down" size={14} className="m-chev" />}
      </button></li>
    </ul>}
    {s.kind !== 'closed' && <>
      <div className="m-sec">Team<small>Teammates share vision and win together</small></div>
      <div className="m-seg m-seg-wrap" role="radiogroup" aria-label="Team">
        {[...teams, ...(fresh < MAX_PLAYERS ? [fresh] : [])].map((t) => <button key={t} type="button" role="radio" aria-checked={s.team === t} className={s.team === t ? 'on' : ''}
          onClick={() => { touchHaptic('select'); onChange(setSlot(lobby, seat, { team: t })); }}>{teams.includes(t) ? `Team ${label(t)}` : 'New'}</button>)}
      </div>
    </>}
    {o && !o.is_host && <button type="button" className="m-link m-danger" disabled={!!busy}
      onClick={() => { if (o.connected) g().removeStagingPlayer(seat); else g().releaseStagingSeat(seat); onClose(); }}>
      {o.connected ? `Remove ${o.name} from the game` : `Open ${o.name}'s seat`}
    </button>}
  </Sheet>;
}

/** The room's settings: map size, AI level, turn timer. */
function SettingsSheet({ lobby, onChange, onClose }: { lobby: Lobby; onChange: (l: Lobby) => void; onClose: () => void }) {
  const size = typeof lobby.mapSize === 'string' ? lobby.mapSize : null;
  const level = levelOf(lobby);
  const timer = lobby.turnTimerSeconds ?? 0;
  return <Sheet title="Game settings" onClose={onClose}>
    <div className="m-sec">Map</div>
    <div className="m-seg" role="radiogroup" aria-label="Map size">
      {(Object.keys(MAP_SIZES) as MapSizeId[]).map((id) => <button key={id} type="button" role="radio" aria-checked={size === id} className={size === id ? 'on' : ''}
        onClick={() => { touchHaptic('select'); onChange(setMapSize(lobby, id)); }}>{id}</button>)}
    </div>
    {lobby.slots.some((s) => s.kind === 'ai') && <>
      <div className="m-sec">AI level</div>
      <div className="m-seg" role="radiogroup" aria-label="AI level">
        {offeredLevels().map((d) => <button key={d} type="button" role="radio" aria-checked={level === d} className={level === d ? 'on' : ''}
          onClick={() => { touchHaptic('select'); onChange(setDifficulty(lobby, d)); }}>{LEVEL_LABEL[d]}</button>)}
      </div>
    </>}
    <div className="m-sec">Turn timer</div>
    <div className="m-seg" role="radiogroup" aria-label="Turn timer">
      {[...new Set([...TIMERS, timer])].sort((a, b) => a - b).map((t) => <button key={t} type="button" role="radio" aria-checked={timer === t} className={timer === t ? 'on' : ''}
        onClick={() => { touchHaptic('select'); onChange({ ...lobby, turnTimerSeconds: t }); }}>{timerShort(t)}</button>)}
    </div>
    <p className="m-hint">When time runs out, the turn ends with the orders given.</p>
    <div className="m-sec">Optional rules</div>
    <ul className="m-rows m-setup-teams">
      <li><SwitchRow
        label={<>Industry <span className="m-seg-tag" data-testid="industry-beta">Beta</span></>}
        sub={INDUSTRY_DESCRIPTION}
        on={Boolean(lobby.industry)}
        testid="room-industry"
        onChange={(on) => onChange(setIndustry(lobby, on))}
      /></li>
      <li><SwitchRow
        label={<>Provinces &amp; Outposts <span className="m-seg-tag" data-testid="beta-tag-provinces">Beta</span></>}
        sub={PROVINCES_DESCRIPTION}
        on={Boolean(lobby.provinces)}
        testid="room-provinces"
        onChange={(on) => onChange(setProvinces(lobby, on))}
      /></li>
      <li><SwitchRow
        label={<>Campaign Mobilization <span className="m-seg-tag" data-testid="beta-tag-mobilization">Beta</span></>}
        sub={MOBILIZATION_DESCRIPTION}
        on={Boolean(lobby.mobilization)}
        testid="room-mobilization"
        onChange={(on) => onChange(setMobilization(lobby, on))}
      /></li>
      <li><SwitchRow
        label={<>Mission trees <span className="m-seg-tag" data-testid="beta-tag-missions">Beta</span></>}
        sub={MISSIONS_DESCRIPTION}
        on={Boolean(lobby.missions)}
        testid="room-missions"
        onChange={(on) => onChange(setMissions(lobby, on))}
      /></li>
    </ul>
  </Sheet>;
}

function Sheet({ title, onClose, children }: { title: string; onClose: () => void; children: ReactNode }) {
  useEffect(() => {
    const close = (e: KeyboardEvent) => { if (e.key === 'Escape') onClose(); };
    window.addEventListener('keydown', close);
    return () => window.removeEventListener('keydown', close);
  }, [onClose]);
  return <>
    <div className="m-dim" aria-hidden="true" onClick={onClose} />
    <section className="m-fl m-sheet m-room-sheet" role="dialog" aria-label={title}>
      <header className="m-sh"><h2>{title}</h2><span className="m-grow" />
        <button type="button" className="m-x" aria-label="Close" onClick={onClose}><Icon name="ui-cross" size={16} /></button></header>
      <div className="m-sheet-body">{children}</div>
    </section>
  </>;
}

/** A guest's view of the host's room: take a seat, set your name and people, Ready up, wait for the host. */
export function GuestRoom() {
  const staging = useGame((s) => s.staging);
  const mySeat = useGame((s) => s.stagingSeat);
  const connected = useGame((s) => s.stagingConnected);
  const claiming = useGame((s) => s.stagingClaiming);
  const leaving = useGame((s) => s.stagingLeaving);
  const error = useGame((s) => s.error);
  const locked = useGame((s) => !!s.net?.locked);
  const codeText = useGame((s) => s.joinCodeText);
  const rejected = useGame((s) => s.joinCodeRejected);
  const lockout = useGame((s) => s.joinCodeLockout);
  const g = useGame.getState;
  const [name, setName] = useState(() => savedPlayerName()?.slice(0, 24) || 'Player');
  const [picking, setPicking] = useState(false);
  useEffect(() => { if (mySeat !== null && staging?.occupants[mySeat]) setName(staging.occupants[mySeat]!.name); }, [mySeat, staging?.room_id]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { g().enterStaging(); }, []); // eslint-disable-line react-hooks/exhaustive-deps
  const back = () => { g().exitStaging(true); g().goto('title'); };

  if (!staging) {
    return <Page title="Game room" onBack={back} className="m-room" testid="game-room">
      {error && <p className={`m-alert${error === HOST_AWAY ? ' info' : ''}`} role="alert">{error}</p>}
      <p className="m-empty" role="status" data-state="waiting">Waiting for the host to open a game room…</p>
    </Page>;
  }
  const lobby = lobbyFromStaging(staging);
  const me = mySeat !== null ? staging.occupants[mySeat] : null;
  if (picking && mySeat !== null && me) {
    return <PeopleRoster value={me.faction} seat={{ title: 'Your people', own: true, locked: lockedFor({ kind: 'human' }), missions: lobby.missions && !lobby.blitz }}
      onPick={(faction) => { g().updateStagingSeat({ faction }); setPicking(false); }} onClose={() => setPicking(false)} />;
  }
  const label = teamLabels(lobby);
  const allReady = everyoneReady(staging);
  const seated = mySeat !== null && !!me;
  const isClaiming = claiming && mySeat !== null && !me;
  const leaveReason = !connected ? connectionFirst('leave') : leaving ? 'Leaving your seat…' : null;
  const wrong = rejected !== null && codeText === rejected;
  // Once you hold a seat, Ready and its sub-line say what to do and what you wait for: no note above them.
  const readySub = !me?.ready ? 'Lock in your seat and people' : allReady ? 'Everyone is ready. Waiting for the host' : 'Waiting for the others. Tap to change your mind';
  const needCode = locked && !seated;
  // One filled button: the first open seat's Take seat.
  const firstOpen = !seated && !isClaiming ? lobby.slots.findIndex((s, i) => s.kind !== 'closed' && canTakeSeat(staging, i)) : -1;

  return (
    <Page title="Game room" onBack={back} className="m-room" testid="game-room"
      dock={<>
        {!seated && <p className="m-dock-note" role="status">{isClaiming ? 'Taking your seat…' : 'Take an open seat to play.'}</p>}
        {seated && me && <div className="m-dock-row">
          <button type="button" className="m-btn" disabled={!!leaveReason} onClick={() => { touchHaptic('select'); g().leaveStagingSeat(); }}>Leave seat</button>
          <button type="button" className={`m-go${me.ready ? ' quiet' : ''}`} data-testid="room-ready" onClick={() => { touchHaptic(me.ready ? 'select' : 'commit'); g().setStagingReady(!me.ready); }}>
            {me.ready ? 'Ready ✓' : 'Ready'}<small role="status">{readySub}</small>
          </button>
        </div>}
        {leaveReason && seated && <p className="m-dock-note">{leaveReason}</p>}
      </>}>
      {error && <p className={`m-alert${error === HOST_AWAY ? ' info' : ''}`} role="alert">{error}</p>}
      {needCode && <>
        <label className="m-label" htmlFor="m-room-code">Private code</label>
        <div className="m-field"><input id="m-room-code" className="m-input" value={codeText} maxLength={JOIN_CODE_MAX} autoComplete="off" autoCapitalize="off" spellCheck={false}
          aria-invalid={wrong} onChange={(e) => g().setJoinCodeText(typedJoinCode(e.target.value))} /></div>
        <p className={`m-hint${wrong ? ' bad' : ''}`} role={wrong ? 'alert' : undefined}>{wrong ? lockout ?? 'Wrong code. Check it with the host and try again.' : codeText ? 'Now take a seat.' : 'Type the code the host gave you, then take a seat.'}</p>
      </>}
      <h2 className="m-sec">Seats</h2>
      <ul className="m-rows" data-testid="room-seats">
        {lobby.slots.map((s, i) => {
          if (s.kind === 'closed') return null;
          const o = staging.occupants[i] ?? undefined;
          const mine = seated && i === mySeat;
          const takeable = !seated && canTakeSeat(staging, i);
          const t = seatText(s, o, i, mine);
          return <li key={i}>
            <div className={`m-row${mine ? ' mine' : ''}`} data-testid="room-seat">
              <Portrait url={t.open ? null : art(s)} large={s.faction === 'Random' || t.open ? null : leaderPortraitUrl(s.faction)} size={40} />
              <span className="m-row-text"><span className="m-row-line"><b>{t.title}</b></span><small>{t.who} · team {label(s.team)}</small></span>
              {mine ? <button type="button" className="m-btn" onClick={() => { touchHaptic('select'); setPicking(true); }}>Change</button>
                : takeable ? <button type="button" className={`m-btn${i === firstOpen ? ' pri' : ''}`} disabled={isClaiming || !connected || (needCode && !codeText)} data-testid="room-take"
                  onClick={() => { touchHaptic('commit'); g().takeStagingSeat(i, name.trim() || 'Player'); }}>{isClaiming && i === mySeat ? 'Taking seat…' : 'Take seat'}</button>
                : (o?.ready || o?.is_host) && o.connected ? <Icon name="ui-check" size={18} className="m-good" /> : null}
            </div>
          </li>;
        })}
      </ul>
      <ul className="m-rows"><li><div className="m-row"><span className="m-row-text"><span className="m-row-line m-mut">{settingsLine(lobby)}</span><small>The host sets the map and starts the game</small></span></div></li></ul>
      <label className="m-label" htmlFor="m-room-name">Your name</label>
      <div className="m-field"><input id="m-room-name" className="m-input" value={name} maxLength={24} autoComplete="nickname"
        onChange={(e) => { setName(e.target.value); rememberPlayerName(e.target.value); if (mySeat !== null) g().updateStagingSeat({ name: e.target.value }); }} /></div>
    </Page>
  );
}
