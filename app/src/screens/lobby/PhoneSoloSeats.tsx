// Phone Single Player seats: your empire as a large card, the rivals as a short list with a − / + count, and
// teams kept out of the way until the player wants them. The desktop seats table stays as it is; this edits the
// same lobby through the same helpers (setSlot, addSlot, removeSlot), so both build the same game.
import { useEffect, useId, useRef, useState } from 'react';
import { FACTION_INFO } from '../../data';
import { touchHaptic } from '../../feel/haptics';
import { MAX_PLAYERS } from '../../gameSetup';
import { addSlot, lockedFor, MIN_SEATS, removeSlot, setSlot, type Lobby } from '../../lobby';
import { FactionPicker } from '../../ui/FactionPicker';
import { PortraitRoundel } from '../../ui/premium';
import { Icon } from '../../ui/bits';

/** Teams are on when any two empires share one. */
const sharedTeams = (l: Lobby) => new Set(l.slots.map((s) => s.team)).size < l.slots.length;

/** The number a team is shown with: teams in order of first appearance, 1, 2, 3 with no gaps (ids can skip). */
const teamLabels = (l: Lobby) => {
  const order: number[] = [];
  for (const s of l.slots) if (!order.includes(s.team)) order.push(s.team);
  return (team: number) => { const i = order.indexOf(team); return i < 0 ? order.length + 1 : i + 1; };
};

export function PhoneSoloSeats({ lobby, onChange }: { lobby: Lobby; onChange: (l: Lobby) => void }) {
  const [teamsOpen, setTeamsOpen] = useState(() => sharedTeams(lobby));
  const [teamFor, setTeamFor] = useState<number | null>(null);
  const you = lobby.slots[0]!;
  const rivals = lobby.slots.length - 1;
  const watching = you.kind !== 'you';
  // Teams can't be closed while two empires share one: closing would hide a choice that still applies.
  useEffect(() => { if (sharedTeams(lobby)) setTeamsOpen(true); }, [lobby]);

  const step = (by: 1 | -1) => {
    const next = by > 0 ? addSlot(lobby) : removeSlot(lobby, lobby.slots.length - 1);
    if (next === lobby) return;
    touchHaptic('select');
    onChange(next);
  };
  const toggleTeams = () => {
    touchHaptic('select');
    if (teamsOpen) {
      // Closing teams means everyone for themselves: every empire back on its own team.
      onChange({ ...lobby, slots: lobby.slots.map((s, i) => ({ ...s, team: i })) });
      setTeamsOpen(false);
    } else setTeamsOpen(true);
  };
  // One name per seat for every heading and label: no "you", "your" or "opponent" while watching.
  const seatName = (i: number) => {
    const f = lobby.slots[i]!.faction;
    if (!watching && i === 0) return 'your empire';
    if (f !== 'Random') return FACTION_INFO[f].name;
    return watching ? `empire ${i + 1}` : `opponent ${i}`;
  };
  const seatLabel = (i: number) => watching ? `Empire ${i + 1}` : i === 0 ? 'Your' : `Opponent ${i}`;
  const teamCount = new Set(lobby.slots.map((s) => s.team)).size;
  const label = teamLabels(lobby);

  return (
    <section className="lobby-card phone-seats" data-testid="phone-seats">
      <div className="ps-label">{watching ? 'An AI plays this empire' : 'You play'}</div>
      <div className={`ps-you ${teamsOpen ? 'with-team' : ''}`}>
        <FactionPicker variant="hero" chooseTitle={watching ? 'Choose an empire' : undefined} value={you.faction} locked={watching ? undefined : lockedFor(you)} label={watching ? 'Empire 1 faction' : 'Your faction'} onChange={(faction) => onChange(setSlot(lobby, 0, { faction }))} />
        {teamsOpen && <TeamChip n={label(you.team)} onClick={() => setTeamFor(0)} label={watching ? 'Empire 1 team' : 'Your team'} />}
      </div>

      <div className="ps-head">
        <h3 id="ps-rivals">{watching ? 'Other empires' : 'Opponents'}</h3>
        <div className="ps-stepper" role="group" aria-labelledby="ps-rivals">
          <button type="button" className="ps-step" aria-label={watching ? 'One fewer empire' : 'One fewer opponent'} disabled={lobby.slots.length <= MIN_SEATS} onClick={() => step(-1)}>−</button>
          <output className="ps-count" aria-live="polite" aria-label={watching ? `${rivals} other empires` : `${rivals} opponents`}>{rivals}</output>
          <button type="button" className="ps-step" aria-label={watching ? 'One more empire' : 'One more opponent'} disabled={lobby.slots.length >= MAX_PLAYERS} onClick={() => step(1)}>+</button>
        </div>
      </div>
      <ul className="ps-list">
        {lobby.slots.slice(1).map((s, k) => {
          const i = k + 1;
          return (
            <li key={i} className={`ps-row ${teamsOpen ? 'with-team' : ''}`} data-testid="ps-rival">
              <FactionPicker variant="row" chooseTitle={watching ? 'Choose an empire' : 'Choose an opponent'} short={teamsOpen} value={s.faction} label={`${seatLabel(i)} faction`} onChange={(faction) => onChange(setSlot(lobby, i, { faction }))} />
              {teamsOpen && <TeamChip n={label(s.team)} onClick={() => setTeamFor(i)} label={`${seatLabel(i)} team`} />}
              {lobby.slots.length > MIN_SEATS && (
                <button type="button" className="ps-remove" aria-label={`Remove ${seatName(i)}`} onClick={() => { touchHaptic('select'); onChange(removeSlot(lobby, i)); }}>
                  <Icon name="ui-cross" size={12} />
                </button>
              )}
            </li>
          );
        })}
      </ul>

      <button type="button" className="ps-teams" role="switch" aria-checked={teamsOpen} onClick={toggleTeams} data-testid="ps-teams">
        <span className="ps-teams-label">Teams</span>
        <span className="ps-teams-value">{!teamsOpen ? 'Everyone for themselves' : sharedTeams(lobby) ? `${teamCount} ${teamCount === 1 ? 'team' : 'teams'}` : 'Tap a team to group empires'}</span>
        <span className="ps-switch" aria-hidden="true" />
      </button>

      {teamFor !== null && (
        <TeamSheet lobby={lobby} seat={teamFor} who={seatName(teamFor)} label={label} onClose={() => setTeamFor(null)}
          onPick={(team) => { touchHaptic('select'); onChange(setSlot(lobby, teamFor, { team })); setTeamFor(null); }} />
      )}
    </section>
  );
}

