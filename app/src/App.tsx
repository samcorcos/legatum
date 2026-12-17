import { lazy, Suspense, useEffect, useSyncExternalStore } from 'react';
import { useGame } from './store';
import { TitleScreen } from './screens/TitleScreen';
import { Guide } from './ui/Guide';
import { LoadingScreen, useLoadingPlate } from './screens/LoadingScreen';
import { usePerfOverlay } from './ui/perfOverlayState';
import { installPressFeedback } from './feel/pressFeedback';
import { ClientErrorScreen } from './screens/ClientErrorScreen';
import { markTitleReady } from './perfTelemetry';
import { terrainSpritesReady } from './map/terrainVariant';
import { PHONE_LAYOUT_QUERY, phoneWidth } from './platform/phone';
import { useGuide } from './ui/guideState';
import './feel/pressFeedback.css';

// Non-initial screens and the opt-in performance overlay stay out of the Title screen entry bundle. Every one of
// them but Staging paints terrain (a map or a world backdrop), so each of those also waits for the terrain art, which loads behind the title.
const withTerrain = <T,>(load: Promise<T>): Promise<T> => Promise.all([load, terrainSpritesReady()]).then(([m]) => m);
const LobbyScreen = lazy(() => withTerrain(import('./screens/LobbyScreen')).then((m) => ({ default: m.LobbyScreen })));
const JoinScreen = lazy(() => withTerrain(import('./screens/JoinScreen')).then((m) => ({ default: m.JoinScreen })));
const OnlineLobbyScreen = lazy(() => withTerrain(import('./screens/OnlineLobbyScreen')).then((m) => ({ default: m.OnlineLobbyScreen })));
const StagingScreen = lazy(() => import('./screens/StagingScreen').then((m) => ({ default: m.StagingScreen })));
const GameScreen = lazy(() => withTerrain(import('./screens/GameScreen')).then((m) => ({ default: m.GameScreen })));
// The phone-native screens before the map (mobile/pregame/): every phone gets them, as it gets the in-game shell.
const SoloSetup = lazy(() => import('./mobile/pregame/SoloSetup').then((m) => ({ default: m.SoloSetup })));
const HostRoom = lazy(() => import('./mobile/pregame/GameRoom').then((m) => ({ default: m.HostRoom })));
const GuestRoom = lazy(() => import('./mobile/pregame/GameRoom').then((m) => ({ default: m.GuestRoom })));
// How to Play as phone pages: the Guide's own chapters (ui/GuideContent.tsx) drawn by mobile/pages/GuidePage.tsx.
const PhoneGuidePage = lazy(() => Promise.all([import('./mobile/pages/GuidePage'), import('./ui/GuideContent'), import('./ui/Guide.css')]).then(([page, content]) => {
  // A chapter read on a phone says what the phone shell does (taps twice for a tile, the Research page by era).
  const PhoneChapter = ({ section }: { section: Parameters<typeof content.GuideContent>[0]['section'] }) => <content.GuideContent section={section} phone />;
  return {
    default: function PhoneGuideBody() {
      const { section, show, close } = useGuide();
      return <page.GuidePage sections={content.GUIDE_SECTIONS} Content={PhoneChapter} section={section} show={show} close={close} />;
    },
  };
}));
const PerfOverlay = lazy(() => import('./ui/PerfOverlay').then((m) => ({ default: m.PerfOverlay })));

/** The one place the game asks whether the window is phone-sized (platform/phone.ts). Every screen is told by a prop:
 * a phone gets the phone-native layer (mobile/) before the map and in the game, on the web and in the iPhone app. */
function subscribePhone(change: () => void) {
  const media = window.matchMedia?.(PHONE_LAYOUT_QUERY);
  media?.addEventListener?.('change', change);
  return () => media?.removeEventListener?.('change', change);
}
function usePhoneLayout(): boolean {
  return useSyncExternalStore(subscribePhone, phoneWidth, () => false);
}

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
  const setupMode = useGame((s) => s.setupMode);
  const phone = usePhoneLayout();
  useEffect(() => {
    boot();
  }, [boot]);
  useEffect(() => {
    if (!booted || screen !== 'title') return;
    markTitleReady();
    // Behind the title: the map art first (every next screen waits for it), then the setup screen's code and portraits.
    // Both are optional: a failed download here must never reach the crash screen; the route's own import retries when it is needed.
    const ignore = () => undefined;
    void terrainSpritesReady().then(() => {
      (phone ? import('./mobile/pregame/SoloSetup') : import('./screens/LobbyScreen')).catch(ignore);
      import('./artWarm').then((m) => m.warmSetupArt()).catch(ignore);
    });
  }, [booted, screen, phone]);
  const loading = !!busy && LOADING_TASKS.has(busy);
  const plate = useLoadingPlate(loading, busy);
  if (!booted) return <LoadingScreen task="Loading…" />;
  if (error?.startsWith('The game engine (WASM) is missing from this build.')) return <ClientErrorScreen message={error} />;
  const body =
    screen === 'title' ? (
      <TitleScreen phone={phone} />
    ) : (
      <Suspense fallback={plate && !plate.leaving ? null : <LoadingScreen task="Loading…" />}>
        {screen === 'setup' ? (phone ? (setupMode === 'solo' ? <SoloSetup /> : <HostRoom />) : <LobbyScreen />)
          : screen === 'join' ? <JoinScreen /> : screen === 'online' ? <OnlineLobbyScreen />
          : screen === 'staging' ? (phone ? <GuestRoom /> : <StagingScreen />) : <GameScreen phone={phone} />}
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
      {phone ? <PhoneGuide /> : <Guide />}
    </>
  );
}

/** How to Play on a phone: mounted only while open, so its pages and the rules text load when first asked for. */
function PhoneGuide() {
  const open = useGuide((s) => s.open);
  if (!open) return null;
  return <Suspense fallback={null}><PhoneGuidePage /></Suspense>;
}
