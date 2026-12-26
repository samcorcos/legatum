// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { FILM_SETTLE_MS, useFilmSettle, type UseFilmSettleOptions } from './useFilmSettle';
import { eraFilmPlayed, markEraFilmPlayed, resetEraFilms } from './eraCinematic';
import { finishMomentFilm, momentFilm, resetMomentFilms } from './momentFilms';
import { acquireMeetingMusic } from './meetingMusic';
import { useGame } from '../store';

let host: HTMLDivElement, root: Root;

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.useFakeTimers();
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
  resetEraFilms();
  resetMomentFilms();
  useGame.setState(useGame.getInitialState(), true);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
  resetEraFilms();
  resetMomentFilms();
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

function Harness(props: UseFilmSettleOptions & { onAction?: () => void }) {
  const { phase, playing, settling, playingUrl, finish } = useFilmSettle(props);
  return (
    <div data-testid="harness" data-phase={phase} data-playing={playing ? 'true' : 'false'} data-settling={settling || undefined} data-url={playingUrl ?? ''}>
      <button data-testid="finish" onClick={finish}>Finish</button>
      <button data-testid="action" onClick={props.onAction}>Action</button>
    </div>
  );
}

describe('useFilmSettle', () => {
  it('transitions playing -> settling -> ready with single-truth DOM attribute and capture key guard', () => {
    const onFinish = vi.fn();
    act(() => root.render(<Harness url="intro.mp4" resetKey="k1" onFinish={onFinish} />));
    const el = () => host.querySelector<HTMLElement>('[data-testid="harness"]')!;
    expect(el().dataset.phase).toBe('playing');
    expect(el().dataset.url).toBe('intro.mp4');
    expect(el().hasAttribute('data-settling')).toBe(false);

    // Finish transitions to settling synchronously and invokes onFinish once.
    act(() => host.querySelector<HTMLButtonElement>('[data-testid="finish"]')!.click());
    act(() => host.querySelector<HTMLButtonElement>('[data-testid="finish"]')!.click());
    expect(onFinish).toHaveBeenCalledTimes(1);
    expect(el().dataset.phase).toBe('settling');
    expect(el().getAttribute('data-settling')).toBe('true');

    // Enter and Escape are swallowed during settling; pointer clicks remain active.
    const escDuring = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
    const enterDuring = new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true });
    act(() => {
      window.dispatchEvent(escDuring);
      window.dispatchEvent(enterDuring);
    });
    expect(escDuring.defaultPrevented).toBe(true);
    expect(enterDuring.defaultPrevented).toBe(true);

    // A modal dialog open over the card still owns Escape/Enter.
    const dialog = document.body.appendChild(document.createElement('dialog'));
    dialog.setAttribute('open', '');
    const escInDialog = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
    act(() => { window.dispatchEvent(escInDialog); });
    expect(escInDialog.defaultPrevented).toBe(false);
    dialog.remove();

    // Still settling at FILM_SETTLE_MS - 1; ready at FILM_SETTLE_MS.
    act(() => vi.advanceTimersByTime(FILM_SETTLE_MS - 1));
    expect(el().dataset.phase).toBe('settling');
    expect(el().getAttribute('data-settling')).toBe('true');

    act(() => vi.advanceTimersByTime(1));
    expect(el().dataset.phase).toBe('ready');
    expect(el().hasAttribute('data-settling')).toBe(false);

    const escAfter = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
    act(() => { window.dispatchEvent(escAfter); });
    expect(escAfter.defaultPrevented).toBe(false);
  });

  it('never restarts a film when url toggles from null to non-null for the same resetKey, but re-evaluates on active/resetKey changes', () => {
    act(() => root.render(<Harness url={null} resetKey="same" />));
    const el = () => host.querySelector<HTMLElement>('[data-testid="harness"]')!;
    expect(el().dataset.phase).toBe('ready');

    // Enabling animations later does not pop a film over the same card.
    act(() => root.render(<Harness url="later.mp4" resetKey="same" />));
    expect(el().dataset.phase).toBe('ready');

    // Changing resetKey evaluates eligibility freshly.
    act(() => root.render(<Harness url="next.mp4" resetKey="new-key" />));
    expect(el().dataset.phase).toBe('playing');
    expect(el().dataset.url).toBe('next.mp4');

    // Turning url null mid-playback cleanly exits playing -> ready.
    act(() => root.render(<Harness url={null} resetKey="new-key" />));
    expect(el().dataset.phase).toBe('ready');
  });

  it('starts playing when active transitions false -> true', () => {
    act(() => root.render(<Harness active={false} url="opening.mp4" resetKey="c1:0" />));
    const el = () => host.querySelector<HTMLElement>('[data-testid="harness"]')!;
    expect(el().dataset.phase).toBe('ready');

    act(() => root.render(<Harness active={true} url="opening.mp4" resetKey="c1:0" />));
    expect(el().dataset.phase).toBe('playing');
  });
});

describe('campaign-scoped film caches', () => {
  it('eraCinematic played state does not leak across campaigns', () => {
    expect(eraFilmPlayed(1, 'campaign-a')).toBe(false);
    markEraFilmPlayed(1, 'campaign-a');
    expect(eraFilmPlayed(1, 'campaign-a')).toBe(true);
    expect(eraFilmPlayed(1, 'campaign-b')).toBe(false);
  });

  it('momentFilms played state does not leak across campaigns', () => {
    expect(momentFilm('opening', 'campaign-a')).not.toBeNull();
    finishMomentFilm('opening', 'campaign-a');
    expect(momentFilm('opening', 'campaign-a')).toBeNull();
    expect(momentFilm('opening', 'campaign-b')).not.toBeNull();

    // Unscoped finishMomentFilm suppresses globally until resetMomentFilms().
    finishMomentFilm('victory');
    expect(momentFilm('victory')).toBeNull();
    expect(momentFilm('victory', 'campaign-b')).toBeNull();
    resetMomentFilms();
    expect(momentFilm('victory', 'campaign-b')).not.toBeNull();
  });
});

describe('meetingMusic ownership stack', () => {
  it('releasing an earlier owner never clobbers a newer active owner, and restores previous owner on pop', () => {
    const releaseRome = acquireMeetingMusic('Rome');
    expect(useGame.getState().meetingPeople).toBe('Rome');

    const releaseAthens = acquireMeetingMusic('Athens');
    expect(useGame.getState().meetingPeople).toBe('Athens');

    // Unmounting Rome while Athens is still mounted leaves Athens intact.
    releaseRome();
    expect(useGame.getState().meetingPeople).toBe('Athens');

    // Adding Egypt on top then releasing Egypt restores Athens.
    const releaseEgypt = acquireMeetingMusic('Egypt');
    expect(useGame.getState().meetingPeople).toBe('Egypt');
    releaseEgypt();
    expect(useGame.getState().meetingPeople).toBe('Athens');

    // Releasing the final owner clears meetingPeople.
    releaseAthens();
    expect(useGame.getState().meetingPeople).toBeNull();
  });
});
