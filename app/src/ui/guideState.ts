import { create } from 'zustand';

export type GuideSection = 'start' | 'turns' | 'cities' | 'combat' | 'victory' | 'factions' | 'history' | 'controls' | 'credits';

export type ReferenceCategory = 'units' | 'technologies' | 'buildings' | 'wonders' | 'resources';

export const GUIDE_SECTIONS: { id: GuideSection; label: string }[] = [
  { id: 'start', label: 'Begin your campaign' },
  { id: 'turns', label: 'Your first turns' },
  { id: 'cities', label: 'Cities & research' },
  { id: 'combat', label: 'Simultaneous combat' },
  { id: 'victory', label: 'The victory race' },
  { id: 'factions', label: 'The peoples' },
  { id: 'history', label: 'Reference' },
  { id: 'controls', label: 'Controls & saves' },
  { id: 'credits', label: 'Credits' },
];

/** Saved position on the Back stack: restores chapter, entry, category, filter and scroll position. */
export interface GuideLocation {
  section: GuideSection;
  heading: string | null;
  category: ReferenceCategory;
  filter: string;
  scrollTop: number | null;
  /** Distance from a heading in prose chapters; survives expanding a disclosure above it. */
  offset: number | null;
}

/** Legacy caller shape for `show('history', title, { heading, offset })`. */
interface LegacyReadingPosition { heading: string; offset: number; scrollTop?: number; section?: GuideSection; category?: ReferenceCategory; filter?: string }

interface GuideState {
  open: boolean;
  section: GuideSection;
  /** The heading, term, bold rule or Reference entry title (`guideName`); null opens the chapter or Reference directory. */
  heading: string | null;
  category: ReferenceCategory;
  filter: string;
  /** Multi-step Back stack pushed by links and search results; cleared by sidebar clicks and closing the Guide. */
  history: GuideLocation[];
  restoreScroll: number | null;
  restoreOffset: number | null;
  /** Incremented only by ⌘K/Ctrl+K outside a game so `?` and How to Play keep focus on Close. */
  searchFocusTick: number;
  show(section?: GuideSection, heading?: string, previous?: LegacyReadingPosition): void;
  visit(next: { section: GuideSection; heading?: string | null; category?: ReferenceCategory; filter?: string }, from?: { scrollTop?: number; offset?: number }): void;
  openSearch(): void;
  setCategory(category: ReferenceCategory, filter?: string): void;
  back(): void;
  close(): void;
}

export const useGuide = create<GuideState>((set) => ({
  open: false,
  section: 'start',
  heading: null,
  category: 'units',
  filter: 'all',
  history: [],
  restoreScroll: null,
  restoreOffset: null,
  searchFocusTick: 0,
  show: (section = 'start', heading, previous) => set((cur) => ({
    open: true,
    section,
    heading: heading ?? null,
    history: previous ? [...cur.history, {
      section: previous.section ?? cur.section,
      heading: previous.heading,
      category: previous.category ?? cur.category,
      filter: previous.filter ?? cur.filter,
      scrollTop: previous.scrollTop ?? null,
      offset: previous.offset,
    }] : [],
    restoreScroll: null,
    restoreOffset: null,
  })),
  visit: (next, from) => set((cur) => ({
    open: true,
    section: next.section,
    heading: next.heading ?? null,
    category: next.category ?? cur.category,
    filter: next.filter ?? (next.category && next.category !== cur.category ? 'all' : cur.filter),
    history: [...cur.history, {
      section: cur.section,
      heading: cur.heading,
      category: cur.category,
      filter: cur.filter,
      scrollTop: from?.scrollTop ?? null,
      offset: from?.offset ?? null,
    }],
    restoreScroll: null,
    restoreOffset: null,
  })),
  openSearch: () => set((cur) => ({
    open: true,
    section: cur.open ? cur.section : 'history',
    heading: cur.open ? cur.heading : null,
    history: cur.open ? cur.history : [],
    restoreScroll: null,
    restoreOffset: null,
    searchFocusTick: cur.searchFocusTick + 1,
  })),
  setCategory: (category, filter) => set((cur) => ({
    section: 'history',
    heading: null,
    category,
    filter: filter ?? (category === cur.category ? cur.filter : 'all'),
    restoreScroll: null,
    restoreOffset: null,
  })),
  back: () => set((cur) => {
    const prev = cur.history.at(-1);
    if (!prev) return {};
    return {
      section: prev.section,
      heading: prev.heading,
      category: prev.category,
      filter: prev.filter,
      history: cur.history.slice(0, -1),
      restoreScroll: prev.scrollTop,
      restoreOffset: prev.offset,
    };
  }),
  close: () => set({ open: false, history: [], restoreScroll: null, restoreOffset: null }),
}));

/** A heading or bold term as a name: "Bombardment." is "Bombardment". */
export const guideName = (text: string): string => text.replace(/\s+/g, ' ').trim().replace(/[.:,]$/, '');

export const openGuide = () => useGuide.getState().show();

/** A question mark typed into a name, seed, or other editable field is still text. */
export function isGuideShortcut(e: KeyboardEvent): boolean {
  const target = e.target as HTMLElement | null;
  return e.key === '?' && !e.repeat && !e.ctrlKey && !e.metaKey && !e.altKey &&
    !target?.closest?.('input, textarea, select, [contenteditable]:not([contenteditable="false"])');
}

/** ⌘K / Ctrl+K outside a game opens How to Play focused on search, unless another modal or text field owns it. */
export function isGuideSearchShortcut(e: KeyboardEvent): boolean {
  if (e.defaultPrevented || e.isComposing || e.repeat || e.altKey || e.shiftKey || !(e.metaKey || e.ctrlKey) || e.key.toLowerCase() !== 'k') return false;
  const doc = (e.target as HTMLElement | null)?.ownerDocument ?? document;
  if (doc.querySelector('dialog[open]:not(.guide), [role="alertdialog"]')) return false;
  const target = e.target as HTMLElement | null;
  if (target?.closest?.('input, textarea, select, [contenteditable]:not([contenteditable="false"])') && !target.closest('[data-guide-search]')) return false;
  return true;
}
