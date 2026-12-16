import { describe, expect, it } from 'vitest';
import {
  createLiveFeedbackController,
  makeFeedbackEntry,
  sanitizeLiveFeedback,
  type LiveFeedbackSnapshot,
  type SpeechRecognitionCtor,
  type SpeechRecognitionLike,
} from './liveFeedback';

class FakeRecognition implements SpeechRecognitionLike {
  static instances: FakeRecognition[] = [];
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
    // Absent SpeechRecognition.available(): processLocally must remain unset.
    expect(rec1.processLocally).toBeUndefined();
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

  it('starts synchronously even while SpeechRecognition.available() is pending and uses processLocally once available resolves', async () => {
    FakeRecognition.instances = [];
    let resolveAvail!: (v: string) => void;
    const AvailableCtor = class extends FakeRecognition {
      static available = () => new Promise<string>((r) => { resolveAvail = r; });
    } as unknown as SpeechRecognitionCtor;

    const statesA: LiveFeedbackSnapshot[] = [];
    const ctrlA = createLiveFeedbackController({
      ctor: AvailableCtor,
      onState: (s) => statesA.push(s),
      onFinalText: () => {},
    });
    // First start must invoke inst.start() synchronously (preserving user click gesture) without waiting on available().
    ctrlA.start();
    expect(FakeRecognition.instances).toHaveLength(1);
    expect(FakeRecognition.instances[0]!.started).toBe(true);
    expect(FakeRecognition.instances[0]!.processLocally).toBeUndefined();

    // Once available() resolves to 'available', subsequent launches (e.g. retry/resume/restart) enable processLocally synchronously.
    resolveAvail('available');
    await Promise.resolve();
    await Promise.resolve();
    ctrlA.retry();
    expect(FakeRecognition.instances).toHaveLength(2);
    expect(FakeRecognition.instances[1]!.started).toBe(true);
    expect(FakeRecognition.instances[1]!.processLocally).toBe(true);
    ctrlA.stop();

    FakeRecognition.instances = [];
    const UnavailableCtor = class extends FakeRecognition {
      static available = async () => 'downloadable';
    } as unknown as SpeechRecognitionCtor;

    const statesU: LiveFeedbackSnapshot[] = [];
    const ctrlU = createLiveFeedbackController({
      ctor: UnavailableCtor,
      onState: (s) => statesU.push(s),
      onFinalText: () => {},
    });
    await Promise.resolve();
    await Promise.resolve();
    ctrlU.start();
    expect(FakeRecognition.instances).toHaveLength(1);
    expect(FakeRecognition.instances[0]!.started).toBe(true);
    expect(FakeRecognition.instances[0]!.processLocally).toBeUndefined();
    ctrlU.stop();
  });

  it('stops auto-restart after 3 recurring non-fatal errors even when onstart fires each time', () => {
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
    for (let i = 0; i < 3; i++) {
      const rec = FakeRecognition.instances[i]!;
      rec.onstart?.();
      rec.onerror?.({ error: 'bad-grammar' });
      if (i < 2) {
        rec.onend?.();
        expect(timers.length).toBe(1);
        timers.shift()!();
      }
    }
    expect(states.at(-1)).toMatchObject({ status: 'error', error: 'Speech stopped' });
    expect(timers.length).toBe(0);
  });

  it('backs off network errors through repeated starts and cancels retries on Pause or Stop', () => {
    FakeRecognition.instances = [];
    const delays: number[] = [];
    const states: LiveFeedbackSnapshot[] = [];
    let timer: (() => void) | null = null;
    const ctrl = createLiveFeedbackController({
      ctor: FakeRecognition,
      onState: (s) => states.push(s),
      onFinalText: () => {},
      setTimer: (fn, ms) => { timer = fn; return delays.push(ms); },
      clearTimer: () => { timer = null; },
    });
    ctrl.start();
    for (const delay of [1000, 2000, 5000, 10000, 30000, 30000]) {
      const rec = FakeRecognition.instances.at(-1)!;
      rec.onstart?.();
      const staleEnd = rec.onend;
      rec.onerror?.({ error: 'network' });
      staleEnd?.();
      expect(states.at(-1)?.status).toBe('restarting');
      expect(delays.at(-1)).toBe(delay);
      timer!();
    }
    const rec = FakeRecognition.instances.at(-1)!;
    rec.onstart?.();
    rec.onresult?.({ resultIndex: 0, results: [{ isFinal: true, 0: { transcript: 'back' } }] });
    rec.onerror?.({ error: 'network' });
    expect(delays.at(-1)).toBe(1000);
    ctrl.pause();
    expect(timer).toBeNull();
    ctrl.resume();
    FakeRecognition.instances.at(-1)!.onerror?.({ error: 'network' });
    ctrl.stop();
    expect(timer).toBeNull();
    ctrl.setHidden(true);
    ctrl.setHidden(false);
    expect(states.at(-1)?.status).toBe('off');
  });

  it.each([
    ['not-allowed', 'Mic blocked — allow in browser'],
    ['service-not-allowed', 'Mic blocked — allow in browser'],
    ['audio-capture', 'No microphone'],
  ])('stops auto-restart on %s until Retry', (error, label) => {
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
    rec.onerror?.({ error });
    ctrl.setHidden(true);
    ctrl.setHidden(false);
    expect(states.at(-1)).toMatchObject({ status: 'error', error: label, speaking: false });
    expect(timers.length).toBe(0);

    ctrl.retry();
    const rec2 = FakeRecognition.instances[1]!;
    expect(rec2.started).toBe(true);
    rec2.onstart?.();
    expect(states.at(-1)).toMatchObject({ status: 'listening', error: null });
  });

  it('clips text and focus fields cleanly in makeFeedbackEntry and sanitizeLiveFeedback', () => {
    const entry = makeFeedbackEntry(14, '  hello   world  ', { hex: [12, 28], selection: 'unit:7', panel: 'unit' }, new Date('2026-12-14T23:55:00.000Z'));
    expect(entry).toEqual({
      turn: 14,
      ts: '2026-12-14T23:55:00.000Z',
      text: 'hello world',
      focus: { hex: [12, 28], selection: 'unit:7', panel: 'unit' },
    });
    expect(makeFeedbackEntry(14, '   ')).toBeNull();
    expect(makeFeedbackEntry(14, 'x'.repeat(1500))?.text.length).toBe(1000);

    const sanitized = sanitizeLiveFeedback([
      null,
      { turn: 'bad', text: 'nope' },
      { turn: 5, ts: '2026-12-15T00:00:00.000Z', text: '  good note  ', focus: { hex: [1, 2], panel: 'city' } },
      { turn: 6, ts: 'not-a-date', text: '   ' },
    ]);
    expect(sanitized).toHaveLength(1);
    expect(sanitized[0]).toEqual({
      turn: 5,
      ts: '2026-12-15T00:00:00.000Z',
      text: 'good note',
      focus: { hex: [1, 2], panel: 'city' },
    });
  });
});
