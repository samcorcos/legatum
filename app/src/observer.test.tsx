// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { buildSetup, newLobby, problems, setSlot } from './lobby';
import { INACTIVE_OBSERVER, OBSERVER_SPEEDS, observerEventsFor } from './observer';
import type { GameClient } from './client';
import type { PlayerView, TurnResult } from './types';
type GameEvent = TurnResult['events'][number];
import { useGame } from './store';
import { ObserverBar } from './ui/ObserverBar';
import { AirWing } from './ui/AirWing';
import { GameOver } from './ui/GameOver';
import { FreeTechPicker, FreeTechsPrompt } from './ui/FreeTechs';
import { MapCanvas } from './map/MapCanvas';
import { GameScreen } from './screens/GameScreen';
import { SeatsTable } from './screens/lobby/SeatsTable';
import { handleAircraftKey, handleGameKey } from './screens/gameKeyHandler';
import { useAdvisor } from './ui/advisorModel';
import { FakeSocket } from './test/fakeSocket';

class TestSocket extends FakeSocket {
  static instances: TestSocket[] = [];
  constructor(url: string) {
    super(url);
    TestSocket.instances.push(this);
  }
}

function makeView(
  turn: number,
  me: number,
  god: boolean,
  opts: {
    finished?: boolean;
    winner?: number | null;
    alive0?: boolean;
    alive1?: boolean;
    freeTechs?: boolean;
    withAircraft?: boolean;
  } = {},
): PlayerView {
  const { finished = false, winner = null, alive0 = true, alive1 = true, freeTechs = false, withAircraft = false } = opts;
  return {
    turn,
    turn_limit: 200,
    me,
    team: me,
    width: 4,
    height: 4,
    tiles: Array.from({ length: 16 }, (_, i) => ({
      explored: god || i < 4,
      visible: god || i < 2,
      terrain: god || i < 4 ? 'Plains' : null,
      ruin: false,
      wonder: null,
      landmark: null,
      wonder_found: false,
      owner: null,
      resource: null,
      improvement: null,
      road: 0,
    })),
    units: [],
    cities: withAircraft
      ? [{
          id: 10,
          name: 'Rome',
          owner: 0,
          pos: { q: 1, r: 1 },
          hp: 100,
          max_hp: 100,
          pop: 3,
          food: 0,
          food_needed: 20,
          is_capital: true,
          original_owner: 0,
          buildings: [],
          producing: null,
          production_stored: 0,
          queue: [],
          resistance: 0,
          yields: { food: 4, prod: 4, gold: 4, science: 4 },
          worked: [],
          available: [],
          automation: null,
        }]
      : [],
    failed_city_sites: [],
    city_gap_blocked: [],
    observed_threats: [],
    barbarian_camps: [],
    players: [
      { id: 0, name: 'AI 1', faction: 'Rome', team: 0, is_human: false, alive: alive0, vp: turn, vp_sources: [], cities: alive0 ? 1 : 0, gold: 100, army: 50, science: 10, era: 1, faction_goal_done: false },
      { id: 1, name: 'AI 2', faction: 'Egypt', team: 1, is_human: false, alive: alive1, vp: turn + 1, vp_sources: [], cities: alive1 ? 1 : 0, gold: 120, army: 40, science: 12, era: 1, faction_goal_done: false },
    ],
    diplomacy: {
      my_team: me,
      relations: [],
      pending_offers: [],
      offers: [],
      proposals: [],
      calls: [],
      queued: [],
      met: god ? [1] : [],
      deals: true,
    },
    economy: {
      gold: 100 + me * 20,
      military_purchases: 0,
      gold_per_turn: { total: 10, parts: [] },
      science_per_turn: { total: 10 + me * 2, parts: [] },
      upkeep: 0,
      upkeep_breakdown: [],
      bankruptcy: null,
    },
    stockpiles: [],
    research: {
      known: [],
      current: null,
      cost: null,
      progress: 0,
      queue: [],
      era: 1,
      era_known: 0,
      era_total: 4,
      available: [],
      options: [],
      catalog: [],
      schedule: [],
    },
    army_breakdown: [],
    world_age: 1,
    development: null,
    faction_goal: null,
    actions: freeTechs ? { free_techs: { pending: 1, from: 1, captured: null } } : {},
    courier_halls: [],
    imperial_diwans: [],
    colonias: [],
    royal_tombs: [],
    tomb_sites: [],
    aircraft: withAircraft
      ? [{ id: 77, owner: 0, kind: 'Fighter', city: 10, hp: 100, xp: 0, promotions: [], upgrade_options: [] }]
      : [],
    air_sightings: [],
    air_contacts: [],
    city_buys: [],
    byzantine_capitals: [],
    great_works: [],
    standings: [
      { team: 0, vp: turn, target: 10, members: [0] },
      { team: 1, vp: turn + 1, target: 10, members: [1] },
    ],
    winner,
    finished,
    history: null,
    rule_experiments: {},
    ai_alliances: false,
  } as unknown as PlayerView;
}

