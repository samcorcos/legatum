import { useRef } from 'react';
import { useGame } from '../store';
import { undoNotice, useNoticeLifetime } from '../notice';
import { Amounts } from './Amounts';
import { Icon, Kbd } from './bits';
import { useClearOfRibbon } from './useClearOfRibbon';
import { useCoarsePointer } from './useCoarsePointer';
import './DecisionNotice.css';

/** G17: the non-blocking confirmation over the map after a decision; Undo is its one action (Z too, notice.ts). */
export function DecisionNotice() {
  const notice = useGame((s) => s.notice);
  const touch = useCoarsePointer();
  useNoticeLifetime();
  const box = useRef<HTMLDivElement>(null);
  useClearOfRibbon(box, '--notice-drop', notice?.id);
  if (!notice) return null;
  // Tooltips stay clear of it (Tip's avoid list): a hover in the sidebar must not cover Undo.
  return <div ref={box} className={`toast decision-notice${notice.tone === 'bad' ? ' bad' : ''}`} role="status" data-tip-avoid>
    <span>{notice.tone === 'bad' && <><Icon name="ui-alert" size={14} className="ui-mark" /> </>}<Amounts text={notice.text} /></span>
    <button className="btn quiet" aria-label="Undo" onClick={undoNotice}>Undo{!touch && <> <Kbd>Z</Kbd></>}</button>
  </div>;
}
