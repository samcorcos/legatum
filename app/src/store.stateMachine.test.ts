// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createElement } from 'react';
import { cleanup, render } from '@testing-library/react';
import type { GameClient } from './client';
import { coopVsAiSetup } from './gameSetup';
import { FixtureClient } from './test/fixtureEngine';
import { FakeSocket } from './test/fakeSocket';
import { RelayRefusal } from './net/browserHost';
import { HOST_OFFLINE } from './platform/relayLobby';
import type { PlayerView, TurnResult } from './types';
import type { TrainingEngine, TrainingFinish, TrainingProgress } from './training';
import type { SpeechRecognitionLike } from './liveFeedback';
import { LiveFeedbackPill } from './ui/LiveFeedbackPill';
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
  cleanup();
  useGame.getState().stopResolving();
  useGame.getState().leaveOnline();
  useGame.setState(useGame.getInitialState(), true);
  delete (window as unknown as Record<string, unknown>).SpeechRecognition;
  delete (window as unknown as Record<string, unknown>).webkitSpeechRecognition;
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
  goalDialog: 'Broadcast' as const,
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
  forgeAsked: { 0: [1] },
  airHeld: { 0: { turn: 2, planes: [9] } },
  pingMode: true,
  pinMode: true,
  mode: 'ranged' as const,
  place: { city: 1, building: 'MaribDam' as const, intent: 'build' as const, pick: null },
  air: { plane: 9, what: 'strike' as const, hover: { q: 1, r: 1 } },
  improve: { hover: { q: 2, r: 2 }, pick: { q: 2, r: 2 } },
  selection: { kind: 'city' as const, id: 1 },
};

