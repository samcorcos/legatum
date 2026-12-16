// @vitest-environment jsdom
import { afterEach, describe, expect, it } from 'vitest';
import { installPageZoomGuard } from './pageZoom';

describe('page zoom guard (#2101)', () => {
  let uninstall: (() => void) | null = null;
  afterEach(() => { uninstall?.(); uninstall = null; });

  const wheel = (ctrlKey: boolean) => {
    const panel = document.createElement('div');
    document.body.appendChild(panel);
    const e = new WheelEvent('wheel', { deltaY: -4, ctrlKey, bubbles: true, cancelable: true });
    panel.dispatchEvent(e);
    panel.remove();
    return e.defaultPrevented;
  };

  it('stops a pinch (ctrl+wheel) over a panel from zooming the page', () => {
    uninstall = installPageZoomGuard();
    expect(wheel(true)).toBe(true);
  });

  it('leaves plain scrolling alone', () => {
    uninstall = installPageZoomGuard();
    expect(wheel(false)).toBe(false);
  });

  it("stops Safari's gesture events", () => {
    uninstall = installPageZoomGuard();
    for (const type of ['gesturestart', 'gesturechange', 'gestureend']) {
      const e = new Event(type, { bubbles: true, cancelable: true });
      document.body.dispatchEvent(e);
      expect(e.defaultPrevented).toBe(true);
    }
  });

  it('uninstalls cleanly', () => {
    installPageZoomGuard()();
    expect(wheel(true)).toBe(false);
  });
});
