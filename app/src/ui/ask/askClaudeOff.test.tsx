// @vitest-environment happy-dom
import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { citiesFixture } from '../../test/citiesFixture';
import { viewFromFixture } from '../../test/fixtureEngine';

beforeEach(() => { vi.resetModules(); localStorage.clear(); localStorage.setItem('legatum.askClaude', 'on'); });
afterEach(() => { cleanup(); vi.unstubAllEnvs(); vi.unstubAllGlobals(); });

// An installed app would keep the address until its next update, so it never has one.
it.each([['a build with no address', '', {}], ['the desktop app', 'https://ask.example', { legatumDesktop: { platform: 'linux' } }],
  ['the iPhone app', 'https://ask.example', { Capacitor: { isNativePlatform: () => true, getPlatform: () => 'ios' } }]])(
  '%s offers no Claude and sends nothing', async (_, url, bridge: Record<string, unknown>) => {
    vi.stubEnv('VITE_LEGATUM_ASK_URL', url);
    for (const [name, value] of Object.entries(bridge)) vi.stubGlobal(name, value);
    const fetched = vi.fn();
    vi.stubGlobal('fetch', fetched);
    const { useGame } = await import('../../store');
    const { CommandBar } = await import('../CommandBar');
    const { AskSettings } = await import('./AskSettings');
    useGame.setState({ ...useGame.getInitialState(), views: [viewFromFixture(citiesFixture(), 0)], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });
    const settings = render(<AskSettings />);
    expect(settings.container.textContent).toBe('');
    render(<CommandBar close={vi.fn()} places={{ menu: vi.fn(), sidebar: vi.fn() }} />);
    const input = screen.getByRole('combobox');
    await userEvent.type(input, 'claude');
    expect(screen.queryByRole('option', { name: /Claude/ })).toBeNull();
    await userEvent.clear(input);
    await userEvent.type(input, 'how do my units heal?');
    expect(screen.queryByRole('option', { name: /Claude/ })).toBeNull();
    await userEvent.keyboard('{Enter}');
    expect(screen.getByRole('status').textContent).toContain('Leave the unit alone');
    expect(fetched).not.toHaveBeenCalled();
  }, 30_000); // Each case loads the whole bar afresh, which a busy machine does slowly.
