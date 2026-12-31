import { awayLine, awayPlayers } from '../awayPlayers';
import { CelebrationProvider, MomentLane } from '../celebrate/MomentLane';
import { PeopleIntro } from '../celebrate/PeopleIntro';
import { lazy, memo, Suspense, useCallback, useEffect, useLayoutEffect, useRef, useState, type ComponentType, type ReactNode } from 'react';
import { useOpeningFilmUp } from '../celebrate/openingFilm';
import { warmAdvisorArt, warmDiplomacyArt, warmSmallArt, warmTechTreeArt } from '../artWarm';
import { isReadOnlyObserver, isSeatEliminated, seatSpectator, useGame } from '../store';
import { MapCanvas } from '../map/MapCanvas';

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
    return !isReadOnlyObserver(s) && (!!s.diplomacyTakeover || (!!v && (v.diplomacy.proposals.length > 0 || (v.diplomacy.calls?.length ?? 0) > 0)));
  }),
  () => import('../negotiation/PeaceTalks').then((m) => ({ default: m.PeaceTalks })),
);
const MemoObjectiveSheet = lazyPanel(
  () => useGame((s) => s.vpExpanded),
  () => import('../ui/ObjectiveSheet').then((m) => ({ default: m.ObjectiveSheet })),
);
const MemoGameOver = lazyPanel(
  () => useGame((s) => {
    const v = s.views?.[s.seat];
    return !!v && (v.finished || isSeatEliminated(v, seatSpectator(s.spectator, s.seat, s.views?.length ?? 0)));
  }),
  () => import('../ui/GameOver').then((m) => ({ default: m.GameOver })),
);
const MemoAlarmScreen = lazyPanel(
  () => useGame((s) => !!s.report || !!s.holdReopen),
  () => import('../celebrate/AlarmScreen').then((m) => ({ default: m.AlarmScreen })),
);
import { MissionPicker } from '../missions/MissionPicker';
import { LiveFeedbackPill } from '../ui/LiveFeedbackPill';

import { PingControl } from '../ui/PingControl';
import { watchTurns } from '../ui/settle';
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
import { PromotionModal } from '../ui/PromotionModal';
import { DecisionNotice } from '../ui/DecisionNotice';
import { ProvincePrompts } from '../ui/ProvincePrompts';
import { SaveNotice } from '../ui/SaveNotice';
import { TurnFailureDialog } from '../ui/TurnFailureDialog';
import { EraNotice } from '../ui/EraNotice';
import { plainOrderError } from '../format';
import { handleAircraftKey, handleGameKey } from './gameKeyHandler';
import { handleOverlayKey, notePointerDown, returnFocusAfterPointer } from '../gameplayKeys';
import { playerColor } from '../theme';
import { Advisor } from '../ui/Advisor';
import { ObserverBar } from '../ui/ObserverBar';
import { canPause, pausedLine, setPaused } from '../pause';
import { ReclaimSeatButton } from '../ui/ReclaimSeatButton';
import '../ui/sidebar.css';
import { deskShellOn } from '../desktop/flag';
import { rustMapFlag } from '../rustmap/flag';
import { loadRustMap } from '../rustmap/load';
// Always-visible chrome is styled before it mounts: the minimap reads its size from these once (never from the lazy chunk).
import '../desktop/desktop.css';
import '../desktop/legacy.css';

// The desktop-native frame (app/src/desktop/), behind ?desk=1 until it is the default.
const DeskShell = lazy(() => import('../desktop/DeskShell'));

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
// The Rust map behind its dev flag: its own chunk, so nobody else downloads it.
const RustMap = lazy(() => loadRustMap());
const MemoTopBar = memo(TopBar);
const MemoMomentLane = memo(MomentLane);
const MemoTurnReport = memo(TurnReport);
const MemoDeclareWarPrompt = memo(DeclareWarPrompt);
const MemoGoalActionDialog = memo(GoalActionDialog);
const MemoFreeTechPicker = memo(FreeTechPicker);
const MemoDecisionNotice = memo(DecisionNotice);
const MemoProvincePrompts = memo(ProvincePrompts);
const MemoSaveNotice = memo(SaveNotice);
const MemoTurnFailureDialog = memo(TurnFailureDialog);
const MemoEraNotice = memo(EraNotice);
const MemoPeopleIntro = memo(PeopleIntro);
const MemoFreeTechsPrompt = memo(FreeTechsPrompt);
const MemoPromotionModal = memo(PromotionModal);
const MemoAdvisor = memo(Advisor);
const MemoObserverBar = memo(ObserverBar);
/** What is wrong with the seat's connection, then the way on; or who is away. A narrow window's
 * open panel starts below it, so the banner publishes its height (online.css). */
