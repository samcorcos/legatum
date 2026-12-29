// @vitest-environment happy-dom
// The phone Account page (issue 2136): the desktop dialog's steps (platform/accountFlow.ts) on the kit's page, with the
// step's one filled button in the dock, synced games as rows, and a synced game or the account deleted only by a second tap.
import { IDBFactory } from 'fake-indexeddb';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import * as accounts from '../../platform/accounts';
import { findImportableLocalSave, importLocalSaveToAccount, refreshCloudSaves, resetAccountStateForTest, setAccountsUrlForTest } from '../../platform/accounts';
import { resetAutosaveStoreForTests, writeAutosave } from '../../platform/autosaveStore';
import { settled } from '../../test/settled';
import { AccountPage } from './AccountPage';
import { SettingsPage } from './SettingsPage';

let root: Root, host: HTMLDivElement;
const original = globalThis.fetch;
// Time for something that must not happen. To wait for something that must, use `settled`.
const flush = () => act(async () => { await new Promise((r) => setTimeout(r, 20)); });
const setVal = (el: HTMLInputElement, value: string) => {
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(el, value);
  el.dispatchEvent(new Event('input', { bubbles: true }));
};
// Past the two-tap guard (kit/useTwoTap.ts): a second tap sooner than about 350 ms is a double tap and is ignored.
const pastGuard = () => act(async () => { await new Promise((r) => setTimeout(r, 380)); });
const button = (text: string) => [...host.querySelectorAll('button')].find((b) => b.textContent?.includes(text))!;

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  HTMLDialogElement.prototype.showModal ??= function showModal(this: HTMLDialogElement) { this.setAttribute('open', ''); };
  HTMLDialogElement.prototype.close ??= function close(this: HTMLDialogElement) { this.removeAttribute('open'); };
  localStorage.clear();
  setAccountsUrlForTest('https://accounts.playlegatum.com');
  resetAccountStateForTest();
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => {
  act(() => root.unmount());
  host.remove();
  globalThis.fetch = original;
  setAccountsUrlForTest(null);
  resetAccountStateForTest();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it('signs in by email and code, lists the synced games as rows, and deletes a synced game or the account only on a second tap', async () => {
  const deleted = vi.fn();
  const removed = vi.fn();
  globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
    const url = String(input), method = init?.method ?? 'GET';
    if (url.endsWith('/v1/auth/request-code')) return new Response(JSON.stringify({ ok: true, dev_code: '654321' }));
    if (url.endsWith('/v1/auth/verify-code')) return new Response(JSON.stringify({ token: 'c'.repeat(64), account: { id: 'acc-1', email: 'sam@example.com' } }));
    if (url.endsWith('/v1/saves') && method === 'GET') return new Response(JSON.stringify({ saves: [{ campaignId: 'camp-1', turn: 18, savedAt: '2026-12-13T12:00:00.000Z', label: 'Sam', faction: 'Athens', rulesVersion: 148, sizeBytes: 1024, updatedAt: 1 }] }));
    if (url.endsWith('/v1/saves/camp-1') && method === 'DELETE') { removed(); return new Response(JSON.stringify({ ok: true })); }
    if (url.endsWith('/v1/account') && method === 'DELETE') { deleted(); return new Response(JSON.stringify({ ok: true })); }
    return new Response('not found', { status: 404 });
  }) as unknown as typeof fetch;
  const onClose = vi.fn();
  await act(async () => root.render(<AccountPage onClose={onClose} />));

  const page = host.querySelector('dialog[data-testid="account-page"]')!;
  expect(page.hasAttribute('open')).toBe(true);
  expect(page.querySelector('h1')!.textContent).toBe('Sign in');
  // Signing in starts with the email: the field has focus.
  expect(document.activeElement?.id).toBe('m-account-email');
  // The step's one filled button sits in the dock and submits the form.
  expect(page.querySelectorAll('.m-dock .m-go')).toHaveLength(1);
  expect(button('Send code').getAttribute('form')).toBe('m-account-form');
  // An empty email is refused with the reason, before any request.
  await act(async () => { host.querySelector('form')!.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })); });
  expect(host.querySelector('[role="alert"]')!.textContent).toBe('Enter your email address.');

  await act(async () => setVal(host.querySelector('#m-account-email')!, 'sam@example.com'));
  await act(async () => { host.querySelector('form')!.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })); });
  await settled(() => expect(host.querySelector('[data-testid="dev-code-hint"]')?.textContent).toContain('654321'));
  expect(button('Change email')).toBeTruthy();
  expect(page.querySelector('.m-hint')?.textContent).toContain('6‑digit code');
  expect(page.querySelector('label[for="m-account-code"]')?.textContent).toBe('6‑digit code');
  // So does the code step.
  expect(document.activeElement?.id).toBe('m-account-code');
  await act(async () => setVal(host.querySelector('#m-account-code')!, '654 321'));
  await act(async () => { host.querySelector('form')!.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })); });
  await settled(() => expect(host.querySelector('[data-testid="cloud-saves-list"]')).toBeTruthy());

  expect(page.querySelector('h1')!.textContent).toBe('Account');
  // The code field is gone, so the focus moves to a button that stays.
  expect(document.activeElement).toBe(button('Refresh'));
  expect(host.querySelector('[data-testid="account-email"]')!.textContent).toBe('sam@example.com');
  const list = host.querySelector('[data-testid="cloud-saves-list"]')!;
  expect(list.textContent).toContain('Athens');
  expect(list.textContent).toContain('Turn 18');
  // The whole row continues the game; its second line is the year and the day it was saved.
  expect(list.querySelector('.m-save-go')!.getAttribute('aria-label')).toBe('Continue Athens, turn 18');
  expect(list.querySelector('.m-save-go small')!.textContent).toMatch(/ · (13 Dec|Today|Yesterday)$/);
  // The × asks first: one tap sends no DELETE and says what the second tap does.
  const x = host.querySelector<HTMLButtonElement>('[data-testid="cloud-save-remove"]')!;
  await act(async () => x.click());
  await flush();
  expect(removed).not.toHaveBeenCalled();
  expect(list.querySelector('.m-save-go small')!.textContent).toBe('Tap × again to remove this synced game');
  // A double tap (the second within 80 ms) does not complete it.
  await act(async () => { await new Promise((r) => setTimeout(r, 60)); x.click(); });
  await flush();
  expect(removed).not.toHaveBeenCalled();
  await pastGuard();
  await act(async () => x.click());
  await settled(() => expect(host.querySelector('[data-testid="cloud-saves-list"]')).toBeNull());
  expect(removed).toHaveBeenCalledOnce();
  // Nothing in the signed-in page is filled: no action is the next one.
  expect(page.querySelectorAll('.m-go, [data-primary-action]')).toHaveLength(0);

  const del = host.querySelector<HTMLButtonElement>('[data-testid="account-delete"]')!;
  await act(async () => del.click());
  expect(del.textContent).toContain('Tap again to delete your account');
  expect(deleted).not.toHaveBeenCalled();
  await act(async () => del.click());
  expect(deleted).not.toHaveBeenCalled();
  await pastGuard();
  await act(async () => del.click());
  await settled(() => expect(deleted).toHaveBeenCalledOnce());

  // Back closes it.
  await act(async () => host.querySelector<HTMLButtonElement>('[data-testid="page-back"]')!.click());
  expect(onClose).toHaveBeenCalled();
});

