// @vitest-environment happy-dom
import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { useGame } from '../store';
import { useAdvisor } from './advisorModel';
import { GameMenu } from './GameMenu';
import { useGuide } from './guideState';

let owner: string | null = 'me';
vi.mock('../platform/accounts', async (original) => ({
  ...(await original<typeof import('../platform/accounts')>()),
  accountsEnabled: () => true,
  useAccount: () => ({ session: { account: { id: 'me', email: 'a@example.com' } }, syncState: 'synced', cloudSaves: [] }),
  getCampaignOwner: () => owner,
}));

afterEach(() => useGame.setState(useGame.getInitialState(), true));

it('does not offer to change the last game’s advisor while watching an AI game', () => {
  const prior = useAdvisor.getState();
  useAdvisor.setState({ enabled: false, gameKey: 'campaign:prior' });
  useGame.setState({ observer: { ...useGame.getState().observer, active: true } });
  const { unmount } = render(<GameMenu />);
  fireEvent.click(screen.getByRole('button', { name: 'Menu' }));
  fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
  expect(screen.getByRole('dialog', { name: 'Settings' })).toBeTruthy();
  expect(screen.queryByLabelText('Show the advisor in this game')).toBeNull();
  expect(useAdvisor.getState()).toMatchObject({ enabled: false, gameKey: 'campaign:prior' });
  unmount();
  useAdvisor.setState(prior);
});

it.each([
  ['me', 'Account · Synced', 'Saved and synced each turn'],
  [null, 'Account', 'Saved each turn · not synced'],
])('says "Synced" only when the account keeps this game (owner %s)', (who, row, foot) => {
  owner = who;
  const { container, unmount } = render(<GameMenu />);
  fireEvent.click(screen.getByRole('button', { name: 'Menu' }));
  expect(screen.getByRole('button', { name: row })).toBeTruthy();
  expect(container.querySelector('.menu-foot')!.textContent).toBe(foot);
  unmount();
});

it.each([
  ['Settings', 'a key', 0, 'Menu'],
  ['Account', 'a key', 0, 'Menu'],
  // After a click the map takes the keys, so Return plays on instead of opening the menu again.
  ['Settings', 'a click', 1, 'Map'],
  ['Account', 'a click', 1, 'Map'],
])('%s opened with %s gives the focus back to the right place', (row, _how, detail, back) => {
  owner = null;
  // A browser gives the focus back to whatever held it when the dialog opened; happy-dom doesn't, so read that here.
  const heldBy: (string | null | undefined)[] = [];
  const showModal = vi.spyOn(HTMLDialogElement.prototype, 'showModal').mockImplementation(function (this: HTMLDialogElement) {
    heldBy.push(document.activeElement?.getAttribute('aria-label'));
    this.setAttribute('open', '');
  });
  const { container, unmount } = render(<><div data-game-map="" tabIndex={0} aria-label="Map" /><GameMenu /></>);
  fireEvent.click(screen.getByRole('button', { name: 'Menu' }));
  fireEvent.click(screen.getByRole('button', { name: row }), { detail });
  expect(heldBy).toEqual([back]);
  // The advisor's card stays away while any of the menu's windows is open.
  expect(container.querySelector('dialog')!.hasAttribute('data-game-overlay')).toBe(true);
  unmount();
  showModal.mockRestore();
});

it.each([
  ['How to Play (?)', 'a key', 0, 'Menu'],
  ['Research', 'a key', 0, 'Menu'],
  ['How to Play (?)', 'a click', 1, 'Map'],
  ['Research', 'a click', 1, 'Map'],
])('%s opened with %s leaves the focus where closing it should put it', (row, _how, detail, back) => {
  useGame.setState((s) => ({ observer: { ...s.observer, active: true, perspective: 'god' } }));
  const { unmount } = render(<><div data-game-map="" tabIndex={0} aria-label="Map" /><GameMenu /></>);
  fireEvent.click(screen.getByRole('button', { name: 'Menu' }));
  fireEvent.click(screen.getByRole('button', { name: row }), { detail });
  // Both windows are mounted elsewhere, so what has the focus now is what they will give it back to.
  expect(document.activeElement?.getAttribute('aria-label')).toBe(back);
  expect(useGuide.getState().open || useGame.getState().techOpen).toBe(true);
  useGuide.getState().close();
  unmount();
});

it('keeps Settings dialog open when focus blurs outside .menu while using a single openDialog union (#3256)', () => {
  owner = null;
  const showModal = vi.spyOn(HTMLDialogElement.prototype, 'showModal').mockImplementation(function (this: HTMLDialogElement) {
    this.setAttribute('open', '');
  });
  const { container, unmount } = render(<><button type="button" data-testid="outside">Outside</button><GameMenu /></>);
  fireEvent.click(screen.getByRole('button', { name: 'Menu' }));
  expect(container.querySelector('#game-menu')).not.toBeNull();
  fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
  // Menu popover closed atomically and Settings dialog opened.
  expect(container.querySelector('#game-menu')).toBeNull();
  expect(container.querySelector('dialog')).not.toBeNull();
  // Moving focus to an element outside .menu must NOT close the Settings dialog.
  const menu = container.querySelector('.menu')!;
  fireEvent.blur(menu, { relatedTarget: screen.getByTestId('outside') });
  expect(container.querySelector('dialog')).not.toBeNull();
  unmount();
  showModal.mockRestore();
});
