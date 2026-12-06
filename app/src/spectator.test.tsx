// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { finishMomentFilm } from './celebrate/momentFilms';
import { GameOver } from './ui/GameOver';
import { ObserverBar } from './ui/ObserverBar';
import { TopBar } from './ui/TopBar';
import { SeatBar } from './ui/SeatBar';
import { canResolveToEnd, isReadOnlyObserver, useGame, INACTIVE_SPECTATOR } from './store';
import { INACTIVE_OBSERVER } from './observer';
import { FixtureClient } from './test/fixtureEngine';
import { coopVsAiSetup } from './gameSetup';
import type { PlayerView } from './types';

class FakeSocket {
  static OPEN = 1;
  readyState = 0;
  sent: string[] = [];
  onopen: ((ev: unknown) => void) | null = null;
  onmessage: ((ev: { data: unknown }) => void) | null = null;
  onclose: ((ev: unknown) => void) | null = null;
  onerror: ((ev: unknown) => void) | null = null;
  constructor(public url: string) {}
  open() { this.readyState = 1; this.onopen?.({}); }
  send(data: string) { this.sent.push(data); }
  close() { this.readyState = 3; this.onclose?.({}); }
  push(msg: unknown) { this.onmessage?.({ data: JSON.stringify(msg) }); }
}

function makeView(me: number, aliveIds: number[], teamOverrides?: Record<number, number>): PlayerView {
  const client = new FixtureClient();
  void client.newGame(coopVsAiSetup('42', [{ name: 'Host', faction: 'Rome' }, { name: 'Ada', faction: 'Egypt' }], 4));
  const v = client.view(0);
  const players = v.players.map((p) => ({
    ...p,
    alive: aliveIds.includes(p.id),
    team: teamOverrides?.[p.id] ?? p.id,
  }));
  const team = players.find((p) => p.id === me)?.team ?? me;
  return { ...v, me, team, turn: 12, finished: false, players };
}

beforeEach(() => {
  localStorage.clear();
  finishMomentFilm('defeat');
  useGame.setState({
    screen: 'game',
    observer: INACTIVE_OBSERVER,
    spectator: INACTIVE_SPECTATOR,
    defeatDismissed: [],
    eliminationTurns: {},
    eliminationConquerors: {},
    outcomeDismissed: false,
    outcomeStage: 'reveal',
    report: null,
    reportOpen: false,
    busy: null,
    error: null,
  });
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  useGame.getState().leaveOnline();
});

