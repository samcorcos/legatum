// @vitest-environment happy-dom
import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { chooseMap, mapFailed, useMapDisplay } from '../platform/mapDisplay';
import { useGame } from '../store';
import type { NoteRoom } from './hudObserver';
import { MapStopped } from './MapStopped';

vi.hoisted(() => vi.stubEnv('VITE_LEGATUM_MAP_PREVIEW', '1'));

let root: Root;
let room: NoteRoom;
const note = () => document.querySelector('.map-stopped')!.textContent;
const pass = (seconds: number) => act(() => vi.advanceTimersByTimeAsync(seconds * 1000));
const fail = (how: 'start' | 'running') => act(async () => mapFailed(how));
const show = () => act(async () => root.render(createElement(MapStopped, { room: () => room })));
const cover = () => document.body.appendChild(Object.assign(document.createElement('dialog'), { open: true }));

beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.useFakeTimers();
  useMapDisplay.setState(useMapDisplay.getInitialState(), true);
  useGame.setState({ anim: null, busy: null });
  room = { w: 1000, panels: [], plates: [] };
  root = createRoot(document.body.appendChild(document.createElement('div')));
  await show();
});

afterEach(() => {
  act(() => root.unmount());
  document.body.replaceChildren();
  vi.useRealTimers();
});

it('says for eight seconds how 3D ended, in a region a screen reader already knows', async () => {
  expect(note()).toBe('');
  expect(document.querySelector('.map-stopped')!.getAttribute('aria-live')).toBe('polite');
  await fail('running');
  expect(note()).toBe('The 3D map stopped. You can try again in Settings.');
  await pass(7.5);
  expect(note()).not.toBe('');
  await pass(1);
  expect(note()).toBe('');
  await fail('start');
  expect(note()).toBe("The 3D map couldn't start. You can try again in Settings.");
});

it('waits for the turn to play and for whatever covers the map, and stands still under a later cover', async () => {
  useGame.setState({ anim: { start: performance.now(), duration: 30_000, paths: new Map() } });
  const first = cover();
  await fail('running');
  await pass(20);
  expect(note()).toBe('');
  first.remove();
  await pass(5);
  expect(note()).toBe('');
  // Over, though the store still holds it.
  await pass(6);
  expect(note()).not.toBe('');
  await pass(3);
  expect(note()).not.toBe('');
  const second = cover();
  await pass(20);
  second.remove();
  await pass(3);
  expect(note()).not.toBe('');
  await pass(2);
  expect(note()).toBe('');
});

it('never comes twice for one failure, and goes when a view is chosen', async () => {
  await fail('running');
  act(() => root.render(null));
  await show();
  await pass(1);
  expect(note()).toBe('');
  await fail('running');
  expect(note()).not.toBe('');
  await act(async () => chooseMap('3d', false));
  expect(note()).toBe('');
  await pass(20);
  expect(note()).toBe('');
});

it('stands clear of the towns, keeps still while the map moves, and leaves a place a panel takes', async () => {
  const at = () => { const { left, top } = document.querySelector<HTMLElement>('.map-stopped')!.style; return [left, top]; };
  room = { ...room, plates: [{ x: 340, y: 60, w: 200, h: 50 }] };
  await fail('running');
  expect(at()).toEqual(['650px', '72px']);
  room = { ...room, plates: [{ x: 640, y: 60, w: 200, h: 50 }] };
  await pass(1);
  expect(at()).toEqual(['650px', '72px']);
  room = { ...room, panels: [{ x: 0, y: 0, w: 1000, h: 130 }], plates: [] };
  await pass(1);
  expect(at()).toEqual(['350px', '136px']);
});
