// Whether a phone gets the phone-native shell (app/src/mobile/) or the older adapted layout.
// On in the iPhone app. On the website it is opt-in until the old phone layout is removed: `?mobile=1` turns it on
// for this browser and `?mobile=0` turns it off again (docs/design/phone-native/03-plan.md, increment 9).
const KEY = 'legatum.mobile-shell';

function read(): boolean {
  if (typeof window === 'undefined') return false;
  let stored: string | null = null;
  try {
    const asked = new URLSearchParams(window.location.search).get('mobile');
    if (asked === '1' || asked === '0') localStorage.setItem(KEY, asked);
    stored = localStorage.getItem(KEY);
  } catch { /* Storage is blocked: the default below applies. */ }
  if (stored === '1') return true;
  if (stored === '0') return false;
  return inNativeApp();
}

/** Running inside the iPhone app (Capacitor), not a browser tab. */
export function inNativeApp(): boolean {
  try { return typeof window !== 'undefined' && !!window.Capacitor?.isNativePlatform?.(); } catch { return false; }
}

let on: boolean | null = null;
/** Read once per page load: the shell never swaps under a game in progress. */
export function mobileShellOn(): boolean {
  return on ??= read();
}
