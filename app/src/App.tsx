import { lazy, Suspense, useEffect } from 'react';
import { useGame } from './store';
import { TitleScreen } from './screens/TitleScreen';
import { Guide } from './ui/Guide';
import { LoadingScreen, useLoadingPlate } from './screens/LoadingScreen';
import { usePerfOverlay } from './ui/perfOverlayState';
import { installPressFeedback } from './feel/pressFeedback';
import { ClientErrorScreen } from './screens/ClientErrorScreen';
import { markTitleReady } from './perfTelemetry';
import './feel/pressFeedback.css';

// Non-initial screens and the opt-in performance overlay stay out of the Title screen entry bundle.
const LobbyScreen = lazy(() => import('./screens/LobbyScreen').then((m) => ({ default: m.LobbyScreen })));
const JoinScreen = lazy(() => import('./screens/JoinScreen').then((m) => ({ default: m.JoinScreen })));
const OnlineLobbyScreen = lazy(() => import('./screens/OnlineLobbyScreen').then((m) => ({ default: m.OnlineLobbyScreen })));
const StagingScreen = lazy(() => import('./screens/StagingScreen').then((m) => ({ default: m.StagingScreen })));
const GameScreen = lazy(() => import('./screens/GameScreen').then((m) => ({ default: m.GameScreen })));
const PerfOverlay = lazy(() => import('./ui/PerfOverlay').then((m) => ({ default: m.PerfOverlay })));

/** Store `busy` tasks that load the engine, generate a world or open a save: they get the full loading screen. */
const LOADING_TASKS = new Set(['Surveying the map…', 'Loading…']);

export function App() {
  useEffect(installPressFeedback, []);
  const screen = useGame((s) => s.screen);
  const booted = useGame((s) => s.booted);
  const boot = useGame((s) => s.boot);
  const busy = useGame((s) => s.busy);
  const error = useGame((s) => s.error);
  const perfOn = usePerfOverlay((s) => s.on);
  useEffect(() => {
    boot();
  }, [boot]);
  useEffect(() => {
    if (booted && screen === 'title') markTitleReady();
  }, [booted, screen]);
  const loading = !!busy && LOADING_TASKS.has(busy);
  const plate = useLoadingPlate(loading, busy);
  if (!booted) return <LoadingScreen task="Loading…" />;
  if (error?.startsWith('The game engine (WASM) is missing from this build.')) return <ClientErrorScreen message={error} />;
  const body =
    screen === 'title' ? (
      <TitleScreen />
    ) : (
      <Suspense fallback={plate && !plate.leaving ? null : <LoadingScreen task="Loading…" />}>
        {screen === 'setup' ? <LobbyScreen /> : screen === 'join' ? <JoinScreen /> : screen === 'online' ? <OnlineLobbyScreen /> : screen === 'staging' ? <StagingScreen /> : <GameScreen />}
      </Suspense>
    );
  return (
    <>
      {body}
      {plate && <LoadingScreen task={plate.task} leaving={plate.leaving} />}
      {perfOn && (
        <Suspense fallback={null}>
          <PerfOverlay />
        </Suspense>
      )}
      <Guide />
    </>
  );
}
