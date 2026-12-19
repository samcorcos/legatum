// Whether the game runs as an installed app rather than the website: the iPhone app (Capacitor, mobile/) or the
// desktop app (Electron, desktop/). Both ship the same web build with every file the game plays packed inside,
// films included (tools/release/app-dist.sh), so an installed app plays with no connection.
import { inNativeApp } from './phone';

interface DesktopBridge { platform?: string }

/** The desktop app's bridge (desktop/preload.cjs); absent in every browser and in the iPhone app. */
function desktopBridge(): DesktopBridge | null {
  try {
    return typeof window !== 'undefined' ? ((window as Window & { legatumDesktop?: DesktopBridge }).legatumDesktop ?? null) : null;
  } catch {
    return null;
  }
}

/** Running in the desktop app (Windows, macOS, Linux). */
export function inDesktopApp(): boolean {
  return desktopBridge() !== null;
}

/** Running as an installed app (iPhone or desktop): the game's files, films included, are on the device. */
export function inPackagedApp(): boolean {
  return inNativeApp() || inDesktopApp();
}
