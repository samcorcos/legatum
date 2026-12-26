// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { GameClient } from './client';
import { coopVsAiSetup } from './gameSetup';
import { FixtureClient } from './test/fixtureEngine';
import { FakeSocket } from './test/fakeSocket';
import { RelayRefusal } from './net/browserHost';
import { HOST_OFFLINE } from './platform/relayLobby';
import type { PlayerView, TurnResult } from './types';
import type { TrainingEngine, TrainingProgress } from './training';
import {
  IDLE_AIR,
  IDLE_IMPROVE,
  activeMapTool,
  mapToolFields,
  normalizeMapToolPatch,
  saveFile,
  useGame,
} from './store';

let nextClientFactory: (() => GameClient) | null = null;
let capturedHostingEvents: {
  tunnel?: (state: string) => void;
  refused?: (r: RelayRefusal) => void;
  error?: (message: string) => void;
} | null = null;

vi.mock('./client', async (orig) => ({
  ...(await orig<typeof import('./client')>()),
  createClient: async (): Promise<GameClient> => (nextClientFactory ? nextClientFactory() : new FixtureClient()),
}));
vi.mock('./platform/archive', () => ({
  recordGameHistory: vi.fn().mockResolvedValue(undefined),
  abandonGameHistory: vi.fn().mockResolvedValue(undefined),
}));
vi.mock('./net/hosting', async (orig) => ({
  ...(await orig<typeof import('./net/hosting')>()),
  startHosting: vi.fn(async (_relay, _announce, _resume, events) => {
    capturedHostingEvents = events ?? null;
  }),
  stopHosting: vi.fn(),
  hostingHere: vi.fn(() => false),
}));
vi.mock('./remote', async (orig) => {
  const actual = await orig<typeof import('./remote')>();
  return {
    ...actual,
    fetchStatus: vi.fn(async () => ({
      mode: 'server' as const,
      has_game: false,
      turn: 1,
      seats: [],
      is_local: true,
    })),
  };
});

beforeEach(() => {
  nextClientFactory = null;
  capturedHostingEvents = null;
  useGame.setState(useGame.getInitialState(), true);
});

