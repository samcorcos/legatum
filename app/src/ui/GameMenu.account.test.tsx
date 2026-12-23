// @vitest-environment happy-dom
import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { useGame } from '../store';
import { GameMenu } from './GameMenu';

let owner: string | null = 'me';
vi.mock('../platform/accounts', async (original) => ({
  ...(await original<typeof import('../platform/accounts')>()),
  accountsEnabled: () => true,
  useAccount: () => ({ session: { account: { id: 'me', email: 'a@example.com' } }, syncState: 'synced' }),
  getCampaignOwner: () => owner,
}));

afterEach(() => useGame.setState(useGame.getInitialState(), true));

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
