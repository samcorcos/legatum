// @vitest-environment happy-dom
import { act, useState } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { activeCount, addSlot, newLobby, setSlot, type Lobby } from '../../lobby';
import { getAccountSession, resetAccountStateForTest, setAccountsUrlForTest } from '../../platform/accounts';
import { SeatsTable } from './SeatsTable';

const KEY = 'legatum.account.v1';
const SESSION = JSON.stringify({ token: 'a'.repeat(64), account: { id: 'me', email: 'me@example.com' } });
let root: Root, host: HTMLDivElement, now: Lobby;

/** Another tab signs in or out: the browser changes the store, then tells this tab. */
const otherTab = (session: string | null) => act(() => {
  if (session) localStorage.setItem(KEY, session); else localStorage.removeItem(KEY);
  window.dispatchEvent(new StorageEvent('storage', { key: KEY }));
});

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('fetch', vi.fn(async () => Response.json({ saves: [] })));
  HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) { this.open = true; };
  setAccountsUrlForTest('https://accounts.example');
  localStorage.removeItem(KEY);
  resetAccountStateForTest();
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => {
  act(() => root.unmount());
  host.remove();
  localStorage.removeItem(KEY);
  setAccountsUrlForTest(null);
  resetAccountStateForTest();
  vi.unstubAllGlobals();
});

function Table({ start }: { start: Lobby }) {
  const [lobby, setLobby] = useState(start);
  now = lobby;
  return <SeatsTable lobby={lobby} onChange={setLobby} />;
}

it('asks for an account when a closed seat reopens as the seventh empire, then opens it', () => {
  let l = newLobby('host', '7');
  while (l.slots.length < 7) l = addSlot(l);
  l = addSlot(setSlot(setSlot(l, 5, { kind: 'closed' }), 6, { kind: 'closed' }));
  expect([l.slots.length, activeCount(l)]).toEqual([8, 6]);
  act(() => root.render(<Table start={l} />));
  const kind = host.querySelector<HTMLSelectElement>('[aria-label="Seat 6 type"]')!;
  act(() => { kind.value = 'ai'; kind.dispatchEvent(new Event('change', { bubbles: true })); });
  expect(host.querySelector('[data-testid="account-dialog"]')).not.toBeNull();
  expect(activeCount(now)).toBe(6);
  otherTab(SESSION);
  expect(host.querySelector('[data-testid="account-dialog"]')).toBeNull();
  expect(now.slots[5].kind).toBe('ai');
  expect(activeCount(now)).toBe(7);
});

it('follows a sign-in and a sign-out in another tab', () => {
  let l = newLobby('solo', '7');
  while (l.slots.length < 6) l = addSlot(l);
  act(() => root.render(<Table start={l} />));
  const add = () => host.querySelector('.add-seat')?.textContent;
  expect(add()).toContain('Add empire 7 with a free account');
  otherTab(SESSION);
  expect(add()).toBe('+ Add an AI empire');
  otherTab(null);
  expect(getAccountSession()).toBeNull();
  expect(add()).toContain('Add empire 7 with a free account');
});