function TeamChip({ n, onClick, label }: { n: number; onClick: () => void; label: string }) {
  return (
    <button type="button" className="ps-team-chip" aria-label={`${label}: Team ${n}`} onClick={() => { touchHaptic('select'); onClick(); }}>
      Team {n}<span className="faction-chevron" aria-hidden="true" />
    </button>
  );
}

const used = (l: Lobby, team: number) => l.slots.some((s) => s.team === team);
/** The teams a seat can join: every team in use, in display order, then one unused id as a new team. */
const sheetTeams = (l: Lobby) => {
  const order: number[] = [];
  for (const s of l.slots) if (!order.includes(s.team)) order.push(s.team);
  let fresh = 0;
  while (order.includes(fresh)) fresh++;
  if (fresh < MAX_PLAYERS) order.push(fresh);
  return order;
};

/** A bottom sheet: one row per team, with the empires already on it. Teammates share vision and victory. */
function TeamSheet({ lobby, seat, who, label, onPick, onClose }: { lobby: Lobby; seat: number; who: string; label: (team: number) => number; onPick: (team: number) => void; onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  useEffect(() => { const el = ref.current; if (el && !el.open) el.showModal(); }, []);
  const slot = lobby.slots[seat]!;
  return (
    <dialog ref={ref} className="ps-sheet" aria-labelledby={titleId} onClose={onClose}
      onClick={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <div className="ps-sheet-grip" aria-hidden="true" />
      <h3 id={titleId}>Team for {who}</h3>
      <p className="ps-sheet-lede">Teammates share vision and win together.</p>
      <div className="ps-sheet-list" role="radiogroup" aria-labelledby={titleId}>
        {sheetTeams(lobby).filter((t) => used(lobby, t) || lobby.slots.some((s, i) => i !== seat && s.team === slot.team)).map((t) => {
          const members = lobby.slots.map((s, i) => ({ s, i })).filter(({ s, i }) => s.team === t && i !== seat);
          return (
            <button key={t} type="button" role="radio" aria-checked={slot.team === t} className={`ps-sheet-row ${slot.team === t ? 'on' : ''}`} onClick={() => onPick(t)}>
              <span className="ps-sheet-team">{used(lobby, t) ? `Team ${label(t)}` : 'New team'}</span>
              <span className="ps-sheet-members">
                {members.length === 0 ? <span className="ps-sheet-empty">{slot.team === t ? 'Just this empire' : 'No one yet'}</span>
                  : members.map(({ s, i }) => <PortraitRoundel key={i} faction={s.faction} size={28} eager />)}
              </span>
              {slot.team === t && <Icon name="ui-check" size={14} className="ui-mark" />}
            </button>
          );
        })}
      </div>
    </dialog>
  );
}
