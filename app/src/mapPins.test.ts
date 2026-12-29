// @vitest-environment happy-dom
import { act, createElement } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { FixtureClient } from './test/fixtureEngine';
import { coopVsAiSetup } from './gameSetup';
import { hexEq } from './hex';
import { addPin, editPins, openPins, pinBlocked, pinTooClose, pinsOf, removePin, usePins } from './mapPins';
import { pinKey, useGame } from './store';
import { useMapLens } from './map/useMapLens';
import type { PlayerView } from './types';

vi.mock('./client', async (orig) => ({ ...(await orig<typeof import('./client')>()), createClient: async () => new FixtureClient() }));
vi.mock('./platform/archive', () => ({
  recordGameHistory: vi.fn().mockResolvedValue(undefined),
  abandonGameHistory: vi.fn().mockResolvedValue(undefined),
}));
(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const SLOT = 'legatum.city-pins.v1';
const start = () => useGame.getState().startGame(coopVsAiSetup('42', [{ name: 'Ada', faction: 'India' }]));
const view = (): PlayerView => useGame.getState().views![0];

beforeEach(() => {
  localStorage.clear();
  usePins.setState({ games: {} });
  useGame.setState(useGame.getInitialState(), true);
});
afterEach(() => { useGame.getState().stopResolving(); });

describe('kept pins', () => {
  it('keeps each game and player apart, and forgets a game with no pins', () => {
    editPins('a:0', () => [{ q: 1, r: 2 }]);
    editPins('b:0', () => [{ q: 3, r: 4 }]);
    expect(pinsOf(usePins.getState().games, 'a:0')).toEqual([{ q: 1, r: 2 }]);
    editPins('a:0', () => []);
    expect(JSON.parse(localStorage.getItem(SLOT)!)).toEqual({ 'b:0': [{ q: 3, r: 4 }] });
  });

  it('takes a pin off what another tab saved, and shows that tab\'s pins', () => {
    editPins('a:0', () => [{ q: 1, r: 1 }]);
    localStorage.setItem(SLOT, JSON.stringify({ 'a:0': [{ q: 1, r: 1 }, { q: 5, r: 5 }] }));
    removePin('a:0', { q: 1, r: 1 });
    // Taken off already: a second click from a stale tab must not put it back.
    removePin('a:0', { q: 1, r: 1 });
    expect(pinsOf(usePins.getState().games, 'a:0')).toEqual([{ q: 5, r: 5 }]);
    localStorage.setItem(SLOT, JSON.stringify({ 'a:0': [{ q: 7, r: 7 }] }));
    window.dispatchEvent(new StorageEvent('storage', { key: SLOT }));
    expect(pinsOf(usePins.getState().games, 'a:0')).toEqual([{ q: 7, r: 7 }]);
  });

  it('keeps every pin while the browser refuses to save', () => {
    editPins('a:0', () => [{ q: 1, r: 1 }]);
    const real = localStorage;
    vi.stubGlobal('localStorage', { getItem: (k: string) => real.getItem(k), setItem: () => { throw new Error('full'); } });
    editPins('a:0', (pins) => [...pins, { q: 5, r: 5 }]);
    editPins('a:0', (pins) => [...pins, { q: 9, r: 9 }]);
    expect(JSON.parse(localStorage.getItem(SLOT)!)['a:0']).toHaveLength(1);
    vi.unstubAllGlobals();
    // Another tab takes off the saved pin: this page keeps its unsaved ones, and never brings that pin back.
    localStorage.setItem(SLOT, '{}');
    window.dispatchEvent(new StorageEvent('storage', { key: SLOT }));
    const mine = [{ q: 5, r: 5 }, { q: 9, r: 9 }];
    expect(pinsOf(usePins.getState().games, 'a:0')).toEqual(mine);
    editPins('a:0', (pins) => pins);
    expect(JSON.parse(localStorage.getItem(SLOT)!)['a:0']).toEqual(mine);
  });

  it('remembers the last 32 games', () => {
    for (let i = 0; i < 40; i++) editPins(`g${i}:0`, () => [{ q: i, r: 0 }]);
    const kept = Object.keys(usePins.getState().games);
    expect(kept).toHaveLength(32);
    expect(kept.at(-1)).toBe('g39:0');
  });

  it('reads past damaged browser storage', () => {
    localStorage.setItem(SLOT, JSON.stringify({ x: 'no', y: [{ q: 1.5, r: 0 }, { q: 2, r: 2 }, null] }));
    editPins('z', () => [{ q: 0, r: 0 }]);
    expect(usePins.getState().games).toEqual({ y: [{ q: 2, r: 2 }], z: [{ q: 0, r: 0 }] });
    localStorage.setItem(SLOT, '{');
    expect(() => editPins('z', () => [])).not.toThrow();
  });
});

describe('pins on a real map', () => {
  it('adds a pin only where it still fits the pins another tab saved', async () => {
    await start();
    const far = { q: 100, r: 100 };
    localStorage.setItem(SLOT, JSON.stringify({ k: [far] }));
    addPin(view(), 'k', { q: 101, r: 100 });
    addPin(view(), 'k', far);
    expect(pinsOf(usePins.getState().games, 'k')).toEqual([far]);
    addPin(view(), 'k', { q: 120, r: 100 });
    expect(pinsOf(usePins.getState().games, 'k')).toHaveLength(2);
  });

  it('drops a pin once a city stands there, and marks one that can no longer take a city', async () => {
    await start();
    const v = view(), city = v.cities[0].pos, beside = { q: city.q + 1, r: city.r };
    expect(openPins(v, [city, beside])).toEqual([beside]);
    expect(pinBlocked(v, beside)).toBe(true);
  });

  it('while pinning, a pinned site keeps its shading, clears the tiles too close to it, and leaves the top three', async () => {
    await start();
    const got: { current: ReturnType<typeof useMapLens> | null } = { current: null };
    const root = createRoot(document.body.appendChild(document.createElement('div')));
    const Probe = () => { got.current = useMapLens(useGame((s) => s.views?.[0] ?? null), null, 0, []); return null; };
    act(() => root.render(createElement(Probe)));
    expect(got.current!.lens).toBe('default');
    act(() => useGame.getState().setPinMode(true));
    expect(got.current!.lens).toBe('settle');
    const before = got.current!.sites, best = before.find((s) => s.rank === 1) ?? before[0];
    expect(best).toBeTruthy();
    act(() => editPins(pinKey(useGame.getState())!, () => [best.pos]));
    const after = got.current!.sites;
    expect(after.length).toBeLessThan(before.length);
    expect(after.find((s) => hexEq(s.pos, best.pos))?.rank).toBeNull();
    expect(after.filter((s) => pinTooClose(view(), [best.pos], s.pos))).toEqual([]);
    // Done pinning: the site is an ordinary one again, so a Settler can be sent to it.
    act(() => useGame.getState().setPinMode(false));
    act(() => got.current!.setLens('settle'));
    expect(got.current!.sites).toHaveLength(before.length);
    // A pin whose city stands is forgotten, not only hidden.
    act(() => editPins(pinKey(useGame.getState())!, () => [best.pos, view().cities[0].pos]));
    expect(pinsOf(usePins.getState().games, pinKey(useGame.getState()))).toEqual([best.pos]);
    act(() => root.unmount());
  });

  it('is private to the game and player, never an order, and off for a watcher or a finished game', async () => {
    await start();
    const s = useGame.getState();
    expect(pinKey(s)).toMatch(/:0$/);
    s.setPinMode(true);
    expect(useGame.getState()).toMatchObject({ pinMode: true, pingMode: false, mode: 'normal' });
    editPins(pinKey(s)!, () => [{ q: 1, r: 1 }]);
    expect(useGame.getState().orders[0]).toEqual([]);
    s.setPinMode(false);
    useGame.setState({ views: [{ ...view(), finished: true }] });
    s.setPinMode(true);
    expect(useGame.getState().pinMode).toBe(false);
  });
});