it('shows again when a second Back closes it while a code is on its way', async () => {
  globalThis.fetch = vi.fn(() => new Promise<Response>(() => {})) as unknown as typeof fetch;
  const onClose = vi.fn();
  await act(async () => root.render(<AccountPage onClose={onClose} />));
  const page = host.querySelector('dialog')!;
  const forceClose = () => act(async () => { page.removeAttribute('open'); page.dispatchEvent(new Event('close')); });
  const email = host.querySelector<HTMLInputElement>('#m-account-email')!;
  await act(async () => setVal(email, 'sam@example.com'));
  await act(async () => { host.querySelector('form')!.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })); });
  // Read-only, never disabled: a disabled field drops the focus.
  expect([email.readOnly, email.disabled]).toEqual([true, false]);
  // Chrome gives a page it shows again to its first button, Back.
  const showModal = vi.spyOn(page, 'showModal').mockImplementation(() => { page.setAttribute('open', ''); host.querySelector<HTMLElement>('.m-back')!.focus(); });
  email.focus();
  await forceClose();
  expect(page.open).toBe(true);
  expect(onClose).not.toHaveBeenCalled();
  expect(showModal).toHaveBeenCalledTimes(1);
  expect(document.activeElement).toBe(email);
  // The button that sent the form is off while it waits: nothing is focused, however often the page is shown again.
  const send = button('Sending…');
  send.disabled = false;
  send.focus();
  send.disabled = true;
  await forceClose();
  await forceClose();
  expect(document.activeElement).toBe(document.body);
});

