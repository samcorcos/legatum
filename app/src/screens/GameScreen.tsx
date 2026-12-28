import { awayLine, awayPlayers } from '../awayPlayers';
import { CelebrationProvider, MomentLane } from '../celebrate/MomentLane';
import { PeopleIntro } from '../celebrate/PeopleIntro';
import { lazy, memo, Suspense, useCallback, useEffect, useLayoutEffect, useRef, useState, type ComponentType, type ReactNode } from 'react';
import { useOpeningFilmUp } from '../celebrate/openingFilm';
import { warmDiplomacyArt, warmSmallArt, warmTechTreeArt } from '../artWarm';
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
  () => import('../celebrate/PeaceTalks').then((m) => ({ default: m.PeaceTalks })),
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
// The phone's end plate and game report (mobile/moments/EndGamePlate.tsx), on the same condition as GameOver.
const MemoPhoneEnd = lazyPanel(
  () => useGame((s) => {
    const v = s.views?.[s.seat];
    return !!v && (v.finished || isSeatEliminated(v, seatSpectator(s.spectator, s.seat, s.views?.length ?? 0)));
  }),
  () => import('../mobile/moments/EndGamePlate'),
);
const MemoAlarmScreen = lazyPanel(
  () => useGame((s) => !!s.report || !!s.holdReopen),
  () => import('../celebrate/AlarmScreen').then((m) => ({ default: m.AlarmScreen })),
);
import { MissionPicker } from '../missions/MissionPicker';
import { missionsOn } from '../missions/model';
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
import { AgePayDialog } from '../ui/ageCard/AgePayDialog';
import { FreeTechPicker, FreeTechsPrompt } from '../ui/FreeTechs';
import { PromotionModal } from '../ui/PromotionModal';
import { DecisionNotice } from '../ui/DecisionNotice';
import { CampaignDispatch, CampaignLaunch } from '../ui/Campaigns';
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
import { phoneDraws } from '../mobile/moments/plateText';
import { deskShellOn } from '../desktop/flag';
import { rustMapFlag } from '../rustmap/flag';
import { loadRustMap } from '../rustmap/load';
// Always-visible chrome is styled before it mounts: the minimap reads its size from these once (never from the lazy chunk).
import '../desktop/desktop.css';
import '../desktop/legacy.css';

// The phone-native shell (app/src/mobile/): its own chunk, so a desktop never downloads it.
const MobileShell = lazy(() => import('../mobile/MobileShell'));
// The phone's moment plates (mobile/moments/), drawn in the moment lane in place of the desktop takeovers.
const PHONE_MOMENTS = { draws: phoneDraws, Plate: lazy(() => import('../mobile/moments/PhoneMoment')) };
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
const MemoSaveNotice = memo(SaveNotice);
const MemoTurnFailureDialog = memo(TurnFailureDialog);
const MemoEraNotice = memo(EraNotice);
const MemoPeopleIntro = memo(PeopleIntro);
const MemoFreeTechsPrompt = memo(FreeTechsPrompt);
const MemoPromotionModal = memo(PromotionModal);
const MemoAdvisor = memo(Advisor);
const MemoObserverBar = memo(ObserverBar);
/** What is wrong with the seat's connection, then the way on; or who is away. A phone's full page and a narrow window's
 * open panel start below it, so the banner publishes its height (mobile/shell/shared.css, online.css). */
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

