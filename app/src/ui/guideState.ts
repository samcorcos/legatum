import { create } from 'zustand';

export type GuideSection = 'start' | 'turns' | 'cities' | 'combat' | 'victory' | 'factions' | 'history' | 'controls' | 'credits';

export const GUIDE_SECTIONS: { id: GuideSection; label: string }[] = [
  { id: 'start', label: 'Begin your campaign' },
  { id: 'turns', label: 'Your first turns' },
  { id: 'cities', label: 'Cities & research' },
  { id: 'combat', label: 'Simultaneous combat' },
  { id: 'victory', label: 'The victory race' },
  { id: 'factions', label: 'The peoples' },
  { id: 'history', label: 'History' },
  { id: 'controls', label: 'Controls & saves' },
  { id: 'credits', label: 'Credits' },
];

/** Distance from the article heading survives expanding a different article above it. */
interface ReadingPosition { heading: string; offset: number }

interface GuideState {
  open: boolean;
  section: GuideSection;
  /** The heading, term or bold rule in the chapter to open at (`guideName`); null opens at its top. */
  heading: string | null;
  previous: ReadingPosition | null;
  restoreOffset: number | null;
  show(section?: GuideSection, heading?: string, previous?: ReadingPosition): void;
  back(): void;
  close(): void;
}

export const useGuide = create<GuideState>((set) => ({
  open: false,
  section: 'start',
  heading: null,
  previous: null,
  restoreOffset: null,
  show: (section = 'start', heading, previous) => set({
    open: true, section, heading: heading ?? null, previous: previous ?? null, restoreOffset: null,
  }),
  back: () => set(({ previous }) => previous
    ? { heading: previous.heading, restoreOffset: previous.offset, previous: null }
    : {}),
  close: () => set({ open: false, previous: null, restoreOffset: null }),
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
