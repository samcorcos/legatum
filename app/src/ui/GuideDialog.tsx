import { useEffect, useRef, type CSSProperties } from 'react';
import { Wordmark } from '../brand/ornaments';
import { GUIDE_SECTIONS, GuideContent } from './GuideContent';
import { isGuideShortcut, useGuide } from './guideState';
import { closeTips } from './Tip';
import { useCoarsePointer } from './useCoarsePointer';
import './Guide.css';
import guideArt from '../assets/art/title-keyart-c-road-at-dawn-1600.jpg';

export function GuideDialog() {
  const { open, section, show, close } = useGuide();
  const dialog = useRef<HTMLDialogElement>(null);
  const page = useRef<HTMLDivElement>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  const touch = useCoarsePointer();

  useEffect(() => {
    const el = dialog.current;
    if (!el) return;
    if (open && !el.open) {
      closeTips();
      el.showModal();
      closeButton.current?.focus();
    } else if (!open && el.open) el.close();
  }, [open]);

  useEffect(() => {
    page.current?.scrollTo(0, 0);
  }, [section, open]);

  // On a phone the chapters are one sideways row: keep the open chapter's tab in view (it can start off-screen when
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
      ref={dialog}
      className="guide"
      style={{ '--guide-art': `url("${guideArt}")` } as CSSProperties}
      aria-labelledby="guide-title"
      data-testid="guide"
      data-dismissible="guide"
      onCancel={(e) => { e.preventDefault(); close(); }}
      onClose={close}
      onKeyDown={(e) => {
        // Native dialog makes the background inert; keep window-level game shortcuts inert too.
        // Keep native scrolling and button activation; loop Tab within the guide.
        e.stopPropagation();
        if (e.key === 'Tab') {
          const stops = [...e.currentTarget.querySelectorAll<HTMLElement>('button:not(:disabled), [tabindex="0"], a[href], summary')]
            .filter(el => el.getClientRects().length > 0);
          const first = stops[0];
          const last = stops[stops.length - 1];
          if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last?.focus(); }
          else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first?.focus(); }
        }
        if (e.key === 'Escape' || isGuideShortcut(e.nativeEvent)) {
          e.preventDefault();
          close();
        }
      }}
    >
      <header className="guide-head">
        <div>
          <div className="guide-imprint"><Wordmark height={18} /></div>
          <h1 id="guide-title">How to Play</h1>
        </div>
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
      {/* Key hints only where there is a keyboard (playtest-6: the phone showed "? Guide · Esc Return"). */}
      {!touch && <footer className="guide-foot"><span><kbd>?</kbd> How to Play &nbsp; <kbd>Esc</kbd> Return</span></footer>}
    </dialog>
  );
}
