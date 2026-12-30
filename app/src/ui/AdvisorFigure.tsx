import { useId, useLayoutEffect, useRef, useState } from 'react';
import { openAsk, useCanAsk } from './ask/askState';

/** The advisor: one stand-in for every people until each has a painted adviser of its own (#4350). `look`: which way the eyes turn. */
export const AdvisorFigure = ({ size, look = 0 }: { size: number; look?: -1 | 0 | 1 }) => {
  const disc = useId();
  return <svg className="advisor-person" width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
    <circle cx="32" cy="32" r="30.5" fill="var(--panel-3)" stroke="var(--gilt)" strokeWidth="3" />
    <clipPath id={disc}><circle cx="32" cy="32" r="29" /></clipPath>
    <g clipPath={`url(#${disc})`}>
      {/* Robe and its collar */}
      <path d="M4 66c2-15 12-21 28-21s26 6 28 21z" fill="#3f4a4d" />
      <path d="M22 46l10 11 10-11 3 3-13 17-13-17z" fill="var(--gilt)" />
      {/* Cap, face and beard */}
      <path d="M18 27c0-24 28-24 28 0z" fill="#3f4a4d" />
      <path d="M19 27c0 13 5 22 13 22s13-9 13-22z" fill="#d9b48c" />
      <path d="M20 35c2 13 7 21 12 21s10-8 12-21c-3 4-7 4-12 4s-9 0-12-4z" fill="#ece4d2" />
      <rect x="16" y="23" width="32" height="5" rx="2.5" fill="var(--gilt)" />
      <path d="M28.500 42.500q3.500 2.500 7 0" fill="none" stroke="#7a5a44" strokeWidth="1.800" strokeLinecap="round" />
      <g className="advisor-eyes" transform={`translate(${look * 1.6} 0)`} fill="#241d14"><circle cx="26.500" cy="33.500" r="2.100" /><circle cx="37.500" cy="33.500" r="2.100" /></g>
    </g>
  </svg>;
};

/** What may reach the waiting figure's place: it gives way, since Ask in the top bar wears the same face. */
const IN_THE_WAY = '.game .leader-ribbon, .game .sidebar-scroll > *, .game .ms-side, .game .city-list, .game .d-rail, .game .report, .game .left-dock > *, .game .minimap, .game .moment-lane > *';
const boxes = (selector: string) => [...document.querySelectorAll(selector)].map((el) => el.getBoundingClientRect()).filter((r) => r.width > 0 && r.height > 0);
const MARGIN = 10;

/** Nothing to suggest: the advisor waits just above the turn button, and a click still opens the questions. */
export function RestingAdvisor() {
  const canAsk = useCanAsk();
  const button = useRef<HTMLButtonElement>(null);
  const [at, setAt] = useState<{ right: number; bottom: number } | null>(null);
  useLayoutEffect(() => {
    if (!canAsk) return;
    const place = () => {
      const dock = boxes('.game .hud-bottom-right, .game .d-turnbox'), own = button.current?.getBoundingClientRect();
      if (!dock.length || !own) return setAt(null);
      const right = Math.min(Math.max(...dock.map((r) => r.right)), innerWidth - MARGIN), bottom = Math.min(...dock.map((r) => r.top)) - MARGIN;
      const covered = bottom - own.height < 0 || boxes(IN_THE_WAY).some((r) => r.left < right && r.right > right - own.width && r.top < bottom + MARGIN && r.bottom + MARGIN > bottom - own.height);
      setAt((was) => covered ? null : was?.right === innerWidth - right && was.bottom === innerHeight - bottom ? was : { right: innerWidth - right, bottom: innerHeight - bottom });
    };
    place();
    const timer = window.setInterval(place, 200);
    addEventListener('resize', place);
    return () => { clearInterval(timer); removeEventListener('resize', place); };
  }, [canAsk]);
  return canAsk ? <button ref={button} type="button" className="advisor-resting" data-testid="advisor-resting" title="Ask a question (⌘K / Ctrl+K)" style={at ?? { visibility: 'hidden' }} onClick={() => openAsk()}>
    <AdvisorFigure size={48} /><span>Ask a question</span>
  </button> : null;
}
