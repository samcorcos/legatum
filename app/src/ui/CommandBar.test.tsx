// @vitest-environment happy-dom
import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

vi.hoisted(() => {
  vi.stubEnv('VITE_LEGATUM_MAP_PREVIEW', '1');
  Object.defineProperty(navigator, 'gpu', { value: {}, configurable: true });
});
import { useSound } from '../feel';
import { useMapDisplay } from '../platform/mapDisplay';
import { useGame } from '../store';
import { citiesFixture } from '../test/citiesFixture';
import { viewFromFixture } from '../test/fixtureEngine';
import { CommandBar } from './CommandBar';

const close = vi.fn(), menu = vi.fn();
beforeEach(() => {
  close.mockClear();
  menu.mockClear();
  useMapDisplay.setState({ enabled: false });
  useSound.getState().update({ muted: false });
  useGame.setState({ ...useGame.getInitialState(), views: [viewFromFixture(citiesFixture(), 0)], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });
  render(<CommandBar close={close} menu={menu} sidebar={vi.fn()} />);
});
afterEach(cleanup);
const search = async (text: string) => {
  const input = screen.getByRole('combobox');
  await userEvent.clear(input);
  await userEvent.type(input, text);
};
const first = () => screen.getAllByRole('option')[0];

it('switches between the 2D and 3D map and closes', async () => {
  await search('3d');
  expect(first().textContent).toContain('Switch to the 3D map');
  await userEvent.keyboard('{Enter}');
  expect(useMapDisplay.getState().enabled).toBe(true);
  expect(close).toHaveBeenCalledOnce();
  await search('3d');
  expect(first().textContent).toContain('Switch to the 2D map');
});

it('changes an on/off setting in place, leaving the bar and the screen behind it open', async () => {
  useGame.setState({ citiesOpen: true });
  await search('sound');
  expect(first().textContent).toContain('Turn off sound');
  await userEvent.keyboard('{Enter}');
  expect(useSound.getState().muted).toBe(true);
  expect(first().textContent).toContain('Turn on sound');
  expect(close).not.toHaveBeenCalled();
  expect(useGame.getState().citiesOpen).toBe(true);
});

it('lists Settings first, then its switches', async () => {
  await search('settings');
  expect(first().textContent).toContain('Settings');
  expect(screen.queryByText('Turn off the advisor')).not.toBeNull();
  await userEvent.keyboard('{Enter}');
  expect(menu).toHaveBeenCalledWith('settings');
});

it('keeps a changed setting under the highlight, so Enter again changes it back', async () => {
  const selected = () => screen.getByRole('option', { selected: true }).textContent;
  for (const query of ['turn off', 'turn on']) {
    await search(query);
    const before = selected();
    await userEvent.keyboard('{Enter}');
    expect(selected()).not.toBe(before);
    await userEvent.keyboard('{Enter}');
    expect(selected()).toBe(before);
  }
});

it('selects a clicked setting', async () => {
  await search('settings');
  await userEvent.click(screen.getByText('Turn off sound'));
  expect(screen.getByRole('option', { selected: true }).textContent).toContain('Turn on sound');
});
