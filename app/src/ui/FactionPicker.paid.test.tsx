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
  act(() => root.render(createElement(FactionPicker, { value: 'Athens', onChange, label: 'Your faction', locked })));
  const rome = host.querySelector<HTMLButtonElement>('[data-faction="Rome"]')!;
  const athens = host.querySelector<HTMLButtonElement>('[data-faction="Sparta"]')!;
  expect(rome.getAttribute('aria-disabled')).toBe('true');
  expect(rome.querySelector('[data-testid="fs-paid"]')?.textContent).toContain('Paid');
  expect(athens.querySelector('[data-testid="fs-paid"]')).toBeNull();
  act(() => rome.click());
  expect(onChange).not.toHaveBeenCalled();
  act(() => athens.click());
  expect(onChange).toHaveBeenCalledWith('Sparta');
});

it('shows no Paid marks when nothing is locked', () => {
  act(() => root.render(createElement(FactionPicker, { value: 'Athens', onChange: () => {}, label: 'Seat 2 faction' })));
  expect(host.querySelectorAll('[data-testid="fs-paid"]')).toHaveLength(0);
});
