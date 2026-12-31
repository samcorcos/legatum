import { useLayoutEffect, useRef, useState } from 'react';
import { closerForecast, placeCard, type Box } from '../map/placeCard';

/** Where a map card sits: its hovered hex (screen px, relative to the map) and what it must not cover. */
export interface CardAnchor {
  x: number;
  y: number;
  r: number;
  avoid: Box[];
  hoverBattle?: boolean;
  /** City name banners: covered before a panel. */
  banners?: Box[];
  /** A tile picker's lit tiles, other than the hovered one: each is covered before the sidebar's soft edge or a banner. */
  picks?: Box[];
  /** The selected unit's tile: never covered while any other place fits. */
  unit?: Box;
  /** The route being previewed: the card prefers the side away from the unit and covers as little of it as it can. */
  route?: { from: { x: number; y: number }; tiles: Box[] };
}

/** Measure the card, then place it beside its hex inside the map (see map/placeCard.ts). When it would cover the selected unit's
 * card, connection banner, missions or turn dock at its own width, it takes the first of the `narrow` widths (px) at which
 * nothing is cut off and less of it is covered (#2539). */
export function usePlacedCard<T extends HTMLElement>(anchor: CardAnchor | undefined, narrow: readonly number[] = []) {
  const ref = useRef<T>(null);
  const [pos, setPos] = useState<{ left: number; top: number; width?: number } | null>(null);
  useLayoutEffect(() => {
    if (!anchor) return;
    const el = ref.current;
    const parent = el?.offsetParent as HTMLElement | null;
    if (!el || !parent) return;
    const parentRect = parent.getBoundingClientRect();
    const boxes = (selector: string) => [...document.querySelectorAll<HTMLElement>(selector)]
      .filter((node) => node.offsetWidth > 0 && node.offsetHeight > 0)
      .map((node) => {
        const r = node.getBoundingClientRect();
        return {
          left: r.left - parentRect.left - 6,
          top: r.top - parentRect.top - 4,
          right: r.right - parentRect.left + 4,
          bottom: r.bottom - parentRect.top + 4,
        };
      });
    // During playback the turn dock and bar share the bottom row. Protect both so clearing one
    // doesn't just move the tile card onto the other (#2535). Battle forecasts also keep the missions and dock clear.
    const playback = boxes('.observer-bar');
    const soft = boxes('.leader-ribbon, .lr-popover');
    const area = { left: 0, top: 56, right: parent.clientWidth, bottom: parent.clientHeight };
    // An open legend, and the minimap it is docked to, are painted above every hover card, so a card under them can't be
    // read (#4738). Settlement advice also slides clear of the minimap alone, and of the turn panel.
    const settlement = el.classList.contains('settlement-card');
    const minimap = boxes(settlement ? '.minimap, .lens-legend' : '.minimap:has(.lens-legend), .lens-legend');
    const avoid = [...anchor.avoid, ...minimap, ...(settlement ? boxes('.hud-bottom-right') : [])];
    // An online game's connection banner holds Rejoin and Leave, the only way on, and someone watching drives the game from
    // the playback bar, so both are kept as clear as the unit's card.
    const controls = [...boxes('.unit-panel, .conn-banner'), ...playback, ...minimap];
    const forecast = el.classList.contains('forecast');
    const missionsAndDock = forecast ? boxes('.ms-side') : [];
    const dock = playback.length ? controls : forecast ? missionsAndDock : soft;
    dock.push(...boxes('.turn-action-dock'));
    const obstacles = { unit: anchor.unit, route: anchor.route, soft, banners: anchor.banners, picks: anchor.picks, controls, missionsAndDock };
    const place = (width?: number) => {
      el.style.width = width ? `${width}px` : '';
      // The narrow shape lets a long Walls name sit above its figures (styles.css); it is measured that way, so it is marked here.
      el.toggleAttribute('data-narrow', !!width);
      const size = { width: el.offsetWidth, height: el.offsetHeight };
      const at = placeCard(anchor, size, area, avoid, obstacles);
      const overlap = (rects: Box[]) => rects.reduce((sum, c) => sum
        + Math.max(0, Math.min(c.right, at.left + size.width) - Math.max(c.left, at.left))
        * Math.max(0, Math.min(c.bottom, at.top + size.height) - Math.max(c.top, at.top)), 0);
      return { at: { ...at, width }, size, over: overlap(controls), sidebar: overlap(missionsAndDock), cut: el.scrollHeight > el.clientHeight + 1 || el.scrollWidth > el.clientWidth + 1 };
    };
    el.removeAttribute('data-split');
    let next = place();
    if (next.over > 0 || next.sidebar > 0) {
      for (const width of narrow) {
        const slim = place(width);
        if (!slim.cut && (slim.over < next.over || (slim.over === next.over && slim.sidebar < next.sidebar))) { next = slim; break; }
      }
      // Measuring leaves the card at the last width tried: put back the one chosen.
      el.style.width = next.at.width ? `${next.at.width}px` : '';
      el.toggleAttribute('data-narrow', !!next.at.width);
    }
    // On a small map the target itself can block the last lane between the two sidebars.
    // Put the result above the fight and the figures below only if both fit in full.
    if (next.sidebar > 0 && anchor.hoverBattle && anchor.unit) {
      const result = el.querySelector<HTMLElement>('.forecast-result');
      const figures = el.querySelector<HTMLElement>('.forecast-figures');
      const right = Math.min(...missionsAndDock.map((b) => b.left));
      const left = Math.max(8, ...controls.map((b) => b.right)) + 4;
      const width = Math.min(next.at.width ?? 368, Math.floor(right - left - 4));
      if (result && figures && width >= 300) {
        el.setAttribute('data-split', '');
        el.style.width = `${width}px`;
        const top = area.top + 8;
        if (top + result.offsetHeight + 4 <= Math.min(anchor.y - anchor.r, anchor.unit.top)
          && area.bottom - 8 - figures.offsetHeight - 4 >= Math.max(anchor.y + anchor.r, anchor.unit.bottom)
          && el.scrollWidth <= el.clientWidth + 1) {
          setPos((p) => p?.left === left && p.top === top && p.width === width ? p : { left, top, width });
          return;
        }
        el.removeAttribute('data-split');
        el.style.width = next.at.width ? `${next.at.width}px` : '';
      }
    }
    if (anchor.hoverBattle) {
      const { left, top } = closerForecast(next.at, anchor, next.size, area, avoid, obstacles);
      next.at = { left, top, width: next.at.width };
    }
    setPos((p) => (p && p.left === next.at.left && p.top === next.at.top && p.width === next.at.width ? p : next.at));
  });
  // No anchor: the card is laid out inline (inside the touch action card).
  if (!anchor) return { ref, style: { position: 'static' as const } };
  return { ref, style: pos ? { left: pos.left, top: pos.top, width: pos.width } : { left: -9999, top: -9999, visibility: 'hidden' as const } };
}
