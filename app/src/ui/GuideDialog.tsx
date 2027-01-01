import { useEffect, useRef, type CSSProperties } from 'react';
import { Wordmark } from '../brand/ornaments';
import { GUIDE_SECTIONS, GuideContent } from './GuideContent';
import { guideBlocks } from './guideExport';
import { guideName, isGuideShortcut, useGuide } from './guideState';
import { useCoarsePointer } from './useCoarsePointer';
import { isDialogTabStopVisible, useModalDialog } from './useModalDialog';
import './Guide.css';
import guideArt from '../assets/art/title-keyart-c-road-at-dawn-1600.jpg';

/** Where the command bar's row for this name points (`guideIndex.tsx`). */
export const findHeading = (page: Element, name: string): Element | undefined =>
  [...page.querySelectorAll('h3, h4, h5, summary, dt, b, strong')].find((el) => guideName(guideBlocks(el).map((b) => b.t).join(' ').replace(/\\(.)/g, '$1')) === name);

export function GuideDialog() {
  const { open, section, heading, show, close, previous, back, restoreOffset } = useGuide();
  const page = useRef<HTMLDivElement>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  const touch = useCoarsePointer();

  const { dialogProps } = useModalDialog({
    open, onClose: close, initialFocus: closeButton,
    trapKeys: {
      tabFilter: (el) => isDialogTabStopVisible(el) && el.getClientRects().length > 0,
      onKeyDown: (e) => { if (isGuideShortcut(e.nativeEvent)) { e.preventDefault(); close(); return true; } },
    },
  });

  useEffect(() => {
    const el = page.current;
    if (!el) return;
    el.scrollTo(0, 0);
    const target = open && heading && findHeading(el, heading);
    if (!target) return;
    for (let d = target.closest('details'); d; d = d.parentElement?.closest('details') ?? null) d.open = true;
    el.scrollTop = target.getBoundingClientRect().top - el.getBoundingClientRect().top - (restoreOffset ?? 12);
    if ((previous || restoreOffset !== null) && target instanceof HTMLElement) target.focus({ preventScroll: true });
  }, [section, open, heading, previous, restoreOffset]);

  // In a narrow window the chapters are one sideways row: keep the open chapter's tab in view (it can start off-screen when
  // How to Play opens at a later chapter, or a link inside a chapter jumps to another).
  const nav = useRef<HTMLElement>(null);
  useEffect(() => {
    const row = nav.current, tab = row?.querySelector<HTMLElement>('[aria-current="page"]');
    if (!row || !tab || row.scrollWidth <= row.clientWidth) return;
    const left = tab.getBoundingClientRect().left - row.getBoundingClientRect().left + row.scrollLeft;
    row.scrollLeft = Math.max(0, left - (row.clientWidth - tab.offsetWidth) / 2);
  }, [section, open]);

  const chapter = GUIDE_SECTIONS.find((s) => s.id === section)!;
  return (
    <dialog
      {...dialogProps}
      className="guide"
      style={{ '--guide-art': `url("${guideArt}")` } as CSSProperties}
      aria-labelledby="guide-title"
      data-testid="guide"
      data-dismissible="guide"
    >
      <header className="guide-head">
        <div>
          <div className="guide-imprint"><Wordmark height={18} /></div>
          <h1 id="guide-title">How to Play</h1>
        </div>
        {previous && <button className="btn quiet guide-back" onClick={back}>Back</button>}
        <button ref={closeButton} className="btn quiet guide-close" onClick={close} aria-label="Close How to Play">
          Close {!touch && <kbd>Esc</kbd>}
        </button>
      </header>
      <div className="guide-body">
        <nav ref={nav} className="guide-nav" aria-label="How to Play chapters">
          <div className="guide-label">Contents</div>
          {GUIDE_SECTIONS.map((s, i) => (
            <button key={s.id} aria-current={section === s.id ? 'page' : undefined} onClick={() => show(s.id)}>
              <span className="guide-chapter-number">0{i + 1}</span>{s.label}
            </button>
          ))}
        </nav>
        <div ref={page} className="guide-page" tabIndex={0} role="region" aria-labelledby="guide-chapter-title">
          <h2 id="guide-chapter-title">{chapter.label}</h2>
          <GuideContent section={section} />
        </div>
      </div>
      {/* Key hints only where there is a keyboard. */}
      {!touch && <footer className="guide-foot"><span><kbd>?</kbd> How to Play &nbsp; <kbd>Esc</kbd> Return</span></footer>}
    </dialog>
  );
}
