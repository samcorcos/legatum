import { useState, type ReactNode } from 'react';
import { useGame } from '../../store';
import { factionColor } from '../../theme';
import { empireCap, humanFactions, useAccess, type Access } from '../../access';
import { AccountDialog } from '../../ui/AccountDialog';
import { FactionPicker } from '../../ui/FactionPicker';
import { OpenSeatButton, RemoveSeatButton } from '../../ui/HostSeatButtons';
import { Icon } from '../../ui/bits';
import { Tip } from '../../ui/Tip';
import { MAX_PLAYERS } from '../../gameSetup';
import { activeCount, addSlot, lockedFor, slotColorFactions, removeSlot, setSlot, slotKinds, type FactionChoice, type Lobby, type LobbyMode, type Slot, type SlotKind } from '../../lobby';
import { guestLock, type StagingState } from '../../staging';

const KIND_LABEL: Record<SlotKind, string> = { you: 'You', human: 'Human', ai: 'AI', closed: 'Closed' };

/** The staging room as seen from one browser. */
export interface RoomView {
  state: StagingState;
  /** A network player's view (read-only settings) rather than the host's. */
  guest: boolean;
  /** Guest: the seat this browser holds. */
  mySeat?: number | null;
  /** Guest: what to show in an open seat's name cell (a Take seat button, or your own controls). */
  renderOpen?: (seat: number) => ReactNode;
  /** Guest: pick the faction of the seat this browser holds, in that seat's own row. */
  onMyFaction?: (faction: FactionChoice) => void;
}

/** The seats table. Without `onChange` it's read-only. */
export function SeatsTable({
  lobby,
  shown = lobby,
  onChange,
  room,
}: {
  lobby: Lobby;
  /** The seats as displayed, when they differ from the edited lobby (network players' own picks). */
  shown?: Lobby;
  onChange?: (l: Lobby) => void;
  room?: RoomView;
}) {
  const access = useAccess();
  /** An edit that needs an account, made once the player has one. */
  const [pending, setPending] = useState<((l: Lobby) => Lobby) | null>(null);
  const empires = activeCount(lobby);
  const full = empires >= empireCap(access);
  const edit = (change: (l: Lobby) => Lobby) => {
    const next = change(lobby);
    const count = activeCount(next);
    if (count > empires && count > empireCap(access)) setPending(() => change);
    else onChange?.(next);
  };
  // From the seats as shown: an online player's own pick changes what Random can still draw.
  const colored = slotColorFactions(shown, access);
  // Single Player: only your own seat has a name, so it sits beside "You" and the faction gets the width.
  const compact = lobby.mode === 'solo';
  return (
    <section className="lobby-card lobby-seats">
      <div className="lobby-card-head">
        <h3>Empires</h3>
        <span className="muted">
          {empires} of {MAX_PLAYERS} seats
        </span>
      </div>
      <div className={`seat-table ${compact ? 'compact' : ''}`} role="table" aria-label="Seats">
        <div className="seat-row head" role="row">
          <span />
          <span className="lbl">Seat</span>
          {!compact && <span className="lbl">{room ? 'Player' : 'Name'}</span>}
          <span className="lbl">Faction</span>
          <span className="lbl">Team</span>
          <span />
        </div>
        {lobby.slots.map((s, i) => (
          <SeatRow
            key={i}
            index={i}
            slot={shown.slots[i] ?? s}
            mode={lobby.mode}
            access={access}
            color={colored[i] == null ? '#3a3f47' : factionColor(colored[i]!)}
            canRemove={!!onChange && i > 0 && lobby.slots.length > 2}
            onChange={onChange ? (patch) => edit((l) => setSlot(l, i, patch)) : undefined}
            onRemove={() => onChange?.(removeSlot(lobby, i))}
            room={room}
            compact={compact}
            peoplesTest={lobby.peoplesTest}
          />
        ))}
      </div>
      {onChange && lobby.slots.length < MAX_PLAYERS && (
        <button className="btn add-seat" onClick={() => edit(addSlot)}>
          {full ? <><Icon name="mark-lock" size={12} className="ui-mark" /> Add empire {empires + 1} with a free account</> : '+ Add an AI empire'}
        </button>
      )}
      {pending && <AccountDialog onClose={() => setPending(null)} onSignedIn={() => { setPending(null); onChange?.(pending(lobby)); }} />}
    </section>
  );
}

function Occupancy({ room, seat }: { room: RoomView; seat: number }) {
  const local = useGame((s) => s.net?.status.is_local);
  const mySeat = useGame((s) => s.stagingSeat);
  const busy = useGame((s) => s.busy);
  const releaseSeat = useGame((s) => s.releaseStagingSeat);
  const removePlayer = useGame((s) => s.removeStagingPlayer);
  const o = room.state.occupants[seat];
  if (!o) return <span className="occupant empty">Open · waiting for a player…</span>;
  const status = !o.connected ? 'not connected' : o.is_host ? 'host' : o.ready ? 'Ready' : 'not ready';
  return (
    <span className={`occupant ${o.ready || o.is_host ? 'ready' : ''}`}>
      <span className="occupant-name">{o.name}</span>
      <span className="occupant-status">
        {o.ready && !o.is_host && <><Icon name="ui-check" size={12} className="ui-mark" /> </>}
        {status}
      </span>
      {!room.guest && local && seat !== mySeat && !o.is_host && !o.connected && (
        <OpenSeatButton name={o.name} disabled={!!busy} onOpen={() => releaseSeat(seat)} />
      )}
      {!room.guest && local && seat !== mySeat && !o.is_host && o.connected && (
        <RemoveSeatButton name={o.name} disabled={!!busy} onRemove={() => removePlayer(seat)} />
      )}
    </span>
  );
}

