import { useEffect, useState } from 'react';
import { createPortal } from 'react-dom';
import { useGame } from '../../store';
import { AdvisorRing, targetElement } from '../Advisor';
import { useAsk } from './askState';

/** Points at the control an answer named. The place it is in may still be opening, so it looks for a moment. */
export function AskRing() {
  const target = useAsk((s) => s.ring);
  const turn = useGame((s) => s.views?.[s.seat]?.turn);
  const [host, setHost] = useState<Element | null>(null);
  useEffect(() => {
    setHost(null);
    if (target?.kind !== 'control') return;
    const clear = () => useAsk.setState({ ring: null });
    const until = performance.now() + 2000;
    let frame = 0;
    const look = () => {
      const el = targetElement(target);
      // The phone groups builds under “All”: open that list, never a build.
      if (el?.hasAttribute('data-advisor-unfold')) el.click();
      else if (el) {
        el.scrollIntoView?.({ block: 'center', inline: 'center' });
        el.focus({ preventScroll: true });
        setHost(el.closest('dialog[open]') ?? document.body);
        window.addEventListener('pointerdown', clear, true);
        window.addEventListener('keydown', clear, true);
        return;
      }
      if (performance.now() < until) frame = requestAnimationFrame(look); else clear();
    };
    frame = requestAnimationFrame(look);
    return () => {
      cancelAnimationFrame(frame);
      window.removeEventListener('pointerdown', clear, true);
      window.removeEventListener('keydown', clear, true);
    };
  }, [target]);
  useEffect(() => () => useAsk.setState({ ring: null }), [turn]);
  return host && target ? createPortal(<AdvisorRing target={target} still />, host) : null;
}