describe('MapTool mutual exclusion and transitions', () => {
  it('enforces exclusive tool projection across all MapTool variants and ignores passive hover over explicit tools', () => {
    const place = { city: 1, building: 'MaribDam' as const, intent: 'build' as const, pick: null };
    const air = { plane: 9, what: 'strike' as const, hover: null };
    const improvePick = { hover: null, pick: { q: 2, r: 2 } };
    const improveHover = { hover: { q: 2, r: 2 }, pick: null };

    expect(activeMapTool(mapToolFields({ kind: 'idle' }))).toEqual({ kind: 'idle' });
    expect(activeMapTool(mapToolFields({ kind: 'ping' }))).toEqual({ kind: 'ping' });
    expect(activeMapTool(mapToolFields({ kind: 'pin' }))).toEqual({ kind: 'pin' });
    expect(activeMapTool(mapToolFields({ kind: 'ranged' }))).toEqual({ kind: 'ranged' });
    expect(activeMapTool(mapToolFields({ kind: 'move' }))).toEqual({ kind: 'move' });
    expect(activeMapTool(mapToolFields({ kind: 'place', place }))).toEqual({ kind: 'place', place });
    expect(activeMapTool(mapToolFields({ kind: 'air', air }))).toEqual({ kind: 'air', air });
    expect(activeMapTool(mapToolFields({ kind: 'improve', improve: improvePick }))).toEqual({ kind: 'improve', improve: improvePick });
    // Passive hover without a pick is not an armed map tool.
    expect(activeMapTool({ ...mapToolFields({ kind: 'idle' }), improve: improveHover })).toEqual({ kind: 'idle' });

    // normalizeMapToolPatch clears every competing tool when entering a new explicit tool or intentional pick.
    expect(normalizeMapToolPatch({ place })).toEqual({
      pingMode: false,
      pinMode: false,
      mode: 'normal',
      place,
      air: IDLE_AIR,
      improve: IDLE_IMPROVE,
    });
    expect(normalizeMapToolPatch({ air })).toEqual({
      pingMode: false,
      pinMode: false,
      mode: 'normal',
      place: null,
      air,
      improve: IDLE_IMPROVE,
    });
    expect(normalizeMapToolPatch({ improve: improvePick })).toEqual({
      pingMode: false,
      pinMode: false,
      mode: 'normal',
      place: null,
      air: IDLE_AIR,
      improve: improvePick,
    });

    // Passive improvement hover is ignored whenever an explicit tool is armed, preserving the armed tool.
    for (const armed of [
      mapToolFields({ kind: 'ping' }),
      mapToolFields({ kind: 'ranged' }),
      mapToolFields({ kind: 'move' }),
      mapToolFields({ kind: 'place', place }),
      mapToolFields({ kind: 'air', air }),
    ]) {
      expect(normalizeMapToolPatch({ improve: improveHover }, armed)).toEqual({});
    }
    // Without an explicit tool, passive hover passes through cleanly.
    expect(normalizeMapToolPatch({ improve: improveHover }, mapToolFields({ kind: 'idle' }))).toEqual({ improve: improveHover });
  });

  it('entering any map tool through store actions clears all others, passive hover preserves Ping, and select/auto-selection clears tools', async () => {
    await useGame.getState().startGame(coopVsAiSetup('11', [{ name: 'Ann', faction: 'India' }]));
    const s = () => useGame.getState();

    // Activate pingMode (via set() to simulate online teammate availability)
    s().set({ pingMode: true });
    expect(activeMapTool(s())).toEqual({ kind: 'ping' });

    // Passive improvement hover while Ping is armed is ignored and keeps Ping armed.
    s().set({ improve: { hover: { q: 1, r: 2 }, pick: null } });
    expect(s()).toMatchObject({ pingMode: true, improve: IDLE_IMPROVE });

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

    // Intentional improve.pick clears air
    const improve = { hover: null, pick: { q: 1, r: 2 } };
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
      pinMode: false,
      mode: 'normal',
      place: null,
      air: IDLE_AIR,
      improve: IDLE_IMPROVE,
    });

    // Empty nextUnit() clears armed tools alongside selection.
    const view = s().views![0];
    useGame.setState({ views: [{ ...view, units: [], aircraft: [] }], selection: { kind: 'city', id: 1 } });
    s().setMode('ranged');
    expect(s().mode).toBe('ranged');
    s().nextUnit();
    expect(s()).toMatchObject({ selection: null, mode: 'normal', pingMode: false, place: null, air: IDLE_AIR, improve: IDLE_IMPROVE });

    // Targetless treasury openDecision() clears armed tools alongside selection.
    s().setMode('move');
    expect(s().mode).toBe('move');
    s().openDecision({ kind: 'treasury', id: -1, label: 'Treasury low', target: null } as never);
    expect(s()).toMatchObject({ selection: null, mode: 'normal', pingMode: false, place: null, air: IDLE_AIR, improve: IDLE_IMPROVE });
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
      forgeAsked: {},
      airHeld: {},
      pingMode: false,
      pinMode: false,
      mode: 'normal',
      place: null,
      air: IDLE_AIR,
      improve: IDLE_IMPROVE,
      training: null,
    });
  });

  it('connectRemote (first view, same-turn preserve, changed-turn resetOrders) and leaveOnline manage UI state cleanly', () => {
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
      pinMode: false,
      mode: 'normal',
      place: null,
      air: IDLE_AIR,
      improve: IDLE_IMPROVE,
      training: null,
    });

    // Same-turn view update (no turn report, resetOrders=false) must preserve open overlays, selection, and armed tool.
    useGame.setState({
      techOpen: true,
      citiesOpen: true,
      diplomacyOpen: true,
      mode: 'ranged',
      selection: { kind: 'city', id: 1 },
    });
    sockets[0].push({ type: 'view', view: remoteView(1) });
    expect(useGame.getState()).toMatchObject({
      techOpen: true,
      citiesOpen: true,
      diplomacyOpen: true,
      mode: 'ranged',
      selection: { kind: 'city', id: 1 },
    });

    // Changed-turn view with no turn report (reconnect skipping turn report -> resetOrders=true) must reset session UI.
    useGame.setState(dirtyOverlayPatch);
    sockets[0].push({ type: 'view', view: remoteView(2) });
    expect(useGame.getState()).toMatchObject({
      techOpen: false,
      citiesOpen: false,
      diplomacyOpen: false,
      vpExpanded: false,
      goalDialog: null,
      freeTechsOpen: false,
      promotionModalOpen: false,
      pingMode: false,
      pinMode: false,
      mode: 'normal',
      place: null,
      air: IDLE_AIR,
      improve: IDLE_IMPROVE,
      selection: null,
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
      pinMode: false,
      mode: 'normal',
      place: null,
      air: IDLE_AIR,
      improve: IDLE_IMPROVE,
      selection: null,
      training: null,
    });
  });

  it('joining an online game after solo play resets live feedback opt-in, consent, and notes so no mic controller starts', async () => {
    const startSpy = vi.fn();
    let created = 0;
    class FakeRecognition implements SpeechRecognitionLike {
      continuous = false;
      interimResults = false;
      lang = '';
      onstart: (() => void) | null = null;
      onend: (() => void) | null = null;
      onerror: ((ev: { error?: string }) => void) | null = null;
      onspeechstart: (() => void) | null = null;
      onspeechend: (() => void) | null = null;
      onresult: SpeechRecognitionLike['onresult'] = null;
      start = startSpy;
      stop = vi.fn();
      abort = vi.fn();
      constructor() { created++; }
    }
    (window as unknown as Record<string, unknown>).SpeechRecognition = FakeRecognition;

    const sockets: FakeSocket[] = [];
    vi.stubGlobal('WebSocket', class extends FakeSocket {
      constructor(url: string) {
        super(url);
        sockets.push(this);
      }
    });

    await useGame.getState().startGame(coopVsAiSetup('19', [{ name: 'Ann', faction: 'India' }]));
    useGame.setState({
      liveFeedbackEnabled: true,
      liveFeedbackConsented: true,
      liveFeedback: [{ turn: 1, ts: '2026-01-01T00:00:00.000Z', text: 'Solo note should not leak' }],
    });

    // Exit to title and join a remote room as an active player.
    useGame.getState().goto('title');
    useGame.setState({
      net: { status: { mode: 'server', has_game: true, turn: 1, seats: [], is_local: false }, mySeat: null, seats: [], conn: 'closed' },
    });
    useGame.getState().joinSeat(0, 'Ann');
    sockets[0].open();
    sockets[0].push({ type: 'welcome', seat: 0, game_id: 'g-online', orders: [] });
    sockets[0].push({
      type: 'view',
      view: {
        turn: 1, me: 0, team: 0, units: [], cities: [],
        players: [{ id: 0, team: 0, alive: true, is_human: true, faction: 'India', name: 'Ann' }],
        finished: false,
      } as unknown as PlayerView,
    });

    expect(useGame.getState()).toMatchObject({
      liveFeedbackEnabled: false,
      liveFeedbackConsented: false,
      liveFeedback: [],
    });

    // Mounting LiveFeedbackPill (as GameScreen does for an active player) must render nothing and start no controller.
    const { container } = render(createElement(LiveFeedbackPill));
    expect(container.firstChild).toBeNull();
    expect(created).toBe(0);
    expect(startSpy).not.toHaveBeenCalled();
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
      pinMode: false,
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
      pinMode: false,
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

  it('cancels trainingDriver on valid loadSave and startGame replacement', async () => {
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

    // Create a valid non-training save to load later.
    await useGame.getState().startGame(coopVsAiSetup('15', [{ name: 'Ann', faction: 'India' }]));
    const plainSave = saveFile(useGame.getState().client!, useGame.getState().views!);

    // Start a training game, then replace it via loadSave(plainSave).
    nextClientFactory = makeTrainingClient;
    await useGame.getState().startGame(coopVsAiSetup('16', [{ name: 'Ann', faction: 'India' }]));
    expect(useGame.getState().training).not.toBeNull();

    nextClientFactory = () => new FixtureClient();
    await useGame.getState().loadSave(plainSave);
    expect(useGame.getState().error).toBeNull();
    expect(useGame.getState().training).toBeNull();
    stepSpy.mockClear();
    await vi.advanceTimersByTimeAsync(500);
    expect(stepSpy).not.toHaveBeenCalled();

    // Replacing a training game via startGame also cancels the old driver.
    nextClientFactory = makeTrainingClient;
    await useGame.getState().startGame(coopVsAiSetup('17', [{ name: 'Ann', faction: 'India' }]));
    expect(useGame.getState().training).not.toBeNull();

    nextClientFactory = () => new FixtureClient();
    await useGame.getState().startGame(coopVsAiSetup('18', [{ name: 'Ann', faction: 'India' }]));
    expect(useGame.getState().training).toBeNull();
    stepSpy.mockClear();
    await vi.advanceTimersByTimeAsync(500);
    expect(stepSpy).not.toHaveBeenCalled();
  });

  it('preserves and restarts Training search across Title -> Resume (unfinished, waiting, and applied) and rejected loadSave', async () => {
    vi.useFakeTimers();
    const makeProgress = (turn: number, done: boolean, changed = false): TrainingProgress => ({
      turn,
      battles: [{ seat: 1, name: 'Lugano', at: { q: 1, r: 1 }, kind: 'attack', done, changed }],
      current: done ? null : 0,
      done,
      rollouts: done ? 4 : 1,
    });

    const createTrackedTrainingClient = (stepsToFinish: number) => {
      const client = new FixtureClient() as FixtureClient & TrainingEngine;
      const stepsByTurn = new Map<number, number>();
      const finishedTurns: number[] = [];
      const beginSpy = vi.fn(() => {
        const turn = client.view(0).turn;
        // Only turn 1 has a training battle in these tests so resolving to turn 2 doesn't start a second finish in the same timer tick.
        if (turn > 1) return null;
        return makeProgress(turn, false);
      });
      const stepSpy = vi.fn(() => {
        const turn = client.view(0).turn;
        const steps = (stepsByTurn.get(turn) ?? 0) + 1;
        stepsByTurn.set(turn, steps);
        return makeProgress(turn, steps >= stepsToFinish, steps >= stepsToFinish);
      });
      const finishSpy = vi.fn((): TrainingFinish => {
        const turn = client.view(0).turn;
        finishedTurns.push(turn);
        return { turn, progress: makeProgress(turn, true, true), lines: [] };
      });
      const endTurnSpy = vi.spyOn(client, 'endTurn');
      // Expose a worker endTurnAsync spy to prove Training turns never bypass trainingFinish via the worker path.
      const endTurnAsyncSpy = vi.fn();
      Object.defineProperty(client, 'usesWorker', { value: true, configurable: true });
      Object.defineProperty(client, 'endTurnAsync', { value: endTurnAsyncSpy, configurable: true });
      client.trainingBegin = beginSpy;
      client.trainingStep = stepSpy;
      client.trainingFinish = finishSpy;
      return { client, beginSpy, stepSpy, finishSpy, endTurnSpy, endTurnAsyncSpy, finishedTurns };
    };

    // 1) Unfinished search: Title (goto('title')) pauses timers; Resume (goto('game')) restarts; End Turn resolves once via finish().
    const t1 = createTrackedTrainingClient(2);
    nextClientFactory = () => t1.client;
    await useGame.getState().startGame(coopVsAiSetup('21', [{ name: 'Ann', faction: 'India' }]));
    expect(useGame.getState().training).not.toBeNull();
    expect(t1.beginSpy).toHaveBeenCalledTimes(1);

    useGame.getState().goto('title');
    expect(useGame.getState().training).toBeNull();
    t1.stepSpy.mockClear();
    await vi.advanceTimersByTimeAsync(500);
    expect(t1.stepSpy).not.toHaveBeenCalled();

    useGame.getState().goto('game');
    expect(t1.beginSpy).toHaveBeenCalledTimes(2);
    expect(useGame.getState().training).not.toBeNull();

    await useGame.getState().toggleReady();
    expect(useGame.getState().training?.waiting).toBe(true);
    await vi.advanceTimersByTimeAsync(200);
    expect(t1.finishSpy).toHaveBeenCalledTimes(1);
    expect(t1.endTurnSpy).toHaveBeenCalledTimes(1);
    expect(t1.endTurnAsyncSpy).not.toHaveBeenCalled();
    expect(useGame.getState().views![0].turn).toBe(2);

    // 2) Leaving to Title while waiting on training unwinds busy & ready, drops the pending turn, and Resume + End Turn resolves once.
    const t2 = createTrackedTrainingClient(5);
    nextClientFactory = () => t2.client;
    await useGame.getState().startGame(coopVsAiSetup('22', [{ name: 'Ann', faction: 'India' }]));
    await useGame.getState().toggleReady();
    expect(useGame.getState().busy).toBe('Resolving turn…');
    expect(useGame.getState().ready).toEqual([true]);
    expect(useGame.getState().training?.waiting).toBe(true);

    useGame.getState().goto('title');
    expect(useGame.getState().busy).toBeNull();
    expect(useGame.getState().ready).toEqual([false]);
    expect(useGame.getState().training).toBeNull();
    await vi.advanceTimersByTimeAsync(500);
    expect(t2.endTurnSpy).not.toHaveBeenCalled();
    expect(useGame.getState().views![0].turn).toBe(1);

    useGame.getState().goto('game');
    expect(useGame.getState().training).not.toBeNull();
    await useGame.getState().toggleReady();
    await vi.advanceTimersByTimeAsync(500);
    expect(t2.finishSpy).toHaveBeenCalledTimes(1);
    expect(t2.endTurnSpy).toHaveBeenCalledTimes(1);
    expect(t2.endTurnAsyncSpy).not.toHaveBeenCalled();
    expect(useGame.getState().views![0].turn).toBe(2);

    // 3) Already-finished (applied) search: Title -> Resume preserves applied result without calling trainingBegin again.
    const t3 = createTrackedTrainingClient(1);
    nextClientFactory = () => t3.client;
    await useGame.getState().startGame(coopVsAiSetup('23', [{ name: 'Ann', faction: 'India' }]));
    await vi.advanceTimersByTimeAsync(100);
    expect(t3.finishSpy).toHaveBeenCalledTimes(1);
    expect(t3.beginSpy).toHaveBeenCalledTimes(1);

    useGame.getState().goto('title');
    useGame.getState().goto('game');
    // Preserves already-applied search: trainingBegin is NOT called a second time for turn 1.
    expect(t3.beginSpy).toHaveBeenCalledTimes(1);

    await useGame.getState().toggleReady();
    await vi.advanceTimersByTimeAsync(50);
    expect(t3.endTurnSpy).toHaveBeenCalledTimes(1);
    expect(t3.endTurnAsyncSpy).not.toHaveBeenCalled();
    expect(useGame.getState().views![0].turn).toBe(2);
    expect(useGame.getState().report?.lines[0].some((l) => l.text.startsWith('Training:'))).toBe(true);

    // 4) Rejected loadSave with a pending search restores training and resolves cleanly once.
    const t4 = createTrackedTrainingClient(2);
    nextClientFactory = () => t4.client;
    await useGame.getState().startGame(coopVsAiSetup('24', [{ name: 'Ann', faction: 'India' }]));
    const rejectedSave = {
      ...saveFile(useGame.getState().client!, useGame.getState().views!),
      client: 'mock' as unknown as 'wasm',
    };
    await useGame.getState().loadSave(rejectedSave);
    expect(useGame.getState().error).toContain('retired TypeScript engine');
    expect(useGame.getState().client).toBe(t4.client);
    expect(useGame.getState().training).not.toBeNull();
    expect(t4.beginSpy).toHaveBeenCalledTimes(2);

    await useGame.getState().toggleReady();
    await vi.advanceTimersByTimeAsync(300);
    expect(t4.finishSpy).toHaveBeenCalledTimes(1);
    expect(t4.endTurnSpy).toHaveBeenCalledTimes(1);
    expect(t4.endTurnAsyncSpy).not.toHaveBeenCalled();
    expect(useGame.getState().views![0].turn).toBe(2);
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
    expect(useGame.getState().error).toBe(refusal.message);

    // Reconnecting while refused keeps showing the refusal message.
    capturedHostingEvents!.tunnel!('reconnecting');
    expect(useGame.getState().error).toBe(refusal.message);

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
