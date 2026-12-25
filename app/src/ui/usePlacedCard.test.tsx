// @vitest-environment happy-dom
// The Settle hover at 1000x600, laid out as measured in a real turn-30 game: legend and minimap on the left, two city
// banners, a wide leader ribbon and the turn dock. The minimap paints above the hover, so the card must stay off it.
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, expect, it, vi } from 'vitest';
import type { Box } from '../map/placeCard';
import { usePlacedCard } from './usePlacedCard';

afterEach(() => { document.body.innerHTML = ''; vi.unstubAllGlobals(); vi.restoreAllMocks(); delete (HTMLElement.prototype as { offsetParent?: unknown }).offsetParent; });

const box = (left: number, top: number, right: number, bottom: number): Box => ({ left, top, right, bottom });
const LAYOUT: Record<string, Box> = {
  map: box(0, 0, 1000, 600), minimap: box(16, 421, 247, 584), 'lens-legend': box(16, 232, 352, 416),
  'leader-ribbon': box(602, 62, 984, 126), 'hud-bottom-right': box(704, 340, 984, 590), 'turn-action-dock': box(736, 484, 984, 590),
};
const CARD = { width: 390, height: 157 };
const ANCHOR = {
  x: 324, y: 101, r: 32,
  avoid: [LAYOUT.minimap, box(22, 426, 209, 452), box(0, 0, 1000, 52), box(602, 62, 984, 590), box(602, 62, 984, 160)],
  banners: [box(477, 219, 619, 271), box(442, -104, 599, -69), box(673, 279, 816, 321)],
};

function Card() {
  const { ref, style } = usePlacedCard<HTMLDivElement>(ANCHOR);
  return <div ref={ref} className="settlement-card" style={style} />;
}

it('keeps the Settle hover off the minimap and its legend', () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const boxOf = (el: Element) => Object.entries(LAYOUT).find(([name]) => el.classList.contains(name))?.[1];
  const size = (el: Element) => { const b = boxOf(el); return b ? { width: b.right - b.left, height: b.bottom - b.top } : CARD; };
  const proto = HTMLElement.prototype;
  vi.spyOn(proto, 'offsetWidth', 'get').mockImplementation(function (this: HTMLElement) { return size(this).width; });
  vi.spyOn(proto, 'offsetHeight', 'get').mockImplementation(function (this: HTMLElement) { return size(this).height; });
  vi.spyOn(proto, 'clientWidth', 'get').mockImplementation(function (this: HTMLElement) { return size(this).width; });
  vi.spyOn(proto, 'clientHeight', 'get').mockImplementation(function (this: HTMLElement) { return size(this).height; });
  vi.spyOn(proto, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) { return { ...(boxOf(this) ?? box(0, 0, 0, 0)) } as DOMRect; });
  const map = document.body.appendChild(document.createElement('div'));
  map.className = 'map';
  map.innerHTML = '<div class="minimap"><div class="lens-legend"></div></div><div class="leader-ribbon"></div><div class="hud-bottom-right"><div class="turn-action-dock"></div></div><div class="root"></div>';
  Object.defineProperty(proto, 'offsetParent', { configurable: true, get: () => map }); // happy-dom has none
  const root = createRoot(map.querySelector('.root')!);
  act(() => root.render(<Card />));
  const card = map.querySelector<HTMLElement>('.settlement-card')!;
  const at = box(parseFloat(card.style.left), parseFloat(card.style.top), parseFloat(card.style.left) + CARD.width, parseFloat(card.style.top) + CARD.height);
  for (const name of ['minimap', 'lens-legend']) {
    const b = LAYOUT[name];
    expect(at.right <= b.left || at.left >= b.right || at.bottom <= b.top || at.top >= b.bottom, `${name} at ${JSON.stringify(at)}`).toBe(true);
  }
  act(() => root.unmount());
});
