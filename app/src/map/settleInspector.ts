// The Settle lens's site card on a computer or tablet: beside the inspected hex, clear of the panels above and below
// it. When neither side fits, in a centred slot, or in the tallest clear band when that slot is short or covers the hex.
import { useLayoutEffect, useRef, type MutableRefObject, type RefObject } from 'react';
import type { Hex } from '../types';
import { clearBand, MIN_CARD_BAND } from './clearBand';
import { HEX_SIZE } from './grid';

export interface SettleInspectorPlace {
  /** The inspected tile (the touch card's), and whether its site card is open. */
  hex: Hex | null;
  open: boolean;
  inspectorRef: RefObject<HTMLElement | null>;
  wrapRef: RefObject<HTMLElement | null>;
  /** A tile's centre in the map's CSS px, and the camera's zoom, read when placing. */
  toScreen(h: Hex): { x: number; y: number };
  zoom(): number;
}

/** Places the card while it is open. Returns a ref holding the placing function: call it when the camera moves. */
export function useSettleInspector({ hex, open, inspectorRef, wrapRef, toScreen, zoom }: SettleInspectorPlace): MutableRefObject<(() => void) | null> {
  const placeInspector = useRef<(() => void) | null>(null);
  const live = useRef({ toScreen, zoom });
  live.current = { toScreen, zoom };
  useLayoutEffect(() => {
    const inspector = inspectorRef.current, wrap = wrapRef.current;
    placeInspector.current = null;
    if (!hex || !open || !inspector || !wrap) return;
    // Desktop: beside the inspected hex (over it or its units only as a last resort), in a band clear of the
    // story above and the command dock below. Only when neither side fits (a cramped iPad
    // layout), fall back to the centred slot between the story and the dock, or, when that is too
    // short (a 1000x600 laptop with the advisor card up) or covers the hex, to the tallest clear band.
    const chrome = [...document.querySelectorAll('.topbar, .d-strip')];
    const below = [...document.querySelectorAll('.unit-panel, .up-hints, .seatbar, .d-console, .empire-switch, .minimap, .minimap .lens-legend, .map-lenses')];
    const sides = [...document.querySelectorAll('.game .panel, .game .empire-panel, .game .report, .vp')];
    const shown = (el: Element) => el.getBoundingClientRect().height > 0 && getComputedStyle(el).visibility !== 'hidden' && !el.contains(inspector);
    const advisor = () => document.querySelector('.advisor-card');
    const measure = () => {
      const story = advisor(), above = story ? [...chrome, story] : chrome;
      const area = wrap.getBoundingClientRect(), origin = (inspector.offsetParent ?? wrap).getBoundingClientRect();
      const width = inspector.offsetWidth, r = HEX_SIZE * live.current.zoom(), at = live.current.toScreen(hex);
      const hx = area.left + at.x, hy = area.top + at.y;
      // The seat bar's box is a tall invisible column on the right: only its drawn children block.
      const drawn = [...above, ...below, ...sides].flatMap((el) => el.classList.contains('seatbar') ? [...el.children] : [el]);
      const obstacles = [...new Set(drawn)].filter(shown).map((el) => el.getBoundingClientRect());
      const fit = (left: number) => {
        const right = left + width;
        if (left < area.left + 8 || right > area.right - 8) return null;
        let top = area.top + 8, bottom = area.bottom - 16;
        for (const o of obstacles) {
          if (o.right <= left || o.left >= right) continue;
          if (o.bottom <= hy) top = Math.max(top, o.bottom + 12);
          else if (o.top >= hy) bottom = Math.min(bottom, o.top - 12);
          else return null;
        }
        return bottom - top >= MIN_CARD_BAND ? { left, top, bottom } : null;
      };
      const spot = hy > area.top && hy < area.bottom ? fit(hx + r + 10) ?? fit(hx - r - 10 - width) : null;
      if (spot) {
        const height = Math.min(inspector.scrollHeight, spot.bottom - spot.top);
        const y = Math.max(spot.top, Math.min(spot.bottom - height, hy - height / 2));
        inspector.dataset.beside = 'true';
        inspector.style.setProperty('--settle-inspector-left', `${spot.left - origin.left}px`);
        inspector.style.setProperty('--settle-inspector-top', `${y - origin.top}px`);
        inspector.style.setProperty('--settle-inspector-height', `${spot.bottom - y}px`);
        return;
      }
      const left = area.left + area.width / 2 - width / 2, right = left + width;
      const inColumn = (el: Element) => { const b = el.getBoundingClientRect(); return shown(el) && b.left < right && b.right > left; };
      const top = Math.max(area.top + 8, ...above.filter(inColumn).map((el) => el.getBoundingClientRect().bottom + 12));
      const bottom = Math.min(area.bottom - 16, ...below.filter(inColumn).map((el) => el.getBoundingClientRect().top - 12));
      // The centre slot sits at the foot of its column, so on a tablet it can land on the tile it describes.
      const hexBox = { left: hx - r, right: hx + r, top: hy - r, bottom: hy + r };
      const short = bottom - top < MIN_CARD_BAND;
      const overHex = hexBox.left < right && hexBox.right > left && hexBox.top < bottom && hexBox.bottom > Math.max(top, bottom - inspector.scrollHeight);
      // Nor may it lie over the Empire view's side panel, which can be wider than half of a small window.
      const overPanel = sides.some((el) => el.matches('.empire-panel') && inColumn(el));
      if (short || overHex || overPanel) {
        // The centre column is blocked too (a short laptop window: the advisor card and the Settle
        // legend fill it), or it covers the hex. Use the tallest clear band anywhere on the map, off
        // the hex if one fits; otherwise the centre slot, or, when that is too short to show its
        // button, a band over the hex (its tint stays).
        const band = clearBand(area, width, [...obstacles, hexBox], hx) ?? (short ? clearBand(area, width, obstacles, hx) : null);
        if (band) {
          const height = Math.min(inspector.scrollHeight, band.bottom - band.top);
          const y = Math.max(band.top, Math.min(band.bottom - height, hy - height / 2));
          inspector.dataset.beside = 'true';
          inspector.style.setProperty('--settle-inspector-left', `${band.left - origin.left}px`);
          inspector.style.setProperty('--settle-inspector-top', `${y - origin.top}px`);
          inspector.style.setProperty('--settle-inspector-height', `${band.bottom - y}px`);
          return;
        }
      }
      inspector.dataset.beside = 'false';
      inspector.style.setProperty('--settle-inspector-bottom', `${area.bottom - bottom}px`);
      inspector.style.setProperty('--settle-inspector-height', `${Math.max(0, bottom - top)}px`);
    };
    measure();
    // The camera moves the hex (a recommendation jumps there): the draw loop re-places the card.
    placeInspector.current = measure;
    const resize = new ResizeObserver(measure);
    [wrap, inspector, ...chrome, ...below, ...sides].forEach((el) => resize.observe(el));
    // The advisor card moves by itself (it settles after the map stops) and can come or go: no resize reports that.
    let frame = 0, last = '';
    const follow = () => {
      const b = advisor()?.getBoundingClientRect(), at = b ? `${b.left},${b.top},${b.width},${b.height}` : '';
      if (at !== last) { last = at; measure(); }
      frame = requestAnimationFrame(follow);
    };
    follow();
    return () => { cancelAnimationFrame(frame); resize.disconnect(); placeInspector.current = null; };
  }, [hex?.q, hex?.r, open]); // eslint-disable-line react-hooks/exhaustive-deps
  return placeInspector;
}