function SeatRow({
  index,
  slot,
  mode,
  access,
  color,
  canRemove,
  onChange,
  onRemove,
  room,
  compact = false,
  peoplesTest,
}: {
  peoplesTest?: boolean;
  index: number;
  slot: Slot;
  mode: LobbyMode;
  access: Access;
  color: string;
  canRemove: boolean;
  onChange?: (patch: Partial<Slot>) => void;
  onRemove: () => void;
  room?: RoomView;
  compact?: boolean;
}) {
  const closed = slot.kind === 'closed';
  const kinds = slotKinds(mode);
  const kindLabel = (k: SlotKind) => (mode === 'host' && k === 'human' ? 'Online player' : KIND_LABEL[k]);
  const readOnly = !onChange;
  const networkSeat = !!room && (slot.kind === 'human' || slot.kind === 'you');
  const youLabel = room?.guest ? 'Host' : mode === 'host' ? 'You · host' : 'You';
  const mine = room?.guest && room.mySeat === index;

  let nameCell: ReactNode = null;
  // An AI empire is known by its people in the game, so its seat has no name to set.
  if (closed || slot.kind === 'ai') nameCell = null;
  else if (room?.guest && slot.kind === 'human' && room.renderOpen) nameCell = room.renderOpen(index);
  else if (networkSeat && slot.kind === 'human') nameCell = <Occupancy room={room!} seat={index} />;
  else if (readOnly) nameCell = <span className="seat-text">{slot.name}</span>;
  else
    nameCell = (
      <input
        className="lobby-input"
        value={slot.name}
        maxLength={24}
        aria-label={`Seat ${index + 1} name`}
        placeholder="Name"
        onChange={(e) => onChange?.({ name: e.target.value })}
      />
    );

  return (
    <div className={`seat-row ${closed ? 'closed' : ''} ${mine ? 'mine' : ''}`} role="row" style={{ ['--pc' as string]: color }}>
      <span className="seat-swatch" aria-hidden />
      <span className={compact ? 'seat-who' : undefined}>
        {mine ? (
          <span className="seat-you">You</span>
        ) : !readOnly && mode === 'solo' && index === 0 ? (
          <select
            className="lobby-select"
            value={slot.kind}
            aria-label="Seat 1 type"
            onChange={(e) => onChange?.({ kind: e.target.value as SlotKind })}
          >
            <option value="you">{youLabel}</option>
            <option value="ai">{kindLabel('ai')}</option>
          </select>
        ) : slot.kind === 'you' ? (
          <span className="seat-you">{youLabel}</span>
        ) : readOnly || index === 0 || kinds.length < 2 ? (
          // A Single Player rival seat is always an AI: the × removes it, so there is nothing to choose.
          <span className="seat-text muted">{kindLabel(slot.kind)}</span>
        ) : (
          <select
            className="lobby-select"
            value={slot.kind}
            aria-label={`Seat ${index + 1} type`}
            onChange={(e) => onChange?.({ kind: e.target.value as SlotKind })}
          >
            {kinds.map((k) => (
              <option key={k} value={k}>
                {kindLabel(k)}
              </option>
            ))}
          </select>
        )}
        {compact && nameCell}
      </span>
      {!compact && <span>{nameCell}</span>}
      <span>
        {/* Every player picks their faction in their own seat's row; everyone else sees it there. */}
        {!closed && (mine && room?.onMyFaction ? (
          <FactionPicker value={slot.faction} label="Your faction" own peoplesTest={peoplesTest} onChange={room.onMyFaction}
            // The host's account covers the room: only a room that lists its factions limits its guests.
            locked={guestLock(room.state, access)} randomFrom={room.state.config.human_factions?.length ? room.state.config.human_factions : undefined} />
        ) : (
          // Online players pick their own faction; the greyed-out picker says so on hover or tap.
          <Tip content={!readOnly && networkSeat && slot.kind === 'human' ? 'Each online player picks their own faction.' : null}>
            <FactionPicker
              value={slot.faction}
              peoplesTest={peoplesTest}
              label={`Seat ${index + 1} faction`}
              own={slot.kind === 'you'}
              // Only your own seat: another player's faction is theirs to choose.
              locked={!readOnly && slot.kind === 'you' ? lockedFor(slot, access) : undefined}
              randomFrom={!readOnly && slot.kind !== 'ai' ? humanFactions(access) : undefined}
              disabled={readOnly || (networkSeat && slot.kind === 'human')}
              onChange={(faction) => onChange?.({ faction })}
            />
          </Tip>
        ))}
      </span>
      <span>
        {!closed &&
          (readOnly ? (
            <span className="seat-text">Team {slot.team + 1}</span>
          ) : (
            <select
              className="lobby-select"
              value={slot.team}
              aria-label={`Seat ${index + 1} team`}
              onChange={(e) => onChange?.({ team: Number(e.target.value) })}
            >
              {Array.from({ length: MAX_PLAYERS }, (_, t) => (
                <option key={t} value={t}>
                  Team {t + 1}
                </option>
              ))}
            </select>
          ))}
      </span>
      <span>
        {canRemove && (
          <button className="x seat-remove" onClick={onRemove} title="Remove this seat" aria-label={`Remove seat ${index + 1}`}>
            <Icon name="ui-cross" size={11} />
          </button>
        )}
      </span>
    </div>
  );
}