it('puts the keyboard back on a synced game whose download failed', async () => {
  localStorage.setItem('legatum.account.v1', JSON.stringify({ token: 'f'.repeat(64), account: { id: 'acc-1', email: 'player@example.com' } }));
  resetAccountStateForTest();
  const save = (campaignId: string, faction: string) => ({ campaignId, turn: 18, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction, rulesVersion: 148, sizeBytes: 1024, updatedAt: 1 });
  let answer!: (r: Response) => void;
  globalThis.fetch = vi.fn((input: RequestInfo | URL) => (
    String(input).endsWith('/v1/saves') ? Promise.resolve(Response.json({ saves: [save('camp-1', 'Athens'), save('camp-2', 'Rome')] })) : new Promise<Response>((r) => { answer = r; })
  )) as unknown as typeof fetch;
  await act(async () => root.render(<AccountPage onClose={() => {}} />));
  const row = () => host.querySelector<HTMLButtonElement>('[aria-label="Continue Rome, turn 18"]')!;
  await settled(() => expect(row()).toBeTruthy());
  // Continue puts away the × question: that button is off while the game loads.
  await act(async () => host.querySelector<HTMLButtonElement>('[aria-label="Remove Rome"]')!.click());
  expect(host.querySelector('.m-save.armed')).toBeTruthy();
  await act(async () => row().click());
  expect(host.querySelector('.m-save.armed')).toBeNull();
  expect(row().disabled).toBe(true);
  // Only the game being opened is marked, so it alone keeps its full strength (turnPages.css).
  expect([...host.querySelectorAll('.m-save-go.loading')]).toEqual([row()]);
  // A browser takes the focus from the row while it is off; happy-dom doesn't.
  (document.activeElement as HTMLElement).blur();
  await act(async () => answer(new Response('', { status: 500 })));
  await settled(() => expect(row().disabled).toBe(false));
  expect(document.activeElement).toBe(row());
  expect(host.querySelector('.m-save-go.loading')).toBeNull();
});

