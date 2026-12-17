import { awayLine, awayPlayers } from '../awayPlayers';
import { CelebrationProvider, MomentLane, useCelebration } from '../celebrate/MomentLane';
import { PeopleIntro } from '../celebrate/PeopleIntro';
import { lazy, memo, Suspense, useCallback, useEffect, useState, type ComponentType } from 'react';
import { warmDiplomacyArt, warmSmallArt, warmTechTreeArt } from '../artWarm';
import { isReadOnlyObserver, isSeatEliminated, seatSpectator, useGame } from '../store';
import { itemName } from '../data';
import { comingTurnMoves, moveBonusSource } from '../path';
import { Bar } from '../ui/bits';
import { MovePips } from '../ui/MovePips';
import { useAdvisor } from '../ui/advisorModel';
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
import { LiveFeedbackPill } from '../ui/LiveFeedbackPill';

import { Minimap } from '../map/Minimap';
import { usePhoneLayout } from '../ui/usePhoneLayout';
import { PingControl } from '../ui/PingControl';
import { TopBar } from '../ui/TopBar';
import { VpTrack } from '../ui/VpTrack';
import { UnitPanel } from '../ui/UnitPanel';
import { hasUnlimitedAirRange, strikeRange } from '../airWing';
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
import { healthColor, playerColor } from '../theme';
import { Advisor } from '../ui/Advisor';
import { PhoneNextBuildRing } from '../ui/PhoneNextBuild';
import { ObserverBar } from '../ui/ObserverBar';
import { ReclaimSeatButton } from '../ui/ReclaimSeatButton';
import '../ui/sidebar.css';
import '../ui/phoneLayout.css';
import '../ui/phoneViews.css';
import '../ui/phonePolishViews.css';
import '../ui/phonePolishHud.css';
import '../ui/phoneCitySheet.css';
import { PhoneSheet } from '../ui/PhoneSheet';
import { mobileShellOn } from '../mobile/flag';
import { phoneDraws } from '../mobile/moments/plateText';
import { deskShellOn } from '../desktop/flag';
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
const MemoGameErrorToast = memo(GameErrorToast);

const RightSidebar = memo(function RightSidebar() {
  const phone = usePhoneLayout();
  // On a phone, This Turn opens the turn's details (orders, warnings, cities) in a bottom sheet.
  const [details, setDetails] = useState(false);
  const openDetails = useCallback(() => { useGame.getState().select(null); setDetails(true); }, []);
  const selection = useGame((s) => s.selection);
  useEffect(() => {
    if (!selection) return;
    setDetails(false);
    if (phone && useGame.getState().reportOpen) useGame.getState().set({ reportOpen: false, reportArrow: null });
  }, [selection]); // eslint-disable-line react-hooks/exhaustive-deps
  // A phone shows the turn report inside This Turn's sheet, one surface with a way back, never as a second card.
  const reportShown = useGame((s) => s.reportOpen && !!s.report);
  // TurnReport waits for the celebration. Keep its request, but hide its empty sheet until then.
  const { holding } = useCelebration();
  const waitingForReport = reportShown && holding;
  useEffect(() => {
    if (!phone || !reportShown) return;
    if (useGame.getState().selection) useGame.getState().select(null);
    setDetails(true);
  }, [phone, reportShown]);
  const closeDetails = useCallback(() => { setDetails(false); if (useGame.getState().reportOpen) useGame.getState().set({ reportOpen: false, reportArrow: null }); }, []);
  const backToTurn = useCallback(() => useGame.getState().set({ reportOpen: false, reportArrow: null }), []);
  // The Ping lesson needs Ping, which stands just above the sheet: the sheet stays short while it is up.
  const pingLesson = useAdvisor((s) => s.showing === 'teamPing');
  return (
    <aside className="right-sidebar" aria-label="Empire sidebar">
      <SeatBar race={<VpTrack showGoal={!phone} />} onOpenDetails={phone ? openDetails : undefined} />
      {phone && <Minimap />}
      {phone && details && !waitingForReport && <PhoneSheet key={reportShown ? 'report' : 'turn'} label={reportShown ? 'Turn report' : 'This turn'} onClose={closeDetails}
        onBack={reportShown ? backToTurn : undefined} backLabel="This Turn" collapse={pingLesson}>
        {reportShown ? <TurnReport embedded /> : <SeatBar phoneDetails onDone={closeDetails} />}
      </PhoneSheet>}
      <PingControl />
    </aside>
  );
});

