// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { CelebrationProvider, MomentLane } from './MomentLane';
import { MISSION_FILMS, markMissionFilmSeen, missionBegunMoments, resetMissionFilms } from './missionFilmModel';
import { currentFilmScope } from './filmScope';
import { filmUrl } from './filmManifest';
import { FILM_SETTLE_MS } from './momentActions';
import { celebrationFixture } from '../test/celebrationFixture';
import { useGame } from '../store';
import { cancelFeedback, useCombatFx } from '../feel';
import type { Event, MissionView, PlayerView } from '../types';

vi.mock('./filmManifest', () => ({ filmUrl: vi.fn(() => null) }));

let host: HTMLDivElement;
let root: Root;

type MissionBegunEvent = Extract<Event, { type: 'MissionBegun' }>;

function mongolViews(beforeMission?: Partial<MissionView>): { before: PlayerView; after: PlayerView; begun: MissionBegunEvent } {
  const base = useGame.getState().views![0];
  const players = base.players.map((p, i) => (i === 0 ? { ...p, faction: 'Mongols' as const } : p));
  const city = base.cities.find((c) => c.owner === base.me) ?? base.cities[0];
  const before: PlayerView = {
    ...base,
    turn: 65,
    players,
    missions: beforeMission
      ? [{ player: base.me, chapter: 2, route: 2, status: 'available', ...beforeMission }]
      : [{ player: base.me, chapter: 2, route: 2, status: 'available' }],
  };
  const after: PlayerView = {
    ...before,
    turn: 66,
    missions: [{ player: base.me, chapter: 2, route: 2, status: 'active', city: city.id, city_name: city.name }],
  };
  const begun: MissionBegunEvent = { type: 'MissionBegun', player: base.me, chapter: 2, route: 2, city: city.id, name: city.name };
  return { before, after, begun };
}

beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  localStorage.clear();
  resetMissionFilms();
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
  useGame.setState(useGame.getInitialState(), true);
  await celebrationFixture('notable', 1);
  useCombatFx.getState().update({ enabled: true });
  vi.mocked(filmUrl).mockReturnValue(null);
  vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {});
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
  cancelFeedback();
  resetMissionFilms();
  localStorage.clear();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const render = () => act(() => root.render(<CelebrationProvider><MomentLane /></CelebrationProvider>));
const press = (key: string) => act(() => window.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })));

describe('missionBegunMoments', () => {
  it('emits one mission film moment for a newly begun mission that has a manifest film', () => {
    vi.mocked(filmUrl).mockImplementation((id) => (id === 'missions/mongols-2-2' ? 'otrar.mp4' : null));
    const { before, after, begun } = mongolViews();
    const moments = missionBegunMoments([begun], before, after);
    expect(moments).toHaveLength(1);
    expect(moments[0]!.missionFilm).toMatchObject({
      id: 'missions/mongols-2-2',
      key: 'mongols-2-2',
      ...MISSION_FILMS['mongols-2-2'],
    });
  });

  it('plays nothing when moving an already-active mission, on reload, for an observer, a teammate, or a mission without a film', () => {
    vi.mocked(filmUrl).mockImplementation((id) => (id === 'missions/mongols-2-2' ? 'otrar.mp4' : null));
    const { before, after, begun } = mongolViews({ status: 'active', city: 0 });
    // Moving an already-active mission
    expect(missionBegunMoments([begun], before, after)).toEqual([]);
    // Reload / first view (before === null)
    expect(missionBegunMoments([begun], null, after)).toEqual([]);
    // Observer
    const fresh = mongolViews();
    expect(missionBegunMoments([fresh.begun], fresh.before, { ...fresh.after, observer: true })).toEqual([]);
    // Teammate or rival mission
    const teammate = fresh.after.players.find((p) => p.id !== fresh.after.me)!;
    expect(missionBegunMoments([{ ...fresh.begun, player: teammate.id }], fresh.before, fresh.after)).toEqual([]);
    // Mission without a film in MISSION_FILMS (e.g. route 1)
    expect(missionBegunMoments([{ ...fresh.begun, route: 1 }], fresh.before, fresh.after)).toEqual([]);
    // Undone or refused order produces no MissionBegun event
    expect(missionBegunMoments([], fresh.before, fresh.after)).toEqual([]);
    // Manifest has no film URL
    vi.mocked(filmUrl).mockReturnValue(null);
    expect(missionBegunMoments([fresh.begun], fresh.before, fresh.after)).toEqual([]);
  });
});

