// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { Cinematic, FILM_HOLD_S, FILM_LOAD_TIMEOUT_MS } from './Cinematic';
import * as sound from '../feel/sound';

let host: HTMLDivElement, root: Root;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
  vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {});
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.restoreAllMocks(); vi.unstubAllGlobals(); });
const show = (done = vi.fn(), started = vi.fn()) => {
  act(() => root.render(<Cinematic src="test.mp4" title="Test film" done={done} started={started} />));
  return { done, started, video: host.querySelector('video')!, skip: host.querySelector('button')! };
};

it('retries blocked audible autoplay muted, then stays on the film', async () => {
  const muted: boolean[] = [];
  const play = vi.spyOn(HTMLMediaElement.prototype, 'play').mockImplementation(function (this: HTMLMediaElement) {
    muted.push(this.muted);
    return muted.length === 1 ? Promise.reject(new Error('autoplay blocked')) : Promise.resolve();
  });
  const { done, started, video } = show();
  await act(async () => {});
  expect(play).toHaveBeenCalledTimes(2);
  expect(muted).toEqual([false, true]);
  expect(video.muted).toBe(true);
  expect(started).toHaveBeenCalledTimes(1);
  expect(done).not.toHaveBeenCalled();
});

it('falls back exactly once when both attempts fail and the media also errors', async () => {
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockRejectedValue(new Error('unsupported'));
  const { done, video, skip } = show();
  await act(async () => {});
  act(() => { video.dispatchEvent(new Event('error')); video.dispatchEvent(new Event('ended')); skip.click(); });
  expect(done).toHaveBeenCalledTimes(1);
});

it('does not restart skipped playback when the first autoplay promise rejects late', async () => {
  let reject!: (reason: Error) => void;
  const play = vi.spyOn(HTMLMediaElement.prototype, 'play').mockImplementation(() => new Promise((_, fail) => { reject = fail; }));
  const { done, skip } = show();
  act(() => skip.click());
  await act(async () => reject(new Error('late rejection')));
  expect(play).toHaveBeenCalledTimes(1);
  expect(done).toHaveBeenCalledTimes(1);
});

it('cancels late autoplay retries after unmount', async () => {
  let reject!: (reason: Error) => void;
  const play = vi.spyOn(HTMLMediaElement.prototype, 'play').mockImplementation(() => new Promise((_, fail) => { reject = fail; }));
  const { done } = show();
  act(() => root.render(null));
  await act(async () => reject(new Error('late rejection')));
  expect(play).toHaveBeenCalledTimes(1);
  expect(done).not.toHaveBeenCalled();
});

it('rerenders do not restart playback and completion uses the latest callback', () => {
  const play = vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
  const first = show();
  const second = show();
  act(() => second.video.dispatchEvent(new Event('ended')));
  expect(play).toHaveBeenCalledTimes(1);
  expect(first.done).not.toHaveBeenCalled();
  expect(second.done).toHaveBeenCalledTimes(1);
});

it('keeps Tab on Skip, ignores composing/repeated keys, and consumes the skip key', () => {
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
  const { done, skip } = show();
  const under = vi.fn();
  window.addEventListener('keydown', under);
  const press = (init: KeyboardEventInit) => act(() => window.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init })));
  press({ key: 'Tab' });
  expect(document.activeElement).toBe(skip);
  press({ key: 'Enter', isComposing: true });
  press({ key: 'Escape', repeat: true });
  expect(done).not.toHaveBeenCalled();
  under.mockClear();
  press({ key: 'Escape' });
  expect(done).toHaveBeenCalledTimes(1);
  expect(under).not.toHaveBeenCalled();
  window.removeEventListener('keydown', under);
});

it('a different film gets fresh playback and completion after the previous film finished', () => {
  const play = vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
  const first = show();
  act(() => first.skip.click());
  const next = vi.fn();
  act(() => root.render(<Cinematic src="next.mp4" title="Next film" done={next} />));
  expect(play).toHaveBeenCalledTimes(2);
  act(() => host.querySelector('video')!.dispatchEvent(new Event('ended')));
  expect(next).toHaveBeenCalledTimes(1);
});


it('consumes repeated Enter on Skip before native button activation', () => {
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
  const { done, skip } = show();
  const repeated = new KeyboardEvent('keydown', { key: 'Enter', repeat: true, bubbles: true, cancelable: true });
  act(() => skip.dispatchEvent(repeated));
  expect(repeated.defaultPrevented).toBe(true);
  expect(done).not.toHaveBeenCalled();
});

