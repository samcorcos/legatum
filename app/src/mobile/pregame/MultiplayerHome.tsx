// Multiplayer on a phone (docs/design/phone-native/02-spec.md, section 14): the games you can join as rows, each with
// Join (the first joinable one is the page's filled button), an optional private code to lock your own game, your
// name, and Host a game in the dock. The list, joining and hosting are the desktop menu's own (net/openGames.ts and
// the store's hostOnline), drawn as a phone page.
import { useState } from 'react';
import { calendarLabel } from '../../data';
import { touchHaptic } from '../../feel/haptics';
import { retryLine, retryWouldFail } from '../../net/browserHost';
import { JOIN_CODE_MAX, joinCodeProblem, typedJoinCode } from '../../net/joinCode';
import { useOpenGames } from '../../net/openGames';
import { DEFAULT_PLAYER_NAME, MAX_PLAYER_NAME, rememberPlayerName, savedPlayerName } from '../../platform/online';
import { phaseText, seatsText } from '../../platform/relayLobby';
import { useGame, type SaveFile } from '../../store';
import { Icon } from '../../ui/index';
import { LineIcon } from '../kit/lineIcons';
import { Page } from '../kit/Page';
import './pregame.css';

/** Rows shown before "See all": the page stays one screen. */
const FIRST_GAMES = 3;

type Hosting = 'idle' | 'starting' | 'failed';

