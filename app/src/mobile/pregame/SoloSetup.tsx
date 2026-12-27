// Single Player setup on a phone (docs/design/phone-native/02-spec.md, section 14; decision 2026-12/18):
// one scrolling page with Start game in a sticky dock. Your empire is one card (painting above, caption on paper
// below), Game and Map are two-line segments, Opponents is a count stepper plus one summary row that opens the
// Opponents page, and AI level is stacked radio rows so every option's meaning is visible before tapping.
// The lobby, its rules and Start are the desktop lobby's own (lobbyFlow.ts, lobby.ts, lobbySeats.ts).
import { useEffect, useState } from 'react';
import { FACTION_INFO } from '../../data';
import { touchHaptic } from '../../feel/haptics';
import { MAX_PLAYERS } from '../../gameSetup';
import { RANDOM_PORTRAIT_URL, largePortraitUrl, leaderPortraitUrl } from '../../brand/ornaments';
import { activeCount, addSlot, DIFFICULTY_INFO, gameLine, INDUSTRY_DESCRIPTION, LEVEL_LABEL, levelOf, lockedFor, MAP_SIZES, mapSizeLabel, MIN_SEATS, MISSIONS_DESCRIPTION, MOBILIZATION_DESCRIPTION, notes, offeredLevels, PROVINCES_DESCRIPTION, removeSlot, setBlitz, setDifficulty, setIndustry, setMapSize, setMissions, setMobilization, setProvinces, setSlot, type AiLevel, type FactionChoice, type Lobby, type MapSizeId } from '../../lobby';
import { randomSeed, useLobbyFlow } from '../../lobbyFlow';
import { sharedTeams, watchingAll } from '../../lobbySeats';
import { blitzCardLines } from '../../score';
import { speechRecognitionSupported } from '../../liveFeedback';
import { LIVE_FEEDBACK_CONSENT_TEXT } from '../../useLiveFeedback';
import { Icon } from '../../ui/index';
import { Page, SwitchRow } from '../kit/Page';
import { OpponentsPage, opponentsSummary } from './OpponentsPage';
import { PeopleRoster } from './PeopleRoster';
import { peopleCard } from './peopleCard';
import './pregame.css';

const LEVEL_LINE: Record<AiLevel, string> = {
  Easy: 'Timid. Misses some of its best moves.',
  Normal: 'The standard AI.',
  Hard: 'Plans ahead. No bonuses: it just decides better.',
  Training: 'A research tool: studies battles using unit positions it cannot see.',
};

const mapEmpires = (id: MapSizeId): string => {
  const { min, max } = MAP_SIZES[id];
  return `${min === max ? min : `${min}–${max}`} empires`;
};

