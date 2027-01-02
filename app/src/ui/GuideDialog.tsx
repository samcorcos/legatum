import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type KeyboardEvent as ReactKeyboardEvent } from 'react';
import { FactionSeal, Wordmark } from '../brand/ornaments';
import { useMissionTree } from '../missions/catalog';
import { Icon } from './bits';
import { GUIDE_SECTIONS, GuideContent } from './GuideContent';
import { useGuideContext } from './guideContext';
import { guideBlocks } from './guideExport';
import { GuideReference } from './GuideReference';
import { buildGuideSearchIndex, searchGuide, type GuideSearchItem } from './guideSearch';
import { capturePagePosition, guideName, isGuideShortcut, useGuide, type GuideSection } from './guideState';
import { useCoarsePointer } from './useCoarsePointer';
import { isDialogTabStopVisible, useModalDialog } from './useModalDialog';
import './Guide.css';
import guideArt from '../assets/art/title-keyart-c-road-at-dawn-1600.jpg';

const IS_MAC = typeof navigator !== 'undefined' && /Mac|iPhone|iPad|iPod/i.test(navigator.platform || navigator.userAgent);

/** Long rules chapters that show an "On this page" jump bar above the prose (kept outside GuideContent / phone.json). */
const JUMP_SECTIONS = new Set<GuideSection>(['turns', 'cities', 'combat', 'victory']);

interface JumpTarget {
  heading: string;
  label: string;
}

const shortJumpLabel = (heading: string): string =>
  heading.replace(/\s*·\s*[+-]?\d+\s*VP.*$/, '').replace(/:\s+.*$/, '');

/** Where the command bar's row for this name points (`guideIndex.tsx`). Real headings win over bold paragraph leads of the same name (e.g. "World wonders"). */
export const findHeading = (page: Element, name: string): Element | undefined => {
  const match = (selector: string) =>
    [...page.querySelectorAll(selector)].find((el) => guideName(guideBlocks(el).map((b) => b.t).join(' ').replace(/\\(.)/g, '$1')) === name);
  return match('h3, h4, h5') ?? match('summary, dt, b, strong');
};

