import { lazy, Suspense, useEffect, useState } from 'react';
import { useGame } from '../store';
import { isGuideSearchShortcut, isGuideShortcut, useGuide } from './guideState';

// The full Guide (~110 kB of rules reference and Guide.css) loads only once the player opens How to Play.
const GuideDialog = lazy(() => import('./GuideDialog').then((m) => ({ default: m.GuideDialog })));

/** Mounted once above the screens: keeps `?` and out-of-game `⌘K` active while deferring the Guide bundle until opened. */
export function Guide() {
  const open = useGuide((s) => s.open);
  const show = useGuide((s) => s.show);
  const close = useGuide((s) => s.close);
  const openSearch = useGuide((s) => s.openSearch);
  const [everOpened, setEverOpened] = useState(open);
  if (open && !everOpened) setEverOpened(true);

  useEffect(() => {
    // Keep `?` in the bubble phase so open modal dialogs with `trapKeys` still trap it.
    const onHelp = (e: KeyboardEvent) => {
      if (isGuideShortcut(e)) {
        e.preventDefault();
        if (useGuide.getState().open) close();
        else show();
      }
    };
    // Capture `⌘K` / `Ctrl+K` outside a game (title, lobby, setup) so it opens Guide search without touching in-game CommandBar.
    const onSearch = (e: KeyboardEvent) => {
      if (useGame.getState().screen !== 'game' && isGuideSearchShortcut(e)) {
        e.preventDefault();
        e.stopPropagation();
        openSearch();
      }
    };
    window.addEventListener('keydown', onHelp);
    window.addEventListener('keydown', onSearch, true);
    return () => {
      window.removeEventListener('keydown', onHelp);
      window.removeEventListener('keydown', onSearch, true);
    };
  }, [show, close, openSearch]);

  if (!everOpened) return null;
  return (
    <Suspense fallback={null}>
      <GuideDialog />
    </Suspense>
  );
}