export function SoloSetup() {
  const flow = useLobbyFlow();
  const { lobby, setLobby, blockers, busy, error, back, start, replacing, confirmReplace, cancelReplace } = flow;
  const [pickingYou, setPickingYou] = useState(false);
  const [opponentsOpen, setOpponentsOpen] = useState(false);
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
  const pickYou = (faction: FactionChoice) => { setLobby(setSlot(lobby, 0, { faction })); setPickingYou(false); };
  const goLabel = busy ? busy : replacing ? 'Tap again to replace' : lobby.observer ? 'Watch AI vs AI' : 'Start game';
  const goSub = replacing ? `Replaces the saved game: ${replacing.label}, turn ${replacing.turn}` : `${lobby.blitz ? 'Blitz · ' : lobby.industry ? 'Industry · ' : ''}${activeCount(lobby)} empires · ${mapSizeLabel(lobby.mapSize).toLowerCase()} map`;
  const problem = blockers[0];

  if (pickingYou) {
    return (
      <PeopleRoster
        value={you.faction}
        seat={{ title: watching ? 'Choose an empire' : 'Your people', own: !watching, locked: !watching ? lockedFor(you) : undefined, missions: lobby.missions && !lobby.blitz }}
        onPick={pickYou}
        onClose={() => setPickingYou(false)}
      />
    );
  }

  if (opponentsOpen) {
    return (
      <OpponentsPage
        lobby={lobby}
        teamsOn={teamsOn}
        onToggleTeams={toggleTeams}
        onChange={setLobby}
        onClose={() => setOpponentsOpen(false)}
      />
    );
  }

  const youArt = you.faction === 'Random' ? RANDOM_PORTRAIT_URL : largePortraitUrl(you.faction) ?? leaderPortraitUrl(you.faction);
  const youName = you.faction === 'Random' ? 'Random people' : FACTION_INFO[you.faction].name;
  const youIdentity = peopleCard(you.faction).identity;
  const standardSub = gameLine({ ...lobby, blitz: false });
  const blitzSub = gameLine({ ...lobby, blitz: true });

  return (
    <Page title="New game" onBack={() => void back()} className="m-setup" testid="solo-setup"
      dock={<>
        {problem && <p className="m-dock-note bad" role="status">{problem}</p>}
        <button type="button" className={`m-go${replacing ? ' armed' : ''}`} disabled={!!busy || blockers.length > 0} data-testid="setup-start"
          onClick={() => { touchHaptic('commit'); if (replacing) confirmReplace(); else start(); }}>
          {goLabel}<small>{goSub}</small>
        </button>
      </>}>
      {error && <p className="m-alert" role="alert">{error}</p>}

      <button type="button" className="m-hero-card" data-testid="setup-hero"
        aria-label={`${watching ? 'Empire 1' : 'You play'}: ${youName}. ${youIdentity}`}
        onClick={() => { touchHaptic('select'); setPickingYou(true); }}>
        <span className="m-hero-art" aria-hidden="true">
          {youArt && <img src={youArt} alt="" loading="eager" draggable={false} />}
        </span>
        <span className="m-hero-caption">
          <span className="m-hero-copy">
            <span className="m-kick">{watching ? 'An AI plays this empire' : 'You play'}</span>
            <span className="m-hero-name">{youName}</span>
            <span className="m-hero-motto">{youIdentity}</span>
          </span>
          <Icon name="ui-chevron-down" size={16} className="m-chev" />
        </span>
      </button>

      <div className="m-sec">Game</div>
      <div className="m-seg m-seg-2" role="radiogroup" aria-label="Game">
        <button type="button" role="radio" aria-checked={!lobby.blitz} className={!lobby.blitz ? 'on' : ''}
          onClick={() => { touchHaptic('select'); setLobby(setBlitz(lobby, false)); }}>
          <b>Standard</b><small>{standardSub}</small>
        </button>
        <button type="button" role="radio" aria-checked={!!lobby.blitz} className={lobby.blitz ? 'on' : ''}
          onClick={() => { touchHaptic('select'); setLobby(setBlitz(lobby, true)); }}>
          <b>Blitz<span className="m-seg-tag" data-testid="blitz-beta">Beta</span></b><small>{blitzSub}</small>
        </button>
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
      <ul className="m-rows m-setup-opps">
        <li>
          <button type="button" className="m-row" data-testid="setup-opponents"
            onClick={() => { touchHaptic('select'); setOpponentsOpen(true); }}>
            <span className="m-row-text">
              <span className="m-row-line">{opponentsSummary(lobby)}</span>
            </span>
            <Icon name="ui-chevron-down" size={14} className="m-chev" />
          </button>
        </li>
      </ul>

      <div className="m-sec" id="m-ai-level">AI level</div>
      <ul className="m-rows m-radio-rows" role="radiogroup" aria-labelledby="m-ai-level" data-testid="setup-ai-level">
        {offeredLevels().map((d) => {
          const on = level === d;
          return (
            <li key={d}>
              <button type="button" role="radio" aria-checked={on} className={`m-row m-radio-row${on ? ' on' : ''}`}
                onClick={() => { touchHaptic('select'); setLobby(setDifficulty(lobby, d)); }}>
                <span className="m-radio-dot" aria-hidden="true" />
                <span className="m-row-text">
                  <span className="m-row-line"><b>{LEVEL_LABEL[d]}</b></span>
                  <small>{LEVEL_LINE[d]}</small>
                </span>
              </button>
            </li>
          );
        })}
      </ul>
      {level === 'Training' && <p className="m-hint" data-testid="setup-level-note">{DIFFICULTY_INFO[level]}</p>}

      <div className="m-sec">Map</div>
      <div className="m-seg m-seg-2" role="radiogroup" aria-label="Map size">
        {(Object.keys(MAP_SIZES) as MapSizeId[]).map((id) => (
          <button key={id} type="button" role="radio" aria-checked={size === id} className={size === id ? 'on' : ''}
            onClick={() => { touchHaptic('select'); setLobby(setMapSize(lobby, id)); }}>
            <b>{id}</b><small>{mapEmpires(id)}</small>
          </button>
        ))}
      </div>
      {notes(lobby).map((n) => <p key={n} className="m-hint">{n}</p>)}

      <ul className="m-rows m-setup-more">
        <li><button type="button" className="m-row quiet" aria-expanded={more} onClick={() => { touchHaptic('select'); setMore(!more); }} data-testid="setup-more">
          <span className="m-row-text"><span className="m-row-line">More options</span><small>{[watching ? 'Watching every AI' : null, lobby.industry && !lobby.blitz ? 'Industry on' : null, lobby.provinces && !lobby.blitz ? 'Provinces on' : null, lobby.missions && !lobby.blitz ? 'Missions on' : null, lobby.mobilization && !lobby.blitz ? 'Mobilization on' : null, lobby.liveFeedback ? 'Live game feedback on' : null].filter(Boolean).join(' · ') || 'Beta rules, watch the AI play, map seed'}</small></span>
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
      <div className="m-sec">Optional rules</div>
      <ul className="m-rows m-setup-teams">
        <li><SwitchRow
          label={<>Industry <span className="m-seg-tag" data-testid="industry-beta">Beta</span></>}
          sub={lobby.blitz ? 'Available in Standard games.' : INDUSTRY_DESCRIPTION}
          on={Boolean(lobby.industry && !lobby.blitz)}
          disabled={Boolean(lobby.blitz)}
          testid="setup-industry"
          onChange={(on) => onChange(setIndustry(lobby, on))}
        /></li>
        <li><SwitchRow
          label={<>Provinces &amp; Outposts <span className="m-seg-tag" data-testid="beta-tag-provinces">Beta</span></>}
          sub={lobby.blitz ? 'Available in Standard games.' : PROVINCES_DESCRIPTION}
          on={Boolean(lobby.provinces && !lobby.blitz)}
          disabled={Boolean(lobby.blitz)}
          testid="setup-provinces"
          onChange={(on) => onChange(setProvinces(lobby, on))}
        /></li>
        <li><SwitchRow
          label={<>Campaign Mobilization <span className="m-seg-tag" data-testid="beta-tag-mobilization">Beta</span></>}
          sub={lobby.blitz ? 'Available in Standard games.' : MOBILIZATION_DESCRIPTION}
          on={Boolean(lobby.mobilization && !lobby.blitz)}
          disabled={Boolean(lobby.blitz)}
          testid="setup-mobilization"
          onChange={(on) => onChange(setMobilization(lobby, on))}
        /></li>
        <li><SwitchRow
          label={<>Mission trees <span className="m-seg-tag" data-testid="beta-tag-missions">Beta</span></>}
          sub={lobby.blitz ? 'Available in Standard games.' : MISSIONS_DESCRIPTION}
          on={Boolean(lobby.missions && !lobby.blitz)}
          disabled={Boolean(lobby.blitz)}
          testid="setup-missions"
          onChange={(on) => onChange(setMissions(lobby, on))}
        /></li>
      </ul>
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
