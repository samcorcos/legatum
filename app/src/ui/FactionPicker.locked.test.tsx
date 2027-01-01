// @vitest-environment happy-dom
import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { ADVANCED_TIP, FactionPicker } from './FactionPicker';
import { FACTIONS } from '../data';
import { resetAccountStateForTest, setAccountsUrlForTest, verifySignInCode } from '../platform/accounts';
import { STARTER_FACTIONS } from '../access';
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
afterEach(() => { act(() => root.unmount()); setAccountsUrlForTest(null); localStorage.clear(); resetAccountStateForTest(); vi.restoreAllMocks(); vi.unstubAllGlobals(); });

it('groups the factions that need an account, and reads them without choosing them', () => {
  const onChange = vi.fn();
  const locked = (f: Faction) => f === 'Rome' || f === 'Egypt';
  act(() => root.render(createElement(FactionPicker, { value: 'Athens', onChange, label: 'Your faction', own: true, locked })));
  const tile = (f: Faction) => host.querySelector<HTMLButtonElement>(`[data-faction="${f}"]`)!;
  const group = host.querySelector('[aria-label="Your faction, Advanced, needs a free account"]')!;
  expect([...group.querySelectorAll('.locked')].map((o) => o.getAttribute('data-faction')).sort()).toEqual(['Egypt', 'Rome']);
  expect(host.querySelector('[data-testid="fs-sign-up"]')?.textContent).toBe('Create a free account');
  // Not marked disabled: a click opens its sheet.
  expect(tile('Rome').hasAttribute('aria-disabled')).toBe(false);
  act(() => tile('Rome').click());
  expect(onChange).not.toHaveBeenCalled();
  // Its sheet opens to read, with the way to get it; the seat keeps its faction.
  expect(host.querySelector('[data-testid="faction-sheet"]')?.getAttribute('data-faction')).toBe('Rome');
  expect(host.querySelector('[data-testid="fs-unlock"]')?.textContent).toContain('Playing as Rome needs a free account.');
  // The button names the seat's real choice, never the faction being read.
  expect(host.querySelector('[data-testid="faction-confirm"]')?.textContent).toContain('Play as Athens');
  act(() => tile('Sparta').click());
  expect(onChange).toHaveBeenCalledWith('Sparta');
});

it('signs up from the faction being read, and then plays it', async () => {
  const onChange = vi.fn();
  setAccountsUrlForTest('https://accounts.example');
  vi.stubGlobal('fetch', vi.fn(async (input: RequestInfo | URL) => (
    String(input).endsWith('/v1/auth/verify-code')
      ? Response.json({ token: 'c'.repeat(64), account: { id: 'me', email: 'me@example.com' } })
      : Response.json({ saves: [] })
  )));
  act(() => root.render(createElement(FactionPicker, { value: 'Athens', onChange, label: 'Your faction', own: true, locked: (f: Faction) => f === 'Rome' })));
  act(() => host.querySelector<HTMLButtonElement>('.faction-current')!.click());
  act(() => host.querySelector<HTMLButtonElement>('[data-faction="Rome"]')!.click());
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="fs-unlock"] button')!.click());
  const form = host.querySelector('[data-testid="account-dialog"]')!;
  expect(form.querySelector('h2')?.textContent).toBe('Create a free account');
  // Keys typed in the form are not the picker's: Return must not close the picker under it.
  expect(form.closest('[data-testid="faction-stage"]')).toBeNull();
  await act(async () => { await verifySignInCode('me@example.com', '123456'); });
  expect(onChange).toHaveBeenCalledWith('Rome');
  expect(host.querySelector('[data-testid="account-dialog"]')).toBeNull();
  expect(host.querySelector<HTMLDialogElement>('[data-testid="faction-stage"]')!.open).toBe(true);
  expect(document.activeElement).toBe(host.querySelector('[data-testid="faction-confirm"]'));
});

it('shows Random, then the six Standard empires, then the Advanced ones with what that means, account or not', () => {
  act(() => root.render(createElement(FactionPicker, { value: 'Athens', onChange: () => {}, label: 'Your faction' })));
  const names = (label: string) => [...host.querySelectorAll(`[aria-label="${label}"] [role=option]`)].map((o) => o.getAttribute('data-faction'));
  expect(names('Your faction')).toEqual(['Random', ...STARTER_FACTIONS]);
  const standard = host.querySelector('[role=group][aria-labelledby]')!;
  expect(document.getElementById(standard.getAttribute('aria-labelledby')!)?.textContent).toBe('Standard');
  expect(standard.querySelectorAll('[role=option]')).toHaveLength(6);
  expect(names('Your faction, Advanced')).toEqual(FACTIONS.filter((f) => !STARTER_FACTIONS.includes(f)));
  const info = host.querySelector('[data-testid="fs-advanced"] .tip-trigger')!;
  expect(document.getElementById(info.getAttribute('aria-describedby')!)?.textContent).toBe(ADVANCED_TIP);
});

it('closes only the explanation when Return presses its Close', () => {
  act(() => root.render(createElement(FactionPicker, { value: 'Athens', onChange: () => {}, label: 'Your faction' })));
  act(() => host.querySelector<HTMLButtonElement>('.faction-current')!.click());
  act(() => host.querySelector<HTMLElement>('[data-testid="fs-advanced"] .tip-trigger')!.click());
  const close = host.querySelector<HTMLButtonElement>('.tip-close')!;
  const enter = new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true });
  act(() => { close.dispatchEvent(enter); });
  // Left to the browser, which then clicks the focused button.
  expect(enter.defaultPrevented).toBe(false);
  expect(host.querySelector<HTMLDialogElement>('[data-testid="faction-stage"]')!.open).toBe(true);
});

it('mentions no account when nothing is locked', () => {
  act(() => root.render(createElement(FactionPicker, { value: 'Athens', onChange: () => {}, label: 'Seat 2 faction' })));
  expect(host.textContent).not.toContain('account');
  expect(host.querySelectorAll('.fs-tile-lock')).toHaveLength(0);
});

const randomSeals = () => [...host.querySelectorAll('.fs-random-seal b')].map((b) => b.textContent);

it('lists only drawable factions on a limited seat\'s Random sheet, and every one on any other seat', () => {
  act(() => root.render(createElement(FactionPicker, { value: 'Random', onChange: () => {}, label: 'Your faction', randomFrom: STARTER_FACTIONS })));
  expect(randomSeals()).toHaveLength(6);
  act(() => root.render(createElement(FactionPicker, { value: 'Random', onChange: () => {}, label: 'Seat 2 faction' })));
  expect(randomSeals().length).toBeGreaterThan(6);
});

it('never says Play as for a locked faction the seat is left on', () => {
  act(() => root.render(createElement(FactionPicker, { value: 'Rome', onChange: () => {}, label: 'Your faction', own: true, locked: (f: Faction) => f === 'Rome' })));
  expect(host.querySelector('[data-testid="faction-confirm"]')?.textContent).toMatch(/^Close/);
});

it('says Choose, not Play as, for a seat that is not the player\'s own', () => {
  act(() => root.render(createElement(FactionPicker, { value: 'Athens', onChange: () => {}, label: 'Seat 2 faction' })));
  expect(host.querySelector('.fs-head h1')?.textContent).toBe('Choose an empire');
  expect(host.querySelector('[data-testid="faction-confirm"]')?.textContent).toContain('Choose Athens');
});
