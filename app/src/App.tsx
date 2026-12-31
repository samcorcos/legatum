import { lazy, Suspense, useEffect } from 'react';
import { useGame } from './store';
import { TitleScreen } from './screens/TitleScreen';
import { Guide } from './ui/Guide';
import { LoadingScreen, useLoadingPlate } from './screens/LoadingScreen';
import { usePerfOverlay } from './ui/perfOverlayState';
import { installPressFeedback } from './feel/pressFeedback';
import { ClientErrorScreen } from './screens/ClientErrorScreen';
import { markTitleReady } from './perfTelemetry';
import { terrainSpritesReady } from './map/terrainVariant';
import { useMapDisplay } from './platform/mapDisplay';
import { SmallScreenNotice } from './ui/SmallScreenNotice';
import './feel/pressFeedback.css';

// Non-initial screens and the opt-in performance overlay stay out of the Title screen entry bundle. The setup screens
// paint a world behind them, so each of those also waits for the terrain art, which loads behind the title. The flat map has
// no paintings: with it chosen, the art waits until a setup screen or the 3D map asks for it.
const withTerrain = <T,>(load: Promise<T>): Promise<T> => Promise.all([load, terrainSpritesReady()]).then(([m]) => m);
const LobbyScreen = lazy(() => withTerrain(import('./screens/LobbyScreen')).then((m) => ({ default: m.LobbyScreen })));
const JoinScreen = lazy(() => withTerrain(import('./screens/JoinScreen')).then((m) => ({ default: m.JoinScreen })));
const OnlineLobbyScreen = lazy(() => withTerrain(import('./screens/OnlineLobbyScreen')).then((m) => ({ default: m.OnlineLobbyScreen })));
const StagingScreen = lazy(() => import('./screens/StagingScreen').then((m) => ({ default: m.StagingScreen })));
const GameScreen = lazy(() => (useMapDisplay.getState().enabled ? withTerrain(import('./screens/GameScreen')) : import('./screens/GameScreen')).then((m) => ({ default: m.GameScreen })));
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
    if (!booted || screen !== 'title') return;
    markTitleReady();
    // Behind the title: the map art first (every next screen waits for it), then the setup screen's code and portraits.
    // Both are optional: a failed download here must never reach the crash screen; the route's own import retries when it is needed.
    const ignore = () => undefined;
    void (useMapDisplay.getState().enabled ? terrainSpritesReady() : Promise.resolve()).then(() => {
      import('./screens/LobbyScreen').catch(ignore);
      import('./artWarm').then((m) => m.warmSetupArt()).catch(ignore);
    });
  }, [booted, screen]);
  const in3d = useMapDisplay((s) => s.enabled);
  useEffect(() => { if (in3d) void terrainSpritesReady(); }, [in3d]);
  const loading = !!busy && LOADING_TASKS.has(busy);
  const plate = useLoadingPlate(loading, busy);
  if (!booted) return <LoadingScreen task="Loading…" />;
  if (error?.startsWith('The game engine (WASM) is missing from this build.')) return <ClientErrorScreen message={error} />;
  const body =
    screen === 'title' ? (
      <TitleScreen />
    ) : (
      <Suspense fallback={plate && !plate.leaving ? null : <LoadingScreen task="Loading…" />}>
        {screen === 'setup' ? <LobbyScreen />
          : screen === 'join' ? <JoinScreen /> : screen === 'online' ? <OnlineLobbyScreen />
          : screen === 'staging' ? <StagingScreen /> : <GameScreen />}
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
      <SmallScreenNotice />
    </>
  );
}