describe('MissionFilm playback in MomentLane', () => {
  function stageMissionFilm() {
    vi.mocked(filmUrl).mockImplementation((id) => (id === 'missions/mongols-2-2' ? 'otrar.mp4' : null));
    const { before, after, begun } = mongolViews();
    const moments = missionBegunMoments([begun], before, after);
    const report = useGame.getState().report!;
    useGame.setState({
      views: [after],
      report: { ...report, moments: [moments] },
    });
    return { before, after, begun, moments };
  }

  it('plays once, guards the Return that ended the turn, closes on Continue after settle, and does not replay after stop and re-begin', async () => {
    let now = 1000;
    vi.spyOn(performance, 'now').mockImplementation(() => now);
    const { moments } = stageMissionFilm();
    render();
    await act(async () => {});

    const video = host.querySelector('video');
    expect(video).not.toBeNull();
    expect(video!.getAttribute('src')).toBe('otrar.mp4');
    expect(host.querySelector('.et-cine-kicker')?.textContent).toBe('Otrar, 1218');
    expect(host.querySelector('.et-cine-title')?.textContent).toBe('The khan’s merchants were murdered');

    // Return pressed immediately (the Return that ended the turn, even before frame 1 decodes) must NOT close the film.
    now += 100;
    press('Enter');
    expect(host.querySelector('video')).not.toBeNull();

    // After the settle window, Return closes the film and returns straight to the map (no fallback still card).
    act(() => { video!.dispatchEvent(new Event('playing')); });
    now += FILM_SETTLE_MS + 50;
    press('Enter');
    expect(host.querySelector('video')).toBeNull();
    expect(host.querySelector('[data-testid="mission-film"]')).toBeNull();

    // Stopping and beginning the mission again in a later turn must not replay the film.
    const report = useGame.getState().report!;
    act(() => {
      useGame.setState({ report: { ...report, turn: report.turn + 1, moments: [moments] } });
    });
    await act(async () => {});
    expect(host.querySelector('video')).toBeNull();
  });

  it('returns straight to the map with no card on failed film load', async () => {
    stageMissionFilm();
    render();
    await act(async () => {});
    expect(host.querySelector('video')).not.toBeNull();
    act(() => { host.querySelector('video')!.dispatchEvent(new Event('error')); });
    expect(host.querySelector('video')).toBeNull();
    expect(host.querySelector('[role="dialog"]')).toBeNull();
  });

  it.each(['animations', 'reduced motion'])('returns straight to the map with no card when %s disables films', async (preference) => {
    if (preference === 'animations') useCombatFx.getState().update({ enabled: false });
    else vi.spyOn(window, 'matchMedia').mockReturnValue({ matches: true, addEventListener() {}, removeEventListener() {} } as unknown as MediaQueryList);
    stageMissionFilm();
    render();
    await act(async () => {});
    expect(host.querySelector('video')).toBeNull();
    expect(host.querySelector('[role="dialog"]')).toBeNull();
  });

  it('respects already-seen status persisted in localStorage across memory clears', async () => {
    const { after } = stageMissionFilm();
    markMissionFilmSeen(currentFilmScope(), after.me, 'mongols-2-2');
    // Clear the in-memory Set so this verifies localStorage persistence, not in-memory caching.
    resetMissionFilms();
    render();
    await act(async () => {});
    expect(host.querySelector('video')).toBeNull();
    expect(host.querySelector('[data-testid="mission-film"]')).toBeNull();
  });

  it('survives a same-turn view refresh without cutting off the film or dropping a queued card behind it', async () => {
    let now = 1000;
    vi.spyOn(performance, 'now').mockImplementation(() => now);
    const { after, moments } = stageMissionFilm();
    const followUp = {
      ...moments[0]!,
      id: 'follow-up-card',
      eventIndex: 99,
      missionFilm: undefined,
      title: 'Follow-up news',
      effect: 'Something else happened this turn.',
    };
    const report = useGame.getState().report!;
    useGame.setState({ report: { ...report, moments: [[...moments, followUp]] } });
    render();
    await act(async () => {});

    const video = host.querySelector('video');
    expect(video).not.toBeNull();

    // Same-turn view refresh (e.g. online teammate diplomacy) replaces `views` while keeping `report`:
    // the film must stay mounted and playing.
    act(() => { useGame.setState({ views: [{ ...after }] }); });
    await act(async () => {});
    expect(host.querySelector('video')).not.toBeNull();

    // Dismiss the film after the settle window; the queued card behind it must appear and survive another view refresh.
    act(() => { host.querySelector('video')!.dispatchEvent(new Event('playing')); });
    now += FILM_SETTLE_MS + 50;
    press('Enter');
    await act(async () => {});
    expect(host.querySelector('video')).toBeNull();
    expect(host.textContent).toContain('Follow-up news');

    act(() => { useGame.setState({ views: [{ ...after }] }); });
    await act(async () => {});
    expect(host.textContent).toContain('Follow-up news');
  });
});