const SelectionDock = memo(function SelectionDock() {
  const views = useGame((s) => s.views);
  const seat = useGame((s) => s.seat);
  const selection = useGame((s) => s.selection);
  // A new aim starts short. Reopening the list belongs to the player, so hover never resets the sheet.
  const airPick = useGame((s) => s.selection?.kind === 'air' && s.air.plane === s.selection.id ? s.air.what : null);
  const mode = useGame((s) => s.mode);
  const placing = useGame((s) => !!s.place);
  // The Yields lesson asks for the Lens, which stands above the sheet: the sheet stays short while it is up.
  const yieldsLesson = useAdvisor((s) => s.showing === 'mapYields');
  const phone = usePhoneLayout();
  const view = views?.[seat];
  if (!view) return null;
  const unit = selection?.kind === 'unit' ? view.units.find((u) => u.id === selection.id) : null;
  const city = selection?.kind === 'city' ? view.cities.find((c) => c.id === selection.id) : null;
  const plane = selection?.kind === 'air' ? view.aircraft?.find((a) => a.id === selection.id) : null;
  const airCity = plane ? view.cities.find((c) => c.id === plane.city) : null;
  // The name the unit card uses: a faction's own unit carries its own name.
  const selected = unit ?? plane;
  const unitName = selected ? itemName({ kind: 'Unit', unit: selected.kind }, view.players.find((p) => p.id === selected.owner)?.faction) : null;
  const panel = <>
    {unit && <UnitPanel unit={unit} view={view} />}
    {plane && airCity && <AirWing city={airCity} view={view} planeId={plane.id} />}
    {city && <CityPanel city={city} view={view} />}
  </>;
  // A phone shows the selection in a bottom sheet over the map's lower part, so the map stays in view above it.
  if (phone) return (
    <div className="command-docks">
      <div className="left-dock" data-overlay-slot="selection-dock">
        {(unit || (plane && airCity) || city) && <PhoneSheet key={`${selection?.kind}-${selection?.id}-${airPick}`}
          label={city ? city.name : unitName ?? 'Air wing'} onClose={() => useGame.getState().select(null)}
          collapse={(!!unit && mode !== 'normal') || yieldsLesson || placing}
          peek={city ? (expand) => <CityPanel city={city} view={view} peek={() => {
            // The full sheet hides Lens. Defer its lesson like Not now, without marking it learned.
            if (yieldsLesson) useAdvisor.getState().skip('mapYields', view.turn);
            expand();
          }} /> : unit ? <>
            <div className="phone-peek-title"><b>{unitName}</b><span className="phone-peek-stats"><span role="img" aria-label={`Health ${unit.hp}`}><Bar value={unit.hp} max={100} color={healthColor(unit.hp / 100)} className="hp-bar" /></span><MovePips moves={comingTurnMoves(view, unit)} max={unit.max_moves} bonus={moveBonusSource(view, unit)} /></span></div>
            <UnitPanel unit={unit} view={view} peek />
          </> : plane && airCity && <>
            <div className="phone-peek-title">
              <b>{unitName}</b>
              <span className="air-base">{airCity.name}</span>
              <span className="phone-peek-stats">
                {hasUnlimitedAirRange(plane.kind) ? 'Any range' : `Range ${strikeRange(plane.kind)}`}
                <span role="img" aria-label={`Health ${plane.hp}`}><Bar value={plane.hp} max={100} color={healthColor(plane.hp / 100)} className="hp-bar" /></span>
              </span>
            </div>
            <AirWing city={airCity} view={view} planeId={plane.id} peek />
          </>}>{panel}</PhoneSheet>}
      </div>
    </div>
  );
  return (
    <div className="command-docks">
      <div className="left-dock" data-overlay-slot="selection-dock">
        {selection && <button className="btn quiet selection-close touch-only" onClick={() => useGame.getState().select(null)}>Close selection</button>}
        {panel}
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
  const observerActive = useGame(isReadOnlyObserver);
  const observerCleanHud = useGame((s) => s.observer.active && s.observer.cleanHud);
  const conn = useGame((s) => (s.client?.kind === 'remote' ? s.net?.conn : null));
  const away = useGame((s) => awayLine(awayPlayers(s), 'until'));
  const credentialRejected = useGame((s) => s.client?.kind === 'remote' && s.net?.credentialRejected);
  // The one place the phone-native shell is chosen (observers keep the older layout until it has an observer bar).
  const phone = usePhoneLayout();
  const mobile = phone && mobileShellOn() && !observerActive;
  // The one place the desktop-native frame is chosen (observers keep the older layout until it has an observer bar).
  const spectating = useGame((s) => s.spectator.unlocked);
  const desk = !phone && deskShellOn() && !observerActive && !spectating;

  useEffect(() => {
    const warm = (s: ReturnType<typeof useGame.getState>) => {
      const v = s.views?.[s.seat];
      // In the order a player is likely to need them: each set waits for the one before it.
      if (v) { warmTechTreeArt(v); warmDiplomacyArt(v, mobile); warmSmallArt(); }
    };
    warm(useGame.getState());
    return useGame.subscribe(warm);
  }, [mobile]);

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
  if (me === null) return null;

  return (
    <CelebrationProvider><div className={`game${mobile ? ' mobile-game' : ''}${desk ? ' desk-game' : ''}${observerCleanHud ? ' observer-clean-hud' : ''}`} style={{ ['--seat' as string]: playerColor(me) }}>
      <MemoMapCanvas />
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
      <MemoTurnReport />
      {!mobile && <MemoDiplomacyPanel />}
      {!observerActive && !mobile && <MemoDeclareWarPrompt />}
      {/* The phone shell orders the faction goal on a plate (mobile/sheets/GoalPlate.tsx). */}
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
      {!observerActive && <MemoAdvisor />}
      {!observerActive && <PhoneNextBuildRing />}
      {!mobile && <MemoObserverBar />}
      {!observerActive && !mobile && <LiveFeedbackPill />}
      {!mobile && <BusyOverlay />}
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
      ) : conn === 'open' && away && !mobile ? (
        // The phone shell says who is away on its supply rail (mobile/sheets/TurnExtras.tsx::AwayPlaque).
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
      {conn !== 'taken' && !mobile && <MemoGameErrorToast />}
    </div></CelebrationProvider>
  );
}
