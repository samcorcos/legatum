// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { postGame } from '../postgame';
import type { GameHistory, PlayerView, Terrain } from '../types';
import type { ExportReplayCallbacks, ReplayExportHandle } from '../replayExporter';

let capturedCallbacks: ExportReplayCallbacks | null = null;
let capturedCancel = vi.fn();

vi.mock('../replayExporter', async (original) => {
  const actual = await original<typeof import('../replayExporter')>();
  return {
    ...actual,
    canExportReplay: () => true,
    exportReplayVideo: vi.fn((_view: PlayerView, _pg: unknown, cbs: ExportReplayCallbacks): ReplayExportHandle => {
      capturedCallbacks = cbs;
      capturedCancel = vi.fn();
      return { cancel: capturedCancel };
    }),
  };
});

vi.mock('../timelapseRecorder', async (original) => {
  const actual = await original<typeof import('../timelapseRecorder')>();
  return {
    ...actual,
    isTimelapseRecordingSupported: () => true,
  };
});

import { Game } from '../wasm-pkg/legatum.js';
import { MapReplay } from './MapReplay';

let cachedReplayBase: PlayerView | null = null;
function replayBase(): PlayerView {
  if (!cachedReplayBase) {
    const setup = JSON.parse(Game.standard_setup('1', 'Switzerland', 'Rome', 'Switzerland', 'Rome'));
    const g = new Game(JSON.stringify(setup));
    try { cachedReplayBase = JSON.parse(g.view(0)) as PlayerView; } finally { g.free(); }
  }
  return structuredClone(cachedReplayBase);
}

function makeReplayView(): PlayerView {
  const base = replayBase();
  const width = 4;
  const height = 3;
  const terrain: Terrain[] = new Array(width * height).fill('Grassland');
  const history: GameHistory = {
    first_turn: 1,
    empires: [
      { vp: [0, 2, 5], cities: [1, 1, 2], population: [1, 2, 4], science: [2, 3, 4], gold: [50, 60, 70], army: [10, 15, 20], techs: [0, 1, 1] },
      { vp: [0, 1, 1], cities: [1, 1, 1], population: [1, 1, 1], science: [2, 2, 2], gold: [50, 50, 50], army: [10, 10, 10], techs: [0, 0, 0] },
    ],
    owner_deltas: [[[1, 0], [6, 1]], [[2, 0]], [[3, 0]]],
    city_events: [
      { kind: 'Founded', turn: 1, tile: 1, owner: 0, name: 'Bern', capital: true },
      { kind: 'Founded', turn: 1, tile: 6, owner: 1, name: 'Rome', capital: true },
    ],
    chronicle: [
      { kind: 'Captured', turn: 2, city: 'Rome', by: 0, from: 1 },
      { kind: 'Won', turn: 3, team: 0, reason: 'Held 5 VP' },
    ],
  };
  const proto = base.players[0]!;
  return {
    ...base,
    me: 0,
    team: 0,
    turn: 3,
    width,
    height,
    winner: 0,
    finished: true,
    standings: [],
    players: [
      { ...proto, id: 0, team: 0, faction: 'Switzerland', alive: true, name: 'Switzerland' },
      { ...proto, id: 1, team: 1, faction: 'Rome', alive: true, name: 'Rome' },
    ],
    tiles: terrain.map((t) => ({ explored: true, visible: true, terrain: t, ruin: false, owner: null })),
    replay_terrain: terrain,
    history,
  };
}

beforeEach(() => {
  capturedCallbacks = null;
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} });
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue({
    canvas: { width: 560, height: 320 },
    setTransform: vi.fn(),
    clearRect: vi.fn(),
    fillRect: vi.fn(),
    strokeRect: vi.fn(),
    drawImage: vi.fn(),
    beginPath: vi.fn(),
    closePath: vi.fn(),
    moveTo: vi.fn(),
    lineTo: vi.fn(),
    arc: vi.fn(),
    fill: vi.fn(),
    stroke: vi.fn(),
    save: vi.fn(),
    restore: vi.fn(),
  } as unknown as CanvasRenderingContext2D);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe('MapReplay export phase state machine (#3256)', () => {
  it('eliminates pre-first-progress dead zone, disables live playback during recording/finalizing, and handles done/cancel/error phases', () => {
    const view = makeReplayView();
    const pg = postGame(view)!;
    render(<MapReplay pg={pg} view={view} focus={null} onFocus={() => {}} />);

    const playBtn = () => screen.getByTestId('replay-play-btn') as HTMLButtonElement;
    const scrubber = () => screen.getByTestId('replay-scrubber') as HTMLInputElement;
    const speedBtns = () => screen.getAllByRole('radio') as HTMLButtonElement[];

    expect(playBtn().disabled).toBe(false);
    expect(scrubber().disabled).toBe(false);

    // Click Download video: our mock does NOT call onProgress synchronously, proving there is no pre-first-progress dead zone.
    fireEvent.click(screen.getByTestId('replay-export-btn'));
    const live = screen.getByTestId('replay-export-progress');
    expect(live.getAttribute('data-export-phase')).toBe('recording');
    expect(live.textContent).toContain('Exporting 0%');

    // Live playback controls and chronicle jumps are disabled while exporting.
    expect(playBtn().disabled).toBe(true);
    expect(scrubber().disabled).toBe(true);
    expect(speedBtns().every((b) => b.disabled)).toBe(true);
    const chronBtns = [...screen.getByTestId('replay-chronicle').querySelectorAll<HTMLButtonElement>('button')];
    expect(chronBtns.every((b) => b.disabled)).toBe(true);

    // Transition to finalizing phase: controls stay disabled, Cancel stays active and calls handle.cancel().
    act(() => { capturedCallbacks?.onFinalizing?.(); });
    expect(screen.getByTestId('replay-export-progress').getAttribute('data-export-phase')).toBe('finalizing');
    expect(screen.getByTestId('replay-export-progress').textContent).toContain('Finalizing');
    expect(playBtn().disabled).toBe(true);

    fireEvent.click(screen.getByTestId('replay-export-cancel'));
    expect(capturedCancel).toHaveBeenCalledOnce();
    expect(screen.queryByTestId('replay-export-progress')).toBeNull();
    expect(playBtn().disabled).toBe(false);

    // Start again and complete cleanly -> done status, playback re-enabled.
    fireEvent.click(screen.getByTestId('replay-export-btn'));
    act(() => { capturedCallbacks?.onComplete?.('legatum-timelapse-t1-t3.webm', 4096); });
    expect(screen.getByTestId('replay-export-status').textContent).toBe('Saved legatum-timelapse-t1-t3.webm');
    expect(playBtn().disabled).toBe(false);

    // Start again and fail -> error status, playback re-enabled.
    fireEvent.click(screen.getByTestId('replay-export-btn'));
    act(() => { capturedCallbacks?.onError?.('Keep this tab in front and try again.'); });
    expect(screen.getByTestId('replay-export-status').textContent).toBe('Keep this tab in front and try again.');
    expect(playBtn().disabled).toBe(false);
  });
});