function ConnBanner({ why, waiting, away, children, testId }: { why: ReactNode; waiting?: boolean; away?: boolean; children?: ReactNode; testId?: string }) {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = ref.current, game = el?.closest<HTMLElement>('.game');
    if (!el || !game) return;
    const publish = () => game.style.setProperty('--conn-h', `${el.offsetHeight}px`);
    publish();
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(publish);
    observer?.observe(el);
    return () => { observer?.disconnect(); game.style.removeProperty('--conn-h'); };
  }, []);
  return (
    <div ref={ref} className={`conn-banner ${away ? 'away-banner' : 'closed-banner'}`} role="status" data-testid={testId}>
      {waiting && <div className="spinner" />}
      {away && <span className="conn-dot" aria-hidden />}
      <div className="closed-why">{why}</div>
      {children && <div className="closed-acts">{children}</div>}
    </div>
  );
}

const LeaveButton = () => <button className="btn quiet" onClick={() => useGame.getState().leaveOnline()}>Leave</button>;

/** The connection is over and nothing retries (too many windows, or too many messages): why, and the way back in. */
export function ClosedBanner() {
  const reason = useGame((s) => s.net?.closedReason);
  return (
    <ConnBanner testId="closed-banner" why={<>You are disconnected from the game.{reason && <p>{reason}</p>}</>}>
      <button className="btn primary" onClick={() => useGame.getState().rejoinOnline()}>Rejoin</button>
      <LeaveButton />
    </ConnBanner>
  );
}

const MemoGameErrorToast = memo(GameErrorToast);

const RightSidebar = memo(function RightSidebar() {
  return (
    <aside className="right-sidebar" aria-label="Empire sidebar">
      <SeatBar race={<VpTrack showGoal />} />
      <PingControl />
    </aside>
  );
});

const SelectionDock = memo(function SelectionDock() {
  const views = useGame((s) => s.views);
  const seat = useGame((s) => s.seat);
  const selection = useGame((s) => s.selection);
  const view = views?.[seat];
  if (!view) return null;
  const unit = selection?.kind === 'unit' ? view.units.find((u) => u.id === selection.id) : null;
  const city = selection?.kind === 'city' ? view.cities.find((c) => c.id === selection.id) : null;
  const plane = selection?.kind === 'air' ? view.aircraft?.find((a) => a.id === selection.id) : null;
  const airCity = plane ? view.cities.find((c) => c.id === plane.city) : null;
  const panel = <>
    {unit && <UnitPanel unit={unit} view={view} />}
    {plane && airCity && <AirWing city={airCity} view={view} planeId={plane.id} />}
    {city && <CityPanel city={city} view={view} />}
  </>;
  return (
    <div className="command-docks">
      <div className="left-dock" data-overlay-slot="selection-dock">
        {selection && <button className="btn quiet selection-close touch-only" onClick={() => useGame.getState().select(null)}>Close selection</button>}
        {panel}
      </div>
    </div>
  );
});

