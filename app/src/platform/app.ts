// Whether the game runs as the installed desktop app (Electron, desktop/) rather than the website. It ships the same
// web build with every file the game plays packed inside, films included (tools/release/app-dist.sh), so it plays
// with no connection.

interface DesktopBridge { platform?: string }

/** The desktop app's bridge (desktop/preload.cjs); absent in every browser. */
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
