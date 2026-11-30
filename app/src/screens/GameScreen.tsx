import { awayLine, awayPlayers } from '../awayPlayers';
import { CelebrationProvider, MomentLane } from '../celebrate/MomentLane';
import { PeopleIntro } from '../celebrate/PeopleIntro';
import { lazy, memo, Suspense, useEffect, useState, type ComponentType } from 'react';
import { warmDiplomacyArt, warmSmallArt } from '../artWarm';
import { canUse3d, useMapView } from '../map3d/mapPrefs';
import { setRendererMode } from '../perfTelemetry';
import { isEliminated, useGame } from '../store';
import { MapCanvas } from '../map/MapCanvas';

// The 3D map loads only for players who switch it on (three.js stays out of the 2D download).
const Map3DView = lazy(() => import('../map3d/Map3DView'));

// Heavy non-initial dialogs stay out of the initial GameScreen chunk until first opened; once
// mounted they stay mounted so close/focus-return effects behave identically to eager panels.
function lazyPanel(useOpen: () => boolean, load: () => Promise<{ default: ComponentType }>) {
  const Lazy = lazy(load);
  return memo(function LazyPanelGate() {
    const open = useOpen();
    const [everOpened, setEverOpened] = useState(open);
    if (open && !everOpened) setEverOpened(true);
    if (!everOpened) return null;
    return (
      <Suspense fallback={null}>
        <Lazy />
      </Suspense>
    );
  });
}

const LazyTrainingCard = lazy(() => import('../ui/Training').then((m) => ({ default: m.TrainingCard })));
const MemoTechPanel = lazyPanel(
  () => useGame((s) => s.techOpen),
  () => import('../ui/TechPanel').then((m) => ({ default: m.TechPanel })),
);
const MemoCitiesOverview = lazyPanel(
  () => useGame((s) => s.citiesOpen),
  () => import('../ui/CitiesOverview').then((m) => ({ default: m.CitiesOverview })),
);
const MemoDiplomacyPanel = lazyPanel(
  () => useGame((s) => s.diplomacyOpen),
  () => import('../ui/DiplomacyPanel').then((m) => ({ default: m.DiplomacyPanel })),
);
const MemoPeaceTalks = lazyPanel(
  () => useGame((s) => {
    const v = s.views?.[s.seat];
    return !!s.diplomacyTakeover || (!!v && (v.diplomacy.proposals.length > 0 || (v.diplomacy.calls?.length ?? 0) > 0));
  }),
  () => import('../celebrate/PeaceTalks').then((m) => ({ default: m.PeaceTalks })),
);
const MemoObjectiveSheet = lazyPanel(
  () => useGame((s) => s.vpExpanded),
  () => import('../ui/ObjectiveSheet').then((m) => ({ default: m.ObjectiveSheet })),
);
const MemoGameOver = lazyPanel(
  () => useGame((s) => {
    const v = s.views?.[s.seat];
    return !!v && (v.finished || isEliminated(v));
  }),
  () => import('../ui/GameOver').then((m) => ({ default: m.GameOver })),
);
const MemoAlarmScreen = lazyPanel(
  () => useGame((s) => !!s.report || !!s.holdReopen),
  () => import('../celebrate/AlarmScreen').then((m) => ({ default: m.AlarmScreen })),
);
const MemoWhyCard = lazyPanel(
  () => useGame((s) => !!s.whyQuestion && !s.whyHidden),
  () => import('../ui/WhyCard').then((m) => ({ default: m.WhyCard })),
);

import { Minimap } from '../map/Minimap';
import { PingControl } from '../ui/PingControl';
import { TopBar } from '../ui/TopBar';
import { VpTrack } from '../ui/VpTrack';
import { UnitPanel } from '../ui/UnitPanel';
import { AirWing } from '../ui/AirWing';
import { CityPanel } from '../ui/CityPanel';
import { SeatBar } from '../ui/SeatBar';
import { TurnReport } from '../ui/TurnReport';
import { DeclareWarPrompt } from '../ui/DeclareWarPrompt';
import { GoalActionDialog, useGoalActionKey } from '../ui/GoalActions';
import { FreeTechPicker, FreeTechsPrompt } from '../ui/FreeTechs';
import { DecisionNotice } from '../ui/DecisionNotice';
import { SaveNotice } from '../ui/SaveNotice';
import { TurnFailureDialog } from '../ui/TurnFailureDialog';
import { EraNotice } from '../ui/EraNotice';
import { plainOrderError } from '../format';
import { handleAircraftKey, handleGameKey } from './gameKeyHandler';
import { handleOverlayKey, notePointerDown, returnFocusAfterPointer } from '../gameplayKeys';
import { playerColor } from '../theme';
import { Advisor } from '../ui/Advisor';
import { ObserverBar } from '../ui/ObserverBar';
import { ReclaimSeatButton } from '../ui/ReclaimSeatButton';
import '../ui/sidebar.css';

