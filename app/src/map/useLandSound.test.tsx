// @vitest-environment happy-dom
import { act, createElement } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useGame } from '../store';
import type { PlayerView, Terrain } from '../types';
import { registerMapCamera } from './camera';
import { hexToPixel } from '../hex';
import { HEX_SIZE } from './render';
import * as sound from '../feel/sound';
import { useLandSound } from './useLandSound';

function viewWithTerrain(terrain: Terrain): PlayerView {
  const width = 5;
  const height = 5;
  const tiles = Array.from({ length: width * height }, () => ({
    explored: true,
    visible: true,
    terrain,
    owner: null,
  }));
  return { width, height, me: 0, turn: 1, tiles, cities: [], units: [], players: [] } as unknown as PlayerView;
}

function Harness() {
  useLandSound();
  return null;
}

let unregisterCamera: (() => void) | null = null;

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.useFakeTimers();
  useGame.setState(useGame.getInitialState(), true);
  const center = hexToPixel({ q: 2, r: 2 }, HEX_SIZE);
  unregisterCamera = registerMapCamera({
    viewport: () => ({ x: center.x, y: center.y, zoom: 1, w: 800, h: 600 }),
    center: () => {},
    wholeMap: () => {},
  });
});

afterEach(() => {
  unregisterCamera?.();
  unregisterCamera = null;
  document.body.innerHTML = '';
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe('useLandSound', () => {
  it('applies hysteresis during panning, but resets immediately on seat or client change', () => {
    const spy = vi.spyOn(sound, 'setAmbience');
    const grass = viewWithTerrain('Grassland');
    const desert = viewWithTerrain('Desert');
    const ocean = viewWithTerrain('Ocean');
    const clientA = { kind: 'local' } as unknown as ReturnType<typeof useGame.getState>['client'];
    const clientB = { kind: 'local' } as unknown as ReturnType<typeof useGame.getState>['client'];

    useGame.setState({ client: clientA, seat: 0, views: [grass, desert] });
    const host = document.body.appendChild(document.createElement('div'));
    const root = createRoot(host);
    act(() => root.render(createElement(Harness)));

    // First reading applies immediately.
    expect(spy).toHaveBeenLastCalledWith('birds');
    spy.mockClear();

    // Same game + seat: a single reading of a different terrain does not flip ambience (hysteresis).
    useGame.setState({ views: [ocean, desert] });
    act(() => { vi.advanceTimersByTime(1500); });
    expect(spy).not.toHaveBeenCalled();
    // Second consecutive reading agrees and flips ambience.
    act(() => { vi.advanceTimersByTime(1500); });
    expect(spy).toHaveBeenLastCalledWith('sea');
    spy.mockClear();

    // Seat change resets hysteresis immediately (single reading applies right away, no spurious null).
    act(() => { useGame.setState({ seat: 1 }); });
    expect(spy).toHaveBeenCalledTimes(1);
    expect(spy).toHaveBeenLastCalledWith('wind');
    spy.mockClear();

    // Game (client) change resets hysteresis immediately too.
    act(() => { useGame.setState({ client: clientB, seat: 0, views: [grass] }); });
    expect(spy).toHaveBeenCalledTimes(1);
    expect(spy).toHaveBeenLastCalledWith('birds');
    spy.mockClear();

    // Unmount silences ambience.
    act(() => root.unmount());
    expect(spy).toHaveBeenLastCalledWith(null);
  });
});
