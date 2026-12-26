// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { RaidFilm, markRaidFilmSeen, raidFilmWanted } from './RaidFilm';
import * as filmManifest from './filmManifest';
import { CelebrationProvider, MomentLane } from './MomentLane';
import { FILM_SETTLE_MS } from './momentActions';
import PhoneMoment from '../mobile/moments/PhoneMoment';
import { handleGameKey } from '../screens/gameKeyHandler';
import { useGame } from '../store';
import type { Moment } from './moments';

const moment = { id: '9:0:raid', eventIndex: 0, owner: 1, faction: 'Rome', partner: false, tier: 'major', at: null, title: 'Barbarians raid your city',
  effect: '', lore: '', details: [], deltas: [], raid: true } as Moment;

afterEach(() => { cleanup(); localStorage.clear(); useGame.setState(useGame.getInitialState(), true); vi.useRealTimers(); vi.restoreAllMocks(); });

describe('the barbarian raid film', () => {
  it('has a pinned film', () => {
    expect(filmManifest.filmUrl('barbarian-raid')).toMatch(/^https:\/\/cinematics\.playlegatum\.com\/barbarian-raid\/[0-9a-f]{64}\.mp4$/);
  });

  it('is wanted once per game and seat', () => {
    expect(raidFilmWanted('game-a', 1)).toBe(true);
    markRaidFilmSeen('game-a', 1);
    expect(raidFilmWanted('game-a', 1)).toBe(false);
    expect(raidFilmWanted('game-a', 0)).toBe(true);
    expect(raidFilmWanted('game-b', 1)).toBe(true);
  });

  it('counts as seen when it starts, and Skip moves on to the city card', () => {
    vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue(undefined);
    vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {});
    const dismiss = vi.fn();
    render(<RaidFilm moment={moment} campaign="game-c" dismiss={dismiss} />);
    expect(raidFilmWanted('game-c', 1)).toBe(false);
    fireEvent.click(screen.getByRole('button', { name: /Skip/ }));
    expect(dismiss).toHaveBeenCalledTimes(1);
  });

  it('waits for a playback held on its sprite sheets, then for the battle on the playback clock', () => {
    vi.useFakeTimers();
    vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue(undefined);
    const plan = { total: 1000 } as never;
    useGame.setState({ anim: { start: performance.now() - 5000, duration: 0, paths: new Map(), plan, moments: null, hold: true } });
    render(<RaidFilm moment={moment} campaign="game-e" dismiss={() => {}} />);
    act(() => { vi.advanceTimersByTime(3000); });
    expect(screen.queryByTestId('raid-film')).toBeNull();
    act(() => { useGame.getState().releaseHeldAnim(plan, performance.now()); });
    act(() => { vi.advanceTimersByTime(990); });
    expect(screen.queryByTestId('raid-film')).toBeNull();
    act(() => { vi.advanceTimersByTime(20); });
    expect(screen.getByTestId('raid-film')).toBeTruthy();
  });

  it('a film that fails to load goes straight to the card', () => {
    vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue(undefined);
    const dismiss = vi.fn();
    render(<RaidFilm moment={moment} campaign="game-d" dismiss={dismiss} />);
    fireEvent.error(screen.getByTestId('raid-film').querySelector('video')!);
    expect(dismiss).toHaveBeenCalledTimes(1);
  });

  it('dismisses immediately instead of stalling when the raid film asset is missing', () => {
    vi.spyOn(filmManifest, 'filmUrl').mockReturnValue(null);
    const dismiss = vi.fn();
    render(<RaidFilm moment={moment} campaign="game-missing" dismiss={dismiss} />);
    expect(dismiss).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId('raid-film')).toBeNull();
  });

  it('consumes bubbling map Return during waiting-combat so gameKeyHandler cannot end the turn, leaves Escape for combat Skip, and guards the city card after Skip', () => {
    vi.useFakeTimers();
    vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue(undefined);
    vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {});
    const cityCard: Moment = {
      id: '9:0:city', eventIndex: 0, owner: 0, faction: 'Rome', partner: false, tier: 'major',
      at: { q: 1, r: 1 }, title: 'Roma', kicker: 'Looted by Barbarians', effect: 'Lost 20 Gold',
      lore: '', details: [], deltas: [], loss: true, emblem: 'captured',
    };
    const raidMoment: Moment = { ...moment, owner: 0 };
    const plan = { total: 1000 } as never;
    const view = {
      me: 0, team: 0, turn: 9, finished: false,
      research: { known: [], available: [], queue: [], active: 'Mining' },
      cities: [], units: [], tiles: [], diplomacy: { met: [], relations: [], proposals: [], calls: [], actions: [] },
      standings: [], players: [{ id: 0, faction: 'Rome', team: 0, alive: true, cities: 1, vp: 0, is_human: true }],
    } as never;
    const nextDecision = vi.fn();
    const toggleReady = vi.fn();
    useGame.setState({
      seat: 0,
      views: [view],
      orders: [[]],
      errors: [[]],
      ready: [false],
      nextDecision,
      toggleReady,
      report: { turn: 9, hash: 'r', lines: [[]], events: [[]], moments: [[raidMoment, cityCard]], alarms: [[]] } as never,
      anim: { start: performance.now(), duration: 0, rate: 1, paths: new Map(), plan, moments: null },
    });
    window.addEventListener('keydown', handleGameKey);
    try {
      render(<><div data-game-map tabIndex={-1} /><CelebrationProvider><MomentLane /></CelebrationProvider></>);
      const map = document.querySelector<HTMLElement>('[data-game-map]')!;
      map.focus();
      expect(screen.getByTestId('raid-film-waiting').getAttribute('data-raid-phase')).toBe('waiting-combat');

      // Bubbling Return / Shift+Return from the map must be consumed during waiting-combat so handleGameKey cannot end the turn.
      const mapEnter = new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true });
      const mapShiftEnter = new KeyboardEvent('keydown', { key: 'Enter', shiftKey: true, bubbles: true, cancelable: true });
      const mapEsc = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
      act(() => {
        map.dispatchEvent(mapEnter);
        map.dispatchEvent(mapShiftEnter);
        map.dispatchEvent(mapEsc);
      });
      expect(mapEnter.defaultPrevented).toBe(true);
      expect(mapShiftEnter.defaultPrevented).toBe(true);
      expect(nextDecision).not.toHaveBeenCalled();
      expect(toggleReady).not.toHaveBeenCalled();
      expect(useGame.getState().endTurnConfirmation).toBeNull();
      expect(useGame.getState().ready[0]).toBe(false);
      // Escape remains available to combat Skip and does not dismiss the waiting raid moment.
      expect(mapEsc.defaultPrevented).toBe(false);
      expect(screen.getByTestId('raid-film-waiting')).toBeTruthy();

      // Combat ends -> film begins playing.
      act(() => { vi.advanceTimersByTime(1050); });
      expect(screen.getByTestId('raid-film')).toBeTruthy();

      // First Escape skips the raid film and reveals the raided city card with post-film settle active.
      act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })); });
      expect(screen.queryByTestId('raid-film')).toBeNull();
      expect(screen.getByRole('heading', { name: 'Roma' })).toBeTruthy();
      expect(screen.getByTestId('moment-lane').getAttribute('data-settling')).toBe('true');

      // Rapid second Escape / Enter during settle window does not dismiss the raided city card.
      const secondEsc = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
      act(() => { window.dispatchEvent(secondEsc); });
      expect(secondEsc.defaultPrevented).toBe(true);
      expect(screen.getByRole('heading', { name: 'Roma' })).toBeTruthy();

      // Once FILM_SETTLE_MS elapses, Escape dismisses the city card normally.
      act(() => { vi.advanceTimersByTime(FILM_SETTLE_MS); });
      expect(screen.getByTestId('moment-lane').hasAttribute('data-settling')).toBe(false);
      act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })); });
      expect(screen.queryByRole('heading', { name: 'Roma' })).toBeNull();
    } finally {
      window.removeEventListener('keydown', handleGameKey);
    }
  });

  it('shares waiting-combat Return guard and post-film settle protection on the phone RaidPlate path', () => {
    vi.useFakeTimers();
    vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue(undefined);
    vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {});
    const cityCard: Moment = {
      id: '9:0:city-phone', eventIndex: 0, owner: 0, faction: 'Rome', partner: false, tier: 'major',
      at: { q: 1, r: 1 }, title: 'Roma', kicker: 'Looted by Barbarians', effect: 'Lost 20 Gold',
      lore: '', details: [], deltas: [], loss: true, emblem: 'captured',
    };
    const raidMoment: Moment = { ...moment, owner: 0 };
    const plan = { total: 1000 } as never;
    const view = {
      me: 0, team: 0, turn: 9, finished: false,
      research: { known: [], available: [], queue: [], active: 'Mining' },
      cities: [], units: [], tiles: [], diplomacy: { met: [], relations: [], proposals: [], calls: [], actions: [] },
      standings: [], players: [{ id: 0, faction: 'Rome', team: 0, alive: true, cities: 1, vp: 0, is_human: true }],
    } as never;
    const nextDecision = vi.fn();
    const toggleReady = vi.fn();
    useGame.setState({
      seat: 0,
      views: [view],
      orders: [[]],
      errors: [[]],
      ready: [false],
      nextDecision,
      toggleReady,
      report: { turn: 9, hash: 'r', lines: [[]], events: [[]], moments: [[raidMoment, cityCard]], alarms: [[]] } as never,
      anim: { start: performance.now(), duration: 0, rate: 1, paths: new Map(), plan, moments: null },
    });
    window.addEventListener('keydown', handleGameKey);
    try {
      render(<><div data-game-map tabIndex={-1} /><CelebrationProvider><MomentLane phone={{ draws: () => true, Plate: PhoneMoment }} /></CelebrationProvider></>);
      const map = document.querySelector<HTMLElement>('[data-game-map]')!;
      map.focus();
      expect(screen.getByTestId('raid-film-waiting').getAttribute('data-raid-phase')).toBe('waiting-combat');

      const mapEnter = new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true });
      const mapEsc = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
      act(() => {
        map.dispatchEvent(mapEnter);
        map.dispatchEvent(mapEsc);
      });
      expect(mapEnter.defaultPrevented).toBe(true);
      expect(nextDecision).not.toHaveBeenCalled();
      expect(toggleReady).not.toHaveBeenCalled();
      expect(useGame.getState().endTurnConfirmation).toBeNull();
      expect(mapEsc.defaultPrevented).toBe(false);
      expect(screen.getByTestId('raid-film-waiting')).toBeTruthy();

      act(() => { vi.advanceTimersByTime(1050); });
      expect(screen.getByTestId('raid-film')).toBeTruthy();

      // Skipping the phone raid film reveals the following city strip under post-film settle protection.
      act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })); });
      expect(screen.queryByTestId('raid-film')).toBeNull();
      expect(screen.getByTestId('moment-strip').textContent).toContain('Roma');
      expect(screen.getByTestId('moment-lane').getAttribute('data-settling')).toBe('true');

      const secondEsc = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
      const secondEnter = new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true });
      act(() => {
        window.dispatchEvent(secondEsc);
        window.dispatchEvent(secondEnter);
      });
      expect(secondEsc.defaultPrevented).toBe(true);
      expect(secondEnter.defaultPrevented).toBe(true);
      expect(screen.getByTestId('moment-strip').textContent).toContain('Roma');

      act(() => { vi.advanceTimersByTime(FILM_SETTLE_MS); });
      expect(screen.getByTestId('moment-lane').hasAttribute('data-settling')).toBe(false);
      act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })); });
      expect(screen.queryByTestId('moment-strip')).toBeNull();
    } finally {
      window.removeEventListener('keydown', handleGameKey);
    }
  });
});
