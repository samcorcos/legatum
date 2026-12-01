import type { Page } from '@playwright/test';
import { dismissInterstitials } from '../e2e/turnActions';

const INTERSTITIAL_SELECTOR =
  '[data-testid="alarm-screen"], [data-testid="era-takeover"], [data-testid="score-check"], [data-testid="meeting-takeover"]';
const OVERLAY_SELECTOR =
  '.et-cine, [data-testid="unit-intro"], dialog[open], .moment-card, .era-takeover, [data-celebrate-delta], [data-game-overlay]:not([data-dismissible]), [data-testid="alarm-screen"], [data-testid="meeting-takeover"], [data-testid="era-takeover"], [data-testid="score-check"], [data-testid="free-techs-prompt"]';
const OVERLAY_DISMISS_SELECTORS = [
  '.moment-card .moment-dismiss',
  '.moment-card.unlock button.quiet:has-text("Later")',
  '.moment-card.unlock[data-primary="continue"] [data-primary-action]',
  '[data-testid="people-intro"] button.btn.primary',
  'dialog[open] button[aria-label^="Close"]',
  'dialog[open] button[aria-label="Keep planning"]',
  'dialog[open] button:has-text("Later")',
  'dialog[open] button:has-text("Decide later")',
  'dialog[open] button:has-text("Cancel")',
  'dialog[open] button:has-text("Keep the Peace")',
  'dialog[open] button:has-text("Keep looking at the map")',
  '.menu[data-game-overlay] > button[aria-label="Menu"]',
  '.minimap-overview-scrim[data-game-overlay] .minimap-close',
] as const;
const MODAL_FLAGS = ['techOpen', 'citiesOpen', 'diplomacyOpen', 'vpExpanded', 'diplomacyTakeover', 'freeTechsOpen'] as const;

type ModalFlag = (typeof MODAL_FLAGS)[number];
type OverlayState = Partial<Record<ModalFlag, unknown>>;
type StoreWindow = Window & { legatum?: { getState?: () => OverlayState } };

export interface ClearOverlaysOptions {
  timeoutMs?: number;
  intervalMs?: number;
  dismiss?: (page: Page) => Promise<void>;
}

async function tryClickOverlayDismiss(page: Page, remainingMs: number): Promise<boolean> {
  const clickTimeout = Math.min(1_000, Math.max(100, remainingMs));
  for (const selector of OVERLAY_DISMISS_SELECTORS) {
    const locator = page.locator(selector);
    if ((await locator.count()) === 0) continue;
    const target = locator.first?.();
    if (!target) continue;
    try {
      if (await target.isVisible()) {
        await target.click({ timeout: clickTimeout });
        return true;
      }
    } catch {
      // The overlay may have animated away or been covered by a higher layer; try the next fallback.
    }
  }
  return false;
}

async function describeOpenOverlays(page: Page): Promise<string[]> {
  try {
    const result = await page.evaluate((selector) => {
      return [...document.querySelectorAll(selector)].map((el) => {
        const tag = el.tagName.toLowerCase();
        const id = el.id ? `#${el.id}` : '';
        const cls = typeof el.className === 'string' && el.className.trim()
          ? `.${el.className.trim().split(/\s+/).join('.')}`
          : '';
        const testId = el.getAttribute('data-testid');
        const delta = el.getAttribute('data-celebrate-delta');
        const attrs = [
          testId ? `[data-testid="${testId}"]` : '',
          delta ? `[data-celebrate-delta="${delta}"]` : '',
          el.hasAttribute('open') ? '[open]' : '',
        ].join('');
        return `${tag}${id}${cls}${attrs}`;
      });
    }, OVERLAY_SELECTOR);
    return Array.isArray(result) ? result.filter((item): item is string => typeof item === 'string') : [];
  } catch {
    return [];
  }
}

/**
 * Close whatever the turn opened (alarms, the report, research, celebrations), as Escape does for a player.
 * Polls with an explicit timeout until DOM overlays, the non-modal Turn Report, and lazy-loaded modal store
 * flags are all clear, throwing a descriptive error if anything remains open or pending.
 */
export async function clearOverlays(page: Page, opts: ClearOverlaysOptions = {}): Promise<void> {
  const timeoutMs = opts.timeoutMs ?? 30_000;
  const intervalMs = opts.intervalMs ?? 150;
  const dismiss = opts.dismiss ?? dismissInterstitials;

  await dismiss(page);
  const deadline = Date.now() + timeoutMs;
  let lastClickError: string | null = null;
  let escapedOpen = false;
  let clickedReport = false;
  let reportClickAttempts = 0;
  let escapePresses = 0;
  let lastOpenDescriptors: string[] = [];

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
      const descriptors = open > 0 ? await describeOpenOverlays(page) : [];
      const overlayDetail = descriptors.length > 0 ? ` [${descriptors.join(', ')}]` : '';
      const priorDetail =
        open === 0 && lastOpenDescriptors.length > 0
          ? `; prior overlays: [${lastOpenDescriptors.join(', ')}]`
          : '';
      const clickDetail = lastClickError ? `; last Close report click error: ${lastClickError}` : '';
      throw new Error(
        `clearOverlays timed out after ${timeoutMs}ms with ${open} open DOM overlay(s)${overlayDetail}, reportVisible=${reportVisible}, and pending modal flag(s): [${pending.join(', ')}] (escapes=${escapePresses}, reportClicks=${reportClickAttempts}${priorDetail})${clickDetail}`,
      );
    }

    // Dismiss top-most modals/takeovers/celebrations before clicking the non-modal Turn Report underneath.
    if (open > 0) {
      clickedReport = false;
      const seen = await describeOpenOverlays(page);
      if (seen.length > 0) lastOpenDescriptors = seen;
      if ((await page.locator(INTERSTITIAL_SELECTOR).count()) > 0) {
        await dismiss(page);
        escapedOpen = false;
      }
      if ((await page.locator(OVERLAY_SELECTOR).count()) > 0) {
        if (escapedOpen) {
          const clicked = await tryClickOverlayDismiss(page, remaining);
          if (!clicked) {
            await page.keyboard.press('Escape');
            escapePresses += 1;
          }
          escapedOpen = false;
        } else {
          await page.keyboard.press('Escape');
          escapePresses += 1;
          escapedOpen = true;
        }
      }
    } else {
      escapedOpen = false;
      if (reportVisible) {
        if (clickedReport) {
          await page.keyboard.press('Escape');
          escapePresses += 1;
          clickedReport = false;
        } else {
          reportClickAttempts += 1;
          try {
            await report.click({ timeout: Math.min(2_000, Math.max(100, remaining)) });
            lastClickError = null;
            clickedReport = true;
          } catch (err) {
            lastClickError = err instanceof Error ? err.message : String(err);
            await page.keyboard.press('Escape');
            escapePresses += 1;
            clickedReport = false;
          }
        }
      } else {
        clickedReport = false;
      }
    }

    await page.waitForTimeout(Math.min(intervalMs, Math.max(1, deadline - Date.now())));
  }
}