it('releases setFilmPlaying(false) on finish() without double-decrementing on unmount, and stops trapping keys once finished', () => {
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
  const spy = vi.spyOn(sound, 'setFilmPlaying');
  const { done, skip } = show();
  expect(spy).toHaveBeenCalledWith(true);
  spy.mockClear();

  // Finishing releases music ducking immediately even while the component stays mounted.
  act(() => skip.click());
  expect(done).toHaveBeenCalledTimes(1);
  expect(spy).toHaveBeenCalledTimes(1);
  expect(spy).toHaveBeenCalledWith(false);

  // Subsequent keys are not trapped by the finished film.
  const under = vi.fn();
  window.addEventListener('keydown', under);
  act(() => window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })));
  expect(under).toHaveBeenCalledTimes(1);
  window.removeEventListener('keydown', under);

  // Unmounting does not call setFilmPlaying(false) a second time.
  spy.mockClear();
  act(() => root.render(null));
  expect(spy).not.toHaveBeenCalled();
});

it('arms the watchdog on load, waiting, and stalled, requires real currentTime progress to disarm, and releases sound exactly once', () => {
  vi.useFakeTimers();
  const setTime = (v: HTMLVideoElement, t: number) => {
    Object.defineProperty(v, 'currentTime', { configurable: true, writable: true, value: t });
  };
  try {
    vi.spyOn(HTMLMediaElement.prototype, 'play').mockImplementation(() => new Promise(() => {}));
    const spy = vi.spyOn(sound, 'setFilmPlaying');

    // 1) Initial load: `playing` and `timeupdate` at unchanged currentTime=0 do not disarm the load timeout.
    const loadDone = vi.fn();
    act(() => root.render(<Cinematic src="never-advances.mp4" title="Never advances" done={loadDone} />));
    const v0 = host.querySelector('video')!;
    expect(spy).toHaveBeenCalledWith(true);
    spy.mockClear();
    setTime(v0, 0);
    act(() => {
      v0.dispatchEvent(new Event('playing'));
      v0.dispatchEvent(new Event('timeupdate'));
    });
    expect(host.querySelector('[data-testid="cinematic"]')?.classList.contains('live')).toBe(true);
    act(() => vi.advanceTimersByTime(FILM_LOAD_TIMEOUT_MS - 1));
    expect(loadDone).not.toHaveBeenCalled();
    act(() => vi.advanceTimersByTime(1));
    expect(loadDone).toHaveBeenCalledTimes(1);
    expect(spy).toHaveBeenCalledTimes(1);
    expect(spy).toHaveBeenCalledWith(false);
    // Late error/ended or unmount must not double-finish or double-release sound.
    spy.mockClear();
    act(() => { v0.dispatchEvent(new Event('error')); v0.dispatchEvent(new Event('ended')); });
    expect(loadDone).toHaveBeenCalledTimes(1);
    expect(spy).not.toHaveBeenCalled();

    // 2) Mid-playback `waiting` sequence: real progress disarms load watchdog, later `waiting` rearms it,
    //    and `playing` without currentTime advance does not cancel it.
    const waitDone = vi.fn();
    act(() => root.render(<Cinematic src="mid-waiting.mp4" title="Mid waiting" done={waitDone} />));
    const v1 = host.querySelector('video')!;
    spy.mockClear();
    setTime(v1, 1.0);
    act(() => { v1.dispatchEvent(new Event('playing')); v1.dispatchEvent(new Event('timeupdate')); });
    act(() => vi.advanceTimersByTime(FILM_LOAD_TIMEOUT_MS * 2));
    expect(waitDone).not.toHaveBeenCalled();

    act(() => v1.dispatchEvent(new Event('waiting')));
    act(() => vi.advanceTimersByTime(FILM_LOAD_TIMEOUT_MS / 2));
    act(() => v1.dispatchEvent(new Event('playing'))); // unchanged currentTime=1.0
    act(() => vi.advanceTimersByTime(FILM_LOAD_TIMEOUT_MS / 2 - 1));
    expect(waitDone).not.toHaveBeenCalled();
    act(() => vi.advanceTimersByTime(1));
    expect(waitDone).toHaveBeenCalledTimes(1);
    expect(spy).toHaveBeenCalledTimes(1);
    expect(spy).toHaveBeenCalledWith(false);

    // 3) Mid-playback `stalled` followed by `timeupdate` at unchanged currentTime does not disarm or refresh deadline.
    const stallDone = vi.fn();
    act(() => root.render(<Cinematic src="mid-stalled.mp4" title="Mid stalled" done={stallDone} />));
    const v2 = host.querySelector('video')!;
    spy.mockClear();
    setTime(v2, 2.0);
    act(() => v2.dispatchEvent(new Event('timeupdate')));
    act(() => v2.dispatchEvent(new Event('stalled')));
    act(() => vi.advanceTimersByTime(FILM_LOAD_TIMEOUT_MS - 100));
    act(() => v2.dispatchEvent(new Event('timeupdate'))); // unchanged currentTime=2.0
    act(() => vi.advanceTimersByTime(99));
    expect(stallDone).not.toHaveBeenCalled();
    act(() => vi.advanceTimersByTime(1));
    expect(stallDone).toHaveBeenCalledTimes(1);
    expect(spy).toHaveBeenCalledTimes(1);
    expect(spy).toHaveBeenCalledWith(false);

    // 4) Real recovery from both `waiting` and `stalled` when currentTime actually advances, then normal `ended`.
    const recoverDone = vi.fn();
    act(() => root.render(<Cinematic src="recovers.mp4" title="Recovers" done={recoverDone} />));
    const v3 = host.querySelector('video')!;
    spy.mockClear();
    setTime(v3, 0.5);
    act(() => v3.dispatchEvent(new Event('timeupdate')));
    act(() => v3.dispatchEvent(new Event('waiting')));
    act(() => vi.advanceTimersByTime(FILM_LOAD_TIMEOUT_MS - 100));
    setTime(v3, 1.25);
    act(() => v3.dispatchEvent(new Event('timeupdate')));
    act(() => vi.advanceTimersByTime(FILM_LOAD_TIMEOUT_MS * 2));
    expect(recoverDone).not.toHaveBeenCalled();

    act(() => v3.dispatchEvent(new Event('stalled')));
    act(() => vi.advanceTimersByTime(FILM_LOAD_TIMEOUT_MS - 100));
    setTime(v3, 2.0);
    act(() => v3.dispatchEvent(new Event('timeupdate')));
    act(() => vi.advanceTimersByTime(FILM_LOAD_TIMEOUT_MS * 2));
    expect(recoverDone).not.toHaveBeenCalled();

    act(() => v3.dispatchEvent(new Event('ended')));
    expect(recoverDone).toHaveBeenCalledTimes(1);
    expect(spy).toHaveBeenCalledTimes(1);
    expect(spy).toHaveBeenCalledWith(false);

    spy.mockClear();
    act(() => root.render(null));
    expect(spy).not.toHaveBeenCalled();
  } finally {
    vi.useRealTimers();
  }
});

