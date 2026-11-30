import type { Page } from '@playwright/test';
import { describe, expect, it, vi } from 'vitest';
import { clearOverlays } from '../../e2e-hosted/clearOverlays';

function mockPage(state: {
  openCount: (selector?: string) => number;
  storeFlags: () => Record<string, boolean>;
  reportVisible?: () => boolean;
  onReportClick?: (opts?: { timeout?: number }) => void | Promise<void>;
  onEscape?: () => void;
  onWait?: (ms: number) => void;
  onLocatorClick?: (selector: string) => void | Promise<void>;
  openDescriptors?: () => string[];
}): Page {
  return {
    locator: (selector: string) => ({
      count: async () => state.openCount(selector),
      first: () => ({
        isVisible: async () => state.openCount(selector) > 0,
        click: async () => { await state.onLocatorClick?.(selector); },
      }),
    }),
    evaluate: async (_fn: (arg: unknown) => unknown, arg: unknown) => {
      if (typeof arg === 'string') {
        return state.openDescriptors?.() ?? [];
      }
      const flags = state.storeFlags();
      return (arg as string[]).filter((k) => Boolean(flags[k]));
    },
    getByRole: () => ({
      isVisible: async () => state.reportVisible?.() ?? false,
      click: async (opts?: { timeout?: number }) => { await state.onReportClick?.(opts); },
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
        if (ticks === 4 && techOpen) dialogMounted = true;
      },
    });

    await clearOverlays(page, { timeoutMs: 2_000, intervalMs: 5, dismiss: async () => {} });
    expect(ticks).toBeGreaterThanOrEqual(4);
    expect(escapes).toHaveBeenCalledTimes(1);
    expect(techOpen).toBe(false);
    expect(dialogMounted).toBe(false);
  });

  it('dismisses open modals via Escape before clicking Close report underneath', async () => {
    const order: string[] = [];
    let dialogOpen = true;
    let reportOpen = true;

    const page = mockPage({
      openCount: () => (dialogOpen ? 1 : 0),
      storeFlags: () => ({}),
      reportVisible: () => reportOpen,
      onEscape: () => {
        order.push('Escape');
        dialogOpen = false;
      },
      onReportClick: () => {
        order.push('CloseReport');
        expect(dialogOpen).toBe(false);
        reportOpen = false;
      },
    });

    await clearOverlays(page, { timeoutMs: 2_000, intervalMs: 5, dismiss: async () => {} });
    expect(order).toEqual(['Escape', 'CloseReport']);
  });

  it('falls back to Escape when clicking Close report is intercepted', async () => {
    let reportOpen = true;
    const escapes = vi.fn(() => { reportOpen = false; });
    const page = mockPage({
      openCount: () => 0,
      storeFlags: () => ({}),
      reportVisible: () => reportOpen,
      onReportClick: () => { throw new Error('intercepts pointer events'); },
      onEscape: escapes,
    });

    await clearOverlays(page, { timeoutMs: 2_000, intervalMs: 5, dismiss: async () => {} });
    expect(escapes).toHaveBeenCalledTimes(1);
    expect(reportOpen).toBe(false);
  });

  it('re-invokes dismiss when a late takeover/interstitial mounts before clicking Close report', async () => {
    const order: string[] = [];
    let takeoverOpen = false;
    let reportOpen = true;
    let dismissCalls = 0;

    const dismiss = vi.fn(async () => {
      dismissCalls += 1;
      if (dismissCalls === 1) {
        // Simulate an era-takeover or score-check mounting right after the initial dismiss returns.
        takeoverOpen = true;
        return;
      }
      order.push('DismissInterstitial');
      takeoverOpen = false;
    });

    const page = mockPage({
      openCount: (selector) => {
        if (!takeoverOpen) return 0;
        return selector && (selector.includes('era-takeover') || selector.includes('score-check')) ? 1 : 0;
      },
      storeFlags: () => ({}),
      reportVisible: () => reportOpen,
      onReportClick: () => {
        order.push('CloseReport');
        expect(takeoverOpen).toBe(false);
        reportOpen = false;
      },
    });

    await clearOverlays(page, { timeoutMs: 2_000, intervalMs: 5, dismiss });
    expect(dismiss).toHaveBeenCalledTimes(2);
    expect(order).toEqual(['DismissInterstitial', 'CloseReport']);
  });

  it('includes the last Close report click error when reportVisible stays true until timeout', async () => {
    const page = mockPage({
      openCount: () => 0,
      storeFlags: () => ({}),
      reportVisible: () => true,
      onReportClick: () => { throw new Error('subtree intercepts pointer events'); },
    });

    await expect(
      clearOverlays(page, { timeoutMs: 30, intervalMs: 5, dismiss: async () => {} }),
    ).rejects.toThrow(/clearOverlays timed out.*reportVisible=true.*last Close report click error: subtree intercepts pointer events/);
  });

  it('throws a clear timeout error when a pending lazy panel never resolves', async () => {
    const page = mockPage({
      openCount: () => 0,
      storeFlags: () => ({ techOpen: true }),
    });

    await expect(
      clearOverlays(page, { timeoutMs: 30, intervalMs: 5, dismiss: async () => {} }),
    ).rejects.toThrow(/clearOverlays timed out.*0 open DOM overlay\(s\), reportVisible=false.*\[techOpen\]/);
  });

  it('throws a clear timeout error when a mounted dialog never clears', async () => {
    const escapes = vi.fn();
    const page = mockPage({
      openCount: (selector) => (selector?.includes('dialog[open],') ? 1 : 0),
      storeFlags: () => ({}),
      onEscape: escapes,
      openDescriptors: () => ['dialog.modal.tech-modal[open]'],
    });

    await expect(
      clearOverlays(page, { timeoutMs: 30, intervalMs: 5, dismiss: async () => {} }),
    ).rejects.toThrow(/clearOverlays timed out.*1 open DOM overlay\(s\) \[dialog\.modal\.tech-modal\[open\]\], reportVisible=false/);
    expect(escapes).toHaveBeenCalled();
  });

  it('clicks the moment-card dismiss button when Escape does not clear a moment-card and celebrate-delta pair', async () => {
    const order: string[] = [];
    let momentOpen = true;
    let reportOpen = true;

    const page = mockPage({
      openCount: (selector) => {
        if (!momentOpen) return 0;
        if (selector?.includes('dialog[open],')) return 2; // .moment-card + [data-celebrate-delta]
        if (selector === '.moment-card .moment-dismiss') return 1;
        return 0;
      },
      storeFlags: () => ({}),
      reportVisible: () => reportOpen,
      onEscape: () => {
        order.push('Escape');
      },
      onLocatorClick: (selector) => {
        order.push(`Click:${selector}`);
        if (selector === '.moment-card .moment-dismiss') {
          momentOpen = false;
        }
      },
      onReportClick: () => {
        order.push('CloseReport');
        expect(momentOpen).toBe(false);
        reportOpen = false;
      },
    });

    await clearOverlays(page, { timeoutMs: 2_000, intervalMs: 5, dismiss: async () => {} });
    expect(order).toEqual(['Escape', 'Click:.moment-card .moment-dismiss', 'CloseReport']);
  });

  it('clicks GameMenu trigger or dialog dismiss controls when Escape does not close them', async () => {
    const order: string[] = [];
    let menuOpen = true;
    let dialogOpen = true;

    const page = mockPage({
      openCount: (selector) => {
        if (selector?.includes('dialog[open],')) return (menuOpen ? 1 : 0) + (dialogOpen ? 1 : 0);
        if (selector === 'dialog[open] button:has-text("Later")') return dialogOpen ? 1 : 0;
        if (selector === '.menu[data-game-overlay] > button[aria-label="Menu"]') return menuOpen ? 1 : 0;
        return 0;
      },
      storeFlags: () => ({}),
      onEscape: () => {
        order.push('Escape');
      },
      onLocatorClick: (selector) => {
        order.push(`Click:${selector}`);
        if (selector === 'dialog[open] button:has-text("Later")') dialogOpen = false;
        if (selector === '.menu[data-game-overlay] > button[aria-label="Menu"]') menuOpen = false;
      },
    });

    await clearOverlays(page, { timeoutMs: 2_000, intervalMs: 5, dismiss: async () => {} });
    expect(order).toEqual([
      'Escape',
      'Click:dialog[open] button:has-text("Later")',
      'Escape',
      'Click:.menu[data-game-overlay] > button[aria-label="Menu"]',
    ]);
  });

  it('includes all matching open overlay descriptors in the timeout error', async () => {
    const page = mockPage({
      openCount: (selector) => (selector?.includes('dialog[open],') ? 2 : 0),
      storeFlags: () => ({}),
      reportVisible: () => true,
      openDescriptors: () => ['article.moment-card.major', 'span.celebrate-delta[data-celebrate-delta="gold"]'],
    });

    await expect(
      clearOverlays(page, { timeoutMs: 30, intervalMs: 5, dismiss: async () => {} }),
    ).rejects.toThrow(
      /2 open DOM overlay\(s\) \[article\.moment-card\.major, span\.celebrate-delta\[data-celebrate-delta="gold"\]\], reportVisible=true/,
    );
  });

  it('alternates to Escape when a non-throwing Close report click leaves reportVisible true', async () => {
    const order: string[] = [];
    let reportOpen = true;
    const page = mockPage({
      openCount: () => 0,
      storeFlags: () => ({}),
      reportVisible: () => reportOpen,
      onReportClick: () => {
        order.push('CloseReport');
      },
      onEscape: () => {
        order.push('Escape');
        reportOpen = false;
      },
    });

    await clearOverlays(page, { timeoutMs: 2_000, intervalMs: 5, dismiss: async () => {} });
    expect(order).toEqual(['CloseReport', 'Escape']);
  });

  it('reports prior overlays and attempt counts when reportVisible remains true at timeout', async () => {
    let open = 1;
    const page = mockPage({
      openCount: (selector) => (selector?.includes('dialog[open],') ? open : 0),
      storeFlags: () => ({}),
      reportVisible: () => open === 0,
      openDescriptors: () => (open > 0 ? ['article.moment-card.major'] : []),
      onEscape: () => {
        if (open > 0) open = 0;
      },
    });

    await expect(
      clearOverlays(page, { timeoutMs: 30, intervalMs: 5, dismiss: async () => {} }),
    ).rejects.toThrow(
      /0 open DOM overlay\(s\), reportVisible=true, and pending modal flag\(s\): \[\] \(escapes=\d+, reportClicks=\d+; prior overlays: \[article\.moment-card\.major\]\)/,
    );
  });
});
