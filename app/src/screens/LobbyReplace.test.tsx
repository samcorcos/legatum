// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { IDBFactory } from 'fake-indexeddb';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useGame } from '../store';
import { approveFeedback, feedbackAccount, forgetFeedbackAccount, sessionKey } from '../test/feedbackAccount';
import { LobbyScreen } from './LobbyScreen';
import { resetAccountStateForTest, setAccountsUrlForTest } from '../platform/accounts';
import { resetAutosaveStoreForTests, writeAutosave } from '../platform/autosaveStore';

vi.mock('./HexBackdrop', () => ({ HexBackdrop: () => null }));

let host: HTMLDivElement;
let root: Root;
const show = async (el: import('react').ReactElement) => { await act(async () => root.render(el)); await act(async () => { await new Promise((r) => setTimeout(r, 100)); }); };
const press = async (b: HTMLElement) => { await act(async () => b.click()); await act(async () => { await new Promise((r) => setTimeout(r, 300)); }); };
const startGame = vi.fn(async () => {});

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('fetch', vi.fn(async () => new Response('{"message":"offline in tests"}', { status: 503, headers: { 'content-type': 'application/json' } })));
  vi.stubGlobal('indexedDB', new IDBFactory());
  resetAutosaveStoreForTests();
  startGame.mockClear();
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ screen: 'setup', setupMode: 'solo', startGame });
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
  // happy-dom has no modal dialog: open the element the way showModal would.
  HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement) { this.setAttribute('open', ''); };
});
afterEach(() => {
  act(() => root.unmount());
  host.remove();
  vi.unstubAllGlobals();
});

const saveSomething = () => writeAutosave({ campaign: 'old', turn: 42, savedAt: '2026-11-22T10:00:00Z', label: 'Ann & Bo', faction: 'Athens', text: '{}' });
const startButton = () => host.querySelector<HTMLButtonElement>('.lobby-go')!;
const dialog = () => host.querySelector<HTMLDialogElement>('[data-testid="replace-game"]');
const dialogButton = (name: string) => [...dialog()!.querySelectorAll('button')].find((b) => b.textContent === name)!;

it('starts at once when no game is saved', async () => {
  await show(<LobbyScreen />);
  await press(startButton());
  expect(dialog()).toBeNull();
  expect(startGame).toHaveBeenCalledTimes(1);
});

it('asks once before a new game replaces a saved one, with one primary action', async () => {
  await saveSomething();
  await show(<LobbyScreen />);
  await press(startButton());
  expect(startGame).not.toHaveBeenCalled();
  expect(dialog()).not.toBeNull();
  expect(dialog()!.querySelector('h2')!.textContent).toBe('Replace your saved game?');
  expect(dialog()!.textContent).toContain('You have a saved game: Athens, turn 42. Starting a new game replaces it.');
  // The newest save may be a finished game, so the dialog never calls it "in progress".
  expect(dialog()!.textContent).not.toContain('in progress');
  expect(dialog()!.textContent).toContain('To keep it, choose Go back, then Continue, then Menu\u00a0→\u00a0Save\u00a0to\u00a0file.');
  expect(dialog()!.querySelectorAll('.btn.primary')).toHaveLength(1);
  expect(dialogButton('Start new game').classList.contains('primary')).toBe(true);
  expect(document.activeElement).toBe(dialogButton('Go back'));

  await press(dialogButton('Go back'));
  expect(dialog()).toBeNull();
  expect(startGame).not.toHaveBeenCalled();

  await press(startButton());
  await press(dialogButton('Start new game'));
  expect(startGame).toHaveBeenCalledTimes(1);
  expect(dialog()).toBeNull();
});

it('Escape keeps the game', async () => {
  await saveSomething();
  await show(<LobbyScreen />);
  await press(startButton());
  await act(async () => { dialog()!.dispatchEvent(new Event('cancel', { cancelable: true })); });
  expect(dialog()).toBeNull();
  expect(startGame).not.toHaveBeenCalled();
});

it('does not start a game that needs an account once another tab has signed out', async () => {
  const KEY = 'legatum.account.v1';
  localStorage.setItem(KEY, JSON.stringify({ token: 'a'.repeat(64), account: { id: 'me', email: 'me@example.com' } }));
  setAccountsUrlForTest('https://accounts.example');
  resetAccountStateForTest();
  try {
    await saveSomething();
    await show(<LobbyScreen />);
    await press([...host.querySelectorAll<HTMLButtonElement>('[aria-label="Map size"] button')].find((b) => b.textContent!.startsWith('Large'))!);
    await press(startButton());
    expect(dialog()).not.toBeNull();
    localStorage.removeItem(KEY);
    act(() => { window.dispatchEvent(new StorageEvent('storage', { key: KEY })); });
    await press(dialogButton('Start new game'));
    expect(dialog()).toBeNull();
    expect(startGame).not.toHaveBeenCalled();
    expect(host.querySelector('.lobby-dock-status')!.textContent).toContain('Large maps need a free account.');
  } finally {
    localStorage.removeItem(KEY);
    setAccountsUrlForTest(null);
    resetAccountStateForTest();
  }
});

it('does not pass the voice choice to a second approved account before Start', async () => {
  vi.stubGlobal('SpeechRecognition', class {});
  await approveFeedback();
  try {
    await show(<LobbyScreen />);
    await press(host.querySelectorAll<HTMLButtonElement>('[aria-label="Live game feedback"] button')[1]!);
    expect(host.querySelector('[data-testid="live-feedback-note"]')).toBeTruthy();
    const account = feedbackAccount('b');
    vi.stubGlobal('fetch', async () => Response.json({ account }));
    localStorage.setItem(sessionKey, JSON.stringify({ token: 'test-b', account }));
    await act(async () => { window.dispatchEvent(new StorageEvent('storage', { key: sessionKey })); });
    expect(host.querySelector('[aria-label="Live game feedback"]')).toBeTruthy();
    expect(host.querySelector('[data-testid="live-feedback-note"]')).toBeNull();
    await press(startButton());
    expect(startGame).toHaveBeenCalledWith(expect.anything(), { liveFeedback: false });
  } finally { act(() => forgetFeedbackAccount()); }
});