export function GameErrorToast() {
  const error = useGame((s) => s.error);
  const set = useGame((s) => s.set);
  if (!error) return null;
  return (
    <div className={`toast game-error-toast ${error.startsWith('Save updated:') ? 'good' : 'bad'}`} role="alert">
      <span className="toast-message">{plainOrderError(error)}</span>
      <button type="button" className="toast-close" aria-label="Dismiss" onClick={() => set({ error: null })}>×</button>
    </div>
  );
}

// Memoized sibling panels: clicking a unit/city or updating training/busy/connection state does not re-render unrelated panels.
const MemoMapCanvas = memo(MapCanvas);
const MemoTopBar = memo(TopBar);
const MemoMomentLane = memo(MomentLane);
const MemoTurnReport = memo(TurnReport);
const MemoDeclareWarPrompt = memo(DeclareWarPrompt);
const MemoGoalActionDialog = memo(GoalActionDialog);
const MemoFreeTechPicker = memo(FreeTechPicker);
const MemoDecisionNotice = memo(DecisionNotice);
const MemoSaveNotice = memo(SaveNotice);
const MemoTurnFailureDialog = memo(TurnFailureDialog);
const MemoEraNotice = memo(EraNotice);
const MemoPeopleIntro = memo(PeopleIntro);
const MemoFreeTechsPrompt = memo(FreeTechsPrompt);
const MemoAdvisor = memo(Advisor);
const MemoObserverBar = memo(ObserverBar);
const MemoGameErrorToast = memo(GameErrorToast);

const RightSidebar = memo(function RightSidebar() {
  return (
    <aside className="right-sidebar paper-grain" aria-label="Empire sidebar">
      <SeatBar race={<VpTrack />} />
      <Minimap />
      <PingControl />
    </aside>
  );
});

const SelectionDock = memo(function SelectionDock() {
  const views = useGame((s) => s.views);
  const seat = useGame((s) => s.seat);
  const selection = useGame((s) => s.selection);
  if (!views) return null;
  const view = views[seat];
  const unit = selection?.kind === 'unit' ? view.units.find((u) => u.id === selection.id) : null;
  const city = selection?.kind === 'city' ? view.cities.find((c) => c.id === selection.id) : null;
  const plane = selection?.kind === 'air' ? view.aircraft?.find((a) => a.id === selection.id) : null;
  const airCity = plane ? view.cities.find((c) => c.id === plane.city) : null;
  return (
    <div className="command-docks">
      <div className="left-dock" data-overlay-slot="selection-dock">
        {selection && <button className="btn quiet selection-close touch-only" onClick={() => useGame.getState().select(null)}>Close selection</button>}
        {unit && <UnitPanel unit={unit} view={view} />}
        {plane && airCity && <AirWing city={airCity} view={view} planeId={plane.id} />}
        {city && <CityPanel city={city} view={view} />}
      </div>
    </div>
  );
});

const BusyOverlay = memo(function BusyOverlay() {
  const busy = useGame((s) => s.busy);
  const trainingWaiting = useGame((s) => !!s.training?.waiting);
  const resolvingToEnd = useGame((s) => s.resolvingToEnd);
  const stopResolving = useGame((s) => s.stopResolving);
  if (!busy) return null;
  return (
    <div className={`busy${trainingWaiting ? ' training-wait' : ''}`}>
      <div className="busy-card" role="status">
        {trainingWaiting ? (
          <Suspense fallback={<><div className="spinner" />{busy}</>}>
            <LazyTrainingCard />
          </Suspense>
        ) : (
          <><div className="spinner" />{busy}</>
        )}
        {resolvingToEnd && <button className="btn" onClick={stopResolving}>Stop after this turn</button>}
      </div>
    </div>
  );
});

