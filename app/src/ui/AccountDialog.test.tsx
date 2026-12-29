// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { IDBFactory } from 'fake-indexeddb';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { AccountDialog } from './AccountDialog';
import * as accounts from '../platform/accounts';
import { getAccountSession, getAccountSnapshot, refreshCloudSaves, resetAccountStateForTest, setAccountsUrlForTest, setCampaignOwner, unsentTurn, uploadCloudSave } from '../platform/accounts';
import { resetAutosaveStoreForTests, writeAutosave } from '../platform/autosaveStore';
import { useGame } from '../store';
import { settled } from '../test/settled';

let root: Root;
let host: HTMLDivElement;

const pause = (ms: number) => act(async () => { await new Promise((r) => setTimeout(r, ms)); });
// Time for something that must not appear. To wait for something that must, use `settled`.
const flush = () => pause(20);

describe('AccountDialog', () => {
  const originalFetch = globalThis.fetch;

  beforeEach(() => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    // happy-dom implements HTMLDialogElement partially; ensure showModal/close exist.
    if (!HTMLDialogElement.prototype.showModal) {
      HTMLDialogElement.prototype.showModal = function showModal() { this.setAttribute('open', ''); };
    }
    if (!HTMLDialogElement.prototype.close) {
      HTMLDialogElement.prototype.close = function close() { this.removeAttribute('open'); };
    }
    localStorage.clear();
    sessionStorage.clear();
    setAccountsUrlForTest('https://accounts.playlegatum.com');
    resetAccountStateForTest();
    host = document.body.appendChild(document.createElement('div'));
    root = createRoot(host);
  });

  afterEach(() => {
    act(() => root.unmount());
    host.remove();
    globalThis.fetch = originalFetch;
    setAccountsUrlForTest(null);
    resetAccountStateForTest();
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  const button = (text: string) => [...host.querySelectorAll('button')].find((b) => b.textContent === text)!;
  const alertText = () => host.querySelector('[role="alert"]')?.textContent;
  const status = () => host.querySelector('.account-status')?.textContent;
  const offered = () => host.querySelector('[data-testid="import-local-save"]')?.textContent;
  const removeButton = () => host.querySelector<HTMLButtonElement>('.account-save-remove')!;

  it('walks through email -> 6-digit code -> signed-in synced games -> sign out', async () => {
    let refuse = true;
    globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      const url = String(input);
      const method = init?.method ?? 'GET';
      if (url.endsWith('/v1/auth/request-code')) {
        return new Response(JSON.stringify({ ok: true, dev_code: '654321' }), { status: 200 });
      }
      if (url.endsWith('/v1/auth/verify-code')) {
        if (refuse) { refuse = false; return Response.json({ error: 'That code is wrong.' }, { status: 400 }); }
        return new Response(
          JSON.stringify({ token: 'c'.repeat(64), account: { id: 'acc-1', email: 'sam@example.com' } }),
          { status: 200 },
        );
      }
      if (url.endsWith('/v1/saves') && method === 'GET') {
        return new Response(
          JSON.stringify({
            saves: [
              {
                campaignId: 'camp-1',
                turn: 18,
                savedAt: '2026-12-13T12:00:00.000Z',
                label: 'Sam',
                faction: 'Athens',
                rulesVersion: 148,
                sizeBytes: 1024,
                updatedAt: 1797163200000,
              },
            ],
          }),
          { status: 200 },
        );
      }
      if (url.endsWith('/v1/auth/sign-out')) {
        return new Response(JSON.stringify({ ok: true }), { status: 200 });
      }
      return new Response('not found', { status: 404 });
    }) as unknown as typeof fetch;

    const onClose = vi.fn();
    await act(async () => root.render(<AccountDialog onClose={onClose} />));

    // Step 1: Enter email and submit.
    const emailInput = host.querySelector('#account-email-input') as HTMLInputElement;
    expect(emailInput).toBeTruthy();
    const setVal = (el: HTMLInputElement, value: string) => {
      const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!;
      setter.call(el, value);
      el.dispatchEvent(new Event('input', { bubbles: true }));
      el.dispatchEvent(new Event('change', { bubbles: true }));
    };
    await act(async () => { setVal(emailInput, 'sam@example.com'); });
    const sendForm = host.querySelector('form')!;
    await act(async () => { sendForm.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })); });

    // Step 2: Code input appears with dev hint.
    await settled(() => expect(host.querySelector('[data-testid="dev-code-hint"]')?.textContent).toContain('654321'));
    const codeInput = host.querySelector('#account-code-input') as HTMLInputElement;
    expect(codeInput).toBeTruthy();
    await act(async () => { setVal(codeInput, '654321'); });
    const verifyForm = host.querySelector('form')!;
    const submitCode = () => act(async () => { verifyForm.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })); });
    // A refused code leaves the keyboard in the field. A browser takes the focus from a disabled one; happy-dom doesn't.
    let everDisabled = false;
    const watch = new MutationObserver(() => { everDisabled ||= codeInput.disabled; });
    watch.observe(codeInput, { attributes: true });
    await submitCode();
    await settled(() => expect(alertText()).toContain('That code is wrong.'));
    watch.disconnect();
    expect(everDisabled).toBe(false);
    expect(document.activeElement).toBe(codeInput);
    await submitCode();

    // Step 3: Signed-in state shows email and synced Athens Turn 18 save.
    await settled(() => expect(host.querySelector('[data-testid="cloud-saves-list"]')?.textContent).toContain('Athens'));
    expect(host.textContent).toContain('sam@example.com');
    expect(host.querySelector('[data-testid="cloud-saves-list"]')?.textContent).toContain('Turn 18');
    // The code field is gone, so the keyboard moves to a button that stays.
    expect(document.activeElement).toBe(button('Refresh'));

    // Step 4: Sign out returns to Sign in view.
    const signOutBtn = Array.from(host.querySelectorAll('button')).find((b) => b.textContent === 'Sign out')!;
    await act(async () => { signOutBtn.click(); });
    await settled(() => expect(host.querySelector('#account-email-input')).toBeTruthy());
  });

  it('cannot be closed with Done while a synced game is loading, as with Escape', async () => {
    signIn();
    const save = { campaignId: 'camp-1', turn: 18, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Athens', rulesVersion: 148, sizeBytes: 1024, updatedAt: 1 };
    let answer!: (r: Response) => void;
    globalThis.fetch = vi.fn((input: RequestInfo | URL) => (
      String(input).endsWith('/v1/saves') ? Promise.resolve(Response.json({ saves: [save] })) : new Promise<Response>((r) => { answer = r; })
    )) as unknown as typeof fetch;
    const onClose = vi.fn();
    await act(async () => root.render(<AccountDialog onClose={onClose} />));
    await settled(() => expect(button('Continue')).toBeTruthy());
    expect(button('Done').disabled).toBe(false);
    // Continue puts away the × question: that button is off while the game loads.
    await act(async () => removeButton().click());
    expect(host.querySelector('.account-save-row.armed')).toBeTruthy();
    await act(async () => button('Continue').click());
    expect(host.querySelector('.account-save-row.armed')).toBeNull();
    expect(button('Loading…').disabled).toBe(true);
    expect(button('Done').disabled).toBe(true);
    // A browser takes the focus from the button while it is off; happy-dom doesn't.
    (document.activeElement as HTMLElement).blur();
    // The game did not arrive: the window can be closed again, and the keyboard is back on that game's Continue.
    await act(async () => answer(new Response('', { status: 500 })));
    await settled(() => expect(button('Done').disabled).toBe(false));
    expect(document.activeElement).toBe(button('Continue'));
    await act(async () => button('Done').click());
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('shows again when a second Escape closes it while a code is on its way, and closes once nothing is', async () => {
    let answer!: (r: Response) => void;
    globalThis.fetch = vi.fn(() => new Promise<Response>((r) => { answer = r; })) as unknown as typeof fetch;
    const onClose = vi.fn();
    await act(async () => root.render(<AccountDialog onClose={onClose} />));
    const dialog = host.querySelector('dialog')!;
    // What Chrome does on a second Escape: no `cancel` to refuse, only a closed dialog and its `close`.
    const forceClose = () => act(async () => { dialog.removeAttribute('open'); dialog.dispatchEvent(new Event('close')); });
    const email = host.querySelector<HTMLInputElement>('#account-email-input')!;
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(email, 'sam@example.com');
      email.dispatchEvent(new Event('input', { bubbles: true }));
    });
    await act(async () => { host.querySelector('form')!.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })); });
    expect(button('Sending…').disabled).toBe(true);

    await forceClose();
    expect(dialog.open).toBe(true);
    expect(onClose).not.toHaveBeenCalled();

    // A refusal sent by the button, which is disabled while it waits, leaves the focus nowhere: the field takes it.
    (document.activeElement as HTMLElement).blur();
    await act(async () => { answer(Response.json({ error: 'Try again later.' }, { status: 429 })); });
    await settled(() => expect(alertText()).toBeTruthy());
    expect(document.activeElement).toBe(email);

    await forceClose();
    expect(onClose).toHaveBeenCalledOnce();
  });

  it('preserves local autosaves and reports an error when a cloud save download fails', async () => {
    localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'f'.repeat(64), account: { id: 'acc-1', email: 'sam@example.com' } }),
    );
    resetAccountStateForTest();
    globalThis.fetch = vi.fn(async (input: RequestInfo | URL) => {
      const url = String(input);
      if (url.endsWith('/v1/saves')) {
        return new Response(
          JSON.stringify({
            saves: [
              {
                campaignId: 'camp-bad',
                turn: 22,
                savedAt: '2026-12-13T12:00:00.000Z',
                label: 'Sam',
                faction: 'Rome',
                rulesVersion: 148,
                sizeBytes: 1024,
                updatedAt: 1797163200000,
              },
            ],
          }),
          { status: 200 },
        );
      }
      return new Response('unavailable', { status: 503 });
    }) as unknown as typeof fetch;

    const onClose = vi.fn();
    await act(async () => root.render(<AccountDialog onClose={onClose} />));
    await settled(() => expect(button('Continue')).toBeTruthy());
    await act(async () => { button('Continue').click(); });

    await settled(() => expect(alertText()).toContain('Could not download'));
    expect(onClose).not.toHaveBeenCalled();
  });

  const signIn = () => {
    localStorage.setItem('legatum.account.v1', JSON.stringify({ token: 'f'.repeat(64), account: { id: 'acc-1', email: 'player@example.com' } }));
    resetAccountStateForTest();
  };

  it('keeps the current deletion warning when the previous sign-in finishes refreshing', async () => {
    signIn();
    let finish!: (response: Response) => void;
    globalThis.fetch = vi.fn(async () => Response.json({ saves: [] }))
      .mockImplementationOnce(() => new Promise<Response>(resolve => { finish = resolve; }));
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await settled(() => expect(finish).toBeDefined());
    await act(async () => button('Sign out').click());
    vi.mocked(fetch).mockResolvedValueOnce(Response.json({
      token: 'testB', account: { id: 'B', email: 'b@example.invalid' },
    }));
    await act(async () => { await accounts.verifySignInCode('b@example.invalid', '123456'); });
    await settled(() => expect(getAccountSnapshot().lastList).toBe('loaded'));
    await act(async () => button('Delete account').click());
    vi.mocked(fetch).mockRejectedValueOnce(new Error('offline'));
    await act(async () => button('Delete permanently').click());
    await act(async () => button('Cancel').click());
    expect(alertText()).toBe(accounts.DELETE_UNCONFIRMED);
    await act(async () => finish(Response.json({ saves: [] })));
    expect(getAccountSession()?.account.id).toBe('B');
    expect(getAccountSnapshot().deletion?.kind).toBe('uncertain');
    expect(alertText()).toBe(accounts.DELETE_UNCONFIRMED);
  });

  it('counts clipped games until the last row is fully visible', async () => {
    signIn();
    const saves = Array.from({ length: 6 }, (_, i) => ({
      campaignId: `camp-${i}`, turn: 20 - i, faction: 'Athens', savedAt: '2026-12-13T12:00:00.000Z',
    }));
    globalThis.fetch = vi.fn(async () => Response.json({ saves })) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await settled(() => expect(host.querySelectorAll('.account-save-row')).toHaveLength(6));
    const list = host.querySelector<HTMLElement>('.account-saves-list')!;
    const hint = () => host.querySelector('.account-games-below')?.textContent;
    // happy-dom has no layout. The fourth row crosses the edge by six pixels.
    vi.spyOn(list, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 0, 400, 234));
    list.querySelectorAll('.account-save-row').forEach((row, i) => {
      vi.spyOn(row, 'getBoundingClientRect').mockImplementation(() => new DOMRect(0, i * 60 - list.scrollTop, 400, 60));
    });
    const scroll = (top: number) => act(() => {
      list.scrollTop = top;
      list.dispatchEvent(new Event('scroll'));
    });
    scroll(0);
    expect(hint()).toContain('3 more games below');
    scroll(120);
    expect(hint()).toContain('1 more game below');
    await act(async () => button('Delete account').click());
    expect(list.scrollTop).toBe(120);
    await act(async () => button('Cancel').click());
    scroll(126);
    expect(hint()).toBe('');
  });

  it('removes a synced game only on a second click', async () => {
    signIn();
    const removed = vi.fn();
    globalThis.fetch = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
      if (init?.method === 'DELETE') { removed(); return Response.json({}, { status: removed.mock.calls.length === 1 ? 500 : 200 }); }
      return Response.json({ saves: [{ campaignId: 'camp-1', turn: 18, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Athens', rulesVersion: 148, sizeBytes: 1024, updatedAt: 1 }] });
    }) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await settled(() => expect(removeButton()).toBeTruthy());
    const x = removeButton();
    // A double click only arms it.
    await act(async () => { x.click(); x.click(); });
    await flush();
    expect(removed).not.toHaveBeenCalled();
    expect(host.querySelector('.account-save-row')!.textContent).toContain('Click × again to remove this synced game');
    await pause(380);
    await act(async () => x.click());
    // The server refused: the game stays and the window says so. Asked again, it goes.
    await settled(() => expect(alertText()).toBe('Could not remove this synced game. Try again in a moment.'));
    await act(async () => x.click());
    await pause(380);
    await act(async () => x.click());
    await settled(() => expect(host.textContent).toContain('No synced games yet.'));
    expect(removed).toHaveBeenCalledTimes(2);
    // The × went with its row: the keyboard is on Refresh, not nowhere.
    expect(document.activeElement).toBe(button('Refresh'));
    expect(host.querySelector('[role="alert"]')).toBeNull();
  });

  it('says a list of games may be out of date after a refresh fails, until one works', async () => {
    signIn();
    let status = 200;
    const save = { campaignId: 'c-1', revision: 1, turn: 7, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Rome', rulesVersion: 148, sizeBytes: 2, updatedAt: 1 };
    globalThis.fetch = vi.fn(async () => Response.json({ saves: [save] }, { status })) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    const said = () => host.querySelector('[role="status"]')?.textContent;
    await settled(() => expect(said()).toBe('Synced'));
    expect(host.textContent).not.toContain('out of date');
    status = 503;
    await act(async () => button('Refresh').click());
    // The server answered, so it is not "Offline"; the game listed before stays.
    await settled(() => expect(said()).toBe('Could not refresh'));
    expect(host.textContent).toContain('This list may be out of date. Click Refresh to try again.');
    expect(host.querySelector('[data-testid="cloud-saves-list"]')?.textContent).toContain('Turn 7');
    // An upload that works did not reload the list: the line stays.
    globalThis.fetch = vi.fn(async (_url: RequestInfo | URL, init?: RequestInit) =>
      Response.json(init?.method === 'PUT' ? { save: { ...save, campaignId: 'c-2', turn: 3 } } : { saves: [save] }, { status: init?.method === 'PUT' ? 200 : status })) as unknown as typeof fetch;
    setCampaignOwner('c-2', getAccountSession()!.account.id);
    await act(async () => { await uploadCloudSave({ campaign: 'c-2', turn: 3, savedAt: '2026-12-14T12:00:00.000Z', label: 'Player', faction: 'Rome', text: '{}' }); });
    expect(getAccountSnapshot().syncState).toBe('synced');
    expect(said()).toBe('Could not refresh');
    // Still bad news, so still red.
    expect(host.querySelector('.account-status')!.classList.contains('offline')).toBe(true);
    expect(host.textContent).toContain('out of date');
    // No answer at all is "Offline".
    const answering = globalThis.fetch;
    globalThis.fetch = vi.fn(async () => { throw new TypeError('Failed to fetch'); }) as unknown as typeof fetch;
    await act(async () => button('Refresh').click());
    await settled(() => expect(said()).toBe('Offline'));
    expect(host.textContent).toContain('out of date');
    globalThis.fetch = answering;
    status = 200;
    await act(async () => button('Refresh').click());
    await settled(() => expect(said()).toBe('Synced'));
    expect(host.textContent).not.toContain('out of date');
    expect(host.querySelector('.account-status')!.classList.contains('offline')).toBe(false);
  });

  it('says the list did not load instead of "none yet", until a refresh works', async () => {
    signIn();
    let status = 503;
    globalThis.fetch = vi.fn(async () => Response.json({ saves: [] }, { status })) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await settled(() => expect(host.textContent).toContain('Could not load your synced games. Click Refresh to try again.'));
    expect(host.textContent).not.toContain('No synced games yet');
    status = 200;
    await act(async () => button('Refresh').click());
    await settled(() => expect(host.textContent).toContain('No synced games yet.'));
    // Another device may have synced a game since: a refresh that fails takes the old answer back.
    status = 503;
    button('Refresh').focus();
    await act(async () => button('Refresh').click());
    await settled(() => expect(host.textContent).toContain('Could not load your synced games. Click Refresh to try again.'));
    expect(host.textContent).not.toContain('No synced games yet');
    globalThis.fetch = vi.fn(async () => { throw new TypeError('Failed to fetch'); }) as unknown as typeof fetch;
    await act(async () => button('Refresh').click());
    await settled(() => expect(host.textContent).toContain('Could not load your synced games.'));
  });

  it('keeps the keyboard where it was through a refresh, and after Cancel on the delete question', async () => {
    signIn();
    let answer = () => {};
    const fetched = vi.fn(async () => { await new Promise<void>((r) => { answer = r; }); return Response.json({ saves: [] }); });
    globalThis.fetch = fetched as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await settled(() => expect(fetched).toHaveBeenCalledTimes(1));
    await act(async () => answer());
    await settled(() => expect(button('Refresh').getAttribute('aria-disabled')).toBe('false'));
    const refresh = button('Refresh');
    refresh.focus();
    await act(async () => refresh.click());
    await settled(() => expect(refresh.textContent).toBe('Refreshing…'));
    await settled(() => expect(fetched).toHaveBeenCalledTimes(2));
    expect(refresh.disabled).toBe(false);
    // Pressed again while it waits: no second request.
    await act(async () => refresh.click());
    expect(fetched).toHaveBeenCalledTimes(2);
    await act(async () => answer());
    await settled(() => expect(refresh.textContent).toBe('Refresh'));
    expect(document.activeElement).toBe(refresh);

    await act(async () => button('Delete account').click());
    await act(async () => button('Cancel').click());
    expect(document.activeElement).toBe(button('Delete account'));
  });

  it.each([
    ['nothing after Sign out', true, null],
    ['the deletion notice after an uncertain deletion', false, accounts.MAYBE_DELETED],
    ['why after the session ran out', false, 'You were signed out. Sign in again to open your synced games.'],
  ])('a synced game still loading says %s', async (_name, pressed, said) => {
    signIn();
    const save = { campaignId: 'camp-1', turn: 18, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Athens', rulesVersion: 148, sizeBytes: 1024, updatedAt: 1 };
    let answer!: (r: Response) => void;
    globalThis.fetch = vi.fn((input: RequestInfo | URL) => (
      String(input).endsWith('/v1/saves') ? Promise.resolve(Response.json({ saves: [save] }))
        : String(input).endsWith('/sign-out') ? Promise.resolve(Response.json({ ok: true })) : new Promise<Response>((r) => { answer = r; })
    )) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await settled(() => expect(button('Continue')).toBeTruthy());
    if (said === accounts.MAYBE_DELETED) {
      vi.mocked(globalThis.fetch).mockRejectedValueOnce(new TypeError('network'));
      await act(async () => { await accounts.deleteAccount(); });
    }
    await act(async () => button('Continue').click());
    if (pressed) await act(async () => button('Sign out').click());
    await act(async () => answer(new Response('', { status: 401 })));
    await settled(() => expect(host.querySelector('#account-email-input')).toBeTruthy());
    await act(async () => { await new Promise((r) => setTimeout(r, 20)); });
    expect(host.querySelector('[role="alert"]')?.textContent ?? null).toBe(said);
  });

  it('a synced game still loading says nothing once the player has signed in again after an expired session', async () => {
    signIn();
    const save = { campaignId: 'camp-1', turn: 18, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Athens', rulesVersion: 148, sizeBytes: 1024, updatedAt: 1 };
    let answer!: (r: Response) => void;
    globalThis.fetch = vi.fn((input: RequestInfo | URL) => (
      String(input).endsWith('/v1/saves') ? Promise.resolve(Response.json({ saves: [save] })) : new Promise<Response>((r) => { answer = r; })
    )) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await settled(() => expect(button('Continue')).toBeTruthy());
    await act(async () => button('Continue').click());
    // The session runs out through another request, and the player signs in again before the game arrives.
    await act(async () => { localStorage.removeItem('legatum.account.v1'); resetAccountStateForTest(); });
    await act(async () => signIn());
    await act(async () => answer(new Response('', { status: 503 })));
    await flush();
    await settled(() => expect(button('Continue')?.disabled).toBe(false));
    expect(alertText()).toBeUndefined();
  });

  it('closes with Escape after signing out while a synced game was loading', async () => {
    signIn();
    const save = { campaignId: 'camp-1', turn: 18, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Athens', rulesVersion: 148, sizeBytes: 1024, updatedAt: 1 };
    globalThis.fetch = vi.fn((input: RequestInfo | URL) => (
      String(input).endsWith('/v1/saves') ? Promise.resolve(Response.json({ saves: [save] }))
        : String(input).endsWith('/sign-out') ? Promise.resolve(Response.json({ ok: true })) : new Promise<Response>(() => {})
    )) as unknown as typeof fetch;
    const onClose = vi.fn();
    await act(async () => root.render(<AccountDialog onClose={onClose} />));
    await settled(() => expect(button('Continue')).toBeTruthy());
    await act(async () => button('Continue').click());
    const escape = () => act(async () => { host.querySelector('dialog')!.dispatchEvent(new Event('cancel', { cancelable: true })); });
    await escape();
    expect(onClose).not.toHaveBeenCalled();
    await act(async () => button('Sign out').click());
    await settled(() => expect(host.querySelector('#account-email-input')).toBeTruthy());
    await escape();
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it.each([
    ['a server error', async () => Response.json({ error: 'internal' }, { status: 500 })],
    ['no answer', async () => { throw new TypeError('Failed to fetch'); }],
  ])('says the account may be gone when deleting it gets %s', async (_name, answer) => {
    signIn();
    globalThis.fetch = vi.fn((_input: RequestInfo | URL, init?: RequestInit) => (
      init?.method === 'DELETE' ? answer() : Promise.resolve(Response.json({ saves: [] }))
    )) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await settled(() => expect(button('Refresh')).toBeTruthy());
    await act(async () => button('Delete account').click());
    await act(async () => button('Delete permanently').click());
    await settled(() => expect(alertText()).toBe('We could not confirm your account was deleted. Check your connection and try again.'));
  });

  it.each([
    ['a refused session after no answer', [0, 401], 'You have been signed out. Your account may already be deleted.'],
    ['a refused session at the first try', [401], 'You were signed out. Sign in again to delete your account.'],
    ['a refused session once the list has loaded since', [0, 'refresh', 401], 'You were signed out. Sign in again to delete your account.'],
  ] as const)('deleting the account: %s', async (_name, steps, says) => {
    signIn();
    let status = 0;
    globalThis.fetch = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
      if (init?.method !== 'DELETE') return Response.json({ saves: [] });
      if (status === 0) throw new TypeError('Failed to fetch');
      return Response.json({ error: 'unauthorized' }, { status });
    }) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await settled(() => expect(button('Refresh')).toBeTruthy());
    await act(async () => button('Delete account').click());
    for (const step of steps) {
      if (step === 'refresh') await act(async () => button('Refresh').click());
      else { status = step; await act(async () => button('Delete permanently').click()); }
      // The list is back, or the deletion has answered, before the next step.
      await settled(() => expect(step === 'refresh' ? button('Refresh') : host.querySelector('[role="alert"]')).toBeTruthy());
      await settled(() => expect(button('Deleting…')).toBeUndefined());
    }
    await settled(() => expect(host.querySelector('#account-email-input')).toBeTruthy());
    expect(alertText()).toBe(says);
    // Signing in again starts clean: the question is not still open.
    await act(async () => signIn());
    await settled(() => expect(button('Delete account')).toBeTruthy());
    expect(button('Delete permanently')).toBeUndefined();
  });

  it.each(['list', 'upload', 'download', 'remove', 'delete'])('shows a %s sign-out after doubt until Account closes', async path => {
    signIn();
    setCampaignOwner('game', 'acc-1');
    globalThis.fetch = vi.fn(async () => Response.json({ saves: [] }));
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await settled(() => expect(button('Refresh')).toBeTruthy());
    globalThis.fetch = vi.fn(async () => Response.json({}, { status: 401 }))
      .mockRejectedValueOnce(new TypeError('network'));
    await act(async () => {
      await accounts.deleteAccount();
      switch (path) {
        case 'list': await refreshCloudSaves(); break;
        case 'upload': await uploadCloudSave({ campaign: 'game', turn: 1, savedAt: '2026-12-01T00:00:00Z', faction: 'Rome', label: 'Player', text: '{}' }); break;
        case 'download': await accounts.downloadCloudSave('game'); break;
        case 'remove': await accounts.deleteCloudSave('game'); break;
        case 'delete': await accounts.deleteAccount(); break;
      }
    });
    expect(alertText()).toBe(accounts.MAYBE_DELETED);
    await act(async () => root.render(null));
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    expect(alertText()).toBeUndefined();
  });

  it('waits for the opening refresh and drops the restored warning on success', async () => {
    signIn();
    let finish!: (response: Response) => void;
    globalThis.fetch = vi.fn(async () => Response.json({ saves: [] }))
      .mockRejectedValueOnce(new TypeError('network'))
      .mockImplementationOnce(() => new Promise<Response>(resolve => { finish = resolve; }));
    await accounts.deleteAccount();
    resetAccountStateForTest();
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await settled(() => expect(finish).toBeDefined());
    expect(alertText()).toBeUndefined();
    await act(async () => finish(Response.json({}, { status: 500 })));
    await settled(() => expect(alertText()).toBe(accounts.DELETE_UNCONFIRMED));
    expect(button('Delete permanently')).toBeUndefined();
    await act(async () => button('Refresh').click());
    await settled(() => expect(alertText()).toBeUndefined());
  });

  it('still says the account may be gone when a list asked for before the deletion answers after it', async () => {
    signIn();
    let answerList!: () => void;
    const list = new Promise<void>((r) => { answerList = r; });
    const deletions = [() => { throw new TypeError('Failed to fetch'); }, () => Response.json({ error: 'unauthorized' }, { status: 401 })];
    globalThis.fetch = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
      if (init?.method === 'DELETE') return deletions.shift()!();
      await list;
      return Response.json({ saves: [] });
    }) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await flush();
    await act(async () => button('Delete account').click());
    await act(async () => button('Delete permanently').click());
    await settled(() => expect(host.querySelector('[role="alert"]')).toBeTruthy());
    answerList();
    await settled(() => expect(host.textContent).toContain('No synced games yet.'));
    await act(async () => button('Delete permanently').click());
    await settled(() => expect(alertText()).toBe('You have been signed out. Your account may already be deleted.'));
  });

  it('does not say "Synced" while the first list loads, nor while a game here is in no account', async () => {
    signIn();
    vi.stubGlobal('indexedDB', new IDBFactory());
    resetAutosaveStoreForTests();
    await writeAutosave({ campaign: 'camp-local', turn: 7, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Rome', text: '{}' });
    let answer!: () => void;
    const listed = new Promise<void>((r) => { answer = r; });
    globalThis.fetch = vi.fn(async () => { await listed; return Response.json({ saves: [] }); }) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await flush();
    expect(status()).toBe('Syncing…');
    answer();
    await settled(() => expect(status()).toBe('1 game not synced'));
    expect(offered()).toContain('Turn 7 on this device');
  });

  it('offers to sync a game again once its upload learns it was removed on another device', async () => {
    signIn();
    vi.stubGlobal('indexedDB', new IDBFactory());
    resetAutosaveStoreForTests();
    const turn = { campaign: 'camp-gone', turn: 9, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Rome', text: '{}' };
    setCampaignOwner('camp-gone', getAccountSession()!.account.id);
    await writeAutosave(turn);
    globalThis.fetch = vi.fn(async (_url: RequestInfo | URL, init?: RequestInit) => init?.method === 'PUT'
      ? Response.json({ reason: 'deleted' }, { status: 409 }) : Response.json({ saves: [] })) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await settled(() => expect(status()).toBe('Synced'));
    await flush();
    expect(offered()).toBeUndefined();
    await act(async () => { await uploadCloudSave(turn); });
    await settled(() => expect(offered()).toContain('Turn 9 on this device'));
  });

  // An older game removed from the account on another device, with a turn here never sent.
  const keepRemovedGame = async () => {
    signIn();
    vi.stubGlobal('indexedDB', new IDBFactory());
    resetAutosaveStoreForTests();
    localStorage.setItem('legatum.removedElsewhere.v1', JSON.stringify({ 'camp-old': getAccountSession()!.account.id }));
    await writeAutosave({ campaign: 'camp-old', turn: 9, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Rome', text: '{}' });
    setCampaignOwner('camp-new', getAccountSession()!.account.id);
    await writeAutosave({ campaign: 'camp-new', turn: 2, savedAt: '2026-12-14T12:00:00.000Z', label: 'Player', faction: 'Egypt', text: '{}' }, unsentTurn);
  };
  const synced = (turn: number) => ({ campaignId: 'camp-old', turn, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Rome', rulesVersion: 148, sizeBytes: 1024, updatedAt: 1 });

  it('takes the "not synced" row away once a refresh finds the account has that turn', async () => {
    await keepRemovedGame();
    let saves: unknown[] = [];
    globalThis.fetch = vi.fn(async () => Response.json({ saves })) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await settled(() => expect(offered()).toContain('Turn 9 on this device'));
    await settled(() => expect(button('Refresh')).toBeTruthy());
    saves = [synced(9)];
    await act(async () => button('Refresh').click());
    await settled(() => expect(host.querySelector('[data-testid="cloud-saves-list"]')?.textContent).toContain('Turn 9'));
    await settled(() => expect(offered()).toBeUndefined());
    expect(status()).toBe('Synced');
  });

  it('takes the "not synced" row away when that game is removed with ×', async () => {
    await keepRemovedGame();
    globalThis.fetch = vi.fn(async (_url: RequestInfo | URL, init?: RequestInit) => Response.json(init?.method === 'DELETE' ? { ok: true } : { saves: [synced(4)] })) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await settled(() => expect(offered()).toContain('Turn 9 on this device'));
    await settled(() => expect(removeButton()).toBeTruthy());
    await act(async () => removeButton().click());
    await pause(380);
    await act(async () => removeButton().click());
    await settled(() => expect(host.querySelector('[data-testid="cloud-saves-list"]')).toBeNull());
    await settled(() => expect(offered()).toBeUndefined());
  });

  it('takes the row away after × while another game is still waiting to sync', async () => {
    await keepRemovedGame();
    // Every upload is refused, so syncing never reads as working again.
    globalThis.fetch = vi.fn(async (_url: RequestInfo | URL, init?: RequestInit) => init?.method === 'PUT'
      ? Response.json({ error: 'no' }, { status: 500 })
      : Response.json(init?.method === 'DELETE' ? { ok: true } : { saves: [synced(4)] })) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await flush();
    await act(async () => { await uploadCloudSave({ campaign: 'camp-new', turn: 3, savedAt: '2026-12-14T13:00:00.000Z', label: 'Player', faction: 'Egypt', text: '{}' }); });
    await flush();
    expect(host.querySelector('.account-status')!.textContent).toBe('Could not sync');
    expect(host.querySelector('[data-testid="import-local-save"]')!.textContent).toContain('Turn 9 on this device');
    await act(async () => host.querySelector<HTMLButtonElement>('.account-save-remove')!.click());
    await act(async () => { await new Promise((r) => setTimeout(r, 380)); });
    await act(async () => host.querySelector<HTMLButtonElement>('.account-save-remove')!.click());
    await flush();
    expect(host.querySelector('[data-testid="cloud-saves-list"]')).toBeNull();
    expect(host.querySelector('[data-testid="import-local-save"]')).toBeNull();
  });

  it("offers to sync this device's newest game again once its synced copy is removed with ×", async () => {
    signIn();
    vi.stubGlobal('indexedDB', new IDBFactory());
    resetAutosaveStoreForTests();
    setCampaignOwner('camp-old', getAccountSession()!.account.id);
    await writeAutosave({ campaign: 'camp-old', turn: 4, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Rome', text: '{}' });
    globalThis.fetch = vi.fn(async (_url: RequestInfo | URL, init?: RequestInit) => Response.json(init?.method === 'DELETE' ? { ok: true } : { saves: [synced(4)] })) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await settled(() => expect(removeButton()).toBeTruthy());
    await flush();
    expect(offered()).toBeUndefined();
    await act(async () => removeButton().click());
    await pause(380);
    await act(async () => removeButton().click());
    await settled(() => expect(offered()).toContain('Turn 4 on this device'));
    expect(status()).toBe('1 game not synced');
  });

  it('keeps the Sync button when syncing a game here fails', async () => {
    signIn();
    vi.stubGlobal('indexedDB', new IDBFactory());
    resetAutosaveStoreForTests();
    await writeAutosave({ campaign: 'camp-local', turn: 7, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Rome', text: '{}' });
    globalThis.fetch = vi.fn(async (_url: RequestInfo | URL, init?: RequestInit) => init?.method === 'PUT'
      ? new Response(null, { status: 503 }) : Response.json({ saves: [] })) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await settled(() => expect(offered()).toBeTruthy());
    await act(async () => host.querySelector<HTMLButtonElement>('[data-testid="import-local-save"] button')!.click());
    await settled(() => expect(host.textContent).toContain('Could not sync this game right now'));
    expect(host.querySelector('[data-testid="import-local-save"] button')).not.toBeNull();
  });

  it('asks about deleting the account on the safe choice, and drops the question when a refresh signs out', async () => {
    signIn();
    let status = 200;
    globalThis.fetch = vi.fn(async () => Response.json({ saves: [{ campaignId: 'camp-1', turn: 18, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Athens', rulesVersion: 148, sizeBytes: 1024, updatedAt: 1 }] }, { status })) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await settled(() => expect(removeButton()).toBeTruthy());
    await act(async () => removeButton().click());
    expect(host.querySelector('.account-save-row.armed')).toBeTruthy();
    await act(async () => button('Delete account').click());
    // One red question at a time.
    expect(host.querySelector('.account-save-row.armed')).toBeNull();
    expect(document.activeElement).toBe(button('Cancel'));
    // The safe choice leads; the one that deletes is an outline, never the filled button.
    const choices = [...host.querySelectorAll('.account-danger-box button')].map((b) => b.textContent);
    expect(choices).toEqual(['Cancel', 'Delete permanently']);
    expect(button('Delete permanently')!.classList.contains('confirm')).toBe(false);
    status = 401;
    await act(async () => button('Refresh').click());
    await settled(() => expect(host.querySelector('#account-email-input')).toBeTruthy());
    status = 200;
    await act(async () => signIn());
    await settled(() => expect(button('Delete account')).toBeTruthy());
    expect(button('Delete permanently')).toBeUndefined();
  });

  it('says "Tap" on a touch tablet', async () => {
    signIn();
    vi.stubGlobal('matchMedia', (query: string) => ({ matches: query.includes('coarse'), addEventListener() {}, removeEventListener() {} }));
    globalThis.fetch = vi.fn(async () => Response.json({}, { status: 503 })) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await settled(() => expect(host.textContent).toContain('Tap Refresh to try again.'));
    expect(host.textContent).not.toContain('Click');
  });

  it('checks for a second waiting game after explicitly syncing the first', async () => {
    signIn();
    const first = { id: 'local:7', campaign: 'local', turn: 7, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', text: '{}' };
    const lookup = vi.spyOn(accounts, 'findImportableLocalSave').mockResolvedValue(first);
    const save = { ...synced(7), campaignId: first.campaign, revision: 1 };
    globalThis.fetch = vi.fn(async (_url: RequestInfo | URL, init?: RequestInit) =>
      Response.json(init?.method === 'PUT' ? { save } : { saves: [] })) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await settled(() => expect(status()).toBe('1 game not synced'));
    expect(offered()).toContain('Turn 7 on this device');
    let answer!: (record: typeof first) => void;
    const next = new Promise<typeof first>((resolve) => { answer = resolve; });
    lookup.mockReturnValue(next);
    await act(async () => button('Sync').click());
    await settled(() => expect(offered()).toBeUndefined());
    expect(getAccountSnapshot().syncState).toBe('synced');
    expect(status()).toBe('Syncing…');
    await act(async () => answer({ ...first, campaign: 'older', id: 'older:9', turn: 9 }));
    await settled(() => expect(offered()).toContain('Turn 9 on this device'));
    expect(status()).toBe('1 game not synced');
  });

  it('guards Escape, Done, and conflicting mutations while importing a local save', async () => {
    signIn();
    vi.stubGlobal('indexedDB', new IDBFactory());
    resetAutosaveStoreForTests();
    await writeAutosave({ campaign: 'camp-local', turn: 7, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Rome', text: '{}' });
    const save = { campaignId: 'camp-1', revision: 1, turn: 18, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Athens', rulesVersion: 148, sizeBytes: 1024, updatedAt: 1 };
    let resolveImport!: (r: Response) => void;
    globalThis.fetch = vi.fn((input: RequestInfo | URL, init?: RequestInit) => {
      if (init?.method === 'PUT' && String(input).includes('camp-local')) {
        return new Promise<Response>((r) => { resolveImport = r; });
      }
      return Promise.resolve(Response.json({ saves: [save] }));
    }) as unknown as typeof fetch;
    const onClose = vi.fn();
    await act(async () => root.render(<AccountDialog onClose={onClose} />));
    await settled(() => expect(offered()).toContain('Turn 7 on this device'));
    await settled(() => expect(button('Continue')).toBeTruthy());

    await act(async () => host.querySelector<HTMLButtonElement>('[data-testid="import-local-save"] button')!.click());
    expect(button('Syncing…').disabled).toBe(true);
    // Conflicting async mutations and closing controls are mutually excluded during import.
    expect(button('Continue').disabled).toBe(true);
    expect(removeButton().disabled).toBe(true);
    expect(button('Delete account').disabled).toBe(true);
    expect(button('Sign out').disabled).toBe(true);
    expect(button('Done').disabled).toBe(true);

    // Escape (cancel) and Chrome's forced close cannot close the dialog during importing.
    const dialog = host.querySelector('dialog')!;
    await act(async () => { dialog.dispatchEvent(new Event('cancel', { cancelable: true })); });
    await act(async () => { dialog.removeAttribute('open'); dialog.dispatchEvent(new Event('close')); });
    expect(dialog.open).toBe(true);
    expect(onClose).not.toHaveBeenCalled();

    await settled(() => expect(typeof resolveImport).toBe('function'));
    await act(async () => resolveImport(Response.json({
      save: { campaignId: 'camp-local', revision: 1, turn: 7, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Rome', rulesVersion: 148, sizeBytes: 2, updatedAt: 2 },
    })));
    await settled(() => expect(offered()).toBeUndefined());
    expect(button('Done').disabled).toBe(false);
    await act(async () => { dialog.dispatchEvent(new Event('cancel', { cancelable: true })); });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('mutually excludes conflicting mutations while removing a synced save and guards Escape', async () => {
    signIn();
    vi.stubGlobal('indexedDB', new IDBFactory());
    resetAutosaveStoreForTests();
    await writeAutosave({ campaign: 'camp-local', turn: 7, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Rome', text: '{}' });
    const save = { campaignId: 'camp-1', revision: 1, turn: 18, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Athens', rulesVersion: 148, sizeBytes: 1024, updatedAt: 1 };
    let resolveDelete!: (r: Response) => void;
    globalThis.fetch = vi.fn((_input: RequestInfo | URL, init?: RequestInit) => {
      if (init?.method === 'DELETE') return new Promise<Response>((r) => { resolveDelete = r; });
      return Promise.resolve(Response.json({ saves: [save] }));
    }) as unknown as typeof fetch;
    const onClose = vi.fn();
    await act(async () => root.render(<AccountDialog onClose={onClose} />));
    await settled(() => expect(offered()).toContain('Turn 7 on this device'));
    await settled(() => expect(removeButton()).toBeTruthy());

    await act(async () => removeButton().click());
    await pause(380);
    await act(async () => removeButton().click());

    expect(button('Continue').disabled).toBe(true);
    expect(button('Sync').disabled).toBe(true);
    expect(button('Delete account').disabled).toBe(true);
    expect(button('Sign out').disabled).toBe(true);
    expect(button('Done').disabled).toBe(true);
    // Manual Refresh is also guarded during an active mutation.
    expect(button('Refresh').getAttribute('aria-disabled')).toBe('true');
    const callsBeforeRefresh = vi.mocked(globalThis.fetch).mock.calls.length;
    await act(async () => button('Refresh').click());
    expect(vi.mocked(globalThis.fetch).mock.calls.length).toBe(callsBeforeRefresh);
    await act(async () => { host.querySelector('dialog')!.dispatchEvent(new Event('cancel', { cancelable: true })); });
    expect(onClose).not.toHaveBeenCalled();

    await settled(() => expect(typeof resolveDelete).toBe('function'));
    await act(async () => resolveDelete(Response.json({ ok: true })));
    await settled(() => expect(button('Done').disabled).toBe(false));
    expect(button('Refresh').getAttribute('aria-disabled')).toBe('false');
  });

  it('allows starting a new sign-in immediately after external 401 during stalled DELETE and ignores late DELETE completion', async () => {
    signIn();
    const save = { campaignId: 'camp-1', revision: 1, turn: 18, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Athens', rulesVersion: 148, sizeBytes: 1024, updatedAt: 1 };
    let resolveDelete!: (r: Response) => void;
    let expireNextGet = false;
    globalThis.fetch = vi.fn((input: RequestInfo | URL, init?: RequestInit) => {
      const url = String(input);
      if (init?.method === 'DELETE' && url.endsWith('/v1/saves/camp-1')) {
        return new Promise<Response>((r) => { resolveDelete = r; });
      }
      if (url.endsWith('/v1/saves')) {
        return Promise.resolve(expireNextGet ? new Response('unauthorized', { status: 401 }) : Response.json({ saves: [save] }));
      }
      if (url.endsWith('/v1/auth/request-code')) {
        return Promise.resolve(Response.json({ ok: true, dev_code: '987654' }));
      }
      return Promise.resolve(new Response('not found', { status: 404 }));
    }) as unknown as typeof fetch;

    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await settled(() => expect(removeButton()).toBeTruthy());

    // Start removing camp-1 so DELETE is stalled.
    await act(async () => removeButton().click());
    await pause(380);
    await act(async () => removeButton().click());
    await settled(() => expect(typeof resolveDelete).toBe('function'));

    // External list GET returns 401 while DELETE is still stalled.
    expireNextGet = true;
    await act(async () => { await refreshCloudSaves(); });
    await settled(() => expect(host.querySelector('#account-email-input')).toBeTruthy());

    // Send code must work immediately before the old DELETE settles.
    const emailInput = host.querySelector<HTMLInputElement>('#account-email-input')!;
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(emailInput, 'next@example.com');
      emailInput.dispatchEvent(new Event('input', { bubbles: true }));
    });
    await act(async () => { host.querySelector('form')!.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })); });
    await settled(() => expect(host.querySelector('[data-testid="dev-code-hint"]')?.textContent).toContain('987654'));
    expect(host.querySelector('#account-code-input')).toBeTruthy();

    // Late completion of the old stalled DELETE must not reset or clobber the active sign-in flow.
    await act(async () => resolveDelete(new Response('error', { status: 500 })));
    await flush();
    expect(host.querySelector('#account-code-input')).toBeTruthy();
    expect(host.querySelector('[data-testid="dev-code-hint"]')?.textContent).toContain('987654');
    expect(alertText()).toBeUndefined();
  });

  it('cleanly resets signed-in errors and importable UI on signOut without flashing signed-in content', async () => {
    signIn();
    vi.stubGlobal('indexedDB', new IDBFactory());
    resetAutosaveStoreForTests();
    await writeAutosave({ campaign: 'camp-local', turn: 7, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Rome', text: '{}' });
    globalThis.fetch = vi.fn(async (_url: RequestInfo | URL, init?: RequestInit) => (
      init?.method === 'PUT' ? new Response(null, { status: 503 }) : Response.json({ saves: [] })
    )) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await settled(() => expect(offered()).toContain('Turn 7 on this device'));

    // Produce a signed-in error before signing out.
    await act(async () => host.querySelector<HTMLButtonElement>('[data-testid="import-local-save"] button')!.click());
    await settled(() => expect(alertText()).toContain('Could not sync this game right now'));

    // Sign out must clear the signed-in error and never render signed-in importable UI on the sign-in view.
    await act(async () => button('Sign out').click());
    expect(host.querySelector('#account-email-input')).toBeTruthy();
    expect(alertText()).toBeUndefined();
    expect(offered()).toBeUndefined();
    expect(button('Delete permanently')).toBeUndefined();
  });

  it('never traps the modal when an async action rejects unexpectedly', async () => {
    signIn();
    const save = { campaignId: 'camp-crash', revision: 1, turn: 18, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Athens', rulesVersion: 148, sizeBytes: 1024, updatedAt: 1 };
    const validSaveText = JSON.stringify({
      format: 'legatum-save',
      version: 1,
      client: 'wasm',
      turn: 18,
      savedAt: '2026-12-13T12:00:00.000Z',
      names: ['Player'],
      game: '{}',
    });
    globalThis.fetch = vi.fn(async (input: RequestInfo | URL) => (
      String(input).endsWith('/v1/saves')
        ? Response.json({ saves: [save] })
        : new Response(validSaveText, { status: 200 })
    )) as unknown as typeof fetch;

    const origContinue = useGame.getState().continueAutosave;
    useGame.setState({ continueAutosave: vi.fn().mockRejectedValue(new Error('storage exploded')) });
    try {
      const onClose = vi.fn();
      await act(async () => root.render(<AccountDialog onClose={onClose} />));
      await settled(() => expect(button('Continue')).toBeTruthy());

      await act(async () => button('Continue').click());
      await settled(() => expect(alertText()).toBe('Something went wrong. Try again in a moment.'));
      expect(button('Continue').disabled).toBe(false);
      expect(button('Done').disabled).toBe(false);
      await act(async () => { host.querySelector('dialog')!.dispatchEvent(new Event('cancel', { cancelable: true })); });
      expect(onClose).toHaveBeenCalledTimes(1);
    } finally {
      useGame.setState({ continueAutosave: origContinue });
    }
  });
});
