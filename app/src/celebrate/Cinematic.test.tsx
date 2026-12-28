// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { Cinematic, FILM_LOAD_TIMEOUT_MS } from './Cinematic';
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
