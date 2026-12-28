// @vitest-environment happy-dom
import { act } from 'react';
import { cleanup, render } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { RemoteClient } from '../../remote';
import { useGame } from '../../store';
import { FixtureClient } from '../../test/fixtureEngine';
import type { PlayerView } from '../../types';
import { CommandCluster, resolveCommandPlaque } from './CommandCluster';

let view: PlayerView;

beforeEach(async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('4545', 'Athens', 'India', 'Ada', 'Bo'));
  view = client.view(0);
  act(() => {
    useGame.setState(useGame.getInitialState(), true);
    useGame.setState({ client, views: [view], seat: 0, humans: [view.me], orders: [[]], errors: [[]], ready: [false] });
  });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe('resolveCommandPlaque', () => {
  const base = {
    finished: false,
    hasHistory: true,
    eliminated: false,
    canAdvance: true,
    ready: false,
    busy: false,
    resolvingToEnd: false,
    disconnected: false,
    net: null,
    waitingOn: 1,
    solo: false,
    next: null,
    wrap: false,
  };

  it('disables Keep planning when disconnected even if net is not passed', () => {
    const plaque = resolveCommandPlaque({ ...base, ready: true, disconnected: true });
    expect(plaque).toEqual({ kind: 'ready', waitingOn: 1, disabled: true });
  });

  it('holds the turn plaque when remote connection is not open while ready', () => {
    const plaque = resolveCommandPlaque({
      ...base,
      ready: true,
      disconnected: true,
      net: { conn: 'closed', credentialRejected: false },
    });
    expect(plaque).toEqual({ kind: 'connection-held', label: 'Disconnected' });
  });

  it('enables Keep planning when ready and connected', () => {
    const plaque = resolveCommandPlaque({
      ...base,
      ready: true,
      disconnected: false,
      net: { conn: 'open', credentialRejected: false },
    });
    expect(plaque).toEqual({ kind: 'ready', waitingOn: 1, disabled: false });
  });
});

describe('CommandCluster', () => {
  it('hides the decision badge and pending decision count when the game is finished', () => {
    // Active game has pending decisions and shows the alert badge.
    const { rerender } = render(<CommandCluster onOpenTurn={() => {}} />);
    const dock = () => document.querySelector<HTMLElement>('[data-overlay-slot="turn-dock"]')!;
    const turnButton = () => document.querySelector<HTMLButtonElement>('.m-turn')!;
    expect(Number(dock().dataset.pendingDecisions)).toBeGreaterThan(0);
    expect(turnButton().querySelector('.m-badge')).not.toBeNull();

    // Once the game is finished, badge and pending count disappear even if units/cities have no orders.
    const finishedView: PlayerView = { ...view, finished: true, winner: view.team };
    act(() => { useGame.setState({ views: [finishedView] }); });
    rerender(<CommandCluster onOpenTurn={() => {}} />);
    expect(dock().dataset.pendingDecisions).toBe('0');
    expect(turnButton().querySelector('.m-badge')).toBeNull();
    expect(turnButton().getAttribute('aria-label')).not.toContain('still need you');
  });

  it('disables Keep planning / turn action when disconnected in an online game', () => {
    const remote = new RemoteClient(0, 'Ada');
    act(() => {
      useGame.setState({
        client: remote,
        ready: [true],
        net: {
          status: { mode: 'server', has_game: true, turn: view.turn, seats: [], is_local: false },
          seats: [
            { seat: 0, player: 0, name: 'Ada', faction: 'Athens', ready: true, connected: true, orders: 0 },
            { seat: 1, player: 1, name: 'Bo', faction: 'India', ready: false, connected: true, orders: 0 },
          ],
          mySeat: 0,
          conn: 'open',
        },
      });
    });
    const { rerender } = render(<CommandCluster onOpenTurn={() => {}} />);
    const nextButton = () => document.querySelector<HTMLButtonElement>('.m-next')!;
    expect(nextButton().textContent).toContain('Keep planning');
    expect(nextButton().disabled).toBe(false);

    act(() => {
      useGame.setState((s) => ({ net: s.net ? { ...s.net, conn: 'closed' } : null }));
    });
    rerender(<CommandCluster onOpenTurn={() => {}} />);
    expect(nextButton().disabled).toBe(true);
  });
});
