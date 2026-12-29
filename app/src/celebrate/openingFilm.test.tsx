// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useCombatFx } from '../feel';
import { useGame } from '../store';
import type { PlayerView } from '../types';
import { filmUrl } from './filmManifest';
import { currentFilmScope } from './filmScope';
import { finishMomentFilm, resetMomentFilms } from './momentFilms';
import { openingFilmReady, useOpeningFilmUp, warmOpeningFilm } from './openingFilm';

let root: Root, up: boolean;
const Probe = () => { up = useOpeningFilmUp(); return null; };
const begin = (turn = 1) => act(() => {
  useGame.setState({ views: [{ turn } as PlayerView], seat: 0, introSeats: [0] });
  root.render(<Probe />);
});
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  resetMomentFilms();
  useCombatFx.getState().update({ enabled: true });
  root = createRoot(document.createElement('div'));
});
afterEach(() => {
  act(() => { root.unmount(); finishMomentFilm('opening'); });
  useGame.setState({ views: null, introSeats: [] });
  localStorage.clear();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it('holds a new game until its film finishes', () => {
  begin();
  expect(up).toBe(true);
  act(() => finishMomentFilm('opening', currentFilmScope()));
  expect(up).toBe(false);
});

it('holds nothing when no film plays: animations off, a later turn, no introduction', () => {
  begin(2);
  expect(up).toBe(false);
  begin();
  expect(up).toBe(true);
  act(() => useGame.setState({ introSeats: [] }));
  expect(up).toBe(false);
  begin();
  act(() => useCombatFx.getState().update({ enabled: false }));
  expect(up).toBe(false);
});

it('fetches the film once from the setup screen, and not when it would not play', () => {
  const made = vi.spyOn(document, 'createElement');
  const films = () => made.mock.results.map((r) => r.value as HTMLElement).filter((e): e is HTMLVideoElement => e.tagName === 'VIDEO');
  localStorage.setItem('legatum.intro.v1', 'off');
  warmOpeningFilm();
  expect(films()).toHaveLength(0);
  localStorage.clear();
  warmOpeningFilm();
  warmOpeningFilm();
  expect(films()).toHaveLength(1);
  expect(films()[0]!.src).toBe(filmUrl('opening'));
  finishMomentFilm('opening');
  expect(films()[0]!.hasAttribute('src')).toBe(false);
});

it('resolves openingFilmReady true immediately when no film is warming, on canplaythrough, and false on timeout', async () => {
  await expect(openingFilmReady()).resolves.toBe(true);
  const made = vi.spyOn(document, 'createElement');
  warmOpeningFilm();
  const video = made.mock.results.map((r) => r.value as HTMLElement).find((e): e is HTMLVideoElement => e.tagName === 'VIDEO')!;
  let result: boolean | undefined;
  const p = openingFilmReady(undefined, 60_000).then((ok) => { result = ok; });
  await Promise.resolve();
  expect(result).toBeUndefined();
  video.dispatchEvent(new Event('canplaythrough'));
  await p;
  expect(result).toBe(true);
  // Timeout skips warm-up so a slow connection never competes with the film.
  await expect(openingFilmReady(undefined, 1)).resolves.toBe(false);
  // A film that already failed before openingFilmReady() runs resolves immediately instead of timing out.
  Object.defineProperty(video, 'error', { value: { code: 2 }, configurable: true });
  await expect(openingFilmReady(undefined, 60_000)).resolves.toBe(true);
});
