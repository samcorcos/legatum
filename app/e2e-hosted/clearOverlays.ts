import type { Page } from '@playwright/test';
import { dismissInterstitials } from '../e2e/turnActions';

const OVERLAY_SELECTOR = '.et-cine, [data-testid="unit-intro"], dialog[open], .moment-card, [data-celebrate-delta], [data-testid="alarm-screen"], [data-testid="meeting-takeover"]';
const MODAL_FLAGS = ['techOpen', 'citiesOpen', 'diplomacyOpen', 'vpExpanded', 'diplomacyTakeover'] as const;

type ModalFlag = (typeof MODAL_FLAGS)[number];
type OverlayState = Partial<Record<ModalFlag, unknown>>;
type StoreWindow = Window & { legatum?: { getState?: () => OverlayState } };

export interface ClearOverlaysOptions {
  timeoutMs?: number;
  intervalMs?: number;
  dismiss?: (page: Page) => Promise<void>;
}

/**
 * Close whatever the turn opened (alarms, the report, research, celebrations), as Escape does for a player.
 * Polls with an explicit timeout until DOM overlays, the non-modal Turn Report, and lazy-loaded modal store
 * flags are all clear, throwing a descriptive error if anything remains open or pending.
 */
export async function clearOverlays(page: Page, opts: ClearOverlaysOptions = {}): Promise<void> {
  const timeoutMs = opts.timeoutMs ?? 15_000;
  const intervalMs = opts.intervalMs ?? 150;
  const dismiss = opts.dismiss ?? dismissInterstitials;

  await dismiss(page);
  const deadline = Date.now() + timeoutMs;

  for (;;) {
    const open = await page.locator(OVERLAY_SELECTOR).count();
    const pending = await page.evaluate((flags) => {
      const state = (window as unknown as StoreWindow).legatum?.getState?.();
      if (!state) return [] as ModalFlag[];
      return flags.filter((flag) => Boolean(state[flag]));
    }, MODAL_FLAGS as unknown as ModalFlag[]);
    const report = page.getByRole('button', { name: 'Close report', exact: true });
    const reportVisible = await report.isVisible();

    if (open === 0 && pending.length === 0 && !reportVisible) {
      return;
    }

    const remaining = deadline - Date.now();
    if (remaining <= 0) {
      throw new Error(
        `clearOverlays timed out after ${timeoutMs}ms with ${open} open DOM overlay(s), reportVisible=${reportVisible}, and pending modal flag(s): [${pending.join(', ')}]`,
      );
    }

    // Dismiss top-most modals/celebrations before clicking the non-modal Turn Report underneath.
    if (open > 0) {
      await page.keyboard.press('Escape');
    } else if (reportVisible) {
      try {
        await report.click({ timeout: Math.min(2_000, Math.max(100, remaining)) });
      } catch {
        await page.keyboard.press('Escape');
      }
    }

    await page.waitForTimeout(Math.min(intervalMs, Math.max(1, deadline - Date.now())));
  }
}
