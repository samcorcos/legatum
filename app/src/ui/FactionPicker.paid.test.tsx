// @vitest-environment happy-dom
import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FactionPicker } from './FactionPicker';
import type { Faction } from '../types';

let host: HTMLElement;
let root: Root;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  document.body.innerHTML = '';
  vi.spyOn(window, 'matchMedia').mockReturnValue(Object.assign(new EventTarget(), { matches: false }) as MediaQueryList);
  HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) { this.open = true; };
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); vi.restoreAllMocks(); vi.unstubAllGlobals(); });

it('marks paid factions on a locked seat and does not let them be chosen', () => {
  const onChange = vi.fn();
  const locked = (f: Faction) => f === 'Rome' || f === 'Egypt';
  act(() => root.render(createElement(FactionPicker, { value: 'Athens', onChange, label: 'Your faction', own: true, locked })));
  const rome = host.querySelector<HTMLButtonElement>('[data-faction="Rome"]')!;
  const athens = host.querySelector<HTMLButtonElement>('[data-faction="Sparta"]')!;
  expect(rome.getAttribute('aria-disabled')).toBe('true');
  expect(rome.querySelector('[data-testid="fs-paid"]')?.textContent).toContain('Paid');
  expect(athens.querySelector('[data-testid="fs-paid"]')).toBeNull();
  act(() => rome.click());
  expect(onChange).not.toHaveBeenCalled();
  // Its sheet opens to read, saying it is paid; the seat keeps its faction.
  expect(host.querySelector('[data-testid="faction-sheet"]')?.getAttribute('data-faction')).toBe('Rome');
  expect(host.querySelector('[data-testid="fs-paid-note"]')?.textContent).toContain('A paid faction');
  // The button names the seat's real choice, never the faction being read.
  expect(host.querySelector('[data-testid="faction-confirm"]')?.textContent).toContain('Play as Athens');
  act(() => athens.click());
  expect(onChange).toHaveBeenCalledWith('Sparta');
});

it('shows no Paid marks when nothing is locked', () => {
  act(() => root.render(createElement(FactionPicker, { value: 'Athens', onChange: () => {}, label: 'Seat 2 faction' })));
  expect(host.querySelectorAll('[data-testid="fs-paid"]')).toHaveLength(0);
});

const randomSeals = () => [...host.querySelectorAll('.fs-random-seal b')].map((b) => b.textContent);

it('lists only drawable factions on a locked seat\'s Random sheet, and every one on an unlocked seat', () => {
  const locked = (f: Faction) => !['Athens', 'Germany', 'India', 'Switzerland', 'Sparta', 'Aztecs'].includes(f);
  act(() => root.render(createElement(FactionPicker, { value: 'Random', onChange: () => {}, label: 'Your faction', locked })));
  expect(randomSeals()).toHaveLength(6);
  act(() => root.render(createElement(FactionPicker, { value: 'Random', onChange: () => {}, label: 'Seat 2 faction' })));
  expect(randomSeals().length).toBeGreaterThan(6);
});

it('never says Play as for a paid faction the seat is left on', () => {
  act(() => root.render(createElement(FactionPicker, { value: 'Rome', onChange: () => {}, label: 'Your faction', own: true, locked: (f: Faction) => f === 'Rome' })));
  expect(host.querySelector('[data-testid="faction-confirm"]')?.textContent).toMatch(/^Close/);
});

it('says Choose, not Play as, for a seat that is not the player\'s own', () => {
  act(() => root.render(createElement(FactionPicker, { value: 'Athens', onChange: () => {}, label: 'Seat 2 faction' })));
  expect(host.querySelector('.fs-head h1')?.textContent).toBe('Choose an empire');
  expect(host.querySelector('[data-testid="faction-confirm"]')?.textContent).toContain('Choose Athens');
});