/** A film and its card as one scene: happy-dom has no media clock, so the test moves it. */
function scene(extra: { onGuide?: () => void } = {}) {
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
  let frame: FrameRequestCallback | null = null;
  vi.stubGlobal('requestAnimationFrame', (cb: FrameRequestCallback) => { frame = cb; return 1; });
  vi.stubGlobal('cancelAnimationFrame', () => { frame = null; });
  const now = vi.spyOn(performance, 'now').mockReturnValue(10_000);
  const done = vi.fn(), onContinue = vi.fn();
  act(() => root.render(<Cinematic src="archer.mp4" kicker="You trained your first" title="Archer" done={done}
    scene={{ line: 'Strikes from 2 tiles away.', stats: [{ value: 8, label: 'strength' }, { value: 2, label: 'moves' }], onContinue, ...extra }} />));
  const video = host.querySelector('video')!;
  let at = 0;
  Object.defineProperty(video, 'currentTime', { configurable: true, get: () => at, set: (t: number) => { at = t; } });
  Object.defineProperty(video, 'duration', { configurable: true, get: () => 8 });
  const seek = (t: number) => { at = t; act(() => { video.dispatchEvent(new Event('timeupdate')); }); act(() => { const f = frame; frame = null; f?.(0); }); };
  const later = (ms: number) => now.mockReturnValue(10_000 + ms);
  const press = (key: string) => act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })); });
  return { video, seek, later, press, done, onContinue, phase: () => host.querySelector('.et-cine')!.getAttribute('data-phase'), time: () => at };
}

it('a scene says what it shows, stops before the fade to black and waits for Continue', () => {
  const s = scene();
  s.seek(1);
  expect(host.querySelector('h2')!.textContent).toBe('Archer');
  expect(host.querySelector('.et-cine-kicker')!.textContent).toBe('You trained your first');
  expect(host.querySelector('.et-cine-stats')!.textContent).toBe('8 strength2 moves');
  expect(s.phase()).toBe('playing');
  s.seek(8 - FILM_HOLD_S);
  expect(s.phase()).toBe('held');
  s.seek(7);
  expect(s.phase()).toBe('held');
  expect(s.done).not.toHaveBeenCalled();
  s.later(7000);
  act(() => host.querySelector<HTMLButtonElement>('.et-skip')!.click());
  expect(s.onContinue).toHaveBeenCalledTimes(1);
  expect(s.done).not.toHaveBeenCalled();
});