export function GuideDialog() {
  const { open, section, heading, category, filter, show, visit, close, history, back, restoreScroll, restoreOffset, restoreDetails, searchFocusTick } = useGuide();
  const ctx = useGuideContext();
  const page = useRef<HTMLDivElement>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  const searchInput = useRef<HTMLInputElement>(null);
  const touch = useCoarsePointer();

  const [query, setQuery] = useState('');
  const [selected, setSelected] = useState(0);
  const [resultsOpen, setResultsOpen] = useState(false);
  const [searchIndex, setSearchIndex] = useState<GuideSearchItem[]>([]);
  const [jumps, setJumps] = useState<{ section: GuideSection | null; items: JumpTarget[] }>({ section: null, items: [] });
  const hasMissions = !!useMissionTree(open && section === 'victory' ? 'Rome' : undefined)?.missions.length;
  const listId = useId();

  // Reset search query when the dialog closes.
  useEffect(() => {
    if (!open) {
      setQuery('');
      setSelected(0);
      setResultsOpen(false);
    }
  }, [open]);

  // Focus search ONLY when triggered via ⌘K / Ctrl+K outside a game (not on `?` or the How to Play button).
  useEffect(() => {
    if (!open || searchFocusTick === 0) return;
    requestAnimationFrame(() => {
      searchInput.current?.focus({ preventScroll: true });
      searchInput.current?.select();
    });
  }, [open, searchFocusTick]);

  const navigateRef = useRef((target: { section: typeof section; heading: string | null }) => {
    void target;
  });
  navigateRef.current = (target: { section: typeof section; heading: string | null }) => {
    visit(target, capturePagePosition(page.current));
    setQuery('');
    setSelected(0);
    setResultsOpen(false);
    page.current?.focus({ preventScroll: true });
  };

  // Build the search index in a fresh macrotask outside React's render, commit and event stacks so `guideTopics()` flushes cleanly.
  // Include the full `ctx.known` list so researched technologies refresh live ruleTopics() figures while the dialog stays mounted.
  const indexKey = `${ctx.inGame}|${ctx.faction ?? ''}|${ctx.industry}|${ctx.ruleSwitches?.peoples_test ? 1 : 0}|${ctx.known.join(',')}`;
  const [builtKey, setBuiltKey] = useState('');

  useEffect(() => {
    if (!open || builtKey === indexKey) return;
    let cancelled = false;
    const timer = window.setTimeout(() => {
      if (cancelled) return;
      setSearchIndex(buildGuideSearchIndex(ctx, (target) => navigateRef.current(target)));
      setBuiltKey(indexKey);
    }, 0);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [open, indexKey, builtKey]);

  const results = useMemo(() => (builtKey === indexKey ? searchGuide(searchIndex, query).slice(0, 12) : []), [searchIndex, query, builtKey, indexKey]);
  const activeIndex = results.length ? Math.min(selected, results.length - 1) : 0;
  const searchActive = query.trim().length > 0;

  const { dialogProps } = useModalDialog({
    open, onClose: close, initialFocus: closeButton,
    trapKeys: {
      tabFilter: (el) => isDialogTabStopVisible(el) && el.getClientRects().length > 0,
      onKeyDown: (e) => {
        if (isGuideShortcut(e.nativeEvent)) { e.preventDefault(); close(); return true; }
        // First Escape clears the search query; second Escape closes the Guide.
        if (e.key === 'Escape' && searchActive) {
          e.preventDefault();
          setQuery('');
          setSelected(0);
          setResultsOpen(false);
          return true;
        }
      },
    },
  });

  // Collect rendered h3 headings for the "On this page" jump bar on long rules chapters.
  useLayoutEffect(() => {
    const el = page.current;
    if (!open || !el || !JUMP_SECTIONS.has(section)) {
      setJumps((cur) => (cur.section === null && cur.items.length === 0 ? cur : { section: null, items: [] }));
      return;
    }
    const items: JumpTarget[] = [];
    for (const h3 of el.querySelectorAll('h3')) {
      const heading = guideName(guideBlocks(h3).map((b) => b.t).join(' ').replace(/\\(.)/g, '$1'));
      if (heading) items.push({ heading, label: shortJumpLabel(heading) });
    }
    setJumps((cur) => {
      if (cur.section === section && cur.items.length === items.length && cur.items.every((item, i) => item.heading === items[i]?.heading)) {
        return cur;
      }
      return { section, items };
    });
  }, [open, section, ctx.industry, ctx.ruleSwitches?.peoples_test, hasMissions]);

  useLayoutEffect(() => {
    const el = page.current;
    if (!el || !open) return;
    // Wait one synchronous layout commit when switching onto a jump-bar chapter so scroll offsets include the bar height.
    if (JUMP_SECTIONS.has(section) && jumps.section !== section) return;
    const keepFocusInDialog = () => {
      const dialog = el.closest('dialog');
      if (dialog && !dialog.contains(document.activeElement)) el.focus({ preventScroll: true });
    };
    if (restoreDetails !== null) {
      el.querySelectorAll('details').forEach((d, i) => {
        d.open = restoreDetails.includes(i);
      });
    }
    if (restoreScroll !== null) {
      el.scrollTop = restoreScroll;
      if (heading && section !== 'history') {
        const target = findHeading(el, heading);
        if (target instanceof HTMLElement) {
          if (target.tabIndex < 0) target.tabIndex = -1;
          target.focus({ preventScroll: true });
        }
      }
      keepFocusInDialog();
      return;
    }
    el.scrollTo(0, 0);
    // A Reference entry is its own page, so it always opens at the top (Hero, Stats, Links, History).
    if (section === 'history') {
      keepFocusInDialog();
      return;
    }
    const target = heading && findHeading(el, heading);
    if (!target) {
      keepFocusInDialog();
      return;
    }
    for (let d = target.closest('details'); d; d = d.parentElement?.closest('details') ?? null) d.open = true;
    el.scrollTop = target.getBoundingClientRect().top - el.getBoundingClientRect().top - (restoreOffset ?? 12);
    if ((history.length > 0 || restoreOffset !== null) && target instanceof HTMLElement) {
      if (target.tabIndex < 0) target.tabIndex = -1;
      target.focus({ preventScroll: true });
    }
    keepFocusInDialog();
  }, [section, open, heading, category, filter, history.length, restoreScroll, restoreOffset, restoreDetails, jumps.section]);

  // In a narrow window the chapters are one sideways row: keep the open chapter's tab in view.
  const nav = useRef<HTMLElement>(null);
  useEffect(() => {
    const row = nav.current, tab = row?.querySelector<HTMLElement>('[aria-current="page"]');
    if (!row || !tab || row.scrollWidth <= row.clientWidth) return;
    const left = tab.getBoundingClientRect().left - row.getBoundingClientRect().left + row.scrollLeft;
    row.scrollLeft = Math.max(0, left - (row.clientWidth - tab.offsetWidth) / 2);
  }, [section, open]);

  const handleSearchKeyDown = (e: ReactKeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'ArrowDown' && results.length) {
      e.preventDefault();
      setResultsOpen(true);
      setSelected((i) => (i + 1) % results.length);
    } else if (e.key === 'ArrowUp' && results.length) {
      e.preventDefault();
      setResultsOpen(true);
      setSelected((i) => (i - 1 + results.length) % results.length);
    } else if (e.key === 'Enter' && results.length) {
      e.preventDefault();
      results[activeIndex]?.go();
    } else if (e.key === 'Escape' && searchActive) {
      e.preventDefault();
      e.stopPropagation();
      setQuery('');
      setSelected(0);
      setResultsOpen(false);
    }
  };

  const renderThumb = (item: GuideSearchItem) => {
    if (item.art?.faction) return <FactionSeal faction={item.art.faction} size={22} />;
    if (item.art?.icon) return <Icon name={item.art.icon} size={20} />;
    if (item.art?.img) return <img className="guide-search-thumb" src={item.art.img} alt="" width={24} height={24} />;
    return null;
  };

  const chapter = GUIDE_SECTIONS.find((s) => s.id === section)!;
  const isReferenceEntry = section === 'history' && !!heading;

  return (
    <dialog
      {...dialogProps}
      className="guide"
      style={{ '--guide-art': `url("${guideArt}")` } as CSSProperties}
      aria-labelledby="guide-title"
      data-testid="guide"
      data-dismissible="guide"
      data-guide-search-active={searchActive ? '' : undefined}
    >
      <header className="guide-head">
        <div className="guide-title-block">
          <div className="guide-imprint"><Wordmark height={16} /></div>
          <h1 id="guide-title">How to Play</h1>
        </div>
        <div className="guide-search-wrap" onBlur={(e) => { if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setResultsOpen(false); }}>
          <div className="guide-search-box">
            <input
              ref={searchInput}
              type="search"
              data-guide-search=""
              role="combobox"
              aria-label="Search How to Play"
              aria-expanded={resultsOpen && searchActive}
              aria-controls={listId}
              aria-activedescendant={resultsOpen && results[activeIndex] ? `${listId}-${activeIndex}` : undefined}
              placeholder="Search units, technologies, buildings, rules…"
              value={query}
              onFocus={() => { if (query.trim()) setResultsOpen(true); }}
              onChange={(e) => { setQuery(e.target.value); setSelected(0); setResultsOpen(true); }}
              onKeyDown={handleSearchKeyDown}
            />
            {searchActive ? (
              <button
                type="button"
                className="guide-search-clear"
                aria-label="Clear search"
                onClick={() => { setQuery(''); setSelected(0); setResultsOpen(false); searchInput.current?.focus(); }}
              >
                ×
              </button>
            ) : !touch && !ctx.inGame ? (
              <kbd className="guide-search-kbd">{IS_MAC ? '⌘K' : 'Ctrl+K'}</kbd>
            ) : null}
          </div>
          {resultsOpen && searchActive && builtKey === indexKey && (
            <div id={listId} role="listbox" aria-label="Search results" className="guide-search-results">
              {results.length === 0 ? (
                <div className="guide-search-empty">No matches for “{query.trim()}”.</div>
              ) : (
                results.map((item, i) => (
                  <button
                    key={`${item.label}-${item.detail}-${i}`}
                    id={`${listId}-${i}`}
                    type="button"
                    role="option"
                    aria-selected={i === activeIndex}
                    className="guide-search-option"
                    onMouseMove={() => { if (selected !== i) setSelected(i); }}
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={() => item.go()}
                  >
                    <span className="guide-search-art">{renderThumb(item)}</span>
                    <span className="guide-search-copy">
                      <span className="guide-search-row-top">
                        <span className="guide-search-label">{item.label}</span>
                        <span className="guide-search-detail">{item.detail}</span>
                      </span>
                      {item.text?.[0] && <span className="guide-search-snippet">{item.text[0]}</span>}
                    </span>
                  </button>
                ))
              )}
            </div>
          )}
        </div>
        <div className="guide-head-actions">
          {history.length > 0 && <button className="btn quiet guide-back" onClick={back}>Back</button>}
          <button ref={closeButton} className="btn quiet guide-close" onClick={close} aria-label="Close How to Play">
            Close {!touch && <kbd>Esc</kbd>}
          </button>
        </div>
      </header>
      <div className="guide-body">
        <nav ref={nav} className="guide-nav" aria-label="How to Play chapters">
          <div className="guide-label">Contents</div>
          {GUIDE_SECTIONS.map((s, i) => (
            <button key={s.id} aria-current={section === s.id ? 'page' : undefined} onClick={() => { setQuery(''); setResultsOpen(false); show(s.id); }}>
              <span className="guide-chapter-number">0{i + 1}</span>{s.label}
            </button>
          ))}
        </nav>
        <div ref={page} className="guide-page" tabIndex={0} role="region" aria-labelledby={isReferenceEntry ? undefined : 'guide-chapter-title'} aria-label={isReferenceEntry ? chapter.label : undefined}>
          {section === 'history' ? (
            <>
              {!isReferenceEntry && <h2 id="guide-chapter-title">{chapter.label}</h2>}
              <GuideReference pageRef={page} />
            </>
          ) : (
            <>
              <h2 id="guide-chapter-title">{chapter.label}</h2>
              {jumps.section === section && jumps.items.length >= 3 && (
                <nav className="guide-jumps" aria-label="On this page" data-testid="guide-jumps">
                  <span className="guide-jumps-label">On this page</span>
                  {jumps.items.map((jump) => (
                    <button
                      key={jump.heading}
                      type="button"
                      className="guide-jump"
                      onClick={() => visit({ section, heading: jump.heading }, capturePagePosition(page.current))}
                    >
                      {jump.label}
                    </button>
                  ))}
                </nav>
              )}
              <GuideContent section={section} />
            </>
          )}
        </div>
      </div>
      {/* Key hints only where there is a keyboard. */}
      {!touch && (
        <footer className="guide-foot">
          <span>
            <kbd>?</kbd> How to Play &nbsp; {!ctx.inGame && <><kbd>{IS_MAC ? '⌘K' : 'Ctrl+K'}</kbd> Search &nbsp; </>}<kbd>Esc</kbd> Return
          </span>
        </footer>
      )}
    </dialog>
  );
}
