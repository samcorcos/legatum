// Where the advisor stands and where his words go (#4350), from the panels on the screen.
import { useEffect, useState } from 'react';

export interface Box { left: number; top: number; width: number; height: number }
/** `rest`: small, nothing to say. `speak`: large, a bubble beside him. `talk`: a conversation beside him. `audience`: forward, for a big moment. */
export type Stage = 'rest' | 'speak' | 'talk' | 'audience';
/** `overMap`: his words stand over the small map. */
export interface StageLayout { figure: Box | null; panel: { left: number; width: number; bottom: number; maxHeight: number }; overMap?: boolean }
interface Screen {
  /** Up to the Empire view's panel while it is open. */
  width: number; height: number;
  /** This Turn, the desktop frame's turn block, or the two map buttons beside the Empire view's panel: he stands on its top edge. */
  dock: DOMRect;
  /** Top of the desktop frame's console, or of the two map buttons on the close map, else the window's foot. */
  foot: number;
  /** Panels that may stand above the dock. */
  above: DOMRect[];
  /** Right edge of an open unit or city panel, else 0. */
  open: number;
  /** Right edge of the minimap, else 0. */
  map: number;
}

const MARGIN = 10, TOP = 64;
/** The Empire view's side panel while it is open. */
const EMPIRE = '.empire-panel:not([aria-hidden="true"])';
/** Panels down the right side: he stands below them, or not at all beside one that reaches the dock. */
const ABOVE = '.game .leader-ribbon, .game .lr-popover, .game .sidebar-scroll > *, .game .ms-side, .game .city-list, .game .d-rail, .game .report, .game .moment-lane > *';
/** What takes up room: a line only for screen readers is one pixel. */
const boxes = (selector: string) => [...document.querySelectorAll(selector)].map((el) => el.getBoundingClientRect()).filter((r) => r.width > 1 && r.height > 1);

export const pinnedCards = () => boxes('.game .map-touch-card');
/** Without the Settle map's site card, which finds a place clear of his words by itself. */
export const tappedCards = () => boxes('.game .map-touch-card:not([data-settlement="true"])');

/** Whether the card covers any of `rects`. */
export function cardCovers(rects: DOMRect[], card: Box): boolean {
  return rects.some((r) => card.left < r.right && card.left + card.width > r.left && card.top < r.bottom && card.top + card.height > r.top);
}

export function readScreen(): Screen | null {
  // The full-screen workspace covers the map, leaving no free map for the standing figure (`Advisor.tsx` uses `.in-dialog` there).
  if (boxes(`.game ${EMPIRE}[data-workspace]`).length) return null;
  // The Empire map's Overview column reaches the top, so he stands beside it, on the two map buttons. The map ends where it starts.
  const panel = boxes(`.game ${EMPIRE}`)[0], parts = boxes(panel ? '.game .empire-switch' : '.game .hud-bottom-right, .game .d-turnbox');
  if (!parts.length) return null;
  const width = panel?.left ?? innerWidth;
  const left = Math.min(...parts.map((r) => r.left)), top = Math.min(...parts.map((r) => r.top)), right = Math.min(width - MARGIN, Math.max(...parts.map((r) => r.right)));
  // The small map is hidden there, and keeps its box.
  return { width, height: innerHeight, dock: new DOMRect(left, top, right - left, innerHeight - top),
    // Over the close map his words stay above the two map buttons.
    foot: boxes(panel ? '.game .d-console' : '.game .d-console, .game .empire-switch')[0]?.top ?? innerHeight, above: boxes(ABOVE), open: Math.max(0, ...boxes('.game .left-dock > *').map((r) => r.right)), map: panel ? 0 : Math.max(0, ...boxes('.game .minimap').map((r) => r.right)) };
}

