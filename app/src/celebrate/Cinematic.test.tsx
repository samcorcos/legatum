// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { Cinematic } from './Cinematic';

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