/** Choosing a mission's city, over the map. */
const MissionPick = memo(function MissionPick() {
  const view = useGame((s) => s.views?.[s.seat] ?? null);
  return view ? <MissionPicker view={view} /> : null;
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
  const observerActive = useGame(isReadOnlyObserver);
  const observerCleanHud = useGame((s) => s.observer.active && s.observer.cleanHud);
  const conn = useGame((s) => (s.client?.kind === 'remote' ? s.net?.conn : null));
  const away = useGame((s) => awayLine(awayPlayers(s), 'until'));
  const paused = useGame((s) => pausedLine(s.net));
  const resumable = useGame(canPause);
  const credentialRejected = useGame((s) => s.client?.kind === 'remote' && s.net?.credentialRejected);
  // The one place the desktop-native frame is chosen (observers keep the older layout until it has an observer bar).
  const spectating = useGame((s) => s.spectator.unlocked);
  const desk = deskShellOn() && !observerActive && !spectating;

  const filmUp = useOpeningFilmUp();
  useEffect(() => {
    if (filmUp) return;
    const warm = (s: ReturnType<typeof useGame.getState>) => {
      const v = s.views?.[s.seat];
      // In the order a player is likely to need them: each set waits for the one before it.
      if (v) { warmAdvisorArt(v); warmTechTreeArt(v); warmDiplomacyArt(v); warmSmallArt(); }
    };
    warm(useGame.getState());
    return useGame.subscribe(warm);
  }, [filmUp]);

  useEffect(() => {
    // Capture phase first: Return and Escape close what covers the map before any panel or bubble listener sees them.
    window.addEventListener('keydown', handleOverlayKey, true);
    // Capture phase, after the overlay handler: aircraft keys beat map panning and the ground-unit keys (gameKeyHandler.ts).
    window.addEventListener('keydown', handleAircraftKey, true);
    // Bubble phase: gameplay shortcuts, observer controls, and fallback Escape dismissal (same canonical overlay order).
    window.addEventListener('keydown', handleGameKey);
    window.addEventListener('pointerdown', notePointerDown, true);
    // Capture phase: runs before the control's own click handler (see gameplayKeys.ts).
    window.addEventListener('click', returnFocusAfterPointer, true);
    return () => {
      window.removeEventListener('keydown', handleOverlayKey, true);
      window.removeEventListener('keydown', handleAircraftKey, true);
      window.removeEventListener('keydown', handleGameKey);
      window.removeEventListener('pointerdown', notePointerDown, true);
      window.removeEventListener('click', returnFocusAfterPointer, true);
    };
  }, []);

  // Bars settle when a turn opens.
  useEffect(() => watchTurns(), []);

  const [rustMap, setRustMap] = useState(() => rustMapFlag());
  const dropRustMap = useCallback(() => setRustMap(null), []);

  useGoalActionKey();
  if (me === null) return null;

  return (
    <CelebrationProvider><div className={`game${desk ? ' desk-game' : ''}${observerCleanHud ? ' observer-clean-hud' : ''}`} style={{ ['--seat' as string]: playerColor(me) }}>
      {rustMap ? <Suspense fallback={null}><RustMap webgl={rustMap === 'webgl2'} onFail={dropRustMap} /></Suspense> : <MemoMapCanvas />}
      <div className="seat-frame" />
      {!desk && <MemoTopBar />}
      <MemoMomentLane />
      <MemoPeaceTalks />
      <MemoObjectiveSheet />
      {desk ? <><Suspense fallback={null}><DeskShell /></Suspense><SelectionDock /></>
        : <><RightSidebar /><SelectionDock /></>}
      <MemoTurnReport />
      <MemoDiplomacyPanel />
      {!observerActive && <MemoDeclareWarPrompt />}
      {!observerActive && <MissionPick />}
      {!observerActive && <MemoGoalActionDialog />}
      {!observerActive && <MemoFreeTechPicker />}
      {!observerActive && <MemoDecisionNotice />}
      {!observerActive && <MemoProvincePrompts />}
      <MemoSaveNotice />
      <MemoTurnFailureDialog />
      <MemoEraNotice />
      <MemoTechPanel />
      <MemoCitiesOverview />
      <MemoGameOver />
      {!observerActive && <MemoAlarmScreen />}
      {!observerActive && <MemoPeopleIntro />}
      {!observerActive && <MemoFreeTechsPrompt />}
      {!observerActive && <MemoPromotionModal />}
      {!observerActive && <MemoAdvisor />}
      <MemoObserverBar />
      {!observerActive && <LiveFeedbackPill />}
      <BusyOverlay />
      {credentialRejected ? (
        <ConnBanner why="You no longer hold your seat.">
          <ReclaimSeatButton />
          <LeaveButton />
        </ConnBanner>
      ) : conn === 'taken' ? (
        <ConnBanner why="This seat is now being played in another window.">
          <button className="btn primary" onClick={() => useGame.getState().rejoinOnline()}>Rejoin here</button>
          <LeaveButton />
        </ConnBanner>
      ) : conn === 'closed' ? (
        <ClosedBanner />
      ) : conn === 'open' && paused ? (
        <ConnBanner testId="paused-banner" why={<>{paused}{away && <p>{away}</p>}</>}>
          {resumable && <button className="btn" onClick={() => setPaused(false)}>Resume</button>}
        </ConnBanner>
      ) : conn === 'open' && away ? (
        <ConnBanner away testId="away-banner" why={away} />
      ) : (
        conn &&
        conn !== 'open' && (
          <ConnBanner waiting why="Lost the connection to the host. Reconnecting… your orders are kept." />
        )
      )}
      {conn !== 'taken' && <MemoGameErrorToast />}
    </div></CelebrationProvider>
  );
}