/** `tucked`: smaller still while he waits, once the player asked for only important tips. */
export function stageLayout(stage: Stage, s: Screen, tucked = false): StageLayout {
  // From the laptop's 600 px window to a tall one.
  const k = Math.min(1, Math.max(0, (s.height - 600) / 300)), grow = (from: number, to: number) => Math.round(from + (to - from) * k);
  const bottom = s.foot === s.height ? s.height - 12 : s.foot - 8;
  if (stage === 'audience') {
    // Beside the minimap where there is room, else over it.
    const maxHeight = Math.min(grow(330, 420), bottom - TOP);
    // Short of the panels down the right side that reach as low as his words may.
    const to = Math.min(s.dock.left, ...s.above.filter((r) => r.left > s.width / 2 && r.bottom > bottom - maxHeight).map((r) => r.left)) - 14;
    const from = to - (s.map + 12) >= 620 ? s.map + 12 : 16, width = Math.min(860, to - from);
    const left = Math.round(Math.max(from, from + (to - from - width) / 2));
    const w = Math.min(grow(212, 260), Math.round(width * 0.36));
    const height = Math.min(Math.round(w * 1.48), bottom - TOP);
    return { figure: { left: left + 10, top: bottom - height, width: w, height }, panel: { left, width, bottom, maxHeight }, overMap: left < s.map };
  }
  /** Standing on the dock with his left side at `left`: as tall as the panels above allow. */
  const stand = (left: number, width: number, wanted: number, least: number): Box | null => {
    const over = s.above.filter((r) => r.left < left + width && r.right > left && r.top < s.dock.top);
    const room = s.dock.top - Math.max(TOP - 8, ...over.map((r) => r.bottom)) - 6;
    const height = Math.min(wanted, room);
    return left < 0 || height < least ? null : { left, top: s.dock.top - height, width, height };
  };
  const small = tucked ? grow(74, 88) : grow(116, 140), large = grow(206, 300), tall = grow(222, 440);
  const figure = stage === 'talk' ? stand(Math.min(s.dock.left - 22, s.width - MARGIN - large), large, tall, 150) ?? stand(s.dock.left - 22, small, small, small)
    : stage === 'speak' ? stand(s.dock.right - large, large, tall, 150)
    : stand(s.dock.right - small, small, small, small);
  // Beside an open unit or city panel where there is room, else over it.
  const wide = grow(326, 380), free = Math.min(s.dock.left - 40, (figure?.left ?? Infinity) - 18);
  // Below the panels down the right side where that leaves enough height, else left of them where it still fits.
  const clear = Math.min(free, ...s.above.filter((r) => r.left < free && r.right > free - wide).map((r) => r.left - 8));
  const below = (right: number, width = wide) => Math.max(TOP, ...s.above.filter((r) => r.left < right && r.right > right - width && r.bottom < bottom - 200).map((r) => r.bottom + 8));
  const right = bottom - below(free) < 480 && clear - Math.max(s.open + 2, 12) >= 270 ? clear : free, beside = right - s.open - 2;
  const width = Math.min(right - 12, beside >= 270 ? Math.min(wide, beside) : wide);
  return { figure, panel: { left: right - width, width, bottom, maxHeight: bottom - below(right, width) } };
}

const same = (a: StageLayout | null, b: StageLayout | null) => JSON.stringify(a) === JSON.stringify(b);
/** Follows the panels: they open, close and grow without telling anyone. */
export function useStage(stage: Stage, tucked = false): StageLayout | null {
  const [layout, setLayout] = useState<StageLayout | null>(null);
  useEffect(() => {
    const place = () => {
      const screen = readScreen();
      const next = screen && stageLayout(stage, screen, tucked);
      // A pinned card follows the bubble. Only the figure can yield to it, or the two panels could chase each other.
      if (screen && next?.figure && (stage === 'speak' || stage === 'rest')) {
        const cards = pinnedCards();
        if (cards.length && (stage === 'rest' || cardCovers(cards, next.figure))) {
          screen.above.push(...cards);
          next.figure = stageLayout('rest', screen, tucked).figure;
        }
      }
      setLayout((was) => same(was, next) ? was : next);
    };
    place();
    const timer = window.setInterval(place, 150);
    addEventListener('resize', place);
    return () => { clearInterval(timer); removeEventListener('resize', place); };
  }, [stage, tucked]);
  return layout;
}

/** Places for a bubble of this size beside him, best first: low and close, then higher, then a little further off. */
export function* bubbleSpots(figure: Box, dock: DOMRect, foot: number, width: number, height: number): Generator<DOMRect> {
  const low = foot - (foot === innerHeight ? 12 : 8) - height;
  for (const away of [0, 40, 80, 120]) for (let top = low; top >= TOP; top -= 12) {
    const right = (top + height > dock.top - 8 ? Math.min(dock.left, figure.left) - 14 : figure.left - 14) - away;
    // Level with him or below, never up beside the panels over his head.
    if (right - width >= 12 && top + height > figure.top + 40) yield new DOMRect(right - width, top, width, height);
  }
}
