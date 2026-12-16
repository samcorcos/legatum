// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { SpeechRecognitionLike } from '../liveFeedback';
import { useGame } from '../store';
import { LiveFeedbackPill } from './LiveFeedbackPill';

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
  beforeEach(() => {
    installFakeSpeech();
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
    vi.useRealTimers();
    Reflect.deleteProperty(document, 'visibilityState');
    delete (window as unknown as Record<string, unknown>).SpeechRecognition;
  });

  it('renders nothing when disabled or on phone layout', () => {
    const { container } = render(<LiveFeedbackPill />);
    expect(container.firstChild).toBeNull();

    window.matchMedia = vi.fn().mockReturnValue({
      matches: true,
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
      addListener: vi.fn(),
      removeListener: vi.fn(),
    });
    useGame.setState({ liveFeedbackEnabled: true, liveFeedbackConsented: true });
    const phoneRender = render(<LiveFeedbackPill />);
    expect(phoneRender.container.firstChild).toBeNull();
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

  it('waits for a visible tab before starting and cancels network retries while hidden', () => {
    vi.useFakeTimers();
    const visibility = (value: string) => {
      Object.defineProperty(document, 'visibilityState', { value, configurable: true });
      act(() => { document.dispatchEvent(new Event('visibilitychange')); });
    };
    visibility('hidden');
    useGame.setState({ liveFeedbackEnabled: true, liveFeedbackConsented: true });
    render(<LiveFeedbackPill />);
    expect(lastRec).toBeNull();
    visibility('visible');
    const first = lastRec!;
    act(() => { first.onerror?.({ error: 'network' }); });
    visibility('hidden');
    act(() => { vi.advanceTimersByTime(30_000); });
    expect(lastRec).toBe(first);
    visibility('visible');
    expect(lastRec).not.toBe(first);
    expect(lastRec!.started).toBe(1);
  });

  it('dates network outages and keeps the recovery notice until a final line', () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date(2026, 11, 16, 14, 32));
    useGame.setState({ liveFeedbackEnabled: true, liveFeedbackConsented: true });
    render(<LiveFeedbackPill />);
    const pill = screen.getByTestId('live-feedback-pill');
    const caption = screen.getByTestId('live-feedback-caption');
    for (const seconds of [1, 2, 5, 10, 30, 30]) {
      act(() => { lastRec!.onstart?.(); lastRec!.onerror?.({ error: 'network' }); });
      expect(pill.querySelector('.lf-dot.err')).not.toBeNull();
      expect(caption.textContent).toBe('Speech service offline since 14:32 · retrying');
      act(() => { vi.advanceTimersByTime(seconds * 1000); });
    }
    act(() => { lastRec!.onstart?.(); });
    expect(pill.querySelector('.lf-dot.live')).not.toBeNull();
    expect(caption.textContent).toBe('Back · offline 1 min');
    act(() => { lastRec!.onresult?.({ resultIndex: 0, results: [{ isFinal: false, 0: { transcript: 'test' } }] }); });
    expect(caption.textContent).toBe('Back · offline 1 min');
    act(() => { lastRec!.onresult?.({ resultIndex: 0, results: [{ isFinal: true, 0: { transcript: 'test' } }] }); });
    expect(caption.textContent).toBe('T12 · test');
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

    act(() => { document.dispatchEvent(new Event('visibilitychange')); });
    expect(pill.getAttribute('data-status')).toBe('starting');
    act(() => { lastRec!.onstart?.(); });
    const pauseBtn = screen.getByRole('button', { name: 'Pause' });
    expect(pauseBtn.getAttribute('tabindex')).toBe('-1');
    fireEvent.click(pauseBtn);
    expect(pill.getAttribute('data-status')).toBe('paused');
    expect(screen.getByRole('button', { name: 'Resume' })).not.toBeNull();

    // An explicit pause survives a tab round trip.
    const pausedRec = lastRec;
    for (const value of ['hidden', 'visible']) {
      Object.defineProperty(document, 'visibilityState', { value, configurable: true });
      act(() => { document.dispatchEvent(new Event('visibilitychange')); });
    }
    expect(lastRec).toBe(pausedRec);
    expect(pill.getAttribute('data-status')).toBe('paused');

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
});
