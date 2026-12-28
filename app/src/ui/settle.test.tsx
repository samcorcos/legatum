// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { useCombatFx } from '../feel';
import { useGame } from '../store';
import { ProgressBar } from './ProgressBar';
import { SETTLE_MS, watchTurns } from './settle';
import { TopBar } from './TopBar';

let container: HTMLDivElement, root: Root, frames: Map<number, FrameRequestCallback>, nextFrame: number;
/** Draws one frame at `t` milliseconds. */
const frame = (t: number) => act(() => { const due = [...frames.values()]; frames.clear(); due.forEach((f) => f(t)); });
const reduceMotion = (matches: boolean) => vi.stubGlobal('matchMedia', () => ({ matches, addEventListener() {}, removeEventListener() {} }));
const gold = () => container.querySelector<HTMLElement>('[data-celebration-counter="gold"] .roll')!;
/** Hides the page or shows it again. */
const hide = (hidden: boolean) => act(() => {
  Object.defineProperty(document, 'hidden', { configurable: true, value: hidden });
  document.dispatchEvent(new Event('visibilitychange'));
});
const mark = () => document.documentElement.dataset.settle;

beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  frames = new Map(); nextFrame = 0;
  vi.stubGlobal('requestAnimationFrame', (f: FrameRequestCallback) => { frames.set(++nextFrame, f); return nextFrame; });
  vi.stubGlobal('cancelAnimationFrame', (id: number) => frames.delete(id));
  reduceMotion(false);
  container = document.body.appendChild(document.createElement('div')); root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
  useCombatFx.setState({ enabled: true });
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('700040', 'India', 'Byzantium', 'Ada', 'Bo'));
  const view = structuredClone(client.view(0));
  view.economy.gold = 1000;
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0 });
});
afterEach(() => { act(() => root.unmount()); container.remove(); vi.unstubAllGlobals(); vi.useRealTimers(); useCombatFx.setState({ enabled: true }); });

/** Opens the next turn with this much Gold (or, with `turns` 0, an action in the same turn). */
const open = (amount: number, turns = 1, change: Partial<ReturnType<typeof useGame.getState>> = {}) => act(() => {
  const view = structuredClone(useGame.getState().views![0]!);
  view.turn += turns; view.economy.gold = amount;
  useGame.setState({ views: [view], ...change });
});

describe('a figure in the top bar', () => {
  beforeEach(() => act(() => root.render(<TopBar />)));

  it('reads the true value at once, and rolls to it in what is drawn', () => {
    expect(gold().dataset.roll).toBeUndefined();
    open(1200);
    expect(gold().textContent).toBe('1,200');
    expect(gold().dataset.roll).toBe('1,000');
    frame(0); frame(SETTLE_MS / 2);
    const middle = Number(gold().dataset.roll!.replace(',', ''));
    expect(middle).toBeGreaterThan(1000); expect(middle).toBeLessThan(1200);
    expect(gold().textContent).toBe('1,200');
    frame(SETTLE_MS);
    expect(gold().dataset.roll).toBeUndefined();
    expect(frames.size).toBe(0);
  });

  it('carries on from the drawn figure when the value changes again', () => {
    open(1200); frame(0); frame(SETTLE_MS / 2);
    const middle = gold().dataset.roll;
    open(1100, 0);
    expect(gold().textContent).toBe('1,100');
    expect(gold().dataset.roll).toBe(middle);
  });

  it('holds still with Map animations off, reduced motion, another seat, another game or an observer', () => {
    act(() => useCombatFx.setState({ enabled: false }));
    open(1100); expect(gold().dataset.roll).toBeUndefined();
    act(() => useCombatFx.setState({ enabled: true }));
    expect(gold().dataset.roll).toBeUndefined();
    open(1200, 1, { client: new FixtureClient() }); expect(gold().dataset.roll).toBeUndefined();
    act(() => {
      const view = structuredClone(useGame.getState().views![0]!);
      view.me = 1; view.economy.gold = 7;
      useGame.setState({ views: [view] });
    });
    expect(gold().textContent).toBe('7');
    expect(gold().dataset.roll).toBeUndefined();
    act(() => root.unmount());
    reduceMotion(true);
    root = createRoot(container);
    act(() => root.render(<TopBar />));
    open(900); expect(gold().dataset.roll).toBeUndefined();
  });
});

