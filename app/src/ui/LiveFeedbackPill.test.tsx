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
    useGame.setState({ liveFeedbackEnabled: true });
    const phoneRender = render(<LiveFeedbackPill />);
    expect(phoneRender.container.firstChild).toBeNull();
  });

  it('shows truthful listening/speaking/paused/error states and captures finalized entries with Delete last', () => {
    useGame.setState({ liveFeedbackEnabled: true });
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

    // Pause / Resume buttons must never steal focus (tabIndex=-1 + preventDefault on mousedown).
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
    expect(screen.getByTestId('live-feedback-caption').textContent).toBe('Mic blocked');
    expect(screen.getByRole('button', { name: 'Retry' })).not.toBeNull();
  });
});
