import { describe, expect, it } from 'vitest';
import { installPageZoomGuard } from './pageZoom';

/** A stand-in window: records listeners and dispatches stubbed events to them. */
function fakeWindow() {
  const listeners = new Map<string, Set<(e: unknown) => void>>();
  const target = {
    addEventListener: (type: string, fn: (e: unknown) => void, opts?: AddEventListenerOptions) => {
      expect(opts?.passive, `${type} must be non-passive to cancel zoom`).toBe(false);
      (listeners.get(type) ?? listeners.set(type, new Set()).get(type)!).add(fn);
    },
    removeEventListener: (type: string, fn: (e: unknown) => void) => { listeners.get(type)?.delete(fn); },
  };
  const fire = (type: string, extra: Record<string, unknown> = {}) => {
    let prevented = false;
    const e = { type, ...extra, preventDefault: () => { prevented = true; } };
    for (const fn of listeners.get(type) ?? []) fn(e);
    return prevented;
  };
  return { win: target as unknown as Window, fire, count: () => [...listeners.values()].reduce((n, s) => n + s.size, 0) };
}

describe('page zoom guard (#2101)', () => {
  it('stops a pinch (ctrl+wheel) over a panel from zooming the page', () => {
    const { win, fire } = fakeWindow();
    installPageZoomGuard(win, false);
    expect(fire('wheel', { ctrlKey: true, deltaY: -4 })).toBe(true);
  });

  it('leaves plain scrolling alone', () => {
    const { win, fire } = fakeWindow();
    installPageZoomGuard(win, false);
    expect(fire('wheel', { ctrlKey: false, deltaY: -4 })).toBe(false);
  });

  it("stops Safari's gesture events", () => {
    const { win, fire } = fakeWindow();
    installPageZoomGuard(win, false);
    for (const type of ['gesturestart', 'gesturechange', 'gestureend']) expect(fire(type)).toBe(true);
  });

  it('leaves a touch screen its own pinch zoom of the page', () => {
    const { win, fire } = fakeWindow();
    installPageZoomGuard(win, true);
    for (const type of ['gesturestart', 'gesturechange', 'gestureend']) expect(fire(type)).toBe(false);
    expect(fire('wheel', { ctrlKey: true })).toBe(true);
  });

  it('uninstalls cleanly', () => {
    const { win, fire, count } = fakeWindow();
    installPageZoomGuard(win, false)();
    expect(count()).toBe(0);
    expect(fire('wheel', { ctrlKey: true })).toBe(false);
  });
});
