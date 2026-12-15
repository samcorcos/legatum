import { describe, expect, it } from 'vitest';
import {
  createLiveFeedbackController,
  makeFeedbackEntry,
  type LiveFeedbackSnapshot,
  type SpeechRecognitionLike,
} from './liveFeedback';

class FakeRecognition implements SpeechRecognitionLike {
  static instances: FakeRecognition[] = [];
  continuous = false;
  interimResults = false;
  lang = '';
  processLocally?: boolean = false;
  onstart: (() => void) | null = null;
  onend: (() => void) | null = null;
  onerror: ((ev: { error?: string }) => void) | null = null;
  onspeechstart: (() => void) | null = null;
  onspeechend: (() => void) | null = null;
  onresult: ((ev: { resultIndex: number; results: ArrayLike<{ isFinal: boolean; 0?: { transcript?: string } }> }) => void) | null = null;
  started = false;
  aborted = false;

  constructor() {
    FakeRecognition.instances.push(this);
  }
  start() { this.started = true; }
  stop() { this.started = false; }
  abort() { this.aborted = true; }
}

describe('liveFeedback (#1888)', () => {
  it('only enters listening after onstart, tracks speaking truthfully, and drops red dot while restarting', () => {
    FakeRecognition.instances = [];
    const states: LiveFeedbackSnapshot[] = [];
    const finals: string[] = [];
    const timers: Array<() => void> = [];
    const ctrl = createLiveFeedbackController({
      ctor: FakeRecognition,
      onState: (s) => states.push(s),
      onFinalText: (t) => finals.push(t),
      setTimer: (fn) => { timers.push(fn); return timers.length as unknown as ReturnType<typeof setTimeout>; },
      clearTimer: () => {},
    });

    ctrl.start();
    const rec1 = FakeRecognition.instances[0]!;
    expect(rec1.continuous).toBe(true);
    expect(rec1.interimResults).toBe(true);
    expect(rec1.processLocally).toBe(true);
    expect(states.at(-1)?.status).toBe('starting');

    rec1.onstart?.();
    expect(states.at(-1)).toMatchObject({ status: 'listening', speaking: false, error: null });

    rec1.onspeechstart?.();
    expect(states.at(-1)?.speaking).toBe(true);

    rec1.onresult?.({ resultIndex: 0, results: [{ isFinal: false, 0: { transcript: 'why is this' } }] });
    expect(states.at(-1)?.interim).toBe('why is this');

    rec1.onresult?.({ resultIndex: 0, results: [{ isFinal: true, 0: { transcript: 'why is this forest empty' } }] });
    expect(finals).toEqual(['why is this forest empty']);
    expect(states.at(-1)?.interim).toBe('');

    rec1.onspeechend?.();
    expect(states.at(-1)?.speaking).toBe(false);

    // Silence timeout ends recognition -> status drops to restarting (not listening) until next onstart.
    rec1.onend?.();
    expect(states.at(-1)).toMatchObject({ status: 'restarting', speaking: false });
    expect(timers.length).toBe(1);

    timers.shift()!();
    const rec2 = FakeRecognition.instances[1]!;
    expect(states.at(-1)?.status).toBe('restarting');
    rec2.onstart?.();
    expect(states.at(-1)?.status).toBe('listening');

    ctrl.pause();
    expect(states.at(-1)).toMatchObject({ status: 'paused', speaking: false });
    ctrl.stop();
    expect(states.at(-1)?.status).toBe('off');
  });

  it('surfaces fatal errors (not-allowed, audio-capture, network) and stops auto-restart until Retry', () => {
    FakeRecognition.instances = [];
    const states: LiveFeedbackSnapshot[] = [];
    const timers: Array<() => void> = [];
    const ctrl = createLiveFeedbackController({
      ctor: FakeRecognition,
      onState: (s) => states.push(s),
      onFinalText: () => {},
      setTimer: (fn) => { timers.push(fn); return timers.length as unknown as ReturnType<typeof setTimeout>; },
      clearTimer: () => {},
    });

    ctrl.start();
    const rec = FakeRecognition.instances[0]!;
    rec.onerror?.({ error: 'not-allowed' });
    expect(states.at(-1)).toMatchObject({ status: 'error', error: 'Mic blocked', speaking: false });
    expect(timers.length).toBe(0);

    ctrl.retry();
    const rec2 = FakeRecognition.instances[1]!;
    rec2.onstart?.();
    expect(states.at(-1)).toMatchObject({ status: 'listening', error: null });
  });

  it('clips text and focus fields cleanly in makeFeedbackEntry', () => {
    const entry = makeFeedbackEntry(14, '  hello   world  ', { hex: [12, 28], selection: 'unit:7', panel: 'unit' }, new Date('2026-12-14T23:55:00.000Z'));
    expect(entry).toEqual({
      turn: 14,
      ts: '2026-12-14T23:55:00.000Z',
      text: 'hello world',
      focus: { hex: [12, 28], selection: 'unit:7', panel: 'unit' },
    });
    expect(makeFeedbackEntry(14, '   ')).toBeNull();
    expect(makeFeedbackEntry(14, 'x'.repeat(1500))?.text.length).toBe(1000);
  });
});