describe('a figure in the top bar, when interrupted', () => {
  beforeEach(() => act(() => root.render(<TopBar />)));
  afterEach(() => { Reflect.deleteProperty(document, 'hidden'); });

  it('does not roll to a shorter figure, which has no room for the longer one', () => {
    open(915, 0);
    expect(gold().textContent).toBe('915');
    expect(gold().dataset.roll).toBeUndefined();
    open(7, 0); expect(gold().dataset.roll).toBeUndefined();
    open(9); expect(gold().dataset.roll).toBe('7');
  });

  it('is narrowed to the true figure, never drawn past it', () => {
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue({ font: '', measureText: () => ({ width: 40 }) } as never);
    vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockReturnValue({ width: 30 } as DOMRect);
    open(1111);
    expect(gold().style.getPropertyValue('--roll-fit')).toBe('0.75');
    vi.restoreAllMocks();
  });

  it('ends at once when the page is hidden or motion is turned off, and does not start again', () => {
    open(1200);
    hide(true);
    expect(gold().dataset.roll).toBeUndefined();
    expect(frames.size).toBe(0);
    hide(false); frame(0);
    expect(gold().dataset.roll).toBeUndefined();
    open(1300); frame(0);
    expect(gold().dataset.roll).toBeDefined();
    act(() => useCombatFx.setState({ enabled: false }));
    expect(gold().dataset.roll).toBeUndefined();
    act(() => useCombatFx.setState({ enabled: true }));
    expect(gold().dataset.roll).toBeUndefined();
  });
});

describe('the mark that lets bars move', () => {
  it('is on only while a new turn opens', () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    const stop = watchTurns();
    expect(mark()).toBe('still');
    open(1100, 0); expect(mark()).toBe('still');
    open(1200); expect(mark()).toBe('on');
    vi.advanceTimersByTime(5000);
    expect(mark()).toBe('on'); // Nothing drawn yet.
    frame(0); vi.advanceTimersByTime(SETTLE_MS); expect(mark()).toBe('on');
    vi.advanceTimersByTime(300); expect(mark()).toBe('still');
    act(() => useCombatFx.setState({ enabled: false }));
    open(1300); expect(mark()).toBe('still');
    act(() => useCombatFx.setState({ enabled: true }));
    reduceMotion(true);
    open(1400); expect(mark()).toBe('still');
    stop();
    expect(mark()).toBeUndefined();
  });
});

it('closes the window for bars when the page is hidden or motion is turned off', () => {
  const stop = watchTurns();
  open(1100); expect(mark()).toBe('on');
  hide(true); expect(mark()).toBe('still');
  hide(false); frame(0); expect(mark()).toBe('still');
  open(1200); expect(mark()).toBe('on');
  act(() => useCombatFx.setState({ enabled: false }));
  expect(mark()).toBe('still');
  stop();
  Reflect.deleteProperty(document, 'hidden');
});

it('a bar never slides from one subject to another, even one with more progress', () => {
  const show = (subject: number, value: number) => {
    act(() => root.render(<ProgressBar label="Growth" subject={subject} value={value} max={10} color="red" />));
    return container.querySelector<HTMLElement>('.pbar-fill')!;
  };
  const first = show(1, 4);
  const other = show(2, 8);
  expect(other).not.toBe(first);
  expect(show(2, 9)).toBe(other);
});

it('a bar moves forward in place and starts afresh when it falls', () => {
  const show = (value: number) => {
    act(() => root.render(<ProgressBar label="Growth" value={value} max={10} color="red" />));
    return container.querySelector<HTMLElement>('.pbar-fill')!;
  };
  const first = show(4);
  expect(show(6)).toBe(first);
  expect(first.style.width).toBe('60%');
  const fresh = show(1);
  expect(fresh).not.toBe(first);
  expect(fresh.style.width).toBe('10%');
});
