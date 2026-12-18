// @vitest-environment happy-dom
import { describe, expect, it, beforeEach, afterEach, vi } from 'vitest';
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import type { SpeechRecognitionLike } from '../../liveFeedback';
import { useGame } from '../../store';
import { LiveFeedbackChip } from './LiveFeedbackChip';

class FakeRecognition implements SpeechRecognitionLike {
  continuous = false;
  interimResults = false;
  lang = '';
  onstart: (() => void) | null = null;
  onend: (() => void) | null = null;
  onerror: ((ev: { error?: string }) => void) | null = null;
  onspeechstart: (() => void) | null = null;
  onspeechend: (() => void) | null = null;
  onresult: SpeechRecognitionLike['onresult'] = null;
  start = vi.fn();
  stop = vi.fn();
  abort = vi.fn();
}

let instances: FakeRecognition[] = [];

function installFakeSpeech(pendingAvailable = false) {
  instances = [];
  const Ctor = class extends FakeRecognition {
    constructor() {
      super();
      instances.push(this);
    }
  } as unknown as (new () => SpeechRecognitionLike) & { available?: () => Promise<string> };
  if (pendingAvailable) Ctor.available = () => new Promise(() => {});
  (window as unknown as Record<string, unknown>).SpeechRecognition = Ctor;
}

describe('LiveFeedbackChip (mobile)', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    installFakeSpeech();
    useGame.setState({
      views: [{ turn: 7, units: [], cities: [] }] as unknown as ReturnType<typeof useGame.getState>['views'],
      seat: 0,
      liveFeedbackEnabled: false,
      liveFeedbackConsented: false,
      liveFeedback: [],
    });
  });

  afterEach(() => {
    cleanup();
    vi.useRealTimers();
    delete (window as unknown as Record<string, unknown>).SpeechRecognition;
    delete (window as unknown as Record<string, unknown>).webkitSpeechRecognition;
  });

  it('renders nothing when disabled', () => {
    const { container } = render(<LiveFeedbackChip />);
    expect(container.firstChild).toBeNull();
  });

  it('shows consent sheet and calls SpeechRecognition.start() synchronously on tap', () => {
    installFakeSpeech(true);
    useGame.setState({ liveFeedbackEnabled: true, liveFeedbackConsented: false });
    render(<LiveFeedbackChip />);

    const dialog = screen.getByTestId('live-feedback-pill');
    expect(dialog.getAttribute('data-status')).toBe('consent');
    expect(instances).toHaveLength(0);

    fireEvent.click(screen.getByRole('button', { name: 'Start listening' }));
    expect(instances).toHaveLength(1);
    expect(instances[0]!.start).toHaveBeenCalledTimes(1);
    expect(useGame.getState().liveFeedbackConsented).toBe(true);
  });

  it('canceling consent turns live feedback off', () => {
    useGame.setState({ liveFeedbackEnabled: true, liveFeedbackConsented: false });
    render(<LiveFeedbackChip />);

    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(useGame.getState().liveFeedbackEnabled).toBe(false);
  });

  it('records interim/final speech, supports pause/resume, and opens/deletes/turns off in the transcript sheet', () => {
    useGame.setState({ liveFeedbackEnabled: true, liveFeedbackConsented: true });
    render(<LiveFeedbackChip />);

    expect(instances).toHaveLength(1);
    act(() => { instances[0]!.onstart?.(); });
    expect(screen.getByTestId('live-feedback-pill').getAttribute('data-status')).toBe('listening');

    // Interim & final text
    act(() => {
      instances[0]!.onspeechstart?.();
      instances[0]!.onresult?.({
        resultIndex: 0,
        results: [{ isFinal: false, 0: { transcript: 'Build a granary' } }],
      });
    });
    expect(screen.getByTestId('live-feedback-caption').textContent).toBe('Build a granary');

    act(() => {
      instances[0]!.onresult?.({
        resultIndex: 0,
        results: [{ isFinal: true, 0: { transcript: 'Build a granary first' } }],
      });
      instances[0]!.onspeechend?.();
    });
    expect(useGame.getState().liveFeedback).toHaveLength(1);
    expect(useGame.getState().liveFeedback[0]).toMatchObject({ turn: 7, text: 'Build a granary first' });

    // Pause / resume via chip button
    fireEvent.click(screen.getByRole('button', { name: 'Pause live feedback' }));
    expect(screen.getByTestId('live-feedback-pill').getAttribute('data-status')).toBe('paused');
    fireEvent.click(screen.getByRole('button', { name: 'Resume live feedback' }));
    expect(instances).toHaveLength(2);
    expect(instances[1]!.start).toHaveBeenCalledTimes(1);

    // Expand transcript sheet, verify entry, delete last, turn off
    fireEvent.click(screen.getByRole('button', { name: /Open transcript/i }));
    expect(screen.getByTestId('live-feedback-sheet')).toBeTruthy();
    expect(screen.getByTestId('live-feedback-list').textContent).toContain('Build a granary first');

    fireEvent.click(screen.getByRole('button', { name: 'Delete last' }));
    expect(useGame.getState().liveFeedback).toHaveLength(0);

    fireEvent.click(screen.getByRole('button', { name: 'Turn off' }));
    expect(useGame.getState().liveFeedbackEnabled).toBe(false);
  });
});
