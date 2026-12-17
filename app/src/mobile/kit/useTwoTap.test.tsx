// @vitest-environment happy-dom
// A two-tap action never completes from a double tap (legatum-ui): a second tap within the guard after arming is ignored.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useTwoTap, type TwoTap } from './useTwoTap';

let root: Root, host: HTMLDivElement, two: TwoTap<string>, now = 0;
function Probe() { two = useTwoTap<string>(); return <i>{two.armed ?? ''}</i>; }

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.spyOn(performance, 'now').mockImplementation(() => now);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
  act(() => root.render(<Probe />));
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.restoreAllMocks(); vi.unstubAllGlobals(); });

const tap = (key: string, at: number) => { now = at; let done = false; act(() => { done = two.tap(key); }); return done; };

it('ignores a second tap 80 ms after arming, then completes on a tap after the guard', () => {
  expect(tap('a', 1000)).toBe(false);
  expect(host.textContent).toBe('a');
  expect(tap('a', 1080)).toBe(false);
  expect(host.textContent).toBe('a');
  expect(tap('a', 1400)).toBe(true);
  expect(host.textContent).toBe('');
});

it('a tap on another key arms that one instead', () => {
  tap('a', 0);
  expect(tap('b', 500)).toBe(false);
  expect(host.textContent).toBe('b');
  expect(tap('b', 900)).toBe(true);
});

it('two taps between renders still see each other', () => {
  now = 0;
  let first = true, second = true;
  act(() => { first = two.tap('a'); now = 80; second = two.tap('a'); });
  expect([first, second]).toEqual([false, false]);
});