afterEach(() => {
  useGame.getState().stopResolving();
  useGame.getState().leaveOnline();
  useGame.setState(useGame.getInitialState(), true);
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const dirtyOverlayPatch = {
  reportOpen: true,
  techOpen: true,
  citiesOpen: true,
  diplomacyOpen: true,
  diplomacyTeam: 2,
  diplomacyTakeover: { mode: 'war' as const, team: 2 },
  vpExpanded: true,
  goalDialog: 'Swarm' as const,
  goalDialogUnit: 7,
  freeTechsOpen: true,
  freeTechsPrompted: { 0: 3 },
  promotionModalOpen: true,
  promotionModalDismissed: { 0: 3 },
  holdReopen: { title: 'Hold', body: 'Test' } as never,
  unlockReopen: 'Writing' as const,
  eraReopen: { era: 2, first: true },
  meetingPeople: 'Rome' as const,
  territory: { open: true, claimHover: true },
  alarmSeen: [0],
  alarmStep: { 0: 1 },
  siegeSeen: { 0: { turn: 2, cities: [1] } },
  airHeld: { 0: { turn: 2, planes: [9] } },
  pingMode: true,
  mode: 'ranged' as const,
  place: { city: 1, building: 'MaribDam' as const, intent: 'build' as const, pick: null },
  air: { plane: 9, what: 'strike' as const, hover: { q: 1, r: 1 } },
  improve: { hover: { q: 2, r: 2 }, pick: { q: 2, r: 2 } },
  selection: { kind: 'city' as const, id: 1 },
};

describe('MapTool mutual exclusion and transitions', () => {
  it('enforces exclusive tool projection across all MapTool variants', () => {
    const place = { city: 1, building: 'MaribDam' as const, intent: 'build' as const, pick: null };
    const air = { plane: 9, what: 'strike' as const, hover: null };
    const improve = { hover: { q: 2, r: 2 }, pick: null };

    expect(activeMapTool(mapToolFields({ kind: 'idle' }))).toEqual({ kind: 'idle' });
    expect(activeMapTool(mapToolFields({ kind: 'ping' }))).toEqual({ kind: 'ping' });
    expect(activeMapTool(mapToolFields({ kind: 'ranged' }))).toEqual({ kind: 'ranged' });
    expect(activeMapTool(mapToolFields({ kind: 'move' }))).toEqual({ kind: 'move' });
    expect(activeMapTool(mapToolFields({ kind: 'place', place }))).toEqual({ kind: 'place', place });
    expect(activeMapTool(mapToolFields({ kind: 'air', air }))).toEqual({ kind: 'air', air });
    expect(activeMapTool(mapToolFields({ kind: 'improve', improve }))).toEqual({ kind: 'improve', improve });

    // normalizeMapToolPatch clears every competing tool when entering a new tool.
    expect(normalizeMapToolPatch({ place })).toEqual({
      pingMode: false,
      mode: 'normal',
      place,
      air: IDLE_AIR,
      improve: IDLE_IMPROVE,
    });
    expect(normalizeMapToolPatch({ air })).toEqual({
      pingMode: false,
      mode: 'normal',
      place: null,
      air,
      improve: IDLE_IMPROVE,
    });
  });

  it('entering any map tool through store actions clears all others, and select() clears pingMode', async () => {
    await useGame.getState().startGame(coopVsAiSetup('11', [{ name: 'Ann', faction: 'India' }]));
    const s = () => useGame.getState();

    // Activate pingMode (via set() to simulate online teammate availability)
    s().set({ pingMode: true });
    expect(activeMapTool(s())).toEqual({ kind: 'ping' });

    // Entering ranged clears pingMode
    s().setMode('ranged');
    expect(s()).toMatchObject({ pingMode: false, mode: 'ranged', place: null, air: IDLE_AIR, improve: IDLE_IMPROVE });

    // Entering place clears ranged mode
    const place = { city: 1, building: 'MaribDam' as const, intent: 'build' as const, pick: null };
    s().set({ place });
    expect(s()).toMatchObject({ pingMode: false, mode: 'normal', place, air: IDLE_AIR, improve: IDLE_IMPROVE });

    // Entering air clears place
    const air = { plane: 9, what: 'strike' as const, hover: null };
    s().set({ air });
    expect(s()).toMatchObject({ pingMode: false, mode: 'normal', place: null, air, improve: IDLE_IMPROVE });

    // Entering improve clears air
    const improve = { hover: { q: 1, r: 2 }, pick: null };
    s().set({ improve });
    expect(s()).toMatchObject({ pingMode: false, mode: 'normal', place: null, air: IDLE_AIR, improve });

    // Entering ping via setPingMode clears improve
    vi.spyOn(useGame.getState(), 'canPing');
    useGame.setState({ canPing: () => true });
    s().setPingMode(true);
    expect(s()).toMatchObject({ pingMode: true, mode: 'normal', place: null, air: IDLE_AIR, improve: IDLE_IMPROVE });

    // select() clears pingMode as well as all other map tools
    s().select({ kind: 'city', id: 1 });
    expect(s()).toMatchObject({
      selection: { kind: 'city', id: 1 },
      pingMode: false,
      mode: 'normal',
      place: null,
      air: IDLE_AIR,
      improve: IDLE_IMPROVE,
    });
  });
});

describe('Centralized session & transient UI resets', () => {
  it('afterLoad (loadSave) clears all stale overlays, map tools, and per-game tracking', async () => {
    await useGame.getState().startGame(coopVsAiSetup('12', [{ name: 'Ann', faction: 'India' }]));
    const save = saveFile(useGame.getState().client!, useGame.getState().views!);
    useGame.setState(dirtyOverlayPatch);

    await useGame.getState().loadSave(save);
    expect(useGame.getState()).toMatchObject({
      reportOpen: false,
      techOpen: false,
      citiesOpen: false,
      diplomacyOpen: false,
      diplomacyTeam: null,
      diplomacyTakeover: null,
      vpExpanded: false,
      goalDialog: null,
      goalDialogUnit: null,
      freeTechsOpen: false,
      freeTechsPrompted: {},
      promotionModalOpen: false,
      promotionModalDismissed: {},
      holdReopen: null,
      unlockReopen: null,
      eraReopen: null,
      meetingPeople: null,
      territory: { open: false, claimHover: false },
      alarmSeen: [],
      alarmStep: {},
      siegeSeen: {},
      airHeld: {},
      pingMode: false,
      mode: 'normal',
      place: null,
      air: IDLE_AIR,
      improve: IDLE_IMPROVE,
      training: null,
    });
  });

  it('connectRemote (first view and resetOrders reconnect) and leaveOnline clear all stale UI state', () => {
    const sockets: FakeSocket[] = [];
    vi.stubGlobal('WebSocket', class extends FakeSocket {
      constructor(url: string) {
        super(url);
        sockets.push(this);
      }
    });
    const remoteView = (turn: number): PlayerView => ({
      turn, me: 0, team: 0, units: [], cities: [], players: [{ id: 0, team: 0, alive: true, is_human: true, faction: 'India', name: 'Ann' }], finished: false,
    }) as unknown as PlayerView;

    useGame.setState({
      ...dirtyOverlayPatch,
      net: { status: { mode: 'server', has_game: true, turn: 1, seats: [], is_local: false }, mySeat: null, seats: [], conn: 'closed' },
    });
    useGame.getState().joinSeat(0, 'Ann');
    sockets[0].open();
    sockets[0].push({ type: 'welcome', seat: 0, game_id: 'g1', orders: [] });
    sockets[0].push({ type: 'view', view: remoteView(1) });

    expect(useGame.getState()).toMatchObject({
      techOpen: false,
      citiesOpen: false,
      diplomacyOpen: false,
      vpExpanded: false,
      goalDialog: null,
      freeTechsOpen: false,
      promotionModalOpen: false,
      pingMode: false,
      mode: 'normal',
      place: null,
      air: IDLE_AIR,
      improve: IDLE_IMPROVE,
      training: null,
    });

    // Dirty UI again before leaveOnline
    useGame.setState(dirtyOverlayPatch);
    useGame.getState().leaveOnline();
    expect(useGame.getState()).toMatchObject({
      client: null,
      views: null,
      screen: 'title',
      techOpen: false,
      citiesOpen: false,
      diplomacyOpen: false,
      vpExpanded: false,
      goalDialog: null,
      freeTechsOpen: false,
      promotionModalOpen: false,
      pingMode: false,
      mode: 'normal',
      place: null,
      air: IDLE_AIR,
      improve: IDLE_IMPROVE,
      selection: null,
      training: null,
    });
  });

  it('openGameReport and watchAsSpectator clear all transient overlays and active map tools', async () => {
    await useGame.getState().startGame(coopVsAiSetup('13', [{ name: 'Ann', faction: 'India' }]));
    useGame.setState({ ...dirtyOverlayPatch, outcomeDismissed: true, outcomeStage: 'reveal' });

    useGame.getState().openGameReport();
    expect(useGame.getState()).toMatchObject({
      outcomeDismissed: false,
      outcomeStage: 'report',
      selection: null,
      reportOpen: false,
      techOpen: false,
      citiesOpen: false,
      diplomacyOpen: false,
      vpExpanded: false,
      goalDialog: null,
      freeTechsOpen: false,
      promotionModalOpen: false,
      pingMode: false,
      mode: 'normal',
      place: null,
      air: IDLE_AIR,
      improve: IDLE_IMPROVE,
    });

    useGame.setState(dirtyOverlayPatch);
    useGame.getState().watchAsSpectator();
    expect(useGame.getState()).toMatchObject({
      selection: null,
      reportOpen: false,
      techOpen: false,
      citiesOpen: false,
      diplomacyOpen: false,
      vpExpanded: false,
      goalDialog: null,
      freeTechsOpen: false,
      promotionModalOpen: false,
      pingMode: false,
      mode: 'normal',
      place: null,
      air: IDLE_AIR,
      improve: IDLE_IMPROVE,
    });
  });
});

describe('Turn resolution, training driver, observer race, and hostRefusal lifecycles', () => {
  it('endTurnWithoutOrders does not leave submitEmpty sticky after an early bailout', async () => {
    vi.useFakeTimers();
    await useGame.getState().startGame(coopVsAiSetup('14', [{ name: 'Ann', faction: 'India' }]));
    const client = useGame.getState().client as FixtureClient;
    const endTurnSpy = vi.spyOn(client, 'endTurn');
    const order = { type: 'SetResearch' as const, tech: 'Philosophy' as const };
    useGame.setState({ orders: [[order]] });

    // Start endTurnWithoutOrders, then leave 'game' screen before resolveNow fires so it bails out early.
    useGame.getState().endTurnWithoutOrders();
    useGame.setState({ screen: 'title' });
    await vi.advanceTimersByTimeAsync(50);
    expect(endTurnSpy).not.toHaveBeenCalled();
    expect(useGame.getState().busy).toBeNull();

    // Return to 'game' and end turn normally: player orders must be submitted (NOT wiped by sticky submitEmpty).
    useGame.setState({ screen: 'game', ready: [false], orders: [[order]] });
    await useGame.getState().toggleReady();
    await vi.advanceTimersByTimeAsync(50);
    expect(endTurnSpy).toHaveBeenCalledWith({ 0: [order] });
  });

  it('cancels trainingDriver and clears training on exitToTitle, loadSave, and startGame', async () => {
    vi.useFakeTimers();
    const p0: TrainingProgress = {
      turn: 1,
      battles: [{ seat: 1, name: 'Test', at: { q: 1, r: 1 }, kind: 'attack', done: false, changed: false }],
      current: 0,
      done: false,
      rollouts: 0,
    };
    const stepSpy = vi.fn(() => ({ ...p0 }));
    const makeTrainingClient = () => {
      const client = new FixtureClient() as FixtureClient & TrainingEngine;
      client.trainingBegin = () => p0;
      client.trainingStep = stepSpy;
      client.trainingFinish = () => null;
      return client;
    };

    nextClientFactory = makeTrainingClient;
    await useGame.getState().startGame(coopVsAiSetup('15', [{ name: 'Ann', faction: 'India' }]));
    expect(useGame.getState().training).not.toBeNull();

    // exitToTitle must cancel the driver and clear `training` immediately.
    useGame.getState().exitToTitle();
    expect(useGame.getState().training).toBeNull();
    stepSpy.mockClear();
    await vi.advanceTimersByTimeAsync(500);
    expect(stepSpy).not.toHaveBeenCalled();

    // Replacing with a non-training game via startGame also cancels any active training driver.
    nextClientFactory = makeTrainingClient;
    await useGame.getState().startGame(coopVsAiSetup('16', [{ name: 'Ann', faction: 'India' }]));
    expect(useGame.getState().training).not.toBeNull();

    nextClientFactory = () => new FixtureClient();
    await useGame.getState().startGame(coopVsAiSetup('17', [{ name: 'Ann', faction: 'India' }]));
    expect(useGame.getState().training).toBeNull();
    stepSpy.mockClear();
    await vi.advanceTimersByTimeAsync(500);
    expect(stepSpy).not.toHaveBeenCalled();
  });

  it('observerStepBack invalidates an in-flight worker observerStepForward so late results cannot clobber the rewind', async () => {
    const viewAt = (turn: number): PlayerView => ({
      turn,
      me: 0,
      team: 0,
      width: 10,
      height: 10,
      tiles: [],
      units: [],
      cities: [],
      aircraft: [],
      players: [
        { id: 0, team: 0, alive: true, is_human: false, faction: 'India', name: 'AI 1' },
        { id: 1, team: 1, alive: true, is_human: false, faction: 'Rome', name: 'AI 2' },
      ],
      standings: [],
      diplomacy: { relations: [], proposals: [] },
      finished: false,
    }) as unknown as PlayerView;

    let loadedTurn = 2;
    let resolveWorker!: (v: { result: TurnResult; views: PlayerView[]; save: string | null }) => void;
    const cancelPending = vi.fn();
    const workerClient = {
      kind: 'wasm' as const,
      usesWorker: true,
      newGame: vi.fn(),
      load: vi.fn((save: string) => { loadedTurn = Number(save.replace('save-', '')); }),
      save: vi.fn(() => `save-${loadedTurn}`),
      hash: vi.fn(() => `h${loadedTurn}`),
      view: vi.fn(() => viewAt(loadedTurn)),
      observerView: vi.fn(() => viewAt(loadedTurn)),
      validate: vi.fn(() => []),
      endTurn: vi.fn(),
      endTurnAsync: vi.fn(() => new Promise<{ result: TurnResult; views: PlayerView[]; save: string | null }>((r) => {
        resolveWorker = r;
      })),
      cancelPending,
    } as unknown as GameClient;

    useGame.setState({
      screen: 'game',
      client: workerClient,
      humans: [],
      views: [viewAt(2)],
      seat: 0,
      orders: [[]],
      errors: [[]],
      ready: [false],
      observer: {
        active: true,
        playing: false,
        speed: 1,
        perspective: 'god',
        history: [
          { turn: 1, save: 'save-1', hash: 'h1' },
          { turn: 2, save: 'save-2', hash: 'h2' },
        ],
        cursor: 1,
      },
    });

    // Launch worker turn 2 -> 3, then immediately step back to turn 1 while worker is still in flight.
    useGame.getState().observerStepForward();
    expect(workerClient.endTurnAsync).toHaveBeenCalledOnce();

    useGame.getState().observerStepBack();
    expect(cancelPending).toHaveBeenCalledWith('Observer stepped back');
    expect(useGame.getState().observer.cursor).toBe(0);
    expect(useGame.getState().views![0].turn).toBe(1);

    // Late resolution of the stale turn 2 -> 3 worker promise must be dropped cleanly.
    resolveWorker({
      result: { turn: 2, events: [], hash: 'h3', finished: false, winner: null },
      views: [viewAt(3)],
      save: 'save-3',
    });
    await Promise.resolve();
    await Promise.resolve();

    expect(useGame.getState().observer.cursor).toBe(0);
    expect(useGame.getState().observer.history).toHaveLength(2);
    expect(useGame.getState().views![0].turn).toBe(1);

    // Stepping forward again works immediately (observerStepping was cleanly reset).
    useGame.getState().observerStepForward();
    expect(useGame.getState().observer.cursor).toBe(1);
    expect(useGame.getState().views![0].turn).toBe(2);
  });

  it('uses store hostRefusal as single source of truth (no shadowed closure duplicate)', async () => {
    useGame.setState({
      online: { relay: 'https://relay.example', build: 'b1', rules_version: 1, protocol: 1 },
    });

    const err1 = await useGame.getState().hostOnline('Room A');
    expect(err1).toBeNull();
    expect(capturedHostingEvents).not.toBeNull();

    // Relay refuses room listing: sets store error + hostRefusal.
    const refusal = new RelayRefusal('too_many', 'Too many open rooms', null);
    capturedHostingEvents!.refused!(refusal);
    expect(useGame.getState().hostRefusal).toBe(refusal);
    expect(useGame.getState().error).toBe('Too many open rooms');

    // Reconnecting while refused keeps showing the refusal message.
    capturedHostingEvents!.tunnel!('reconnecting');
    expect(useGame.getState().error).toBe('Too many open rooms');

    // Tunnel opens: clears BOTH error and store hostRefusal (previously store hostRefusal stayed stuck).
    capturedHostingEvents!.tunnel!('open');
    expect(useGame.getState().error).toBeNull();
    expect(useGame.getState().hostRefusal).toBeNull();

    // Refusal followed by a fresh hostOnline clears hostRefusal so the new room never inherits a stale closure refusal.
    capturedHostingEvents!.refused!(refusal);
    expect(useGame.getState().hostRefusal).toBe(refusal);
    const err2 = await useGame.getState().hostOnline('Room B');
    expect(err2).toBeNull();
    expect(useGame.getState().hostRefusal).toBeNull();
    capturedHostingEvents!.tunnel!('reconnecting');
    expect(useGame.getState().error).toBe(HOST_OFFLINE);
  });
});
