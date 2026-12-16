// The bridge to screens the phone shell has not rebuilt yet. This is the ONLY file under mobile/ that may import
// the game's older panels (mobile/boundary.test.ts enforces it). Each increment of docs/design/phone-native/03-plan.md
// replaces something here with a phone-native part and deletes the import; the file goes when nothing is left.
import { memo, useCallback, useEffect, useState } from 'react';
import { hasUnlimitedAirRange, strikeRange } from '../airWing';
import { useCelebration } from '../celebrate/MomentLane';
import { heldMoment } from '../celebrate/moments';
import { itemName } from '../data';
import { Minimap } from '../map/Minimap';
import { useGame } from '../store';
import { confirmEndTurn } from '../turnReady';
import type { PlayerView, UnitView } from '../types';
import { useAdvisor } from '../ui/advisorModel';
import { AirWing } from '../ui/AirWing';
import { CityPanel } from '../ui/CityPanel';
import { EndTurnConfirmation } from '../ui/EndTurnConfirmation';
import { HoardReadout, TombReadout } from '../ui/FactionGoalProgress';
import { GameMenu } from '../ui/GameMenu';
import { PhoneSheet } from '../ui/PhoneSheet';
import { PingControl } from '../ui/PingControl';
import { SeatBar } from '../ui/SeatBar';
import { TurnReport } from '../ui/TurnReport';
import { UnitPanel } from '../ui/UnitPanel';

/** The menu medallion: the game's own menu button (it also runs the play clock) until the phone menu sheet exists. */
export const LegacyMenu = memo(GameMenu);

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

/** This turn: what still needs you, the last report, cities and orders, in the old phone sheet. */
export function LegacyThisTurn({ open, onClose, onOpen }: { open: boolean; onClose: () => void; onOpen: () => void }) {
  const reportShown = useGame((s) => s.reportOpen && !!s.report);
  const { active, holding } = useCelebration();
  // The report waits its turn behind the turn's story and behind any card that asks for a choice (a new technology's
  // Choose research): this sheet would cover that card's buttons.
  const waiting = holding || heldMoment(active);
  const pingLesson = useAdvisor((s) => s.showing === 'teamPing');
  // The turn report opens inside this sheet, one surface with a way back.
  useEffect(() => {
    if (!reportShown) return;
    if (useGame.getState().selection) useGame.getState().select(null);
    onOpen();
  }, [reportShown]); // eslint-disable-line react-hooks/exhaustive-deps
  const close = useCallback(() => { onClose(); if (useGame.getState().reportOpen) useGame.getState().set({ reportOpen: false, reportArrow: null }); }, [onClose]);
  const back = useCallback(() => useGame.getState().set({ reportOpen: false, reportArrow: null }), []);
  return <>
    {open && !(reportShown && waiting) && <PhoneSheet key={reportShown ? 'report' : 'turn'} label={reportShown ? 'Turn report' : 'This turn'} onClose={close}
      onBack={reportShown ? back : undefined} backLabel="This Turn" collapse={pingLesson}>
      {reportShown ? <TurnReport embedded /> : <SeatBar phoneDetails onDone={close} />}
    </PhoneSheet>}
    <EndTurnConfirmation onConfirm={confirmEndTurn} />
  </>;
}

/** A unit's full card (every order, its record, renaming), behind the tray's More. */
export function LegacyUnitCard({ unit, view, onClose }: { unit: UnitView; view: PlayerView; onClose: () => void }) {
  const name = itemName({ kind: 'Unit', unit: unit.kind }, view.players.find((p) => p.id === unit.owner)?.faction);
  return <PhoneSheet label={name} onClose={onClose}><UnitPanel unit={unit} view={view} /></PhoneSheet>;
}

/** A selected city or aircraft still opens its old phone sheet (increments 2 and 3 replace them). */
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
