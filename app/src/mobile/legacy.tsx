// The bridge to screens the phone shell has not rebuilt yet. This is the ONLY file under mobile/ that may import
// the game's older panels (mobile/boundary.test.ts enforces it). Each increment of docs/design/phone-native/03-plan.md
// replaces something here with a phone-native part and deletes the import; the file goes when nothing is left.
import { useCelebration } from '../celebrate/MomentLane';
import { heldMoment } from '../celebrate/moments';
import { notePhoneNext } from '../ui/PhoneNextBuild';

/** The menu sheet's file actions and the play clock are the desktop menu's own (ui/GameMenu.tsx), shared, not copied. */
export { pickSaveFile, saveGameToFile, saveHostedGameToFile, useActivePlayClock } from '../ui/GameMenu';
export { openGuide } from '../ui/guideState';
/** A turn that will not finish: the desktop dialog's save path (the game file and its history), shared, not copied. */
export { saveAndReport } from '../ui/TurnFailureDialog';
// VP on offer opens the desktop's own route to it (the Age card's Pay plate, or the faction act's decision).
export { openPoints } from '../ui/ageCard/openPoints';
/** The one shared film player (letterboxed on an upright screen) and the moment playback the plates read
 * (mobile/moments/). Both stay where they are: the desktop takeovers use the same ones. */
export { Cinematic } from '../celebrate/Cinematic';
export { useCelebration };

/** The turn's story, or a card that asks for a choice, is on screen (This turn waits: it would cover their buttons). */
export function useStoryHolds(): boolean {
  const { active, holding } = useCelebration();
  return holding || heldMoment(active);
}

/** The shell's Next pill, like the old layout's: remember the city it opened, so the advisor's pick there is ringed (ui/PhoneNextBuild.tsx). */
export { notePhoneNext };
