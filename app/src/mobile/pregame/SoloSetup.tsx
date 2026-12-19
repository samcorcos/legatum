// Single Player setup on a phone (docs/design/phone-native/02-spec.md, section 14): one screen. Your people is the
// painting across the top with Change; opponents are medallions under a stepper (tap one to pick its people); teams sit
// behind a switch, and when it is on each empire wears a team chip; AI level and map size are three-way controls;
// Start game is the dock's one filled button. Watching an all-AI game, the seed and the rest are under More options.
// The lobby, its rules and Start are the desktop lobby's own (lobbyFlow.ts, lobby.ts, lobbySeats.ts).
import { useEffect, useState } from 'react';
import { FACTION_INFO } from '../../data';
import { touchHaptic } from '../../feel/haptics';
import { FACTION_SHEETS } from '../../factionSheets';
import { MAX_PLAYERS } from '../../gameSetup';
import { RANDOM_PORTRAIT_URL, largePortraitUrl, leaderPortraitUrl } from '../../brand/ornaments';
import { activeCount, addSlot, DIFFICULTY_INFO, gameLine, LEVEL_LABEL, levelOf, lockedFor, MAP_SIZES, mapSizeLabel, MIN_SEATS, notes, offeredLevels, removeSlot, setBlitz, setDifficulty, setMapSize, setSlot, type AiLevel, type FactionChoice, type Lobby, type MapSizeId } from '../../lobby';
import { randomSeed, useLobbyFlow } from '../../lobbyFlow';
import { seatLabel, seatName, sharedTeams, teamCount, teamLabels, watchingAll } from '../../lobbySeats';
import { blitzCardLines } from '../../score';
import { speechRecognitionSupported } from '../../liveFeedback';
import { LIVE_FEEDBACK_CONSENT_TEXT } from '../../useLiveFeedback';
import { Icon } from '../../ui/index';
import { Page, Portrait, SwitchRow } from '../kit/Page';
import { FactionPager } from './FactionPager';
import { TeamSheet } from './TeamSheet';
import './pregame.css';

// One line each, so the setup stays one screen; Training alone keeps its full warning (it sees hidden units).
const LEVEL_SUB: Record<AiLevel, string> = { Easy: 'Forgiving', Normal: 'The standard AI', Hard: 'Decides better, no bonuses', Training: 'A research tool' };

