// @vitest-environment happy-dom
import { act, cleanup, render } from '@testing-library/react';
import { useRef } from 'react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { useSettleInspector } from './settleInspector';

const rect = (x: number, y: number, w: number, h: number) => new DOMRect(x, y, w, h);
/** Where each element stands, by class: happy-dom has no layout. */
let boxes: Record<string, DOMRect>;
/** Where the tile is. */
let tile: { x: number; y: number };
let frames: FrameRequestCallback[];
const nextFrame = () => act(() => { const due = frames; frames = []; due.forEach((f) => f(0)); });

function Map() {
  const wrapRef = useRef<HTMLDivElement>(null), inspectorRef = useRef<HTMLElement>(null);
  useSettleInspector({ hex: { q: 0, r: 0 }, open: true, inspectorRef, wrapRef, toScreen: () => tile, zoom: () => 1 });
  return <div className="wrap" ref={wrapRef}><section className="card" ref={inspectorRef} /></div>;
}
const card = () => {
  const s = document.querySelector<HTMLElement>('.card')!.style;
  const left = parseFloat(s.getPropertyValue('--settle-inspector-left')), top = parseFloat(s.getPropertyValue('--settle-inspector-top'));
  return rect(left, top, 300, 240);
};
const overlap = (a: DOMRect, b: DOMRect) => a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;

beforeEach(() => {
  frames = [];
  tile = { x: 600, y: 450 };
  boxes = { wrap: rect(0, 0, 1440, 900), card: rect(0, 0, 300, 240) };
  vi.stubGlobal('requestAnimationFrame', (f: FrameRequestCallback) => frames.push(f));
  vi.stubGlobal('cancelAnimationFrame', () => { frames = []; });
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} });
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) { return boxes[this.classList[0]] ?? rect(0, 0, 0, 0); });
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockReturnValue(300);
  vi.spyOn(Element.prototype, 'scrollHeight', 'get').mockReturnValue(240);
});
afterEach(() => { cleanup(); vi.restoreAllMocks(); vi.unstubAllGlobals(); });

test('the site card makes way when the advisor card moves without changing size', () => {
  boxes['advisor-card'] = rect(20, 76, 340, 180);
  render(<><aside className="advisor-card" /><Map /></>);
  boxes['advisor-card'] = rect(650, 240, 340, 180);
  expect(overlap(card(), boxes['advisor-card'])).toBe(true);
  nextFrame();
  expect(overlap(card(), boxes['advisor-card'])).toBe(false);
});

test('the site card makes way for an advisor card that appears after it', () => {
  const { rerender } = render(<><Map />{null}</>);
  boxes['advisor-card'] = rect(650, 240, 340, 180);
  rerender(<><Map /><aside className="advisor-card" /></>);
  expect(overlap(card(), boxes['advisor-card'])).toBe(true);
  nextFrame();
  expect(overlap(card(), boxes['advisor-card'])).toBe(false);
});

test("only what the seat bar draws blocks the site card, not its invisible column", () => {
  // The column's box reaches over the map beside the tile (600, 450); what it draws stays in the corners.
  boxes = { ...boxes, seatbar: rect(680, 60, 744, 824), race: rect(1180, 60, 244, 90), turn: rect(1224, 800, 200, 84) };
  render(<><aside className="seatbar"><div className="race" /><div className="turn" /></aside><Map /></>);
  expect(card().left).toBeGreaterThan(600);
  expect(card().top).toBe(450 - 240 / 2);
});

test('with no room beside the tile, the site card takes a clear band rather than the centre slot over the tile', () => {
  // A tablet: panels on both sides stand level with the tile (600, 450), and the centre slot's foot would cover it.
  boxes = { ...boxes, wrap: rect(0, 0, 1024, 700), panel: rect(0, 300, 500, 260), vp: rect(700, 300, 324, 260) };
  render(<><div className="game"><aside className="panel" /></div><aside className="vp" /><Map /></>);
  const el = document.querySelector<HTMLElement>('.card')!;
  expect(el.dataset.beside).toBe('true');
  expect(overlap(card(), rect(600 - 36, 450 - 36, 72, 72))).toBe(false);
});

test('the site card stays off the Empire view’s side panel', () => {
  boxes = { ...boxes, 'empire-panel': rect(640, 0, 800, 900) };
  render(<><div className="game"><aside className="empire-panel" /></div><Map /></>);
  expect(card().right).toBeLessThanOrEqual(600);
});

test('with no room beside the tile, the site card still stays off the Empire view’s wide panel', () => {
  // A 1000x600 window with All columns open. The middle of the window is under the panel.
  tile = { x: 200, y: 300 };
  boxes = { ...boxes, wrap: rect(0, 0, 1000, 600), 'empire-panel': rect(440, 0, 560, 600) };
  render(<><div className="game"><aside className="empire-panel" /></div><Map /></>);
  expect(document.querySelector<HTMLElement>('.card')!.dataset.beside).toBe('true');
  expect(card().right).toBeLessThanOrEqual(440);
});