function makeFakeObserverClient(opts: {
  eventsForTurn?: (resolvedTurn: number) => GameEvent[];
  eventsByPlayerForTurn?: (resolvedTurn: number) => Record<number, GameEvent[]>;
  finishAtTurn?: number;
} = {}) {
  let turn = 1;
  let endTurnCalls = 0;
  const loadCalls: string[] = [];
  const client: GameClient = {
    kind: 'wasm',
    async newGame() { turn = 1; },
    async standardSetup() { throw new Error('unused'); },
    view(player: number) {
      const finished = opts.finishAtTurn !== undefined && turn >= opts.finishAtTurn;
      return makeView(turn, player, false, { finished, winner: finished ? 1 : null });
    },
    observerView() {
      const finished = opts.finishAtTurn !== undefined && turn >= opts.finishAtTurn;
      return makeView(turn, 0, true, { finished, winner: finished ? 1 : null });
    },
    hash() { return `hash-t${turn}`; },
    validate() { return []; },
    forecast() { return null; },
    assault() { return null; },
    combinedForecast() { return null; },
    razeLostAircraft() { return null; },
    dealQuote() { return { status: 'unsupported' as const }; },
    dealQuoteCapabilities() { return { deals: false, gpt: false, trade: false, teammates: false }; },
    settlementAnswer() { return { status: 'done' as const, value: null }; },
    settlementFill() { return { status: 'done' as const, value: null }; },
    endTurn(): TurnResult {
      endTurnCalls++;
      const resolved = turn;
      turn++;
      const finished = opts.finishAtTurn !== undefined && turn >= opts.finishAtTurn;
      const events = opts.eventsForTurn ? opts.eventsForTurn(resolved) : [];
      const eventsByPlayer = opts.eventsByPlayerForTurn
        ? opts.eventsByPlayerForTurn(resolved)
        : { 0: events, 1: events };
      return {
        turn: resolved,
        events,
        events_by_player: eventsByPlayer,
        hash: `hash-t${turn}`,
        finished,
        winner: finished ? 1 : null,
      };
    },
    save() { return JSON.stringify({ turn }); },
    load(json: string) {
      loadCalls.push(json);
      turn = (JSON.parse(json) as { turn: number }).turn;
    },
  };
  return { client, getEndTurnCalls: () => endTurnCalls, loadCalls };
}