export function SoloSetup() {
  const flow = useLobbyFlow();
  const { lobby, setLobby, blockers, busy, error, back, start, replacing, confirmReplace, cancelReplace } = flow;
  const [picking, setPicking] = useState<number | null>(null);
  const [teamFor, setTeamFor] = useState<number | null>(null);
  const [more, setMore] = useState(false);
  const [howBlitz, setHowBlitz] = useState(false);
  const [teamsOn, setTeamsOn] = useState(() => !!lobby && sharedTeams(lobby));
  // Teams can't be switched off while two empires share one: that would hide a choice that still applies.
  useEffect(() => { if (lobby && sharedTeams(lobby)) setTeamsOn(true); }, [lobby]);
  // Tap again to replace the saved game: the second tap must come soon, or the button goes back to Start game.
  useEffect(() => { if (!replacing) return; const t = window.setTimeout(cancelReplace, 5000); return () => window.clearTimeout(t); }, [replacing]); // eslint-disable-line react-hooks/exhaustive-deps
  if (!lobby) return null;

  const watching = watchingAll(lobby);
  const you = lobby.slots[0]!;
  const rivals = lobby.slots.length - 1;
  const label = teamLabels(lobby);
  const level = levelOf(lobby);
  const size: MapSizeId | null = typeof lobby.mapSize === 'string' ? lobby.mapSize : null;
  const step = (by: 1 | -1) => {
    const next = by > 0 ? addSlot(lobby) : removeSlot(lobby, lobby.slots.length - 1);
    if (next === lobby) return;
    touchHaptic('select');
    setLobby(next);
  };
  const toggleTeams = (on: boolean) => {
    // Off means everyone for themselves: every empire back on its own team.
    if (!on) setLobby({ ...lobby, slots: lobby.slots.map((s, i) => ({ ...s, team: i })) });
    setTeamsOn(on);
  };
  const pick = (i: number, faction: FactionChoice) => { setLobby(setSlot(lobby, i, { faction })); setPicking(null); };
  const teamChip = (i: number) => (
    <button type="button" className="m-team-chip" aria-label={`${seatLabel(lobby, i)} team: Team ${label(lobby.slots[i]!.team)}`} data-testid="team-chip"
      onClick={() => { touchHaptic('select'); setTeamFor(i); }}>Team {label(lobby.slots[i]!.team)}<Icon name="ui-chevron-down" size={10} /></button>
  );
  const goLabel = busy ? busy : replacing ? 'Tap again to replace' : lobby.observer ? 'Watch AI vs AI' : 'Start game';
  const goSub = replacing ? `Replaces the saved game: ${replacing.label}, turn ${replacing.turn}` : `${activeCount(lobby)} empires · ${mapSizeLabel(lobby.mapSize).toLowerCase()} map`;
  const problem = blockers[0];

  if (picking !== null) {
    const seatTitle = picking === 0 ? (watching ? 'Choose an empire' : 'Your people') : watching ? 'Choose an empire' : 'Choose an opponent';
    return <FactionPager value={lobby.slots[picking]!.faction} seat={{ title: seatTitle, own: picking === 0 && !watching, locked: picking === 0 && !watching ? lockedFor(you) : undefined }}
      onPick={(f) => pick(picking, f)} onClose={() => setPicking(null)} />;
  }

  const youArt = you.faction === 'Random' ? RANDOM_PORTRAIT_URL : largePortraitUrl(you.faction) ?? leaderPortraitUrl(you.faction);
  const hero = (
    <div className="m-hero" data-testid="setup-hero">
      {youArt && <img src={youArt} alt="" loading="eager" draggable={false} />}
      <div className="m-hero-text">
        <div className="m-grow">
          {/* The kicker and your team chip sit together on the faded paper, clear of the face in the painting. */}
          <div className="m-hero-kick"><span className="m-kick">{watching ? 'An AI plays this empire' : 'You play'}</span>{teamsOn && teamChip(0)}</div>
          <div className="m-hero-name">{you.faction === 'Random' ? 'Random people' : FACTION_INFO[you.faction].name}</div>
          <div className="m-hero-motto">{you.faction === 'Random' ? 'Decided by the map seed' : FACTION_SHEETS[you.faction].identity}</div>
        </div>
        <div className="m-hero-acts">
          <button type="button" className="m-btn" aria-label={`${watching ? 'Empire 1' : 'Your'} faction: ${you.faction === 'Random' ? 'Random' : FACTION_INFO[you.faction].name}. Change`}
            onClick={() => { touchHaptic('select'); setPicking(0); }} data-testid="setup-change">Change</button>
        </div>
      </div>
    </div>
  );

  return (
    <Page title="New game" onBack={() => void back()} className="m-setup" testid="solo-setup" hero={hero}
      over={teamFor !== null && <TeamSheet lobby={lobby} seat={teamFor} who={seatName(lobby, teamFor)} label={label} onClose={() => setTeamFor(null)}
        onPick={(team) => { touchHaptic('select'); setLobby(setSlot(lobby, teamFor, { team })); setTeamFor(null); }} />}
      dock={<>
        {problem && <p className="m-dock-note bad" role="status">{problem}</p>}
        <button type="button" className={`m-go${replacing ? ' armed' : ''}`} disabled={!!busy || blockers.length > 0} data-testid="setup-start"
          onClick={() => { touchHaptic('commit'); if (replacing) confirmReplace(); else start(); }}>
          {goLabel}<small>{goSub}</small>
        </button>
      </>}>
      {error && <p className="m-alert" role="alert">{error}</p>}
      <div className="m-sec">Game<small>{gameLine(lobby)}</small></div>
      <div className="m-seg" role="radiogroup" aria-label="Game">
        {(['Standard', 'Blitz'] as const).map((g) => <button key={g} type="button" role="radio" aria-checked={!!lobby.blitz === (g === 'Blitz')} className={!!lobby.blitz === (g === 'Blitz') ? 'on' : ''}
          onClick={() => { touchHaptic('select'); setLobby(setBlitz(lobby, g === 'Blitz')); }}>{g}</button>)}
      </div>
      {lobby.blitz && <ul className="m-rows m-setup-more">
        <li><button type="button" className="m-row quiet" aria-expanded={howBlitz} onClick={() => { touchHaptic('select'); setHowBlitz(!howBlitz); }} data-testid="setup-how-blitz">
          <span className="m-row-text"><span className="m-row-line">How Blitz works</span></span>
          <Icon name={howBlitz ? 'ui-chevron-up' : 'ui-chevron-down'} size={14} className="m-chev-v" />
        </button></li>
      </ul>}
      {lobby.blitz && howBlitz && blitzCardLines().map((line) => <p key={line} className="m-hint">{line}</p>)}
      <div className="m-sec" id="m-rivals">
        {watching ? 'Other empires' : 'Opponents'}
        <span className="m-grow" />
        <span className="m-stepper-pill" role="group" aria-labelledby="m-rivals">
          <button type="button" aria-label={watching ? 'One fewer empire' : 'One fewer opponent'} disabled={lobby.slots.length <= MIN_SEATS} onClick={() => step(-1)}>−</button>
          <output aria-live="polite" aria-label={watching ? `${rivals} other empires` : `${rivals} opponents`}>{rivals}</output>
          <button type="button" aria-label={watching ? 'One more empire' : 'One more opponent'} disabled={lobby.slots.length >= MAX_PLAYERS} onClick={() => step(1)}>+</button>
        </span>
      </div>
      <ul className="m-medals" data-testid="setup-rivals">
        {lobby.slots.slice(1).map((s, k) => {
          const i = k + 1;
          return <li key={i} data-testid="setup-rival">
            <button type="button" className="m-medal" aria-label={`${seatLabel(lobby, i)} faction: ${s.faction === 'Random' ? 'Random' : FACTION_INFO[s.faction].name}`}
              onClick={() => { touchHaptic('select'); setPicking(i); }}>
              <Portrait url={s.faction === 'Random' ? null : leaderPortraitUrl(s.faction, true)} large={s.faction === 'Random' ? null : leaderPortraitUrl(s.faction)} size={54} className="m-medal-art" />
            </button>
            {teamsOn && teamChip(i)}
          </li>;
        })}
      </ul>
      {!teamsOn && <p className="m-hint">Tap a medallion to choose its people.</p>}
      <ul className="m-rows m-setup-teams">
        <li><SwitchRow label="Teams" on={teamsOn} testid="setup-teams"
          sub={!teamsOn ? 'Everyone for themselves' : sharedTeams(lobby) ? `${teamCount(lobby)} teams · teammates share vision and win together` : 'Tap a team chip to group empires'}
          onChange={toggleTeams} /></li>
      </ul>

      <div className="m-sec">AI level<small>{LEVEL_SUB[level]}</small></div>
      <div className="m-seg" role="radiogroup" aria-label="AI level">
        {offeredLevels().map((d) => <button key={d} type="button" role="radio" aria-checked={level === d} className={level === d ? 'on' : ''}
          onClick={() => { touchHaptic('select'); setLobby(setDifficulty(lobby, d)); }}>{LEVEL_LABEL[d]}</button>)}
      </div>
      {level === 'Training' && <p className="m-hint" data-testid="setup-level-note">{DIFFICULTY_INFO[level]}</p>}

      <div className="m-sec">Map{size && <small>{MAP_SIZES[size].width}×{MAP_SIZES[size].height} · {MAP_SIZES[size].min === MAP_SIZES[size].max ? MAP_SIZES[size].min : `${MAP_SIZES[size].min}–${MAP_SIZES[size].max}`} empires</small>}</div>
      <div className="m-seg" role="radiogroup" aria-label="Map size">
        {(Object.keys(MAP_SIZES) as MapSizeId[]).map((id) => <button key={id} type="button" role="radio" aria-checked={size === id} className={size === id ? 'on' : ''}
          onClick={() => { touchHaptic('select'); setLobby(setMapSize(lobby, id)); }}>{id}</button>)}
      </div>
      {notes(lobby).map((n) => <p key={n} className="m-hint">{n}</p>)}

      <ul className="m-rows m-setup-more">
        <li><button type="button" className="m-row quiet" aria-expanded={more} onClick={() => { touchHaptic('select'); setMore(!more); }} data-testid="setup-more">
          <span className="m-row-text"><span className="m-row-line">More options</span><small>{watching ? 'Watching every AI' : lobby.liveFeedback ? 'Live game feedback on' : 'Watch the AI play, map seed, voice notes'}</small></span>
          <Icon name={more ? 'ui-chevron-up' : 'ui-chevron-down'} size={14} className="m-chev-v" />
        </button></li>
      </ul>
      {more && <MoreOptions lobby={lobby} onChange={setLobby} />}
    </Page>
  );
}

