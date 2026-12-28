// @vitest-environment happy-dom
import { finishMomentFilm, resetMomentFilms } from './momentFilms';
import { act, StrictMode } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { FACTION_GOAL, FACTION_INFO, FACTIONS } from '../data';
import { FACTION_SHEETS } from '../factionSheets';
import { introEnabled, useGame } from '../store';
import { FixtureClient } from '../test/fixtureEngine';
import type { PlayerView } from '../types';
import { PeopleIntro } from './PeopleIntro';
import { useCombatFx } from '../feel';

let view: PlayerView;
beforeAll(async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  view = client.view(0);
});

let root: Root, host: HTMLDivElement;
beforeEach(() => {
  finishMomentFilm('opening');
  useCombatFx.getState().update({ enabled: true });
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  document.body.innerHTML = '';
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); useGame.setState({ views: null, introSeats: [] }); localStorage.clear(); vi.restoreAllMocks(); vi.unstubAllGlobals(); });

const as = (faction: (typeof FACTIONS)[number], turn = 1): PlayerView => ({ ...view, turn, players: view.players.map((p) => (p.id === view.me ? { ...p, faction } : p)) });
const show = (v: PlayerView, intro = true) => act(() => { useGame.setState({ views: [v], seat: 0, introSeats: intro ? [0] : [] }); root.render(<PeopleIntro />); });
const plate = () => document.querySelector<HTMLElement>('[data-testid="people-intro"]');

describe('the people introduction', () => {
  it('names the people, their motto, and the strengths, prices and goal of their faction sheet', () => {
    for (const faction of FACTIONS) {
      show(as(faction));
      const el = plate()!;
      expect(el, faction).not.toBeNull();
      expect(el.dataset.people).toBe(faction);
      expect(el.querySelector('h2')!.textContent).toBe(FACTION_INFO[faction].name);
      expect(el.textContent).toContain(FACTION_INFO[faction].motto);
      const rows = FACTION_SHEETS[faction].pairs.filter((p) => !p.onCard);
      expect(el.querySelectorAll('[data-testid="people-intro-strengths"] .mr').length).toBe(rows.filter((p) => p.strength && p.strengthIcon).length);
      expect(el.querySelectorAll('[data-testid="people-intro-prices"] .mr').length).toBe(rows.filter((p) => p.price && p.priceIcon).length);
      expect(el.querySelector('[data-testid="people-intro-goal"] b')!.textContent).toBe(FACTION_GOAL[faction].name);
      expect(el.querySelectorAll('[data-primary-action]').length, 'one primary').toBe(1);
    }
  });

  it('shows only for a game that has just begun', () => {
    show(as('Rome'), false);
    expect(plate()).toBeNull();
    show(as('Rome', 2));
    expect(plate()).toBeNull();
  });

  it('closes on Begin, Return or Esc, and keeps those keys from the game underneath', () => {
    for (const close of ['click', 'Enter', 'Escape'] as const) {
      show(as('Sparta'));
      const under = vi.fn();
      window.addEventListener('keydown', under);
      act(() => {
        if (close === 'click') plate()!.querySelector<HTMLButtonElement>('[data-primary-action]')!.click();
        else window.dispatchEvent(new KeyboardEvent('keydown', { key: close, bubbles: true, cancelable: true }));
      });
      window.removeEventListener('keydown', under);
      expect(plate(), close).toBeNull();
      expect(useGame.getState().introSeats).toEqual([]);
      expect(under, `${close} stays with the plate`).not.toHaveBeenCalled();
    }
  });

  it('leaves Esc and Return to a dialog opened over it (How to Play)', () => {
    show(as('Sparta'));
    const dialog = document.body.appendChild(document.createElement('dialog'));
    dialog.setAttribute('open', '');
    act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })); });
    expect(plate()).not.toBeNull();
    dialog.remove();
  });

  it('can be turned off for automated play-throughs', () => {
    expect(introEnabled()).toBe(true);
    localStorage.setItem('legatum.intro.v1', 'off');
    expect(introEnabled()).toBe(false);
  });
});


it('plays founding before the introduction and protects the card from a second skip key', () => {
  resetMomentFilms();
  vi.useFakeTimers();
  try {
    vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
    show(as('Rome'));
    expect(host.querySelector('[data-testid="opening-cinematic"]')).not.toBeNull();
    expect(plate()).toBeNull();
    const press = () => act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })); });
    press();
    expect(plate()).not.toBeNull();
    expect(plate()?.getAttribute('data-settling')).toBe('true');
    press();
    expect(plate()).not.toBeNull();
    act(() => { vi.advanceTimersByTime(600); });
    expect(plate()?.hasAttribute('data-settling')).toBe(false);
    press();
    expect(plate()).toBeNull();
  } finally {
    vi.useRealTimers();
  }
});

it('bypasses the opening film with Map animations off', () => {
  resetMomentFilms();
  useCombatFx.getState().update({ enabled: false });
  show(as('Rome'));
  expect(plate()).not.toBeNull();
  expect(host.querySelector('video')).toBeNull();
});

it('honours reduced motion and keeps the introduction available', () => {
  resetMomentFilms();
  vi.spyOn(window, 'matchMedia').mockReturnValue({ matches: true, addEventListener: vi.fn(), removeEventListener: vi.fn() } as unknown as MediaQueryList);
  show(as('Rome'));
  expect(host.querySelector('video')).toBeNull();
  expect(plate()).not.toBeNull();
  expect(document.activeElement).toBe(plate()!.querySelector('[data-primary-action]'));
});

it('does not replay the completed opening after remount', () => {
  resetMomentFilms();
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
  show(as('Rome'));
  act(() => host.querySelector('video')!.dispatchEvent(new Event('ended')));
  expect(plate()).not.toBeNull();
  expect(document.activeElement).toBe(plate()!.querySelector('[data-primary-action]'));
  act(() => root.unmount()); root = createRoot(host);
  show(as('Rome'));
  expect(host.querySelector('video')).toBeNull();
  expect(plate()).not.toBeNull();
});


it('preserves a new game opening through StrictMode effect replay', async () => {
  resetMomentFilms();
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
  vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {});
  await act(async () => {
    useGame.setState({ views: [as('Rome')], seat: 0, introSeats: [0] });
    root.render(<StrictMode><PeopleIntro /></StrictMode>);
  });
  expect(useGame.getState().introSeats).toEqual([0]);
  expect(host.querySelector('[data-testid="opening-cinematic"]')).not.toBeNull();
  act(() => host.querySelector('video')!.dispatchEvent(new Event('ended')));
  expect(plate()).not.toBeNull();
  expect(document.activeElement).toBe(plate()!.querySelector('[data-primary-action]'));
});
