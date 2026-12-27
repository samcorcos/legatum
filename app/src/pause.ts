// Pausing an online game: any seated player can pause it for everyone, and any of them can resume it. While it is
// paused the host holds the turn timer and ends no turn; looking around, planning and Ready still work.
import { feel } from './feel';
import { RemoteClient } from './remote';
import { useGame, type State } from './store';

type PauseState = Pick<State, 'client' | 'net' | 'views' | 'seat'>;

/** Whether the game is paused, as the host last said. */
export const isPaused = (net: PauseState['net']): boolean => net?.pausedBy != null;

/** Whether this browser can pause or resume: seated and connected in an unfinished game whose host takes `pause`. */
export function canPause(s: PauseState): boolean {
  return s.client instanceof RemoteClient && s.client.canPause() && !s.views?.[s.seat]?.finished;
}

/** Who paused, for every player to read; null while the game is not paused. */
export function pausedLine(net: PauseState['net']): string | null {
  if (!net || !isPaused(net)) return null;
  if (net.pausedBy === net.mySeat) return 'You paused the game.';
  return `${net.seats.find((s) => s.seat === net.pausedBy)?.name || 'A player'} paused the game.`;
}

export function setPaused(paused: boolean) {
  const s = useGame.getState();
  if (!canPause(s) || !(s.client as RemoteClient).setPaused(paused)) return;
  feel.select();
}
