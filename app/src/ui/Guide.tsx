import { lazy, Suspense, useEffect, useState } from 'react';
import { useGame } from '../store';
import { isGuideSearchShortcut, isGuideShortcut, useGuide } from './guideState';

// The full Guide (~110 kB of rules reference and Guide.css) loads only once the player opens How to Play.
const GuideDialog = lazy(() => import('./GuideDialog').then((m) => ({ default: m.GuideDialog })));

/** Mounted once above the screens: keeps `?` and out-of-game `⌘K` active while deferring the Guide bundle until opened. */
export function Guide() {
  const open = useGuide((s) => s.open);
  const show = useGuide((s) => s.show);
  const openSearch = useGuide((s) => s.openSearch);
  const [everOpened, setEverOpened] = useState(open);
  if (open && !everOpened) setEverOpened(true);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (isGuideShortcut(e)) {
        e.preventDefault();
        show();
        return;
      }
      // In a game, CommandBar owns ⌘K / Ctrl+K. Outside a game (title, lobby, setup), it opens Guide search.
      if (useGame.getState().screen !== 'game' && isGuideSearchShortcut(e)) {
        e.preventDefault();
        e.stopPropagation();
        openSearch();
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [show, openSearch]);

  if (!everOpened) return null;
  return (
    <Suspense fallback={null}>
      <GuideDialog />
    </Suspense>
  );
}
