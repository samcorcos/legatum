// The game gives orders with the right button, so a right-click that lands on a panel over the map must do nothing, not
// open the browser's own menu. Pictures and links must not peel off as a drag ghost either.

const CONTROL_TYPES = new Set(['range', 'checkbox', 'radio']);

/** Typing fields keep the browser's menu (Paste, spelling), and links keep theirs (Copy link address). */
const keepsMenu = (at: EventTarget | null): boolean => {
  if (!(at instanceof Element)) return false;
  const kept = at.closest('input, textarea, [contenteditable="true"], a[href]');
  return !!kept && !(kept instanceof HTMLInputElement && CONTROL_TYPES.has(kept.type));
};

/** Stops the browser's right-click menu and its picture and link dragging everywhere in the page; returns the uninstaller. */
export function installBrowserMenuGuard(target: Window = window): () => void {
  const menu = (e: Event) => { if (!keepsMenu(e.target)) e.preventDefault(); };
  // A drag of selected text starts on the text itself, and stays the player's.
  const drag = (e: Event) => { if (e.target instanceof Element && e.target.closest('img, a')) e.preventDefault(); };
  target.addEventListener('contextmenu', menu);
  target.addEventListener('dragstart', drag);
  return () => {
    target.removeEventListener('contextmenu', menu);
    target.removeEventListener('dragstart', drag);
  };
}
