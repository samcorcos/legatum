import { lazy, Suspense, useEffect, useState } from 'react';
import { isGuideShortcut, useGuide } from './guideState';

// The full Guide (~110 kB of rules reference and Guide.css) loads only once the player opens How to Play.
const GuideDialog = lazy(() => import('./GuideDialog').then((m) => ({ default: m.GuideDialog })));

/** Mounted once above the screens: keeps the `?` shortcut active while deferring the Guide bundle until opened. */
export function Guide() {
  const open = useGuide((s) => s.open);
  const show = useGuide((s) => s.show);
  const [everOpened, setEverOpened] = useState(open);
  if (open && !everOpened) setEverOpened(true);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!isGuideShortcut(e)) return;
      e.preventDefault();
      show();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [show]);

  if (!everOpened) return null;
  return (
    <Suspense fallback={null}>
      <GuideDialog />
    </Suspense>
  );
}
