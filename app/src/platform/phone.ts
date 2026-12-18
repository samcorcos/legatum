// Which layout the game is drawn in. A screen under 700 px wide is a phone, on the web and in the iPhone app alike, and
// a phone always gets the phone-native layer (app/src/mobile/; docs/design/decisions/2026-12/17-every-phone-gets-the-shell.md).
// App.tsx is the one component that asks (`usePhoneLayout`) and passes the answer down; nothing else branches on width.

export const PHONE_LAYOUT_QUERY = '(max-width: 699px)';

/** The window is phone-sized right now (for code that runs once, outside React: a new game's telemetry). */
export function phoneWidth(): boolean {
  return typeof window !== 'undefined' && !!window.matchMedia?.(PHONE_LAYOUT_QUERY).matches;
}

/** Running inside the iPhone app (Capacitor), not a browser tab. */
export function inNativeApp(): boolean {
  try { return typeof window !== 'undefined' && !!window.Capacitor?.isNativePlatform?.(); } catch { return false; }
}

/** Keeps `<html class="m-phone">` in step with the window from before React mounts, so the screens before the map that
 * are not phone pages of their own (the title, the loading screen, the crash card) style themselves from the same
 * answer (mobile/pregame/beforeMap.css). */
export function installPhoneClass(): void {
  if (typeof window === 'undefined' || !window.matchMedia) return;
  const media = window.matchMedia(PHONE_LAYOUT_QUERY);
  const apply = () => document.documentElement.classList.toggle('m-phone', media.matches);
  apply();
  media.addEventListener?.('change', apply);
}
