// Whether a desktop window gets the desktop-native frame (app/src/desktop/) or the older layout. Opt-in until it is
// the default: `?desk=1` turns it on for this browser and `?desk=0` turns it off again
// (docs/design/desktop-native/03-plan.md, increment 9).
const KEY = 'legatum.desk-shell';

function read(): boolean {
  if (typeof window === 'undefined') return false;
  try {
    const asked = new URLSearchParams(window.location.search).get('desk');
    if (asked === '1' || asked === '0') localStorage.setItem(KEY, asked);
    return localStorage.getItem(KEY) === '1';
  } catch { return false; }
}

let on: boolean | null = null;
/** Read once per page load: the frame never swaps under a game in progress. */
export function deskShellOn(): boolean {
  return on ??= read();
}
