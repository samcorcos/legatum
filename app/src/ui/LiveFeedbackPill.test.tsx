// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { SpeechRecognitionLike } from '../liveFeedback';
import { useGame } from '../store';
import { LiveFeedbackPill, gapWords, OFFLINE_ALERT_AFTER_MS, OFFLINE_ALERT_REPEAT_MS } from './LiveFeedbackPill';
import { approveFeedback, feedbackAccount, forgetFeedbackAccount, sessionKey } from '../test/feedbackAccount';
import { refreshAccount, resetAccountStateForTest, signOut } from '../platform/accounts';
import { feel } from '../feel';

class FakeRecognition implements SpeechRecognitionLike {
  continuous = false;
  interimResults = false;
  lang = '';
  processLocally?: boolean;
  onstart: (() => void) | null = null;
  onend: (() => void) | null = null;
  onerror: ((ev: { error?: string }) => void) | null = null;
  onspeechstart: (() => void) | null = null;
  onspeechend: (() => void) | null = null;
  onresult: ((ev: { resultIndex: number; results: ArrayLike<{ isFinal: boolean; 0?: { transcript?: string } }> }) => void) | null = null;
  started = 0;
  stopped = 0;
  start() { this.started++; }
  stop() { this.stopped++; this.onend?.(); }
  abort() { this.stopped++; this.onend?.(); }
}

let lastRec: FakeRecognition | null = null;

function installFakeSpeech() {
  lastRec = null;
  const Ctor = function (this: FakeRecognition) {
    const inst = new FakeRecognition();
    lastRec = inst;
    return inst;
  } as unknown as new () => SpeechRecognitionLike;
  (window as unknown as Record<string, unknown>).SpeechRecognition = Ctor;
}

