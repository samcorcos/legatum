// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { RaidFilm, markRaidFilmSeen, raidFilmWanted } from './RaidFilm';
import { filmUrl } from './filmManifest';
import type { Moment } from './moments';

const moment = { id: '9:0:raid', eventIndex: 0, owner: 1, faction: 'Rome', partner: false, tier: 'major', at: null, title: 'Barbarians raid your city',
  effect: '', lore: '', details: [], deltas: [], raid: true } as Moment;

afterEach(() => { cleanup(); localStorage.clear(); });

describe('the barbarian raid film', () => {
  it('has a pinned film', () => {
    expect(filmUrl('barbarian-raid')).toMatch(/^https:\/\/cinematics\.playlegatum\.com\/barbarian-raid\/[0-9a-f]{64}\.mp4$/);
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

  it('a film that fails to load goes straight to the card', () => {
    vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue(undefined);
    const dismiss = vi.fn();
    render(<RaidFilm moment={moment} campaign="game-d" dismiss={dismiss} />);
    fireEvent.error(screen.getByTestId('raid-film').querySelector('video')!);
    expect(dismiss).toHaveBeenCalledTimes(1);
  });
});
