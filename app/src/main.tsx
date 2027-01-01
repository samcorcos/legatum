import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import './brand/tokens.css';
import './brand/fonts';
import './styles.css';
import { listenForWorkload } from './turnWorkload';
import { startFrameTelemetry } from './frameTelemetry';
import { startBootTracking, setBootPhase } from './loadTelemetry';
import { perfNow, recordTerrainMs } from './perfTelemetry';
import './online.css';
import './touch.css';
import { App } from './App';
import { useGame } from './store';
import { refreshAdvisorDefault } from './platform/accounts';
import { retryGameHistory } from './platform/archive';
import { installSound } from './feel';
import { installDisplay } from './platform/display';
import { installPageZoomGuard } from './platform/pageZoom';
import { installBrowserMenuGuard } from './platform/browserMenu';
import { setMusicForView } from './feel/sound';
import { startArtClock } from './map/artWait';
import { terrainSpritesReady } from './map/terrainVariant';
import { useMapDisplay } from './platform/mapDisplay';
import { loadWasmModule, wasmAvailable } from './wasmClient';
import { CrashCard, RootErrorBoundary, installGlobalErrorHandlers } from './ui/CrashScreen';

// First, so an error anywhere below is logged and a fatal one reaches the crash card, not a blank page.
installGlobalErrorHandlers();
// Counts the previous visit if it closed while still loading, for the next uploaded game (loadTelemetry.ts).
startBootTracking();
// Refresh the last confirmed choice without delaying startup or changing an open game.
void refreshAdvisorDefault();

// Sound unlocks on the first gesture (autoplay rules). The committed viewer's
// people and diplomacy state select the music; title and other screens use the title piece.
installSound();
// Full screen and the browser's install offer (Settings shows them where the browser supports them).
installDisplay();
// A trackpad pinch zooms the map, never the whole page (#2101).
installPageZoomGuard();
// A right-click that misses the map never opens the browser's menu.
installBrowserMenuGuard();
useGame.subscribe((state) => {
  const view = state.screen === 'game' ? state.views?.[state.seat] ?? null : null;
  // Several people at one screen (hot seat) share the music every people hears; one player hears their own people's.
  const me = view?.players.find((p) => p.id === view.me);
  const people = view && state.humans.length === 1 ? me?.faction ?? null : null;
  // Meeting another empire plays their people's music while its plate is up.
  setMusicForView(view, (view && state.meetingPeople) || people, me?.era ?? 1);
});

// The painted ground, trees and works must be decoded before the 3D map draws with them.
// It is several megabytes, so it loads behind the title screen: React mounts once the engine is ready, and the
// 3D game waits for it (App.tsx).
// Until React mounts, index.html's static loading plate fills #root. An engine that is in the build but
// fails to download or start shows the crash card with Reload instead of the app (a build without the
// engine keeps its own "missing from this build" screen).
let engineFailure: unknown = null;
const terrainStart = perfNow();
// The flat map has no paintings, so App.tsx asks for them only when something else needs them.
if (useMapDisplay.getState().enabled) void terrainSpritesReady().finally(() => {
  const end = perfNow();
  if (terrainStart !== null && end !== null) recordTerrainMs(end - terrainStart);
});
void loadWasmModule().then(() => setBootPhase('engine'), (error: unknown) => {
  if (!wasmAvailable()) return;
  console.error('Legatum: the game engine did not load', error);
  engineFailure = error ?? new Error('The game engine did not load');
}).then(() => {
  startArtClock();
  createRoot(document.getElementById('root')!).render(
    <StrictMode>
      {engineFailure ? (
        <CrashCard error={engineFailure} kind="engine" />
      ) : (
        <RootErrorBoundary>
          <App />
        </RootErrorBoundary>
      )}
    </StrictMode>,
  );
});

startFrameTelemetry();
listenForWorkload(useGame.getState);

// Handy for debugging and scripted play-throughs.
(window as unknown as { legatum: typeof useGame }).legatum = useGame;

// A finished game whose upload failed is sent again when the browser comes back online.
const retryArchives = () => { void retryGameHistory().catch((error) => console.warn('game upload', error)); };
window.addEventListener('online', retryArchives);
retryArchives();
