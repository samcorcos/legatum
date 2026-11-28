import type { Page } from '@playwright/test';
import { describe, expect, it, vi } from 'vitest';
import { clearOverlays } from '../../e2e-hosted/clearOverlays';

function mockPage(state: {
  openCount: () => number;
  storeFlags: () => Record<string, boolean>;
  reportVisible?: () => boolean;
  onReportClick?: () => void;
  onEscape?: () => void;
  onWait?: (ms: number) => void;
}): Page {
  return {
    locator: () => ({ count: async () => state.openCount() }),
    evaluate: async (_fn: (arg: string[]) => string[], arg: string[]) => {
      const flags = state.storeFlags();
      return arg.filter((k) => Boolean(flags[k]));
    },
    getByRole: () => ({
      isVisible: async () => state.reportVisible?.() ?? false,
      click: async () => { state.onReportClick?.(); },
    }),
    keyboard: {
      press: async (key: string) => {
        if (key === 'Escape') state.onEscape?.();
      },
    },
    waitForTimeout: async (ms: number) => {
      state.onWait?.(ms);
      await new Promise((resolve) => setTimeout(resolve, ms));
    },
  } as unknown as Page;
}

describe('clearOverlays (hosted e2e lazy-panel guard)', () => {
  it('waits for a delayed lazy panel to mount and dismisses it via Escape', async () => {
    let ticks = 0;
    let techOpen = true;
    let dialogMounted = false;
    const escapes = vi.fn(() => {
      if (dialogMounted) {
        dialogMounted = false;
        techOpen = false;
      }
    });

    const page = mockPage({
      openCount: () => (dialogMounted ? 1 : 0),
      storeFlags: () => ({ techOpen }),
      onEscape: escapes,
      onWait: () => {
        ticks += 1;
        // Simulate lazy chunk finishing after 4 polling intervals.
        if (ticks === 4 && techOpen) dialogMounted = true;
      },
    });

    await clearOverlays(page, { timeoutMs: 2_000, intervalMs: 5, dismiss: async () => {} });
    expect(ticks).toBeGreaterThanOrEqual(4);
    expect(escapes).toHaveBeenCalledTimes(1);
    expect(techOpen).toBe(false);
    expect(dialogMounted).toBe(false);
  });

  it('throws a clear timeout error when a pending lazy panel never resolves', async () => {
    const page = mockPage({
      openCount: () => 0,
      storeFlags: () => ({ techOpen: true }),
    });

    await expect(
      clearOverlays(page, { timeoutMs: 30, intervalMs: 5, dismiss: async () => {} }),
    ).rejects.toThrow(/clearOverlays timed out.*0 open DOM overlay\(s\).*\[techOpen\]/);
  });

  it('throws a clear timeout error when a mounted dialog never clears', async () => {
    const escapes = vi.fn();
    const page = mockPage({
      openCount: () => 1,
      storeFlags: () => ({}),
      onEscape: escapes,
    });

    await expect(
      clearOverlays(page, { timeoutMs: 30, intervalMs: 5, dismiss: async () => {} }),
    ).rejects.toThrow(/clearOverlays timed out.*1 open DOM overlay\(s\)/);
    expect(escapes).toHaveBeenCalled();
  });
});
