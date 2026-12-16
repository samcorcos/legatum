// The bridge to screens the desktop frame has not rebuilt yet. This is the ONLY file under desktop/ that may import
// the game's older panels (desktop/boundary.test.ts enforces it). Each increment of
// docs/design/desktop-native/03-plan.md replaces something here and deletes the import.
import { memo } from 'react';
import { useGame } from '../store';
import { confirmEndTurn } from '../turnReady';
import type { PlayerView } from '../types';
import { PointReadyChip } from '../ui/ageCard/PointReadyChip';
import { CitiesButton } from '../ui/CitiesOverview';
import { EndTurnConfirmation } from '../ui/EndTurnConfirmation';
import { HoardReadout, TombReadout } from '../ui/FactionGoalProgress';
import { GameMenu } from '../ui/GameMenu';
import { PingControl } from '../ui/PingControl';
import { SeatBar } from '../ui/SeatBar';
import { TrainingLine } from '../ui/Training';
import { LastTurnButton } from '../ui/TurnReport';
import { VpTrack } from '../ui/VpTrack';

/** The strip's menu button: the game's own menu (it also runs the play clock) until the pause page exists (increment 4). */
export const LegacyMenu = memo(GameMenu);

/** The strip's Cities button (the Cities page takes its place in increment 6). */
export const LegacyCities = CitiesButton;

/** A faction's own readout (Egypt's tomb, Switzerland's Reserve) and the Age card chip. The chip's quiet form shows its
 * card, which is in the Victory race: `onShowCard` opens the race when the card is not on screen. */
export function LegacyReadouts({ view, onShowCard }: { view: PlayerView; onShowCard: () => void }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const hoard = !!view.faction_goal && view.players.find((p) => p.id === view.me)?.faction === 'Switzerland';
  return <>
    <TombReadout view={view} short />
    {hoard && <span className="stat"><HoardReadout view={view} /></span>}
    <span style={{ display: 'contents' }} onClick={(e) => { if ((e.target as Element).closest('[data-testid="age-card-chip"]') && !document.querySelector('[data-advisor="age-card"]')) onShowCard(); }}>
      <PointReadyChip view={view} orders={orders} errors={errors} />
    </span>
  </>;
}

/** The console's quiet links: the way back to the last turn's report, and Ping when there is a human teammate. */
export function LegacyTurnTools() {
  return <><LastTurnButton /><PingControl /></>;
}

/** The turn block's line for a training game. */
export const LegacyTrainingLine = TrainingLine;

/** The rail's list for this turn: what still needs you, cities under attack, the goal, cities, orders and seats (the
 * decision list and the report move into the rail's own rows in increment 6). */
export function LegacyThisTurn({ onDone }: { onDone: () => void }) {
  return <SeatBar phoneDetails onDone={onDone} />;
}

/** The Victory race as it is today (the leaders, the rivals table, the coalition, your goal and the Age cards), in the
 * rail until the Victory race and Empires pages exist (increments 5 and 6). */
export function LegacyRace() {
  // The race's own styles are written for the old sidebar's class.
  return <div className="right-sidebar"><VpTrack showGoal /></div>;
}

/** Ending the turn with decisions left still asks in today's dialog (the console asks from increment 4). */
export function LegacyEndTurn() {
  return <EndTurnConfirmation onConfirm={confirmEndTurn} />;
}
