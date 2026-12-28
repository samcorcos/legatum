// @vitest-environment happy-dom
import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { UnlockItem } from './UnlockHover';
import { tipOpen } from './Tip';
import type { TechCardUnlock } from './techCardUnlocks';

let host: HTMLElement;
let root: Root;

const sampleEntry: TechCardUnlock = {
  kind: 'Unit',
  label: 'Spearman',
  key: 'u:Spearman',
  icon: 'unit-spearman',
  tech: 'BronzeWorking',
  yields: [],
  strength: '20',
  upgradeFrom: null,
  notes: [],
  upgrades: [],
  locked: null,
  wonder: false,
  unlock: {
    tech: 'BronzeWorking',
    item: { kind: 'Unit', unit: 'Spearman' },
  } as TechCardUnlock['unlock'],
};

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.useFakeTimers();
  document.body.innerHTML = '';
  vi.spyOn(window, 'matchMedia').mockReturnValue(Object.assign(new EventTarget(), { matches: false }) as MediaQueryList);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const card = () => document.querySelector<HTMLElement>('[data-testid="unlock-card"]');

it('keeps a pinned UnlockCard open on internal scroll, outside scroll, and resize, while hover closes on outside scroll (#3256)', () => {
  act(() => root.render(createElement('ul', null, createElement(UnlockItem, { entry: sampleEntry, faction: 'Rome', className: 'row', children: 'Spearman' }))));
  const li = host.querySelector<HTMLLIElement>('li')!;

  // Pin via Enter key.
  act(() => { li.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })); });
  expect(tipOpen()).toBe(true);
  expect(card()?.classList.contains('pinned')).toBe(true);

  // Scrolling inside the pinned unlock card must NOT close it.
  act(() => { card()!.dispatchEvent(new Event('scroll')); });
  expect(tipOpen()).toBe(true);
  expect(card()).not.toBeNull();

  // Scrolling an outside container repositions a pinned unlock card instead of closing it.
  act(() => { document.body.dispatchEvent(new Event('scroll')); });
  expect(tipOpen()).toBe(true);
  expect(card()).not.toBeNull();

  // Window resize keeps a pinned unlock card open.
  act(() => { window.dispatchEvent(new Event('resize')); });
  expect(tipOpen()).toBe(true);
  expect(card()).not.toBeNull();

  // Dismiss via Escape, then open in hover mode and verify outside scroll closes hover.
  act(() => { document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); });
  expect(tipOpen()).toBe(false);
  expect(card()).toBeNull();

  // Escape pressed a key (marking pointer as resting), so move the pointer before hovering.
  act(() => {
    li.dispatchEvent(new PointerEvent('pointerover', { bubbles: true, pointerType: 'mouse', relatedTarget: document.body }));
    li.dispatchEvent(new PointerEvent('pointermove', { bubbles: true, pointerType: 'mouse' }));
    vi.advanceTimersByTime(300);
  });
  expect(tipOpen()).toBe(true);
  expect(card()?.classList.contains('hovering')).toBe(true);

  act(() => { document.body.dispatchEvent(new Event('scroll')); });
  expect(tipOpen()).toBe(false);
  expect(card()).toBeNull();
});

it('releases global openTip when a pinned UnlockItem unmounts (#3256)', () => {
  act(() => root.render(createElement('ul', null, createElement(UnlockItem, { entry: sampleEntry, faction: 'Rome', className: 'row', children: 'Spearman' }))));
  const li = host.querySelector<HTMLLIElement>('li')!;

  act(() => { li.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })); });
  expect(tipOpen()).toBe(true);

  act(() => root.render(null));
  expect(tipOpen()).toBe(false);
  expect(card()).toBeNull();
});
