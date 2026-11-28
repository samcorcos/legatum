import type { Page } from '@playwright/test';
import { dismissInterstitials } from '../e2e/turnActions';

const OVERLAY_SELECTOR = 'dialog[open], .moment-card, [data-celebrate-delta], [data-testid="alarm-screen"], [data-testid="meeting-takeover"]';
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
 * Polls with an explicit timeout until both DOM overlays and lazy-loaded modal store flags are clear,
 * throwing a descriptive error if an overlay remains open or pending.
 */
export async function clearOverlays(page: Page, opts: ClearOverlaysOptions = {}): Promise<void> {
  const timeoutMs = opts.timeoutMs ?? 15_000;
  const intervalMs = opts.intervalMs ?? 150;
  const dismiss = opts.dismiss ?? dismissInterstitials;

  await dismiss(page);
  const deadline = Date.now() + timeoutMs;
  let lastOpen = 0;
  let lastPending: ModalFlag[] = [];

  for (;;) {
    const open = await page.locator(OVERLAY_SELECTOR).count();
    const pending = await page.evaluate((flags) => {
      const state = (window as unknown as StoreWindow).legatum?.getState?.();
      if (!state) return [] as ModalFlag[];
      return flags.filter((flag) => Boolean(state[flag]));
    }, MODAL_FLAGS as unknown as ModalFlag[]);
    lastOpen = open;
    lastPending = pending;

    const report = page.getByRole('button', { name: 'Close report', exact: true });
    if (await report.isVisible()) {
      await report.click();
    } else if (open > 0) {
      await page.keyboard.press('Escape');
    } else if (pending.length === 0) {
      return;
    }

    if (Date.now() >= deadline) {
      throw new Error(
        `clearOverlays timed out after ${timeoutMs}ms with ${lastOpen} open DOM overlay(s) and pending modal flag(s): [${lastPending.join(', ')}]`,
      );
    }
    await page.waitForTimeout(intervalMs);
  }
}
