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

  it('surfaces fatal errors (not-allowed, audio-capture) and stops auto-restart until Retry', () => {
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
    expect(states.at(-1)).toMatchObject({ status: 'error', error: 'Mic blocked — allow in browser', speaking: false });
    expect(timers.length).toBe(0);

    ctrl.retry();
    const rec2 = FakeRecognition.instances[1]!;
    expect(rec2.started).toBe(true);
    rec2.onstart?.();
    expect(states.at(-1)).toMatchObject({ status: 'listening', error: null });
  });

  it('retries a dropped speech service with backoff, says since when, and reports a long gap once back', () => {
    FakeRecognition.instances = [];
    const states: LiveFeedbackSnapshot[] = [];
    const timers: Array<{ id: number; fn: () => void; ms: number }> = [];
    let nextId = 0;
    let clock = 1_000_000;
    const finals: string[] = [];
    const ctrl = createLiveFeedbackController({
      ctor: FakeRecognition,
      onState: (s) => states.push(s),
      onFinalText: (t) => finals.push(t),
      setTimer: (fn, ms) => { const id = ++nextId; timers.push({ id, fn, ms }); return id as unknown as ReturnType<typeof setTimeout>; },
      clearTimer: (id) => { const i = timers.findIndex((t) => t.id === id); if (i >= 0) timers.splice(i, 1); },
      now: () => clock,
    });
    const runNext = () => { const t = timers.shift()!; clock += t.ms; t.fn(); return t.ms; };

    ctrl.start();
    FakeRecognition.instances[0]!.onstart?.();
    FakeRecognition.instances[0]!.onerror?.({ error: 'network' });
    // Not fatal: it says so and keeps trying, with growing waits that settle at 30 s.
    expect(states.at(-1)).toMatchObject({ status: 'restarting', error: 'Speech service offline', offlineSince: 1_000_000 });
    const waits: number[] = [];
    for (let i = 1; i <= 6; i++) {
      waits.push(runNext());
      const inst = FakeRecognition.instances[i]!;
      expect(inst.started).toBe(true);
      inst.onstart?.();
      inst.onerror?.({ error: 'network' });
      expect(states.at(-1)).toMatchObject({ status: 'restarting', offlineSince: 1_000_000 });
    }
    expect(waits).toEqual([1000, 2000, 5000, 10_000, 30_000, 30_000]);
    expect(timers.filter((t) => t.ms === 5000)).toHaveLength(0);

    // The service answers again and holds: the outage clears and its length is reported until the next line.
    runNext();
    const back = FakeRecognition.instances[7]!;
    back.onstart?.();
    expect(states.at(-1)).toMatchObject({ status: 'listening', offlineSince: 1_000_000 });
    runNext(); // the 5 s hold
    const gap = clock - 1_000_000;
    expect(states.at(-1)).toMatchObject({ status: 'listening', offlineSince: null, error: null, lastGapMs: gap });
    back.onresult?.({ resultIndex: 0, results: [{ isFinal: true, 0: { transcript: 'back again' } }] });
    expect(finals).toEqual(['back again']);
    expect(states.at(-1)).toMatchObject({ lastGapMs: null });

    // The backoff starts over after a recovery.
    back.onerror?.({ error: 'network' });
    expect(timers.at(-1)?.ms).toBe(1000);
    ctrl.stop();
  });

  it('does not report a short network blip, and a pause ends the outage', () => {
    FakeRecognition.instances = [];
    const states: LiveFeedbackSnapshot[] = [];
    const timers: Array<{ id: number; fn: () => void; ms: number }> = [];
    let nextId = 0;
    let clock = 0;
    const ctrl = createLiveFeedbackController({
      ctor: FakeRecognition,
      onState: (s) => states.push(s),
      onFinalText: () => {},
      setTimer: (fn, ms) => { const id = ++nextId; timers.push({ id, fn, ms }); return id as unknown as ReturnType<typeof setTimeout>; },
      clearTimer: (id) => { const i = timers.findIndex((t) => t.id === id); if (i >= 0) timers.splice(i, 1); },
      now: () => clock,
    });
    ctrl.start();
    FakeRecognition.instances[0]!.onerror?.({ error: 'network' });
    clock += 1000; timers.shift()!.fn();
    FakeRecognition.instances[1]!.onresult?.({ resultIndex: 0, results: [{ isFinal: false, 0: { transcript: 'hm' } }] });
    expect(states.at(-1)).toMatchObject({ offlineSince: null, lastGapMs: null, error: null });

    FakeRecognition.instances[1]!.onerror?.({ error: 'network' });
    expect(states.at(-1)?.offlineSince).toBe(1000);
    ctrl.pause();
    expect(states.at(-1)).toMatchObject({ status: 'paused', offlineSince: null });
    ctrl.stop();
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

  it('preserves offline error during retry probation while offlineSince !== null and resets networkFailures in stop() (#3256)', () => {
    FakeRecognition.instances = [];
    const states: LiveFeedbackSnapshot[] = [];
    const timers: Array<{ id: number; fn: () => void; ms: number }> = [];
    let nextId = 0;
    let clock = 50_000;
    const ctrl = createLiveFeedbackController({
      ctor: FakeRecognition,
      onState: (s) => states.push(s),
      onFinalText: () => {},
      setTimer: (fn, ms) => { const id = ++nextId; timers.push({ id, fn, ms }); return id as unknown as ReturnType<typeof setTimeout>; },
      clearTimer: (id) => { const i = timers.findIndex((t) => t.id === id); if (i >= 0) timers.splice(i, 1); },
      now: () => clock,
    });

    ctrl.start();
    FakeRecognition.instances[0]!.onstart?.();
    FakeRecognition.instances[0]!.onerror?.({ error: 'network' });
    expect(states.at(-1)).toMatchObject({ status: 'restarting', error: 'Speech service offline', offlineSince: 50_000 });

    // Backoff retry launches a new instance: error must NOT be wiped while offlineSince !== null.
    const retryTimer1 = timers.shift()!;
    expect(retryTimer1.ms).toBe(1000);
    clock += retryTimer1.ms;
    retryTimer1.fn();
    expect(states.at(-1)).toMatchObject({ status: 'restarting', error: 'Speech service offline', offlineSince: 50_000 });

    // During probation (onstart fired, waiting 5s before markOnline), error remains consistent with offlineSince.
    FakeRecognition.instances[1]!.onstart?.();
    expect(states.at(-1)).toMatchObject({ status: 'listening', error: 'Speech service offline', offlineSince: 50_000 });

    // Escalate networkFailures further, then stop() and restart: backoff must reset to 1000ms.
    FakeRecognition.instances[1]!.onerror?.({ error: 'network' });
    expect(timers.at(-1)?.ms).toBe(2000);
    const retryTimer2 = timers.shift()!;
    clock += retryTimer2.ms;
    retryTimer2.fn();
    FakeRecognition.instances[2]!.onerror?.({ error: 'network' });
    expect(timers.at(-1)?.ms).toBe(5000);

    ctrl.stop();
    expect(timers).toHaveLength(0);
    expect(states.at(-1)).toMatchObject({ status: 'off', error: null, offlineSince: null });

    ctrl.start();
    FakeRecognition.instances[3]!.onerror?.({ error: 'network' });
    expect(timers.at(-1)?.ms).toBe(1000);
    ctrl.stop();
  });
});