/** Rarely needed: who plays the first seat, the map seed, and opt-in voice feedback. */
function MoreOptions({ lobby, onChange }: { lobby: Lobby; onChange: (l: Lobby) => void }) {
  const seedOk = /^\d{1,20}$/.test(lobby.seed);
  const watching = lobby.slots[0]?.kind === 'ai';
  const speechSupported = speechRecognitionSupported();
  return (
    <div className="m-more-opts" data-testid="setup-more-options">
      {/* Reachable while watching too, so nothing here says "your" (legatum-ui). */}
      <div className="m-sec">First empire<small>{watching ? 'Every empire is AI' : 'You lead it'}</small></div>
      <div className="m-seg" role="radiogroup" aria-label="First empire: play or watch">
        {(['Play', 'Watch'] as const).map((v) => <button key={v} type="button" role="radio" aria-checked={(v === 'Watch') === watching} className={(v === 'Watch') === watching ? 'on' : ''}
          onClick={() => { touchHaptic('select'); onChange(setSlot(lobby, 0, { kind: v === 'Watch' ? 'ai' : 'you' })); }}>{v}</button>)}
      </div>
      {!watching && <>
        <ul className="m-rows m-setup-teams">
          <li><SwitchRow label="Live game feedback" on={Boolean(lobby.liveFeedback && speechSupported)} disabled={!speechSupported} testid="setup-live-feedback"
            sub={speechSupported ? 'Dictate thoughts as you play' : 'Needs Chrome, Edge, or Safari'}
            onChange={(on) => onChange({ ...lobby, liveFeedback: on && speechSupported })} /></li>
        </ul>
        {lobby.liveFeedback && speechSupported && (
          <p className="m-hint" data-testid="live-feedback-note">{LIVE_FEEDBACK_CONSENT_TEXT} You can pause anytime.</p>
        )}
      </>}
      <div className="m-sec">Map seed</div>
      <div className="m-field">
        <input className="m-input" inputMode="numeric" value={lobby.seed} aria-label="Map seed" aria-invalid={!seedOk} spellCheck={false} autoComplete="off"
          onChange={(e) => onChange({ ...lobby, seed: e.target.value.trim() })} />
        <button type="button" className="m-btn" onClick={() => { touchHaptic('select'); onChange({ ...lobby, seed: randomSeed() }); }}>New map</button>
      </div>
      {!seedOk && <p className="m-hint bad">The map seed must be a whole number.</p>}
    </div>
  );
}
