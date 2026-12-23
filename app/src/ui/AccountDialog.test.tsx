// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { IDBFactory } from 'fake-indexeddb';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { AccountDialog } from './AccountDialog';
import { getAccountSession, resetAccountStateForTest, setAccountsUrlForTest, setCampaignOwner, unsentTurn, uploadCloudSave } from '../platform/accounts';
import { resetAutosaveStoreForTests, writeAutosave } from '../platform/autosaveStore';

let root: Root;
let host: HTMLDivElement;

const flush = () => act(async () => { await new Promise((r) => setTimeout(r, 20)); });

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

  it('walks through email -> 6-digit code -> signed-in synced games -> sign out', async () => {
    globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      const url = String(input);
      const method = init?.method ?? 'GET';
      if (url.endsWith('/v1/auth/request-code')) {
        return new Response(JSON.stringify({ ok: true, dev_code: '654321' }), { status: 200 });
      }
      if (url.endsWith('/v1/auth/verify-code')) {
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
    await flush();

    // Step 2: Code input appears with dev hint.
    expect(host.querySelector('[data-testid="dev-code-hint"]')?.textContent).toContain('654321');
    const codeInput = host.querySelector('#account-code-input') as HTMLInputElement;
    expect(codeInput).toBeTruthy();
    await act(async () => { setVal(codeInput, '654321'); });
    const verifyForm = host.querySelector('form')!;
    await act(async () => { verifyForm.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })); });
    await flush();

    // Step 3: Signed-in state shows email and synced Athens Turn 18 save.
    expect(host.textContent).toContain('sam@example.com');
    expect(host.querySelector('[data-testid="cloud-saves-list"]')?.textContent).toContain('Athens');
    expect(host.querySelector('[data-testid="cloud-saves-list"]')?.textContent).toContain('Turn 18');

    // Step 4: Sign out returns to Sign in view.
    const signOutBtn = Array.from(host.querySelectorAll('button')).find((b) => b.textContent === 'Sign out')!;
    await act(async () => { signOutBtn.click(); });
    await flush();
    expect(host.querySelector('#account-email-input')).toBeTruthy();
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
    await flush();

    const continueBtn = Array.from(host.querySelectorAll('button')).find((b) => b.textContent === 'Continue')!;
    await act(async () => { continueBtn.click(); });
    await flush();

    expect(onClose).not.toHaveBeenCalled();
    expect(host.querySelector('[role="alert"]')?.textContent).toContain('Could not download');
  });

  const signIn = () => {
    localStorage.setItem('legatum.account.v1', JSON.stringify({ token: 'f'.repeat(64), account: { id: 'acc-1', email: 'player@example.com' } }));
    resetAccountStateForTest();
  };
  const button = (text: string) => [...host.querySelectorAll('button')].find((b) => b.textContent === text)!;

  it('removes a synced game only on a second click', async () => {
    signIn();
    const removed = vi.fn();
    globalThis.fetch = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
      if (init?.method === 'DELETE') { removed(); return Response.json({}, { status: removed.mock.calls.length === 1 ? 500 : 200 }); }
      return Response.json({ saves: [{ campaignId: 'camp-1', turn: 18, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Athens', rulesVersion: 148, sizeBytes: 1024, updatedAt: 1 }] });
    }) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await flush();
    const x = host.querySelector<HTMLButtonElement>('.account-save-remove')!;
    // A double click only arms it.
    await act(async () => { x.click(); x.click(); });
    await flush();
    expect(removed).not.toHaveBeenCalled();
    expect(host.querySelector('.account-save-row')!.textContent).toContain('Click × again to remove this synced game');
    await act(async () => { await new Promise((r) => setTimeout(r, 380)); });
    await act(async () => x.click());
    await flush();
    // The server refused: the game stays and the window says so. Asked again, it goes.
    expect(host.querySelector('[role="alert"]')!.textContent).toBe('Could not remove this synced game. Try again in a moment.');
    await act(async () => x.click());
    await act(async () => { await new Promise((r) => setTimeout(r, 380)); });
    await act(async () => x.click());
    await flush();
    expect(removed).toHaveBeenCalledTimes(2);
    expect(host.querySelector('[role="alert"]')).toBeNull();
    expect(host.textContent).toContain('No synced games yet.');
  });

  it('says the list did not load instead of "none yet", until a refresh works', async () => {
    signIn();
    let status = 503;
    globalThis.fetch = vi.fn(async () => Response.json({ saves: [] }, { status })) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await flush();
    expect(host.textContent).toContain('Could not load your synced games. Click Refresh to try again.');
    expect(host.textContent).not.toContain('No synced games yet');
    status = 200;
    await act(async () => button('Refresh').click());
    await flush();
    expect(host.textContent).toContain('No synced games yet.');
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
    await flush();
    await act(async () => button('Delete account').click());
    await act(async () => button('Delete permanently').click());
    await flush();
    expect(host.querySelector('[role="alert"]')!.textContent).toBe('We could not confirm your account was deleted. Check your connection and try again.');
  });

  it.each([
    ['a refused session after no answer', [0, 401], 'You have been signed out. Your account may already be deleted.'],
    ['a refused session at the first try', [401], 'Your session expired. Sign in again to delete your account.'],
    ['a refused session once the list has loaded since', [0, 'refresh', 401], 'Your session expired. Sign in again to delete your account.'],
  ] as const)('deleting the account: %s', async (_name, steps, says) => {
    signIn();
    let status = 0;
    globalThis.fetch = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
      if (init?.method !== 'DELETE') return Response.json({ saves: [] });
      if (status === 0) throw new TypeError('Failed to fetch');
      return Response.json({ error: 'unauthorized' }, { status });
    }) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await flush();
    await act(async () => button('Delete account').click());
    for (const step of steps) {
      if (step === 'refresh') await act(async () => button('Refresh').click());
      else { status = step; await act(async () => button('Delete permanently').click()); }
      await flush();
    }
    expect(host.querySelector('#account-email-input')).toBeTruthy();
    expect(host.querySelector('[role="alert"]')!.textContent).toBe(says);
    // Signing in again starts clean: the question is not still open.
    await act(async () => signIn());
    await flush();
    expect(button('Delete account')).toBeTruthy();
    expect(button('Delete permanently')).toBeUndefined();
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
    await flush();
    answerList();
    await flush();
    expect(host.textContent).toContain('No synced games yet.');
    await act(async () => button('Delete permanently').click());
    await flush();
    expect(host.querySelector('[role="alert"]')!.textContent).toBe('You have been signed out. Your account may already be deleted.');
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
    expect(host.querySelector('.account-status')!.textContent).toBe('Syncing…');
    answer();
    await flush();
    expect(host.querySelector('.account-status')!.textContent).toBe('1 game not synced');
    expect(host.querySelector('[data-testid="import-local-save"]')!.textContent).toContain('Turn 7 on this device');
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
    await flush();
    expect(host.querySelector('[data-testid="import-local-save"]')).toBeNull();
    await act(async () => { await uploadCloudSave(turn); });
    await flush();
    expect(host.querySelector('[data-testid="import-local-save"]')!.textContent).toContain('Turn 9 on this device');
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

  it('takes the "not synced yet" row away once a refresh finds the account has that turn', async () => {
    await keepRemovedGame();
    let saves: unknown[] = [];
    globalThis.fetch = vi.fn(async () => Response.json({ saves })) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await flush();
    expect(host.querySelector('[data-testid="import-local-save"]')!.textContent).toContain('Turn 9 on this device');
    saves = [synced(9)];
    await act(async () => [...host.querySelectorAll('button')].find((b) => b.textContent === 'Refresh')!.click());
    await flush();
    expect(host.querySelector('[data-testid="cloud-saves-list"]')!.textContent).toContain('Turn 9');
    expect(host.querySelector('[data-testid="import-local-save"]')).toBeNull();
    expect(host.querySelector('.account-status')!.textContent).toBe('Synced');
  });

  it('takes the "not synced yet" row away when that game is removed with ×', async () => {
    await keepRemovedGame();
    globalThis.fetch = vi.fn(async (_url: RequestInfo | URL, init?: RequestInit) => Response.json(init?.method === 'DELETE' ? { ok: true } : { saves: [synced(4)] })) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await flush();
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
    await flush();
    expect(host.querySelector('[data-testid="import-local-save"]')).toBeNull();
    await act(async () => host.querySelector<HTMLButtonElement>('.account-save-remove')!.click());
    await act(async () => { await new Promise((r) => setTimeout(r, 380)); });
    await act(async () => host.querySelector<HTMLButtonElement>('.account-save-remove')!.click());
    await flush();
    expect(host.querySelector('[data-testid="import-local-save"]')!.textContent).toContain('Turn 4 on this device');
    expect(host.querySelector('.account-status')!.textContent).toBe('1 game not synced');
  });

  it('keeps the Sync button when syncing a game here fails', async () => {
    signIn();
    vi.stubGlobal('indexedDB', new IDBFactory());
    resetAutosaveStoreForTests();
    await writeAutosave({ campaign: 'camp-local', turn: 7, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Rome', text: '{}' });
    globalThis.fetch = vi.fn(async (_url: RequestInfo | URL, init?: RequestInit) => init?.method === 'PUT'
      ? new Response(null, { status: 503 }) : Response.json({ saves: [] })) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await flush();
    await act(async () => host.querySelector<HTMLButtonElement>('[data-testid="import-local-save"] button')!.click());
    await flush();
    expect(host.textContent).toContain('Could not sync this game right now');
    expect(host.querySelector('[data-testid="import-local-save"] button')).not.toBeNull();
  });

  it('asks about deleting the account on the safe choice, and drops the question when a refresh signs out', async () => {
    signIn();
    let status = 200;
    globalThis.fetch = vi.fn(async () => Response.json({ saves: [{ campaignId: 'camp-1', turn: 18, savedAt: '2026-12-13T12:00:00.000Z', label: 'Player', faction: 'Athens', rulesVersion: 148, sizeBytes: 1024, updatedAt: 1 }] }, { status })) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await flush();
    await act(async () => host.querySelector<HTMLButtonElement>('.account-save-remove')!.click());
    expect(host.querySelector('.account-save-row.armed')).toBeTruthy();
    await act(async () => button('Delete account').click());
    // One red question at a time.
    expect(host.querySelector('.account-save-row.armed')).toBeNull();
    expect(document.activeElement).toBe(button('Cancel'));
    status = 401;
    await act(async () => button('Refresh').click());
    await flush();
    expect(host.querySelector('#account-email-input')).toBeTruthy();
    status = 200;
    await act(async () => signIn());
    await flush();
    expect(button('Delete permanently')).toBeUndefined();
  });

  it('says "Tap" on a touch tablet', async () => {
    signIn();
    vi.stubGlobal('matchMedia', (query: string) => ({ matches: query.includes('coarse'), addEventListener() {}, removeEventListener() {} }));
    globalThis.fetch = vi.fn(async () => Response.json({}, { status: 503 })) as unknown as typeof fetch;
    await act(async () => root.render(<AccountDialog onClose={vi.fn()} />));
    await flush();
    expect(host.textContent).toContain('Tap Refresh to try again.');
    expect(host.textContent).not.toContain('Click');
  });
});
