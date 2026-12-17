// The bridge to screens the phone shell has not rebuilt yet. This is the ONLY file under mobile/ that may import
// the game's older panels (mobile/boundary.test.ts enforces it). Each increment of docs/design/phone-native/03-plan.md
// replaces something here with a phone-native part and deletes the import; the file goes when nothing is left.
import { useCelebration } from '../celebrate/MomentLane';
import { heldMoment } from '../celebrate/moments';
import { currentCampaign, useGame } from '../store';
import { confirmEndTurn } from '../turnReady';
import type { PlayerView } from '../types';
import { EndTurnConfirmation } from '../ui/EndTurnConfirmation';
import { AccountDialog } from '../ui/AccountDialog';
import { EarlierTurnDialog } from '../ui/EarlierTurnDialog';
import { GoalActionRow } from '../ui/GoalActions';
import { notePhoneNext } from '../ui/PhoneNextBuild';
import { OnlineSeats } from '../ui/SeatBar';

/** The menu sheet's file actions and the play clock are the desktop menu's own (ui/GameMenu.tsx), shared, not copied. */
export { pickSaveFile, saveGameToFile, saveHostedGameToFile, useActivePlayClock } from '../ui/GameMenu';
export { openGuide } from '../ui/guideState';
/** The one shared film player (letterboxed on an upright screen) and the moment playback the plates read
 * (mobile/moments/). Both stay where they are: the desktop takeovers use the same ones. */
export { Cinematic } from '../celebrate/Cinematic';
export { useCelebration };

/** The dialogs a menu row still opens: Account and Load an earlier turn (Settings is a page: pages/SettingsPage.tsx). */
export function LegacyMenuDialog({ which, onClose }: { which: 'account' | 'earlier'; onClose: () => void }) {
  const turn = useGame((s) => s.views?.[s.seat]?.turn);
  if (which === 'account') return <AccountDialog onClose={onClose} />;
  return turn === undefined ? null : <EarlierTurnDialog campaign={currentCampaign()} current={turn} onClose={onClose} />;
}

/** The turn's story, or a card that asks for a choice, is on screen (This turn waits: it would cover their buttons). */
export function useStoryHolds(): boolean {
  const { active, holding } = useCelebration();
  return holding || heldMoment(active);
}

/** The review that asks before a turn ends without an away player (online). */
export function LegacyEndTurnReview() {
  return <EndTurnConfirmation onConfirm={confirmEndTurn} />;
}

/** Rows This turn still borrows from the older panels: a faction goal's action and the online seats (the race and
 * diplomacy increment gives the goal its own row). Campaigns have their own rows (mobile/campaigns/Campaigns.tsx). */
export function LegacyTurnExtras({ view: _view }: { view: PlayerView }) {
  const remote = useGame((s) => s.client?.kind === 'remote' && !!s.net);
  return <div className="m-legacy-extras"><GoalActionRow />{remote && <OnlineSeats />}</div>;
}

/** The shell's Next pill, like the old layout's: remember the city it opened, so the advisor's pick there is ringed (ui/PhoneNextBuild.tsx). */
export { notePhoneNext };