it('names the peoples of a game only this phone has, and says when the list of synced games did not load', async () => {
  localStorage.setItem('legatum.account.v1', JSON.stringify({ token: 'c'.repeat(64), account: { id: 'acc-1', email: 'player@example.com' } }));
  resetAccountStateForTest();
  vi.stubGlobal('indexedDB', new IDBFactory());
  resetAutosaveStoreForTests();
  await writeAutosave({ campaign: 'camp-local', turn: 7, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Rome & Egypt & Inca', text: '{}' });
  let status = 503;
  globalThis.fetch = vi.fn(async () => Response.json({ saves: [] }, { status })) as unknown as typeof fetch;
  await act(async () => root.render(<AccountPage onClose={vi.fn()} />));
  await settled(() => expect(host.querySelector('[data-testid="import-local-save"] small')?.textContent).toBe('Rome, Egypt +1 · not synced'));
  await settled(() => expect(host.textContent).toContain('Could not load your synced games. Tap Refresh to try again.'));
  status = 200;
  await act(async () => button('Refresh').click());
  await settled(() => expect(host.textContent).not.toMatch(/Could not load|Looking for/));
  // The game waiting to sync says enough: no "none yet" over it.
  expect(host.textContent).not.toContain('No synced games yet');
  expect(host.querySelector('[data-testid="import-local-save"]')).toBeTruthy();
});

it('says on Settings that a game only this phone has is not synced, until it is', async () => {
  localStorage.setItem('legatum.account.v1', JSON.stringify({ token: 'c'.repeat(64), account: { id: 'acc-1', email: 'player@example.com' } }));
  resetAccountStateForTest();
  vi.stubGlobal('indexedDB', new IDBFactory());
  resetAutosaveStoreForTests();
  await writeAutosave({ campaign: 'camp-local', turn: 7, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Rome', text: '{}' });
  const save = { campaignId: 'camp-local', revision: 1, turn: 7, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Rome', rulesVersion: 148, sizeBytes: 2, updatedAt: 1 };
  globalThis.fetch = vi.fn(async (_url: RequestInfo | URL, init?: RequestInit) =>
    Response.json(init?.method === 'PUT' ? { save } : { saves: [] })) as unknown as typeof fetch;
  await act(async () => root.render(<SettingsPage onClose={vi.fn()} onAccount={vi.fn()} />));
  const line = () => host.querySelector('[data-testid="settings-account"] small')?.textContent;
  await settled(() => expect(line()).toBe('1 game not synced'));
  await act(async () => { await importLocalSaveToAccount((await findImportableLocalSave())!); });
  await settled(() => expect(line()).toBe('Your games are kept across devices'));
});

it('waits for the current session’s local check after cloud refresh and ignores late answers', async () => {
  const signIn = (id: string) => {
    localStorage.setItem('legatum.account.v1', JSON.stringify({ token: 'c'.repeat(64), account: { id, email: id + '@example.com' } }));
    resetAccountStateForTest();
  };
  const game = { id: 'local:7', campaign: 'local', turn: 7, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', text: '{}' };
  const lookups: ((record: typeof game | null) => void)[] = [];
  vi.spyOn(accounts, 'findImportableLocalSave').mockImplementation(() => new Promise((resolve) => lookups.push(resolve)));
  globalThis.fetch = vi.fn(async () => Response.json({ saves: [] })) as unknown as typeof fetch;
  const line = () => host.querySelector('[data-testid="settings-account"] small')?.textContent;
  signIn('a');
  await act(async () => root.render(<SettingsPage onClose={vi.fn()} onAccount={vi.fn()} />));
  expect(line()).toBe('Syncing…');
  const first = lookups.at(-1)!;
  await act(async () => { await refreshCloudSaves(); });
  expect(accounts.getAccountSnapshot().syncState).toBe('synced');
  const refreshed = lookups.at(-1)!;
  await act(async () => first(null));
  expect(line()).toBe('Syncing…');
  await act(async () => signIn('b'));
  await act(async () => refreshed(game));
  expect(line()).toBe('Syncing…');
  await act(async () => lookups.at(-1)!(null));
  expect(line()).toBe('Your games are kept across devices');
  await act(async () => signIn('a'));
  expect(line()).toBe('Syncing…');
  await act(async () => lookups.at(-1)!(game));
  expect(line()).toBe('1 game not synced');
  await act(async () => { await refreshCloudSaves(); });
  expect(line()).toBe('Syncing…');
  const late = lookups.at(-1)!;
  await act(async () => { await accounts.signOut(); });
  await act(async () => late(game));
  expect(line()).toBe('Keep your games across devices');
});

it('shows progress on Settings until the list of games arrives', async () => {
  localStorage.setItem('legatum.account.v1', JSON.stringify({ token: 'c'.repeat(64), account: { id: 'acc-1', email: 'player@example.com' } }));
  resetAccountStateForTest();
  let answer!: (response: Response) => void;
  const reply = new Promise<Response>((resolve) => { answer = resolve; });
  globalThis.fetch = vi.fn(() => reply) as typeof fetch;
  await act(async () => root.render(<SettingsPage onClose={vi.fn()} onAccount={vi.fn()} />));
  const line = () => host.querySelector('[data-testid="settings-account"] small')?.textContent;
  let refresh!: ReturnType<typeof refreshCloudSaves>;
  await act(async () => { refresh = refreshCloudSaves(); });
  expect(line()).toBe('Syncing…');
  await act(async () => {
    answer(Response.json({ saves: [] }));
    await refresh;
  });
  await settled(() => expect(line()).toBe('Your games are kept across devices'));
});

it('disables Sync, Delete account, and Refresh during resume while keeping Sign out available, and resets two-tap confirmations on session change', async () => {
  const signInPhone = () => {
    localStorage.setItem('legatum.account.v1', JSON.stringify({ token: 'f'.repeat(64), account: { id: 'acc-1', email: 'player@example.com' } }));
    resetAccountStateForTest();
  };
  signInPhone();
  vi.stubGlobal('indexedDB', new IDBFactory());
  resetAutosaveStoreForTests();
  await writeAutosave({ campaign: 'camp-local', turn: 7, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Rome', text: '{}' });
  const save = { campaignId: 'camp-1', revision: 1, turn: 18, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Athens', rulesVersion: 148, sizeBytes: 1024, updatedAt: 1 };
  let getCount = 0;
  let expireGet = false;
  let answerDownload!: (r: Response) => void;
  globalThis.fetch = vi.fn((input: RequestInfo | URL) => {
    const url = String(input);
    if (url.endsWith('/v1/saves')) {
      getCount++;
      return Promise.resolve(expireGet ? new Response('unauthorized', { status: 401 }) : Response.json({ saves: [save] }));
    }
    if (url.endsWith('/v1/auth/sign-out')) return Promise.resolve(Response.json({ ok: true }));
    return new Promise<Response>((r) => { answerDownload = r; });
  }) as unknown as typeof fetch;

  await act(async () => root.render(<AccountPage onClose={vi.fn()} />));
  const continueRow = () => host.querySelector<HTMLButtonElement>('[aria-label="Continue Athens, turn 18"]')!;
  const syncBtn = () => host.querySelector<HTMLButtonElement>('[data-testid="import-local-save"] button')!;
  const delBtn = () => host.querySelector<HTMLButtonElement>('[data-testid="account-delete"]')!;
  const signOutBtn = () => button('Sign out');
  const refreshBtn = () => button('Refresh');

  await settled(() => expect(continueRow()).toBeTruthy());
  await settled(() => expect(syncBtn()).toBeTruthy());
  await settled(() => expect(refreshBtn().getAttribute('aria-disabled')).toBe('false'));

  // Arm both Delete account and × across session changes to ensure both two-tap states reset on session loss.
  await act(async () => delBtn().click());
  expect(delBtn().textContent).toContain('Tap again to delete your account');
  expireGet = true;
  await act(async () => { await refreshCloudSaves(); });
  await settled(() => expect(host.querySelector('#m-account-email')).toBeTruthy());

  expireGet = false;
  await act(async () => signInPhone());
  await settled(() => expect(continueRow()).toBeTruthy());
  expect(delBtn().textContent).not.toContain('Tap again to delete your account');
  expect(host.querySelector('.m-save.armed')).toBeNull();

  // Arm × and lose session -> × must also be disarmed when signing back in.
  await act(async () => host.querySelector<HTMLButtonElement>('[data-testid="cloud-save-remove"]')!.click());
  expect(host.querySelector('.m-save.armed')).toBeTruthy();
  expireGet = true;
  await act(async () => { await refreshCloudSaves(); });
  await settled(() => expect(host.querySelector('#m-account-email')).toBeTruthy());
  expireGet = false;
  await act(async () => signInPhone());
  await settled(() => expect(continueRow()).toBeTruthy());
  await settled(() => expect(syncBtn()).toBeTruthy());
  expect(host.querySelector('.m-save.armed')).toBeNull();

  // Start resuming a cloud save: Sync, Delete account, Continue, ×, and manual Refresh must all be disabled/guarded,
  // while Sign out stays enabled so the player can escape a stalled download.
  await act(async () => continueRow().click());
  expect(syncBtn().disabled).toBe(true);
  expect(delBtn().disabled).toBe(true);
  expect(continueRow().disabled).toBe(true);
  expect(host.querySelector<HTMLButtonElement>('[data-testid="cloud-save-remove"]')!.disabled).toBe(true);
  expect(refreshBtn().getAttribute('aria-disabled')).toBe('true');
  expect(signOutBtn().disabled).toBe(false);

  const getsBeforeRefresh = getCount;
  await act(async () => refreshBtn().click());
  expect(getCount).toBe(getsBeforeRefresh);

  // Sign out works immediately while the download is still stalled.
  await act(async () => signOutBtn().click());
  await settled(() => expect(host.querySelector('#m-account-email')).toBeTruthy());
  await act(async () => answerDownload(new Response('', { status: 500 })));
  await flush();
  expect(host.querySelector('[role="alert"]')).toBeNull();
});
