// @vitest-environment happy-dom
import { IDBFactory } from 'fake-indexeddb';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useGame } from '../store';
import { EarlierTurnDialog } from './EarlierTurnDialog';
import * as earlierTurnsMod from '../earlierTurns';
import { resetAutosaveStoreForTests, writeAutosave } from '../platform/autosaveStore';

let host: HTMLDivElement;
let root: Root;
const items = new Map<string, string>();
beforeEach(() => {
  resetAutosaveStoreForTests();
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('indexedDB', new IDBFactory());
  vi.stubGlobal('localStorage', { getItem: (k: string) => items.get(k) ?? null, setItem: (k: string, v: string) => items.set(k, v), removeItem: (k: string) => items.delete(k) });
  HTMLDialogElement.prototype.showModal ??= function showModal(this: HTMLDialogElement) { this.setAttribute('open', ''); };
  HTMLDialogElement.prototype.close ??= function close(this: HTMLDialogElement) { this.removeAttribute('open'); };
  useGame.setState(useGame.getInitialState(), true);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => {
  act(() => root.unmount());
  host.remove();
  vi.unstubAllGlobals();
});

const save = (turn: number) => JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', savedAt: new Date(Date.UTC(2026, 10, 22, 10, turn)).toISOString(), turn, names: ['Ann'], game: '{}' });

it('lists the earlier kept turns, newest first, and goes back to the one chosen', async () => {
  for (let turn = 1; turn <= 5; turn++) await writeAutosave({ campaign: 'g', turn, savedAt: new Date(Date.UTC(2026, 10, 22, 10, turn)).toISOString(), label: 'Ann', text: save(turn) });
  const rewindTo = vi.fn(async () => undefined);
  useGame.setState({ rewindTo });
  const onClose = vi.fn();
  await act(async () => root.render(<EarlierTurnDialog campaign="g" current={5} onClose={onClose} />));
  await vi.waitFor(() => expect(host.querySelectorAll('.earlier-turn-row')).toHaveLength(4));
  expect([...host.querySelectorAll('.earlier-turn-name')].map((n) => n.textContent)).toEqual(['Turn 4', 'Turn 3', 'Turn 2', 'Turn 1']);
  // The advisor's card hides while this is open (Advisor.tsx looks for this mark), so none of it shows behind the dialog.
  expect(host.querySelector('dialog')!.matches('[data-game-overlay]:not([data-dismissible])')).toBe(true);
  const primary = () => host.querySelector<HTMLButtonElement>('.btn.primary')!;
  expect(primary().textContent).toBe('Go back to turn 4');
  const forecast = () => host.querySelector('.earlier-turn-forecast')!.textContent;
  expect(forecast()).toBe('Turn 4 is played again. What you did in it is lost.');
  // Orders already given this turn go too, whichever seat on this screen gave them.
  await act(async () => useGame.setState({ orders: [[], [{ type: 'SkipUnit', unit: 1 }]] }));
  expect(forecast()).toBe('Turn 4 is played again. What you did in it, and your orders this turn, are lost.');
  await act(async () => useGame.setState({ orders: [[], []] }));
  expect(forecast()).toBe('Turn 4 is played again. What you did in it is lost.');
  // Turn 2 is gzipped in storage: it still opens.
  await act(async () => host.querySelectorAll<HTMLInputElement>('.earlier-turn-row input')[2].click());
  expect(primary().textContent).toBe('Go back to turn 2');
  expect(forecast()).toBe('Turns 2 to 4 are played again. What you did in them is lost.');
  await act(async () => primary().click());
  await vi.waitFor(() => expect(rewindTo).toHaveBeenCalledOnce());
  expect(rewindTo.mock.calls[0]).toMatchObject(['g', { turn: 2 }]);
  expect(onClose).toHaveBeenCalled();
});

it('says so when no earlier turn is kept, with Cancel as the only action', async () => {
  await act(async () => root.render(<EarlierTurnDialog campaign="none" current={3} onClose={() => {}} />));
  await vi.waitFor(() => expect(host.textContent).toContain('No earlier turn is saved yet.'));
  expect([...host.querySelectorAll('button')].map((b) => b.textContent)).toEqual(['Cancel']);
});

it('catches rejections from openEarlierTurn/rewindTo without locking the modal or leaking raw error text (#3256)', async () => {
  await writeAutosave({ campaign: 'g', turn: 2, savedAt: new Date(Date.UTC(2026, 10, 22, 10, 2)).toISOString(), label: 'Ann', text: save(2) });
  const rewindTo = vi.fn(async () => { throw new Error('disk failure'); });
  useGame.setState({ rewindTo });
  const onClose = vi.fn();
  await act(async () => root.render(<EarlierTurnDialog campaign="g" current={5} onClose={onClose} />));
  await vi.waitFor(() => expect(host.querySelectorAll('.earlier-turn-row')).toHaveLength(1));

  const primary = () => host.querySelector<HTMLButtonElement>('.btn.primary')!;
  const cancelBtn = () => [...host.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent === 'Cancel')!;
  await act(async () => primary().click());

  await vi.waitFor(() => expect(host.querySelector('.earlier-turn-problem')?.textContent).toBe('Could not open that turn. Try again or choose another turn.'));
  expect(host.querySelector('.earlier-turn-problem')?.textContent).not.toContain('disk failure');
  expect(host.querySelector('dialog')?.getAttribute('data-phase')).toBe('ready');
  expect(primary().disabled).toBe(false);
  expect(cancelBtn().disabled).toBe(false);
  expect(onClose).not.toHaveBeenCalled();

  // Cancel works after recovering from the rejection.
  await act(async () => cancelBtn().click());
  expect(onClose).toHaveBeenCalledOnce();
});

it('surfaces plain-language load errors when reading earlier turns rejects and leaves Cancel unlocked (#3256)', async () => {
  const spy = vi.spyOn(earlierTurnsMod, 'earlierTurns').mockRejectedValueOnce(new Error('IDB unavailable'));
  const onClose = vi.fn();
  await act(async () => root.render(<EarlierTurnDialog campaign="g" current={5} onClose={onClose} />));
  await vi.waitFor(() => expect(host.querySelector('.earlier-turn-problem')?.textContent).toBe('Could not read saved turns. Close this window and try again.'));
  expect(host.querySelector('.earlier-turn-problem')?.textContent).not.toContain('IDB unavailable');
  expect(host.querySelector('dialog')?.getAttribute('data-phase')).toBe('load-error');
  const cancelBtn = host.querySelector<HTMLButtonElement>('button')!;
  expect(cancelBtn.textContent).toBe('Cancel');
  expect(cancelBtn.disabled).toBe(false);
  await act(async () => cancelBtn.click());
  expect(onClose).toHaveBeenCalledOnce();
  spy.mockRestore();
});

it('keeps the picker locked and closes once when rewind publishes the target turn before resolving (#3256)', async () => {
  for (let turn = 1; turn <= 5; turn++) await writeAutosave({ campaign: 'g', turn, savedAt: new Date(Date.UTC(2026, 10, 22, 10, turn)).toISOString(), label: 'Ann', text: save(turn) });
  let resolveRewind!: () => void;
  const rewindTo = vi.fn(() => new Promise<void>((resolve) => { resolveRewind = resolve; }));
  useGame.setState({ rewindTo });
  const listSpy = vi.spyOn(earlierTurnsMod, 'earlierTurns');
  const onClose = vi.fn();

  await act(async () => root.render(<EarlierTurnDialog campaign="g" current={5} onClose={onClose} />));
  await vi.waitFor(() => expect(host.querySelectorAll('.earlier-turn-row')).toHaveLength(4));
  expect(listSpy).toHaveBeenCalledTimes(1);

  // Choose Turn 2 and begin rewinding.
  await act(async () => host.querySelectorAll<HTMLInputElement>('.earlier-turn-row input')[2].click());
  const primary = () => host.querySelector<HTMLButtonElement>('.btn.primary')!;
  const cancelBtn = () => [...host.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent === 'Cancel')!;
  await act(async () => primary().click());
  await vi.waitFor(() => expect(rewindTo).toHaveBeenCalledOnce());
  expect(host.querySelector('dialog')?.getAttribute('data-phase')).toBe('opening');
  expect(primary().disabled).toBe(true);
  expect(cancelBtn().disabled).toBe(true);

  // Simulate store.afterLoad publishing turn 2 and React flushing effects before openEarlierTurn resolves.
  await act(async () => root.render(<EarlierTurnDialog campaign="g" current={2} onClose={onClose} />));
  expect(listSpy).toHaveBeenCalledTimes(1);
  expect(host.querySelector('dialog')?.getAttribute('data-phase')).toBe('opening');
  expect(primary().disabled).toBe(true);
  expect(cancelBtn().disabled).toBe(true);
  expect(onClose).not.toHaveBeenCalled();

  // Resolving the rewind closes the dialog once.
  await act(async () => {
    resolveRewind();
    await Promise.resolve();
  });
  await vi.waitFor(() => expect(onClose).toHaveBeenCalledOnce());
  listSpy.mockRestore();
});

it('ignores a stale open request that resolves after switching campaigns (#3256)', async () => {
  for (let turn = 1; turn <= 5; turn++) await writeAutosave({ campaign: 'g', turn, savedAt: new Date(Date.UTC(2026, 10, 22, 10, turn)).toISOString(), label: 'Ann', text: save(turn) });
  let resolveRewind!: () => void;
  const rewindTo = vi.fn(() => new Promise<void>((resolve) => { resolveRewind = resolve; }));
  useGame.setState({ rewindTo });
  const onClose = vi.fn();

  await act(async () => root.render(<EarlierTurnDialog campaign="g" current={5} onClose={onClose} />));
  await vi.waitFor(() => expect(host.querySelectorAll('.earlier-turn-row')).toHaveLength(4));

  // Choose Turn 2 on campaign 'g' and start opening.
  await act(async () => host.querySelectorAll<HTMLInputElement>('.earlier-turn-row input')[2].click());
  await act(async () => host.querySelector<HTMLButtonElement>('.btn.primary')!.click());
  await vi.waitFor(() => expect(rewindTo).toHaveBeenCalledOnce());
  expect(host.querySelector('dialog')?.getAttribute('data-phase')).toBe('opening');

  // Switch to campaign 'h' (even with current === 2 matching the old targetTurn) while 'g' is still in flight.
  await writeAutosave({ campaign: 'h', turn: 1, savedAt: new Date(Date.UTC(2026, 10, 22, 11, 1)).toISOString(), label: 'Bo', text: save(1) });
  await act(async () => root.render(<EarlierTurnDialog campaign="h" current={2} onClose={onClose} />));
  await vi.waitFor(() => expect([...host.querySelectorAll('.earlier-turn-name')].map((n) => n.textContent)).toEqual(['Turn 1']));
  expect(host.querySelector('dialog')?.getAttribute('data-phase')).toBe('ready');

  // Stale request from campaign 'g' resolves: must neither close nor overwrite campaign 'h'.
  await act(async () => {
    resolveRewind();
    await Promise.resolve();
  });
  expect(onClose).not.toHaveBeenCalled();
  expect(host.querySelector('dialog')?.getAttribute('data-phase')).toBe('ready');
  expect([...host.querySelectorAll('.earlier-turn-name')].map((n) => n.textContent)).toEqual(['Turn 1']);
  expect(host.querySelector('.earlier-turn-problem')).toBeNull();
});