describe('Eliminated spectator experience (Stage 2 of #955)', () => {
  it('shows Defeat Watch/Leave with rank and recorded conqueror, unlocks MP perspective switcher, and preserves nonzero seat identity', () => {
    const sock = new FakeSocket('ws://host/ws');
    vi.stubGlobal('WebSocket', class { constructor() { return sock; } });

    const seat1Eliminated = makeView(1, [0, 2, 3]);
    const empire2View = makeView(2, [0, 2, 3]);
    localStorage.setItem('legatum.lan.seat', JSON.stringify({ seat: 1, name: 'Ada', gameId: 'g1', token: 'tok-1' }));

    act(() => {
      useGame.getState().joinSeat(1, 'Ada');
      sock.open();
      sock.push({
        type: 'welcome',
        seat: 1,
        game_id: 'g1',
        orders: [],
        observer_perspectives: true,
      });
      sock.push({
        type: 'seats',
        seats: [
          { seat: 0, player: 0, name: 'Host', faction: seat1Eliminated.players[0].faction, connected: true, ready: false, orders: 0 },
          { seat: 1, player: 1, name: 'Ada', faction: seat1Eliminated.players[1].faction, connected: true, ready: false, orders: 0 },
        ],
      });
      sock.push({ type: 'view', view: seat1Eliminated, observer: true });
    });

    // Simulate elimination turn + recorded conqueror (player 2).
    act(() => {
      useGame.setState({
        eliminationTurns: { 1: 12 },
        eliminationConquerors: { 1: 2 },
      });
    });

    const { container, getByTestId, queryByTestId } = render(
      <>
        <TopBar />
        <SeatBar />
        <ObserverBar />
        <GameOver />
      </>,
    );

    // 1. Defeat dialog shows rank at elimination, recorded conqueror, Watch and Leave game (MP).
    const dialog = container.querySelector('dialog')!;
    expect(dialog.open).toBe(true);
    expect(dialog.textContent).toContain('Eliminated on turn 12');
    expect(dialog.textContent).toContain('Conquered by');
    expect(dialog.textContent).toContain('at elimination.');
    const buttons = [...dialog.querySelectorAll('button')].map((b) => b.textContent);
    expect(buttons).toEqual(['Watch the rest of the game', 'Leave game']);

    // 2. Click Watch -> dismisses Defeat, shows Spectating · Full map badge and perspective switcher.
    act(() => {
      dialog.querySelector<HTMLButtonElement>('[data-go-primary]')!.click();
    });
    expect(container.querySelector('dialog')).toBeNull();
    expect(getByTestId('obs-god-badge').textContent).toBe('Spectating · Full map');
    expect(getByTestId('spectator-bar')).toBeTruthy();
    const select = getByTestId('spectator-perspective') as HTMLSelectElement;
    expect(select.value).toBe('god');
    expect(select.options[0].textContent).toBe('All Empires (Full Map)');
    // Dead planning chrome is suppressed in SeatBar.
    expect(container.textContent).not.toContain('Pending orders');
    expect(container.textContent).toContain('Room Progress');
    expect(container.textContent).toContain('Observing');

    // 3. Switch perspective to empire 2 -> sends host-authorized observer_perspective message.
    sock.sent.length = 0;
    act(() => {
      fireEvent.change(select, { target: { value: '2' } });
    });
    expect(sock.sent.map((s) => JSON.parse(s))).toContainEqual({
      type: 'observer_perspective',
      perspective: 2,
    });

    // 4. Host replies with empire 2's fogged view -> original seatPlayer (1) stays preserved and read-only!
    act(() => {
      sock.push({ type: 'view', view: empire2View, observer: true, perspective: 2 });
    });
    const state = useGame.getState();
    expect(state.spectator.seatPlayer).toBe(1);
    expect(state.spectator.perspective).toBe(2);
    expect(isReadOnlyObserver(state)).toBe(true);
    expect(queryByTestId('obs-god-badge')).toBeNull();
    expect(getByTestId('obs-seat-badge').textContent).toContain('Viewing ');
  });

  it('keeps team-fog anti-ghosting when a teammate is still alive (no perspective switcher)', () => {
    const sock = new FakeSocket('ws://host/ws');
    vi.stubGlobal('WebSocket', class { constructor() { return sock; } });

    // Seat 0 and Seat 1 share Team 0; Seat 0 is alive, Seat 1 is eliminated -> host keeps observer: false.
    const teamFogView = makeView(1, [0, 2, 3], { 0: 0, 1: 0, 2: 1, 3: 2 });
    localStorage.setItem('legatum.lan.seat', JSON.stringify({ seat: 1, name: 'Ada', gameId: 'g2', token: 'tok-2' }));

    act(() => {
      useGame.getState().joinSeat(1, 'Ada');
      sock.open();
      sock.push({ type: 'welcome', seat: 1, game_id: 'g2', orders: [], observer_perspectives: true });
      sock.push({ type: 'view', view: teamFogView });
      useGame.setState({ defeatDismissed: [1] });
    });

    const { queryByTestId, getByTestId } = render(
      <>
        <TopBar />
        <ObserverBar />
      </>,
    );

    expect(useGame.getState().spectator.unlocked).toBe(false);
    expect(queryByTestId('spectator-bar')).toBeNull();
    expect(queryByTestId('spectator-perspective')).toBeNull();
    expect(getByTestId('obs-team-fog-badge').textContent).toBe('Observing · Team vision');
  });

  it('unlocks full-map SP Watch with perspective switcher and preserves turn pacing when all humans are eliminated', async () => {
    const client = new FixtureClient();
    await client.newGame(coopVsAiSetup('42', [{ name: 'Host', faction: 'Rome' }], 4));
    const fullView = makeView(0, [1, 2, 3]);
    fullView.players = fullView.players.map((p) => ({ ...p, is_human: p.id === 0 }));
    const emp1View = makeView(1, [1, 2, 3]);
    emp1View.players = emp1View.players.map((p) => ({ ...p, is_human: p.id === 0 }));
    const observerViewFor = vi.fn(() => fullView);
    const viewSpy = vi.fn((p: number) => (p === 1 ? emp1View : fullView));
    const wasmLike = Object.assign(client, { observerViewFor, view: viewSpy });

    act(() => {
      useGame.setState({
        client: wasmLike,
        humans: [0],
        views: [fullView],
        seat: 0,
        orders: [[]],
        errors: [[]],
        ready: [false],
        spectator: INACTIVE_SPECTATOR,
        defeatDismissed: [],
      });
    });

    // Clicking Watch in SP unlocks full-map spectator mode via observerViewFor(0).
    act(() => {
      useGame.getState().watchAsSpectator();
    });
    expect(observerViewFor).toHaveBeenCalledWith(0);
    expect(useGame.getState().spectator).toEqual({ unlocked: true, perspective: 'god', seatPlayer: 0 });

    // Switching perspective to living AI empire 1 preserves canResolveToEnd (all humans eliminated).
    act(() => {
      useGame.getState().setSpectatorPerspective(1);
    });
    const s = useGame.getState();
    expect(s.spectator.perspective).toBe(1);
    expect(s.views![0].me).toBe(1);
    expect(isReadOnlyObserver(s)).toBe(true);
    expect(canResolveToEnd(s.views![0], null, s.spectator)).toBe(true);
  });
});
