// The bridge to screens the phone shell has not rebuilt yet. This is the ONLY file under mobile/ that may import
// the game's older panels (mobile/boundary.test.ts enforces it). Each increment of docs/design/phone-native/03-plan.md
// replaces something here with a phone-native part and deletes the import; the file goes when nothing is left.
import { useEffect, useState } from 'react';
import { useCelebration } from '../celebrate/MomentLane';
import { heldMoment } from '../celebrate/moments';
import { Minimap } from '../map/Minimap';
import { currentCampaign, useGame } from '../store';
import { confirmEndTurn } from '../turnReady';
import type { CityView, PlayerView } from '../types';
import { useAdvisor } from '../ui/advisorModel';
import { CityPanel } from '../ui/CityPanel';
import { EndTurnConfirmation } from '../ui/EndTurnConfirmation';
import { HoardReadout, TombReadout } from '../ui/FactionGoalProgress';
import { AccountDialog } from '../ui/AccountDialog';
import { EarlierTurnDialog } from '../ui/EarlierTurnDialog';
import { GoalActionRow } from '../ui/GoalActions';
import { PhoneSheet } from '../ui/PhoneSheet';
import { notePhoneNext } from '../ui/PhoneNextBuild';
import { PingControl } from '../ui/PingControl';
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

/** Faction readouts that used to sit in the top bar (Egypt's tomb, Switzerland's reserve), as small plaques on the supply rail. */
export function LegacyReadouts({ view }: { view: PlayerView }) {
  const tomb = !!view.actions?.tomb?.working;
  const hoard = !!view.faction_goal && view.players.find((p) => p.id === view.me)?.faction === 'Switzerland';
  if (!tomb && !hoard) return null;
  return <>
    {tomb && <TombReadout view={view} short />}
    {hoard && <span className="stat"><HoardReadout view={view} /></span>}
  </>;
}

/** The world map button and the team Ping button, in the map tools column. */
export function LegacyMapTools() {
  return <><Minimap /><PingControl /></>;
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