it('one press ends a scene at any time, but never a press meant for the screen before it', () => {
  const s = scene();
  s.seek(0.3);
  s.later(300); s.press('Enter');
  expect(s.onContinue).not.toHaveBeenCalled();
  s.later(900); s.press('m'); act(() => s.video.click());
  expect(s.onContinue).not.toHaveBeenCalled();
  s.press('Escape');
  expect(s.onContinue).toHaveBeenCalledTimes(1);
});

it('a scene that ended out of sight goes back to its clear frame, and one that breaks midway keeps its words', () => {
  const s = scene();
  s.seek(3);
  act(() => { s.video.currentTime = 8; s.video.dispatchEvent(new Event('ended')); });
  expect(s.phase()).toBe('held');
  expect(s.time()).toBeCloseTo(8 - FILM_HOLD_S);
  act(() => { s.video.dispatchEvent(new Event('error')); });
  expect(s.done).not.toHaveBeenCalled();
  expect(host.querySelector('h2')!.textContent).toBe('Archer');
});

it('a scene says Skip until its first frame, and clicking Continue closes a live scene immediately', () => {
  const s = scene();
  const button = host.querySelector<HTMLButtonElement>('.et-skip')!;
  expect(button.textContent).toMatch(/^Skip/);
  s.seek(0.2);
  expect(button.textContent).toMatch(/^Continue/);
  // Keyboard press inside the settle window stays guarded; an explicit click on Continue closes at once.
  s.later(100);
  s.press('Enter');
  expect(s.onContinue).not.toHaveBeenCalled();
  act(() => button.click());
  expect(s.onContinue).toHaveBeenCalledTimes(1);
  expect(s.done).not.toHaveBeenCalled();
});

it('a scene that dispatches playing at currentTime=0 shows Continue and calls onContinue (not done) on click, while guarding early Enter', () => {
  const s = scene();
  const button = host.querySelector<HTMLButtonElement>('.et-skip')!;
  expect(button.textContent).toMatch(/^Skip/);
  act(() => { s.video.dispatchEvent(new Event('playing')); });
  expect(button.textContent).toMatch(/^Continue/);
  // Early Enter inside the settle window must neither dismiss nor fall back to the still card.
  s.later(100);
  s.press('Enter');
  expect(s.onContinue).not.toHaveBeenCalled();
  expect(s.done).not.toHaveBeenCalled();
  // Explicit click on Continue ends the scene via onContinue without falling back to done.
  act(() => button.click());
  expect(s.onContinue).toHaveBeenCalledTimes(1);
  expect(s.done).not.toHaveBeenCalled();
  // Early Enter inside the settle window must neither dismiss nor fall back to the still card, even while loading.
  const loading = scene();
  loading.later(100);
  loading.press('Enter');
  expect(loading.onContinue).not.toHaveBeenCalled();
  expect(loading.done).not.toHaveBeenCalled();
});

it('a scene that dispatches waiting at currentTime=0.1 before playing/timeupdate stays Skip and falls back to done (not onContinue)', () => {
  const s = scene();
  const button = host.querySelector<HTMLButtonElement>('.et-skip')!;
  s.video.currentTime = 0.1;
  act(() => { s.video.dispatchEvent(new Event('waiting')); });
  expect(button.textContent).toMatch(/^Skip/);
  s.later(100);
  act(() => button.click());
  expect(s.done).toHaveBeenCalledTimes(1);
  expect(s.onContinue).not.toHaveBeenCalled();
});

it('a scene whose film never shows gives way to the card', () => {
  const s = scene();
  act(() => { s.video.dispatchEvent(new Event('error')); });
  expect(s.done).toHaveBeenCalledTimes(1);
  expect(s.onContinue).not.toHaveBeenCalled();
});

it('How to Play joins Continue once the scene has stopped, and Tab reaches both', () => {
  const onGuide = vi.fn();
  const s = scene({ onGuide });
  s.seek(1);
  expect(host.querySelector('[data-unit-intro-guide]')).toBeNull();
  s.seek(7);
  const guide = host.querySelector<HTMLButtonElement>('[data-unit-intro-guide]')!;
  s.press('Tab');
  expect(document.activeElement).toBe(guide);
  const enter = new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true });
  act(() => { guide.dispatchEvent(enter); });
  expect(enter.defaultPrevented).toBe(false);
  expect(s.onContinue).not.toHaveBeenCalled();
  act(() => guide.click());
  expect(onGuide).toHaveBeenCalledTimes(1);
  s.press('Tab');
  expect(document.activeElement).toBe(host.querySelector('.et-skip'));
});