/** Choosing a mission's city, over the map (the phone shell mounts its own at the foot). */
const MissionPick = memo(function MissionPick() {
  const view = useGame((s) => s.views?.[s.seat] ?? null);
  return view && missionsOn(view) ? <MissionPicker view={view} /> : null;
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

/** `phone`: the window is a phone's (App.tsx decides), and a phone always gets the phone-native shell (app/src/mobile/). */
export function GameScreen({ phone }: { phone: boolean }) {
  const me = useGame((s) => s.views?.[s.seat]?.me ?? null);
  const observerActive = useGame(isReadOnlyObserver);
  const observerCleanHud = useGame((s) => s.observer.active && s.observer.cleanHud);
  const conn = useGame((s) => (s.client?.kind === 'remote' ? s.net?.conn : null));
  const away = useGame((s) => awayLine(awayPlayers(s), 'until'));
  const paused = useGame((s) => pausedLine(s.net));
  const resumable = useGame(canPause);
  const credentialRejected = useGame((s) => s.client?.kind === 'remote' && s.net?.credentialRejected);
  // Every phone gets the phone-native shell, the iPhone app and a phone's browser alike, watching a game included
  // (its playback bar: mobile/shell/PlaybackBar.tsx).
  const mobile = phone;
  // The one place the desktop-native frame is chosen (observers keep the older layout until it has an observer bar).
  const spectating = useGame((s) => s.spectator.unlocked);
  const desk = !phone && deskShellOn() && !observerActive && !spectating;

  const filmUp = useOpeningFilmUp() && !mobile;
  useEffect(() => {
    if (filmUp) return;
    const warm = (s: ReturnType<typeof useGame.getState>) => {
      const v = s.views?.[s.seat];
      // In the order a player is likely to need them: each set waits for the one before it.
      if (v) { warmTechTreeArt(v); warmDiplomacyArt(v, mobile); warmSmallArt(); }
    };
    warm(useGame.getState());
    return useGame.subscribe(warm);
  }, [mobile, filmUp]);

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

  // Bars settle when a turn opens. Phones keep their own.
  useEffect(() => (mobile ? undefined : watchTurns()), [mobile]);

  const [rustMap, setRustMap] = useState(() => rustMapFlag());
  const dropRustMap = useCallback(() => setRustMap(null), []);

  useGoalActionKey();
  if (me === null) return null;

  return (
    <CelebrationProvider><div className={`game${mobile ? ' mobile-game' : ''}${desk ? ' desk-game' : ''}${observerCleanHud ? ' observer-clean-hud' : ''}`} style={{ ['--seat' as string]: playerColor(me) }}>
      {rustMap ? <Suspense fallback={null}><RustMap webgl={rustMap === 'webgl2'} onFail={dropRustMap} shell={mobile} /></Suspense> : <MemoMapCanvas shell={mobile} />}
      <div className="seat-frame" />
      {!mobile && !desk && <MemoTopBar />}
      <MemoMomentLane phone={mobile ? PHONE_MOMENTS : undefined} />
      {/* The phone shell mounts its own peace talks (mobile/pages/race/RaceLayer.tsx::PeaceTalksLayer) and draws the
          Victory race and diplomacy as its own pages (mobile/pages/race/). */}
      {!mobile && <MemoPeaceTalks />}
      {!mobile && <MemoObjectiveSheet />}
      {mobile ? <Suspense fallback={null}><MobileShell /></Suspense>
        : desk ? <><Suspense fallback={null}><DeskShell /></Suspense><SelectionDock /></>
        : <><RightSidebar /><SelectionDock /></>}
      {/* The phone shell's This turn sheet carries the report (mobile/sheets/ThisTurnSheet.tsx). */}
      {!mobile && <MemoTurnReport />}
      {!mobile && <MemoDiplomacyPanel />}
      {!observerActive && !mobile && <MemoDeclareWarPrompt />}
      {/* The phone shell orders the faction goal on a plate (mobile/sheets/GoalPlate.tsx). */}
      {!observerActive && !mobile && <MissionPick />}
      {!observerActive && !mobile && <MemoGoalActionDialog />}
      {/* The phone shell has its own Pay plate (mobile/moments/PayPlate.tsx) and free-technology page
          (mobile/pages/research/FreeTechPage.tsx). */}
      {!observerActive && !mobile && <AgePayDialog />}
      {!observerActive && !mobile && <MemoFreeTechPicker />}
      {/* The phone shell draws these notices as its own (mobile/shell/Notices.tsx): G17's undo, the autosave failure,
          a refused order and the engine at work. Live feedback and the observer bar never show in the shell. */}
      {!observerActive && !mobile && <MemoDecisionNotice />}
      {/* The phone shell offers and reports campaigns on its own plates (mobile/campaigns/Campaigns.tsx). */}
      {!observerActive && !mobile && <CampaignLaunch />}
      {!observerActive && !mobile && <CampaignDispatch />}
      {!mobile && <MemoSaveNotice />}
      {/* The phone shell's own plate (mobile/sheets/TurnFailurePlate.tsx). */}
      {!mobile && <MemoTurnFailureDialog />}
      {/* The phone shell tells a rival's point or era in one line (mobile/moments/RivalNotice.tsx). */}
      {!mobile && <MemoEraNotice />}
      {/* The phone shell has its own Research page (mobile/pages/research/ResearchPage.tsx). */}
      {!mobile && <MemoTechPanel />}
      {/* The phone shell lists cities and units on its own sheet (mobile/pages/EmpireListPage.tsx). */}
      {!mobile && <MemoCitiesOverview />}
      {mobile ? <MemoPhoneEnd /> : <MemoGameOver />}
      {/* The phone shell: alarms are the war and peace plate (mobile/pages/race/AlarmPlate.tsx), a new game opens on the
          map with a name plate instead of the people's introduction (mobile/moments/NamePlate.tsx), and free technologies
          are announced by the research medallion's Free badge and the Next plaque, not a prompt. */}
      {!observerActive && !mobile && <MemoAlarmScreen />}
      {!observerActive && !mobile && <MemoPeopleIntro />}
      {!observerActive && !mobile && <MemoFreeTechsPrompt />}
      {/* The phone shell chooses a unit's or an aircraft's perk on its tray (mobile/trays/PromotionTray.tsx). */}
      {!observerActive && !mobile && <MemoPromotionModal />}
      {!observerActive && <MemoAdvisor shell={mobile} />}
      {!mobile && <MemoObserverBar />}
      {!observerActive && !mobile && <LiveFeedbackPill />}
      {!mobile && <BusyOverlay />}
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
        <ConnBanner testId="paused-banner" why={<>{paused}{away && !mobile && <p>{away}</p>}</>}>
          {resumable && <button className="btn" onClick={() => setPaused(false)}>Resume</button>}
        </ConnBanner>
      ) : conn === 'open' && away && !mobile ? (
        // The phone shell says who is away on its supply rail (mobile/sheets/TurnExtras.tsx::AwayPlaque).
        <ConnBanner away testId="away-banner" why={away} />
      ) : (
        conn &&
        conn !== 'open' && (
          <ConnBanner waiting why="Lost the connection to the host. Reconnecting… your orders are kept." />
        )
      )}
      {conn !== 'taken' && !mobile && <MemoGameErrorToast />}
    </div></CelebrationProvider>
  );
}
