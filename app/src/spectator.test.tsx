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
import { handleGameKey } from './screens/gameKeyHandler';
import { selectedOwnUnit } from './commands';
import type { PlayerView, TurnResult } from './types';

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

function makeView(me: number, aliveIds: number[], teamOverrides?: Record<number, number>, turn = 12): PlayerView {
  const client = new FixtureClient();
  void client.newGame(coopVsAiSetup('42', [{ name: 'Host', faction: 'Rome' }, { name: 'Ada', faction: 'Egypt' }], 4));
  const v = client.view(0);
  const players = v.players.map((p) => ({
    ...p,
    alive: aliveIds.includes(p.id),
    team: teamOverrides?.[p.id] ?? p.id,
  }));
  const team = players.find((p) => p.id === me)?.team ?? me;
  return { ...v, me, team, turn, finished: false, players };
}

beforeEach(() => {
  localStorage.clear();
  finishMomentFilm('defeat');
  finishMomentFilm('defeat', 'remote:g1');
  finishMomentFilm('defeat', 'remote:g2');
  useGame.setState({
    screen: 'game',
    observer: INACTIVE_OBSERVER,
    spectator: INACTIVE_SPECTATOR,
    defeatDismissed: [],
    eliminationTurns: {},
    eliminationRanks: {},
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
  vi.useRealTimers();
  useGame.getState().leaveOnline();
});

describe('Eliminated spectator experience (Stage 2 of #955)', () => {
  it('shows Defeat Watch/Leave with recorded rank, unlocks MP perspective switcher, and preserves nonzero seat identity', () => {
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

    // Simulate recorded elimination turn + standing captured at the elimination transition.
    act(() => {
      useGame.setState({
        eliminationTurns: { 1: 12 },
        eliminationRanks: { 1: { rank: 3, tied: false } },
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

    // 1. Defeat dialog shows recorded turn & rank at elimination (without inventing a conqueror), plus Watch and Leave game (MP).
    const dialog = container.querySelector('dialog')!;
    expect(dialog.open).toBe(true);
    expect(dialog.textContent).toContain('Eliminated on turn 12');
    expect(dialog.textContent).toContain('stood 3rd at elimination.');
    expect(dialog.textContent).not.toContain('Conquered by');
    const buttons = [...dialog.querySelectorAll('button')].map((b) => b.textContent);
    expect(buttons).toEqual(['Watch the rest of the game', 'Leave game']);

    // 2. Click Watch -> dismisses Defeat, shows Spectating · God view badge and perspective switcher.
    act(() => {
      dialog.querySelector<HTMLButtonElement>('[data-go-primary]')!.click();
    });
    expect(container.querySelector('dialog')).toBeNull();
    expect(getByTestId('obs-god-badge').textContent).toBe('Spectating · God view');
    expect(getByTestId('spectator-bar')).toBeTruthy();
    const select = getByTestId('spectator-perspective') as HTMLSelectElement;
    expect(select.value).toBe('god');
    expect(select.options[0].textContent).toBe('God view');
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

    // 5. The same view again lets the turn play on. Back in God view, what empire 2 saw of it stops.
    const playing = { start: 0, duration: 500, rate: 1, paths: new Map(), plan: null, moments: null } as NonNullable<ReturnType<typeof useGame.getState>['anim']>;
    act(() => {
      useGame.setState({ anim: playing });
      sock.push({ type: 'view', view: empire2View, observer: true, perspective: 2 });
    });
    expect(useGame.getState().anim).toBe(playing);
    act(() => { sock.push({ type: 'view', view: empire2View, observer: true, perspective: null }); });
    expect(useGame.getState().spectator.perspective).toBe('god');
    expect(useGame.getState().anim).toBeNull();
  });

  it.each([true, false])('an online turn that ends a rival tells the player who did it, never a spectator watching them (spectator: %s)', (watching) => {
    const sock = new FakeSocket('ws://host/ws');
    vi.stubGlobal('WebSocket', class { constructor() { return sock; } });
    // Seat 1 is out and follows empire 2, or is empire 2 itself: the host sends both the same marked report.
    const me = watching ? 1 : 2;
    const seen = (turn: number) => {
      const v = makeView(2, turn === 12 ? [0, 2, 3] : [2, 3], undefined, turn);
      return { ...v, diplomacy: { ...v.diplomacy, met: [0] } };
    };
    const view = (turn: number) => ({ type: 'view', view: seen(turn), ...(watching && { observer: true, perspective: 2 }) });
    localStorage.setItem('legatum.lan.seat', JSON.stringify({ seat: me, name: 'Ada', gameId: 'g1', token: 'tok-1' }));
    act(() => {
      useGame.getState().joinSeat(me, 'Ada');
      sock.open();
      sock.push({ type: 'welcome', seat: me, game_id: 'g1', orders: [], observer_perspectives: true });
      if (watching) {
        sock.push({ type: 'view', view: makeView(1, [0, 2, 3]), observer: true });
        useGame.getState().setSpectatorPerspective(2);
      }
      sock.push(view(12));
      sock.push({ type: 'turn', turn: 13, hash: '1', finished: false, winner: null, events: [
        { type: 'CityCaptured', city: 5, from: 0, to: 2, decisive: true }, { type: 'PlayerEliminated', player: 0 },
      ] });
      sock.push(view(13));
    });
    const report = useGame.getState().report!;
    expect(report.events[0]).toHaveLength(2);
    expect(report.moments?.[0]?.filter((m) => m.eliminated) ?? 'missing').toHaveLength(watching ? 0 : 1);
  });

  it('omits rank-at-elimination when no elimination transition was recorded (delayed join / loaded save)', () => {
    const seat1Eliminated = makeView(1, [0, 2, 3], undefined, 25);
    act(() => {
      useGame.setState({
        views: [seat1Eliminated],
        humans: [1],
        seat: 0,
        spectator: { unlocked: true, watching: true, perspective: 'god', seatPlayer: 1 },
        eliminationTurns: {},
        eliminationRanks: {},
        defeatDismissed: [],
      });
    });

    const { container } = render(<GameOver />);
    const dialog = container.querySelector('dialog')!;
    expect(dialog.open).toBe(true);
    expect(dialog.textContent).toContain('Turn 25');
    expect(dialog.textContent).not.toContain('at elimination.');
    expect(dialog.textContent).not.toContain('Conquered by');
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
    // What this seat saw of the turn does not play on in another's view.
    const playing = { start: 0, duration: 500, rate: 1, paths: new Map(), plan: null, moments: null } as NonNullable<ReturnType<typeof useGame.getState>['anim']>;
    act(() => {
      useGame.setState({ anim: playing });
      useGame.getState().watchAsSpectator();
    });
    expect(useGame.getState().anim).toBeNull();
    expect(observerViewFor).toHaveBeenCalledWith(0);
    expect(useGame.getState().spectator).toEqual({ unlocked: true, watching: true, perspective: 'god', seatPlayer: 0 });

    // Switching perspective to living AI empire 1 preserves canResolveToEnd (all humans eliminated).
    act(() => {
      useGame.setState({ anim: playing });
      useGame.getState().setSpectatorPerspective(1);
    });
    const s = useGame.getState();
    expect(s.anim).toBeNull();
    expect(s.spectator.perspective).toBe(1);
    expect(s.views![0].me).toBe(1);
    expect(isReadOnlyObserver(s)).toBe(true);
    expect(canResolveToEnd(s.views![0], null, s.spectator)).toBe(true);
  });

  it('preserves local hot-seat seat isolation when one seat is defeated and another is alive', async () => {
    vi.useFakeTimers();
    const client = new FixtureClient();
    await client.newGame(coopVsAiSetup('42', [{ name: 'Host', faction: 'Rome' }, { name: 'Ada', faction: 'Egypt' }], 4));
    const seat0Alive = makeView(0, [0, 2, 3], { 0: 0, 1: 1, 2: 2, 3: 3 }, 12);
    const seat1Dead = makeView(1, [0, 2, 3], { 0: 0, 1: 1, 2: 2, 3: 3 }, 12);
    const seat0Next = makeView(0, [0, 2, 3], { 0: 0, 1: 1, 2: 2, 3: 3 }, 13);
    const seat1Next = makeView(1, [0, 2, 3], { 0: 0, 1: 1, 2: 2, 3: 3 }, 13);

    const endTurnSpy = vi.fn((): TurnResult => ({
      turn: 13,
      events: [],
      events_by_player: { 0: [], 1: [] },
      hash: 'h13',
      finished: false,
      winner: null,
    }));
    const observerViewFor = vi.fn(() => seat1Dead);
    const viewSpy = vi.fn((p: number) => (p === 0 ? seat0Next : seat1Next));
    const wasmLike = Object.assign(client, { endTurn: endTurnSpy, view: viewSpy, observerViewFor });

    const seat0Unit = seat0Alive.units.find((u) => u.owner === 0)!;
    const seat0Order = { type: 'SkipUnit' as const, unit: seat0Unit.id };

    act(() => {
      useGame.setState({
        client: wasmLike,
        humans: [0, 1],
        views: [seat0Alive, seat1Dead],
        seat: 1,
        orders: [[seat0Order], []],
        errors: [[], []],
        ready: [false, false],
        spectator: INACTIVE_SPECTATOR,
        defeatDismissed: [],
      });
    });

    // Defeated hot-seat seat 1 dismisses Defeat: must NOT unlock global spectator or touch seat 0.
    act(() => {
      useGame.getState().watchAsSpectator();
    });
    expect(observerViewFor).not.toHaveBeenCalled();
    expect(useGame.getState().spectator.unlocked).toBe(false);
    expect(useGame.getState().defeatDismissed).toContain(1);
    expect(useGame.getState().views![0]).toBe(seat0Alive);

    // Living seat 0 readies up -> turn resolves with seat 0's orders intact and each seat getting its own view.
    await act(async () => {
      await useGame.getState().toggleReady(0);
      vi.advanceTimersByTime(50);
    });
    expect(endTurnSpy).toHaveBeenCalledTimes(1);
    expect(endTurnSpy).toHaveBeenCalledWith({ 0: [seat0Order], 1: [] });
    expect(useGame.getState().views![0].me).toBe(0);
    expect(useGame.getState().views![1].me).toBe(1);
    expect(useGame.getState().spectator.unlocked).toBe(false);
  });

  it('blocks store order mutations and keyboard order shortcuts while following a living empire, while allowing safe inspection', () => {
    const empire2View = makeView(2, [0, 2, 3]);
    // Give empire 2 a living unit to select and attempt to order.
    const emp2Unit = { ...empire2View.units[0], id: 99, owner: 2, military: true };
    const emp2City = { ...empire2View.cities[0], id: 55, owner: 2 };
    const viewWithUnits: PlayerView = {
      ...empire2View,
      units: [emp2Unit],
      cities: [emp2City],
    };

    act(() => {
      useGame.setState({
        humans: [1],
        views: [viewWithUnits],
        seat: 0,
        orders: [[]],
        errors: [[]],
        ready: [false],
        spectator: { unlocked: true, watching: true, perspective: 2, seatPlayer: 1 },
        selection: null,
        mode: 'normal',
        report: { turn: 12, lines: [[]], events: [[]], hash: 'h12' },
        reportOpen: false,
      });
    });

    // Safe inspection: select works without setting attacker or siegeSeen.
    act(() => {
      useGame.getState().select({ kind: 'unit', id: emp2Unit.id });
    });
    expect(useGame.getState().selection).toEqual({ kind: 'unit', id: emp2Unit.id });
    expect(selectedOwnUnit()).toBeNull();

    // Order mutations, mode changes, decision cycling, and pings are all blocked at the store boundary.
    act(() => {
      useGame.getState().editOrders((o) => [...o, { type: 'SkipUnit', unit: emp2Unit.id }]);
      useGame.getState().setMode('ranged');
      useGame.getState().nextDecision();
      useGame.getState().nextUnit();
      useGame.getState().holdAir(7);
      useGame.getState().sleepAir(7);
    });
    expect(useGame.getState().orders[0]).toEqual([]);
    expect(useGame.getState().mode).toBe('normal');
    expect(useGame.getState().canPing()).toBe(false);
    expect(useGame.getState().airHeld).toEqual({});

    // Keyboard order shortcuts (Space, F, R) do not mutate orders or mode; L toggles Turn Report and Esc clears selection.
    window.addEventListener('keydown', handleGameKey);
    const fire = (key: string) => {
      document.body.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }));
    };
    try {
      act(() => {
        fire(' ');
        fire('f');
        fire('r');
      });
      expect(useGame.getState().orders[0]).toEqual([]);
      expect(useGame.getState().mode).toBe('normal');

      act(() => { fire('l'); });
      expect(useGame.getState().reportOpen).toBe(true);
      act(() => { fire('Escape'); });
      expect(useGame.getState().reportOpen).toBe(false);
      act(() => { fire('Escape'); });
      expect(useGame.getState().selection).toBeNull();
    } finally {
      window.removeEventListener('keydown', handleGameKey);
    }
  });

  it('auto-promotes a solo watcher to full-map view when their final AI teammate is eliminated on a later turn', async () => {
    vi.useFakeTimers();
    const client = new FixtureClient();
    await client.newGame(coopVsAiSetup('42', [{ name: 'Host', faction: 'Rome' }], 4));

    // Turn 12: Human 0 is dead, AI teammate 1 (same Team 0) is still alive -> team vision only.
    const t12TeamAlive = makeView(0, [1, 2, 3], { 0: 0, 1: 0, 2: 1, 3: 2 }, 12);
    t12TeamAlive.players = t12TeamAlive.players.map((p) => ({ ...p, is_human: p.id === 0 }));
    // Turn 13: AI teammate 1 is also eliminated -> entire Team 0 is out!
    const t13TeamDead = makeView(0, [2, 3], { 0: 0, 1: 0, 2: 1, 3: 2 }, 13);
    t13TeamDead.players = t13TeamDead.players.map((p) => ({ ...p, is_human: p.id === 0 }));
    const t13FullMap = { ...t13TeamDead, turn: 13 };

    const endTurnSpy = vi.fn((): TurnResult => ({
      turn: 13,
      events: [{ type: 'PlayerEliminated', player: 1 }],
      events_by_player: { 0: [] },
      hash: 'h13',
      finished: false,
      winner: null,
    }));
    const viewSpy = vi.fn(() => t13TeamDead);
    const observerViewFor = vi.fn(() => t13FullMap);
    const wasmLike = Object.assign(client, { endTurn: endTurnSpy, view: viewSpy, observerViewFor });

    act(() => {
      useGame.setState({
        client: wasmLike,
        humans: [0],
        views: [t12TeamAlive],
        seat: 0,
        orders: [[]],
        errors: [[]],
        ready: [false],
        spectator: INACTIVE_SPECTATOR,
        defeatDismissed: [],
      });
    });

    // 1. Click Watch while AI teammate is alive -> stays team-fog, retains watching: true.
    act(() => {
      useGame.getState().watchAsSpectator();
    });
    expect(useGame.getState().spectator).toEqual({
      unlocked: false,
      watching: true,
      perspective: 'god',
      seatPlayer: 0,
    });
    expect(observerViewFor).not.toHaveBeenCalled();

    // 2. Next turn resolves and final AI teammate falls -> automatically promotes to full-map view + unfiltered events!
    await act(async () => {
      await useGame.getState().toggleReady(0);
      vi.advanceTimersByTime(50);
    });
    expect(observerViewFor).toHaveBeenCalledWith(0);
    expect(useGame.getState().spectator).toEqual({
      unlocked: true,
      watching: true,
      perspective: 'god',
      seatPlayer: 0,
    });
    expect(useGame.getState().report?.events[0]).toEqual([{ type: 'PlayerEliminated', player: 1 }]);
  });

  it('advances via End Turn and Enter without pending-decision confirmation when following a living empire', async () => {
    vi.useFakeTimers();
    const client = new FixtureClient();
    await client.newGame(coopVsAiSetup('42', [{ name: 'Host', faction: 'Rome' }], 4));

    // Eliminated solo human 0 is following living AI empire 1 (which has idle units/cities that would normally trigger pendingDecisions).
    const emp1Turn12 = makeView(1, [1, 2, 3], { 0: 0, 1: 1, 2: 2, 3: 3 }, 12);
    emp1Turn12.players = emp1Turn12.players.map((p) => ({ ...p, is_human: p.id === 0 }));
    const emp1Turn13 = makeView(1, [1, 2, 3], { 0: 0, 1: 1, 2: 2, 3: 3 }, 13);
    emp1Turn13.players = emp1Turn13.players.map((p) => ({ ...p, is_human: p.id === 0 }));
    const emp1Turn14 = makeView(1, [1, 2, 3], { 0: 0, 1: 1, 2: 2, 3: 3 }, 14);
    emp1Turn14.players = emp1Turn14.players.map((p) => ({ ...p, is_human: p.id === 0 }));

    let turn = 12;
    const endTurnSpy = vi.fn((): TurnResult => {
      turn += 1;
      return { turn, events: [], events_by_player: { 0: [], 1: [] }, hash: `h${turn}`, finished: false, winner: null };
    });
    const viewSpy = vi.fn(() => (turn === 13 ? emp1Turn13 : emp1Turn14));
    const wasmLike = Object.assign(client, { endTurn: endTurnSpy, view: viewSpy });

    act(() => {
      useGame.setState({
        client: wasmLike,
        humans: [0],
        views: [emp1Turn12],
        seat: 0,
        orders: [[]],
        errors: [[]],
        ready: [false],
        spectator: { unlocked: true, watching: true, perspective: 1, seatPlayer: 0 },
        defeatDismissed: [0],
        endTurnConfirmation: null,
      });
    });

    // 1. Clicking End Turn in SeatBar advances directly without opening endTurnConfirmation.
    const { getByRole } = render(<SeatBar />);
    await act(async () => {
      getByRole('button', { name: /End turn/i }).click();
      vi.advanceTimersByTime(50);
    });
    expect(useGame.getState().endTurnConfirmation).toBeNull();
    expect(endTurnSpy).toHaveBeenCalledTimes(1);
    expect(useGame.getState().views![0].turn).toBe(13);

    // 2. Pressing Enter while still following living AI empire 1 also advances directly without confirmation.
    window.addEventListener('keydown', handleGameKey);
    try {
      await act(async () => {
        document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
        vi.advanceTimersByTime(50);
      });
    } finally {
      window.removeEventListener('keydown', handleGameKey);
    }
    expect(useGame.getState().endTurnConfirmation).toBeNull();
    expect(endTurnSpy).toHaveBeenCalledTimes(2);
    expect(useGame.getState().views![0].turn).toBe(14);
  });
});