export function MultiplayerHome({ hostSave, onBack, pickSave }: {
  /** A save brought from the title (a game with other players): hosting it is the next action. */
  hostSave: SaveFile | null;
  onBack: () => void;
  /** Choose a save file to host (the title's file picker). */
  pickSave: (onSave: (save: SaveFile) => void, onError: (message: string) => void) => void;
}) {
  const { online, relay, load, rowFor, join, joining } = useOpenGames();
  const error = useGame((s) => s.error);
  const refusal = useGame((s) => s.hostRefusal);
  const [name, setName] = useState(() => savedPlayerName() ?? DEFAULT_PLAYER_NAME);
  const [code, setCode] = useState('');
  const [all, setAll] = useState(false);
  const [hosting, setHosting] = useState<Hosting>('idle');
  const [resuming, setResuming] = useState<Hosting>('idle');
  const [hostError, setHostError] = useState<string | null>(null);
  const codeNote = joinCodeProblem(code);
  const busy = hosting === 'starting' || resuming === 'starting';
  const who = () => { const n = name.trim().slice(0, MAX_PLAYER_NAME) || DEFAULT_PLAYER_NAME; rememberPlayerName(n); return n; };

  const hostNew = async () => {
    if (codeNote || busy) return;
    setHosting('starting'); setResuming('idle'); setHostError(null);
    const failure = await useGame.getState().hostOnline(who(), code || undefined);
    if (failure) { setHostError(failure); setHosting('failed'); }
  };
  const hostFromSave = () => {
    if (codeNote || busy) return;
    const n = who();
    setHostError(null); setHosting('idle');
    const host = async (save: SaveFile) => {
      setResuming('starting');
      const failure = await useGame.getState().hostOnlineFromSave(n, save, code || undefined);
      if (failure) { setHostError(failure); setResuming('failed'); }
    };
    if (hostSave) void host(hostSave);
    else pickSave((save) => void host(save), (message) => { setHostError(message); setResuming('failed'); });
  };

  if (!online?.relay || !relay) {
    return (
      <Page title="Multiplayer" onBack={onBack} className="m-mp" testid="mp-home">
        <p className="m-empty" data-state="offline">Online play is unavailable in this version.</p>
      </Page>
    );
  }

  const rooms = load.kind === 'ready' ? load.rooms : [];
  const rows = (all ? rooms : rooms.slice(0, FIRST_GAMES)).map(rowFor);
  const leadRoom = !hostSave && hosting !== 'failed' && resuming !== 'failed' ? rows.find((r) => r.canJoin)?.room.room ?? null : null;
  const cannotRetry = hosting === 'failed' && !!refusal && retryWouldFail(refusal.kind);
  const hostLine = hosting === 'starting' || resuming === 'starting' ? 'Opening your game…'
    : hosting === 'failed' ? (refusal ? retryLine(refusal.kind, refusal.retryAfterS) : 'Try again')
    : hostSave ? `${hostSave.names.join(' & ')} · Turn ${hostSave.turn} · ${calendarLabel(hostSave.turn)}` : 'Friends join you';
  const problem = error ?? hostError;

  return (
    <Page title="Multiplayer" onBack={onBack} className="m-mp" testid="mp-home"
      dock={<>
        <button type="button" className={`m-go${leadRoom || cannotRetry ? ' quiet' : ''}`} disabled={busy || !!codeNote} data-testid="mp-host"
          onClick={() => { touchHaptic(leadRoom ? 'select' : 'commit'); if (hostSave) hostFromSave(); else void hostNew(); }}>
          {hostSave ? 'Host this save' : 'Host a game'}<small>{hostLine}</small>
        </button>
      </>}>
      {problem && <p className="m-alert" role="alert">{problem}</p>}
      <h2 className="m-sec">Games you can join{load.kind === 'ready' && rooms.length > 0 && <small>{rooms.length}</small>}</h2>
      {load.kind === 'loading' && <p className="m-empty" role="status" data-state="loading">Looking for games…</p>}
      {load.kind === 'failed' && <p className="m-empty bad" role="alert" data-state="error">The list of games could not be loaded. Trying again…</p>}
      {load.kind === 'ready' && rooms.length === 0 && <p className="m-empty" data-state="empty">No games are being hosted right now. Host one, or ask a friend to.</p>}
      {rows.length > 0 && <ul className="m-rows" aria-label="Hosted games" data-testid="mp-games">
        {rows.map((r) => (
          <li key={r.room.room}>
            <div className="m-row m-game-row">
              <span className="m-row-art m-emblem"><LineIcon name="listed" /></span>
              <span className="m-row-text">
                <span className="m-row-line"><b>{r.room.name || 'Unnamed game'}</b>{r.room.locked && <Icon name="mark-lock" size={13} className="m-lock" />}</span>
                <small>{seatsText(r.room)} · {r.yours ? 'You have a seat here' : phaseText(r.room)}</small>
                {r.note && <small className={r.noteIsInfo ? '' : 'm-bad'} role={r.noteIsInfo ? 'status' : 'alert'}>{r.note}</small>}
              </span>
              {/* A full game has no Join at all: its line already says Full. */}
              {!r.full && <button type="button" className={`m-btn${r.room.room === leadRoom ? ' pri' : ''}`} disabled={!r.canJoin || !!joining} data-testid="mp-join"
                aria-label={joining === r.room.room ? undefined : `${r.verb} ${r.room.name || 'this game'}`}
                onClick={() => { touchHaptic(r.room.room === leadRoom ? 'commit' : 'select'); void join(r.room); }}>
                {joining === r.room.room ? 'Joining…' : r.verb}
              </button>}
            </div>
          </li>
        ))}
      </ul>}
      {!all && rooms.length > FIRST_GAMES && <button type="button" className="m-link" onClick={() => setAll(true)}>See all {rooms.length} games</button>}
      <p className="m-hint">Got an invite link? Just open it.</p>

      <h2 className="m-sec">Your game</h2>
      <label className="m-label" htmlFor="m-mp-code">Private code<small>optional</small></label>
      <div className="m-field">
        <input id="m-mp-code" className="m-input" value={code} maxLength={JOIN_CODE_MAX} autoComplete="off" autoCapitalize="off" spellCheck={false}
          aria-invalid={codeNote ? true : undefined} disabled={busy} onChange={(e) => setCode(typedJoinCode(e.target.value))} />
      </div>
      <p className={`m-hint${codeNote ? ' bad' : ''}`}>{codeNote ?? (code ? 'Friends type this code to take a seat.' : 'Add a code to lock your game.')}</p>
      <label className="m-label" htmlFor="m-mp-name">Your name</label>
      <div className="m-field">
        <input id="m-mp-name" className="m-input" value={name} maxLength={MAX_PLAYER_NAME} autoComplete="nickname" disabled={busy}
          onChange={(e) => { setName(e.target.value); rememberPlayerName(e.target.value); }} />
      </div>
      <ul className="m-rows m-mp-more">
        <li><button type="button" className="m-row quiet" disabled={busy || !!codeNote} onClick={() => { touchHaptic('select'); if (hostSave) void hostNew(); else hostFromSave(); }}>
          <span className="m-row-text"><span className="m-row-line">{hostSave ? 'Host a new game instead' : 'Host a saved game'}</span>
            {!hostSave && <small>{resuming === 'starting' ? 'Opening your saved game…' : 'From a file on this phone'}</small>}</span>
          <Icon name="ui-chevron-down" size={14} className="m-chev" />
        </button></li>
      </ul>
    </Page>
  );
}
