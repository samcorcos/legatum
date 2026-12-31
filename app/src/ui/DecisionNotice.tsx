import { useLayoutEffect, useRef } from 'react';
import { laneDrop } from '../celebrate/laneDrop';
import { useGame } from '../store';
import { undoNotice, useNoticeLifetime } from '../notice';
import { Amounts } from './Amounts';
import { Icon, Kbd } from './bits';
import { useCoarsePointer } from './useCoarsePointer';
import './DecisionNotice.css';

/** G17: the non-blocking confirmation over the map after a decision; Undo is its one action (Z too, notice.ts). */
export function DecisionNotice() {
  const notice = useGame((s) => s.notice);
  const touch = useCoarsePointer();
  useNoticeLifetime();
  const box = useRef<HTMLDivElement>(null);
  // A wide leader ribbon reaches over the middle of the map: the notice sits under it, never on a portrait.
  useLayoutEffect(() => {
    const el = box.current, ribbon = el?.closest('.game')?.querySelector('.leader-ribbon');
    if (!el || !ribbon) return;
    let drop = 0;
    const measure = () => {
      drop = laneDrop(el.getBoundingClientRect(), ribbon.getBoundingClientRect(), drop);
      el.style.setProperty('--notice-drop', `${drop}px`);
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    observer.observe(ribbon);
    window.addEventListener('resize', measure);
    return () => { observer.disconnect(); window.removeEventListener('resize', measure); };
  }, [notice?.id]);
  if (!notice) return null;
  // Tooltips stay clear of it (Tip's avoid list): a hover in the sidebar must not cover Undo.
  return <div ref={box} className={`toast decision-notice${notice.tone === 'bad' ? ' bad' : ''}`} role="status" data-tip-avoid>
    <span>{notice.tone === 'bad' && <><Icon name="ui-alert" size={14} className="ui-mark" /> </>}<Amounts text={notice.text} /></span>
    <button className="btn quiet" aria-label="Undo" onClick={undoNotice}>Undo{!touch && <> <Kbd>Z</Kbd></>}</button>
  </div>;
}