describe('AI-vs-AI Observer Mode', () => {
  beforeEach(() => {
    Object.defineProperty(window, 'matchMedia', {
      writable: true,
      configurable: true,
      value: vi.fn().mockImplementation((query: string) => ({
        matches: false,
        media: query,
        onchange: null,
        addEventListener: vi.fn(),
        removeEventListener: vi.fn(),
        addListener: vi.fn(),
        removeListener: vi.fn(),
        dispatchEvent: vi.fn(),
      })),
    });
    // Shim HTMLDialogElement.prototype.showModal/close if the test DOM lacks them
    if (!HTMLDialogElement.prototype.showModal) {
      HTMLDialogElement.prototype.showModal = function () { this.setAttribute('open', ''); };
    }
    if (!HTMLDialogElement.prototype.close) {
      HTMLDialogElement.prototype.close = function () { this.removeAttribute('open'); };
    }
    if (typeof globalThis.ResizeObserver === 'undefined') {
      globalThis.ResizeObserver = class ResizeObserver {
        observe() {}
        unobserve() {}
        disconnect() {}
      };
    }
    if (!HTMLElement.prototype.checkVisibility) {
      HTMLElement.prototype.checkVisibility = () => true;
    }
    useGame.setState({
      screen: 'title',
      client: null,
      humans: [],
      views: null,
      seat: 0,
      orders: [],
      errors: [],
      ready: [],
      observer: INACTIVE_OBSERVER,
      selection: null,
      techOpen: false,
      vpExpanded: false,
      report: null,
      reportHistory: [],
      reportTurn: null,
      reportOpen: false,
      anim: null,
      outcomeDismissed: false,
      outcomeStage: 'reveal',
      defeatDismissed: [],
      air: { plane: null, what: null, hover: null },
      airHeld: {},
      freeTechsOpen: false,
      freeTechsPrompted: {},
      error: null,
    });
  });

  afterEach(() => {
    useGame.getState().observerPause();
    useGame.getState().leaveOnline();
    cleanup();
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  it('making the only human seat AI produces a valid 0-human GameSetup and toggles cleanly back to human', () => {
    const solo = newLobby('solo', '42');
    expect(solo.slots[0].kind).toBe('you');
    expect(solo.slots[0].name).toBe('Player 1');

    const obs = setSlot(solo, 0, { kind: 'ai' });
    expect(obs.observer).toBe(true);
    expect(obs.liveFeedback).toBe(false);
    expect(obs.slots[0].kind).toBe('ai');
    expect(obs.slots[0].name).toBe('AI 1');
    expect(problems(obs)).toEqual([]);

    const setup = buildSetup(obs);
    expect(setup.players.every((p) => !p.is_human)).toBe(true);
    expect(setup.players.length).toBe(solo.slots.length);
    expect(setup.seed).toBe('42');

    const back = setSlot(obs, 0, { kind: 'you' });
    expect(back.observer).toBe(false);
    expect(back.slots[0].kind).toBe('you');
    expect(back.slots[0].name).toBe('Player 1');
  });

  it('supports deterministic step-forward, step-back rewind, cached replay, and perspective switching', () => {
    const { client, getEndTurnCalls, loadCalls } = makeFakeObserverClient();
    const initialGod = client.observerView!();
    useGame.setState({
      screen: 'game',
      client,
      humans: [],
      views: [initialGod],
      seat: 0,
      orders: [[]],
      errors: [[]],
      ready: [false],
      observer: {
        active: true,
        playing: false,
        speed: 1,
        perspective: 'god',
        history: [{ turn: 1, save: client.save(), hash: client.hash!() }],
        cursor: 0,
      },
    });

    // Step forward twice (turns 1 -> 2 -> 3)
    useGame.getState().observerStepForward();
    expect(useGame.getState().views?.[0].turn).toBe(2);
    expect(useGame.getState().observer.cursor).toBe(1);
    expect(useGame.getState().observer.history.length).toBe(2);

    useGame.getState().observerStepForward();
    expect(useGame.getState().views?.[0].turn).toBe(3);
    expect(useGame.getState().observer.cursor).toBe(2);
    expect(getEndTurnCalls()).toBe(2);

    // Switch to faction 1 fogged view
    useGame.getState().observerSetPerspective(1);
    const p1View = useGame.getState().views?.[0];
    expect(useGame.getState().observer.perspective).toBe(1);
    expect(p1View?.me).toBe(1);
    expect(p1View?.tiles.some((t) => !t.explored)).toBe(true);

    // Step backward to turn 2: stays on faction 1 perspective and loads snapshot
    useGame.getState().observerStepBack();
    expect(useGame.getState().views?.[0].turn).toBe(2);
    expect(useGame.getState().views?.[0].me).toBe(1);
    expect(useGame.getState().observer.cursor).toBe(1);
    expect(loadCalls.length).toBe(1);

    // Step forward from rewound turn 2 -> 3: replays cached snapshot without calling endTurn again
    useGame.getState().observerStepForward();
    expect(useGame.getState().views?.[0].turn).toBe(3);
    expect(getEndTurnCalls()).toBe(2);
    expect(loadCalls.length).toBe(2);

    // Switch back to God view: all tiles explored & visible
    useGame.getState().observerSetPerspective('god');
    const godView = useGame.getState().views?.[0];
    expect(useGame.getState().observer.perspective).toBe('god');
    expect(godView?.tiles.every((t) => t.explored && t.visible)).toBe(true);

    // Observer mode is strictly read-only: editOrders is a no-op
    useGame.getState().editOrders((o) => [...o, { type: 'SkipUnit', unit: 1 }]);
    expect(useGame.getState().orders[0]).toEqual([]);
  });

  it('resets observer state when transitioning Observer -> Title -> Multiplayer so human orders work', () => {
    TestSocket.instances = [];
    vi.stubGlobal('WebSocket', TestSocket);
    const { client } = makeFakeObserverClient();
    useGame.setState({
      screen: 'game',
      client,
      humans: [],
      views: [client.observerView!()],
      seat: 0,
      orders: [[]],
      errors: [[]],
      ready: [false],
      observer: {
        active: true,
        playing: true,
        speed: 2,
        perspective: 'god',
        history: [{ turn: 1, save: client.save(), hash: client.hash!() }],
        cursor: 0,
      },
    });

    // Observer -> Title -> Multiplayer join
    useGame.getState().goto('title');
    useGame.setState({
      screen: 'join',
      net: {
        status: { mode: 'server', has_game: true, turn: 1, seats: [], is_local: true },
        mySeat: null,
        seats: [],
        conn: 'closed',
      },
    });
    useGame.getState().joinSeat(0, 'Ana');
    const socket = TestSocket.instances[0];
    socket.open();
    socket.push({ type: 'welcome', seat: 0, game_id: 'g1', orders: [] });
    const humanView = makeView(1, 0, false);
    humanView.players[0].is_human = true;
    socket.push({ type: 'view', view: humanView });

    // Observer state is completely cleared
    expect(useGame.getState().observer).toEqual(INACTIVE_OBSERVER);
    expect(useGame.getState().observer.active).toBe(false);
    expect(useGame.getState().observer.history).toEqual([]);

    // Human orders and Ready work normally
    useGame.getState().editOrders(() => [{ type: 'SkipUnit', unit: 1 }]);
    expect(useGame.getState().orders[0]).toEqual([{ type: 'SkipUnit', unit: 1 }]);
    useGame.getState().toggleReady();
    expect(socket.sent.some((m) => (m as { type?: string }).type === 'ready')).toBe(true);
  });

  it('mounted MapCanvas + handleAircraftKey + handleGameKey + AirWing: arrows step turns, Space toggles play/pause, aircraft keys and buttons stay read-only', () => {
    const { client } = makeFakeObserverClient();
    const viewWithPlane = makeView(1, 0, false, { withAircraft: true });
    client.view = () => viewWithPlane;
    client.observerView = () => viewWithPlane;
    let turn = 1;
    client.endTurn = () => {
      turn++;
      return { turn: turn - 1, events: [], events_by_player: { 0: [] }, hash: `h${turn}`, finished: false, winner: null };
    };
    client.save = () => JSON.stringify({ turn });
    client.load = (j) => { turn = (JSON.parse(j) as { turn: number }).turn; };
    const getView = () => makeView(turn, 0, false, { withAircraft: true });
    client.view = getView;
    client.observerView = getView;

    useGame.setState({
      screen: 'game',
      client,
      humans: [],
      views: [getView()],
      seat: 0,
      orders: [[]],
      errors: [[]],
      ready: [false],
      selection: { kind: 'air', id: 77 },
      observer: {
        active: true,
        playing: false,
        speed: 1,
        perspective: 0,
        history: [{ turn: 1, save: client.save(), hash: 'h1' }],
        cursor: 0,
      },
    });

    const holdAirSpy = vi.spyOn(useGame.getState(), 'holdAir');
    render(
      <>
        <MapCanvas />
        <AirWing city={getView().cities[0]} view={getView()} planeId={77} />
      </>,
    );

    // AirWing renders stats read-only with no order action buttons
    const airCard = screen.getByTestId('air-wing');
    expect(airCard.querySelector('.actions')).toBeNull();
    expect(screen.queryByRole('button', { name: /Strike/i })).toBeNull();

    // Install the real GameScreen keyboard listeners (capture aircraft + bubble game) alongside mounted MapCanvas
    window.addEventListener('keydown', handleAircraftKey, true);
    window.addEventListener('keydown', handleGameKey);
    try {
      const mapEl = document.querySelector<HTMLElement>('[data-game-map]') ?? document.body;
      mapEl.focus();

      // ArrowRight and ArrowLeft pan the map in observer mode instead of stepping turns
      const rightEv = new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true, cancelable: true });
      mapEl.dispatchEvent(rightEv);
      expect(rightEv.defaultPrevented).toBe(true);
      expect(useGame.getState().views?.[0].turn).toBe(1);

      const leftEv = new KeyboardEvent('keydown', { key: 'ArrowLeft', bubbles: true, cancelable: true });
      mapEl.dispatchEvent(leftEv);
      expect(leftEv.defaultPrevented).toBe(true);
      expect(useGame.getState().views?.[0].turn).toBe(1);

      // Space toggles Play/Pause instead of calling holdAir in capture phase
      mapEl.dispatchEvent(new KeyboardEvent('keydown', { key: ' ', bubbles: true, cancelable: true }));
      expect(useGame.getState().observer.playing).toBe(true);
      expect(holdAirSpy).not.toHaveBeenCalled();

      mapEl.dispatchEvent(new KeyboardEvent('keydown', { key: ' ', bubbles: true, cancelable: true }));
      expect(useGame.getState().observer.playing).toBe(false);

      // S, R, A do not enter air targeting UI in observer mode
      for (const k of ['s', 'r', 'a']) {
        mapEl.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true, cancelable: true }));
        expect(useGame.getState().air.what).toBeNull();
      }
    } finally {
      window.removeEventListener('keydown', handleAircraftKey, true);
      window.removeEventListener('keydown', handleGameKey);
    }
  });

  it('suppresses per-faction Defeat and FreeTechsPrompt while game continues, and shows neutral global endgame with rewind when finished', () => {
    // 1) Eliminated watched faction (faction 0 underlying God view) while global game continues
    const elimView = makeView(12, 0, true, { alive0: false, alive1: true, finished: false, freeTechs: true });
    const { client } = makeFakeObserverClient({ finishAtTurn: 3 });
    useGame.setState({
      screen: 'game',
      client,
      humans: [],
      views: [elimView],
      seat: 0,
      orders: [[]],
      errors: [[]],
      ready: [false],
      freeTechsOpen: true,
      observer: {
        active: true,
        playing: false,
        speed: 1,
        perspective: 'god',
        history: [{ turn: 12, save: client.save(), hash: 'h12' }],
        cursor: 0,
      },
    });

    const { rerender } = render(
      <>
        <GameOver />
        <FreeTechsPrompt />
        <FreeTechPicker />
      </>,
    );
    expect(screen.queryByText(/Defeat/i)).toBeNull();
    expect(screen.queryByTestId('free-techs-prompt')).toBeNull();
    expect(screen.queryByTestId('free-tech-picker')).toBeNull();

    // 2) Finished game in Observer Mode: neutral winner title, working Rewind 1 turn, no Resolve to the end
    useGame.setState({
      views: [client.observerView!()],
      observer: {
        active: true,
        playing: false,
        speed: 1,
        perspective: 'god',
        history: [{ turn: 1, save: client.save(), hash: 'h1' }],
        cursor: 0,
      },
    });
    useGame.getState().observerStepForward(); // turn 2
    useGame.getState().observerStepForward(); // turn 3 (finished, winner = 1 = Egypt)
    expect(useGame.getState().views?.[0].finished).toBe(true);

    rerender(
      <>
        <GameOver />
        <FreeTechsPrompt />
        <FreeTechPicker />
      </>,
    );
    expect(screen.getByText(/Egypt wins/i)).toBeTruthy();
    expect(screen.queryByText(/Resolve to the end/i)).toBeNull();
    expect(screen.getByRole('button', { name: /Play again/i })).toBeTruthy();
    expect(screen.getByRole('button', { name: /Return to title/i })).toBeTruthy();

    // Rewind 1 turn steps back to turn 2 and closes the finished overlay
    fireEvent.click(screen.getByRole('button', { name: /Rewind 1 turn/i }));
    expect(useGame.getState().views?.[0].turn).toBe(2);
    expect(useGame.getState().views?.[0].finished).toBe(false);
  });

  it('preserves observable turn events, Turn Report, and movement anim across step-forward, step-back, and cached replay', () => {
    const moveEvents = (resolvedTurn: number): GameEvent[] => [
      { type: 'UnitMoved', unit: 100 + resolvedTurn, owner: 0, from: { q: 0, r: 0 }, to: { q: 1, r: 0 } },
      { type: 'CityFounded', city: 10 + resolvedTurn, owner: 0, name: `City ${resolvedTurn}`, at: { q: 1, r: 1 } },
    ];
    const { client, getEndTurnCalls } = makeFakeObserverClient({ eventsForTurn: moveEvents });
    useGame.setState({
      screen: 'game',
      client,
      humans: [],
      views: [client.observerView!()],
      seat: 0,
      orders: [[]],
      errors: [[]],
      ready: [false],
      observer: {
        active: true,
        playing: false,
        speed: 1,
        perspective: 'god',
        history: [{ turn: 1, save: client.save(), hash: client.hash!() }],
        cursor: 0,
      },
    });

    // Step forward T1 -> T2
    useGame.getState().observerStepForward();
    expect(useGame.getState().report?.turn).toBe(1);
    expect(useGame.getState().report?.events[0].length).toBe(2);
    expect(useGame.getState().reportHistory.map((r) => r.turn)).toEqual([1]);
    expect(useGame.getState().anim?.paths.size).toBe(1);

    // Step forward T2 -> T3
    useGame.getState().observerStepForward();
    expect(useGame.getState().report?.turn).toBe(2);
    expect(useGame.getState().reportHistory.map((r) => r.turn)).toEqual([1, 2]);

    // Step back T3 -> T2: restores T1's report with no stale T2 events and clears anim
    useGame.getState().observerStepBack();
    expect(useGame.getState().views?.[0].turn).toBe(2);
    expect(useGame.getState().report?.turn).toBe(1);
    expect(useGame.getState().reportHistory.map((r) => r.turn)).toEqual([1]);
    expect(useGame.getState().anim).toBeNull();

    // Step back T2 -> T1: clears report cleanly
    useGame.getState().observerStepBack();
    expect(useGame.getState().views?.[0].turn).toBe(1);
    expect(useGame.getState().report).toBeNull();
    expect(useGame.getState().reportHistory).toEqual([]);

    // Cached replay T1 -> T2 restores report & anim without calling endTurn again
    useGame.getState().observerStepForward();
    expect(getEndTurnCalls()).toBe(2);
    expect(useGame.getState().views?.[0].turn).toBe(2);
    expect(useGame.getState().report?.turn).toBe(1);
    expect(useGame.getState().anim?.paths.size).toBe(1);
  });

  it('mounted discovery & advisor-suppression: Seat 1 switches You to AI, ObserverBar uses monochrome SVGs, and Advisor is suppressed in GameScreen', () => {
    // 1) Setup entry right on Seat 1 in Single Player lobby
    const lobby = newLobby('solo', '42');
    const onChange = vi.fn();
    const { unmount } = render(<SeatsTable lobby={lobby} onChange={onChange} />);
    const seat1 = screen.getByLabelText('Seat 1 type') as HTMLSelectElement;
    expect(seat1.value).toBe('you');
    fireEvent.change(seat1, { target: { value: 'ai' } });
    expect(onChange).toHaveBeenCalledWith(expect.objectContaining({ observer: true }));
    unmount();

    // 2) Mounted GameScreen in Observer Mode: Advisor suppressed even when enabled, ObserverBar renders monochrome SVG icons
    useAdvisor.setState({ enabled: true, seen: [] });
    const { client } = makeFakeObserverClient();
    useGame.setState({
      screen: 'game',
      client,
      humans: [],
      views: [client.observerView!()],
      seat: 0,
      orders: [[]],
      errors: [[]],
      ready: [false],
      observer: {
        active: true,
        playing: false,
        speed: 1,
        perspective: 'god',
        history: [{ turn: 1, save: client.save(), hash: client.hash!() }],
        cursor: 0,
      },
    });

    render(<GameScreen />);
    const bar = screen.getByTestId('observer-bar');
    expect(bar.querySelectorAll('svg.obs-icon').length).toBe(3);
    expect(document.querySelector('[data-advisor-id]')).toBeNull();
    expect(screen.queryByRole('region', { name: /Advisor/i })).toBeNull();
  });

  it('renders ObserverBar only in Observer Mode and handles controls + keyboard shortcuts', () => {
    // Hidden in normal human games
    const { rerender } = render(<ObserverBar />);
    expect(screen.queryByTestId('observer-bar')).toBeNull();

    const { client } = makeFakeObserverClient();
    useGame.setState({
      screen: 'game',
      client,
      humans: [],
      views: [client.observerView!()],
      seat: 0,
      orders: [[]],
      errors: [[]],
      ready: [false],
      observer: {
        active: true,
        playing: false,
        speed: 1,
        perspective: 'god',
        history: [{ turn: 1, save: client.save(), hash: client.hash!() }],
        cursor: 0,
      },
    });
    rerender(<ObserverBar />);

    expect(screen.getByTestId('observer-bar')).toBeTruthy();
    const backBtn = screen.getByTestId('obs-step-back') as HTMLButtonElement;
    const playBtn = screen.getByTestId('obs-play-pause') as HTMLButtonElement;
    const fwdBtn = screen.getByTestId('obs-step-forward') as HTMLButtonElement;
    const speedSel = screen.getByTestId('obs-speed') as HTMLSelectElement;
    const perspSel = screen.getByTestId('obs-perspective') as HTMLSelectElement;

    expect(backBtn.disabled).toBe(true);
    expect(playBtn.getAttribute('aria-pressed')).toBe('false');
    expect(speedSel.value).toBe('1');
    expect(OBSERVER_SPEEDS).toContain(Number(speedSel.value));

    // Step forward via button enables step back
    fireEvent.click(fwdBtn);
    expect(useGame.getState().views?.[0].turn).toBe(2);
    expect(backBtn.disabled).toBe(false);

    // Speed change
    fireEvent.change(speedSel, { target: { value: '2' } });
    expect(useGame.getState().observer.speed).toBe(2);

    // Perspective change via dropdown
    fireEvent.change(perspSel, { target: { value: '1' } });
    expect(useGame.getState().observer.perspective).toBe(1);

    // Keyboard shortcuts: Arrow keys pan (do not step turns); Space toggles Play/Pause
    perspSel.blur();
    window.addEventListener('keydown', handleGameKey);
    try {
      document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }));
      expect(useGame.getState().views?.[0].turn).toBe(2);

      document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft', bubbles: true }));
      expect(useGame.getState().views?.[0].turn).toBe(2);

      document.body.dispatchEvent(new KeyboardEvent('keydown', { key: ' ', bubbles: true }));
      expect(useGame.getState().observer.playing).toBe(true);

      document.body.dispatchEvent(new KeyboardEvent('keydown', { key: ' ', bubbles: true }));
      expect(useGame.getState().observer.playing).toBe(false);
    } finally {
      window.removeEventListener('keydown', handleGameKey);
    }
  });

  it('never falls back to omniscient result.events for a fogged faction perspective', () => {
    const rivalEvent: GameEvent = { type: 'CityFounded', city: 99, owner: 1, name: 'Thebes', at: { q: 3, r: 3 } };
    const ownEvent: GameEvent = { type: 'CityFounded', city: 11, owner: 0, name: 'Roma', at: { q: 0, r: 0 } };
    const sampleResult: TurnResult = {
      turn: 1,
      events: [ownEvent, rivalEvent],
      events_by_player: { 0: [ownEvent] }, // seat 1 intentionally omitted
      hash: 'h1',
      finished: false,
      winner: null,
    };

    expect(observerEventsFor(sampleResult, 'god')).toEqual([ownEvent, rivalEvent]);
    expect(observerEventsFor(sampleResult, 0)).toEqual([ownEvent]);
    expect(observerEventsFor(sampleResult, 1)).toEqual([]);

    // Also verify end-to-end through the store when advancing a turn while viewing faction 1 with an empty map entry
    const { client } = makeFakeObserverClient({
      eventsForTurn: () => [ownEvent, rivalEvent],
      eventsByPlayerForTurn: () => ({ 0: [ownEvent] }),
    });
    useGame.setState({
      screen: 'game',
      client,
      humans: [],
      views: [client.view(1)],
      seat: 0,
      orders: [[]],
      errors: [[]],
      ready: [false],
      observer: {
        active: true,
        playing: false,
        speed: 1,
        perspective: 1,
        history: [{ turn: 1, save: client.save(), hash: client.hash!() }],
        cursor: 0,
      },
    });

    useGame.getState().observerStepForward();
    expect(useGame.getState().report?.events[0]).toEqual([]);
    expect(useGame.getState().report?.lines[0]).toEqual([]);
  });

  it('rebuilds report and reportHistory and clears anim on God -> faction A -> faction B switches and step-back/step-forward', () => {
    const eventsForTurn = (t: number): GameEvent[] => [
      { type: 'UnitMoved', unit: 100 + t, owner: 0, from: { q: 0, r: 0 }, to: { q: 1, r: 0 } },
      { type: 'CityFounded', city: 10 + t, owner: 0, name: `Rome-${t}`, at: { q: 0, r: 1 } },
      { type: 'CityFounded', city: 20 + t, owner: 1, name: `Egypt-${t}`, at: { q: 3, r: 3 } },
    ];
    const eventsByPlayerForTurn = (t: number): Record<number, GameEvent[]> => ({
      0: [
        { type: 'UnitMoved', unit: 100 + t, owner: 0, from: { q: 0, r: 0 }, to: { q: 1, r: 0 } },
        { type: 'CityFounded', city: 10 + t, owner: 0, name: `Rome-${t}`, at: { q: 0, r: 1 } },
      ],
      1: [
        { type: 'CityFounded', city: 20 + t, owner: 1, name: `Egypt-${t}`, at: { q: 3, r: 3 } },
      ],
    });
    const { client } = makeFakeObserverClient({ eventsForTurn, eventsByPlayerForTurn });
    useGame.setState({
      screen: 'game',
      client,
      humans: [],
      views: [client.observerView!()],
      seat: 0,
      orders: [[]],
      errors: [[]],
      ready: [false],
      observer: {
        active: true,
        playing: false,
        speed: 1,
        perspective: 'god',
        history: [{ turn: 1, save: client.save(), hash: client.hash!() }],
        cursor: 0,
      },
    });

    // Resolve turns 1 and 2 in God view
    useGame.getState().observerStepForward();
    useGame.getState().observerStepForward();
    expect(useGame.getState().views?.[0].turn).toBe(3);
    expect(useGame.getState().report?.events[0]).toHaveLength(3);
    expect(useGame.getState().reportHistory.map((r) => r.events[0].length)).toEqual([3, 3]);
    expect(useGame.getState().anim).not.toBeNull();

    // Switch God -> faction 0: report & reportHistory rebuild to faction 0 only, anim cleared
    useGame.getState().observerSetPerspective(0);
    expect(useGame.getState().anim).toBeNull();
    expect(useGame.getState().report?.turn).toBe(2);
    expect(useGame.getState().report?.events[0]).toEqual(eventsByPlayerForTurn(2)[0]);
    expect(useGame.getState().reportHistory.map((r) => r.events[0])).toEqual([
      eventsByPlayerForTurn(1)[0],
      eventsByPlayerForTurn(2)[0],
    ]);
    expect(useGame.getState().report?.lines[0].some((l) => l.text.includes('Egypt-2'))).toBe(false);

    // Switch faction 0 -> faction 1: report & reportHistory rebuild to faction 1 only, zero faction 0 leaks
    useGame.getState().observerSetPerspective(1);
    expect(useGame.getState().anim).toBeNull();
    expect(useGame.getState().report?.turn).toBe(2);
    expect(useGame.getState().report?.events[0]).toEqual(eventsByPlayerForTurn(2)[1]);
    expect(useGame.getState().reportHistory.map((r) => r.events[0])).toEqual([
      eventsByPlayerForTurn(1)[1],
      eventsByPlayerForTurn(2)[1],
    ]);
    expect(useGame.getState().report?.lines[0].some((l) => l.text.includes('Rome-2'))).toBe(false);

    // Step back from turn 3 -> turn 2 while on faction 1: report shows turn 1 faction 1 events only
    useGame.getState().observerStepBack();
    expect(useGame.getState().views?.[0].turn).toBe(2);
    expect(useGame.getState().report?.turn).toBe(1);
    expect(useGame.getState().report?.events[0]).toEqual(eventsByPlayerForTurn(1)[1]);
    expect(useGame.getState().reportHistory).toHaveLength(1);
    expect(useGame.getState().anim).toBeNull();

    // Step forward from cached turn 2 -> turn 3 while on faction 1: report shows turn 2 faction 1 events only
    useGame.getState().observerStepForward();
    expect(useGame.getState().views?.[0].turn).toBe(3);
    expect(useGame.getState().report?.turn).toBe(2);
    expect(useGame.getState().report?.events[0]).toEqual(eventsByPlayerForTurn(2)[1]);
    expect(useGame.getState().reportHistory.map((r) => r.events[0])).toEqual([
      eventsByPlayerForTurn(1)[1],
      eventsByPlayerForTurn(2)[1],
    ]);

    // Switch faction 1 -> God view: omniscient report & history restored, anim cleared
    useGame.getState().observerSetPerspective('god');
    expect(useGame.getState().anim).toBeNull();
    expect(useGame.getState().report?.events[0]).toHaveLength(3);
    expect(useGame.getState().reportHistory.map((r) => r.events[0].length)).toEqual([3, 3]);
  });
});
