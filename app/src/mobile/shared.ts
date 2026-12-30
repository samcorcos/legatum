// What the phone shell shares with the desktop UI: the menu's file actions, the play clock, the turn failure's save
// path, the film player and the moment queue. One copy each, used by both layouts. This is
// the ONLY file under mobile/ that may import from the desktop panels' modules (mobile/boundary.test.ts enforces it).
import { useCelebration } from '../celebrate/MomentLane';
import { heldMoment } from '../celebrate/moments';

/** The menu sheet's file actions and the play clock are the desktop menu's own (ui/GameMenu.tsx), shared, not copied. */
export { saveGameToFile, saveHostedGameToFile, useActivePlayClock, useLoadFromFile } from '../ui/GameMenu';
export { openGuide } from '../ui/guideState';
/** Questions about your game: the city page's button, and the bar that answers. */
export { AskCity } from '../ui/ask/AskCity';
/** Provinces: what a governor puts first, and the choice of a city to run by hand. */
export { FocusPicker, ReplacementChoice } from '../ui/ProvinceControls';
export { ProvincePrompts } from '../ui/ProvincePrompts';
export { AskBar } from '../ui/CommandBar';
export { openAsk } from '../ui/ask/askState';
/** A turn that will not finish: the desktop dialog's save path (the game file and its history), shared, not copied. */
export { saveAndReport } from '../ui/TurnFailureDialog';
/** A unit's moves as pips, a bonus move in gilt. */
export { MAX_MOVE_PIPS, MovePips } from '../ui/MovePips';
/** The one shared film player (letterboxed on an upright screen) and the moment playback the plates read
 * (mobile/moments/). Both stay where they are: the desktop takeovers use the same ones. */
export { Cinematic, type FilmScene } from '../celebrate/Cinematic';
export { useCelebration };
/** Your fights are still playing: the turn's story and alarms come after them. */
export { useStoryWaits } from '../celebrate/FightStrip';

/** The turn's story, or a card that asks for a choice, is on screen (This turn waits: it would cover their buttons). */
export function useStoryHolds(): boolean {
  const { active, holding } = useCelebration();
  return holding || heldMoment(active);
}
export { canRemoveSiege, improvementReason, SIEGE_TERRITORY, UPGRADE_TERRITORY } from '../ui/UnitImprovements';
export { TradeAlertPill } from '../ui/TradeAlerts';
export { keepNameTogether } from '../ui/nameWrap';
/** An online connection is over: no tray fills an order, because the banner's Rejoin or Reclaim leads. */
export { useConnectionOver } from '../ui/turnLead';

/** Opens a rename field with the whole name selected, showing its start: plain `select()` scrolls a long name to its end. */
export function openNameField(i: HTMLInputElement): void {
  i.focus();
  i.setSelectionRange(0, i.value.length, 'backward');
  i.scrollLeft = 0;
}
export { ASK_NOTE, ASK_URL, useAskClaude } from '../ui/ask/askClaude';
/** Limited wars: the cities a Peace settles, the desktop peace table's body. */
export { settlementVerdict, SettlementTerms } from '../ui/SettlementTerms';