export function GameScreen() {
  const me = useGame((s) => s.views?.[s.seat]?.me ?? null);
  const observerActive = useGame((s) => s.observer.active);
  const conn = useGame((s) => (s.client?.kind === 'remote' ? s.net?.conn : null));
  const away = useGame((s) => awayLine(awayPlayers(s), 'until'));
  const credentialRejected = useGame((s) => s.client?.kind === 'remote' && s.net?.credentialRejected);

  useEffect(() => { warmSmallArt(); }, []);
  useEffect(() => {
    const warm = (s: ReturnType<typeof useGame.getState>) => {
      const v = s.views?.[s.seat];
      if (v) warmDiplomacyArt(v);
    };
    warm(useGame.getState());
    return useGame.subscribe(warm);
  }, []);

  useEffect(() => {
    window.addEventListener('keydown', handleGameKey);
    // Capture phase: Return and Escape close what covers the map before any panel sees them.
    window.addEventListener('keydown', handleOverlayKey, true);
    // Capture phase, after the overlay handler: aircraft keys beat map panning and the ground-unit keys (gameKeyHandler.ts).
    window.addEventListener('keydown', handleAircraftKey, true);
    window.addEventListener('pointerdown', notePointerDown, true);
    // Capture phase: runs before the control's own click handler (see gameplayKeys.ts).
    window.addEventListener('click', returnFocusAfterPointer, true);
    return () => {
      window.removeEventListener('keydown', handleGameKey);
      window.removeEventListener('keydown', handleOverlayKey, true);
      window.removeEventListener('keydown', handleAircraftKey, true);
      window.removeEventListener('pointerdown', notePointerDown, true);
      window.removeEventListener('click', returnFocusAfterPointer, true);
    };
  }, []);

  useGoalActionKey();
  const mapKind = useMapView((m) => m.kind);
  const [can3d] = useState(canUse3d);
  const show3d = can3d && mapKind === '3d';
  useEffect(() => { setRendererMode(show3d ? '3d' : '2d'); }, [show3d]);
  if (me === null) return null;

  return (
    <CelebrationProvider><div className="game" style={{ ['--seat' as string]: playerColor(me) }}>
      {show3d ? <Suspense fallback={<MemoMapCanvas />}><Map3DView /></Suspense> : <MemoMapCanvas />}
      <div className="seat-frame" />
      <MemoTopBar />
      <MemoMomentLane />
      <MemoPeaceTalks />
      <MemoObjectiveSheet />
      <RightSidebar />
      <SelectionDock />
      <MemoTurnReport />
      <MemoDiplomacyPanel />
      {!observerActive && <MemoDeclareWarPrompt />}
      {!observerActive && <MemoGoalActionDialog />}
      {!observerActive && <MemoFreeTechPicker />}
      {!observerActive && <MemoDecisionNotice />}
      <MemoSaveNotice />
      <MemoTurnFailureDialog />
      <MemoEraNotice />
      <MemoTechPanel />
      <MemoCitiesOverview />
      <MemoGameOver />
      {!observerActive && <MemoAlarmScreen />}
      {!observerActive && <MemoPeopleIntro />}
      {!observerActive && <MemoFreeTechsPrompt />}
      {!observerActive && <MemoAdvisor />}
      <MemoObserverBar />
      {!observerActive && <MemoWhyCard />}
      <BusyOverlay />
      {credentialRejected ? (
        <div className="conn-banner">
          Your saved seat credential is no longer valid.
          <ReclaimSeatButton />
          <button className="btn quiet" onClick={() => useGame.getState().leaveOnline()}>Leave</button>
        </div>
      ) : conn === 'taken' ? (
        <div className="conn-banner">
          This seat is now being played in another window.
          <button className="btn" onClick={() => useGame.getState().rejoinOnline()}>
            Rejoin here
          </button>
          <button className="btn quiet" onClick={() => useGame.getState().leaveOnline()}>
            Leave
          </button>
        </div>
      ) : conn === 'open' && away ? (
        <div className="conn-banner away-banner" role="status" data-testid="away-banner">
          <span className="conn-dot" aria-hidden /> {away}
        </div>
      ) : (
        conn &&
        conn !== 'open' &&
        conn !== 'closed' && (
          <div className="conn-banner">
            <div className="spinner" /> Lost the connection to the host. Reconnecting… your orders are kept.
          </div>
        )
      )}
      {conn !== 'taken' && <MemoGameErrorToast />}
    </div></CelebrationProvider>
  );
}
