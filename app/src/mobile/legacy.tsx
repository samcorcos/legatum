// The bridge to screens the phone shell has not rebuilt yet. This is the ONLY file under mobile/ that may import
// the game's older panels (mobile/boundary.test.ts enforces it). Each increment of docs/design/phone-native/03-plan.md
// replaces something here with a phone-native part and deletes the import; the file goes when nothing is left.
import { useEffect, useState } from 'react';
import { useCelebration } from '../celebrate/MomentLane';
import { heldMoment } from '../celebrate/moments';
import { hasUnlimitedAirRange, strikeRange } from '../airWing';
import { itemName } from '../data';
import { Minimap } from '../map/Minimap';
import { currentCampaign, useGame } from '../store';
import { confirmEndTurn } from '../turnReady';
import type { CityView, PlayerView, UnitView } from '../types';
import { useAdvisor } from '../ui/advisorModel';
import { AirWing } from '../ui/AirWing';
import { CityPanel } from '../ui/CityPanel';
import { EndTurnConfirmation } from '../ui/EndTurnConfirmation';
import { HoardReadout, TombReadout } from '../ui/FactionGoalProgress';
import { AccountDialog } from '../ui/AccountDialog';
import { EarlierTurnDialog } from '../ui/EarlierTurnDialog';
import { SettingsDialog } from '../ui/SettingsDialog';
import { GoalActionRow } from '../ui/GoalActions';
import { CampaignRows } from '../ui/Campaigns';
import { PhoneSheet } from '../ui/PhoneSheet';
import { notePhoneNext } from '../ui/PhoneNextBuild';
import { PingControl } from '../ui/PingControl';
import { OnlineSeats } from '../ui/SeatBar';
import { UnitPanel } from '../ui/UnitPanel';

/** The menu sheet's file actions and the play clock are the desktop menu's own (ui/GameMenu.tsx), shared, not copied. */
export { pickSaveFile, saveGameToFile, saveHostedGameToFile, useActivePlayClock } from '../ui/GameMenu';
export { openGuide } from '../ui/guideState';
/** The one shared film player (letterboxed on an upright screen) and the moment playback the plates read
 * (mobile/moments/). Both stay where they are: the desktop takeovers use the same ones. */
export { Cinematic } from '../celebrate/Cinematic';
export { useCelebration };

/** The dialogs a menu row still opens: Settings, Account and Load an earlier turn (increment 8 makes them pages). */
export function LegacyMenuDialog({ which, onClose }: { which: 'settings' | 'account' | 'earlier'; onClose: () => void }) {
  const turn = useGame((s) => s.views?.[s.seat]?.turn);
  if (which === 'settings') return <SettingsDialog onClose={onClose} />;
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

/** Rows This turn still borrows from the older panels: a faction goal's action, campaigns, and the online seats
 * (the race and diplomacy increment gives the goal its own row). */
export function LegacyTurnExtras({ view }: { view: PlayerView }) {
  const remote = useGame((s) => s.client?.kind === 'remote' && !!s.net);
  return <div className="m-legacy-extras"><GoalActionRow /><CampaignRows view={view} />{remote && <OnlineSeats />}</div>;
}

/** The older full unit card, now only for a campaign member's army and Call off (the unit page's Campaign row opens it). */
export function LegacyUnitCard({ unit, view, onClose }: { unit: UnitView; view: PlayerView; onClose: () => void }) {
  const name = itemName({ kind: 'Unit', unit: unit.kind }, view.players.find((p) => p.id === unit.owner)?.faction);
  return <PhoneSheet label={name} onClose={onClose}><UnitPanel unit={unit} view={view} /></PhoneSheet>;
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

/** A selected aircraft, or a city that is not yours to run, still opens its old phone sheet (increment 3 replaces them). */
export function LegacySelectionSheet({ view }: { view: PlayerView }) {
  const selection = useGame((s) => s.selection);
  const airPick = useGame((s) => s.selection?.kind === 'air' && s.air.plane === s.selection.id ? s.air.what : null);
  const placing = useGame((s) => !!s.place);
  const yieldsLesson = useAdvisor((s) => s.showing === 'mapYields');
  const [, force] = useState(0);
  useEffect(() => force((n) => n + 1), [selection?.kind, selection?.id]);
  const city = selection?.kind === 'city' ? view.cities.find((c) => c.id === selection.id) : null;
  const plane = selection?.kind === 'air' ? view.aircraft?.find((a) => a.id === selection.id) : null;
  const airCity = plane ? view.cities.find((c) => c.id === plane.city) : null;
  if (!city && !(plane && airCity)) return null;
  const planeName = plane ? itemName({ kind: 'Unit', unit: plane.kind }, view.players.find((p) => p.id === plane.owner)?.faction) : null;
  return (
    <PhoneSheet key={`${selection?.kind}-${selection?.id}-${airPick}`} label={city ? city.name : planeName ?? 'Air wing'} onClose={() => useGame.getState().select(null)}
      collapse={yieldsLesson || placing}
      peek={city ? (expand) => <CityPanel city={city} view={view} peek={() => { if (yieldsLesson) useAdvisor.getState().skip('mapYields', view.turn); expand(); }} />
        : plane && airCity ? <>
          <div className="phone-peek-title"><b>{planeName}</b><span className="air-base">{airCity.name}</span>
            <span className="phone-peek-stats">{hasUnlimitedAirRange(plane.kind) ? 'Any range' : `Range ${strikeRange(plane.kind)}`}</span></div>
          <AirWing city={airCity} view={view} planeId={plane.id} peek />
        </> : undefined}>
      {city ? <CityPanel city={city} view={view} /> : plane && airCity ? <AirWing city={airCity} view={view} planeId={plane.id} /> : null}
    </PhoneSheet>
  );
}
