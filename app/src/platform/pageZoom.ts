// A trackpad pinch over a side panel must not zoom the whole page (#2101): it shrinks every panel and reads as a
// broken game. Chrome and Edge send a pinch as ctrl+wheel; Safari sends its own gesture events. The map handles its
// own zoom (MapCanvas listens for the same events on the canvas), so the page as a whole never zooms.
// Ctrl+plus and ctrl+minus from the keyboard still zoom the page, for players who need larger text.

const GESTURES = ['gesturestart', 'gesturechange', 'gestureend'] as const;

/** True for a wheel event that the browser would turn into page zoom (a trackpad pinch, or ctrl+wheel). */
export const isPageZoomWheel = (e: Pick<WheelEvent, 'ctrlKey'>): boolean => e.ctrlKey;

/** Stops pinch and ctrl+wheel from zooming the page anywhere in it; returns the uninstaller. */
export function installPageZoomGuard(target: Window = window): () => void {
  const wheel = (e: WheelEvent) => { if (isPageZoomWheel(e)) e.preventDefault(); };
  const gesture = (e: Event) => e.preventDefault();
  target.addEventListener('wheel', wheel, { passive: false });
  for (const type of GESTURES) target.addEventListener(type, gesture, { passive: false });
  return () => {
    target.removeEventListener('wheel', wheel);
    for (const type of GESTURES) target.removeEventListener(type, gesture);
  };
}
