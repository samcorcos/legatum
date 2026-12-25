// @vitest-environment happy-dom
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { GameClient } from '../client';
import { loadFromFile } from '../platform/files';
import { RULES } from '../data';
import { listAutosaves, type AutosaveRecord } from '../platform/autosaveStore';
import { currentCampaign, needsOnlineHost, useGame } from '../store';
import type { PlayerView } from '../types';
import { GameMenu } from './GameMenu';

vi.mock('../platform/files', () => ({ loadFromFile: vi.fn(), saveToFile: vi.fn() }));
vi.mock('../platform/autosaveStore', async (original) => ({
  ...(await original<typeof import('../platform/autosaveStore')>()), listAutosaves: vi.fn(async () => []),
}));

const file = { format: 'legatum-save', version: 1, client: 'wasm', savedAt: '2026-12-24T10:00:00.000Z', turn: 3, names: ['Ann'], game: '{}' };
const loadSave = vi.fn(async () => undefined);
beforeEach(() => {
  loadSave.mockClear();
  vi.mocked(loadFromFile).mockResolvedValue(JSON.stringify(file));
  vi.mocked(listAutosaves).mockResolvedValue([]);
  HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement) { this.setAttribute('open', ''); };
  const views = [{ turn: 9, me: 0, players: [{ id: 0, name: 'Ann', faction: 'Rome' }] }] as unknown as PlayerView[];
  useGame.setState({ client: { kind: 'wasm' } as GameClient, views, seat: 0, loadSave });
});
afterEach(() => useGame.setState(useGame.getInitialState(), true));

const pickFile = () => {
  fireEvent.click(screen.getByRole('button', { name: 'Menu' }));
  fireEvent.click(screen.getByRole('button', { name: 'Load from file…' }));
};
const watch = () => useGame.setState((s) => ({ observer: { ...s.observer, active: true } }));

it('asks before a file replaces the game being played, and Go back keeps it', async () => {
  const { unmount } = render(<GameMenu />);
  pickFile();
  const dialog = await screen.findByTestId('replace-game');
  expect(dialog.textContent).toContain('Replace this game?');
  expect(dialog.textContent).toContain('Loading this file replaces this game: Rome, turn 9.');
  expect(dialog.textContent).toContain('To keep it, choose Go back, then Menu\u00a0→\u00a0Save\u00a0to\u00a0file.');
  expect(document.activeElement?.textContent).toBe('Go back');
  fireEvent.click(screen.getByText('Go back'));
  expect(screen.queryByTestId('replace-game')).toBeNull();
  expect(loadSave).not.toHaveBeenCalled();
  pickFile();
  fireEvent.click(await screen.findByText('Load the file'));
  expect(screen.queryByTestId('replace-game')).toBeNull();
  expect(loadSave).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ turn: 3 }), true);
  unmount();
});

it('watching AI empires, asks about the game saved here, not the one on screen', async () => {
  watch();
  vi.mocked(listAutosaves).mockResolvedValue([{ faction: 'Egypt', label: 'Ann', turn: 41 } as AutosaveRecord]);
  const { unmount } = render(<GameMenu />);
  pickFile();
  expect((await screen.findByTestId('replace-game')).textContent).toContain('You have a saved game: Egypt, turn 41. Loading this file replaces it.');
  expect(screen.getByTestId('replace-game').textContent).toContain('To keep it, choose Go back, open it from the title screen, then Menu\u00a0→\u00a0Save\u00a0to\u00a0file.');
  expect(loadSave).not.toHaveBeenCalled();
  unmount();
});

it('watching AI empires with nothing saved, loads at once', async () => {
  watch();
  const { unmount } = render(<GameMenu />);
  pickFile();
  await waitFor(() => expect(loadSave).toHaveBeenCalledOnce());
  expect(screen.queryByTestId('replace-game')).toBeNull();
  unmount();
});

it('a file of a watched game replaces nothing, so it opens at once, unless its older rules would save it', async () => {
  const watched = (save_version: number) => JSON.stringify({ ...file, game: JSON.stringify({ save_version, players: [{ is_human: false }, { is_human: false }] }) });
  vi.mocked(loadFromFile).mockResolvedValue(watched(RULES.saveVersion));
  vi.mocked(listAutosaves).mockResolvedValue([{ campaign: currentCampaign(), turn: 9 } as AutosaveRecord]);
  const { unmount } = render(<GameMenu />);
  pickFile();
  await waitFor(() => expect(loadSave).toHaveBeenCalledOnce());
  expect(screen.queryByTestId('replace-game')).toBeNull();
  vi.mocked(loadFromFile).mockResolvedValue(watched(RULES.saveVersion - 1));
  pickFile();
  expect(await screen.findByTestId('replace-game')).toBeTruthy();
  expect(loadSave).toHaveBeenCalledOnce();
  unmount();
});

it('a file of a watched game asks when the turn being played could not be saved', async () => {
  vi.mocked(loadFromFile).mockResolvedValue(JSON.stringify({ ...file, game: JSON.stringify({ save_version: RULES.saveVersion, players: [{ is_human: false }] }) }));
  vi.mocked(listAutosaves).mockResolvedValue([{ campaign: currentCampaign(), turn: 8 } as AutosaveRecord]);
  const { unmount } = render(<GameMenu />);
  pickFile();
  expect((await screen.findByTestId('replace-game')).textContent).toContain('Loading this file replaces this game: Rome, turn 9.');
  expect(loadSave).not.toHaveBeenCalled();
  unmount();
});

it('a watched game is not said to be saved, and offers no earlier turns', () => {
  const { unmount } = render(<GameMenu />);
  fireEvent.click(screen.getByRole('button', { name: 'Menu' }));
  expect(screen.getByText('Saved each turn')).toBeTruthy();
  expect(screen.getByText('Load an earlier turn…')).toBeTruthy();
  act(watch);
  expect(screen.getByText('Not saved automatically')).toBeTruthy();
  expect(screen.queryByText('Saved each turn')).toBeNull();
  expect(screen.queryByText('Load an earlier turn…')).toBeNull();
  unmount();
});

it('a file with other players goes straight to its refusal, unless older rules may still open it', async () => {
  const twoPlayers = (save_version: number) => JSON.stringify({ save_version, players: [{ is_human: true }, { is_human: true }] });
  const game = twoPlayers(RULES.saveVersion);
  expect(needsOnlineHost({ game })).toBe(true);
  vi.mocked(loadFromFile).mockResolvedValue(JSON.stringify({ ...file, game }));
  const { unmount } = render(<GameMenu />);
  pickFile();
  await waitFor(() => expect(loadSave).toHaveBeenCalledOnce());
  expect(screen.queryByTestId('replace-game')).toBeNull();
  vi.mocked(loadFromFile).mockResolvedValue(JSON.stringify({ ...file, game: twoPlayers(RULES.saveVersion - 1) }));
  pickFile();
  expect(await screen.findByTestId('replace-game')).toBeTruthy();
  expect(loadSave).toHaveBeenCalledOnce();
  unmount();
});
