import { useEffect, useLayoutEffect, useRef, type CSSProperties, type RefObject } from 'react';
import { useCombatFx } from '../feel';
import { useGame } from '../store';
import { advisorArt, advisorFace, POSES } from './advisorArt';
import { cardCovers, pinnedCards, useStage, type Stage } from './advisorStage';
import { openAsk, useAsk, useCanAsk } from './ask/askState';

const useFaction = () => useGame((s) => { const v = s.views?.[s.seat]; return v?.players.find((p) => p.id === v.me)?.faction ?? null; });

/** His face alone, where there is no room for the rest of him. */
export function AdvisorFace({ size }: { size: number }) {
  const faction = useFaction(), src = faction && advisorFace(faction);
  return <span className="advisor-face" style={{ '--face': `${size}px` } as CSSProperties} aria-hidden="true">{src && <img src={src} alt="" draggable={false} />}</span>;
}

/** Turns in which the label under him shows by itself. After that it waits for the pointer. */
const LABEL_TURNS = 5;
const FIGURE = '.advisor-figure';

/** The advisor himself. A click asks him something, or asks about what he has just said. `said`: he leans in when it changes. */
export function AdvisorFigure({ stage, speaking, tucked, said, about }: { stage: Stage; /** A bubble is beside him, or about to be. */ speaking: boolean; /** Smaller while he waits. */ tucked?: boolean; said?: string; /** His suggestion can be asked about. */ about: boolean }) {
  const faction = useFaction(), canAsk = useCanAsk(), layout = useStage(stage, tucked && stage === 'rest' && !speaking);
  const turn = useGame((s) => s.views?.[s.seat]?.turn ?? 0);
  const animated = useCombatFx((s) => s.enabled), pointing = useAsk((s) => !!s.ring);
  const body = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (!said || !animated || matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    body.current?.animate?.([{ transform: 'none' }, { transform: 'rotate(-1.1deg) translateY(-2px)', offset: 0.22 }, { transform: 'rotate(0.6deg)', offset: 0.55 }, { transform: 'none' }], { duration: 1500, easing: 'ease-in-out' });
  }, [said, animated]);
  const at = layout?.figure;
  if (!faction || !at) return null;
  const pose = pointing && stage !== 'audience' ? 'point' : 'speak';
  return <button type="button" className={`advisor-figure ${stage}${animated ? '' : ' still'}`} data-testid="advisor-figure" data-stage={stage} data-pose={pose}
    aria-label="Ask your advisor" title={stage === 'rest' ? 'Ask your advisor' : undefined} disabled={!canAsk || stage === 'talk' || stage === 'audience'}
    style={at} onClick={() => openAsk(about ? 'advice' : undefined)}>
    <span className="advisor-hit" />
    {/* Forward, he is not mirrored: drawn afresh, he fades in facing the other way rather than flipping. */}
    <span key={String(stage === 'audience')} className="advisor-body" ref={body}>{POSES.map((p) => { const art = advisorArt(faction, p);
      return art && <img key={p} className={p === pose ? 'on' : undefined} {...art} sizes={`${at.width}px`} alt="" draggable={false} />; })}</span>
    {stage === 'rest' && !speaking && canAsk && <span className={`advisor-label${turn <= LABEL_TURNS ? ' on' : ''}`}>Ask me anything</span>}
  </button>;
}

/** The bubble's tail, drawn afresh each frame, since both ends may be moving. */
export function AdvisorTail({ of }: { of: RefObject<HTMLElement | null> }) {
  const path = useRef<SVGPathElement>(null);
  useLayoutEffect(() => {
    let frame = 0, last = '';
    const draw = () => {
      const bubble = of.current?.getBoundingClientRect(), man = document.querySelector(FIGURE)?.getBoundingClientRect();
      let d = '';
      if (bubble?.width && man?.width && man.left > bubble.right - 1 && man.left - bubble.right < 230) {
        // Toward his mouth, but no longer than a tail should be; from the top, it ends over the card, clear of the panel beside it.
        const mouth = { x: man.left + man.width * 0.3, y: man.top + man.width * 0.42 }, side = Math.max(bubble.top + 24, Math.min(mouth.y, bubble.bottom - 24));
        // From the card's side only while he is beside it: standing higher, on a tall This Turn, it would cross that panel.
        const above = mouth.y < bubble.top - 6 && (man.bottom < side + 11 || bubble.top - mouth.y > 0.8 * (mouth.x - bubble.right));
        const from = above ? { x: bubble.right - 56, y: bubble.top + 1 } : { x: bubble.right - 1, y: side };
        const dx = mouth.x - from.x, dy = mouth.y - from.y, k = Math.min(1, (above ? 84 : 46) / Math.hypot(dx, dy), above ? 60 / dx : 1);
        const x = Math.round(from.x + dx * k), y = Math.round(from.y + dy * k);
        const x1 = from.x - (above ? 20 : 0), x2 = from.x + (above ? 20 : 0);
        const y1 = from.y - (above ? 0 : 11), y2 = from.y + (above ? 0 : 11);
        const top = Math.min(y1, y);
        if (!cardCovers(pinnedCards(), { left: x1, top, width: Math.max(x2, x) - x1, height: Math.max(y2, y) - top })) {
          d = `M${x1} ${y1} L${x} ${y} L${x2} ${y2}`;
        }
      }
      if (d !== last) path.current?.setAttribute('d', last = d);
      frame = requestAnimationFrame(draw);
    };
    draw();
    return () => cancelAnimationFrame(frame);
  }, [of]);
  return <svg className="advisor-tail" aria-hidden="true"><path ref={path} /></svg>;
}
