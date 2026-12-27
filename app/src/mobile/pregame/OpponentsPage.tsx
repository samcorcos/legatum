// Opponents page on a phone (docs/design/phone-native/02-spec.md, section 14; decision 2026-12/18):
// a Teams switch at the top, one labelled row per opponent (plus your own empire first when Teams is on),
// and Done in the dock. Tapping a seat opens the people roster for that seat.
import { useEffect, useState } from 'react';
import { FACTION_INFO } from '../../data';
import { touchHaptic } from '../../feel/haptics';
import { leaderPortraitUrl } from '../../brand/ornaments';
import { lockedFor, setSlot, type FactionChoice, type Lobby } from '../../lobby';
import { seatLabel, seatName, sharedTeams, teamCount, teamLabels, watchingAll } from '../../lobbySeats';
import { Icon } from '../../ui/index';
import { Page, Portrait, SwitchRow } from '../kit/Page';
import { PeopleRoster } from './PeopleRoster';
import { TeamSheet } from './TeamSheet';
import './pregame.css';

/** Mutually exclusive sub-surface for editing one seat's faction or team. */
export type OpponentModal =
  | { kind: 'none' }
  | { kind: 'faction'; seat: number }
  | { kind: 'team'; seat: number };

/** Clamp a seat modal against the live slot list and Teams toggle so out-of-bounds indices never render. */
export function resolveOpponentModal(modal: OpponentModal, slotCount: number, teamsOn: boolean): OpponentModal {
  if (modal.kind === 'none') return modal;
  if (modal.seat < 0 || modal.seat >= slotCount) return { kind: 'none' };
  if (modal.kind === 'team' && !teamsOn) return { kind: 'none' };
  return modal;
}

/** One-line summary of the opponent seats for SoloSetup's summary row (e.g. "5 random peoples",
 * "Sparta, Rome and 3 random", with " · 3 teams" when teams are shared). */
export function opponentsSummary(lobby: Lobby): string {
  const rivals = lobby.slots.slice(1);
  const named: string[] = [];
  let rand = 0;
  for (const s of rivals) {
    if (s.faction === 'Random') rand++;
    else named.push(FACTION_INFO[s.faction].name);
  }
  let base: string;
  if (named.length === 0) {
    base = `${rand} random ${rand === 1 ? 'people' : 'peoples'}`;
  } else if (rand === 0) {
    base = named.length === 1
      ? named[0]!
      : `${named.slice(0, -1).join(', ')} and ${named[named.length - 1]}`;
  } else {
    base = `${named.join(', ')} and ${rand} random`;
  }
  if (sharedTeams(lobby)) {
    const tc = teamCount(lobby);
    return `${base} · ${tc} ${tc === 1 ? 'team' : 'teams'}`;
  }
  return base;
}

export function OpponentsPage({ lobby, teamsOn, onToggleTeams, onChange, onClose }: {
  lobby: Lobby;
  teamsOn: boolean;
  onToggleTeams: (on: boolean) => void;
  onChange: (l: Lobby) => void;
  onClose: () => void;
}) {
  const [modal, setModal] = useState<OpponentModal>({ kind: 'none' });
  const activeModal = resolveOpponentModal(modal, lobby.slots.length, teamsOn);
  useEffect(() => {
    if (modal.kind !== 'none' && activeModal.kind === 'none') setModal({ kind: 'none' });
  }, [modal.kind, activeModal.kind]);
  const watching = watchingAll(lobby);
  const label = teamLabels(lobby);
  const you = lobby.slots[0]!;

  if (activeModal.kind === 'faction') {
    const seat = activeModal.seat;
    const slot = lobby.slots[seat];
    if (slot) {
      const seatTitle = seat === 0 ? (watching ? 'Choose an empire' : 'Your people') : watching ? 'Choose an empire' : 'Choose an opponent';
      return (
        <PeopleRoster
          value={slot.faction}
          seat={{ title: seatTitle, own: seat === 0 && !watching, locked: seat === 0 && !watching ? lockedFor(you) : undefined, missions: lobby.missions && !lobby.blitz }}
          onPick={(faction: FactionChoice) => { onChange(setSlot(lobby, seat, { faction })); setModal({ kind: 'none' }); }}
          onClose={() => setModal({ kind: 'none' })}
        />
      );
    }
  }

  const indices = teamsOn ? lobby.slots.map((_, i) => i) : lobby.slots.slice(1).map((_, k) => k + 1);
  const teamSeat = activeModal.kind === 'team' ? activeModal.seat : null;

  return (
    <Page
      title={watching ? 'Other empires' : 'Opponents'}
      onBack={onClose}
      className="m-opponents"
      testid="opponents-page"
      over={teamSeat !== null && (
        <TeamSheet
          lobby={lobby}
          seat={teamSeat}
          who={seatName(lobby, teamSeat)}
          label={label}
          onClose={() => setModal({ kind: 'none' })}
          onPick={(team) => { touchHaptic('select'); onChange(setSlot(lobby, teamSeat, { team })); setModal({ kind: 'none' }); }}
        />
      )}
      dock={
        <button type="button" className="m-go" data-testid="opponents-done" onClick={() => { touchHaptic('select'); onClose(); }}>
          Done
        </button>
      }
    >
      <ul className="m-rows m-opp-teams">
        <li>
          <SwitchRow
            label="Teams"
            on={teamsOn}
            testid="setup-teams"
            sub={!teamsOn ? 'Everyone for themselves' : sharedTeams(lobby) ? `${teamCount(lobby)} teams · teammates share vision and win together` : 'Tap a team chip to group empires'}
            onChange={onToggleTeams}
          />
        </li>
      </ul>
      <ul className="m-rows m-opp-list" data-testid="opponents-list">
        {indices.map((i) => {
          const s = lobby.slots[i]!;
          const peopleName = s.faction === 'Random' ? 'Random people' : FACTION_INFO[s.faction].name;
          const roleLine = i === 0
            ? (watching ? 'Empire 1' : 'You')
            : (watching ? `Empire ${i + 1}` : `Opponent ${i}`);
          return (
            <li key={i} className="m-opp-item" data-testid="opponent-row">
              <button
                type="button"
                className="m-row m-opp-pick"
                aria-label={`${seatLabel(lobby, i)} faction: ${s.faction === 'Random' ? 'Random people' : FACTION_INFO[s.faction].name}`}
                onClick={() => { touchHaptic('select'); setModal({ kind: 'faction', seat: i }); }}
              >
                <Portrait
                  url={s.faction === 'Random' ? null : leaderPortraitUrl(s.faction, true)}
                  large={s.faction === 'Random' ? null : leaderPortraitUrl(s.faction)}
                  size={40}
                />
                <span className="m-row-text">
                  <span className="m-row-line"><b>{peopleName}</b></span>
                  <small>{roleLine}</small>
                </span>
                <Icon name="ui-chevron-down" size={14} className="m-chev" />
              </button>
              {teamsOn && (
                <button
                  type="button"
                  className="m-team-chip"
                  aria-label={`${seatLabel(lobby, i)} team: Team ${label(s.team)}`}
                  data-testid="team-chip"
                  onClick={() => { touchHaptic('select'); setModal({ kind: 'team', seat: i }); }}
                >
                  Team {label(s.team)}<Icon name="ui-chevron-down" size={10} />
                </button>
              )}
            </li>
          );
        })}
      </ul>
    </Page>
  );
}