describe('LiveFeedbackPill', () => {
  beforeEach(async () => {
    installFakeSpeech();
    await approveFeedback();
    window.matchMedia = vi.fn().mockReturnValue({
      matches: false,
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
      addListener: vi.fn(),
      removeListener: vi.fn(),
    });
    useGame.setState({
      liveFeedbackEnabled: false,
      liveFeedbackConsented: false,
      liveFeedback: [],
      views: [{ turn: 12, me: 0, units: [], cities: [] } as never],
      seat: 0,
      selection: null,
      techOpen: false,
      reportOpen: false,
      citiesOpen: false,
      diplomacyOpen: false,
      diplomacyTeam: null,
    });
  });

  afterEach(() => {
    cleanup();
    forgetFeedbackAccount();
    delete (window as unknown as Record<string, unknown>).SpeechRecognition;
  });

  it('waits for the server even when local storage claims a grant and the save says to listen', async () => {
    resetAccountStateForTest();
    useGame.setState({ liveFeedbackEnabled: true, liveFeedbackConsented: true });
    render(<LiveFeedbackPill />);
    expect(screen.queryByTestId('live-feedback-pill')).toBeNull();
    expect(lastRec).toBeNull();
    expect(useGame.getState().liveFeedbackEnabled).toBe(true);
    await act(refreshAccount);
    expect(lastRec!.started).toBe(1);
  });

  for (const change of ['revoke', 'sign out', 'other tab signs out', 'switch'] as const) {
    it.each(['listening', 'paused', 'retrying'])('clears consent on ' + change + ' while %s', async mode => {
      vi.useFakeTimers();
      try {
        const notes = [{ turn: 1, ts: '2027-01-02T00:00:00Z', text: 'Already captured' }];
        useGame.setState({ liveFeedbackEnabled: true, liveFeedbackConsented: true, liveFeedback: notes });
        render(<LiveFeedbackPill />);
        const rec = lastRec!;
        act(() => rec.onstart?.());
        if (mode === 'paused') fireEvent.click(screen.getByRole('button', { name: 'Pause' }));
        if (mode === 'retrying') act(() => { rec.onerror?.({ error: 'network' }); rec.onend?.(); });
        await act(async () => {
          if (change === 'sign out') await signOut();
          else if (change === 'revoke') {
            vi.stubGlobal('fetch', async () => Response.json({ account: { ...feedbackAccount(), liveFeedbackAllowed: false } }));
            await refreshAccount();
          } else {
            if (change === 'switch') {
              vi.stubGlobal('fetch', async () => Response.json({ account: feedbackAccount('b') }));
              localStorage.setItem(sessionKey, JSON.stringify({ token: 'test-b', account: feedbackAccount('b') }));
            } else localStorage.removeItem(sessionKey);
            window.dispatchEvent(new StorageEvent('storage', { key: sessionKey }));
          }
        });
        act(() => { vi.advanceTimersByTime(60_000); });
        expect(screen.queryByTestId('live-feedback-pill')).toBeNull();
        expect(useGame.getState()).toMatchObject({ liveFeedbackEnabled: false, liveFeedbackConsented: false, liveFeedback: notes });
        expect(lastRec).toBe(rec);
        if (mode !== 'retrying') expect(rec.stopped).toBeGreaterThan(0);
      } finally { vi.useRealTimers(); }
    });
  }

  it('renders nothing when disabled', () => {
    const { container } = render(<LiveFeedbackPill />);
    expect(container.firstChild).toBeNull();
  });

  it('shows plain-English consent prompt on mid-game opt-in and only starts mic after Start listening', () => {
    useGame.setState({ liveFeedbackEnabled: true, liveFeedbackConsented: false });
    render(<LiveFeedbackPill />);

    const pill = screen.getByTestId('live-feedback-pill');
    expect(pill.getAttribute('data-status')).toBe('consent');
    expect(pill.textContent).toContain('speech service turns your voice into text');
    expect(lastRec).toBeNull();

    const startBtn = screen.getByRole('button', { name: 'Start listening' });
    const cancelBtn = screen.getByRole('button', { name: 'Cancel' });
    expect(startBtn.getAttribute('tabindex')).toBe('-1');
    expect(cancelBtn.getAttribute('tabindex')).toBe('-1');

    // Cancel disables live feedback without starting the mic.
    fireEvent.click(cancelBtn);
    expect(useGame.getState().liveFeedbackEnabled).toBe(false);
    expect(lastRec).toBeNull();

    // Re-enabling shows consent again; clicking Start listening consents and starts recognition.
    act(() => { useGame.setState({ liveFeedbackEnabled: true }); });
    fireEvent.click(screen.getByRole('button', { name: 'Start listening' }));
    expect(useGame.getState().liveFeedbackConsented).toBe(true);
    expect(lastRec).not.toBeNull();
    expect(screen.getByTestId('live-feedback-pill').getAttribute('data-status')).toBe('starting');
  });

  it('shows truthful listening/speaking/paused/error states, auto-pauses when hidden, and captures finalized entries with Delete last', () => {
    useGame.setState({ liveFeedbackEnabled: true, liveFeedbackConsented: true });
    render(<LiveFeedbackPill />);

    const pill = screen.getByTestId('live-feedback-pill');
    expect(pill.getAttribute('data-status')).toBe('starting');
    expect(lastRec).not.toBeNull();

    act(() => { lastRec!.onstart?.(); });
    expect(pill.getAttribute('data-status')).toBe('listening');
    expect(screen.getByTestId('live-feedback-caption').textContent).toBe('Listening — speak anytime');

    act(() => { lastRec!.onspeechstart?.(); });
    expect(pill.querySelector('.lf-bars.speaking')).not.toBeNull();

    act(() => {
      lastRec!.onresult?.({
        resultIndex: 0,
        results: [{ isFinal: true, 0: { transcript: 'This forest tile looks bare' } }],
      });
    });
    expect(useGame.getState().liveFeedback).toHaveLength(1);
    expect(useGame.getState().liveFeedback[0].turn).toBe(12);
    expect(useGame.getState().liveFeedback[0].text).toBe('This forest tile looks bare');
    expect(screen.getByTestId('live-feedback-caption').textContent).toBe('T12 · This forest tile looks bare');

    // Switching away from the tab auto-pauses the mic so it never listens silently in the background.
    Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true });
    act(() => { document.dispatchEvent(new Event('visibilitychange')); });
    expect(pill.getAttribute('data-status')).toBe('paused');
    Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true });

    // Resume then Pause via buttons; buttons must never steal focus (tabIndex=-1).
    fireEvent.click(screen.getByRole('button', { name: 'Resume' }));
    act(() => { lastRec!.onstart?.(); });
    const pauseBtn = screen.getByRole('button', { name: 'Pause' });
    expect(pauseBtn.getAttribute('tabindex')).toBe('-1');
    fireEvent.click(pauseBtn);
    expect(pill.getAttribute('data-status')).toBe('paused');
    expect(screen.getByRole('button', { name: 'Resume' })).not.toBeNull();

    // Delete last removes the captured entry.
    const deleteBtn = screen.getByRole('button', { name: 'Delete last' });
    expect(deleteBtn.getAttribute('tabindex')).toBe('-1');
    fireEvent.click(deleteBtn);
    expect(useGame.getState().liveFeedback).toHaveLength(0);

    // Fatal permission error shows honest label + Retry button.
    fireEvent.click(screen.getByRole('button', { name: 'Resume' }));
    act(() => { lastRec!.onerror?.({ error: 'not-allowed' }); });
    expect(pill.getAttribute('data-status')).toBe('error');
    expect(screen.getByTestId('live-feedback-caption').textContent).toBe('Mic blocked — allow in browser');
    const retryBtn = screen.getByRole('button', { name: 'Retry' });
    expect(retryBtn).not.toBeNull();
    const beforeRetry = lastRec;
    fireEvent.click(retryBtn);
    expect(lastRec).not.toBe(beforeRetry);
    expect(lastRec!.started).toBe(1);
  });

  it('shows a dropped speech service as offline with its start time, keeps retrying, and resumes after the tab is shown again', () => {
    vi.useFakeTimers();
    try {
      useGame.setState({ liveFeedbackEnabled: true, liveFeedbackConsented: true });
      render(<LiveFeedbackPill />);
      const pill = screen.getByTestId('live-feedback-pill');
      act(() => { lastRec!.onstart?.(); });

      act(() => { lastRec!.onerror?.({ error: 'network' }); });
      expect(pill.getAttribute('data-offline')).toBe('true');
      expect(screen.getByTestId('live-feedback-caption').textContent).toMatch(/^Speech offline since .+ · retrying$/);
      expect(pill.querySelector('.lf-dot.err')).not.toBeNull();
      expect(pill.classList.contains('attention')).toBe(true);
      // No manual Retry: it retries on its own, and Pause stays available.
      expect(screen.queryByRole('button', { name: 'Retry' })).toBeNull();
      expect(screen.getByRole('button', { name: 'Pause' })).not.toBeNull();

      // It retries on its own: a new recognizer starts after the first wait.
      const dropped = lastRec;
      act(() => { vi.advanceTimersByTime(1000); });
      expect(lastRec).not.toBe(dropped);
      expect(lastRec!.started).toBe(1);

      // Hiding the tab pauses (no outage while paused); showing it again resumes without a click.
      Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true });
      act(() => { document.dispatchEvent(new Event('visibilitychange')); });
      expect(pill.getAttribute('data-status')).toBe('paused');
      expect(pill.getAttribute('data-offline')).toBeNull();
      const hiddenRec = lastRec;
      Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true });
      act(() => { document.dispatchEvent(new Event('visibilitychange')); });
      expect(lastRec).not.toBe(hiddenRec);
      act(() => { lastRec!.onstart?.(); });
      expect(pill.getAttribute('data-status')).toBe('listening');

      // A pause the player chose stays paused when the tab comes back.
      fireEvent.click(screen.getByRole('button', { name: 'Pause' }));
      Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true });
      act(() => { document.dispatchEvent(new Event('visibilitychange')); });
      Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true });
      act(() => { document.dispatchEvent(new Event('visibilitychange')); });
      expect(pill.getAttribute('data-status')).toBe('paused');
    } finally {
      vi.useRealTimers();
    }
  });

  it('lets the player pause an outage: no automatic retry or tab show undoes it', () => {
    vi.useFakeTimers();
    try {
      useGame.setState({ liveFeedbackEnabled: true, liveFeedbackConsented: true });
      render(<LiveFeedbackPill />);
      const pill = screen.getByTestId('live-feedback-pill');
      act(() => { lastRec!.onstart?.(); });
      act(() => { lastRec!.onerror?.({ error: 'network' }); });
      act(() => { vi.advanceTimersByTime(1000); });
      // Mid-confirmation (a retry has started but still reads offline), the player pauses.
      expect(pill.getAttribute('data-offline')).toBe('true');
      fireEvent.click(screen.getByRole('button', { name: 'Pause' }));
      expect(pill.getAttribute('data-status')).toBe('paused');
      const pausedRec = lastRec;
      const startedAtPause = pausedRec!.started;
      act(() => { vi.advanceTimersByTime(120_000); });
      Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true });
      act(() => { document.dispatchEvent(new Event('visibilitychange')); });
      Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true });
      act(() => { document.dispatchEvent(new Event('visibilitychange')); });
      act(() => { vi.advanceTimersByTime(120_000); });
      expect(lastRec).toBe(pausedRec);
      expect(lastRec!.started).toBe(startedAtPause);
      expect(pill.getAttribute('data-status')).toBe('paused');
      expect(screen.getByRole('button', { name: 'Resume' })).not.toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it('does not start the mic in a tab that is hidden at mount, then starts once when shown', () => {
    Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true });
    try {
      useGame.setState({ liveFeedbackEnabled: true, liveFeedbackConsented: true });
      render(<LiveFeedbackPill />);
      expect(lastRec).toBeNull();
      act(() => { document.dispatchEvent(new Event('visibilitychange')); });
      expect(lastRec).toBeNull();
      Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true });
      act(() => { document.dispatchEvent(new Event('visibilitychange')); });
      expect(lastRec).not.toBeNull();
      expect(lastRec!.started).toBe(1);
      const first = lastRec;
      act(() => { document.dispatchEvent(new Event('visibilitychange')); });
      expect(lastRec).toBe(first);
      expect(lastRec!.started).toBe(1);
    } finally {
      Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true });
    }
  });

  it('sounds a warning when the mic stops: at once for a blocked mic, after 10 s for an outage, then every 5 min', () => {
    vi.useFakeTimers();
    const warn = vi.spyOn(feel, 'warning').mockImplementation(() => {});
    try {
      useGame.setState({ liveFeedbackEnabled: true, liveFeedbackConsented: true });
      render(<LiveFeedbackPill />);
      act(() => { lastRec!.onstart?.(); });

      // A short blip that recovers stays silent.
      act(() => { lastRec!.onerror?.({ error: 'network' }); });
      act(() => { vi.advanceTimersByTime(1000); });
      act(() => { lastRec!.onresult?.({ resultIndex: 0, results: [{ isFinal: false, 0: { transcript: 'hm' } }] }); });
      act(() => { vi.advanceTimersByTime(OFFLINE_ALERT_AFTER_MS); });
      expect(warn).not.toHaveBeenCalled();

      // An outage that lasts is heard once at 10 s, then every 5 minutes while it lasts.
      act(() => { lastRec!.onerror?.({ error: 'network' }); });
      act(() => { vi.advanceTimersByTime(OFFLINE_ALERT_AFTER_MS - 1); });
      expect(warn).not.toHaveBeenCalled();
      act(() => { vi.advanceTimersByTime(1); });
      expect(warn).toHaveBeenCalledTimes(1);
      act(() => { vi.advanceTimersByTime(OFFLINE_ALERT_REPEAT_MS); });
      expect(warn).toHaveBeenCalledTimes(2);

      // A blocked mic needs the player: heard at once.
      warn.mockClear();
      act(() => { lastRec!.onerror?.({ error: 'not-allowed' }); });
      expect(warn).toHaveBeenCalledTimes(1);
      act(() => { vi.advanceTimersByTime(OFFLINE_ALERT_REPEAT_MS * 2); });
      expect(warn).toHaveBeenCalledTimes(1);
    } finally {
      warn.mockRestore();
      vi.useRealTimers();
    }
  });

  it('words an offline gap in minutes and hours', () => {
    expect(gapWords(61_000)).toBe('1 min');
    expect(gapWords(8 * 60_000)).toBe('8 min');
    expect(gapWords(65 * 60_000)).toBe('1 h 5 min');
    expect(gapWords(120 * 60_000)).toBe('2 h');
  });

  it('invokes SpeechRecognition.start() synchronously on Start listening click even when available() is pending', () => {
    let createdCount = 0;
    const PendingAvailCtor = function (this: FakeRecognition) {
      createdCount++;
      const inst = new FakeRecognition();
      lastRec = inst;
      return inst;
    } as unknown as (new () => SpeechRecognitionLike) & { available: () => Promise<string> };
    PendingAvailCtor.available = () => new Promise<string>(() => {});
    (window as unknown as Record<string, unknown>).SpeechRecognition = PendingAvailCtor;

    useGame.setState({ liveFeedbackEnabled: true, liveFeedbackConsented: false });
    render(<LiveFeedbackPill />);

    fireEvent.click(screen.getByRole('button', { name: 'Start listening' }));
    expect(createdCount).toBe(1);
    expect(lastRec).not.toBeNull();
    expect(lastRec!.started).toBe(1);
    expect(lastRec!.stopped).toBe(0);
    expect(screen.getByTestId('live-feedback-pill').getAttribute('data-status')).toBe('starting');
  });

  it('resets autoPausedRef on disable/cleanup so a re-enabled session is never spuriously resumed on visibilitychange (#3256)', () => {
    try {
      useGame.setState({ liveFeedbackEnabled: true, liveFeedbackConsented: true });
      render(<LiveFeedbackPill />);
      act(() => { lastRec!.onstart?.(); });

      // Hide tab while listening -> sets autoPausedRef = true and pauses mic.
      Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true });
      act(() => { document.dispatchEvent(new Event('visibilitychange')); });
      expect(screen.getByTestId('live-feedback-pill').getAttribute('data-status')).toBe('paused');

      // Disable live feedback while hidden -> must reset autoPausedRef.
      act(() => { useGame.setState({ liveFeedbackEnabled: false }); });
      expect(screen.queryByTestId('live-feedback-pill')).toBeNull();

      // Return to visible tab while disabled, then re-enable live feedback.
      Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true });
      act(() => { useGame.setState({ liveFeedbackEnabled: true }); });
      expect(lastRec).not.toBeNull();
      const freshRec = lastRec;
      act(() => { freshRec!.onstart?.(); });

      // A fatal error in the new session + visibilitychange must NOT auto-resume from stale autoPausedRef.
      act(() => { freshRec!.onerror?.({ error: 'not-allowed' }); });
      expect(screen.getByTestId('live-feedback-pill').getAttribute('data-status')).toBe('error');
      act(() => { document.dispatchEvent(new Event('visibilitychange')); });
      expect(lastRec).toBe(freshRec);
      expect(screen.getByTestId('live-feedback-pill').getAttribute('data-status')).toBe('error');
    } finally {
      Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true });
    }
  });
});
