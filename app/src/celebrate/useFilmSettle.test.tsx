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

  it('momentFilms played state does not leak across campaigns for opening, victory, or defeat', () => {
    for (const kind of ['opening', 'victory', 'defeat'] as const) {
      expect(momentFilm(kind, 'campaign-a')).not.toBeNull();
      finishMomentFilm(kind, 'campaign-a');
      expect(momentFilm(kind, 'campaign-a')).toBeNull();
      expect(momentFilm(kind, 'campaign-b')).not.toBeNull();
    }
  });

  it('GameOver and EndGamePlate suppress replay on same-game reopen and replay victory and defeat in a new campaign', async () => {
    vi.useRealTimers();
    const { FixtureClient } = await import('../test/fixtureEngine');
    const { coopVsAiSetup } = await import('../gameSetup');
    const { saveFile } = await import('../store');
    const { GameOver } = await import('../ui/GameOver');
    const { default: EndGamePlate } = await import('../mobile/moments/EndGamePlate');
    const { useCombatFx } = await import('../feel');
    vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
    vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {});
    HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement) { this.setAttribute('open', ''); };
    HTMLDialogElement.prototype.close = function close(this: HTMLDialogElement) { this.removeAttribute('open'); };
    useCombatFx.getState().update({ enabled: true });

    const client = new FixtureClient();
    await client.newGame(coopVsAiSetup('42', [{ name: 'Ada', faction: 'India' }]));
    const makeSave = (winner: number) => {
      Object.assign(client.debugState(), { finished: true, winner });
      return saveFile(client, [client.view(0)]);
    };

    for (const [kind, winner] of [['victory', 0], ['defeat', 1]] as const) {
      resetMomentFilms();
      const saveA = makeSave(winner);
      const saveB = makeSave(winner);

      // Desktop GameOver: plays in campaign A, does not replay on same-game reopen, replays in campaign B.
      await act(async () => { await useGame.getState().loadSave(saveA); });
      act(() => root.render(<GameOver />));
      expect(host.querySelector(`[data-testid="${kind}-cinematic"]`)).not.toBeNull();
      act(() => host.querySelector<HTMLButtonElement>('.et-skip')!.click());
      expect(host.querySelector(`[data-testid="${kind}-cinematic"]`)).toBeNull();

      act(() => useGame.setState({ outcomeDismissed: true }));
      act(() => useGame.setState({ outcomeDismissed: false }));
      expect(host.querySelector(`[data-testid="${kind}-cinematic"]`)).toBeNull();

      await act(async () => { await useGame.getState().loadSave(saveB); });
      expect(host.querySelector(`[data-testid="${kind}-cinematic"]`)).not.toBeNull();

      // Phone EndGamePlate: same-game reopen stays suppressed, new campaign replays.
      resetMomentFilms();
      await act(async () => { await useGame.getState().loadSave(saveA); });
      act(() => root.render(<EndGamePlate />));
      expect(host.querySelector(`[data-testid="${kind}-cinematic"]`)).not.toBeNull();
      act(() => host.querySelector<HTMLButtonElement>('.et-skip')!.click());
      expect(host.querySelector(`[data-testid="${kind}-cinematic"]`)).toBeNull();

      act(() => useGame.setState({ outcomeDismissed: true }));
      act(() => useGame.setState({ outcomeDismissed: false }));
      expect(host.querySelector(`[data-testid="${kind}-cinematic"]`)).toBeNull();

      await act(async () => { await useGame.getState().loadSave(saveB); });
      expect(host.querySelector(`[data-testid="${kind}-cinematic"]`)).not.toBeNull();
      act(() => root.render(null));
    }
  });

  it('scopes films by remote gameId: local -> remote g1 replays, rejoining g1 stays suppressed, switching to g2 replays (victory & defeat, desktop & phone)', async () => {
    vi.useRealTimers();
    const { FixtureClient } = await import('../test/fixtureEngine');
    const { FakeSocket } = await import('../test/fakeSocket');
    const { coopVsAiSetup } = await import('../gameSetup');
    const { saveFile } = await import('../store');
    const { GameOver } = await import('../ui/GameOver');
    const { default: EndGamePlate } = await import('../mobile/moments/EndGamePlate');
    const { useCombatFx } = await import('../feel');
    const { currentFilmScope } = await import('./filmScope');
    const { markRaidFilmSeen, raidFilmWanted } = await import('./raidFilmModel');
    vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
    vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {});
    HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement) { this.setAttribute('open', ''); };
    HTMLDialogElement.prototype.close = function close(this: HTMLDialogElement) { this.removeAttribute('open'); };
    useCombatFx.getState().update({ enabled: true });

    const sockets: InstanceType<typeof FakeSocket>[] = [];
    vi.stubGlobal('WebSocket', class {
      constructor(url: string) {
        const s = new FakeSocket(url);
        sockets.push(s);
        return s;
      }
    });

    const client = new FixtureClient();
    await client.newGame(coopVsAiSetup('42', [{ name: 'Ada', faction: 'India' }]));
    const makeSaveAndView = (winner: number) => {
      Object.assign(client.debugState(), { finished: true, winner });
      const view = client.view(0);
      return { save: saveFile(client, [view]), view };
    };

    try {
      for (const surface of ['desktop', 'phone'] as const) {
        for (const [kind, winner] of [['victory', 0], ['defeat', 1]] as const) {
          resetMomentFilms();
          resetEraFilms();
          localStorage.clear();
          const { save, view } = makeSaveAndView(winner);

          // 1. Local campaign plays and records opening/era/raid/end films under `local:<campaign>`.
          await act(async () => { await useGame.getState().loadSave(save); });
          const localScope = currentFilmScope();
          expect(localScope).toMatch(/^local:/);
          finishMomentFilm('opening');
          markEraFilmPlayed(1);
          markRaidFilmSeen(localScope, 0);
          act(() => root.render(surface === 'desktop' ? <GameOver /> : <EndGamePlate />));
          expect(host.querySelector(`[data-testid="${kind}-cinematic"]`)).not.toBeNull();
          act(() => host.querySelector<HTMLButtonElement>('.et-skip')!.click());
          expect(host.querySelector(`[data-testid="${kind}-cinematic"]`)).toBeNull();

          // 2. Join online game g1: film scope switches to `remote:g1`, so all film scopes start fresh.
          act(() => {
            useGame.getState().joinSeat(0, 'Ada');
            const s1 = sockets.at(-1)!;
            s1.open();
            s1.push({ type: 'welcome', seat: 0, game_id: 'g1', orders: [] });
            s1.push({ type: 'view', view });
          });
          expect(currentFilmScope()).toBe('remote:g1');
          expect(momentFilm('opening')).not.toBeNull();
          expect(eraFilmPlayed(1)).toBe(false);
          expect(raidFilmWanted(currentFilmScope(), 0)).toBe(true);
          expect(host.querySelector(`[data-testid="${kind}-cinematic"]`)).not.toBeNull();
          act(() => host.querySelector<HTMLButtonElement>('.et-skip')!.click());
          expect(host.querySelector(`[data-testid="${kind}-cinematic"]`)).toBeNull();
          finishMomentFilm('opening');
          markEraFilmPlayed(1);
          markRaidFilmSeen(currentFilmScope(), 0);

          // 3. Rejoin the same online game g1 on a fresh connection: films stay suppressed.
          act(() => {
            useGame.getState().leaveOnline();
            useGame.getState().joinSeat(0, 'Ada');
            const s2 = sockets.at(-1)!;
            s2.open();
            s2.push({ type: 'welcome', seat: 0, game_id: 'g1', orders: [] });
            s2.push({ type: 'view', view });
          });
          expect(currentFilmScope()).toBe('remote:g1');
          expect(momentFilm('opening')).toBeNull();
          expect(eraFilmPlayed(1)).toBe(true);
          expect(raidFilmWanted(currentFilmScope(), 0)).toBe(false);
          expect(host.querySelector(`[data-testid="${kind}-cinematic"]`)).toBeNull();

          // 4. Switch to a new online game g2 on the same socket: films replay fresh.
          act(() => {
            const s2 = sockets.at(-1)!;
            s2.push({ type: 'welcome', seat: 0, game_id: 'g2', orders: [] });
            s2.push({ type: 'view', view });
          });
          expect(currentFilmScope()).toBe('remote:g2');
          expect(momentFilm('opening')).not.toBeNull();
          expect(eraFilmPlayed(1)).toBe(false);
          expect(raidFilmWanted(currentFilmScope(), 0)).toBe(true);
          expect(host.querySelector(`[data-testid="${kind}-cinematic"]`)).not.toBeNull();

          act(() => { useGame.getState().leaveOnline(); root.render(null); });
        }
      }
    } finally {
      act(() => useGame.getState().leaveOnline());
      localStorage.clear();
    }
  });

  it('switching online games mid-playback before Skip mounts a fresh desktop video and ignores g1 ended/timeout for victory, defeat, and opening', async () => {
    vi.useRealTimers();
    const { FixtureClient } = await import('../test/fixtureEngine');
    const { FakeSocket } = await import('../test/fakeSocket');
    const { coopVsAiSetup } = await import('../gameSetup');
    const { GameOver } = await import('../ui/GameOver');
    const { PeopleIntro } = await import('./PeopleIntro');
    const { FILM_LOAD_TIMEOUT_MS } = await import('./Cinematic');
    const { useCombatFx } = await import('../feel');
    const { currentFilmScope } = await import('./filmScope');

    const play = vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
    vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {});
    HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement) { this.setAttribute('open', ''); };
    HTMLDialogElement.prototype.close = function close(this: HTMLDialogElement) { this.removeAttribute('open'); };
    useCombatFx.getState().update({ enabled: true });

    const sockets: InstanceType<typeof FakeSocket>[] = [];
    vi.stubGlobal('WebSocket', class {
      constructor(url: string) {
        const s = new FakeSocket(url);
        sockets.push(s);
        return s;
      }
    });

    const client = new FixtureClient();
    await client.newGame(coopVsAiSetup('42', [{ name: 'Ada', faction: 'India' }]));
    const openingView = client.view(0);
    Object.assign(client.debugState(), { finished: true, winner: 0 });
    const victoryView = client.view(0);
    Object.assign(client.debugState(), { finished: true, winner: 1 });
    const defeatView = client.view(0);

    vi.useFakeTimers();
    try {
      const cases = [
        { kind: 'victory' as const, testId: 'victory-cinematic', view: victoryView, render: () => <GameOver /> },
        { kind: 'defeat' as const, testId: 'defeat-cinematic', view: defeatView, render: () => <GameOver /> },
        { kind: 'opening' as const, testId: 'opening-cinematic', view: openingView, render: () => <PeopleIntro /> },
      ];

      for (const { kind, testId, view, render } of cases) {
        resetMomentFilms();
        play.mockClear();

        act(() => {
          useGame.getState().joinSeat(0, 'Ada');
          const s = sockets.at(-1)!;
          s.open();
          s.push({ type: 'welcome', seat: 0, game_id: 'g1', orders: [] });
          s.push({ type: 'view', view });
          root.render(render());
        });

        expect(currentFilmScope()).toBe('remote:g1');
        expect(host.querySelector(`[data-testid="${testId}"]`)).not.toBeNull();
        const video1 = host.querySelector('video')!;
        expect(video1).not.toBeNull();
        expect(play).toHaveBeenCalledTimes(1);

        // Leave g1's film playing near its load-timeout deadline, then switch directly to g2 without skipping g1.
        act(() => { vi.advanceTimersByTime(FILM_LOAD_TIMEOUT_MS - 1000); });
        expect(host.querySelector('video')).toBe(video1);

        act(() => {
          const s = sockets.at(-1)!;
          s.push({ type: 'welcome', seat: 0, game_id: 'g2', orders: [] });
          s.push({ type: 'view', view });
        });

        expect(currentFilmScope()).toBe('remote:g2');
        const video2 = host.querySelector('video')!;
        expect(video2).not.toBeNull();
        expect(video2).not.toBe(video1);
        expect(video1.isConnected).toBe(false);
        expect(play).toHaveBeenCalledTimes(2);

        // Neither g1's old video `ended` event nor g1's old load deadline can finish or mark g2 played.
        act(() => {
          video1.dispatchEvent(new Event('ended'));
          vi.advanceTimersByTime(2000);
        });
        expect(host.querySelector(`[data-testid="${testId}"]`)).not.toBeNull();
        expect(host.querySelector('video')).toBe(video2);
        expect(momentFilm(kind, 'remote:g2')).not.toBeNull();
        expect(momentFilm(kind, 'remote:g1')).not.toBeNull();

        // Only g2's own completion finishes the film and marks g2 played.
        act(() => { video2.dispatchEvent(new Event('ended')); });
        expect(host.querySelector(`[data-testid="${testId}"]`)).toBeNull();
        expect(momentFilm(kind, 'remote:g2')).toBeNull();
        expect(momentFilm(kind, 'remote:g1')).not.toBeNull();

        act(() => { useGame.getState().leaveOnline(); root.render(null); });
      }
    } finally {
      act(() => useGame.getState().leaveOnline());
    }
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
