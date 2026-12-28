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
  render(<CommandBar close={close} places={{ menu, sidebar: vi.fn() }} />);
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

it('answers a typed question, then its follow-ups, without giving an order', async () => {
  await search('what units are good for attacking cities?');
  expect(first().textContent).toContain('attacking cities');
  await userEvent.keyboard('{Enter}');
  expect(screen.getByRole('status').textContent).toContain('half damage');
  expect((screen.getByRole('combobox') as HTMLInputElement).value).toBe('');
  await userEvent.click(screen.getByRole('option', { name: /capture a city/ }));
  expect(screen.getByRole('status').textContent).toContain('health is 0');
  expect(close).not.toHaveBeenCalled();
  await userEvent.keyboard('{Backspace}');
  expect(screen.getByRole('status').textContent).toBe('');
  expect(useGame.getState().orders).toEqual([[]]);
});

it('says when it has no answer and offers questions it can answer', async () => {
  await search('who was napoleon?');
  expect(screen.getByRole('status').textContent).toContain('don’t know');
  expect(screen.getAllByRole('option').length).toBeGreaterThan(1);
  // Enter does not pick one of them for you; the arrows do.
  await userEvent.keyboard('{Enter}');
  expect(screen.getByRole('status').textContent).toContain('don’t know');
  await userEvent.keyboard('{ArrowDown}{Enter}');
  expect(screen.getByRole('status').textContent).not.toContain('don’t know');
});

it('explains a named thing first when asked what it is, and answers other questions first', async () => {
  for (const query of ['what is siege?', 'what are the Archers']) {
    await search(query);
    expect(first().textContent, query).not.toContain('Ask');
  }
  await search('what is siege?');
  expect(first().textContent).toContain('SiegeCombat');
  expect(screen.getByText('What units are good for attacking cities?')).toBeTruthy();
  await search('how do I heal my units');
  expect(first().textContent).toContain('How do I heal my units?');
});
