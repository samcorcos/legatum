// The bridge to screens the phone shell has not rebuilt yet. This is the ONLY file under mobile/ that may import
// the game's older panels (mobile/boundary.test.ts enforces it). Each increment of docs/design/phone-native/03-plan.md
// replaces something here with a phone-native part and deletes the import; the file goes when nothing is left.
import { useEffect, useState } from 'react';
import { useCelebration } from '../celebrate/MomentLane';
import { heldMoment } from '../celebrate/moments';
import { useGame } from '../store';
import type { CityView, PlayerView } from '../types';
import { useAdvisor } from '../ui/advisorModel';
import { CityPanel } from '../ui/CityPanel';
import { PhoneSheet } from '../ui/PhoneSheet';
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

/** The older full city sheet, for what the city page does not carry yet (Raze, where to build, upgrade chains, offers). */
/** The shell's Next pill, like the old layout's: remember the city it opened, so the advisor's pick there is ringed (ui/PhoneNextBuild.tsx). */
export { notePhoneNext };

export function LegacyCityPanel({ city, view, onClose }: { city: CityView; view: PlayerView; onClose: () => void }) {
  // Escape puts it away, back to the city page it was opened from (an open dialog above it, or the raze question inside it, takes Escape first).
  useEffect(() => {
    // Capture phase, ahead of the map's Escape, which would put the whole city away.
    const close = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented || document.querySelector('dialog[open], [role="alertdialog"]')) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      onClose();
    };
    window.addEventListener('keydown', close, true);
    return () => window.removeEventListener('keydown', close, true);
  }, [onClose]);
  return <PhoneSheet label={city.name} onClose={onClose}><CityPanel city={city} view={view} /></PhoneSheet>;
}

/** A city that is not yours to run still opens its old phone sheet (aircraft have their tray and page: trays/AirTray.tsx). */
export function LegacySelectionSheet({ view }: { view: PlayerView }) {
  const selection = useGame((s) => s.selection);
  const placing = useGame((s) => !!s.place);
  const yieldsLesson = useAdvisor((s) => s.showing === 'mapYields');
  const [, force] = useState(0);
  useEffect(() => force((n) => n + 1), [selection?.kind, selection?.id]);
  const city = selection?.kind === 'city' ? view.cities.find((c) => c.id === selection.id) : null;
  if (!city) return null;
  return (
    <PhoneSheet key={`${selection?.kind}-${selection?.id}`} label={city.name} onClose={() => useGame.getState().select(null)}
      collapse={yieldsLesson || placing}
      peek={(expand) => <CityPanel city={city} view={view} peek={() => { if (yieldsLesson) useAdvisor.getState().skip('mapYields', view.turn); expand(); }} />}>
      <CityPanel city={city} view={view} />
    </PhoneSheet>
  );
}
