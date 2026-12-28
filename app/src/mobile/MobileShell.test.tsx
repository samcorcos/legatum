// @vitest-environment happy-dom
import { act } from 'react';
import { cleanup, fireEvent, render } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useGame } from '../store';
import { FixtureClient } from '../test/fixtureEngine';
import type { AircraftView, CityView, PlayerView, UnitView } from '../types';
import MobileShell, { resolveMobileSurface, type MobileSurfaceInput } from './MobileShell';

let storyHolds = false;
vi.mock('./shared', async (orig) => {
  const actual = await orig<typeof import('./shared')>();
  return {
    ...actual,
    useActivePlayClock: () => {},
    useCelebration: () => ({ active: null, holding: storyHolds, reduced: false, dismiss: () => {}, interrupt: () => {} }),
    useStoryHolds: () => storyHolds,
    useStoryWaits: () => false,
    useLoadFromFile: () => ({ pick: () => {}, question: null }),
  };
});

const baseInput = (overrides: Partial<MobileSurfaceInput> = {}): MobileSurfaceInput => ({
  sheet: { kind: 'none' },
  racing: false,
  listOpen: false,
  waiting: false,
  watching: false,
  aiming: false,
  unit: undefined,
  promotingUnit: false,
  aim: null,
  plane: undefined,
  promotingPlane: false,
  ownCity: undefined,
  city: undefined,
  ...overrides,
});

const mockUnit = (id: number) => ({ id, kind: 'Spearman' }) as unknown as UnitView;
const mockPlane = (id: number) => ({ id, kind: 'Biplane' }) as unknown as AircraftView;
const mockCity = (id: number) => ({ id, name: 'Athens' }) as unknown as CityView;

describe('resolveMobileSurface', () => {
  it('yields Turn back to command (never an empty turn surface) while a celebration/story hold is active', () => {
    const held = resolveMobileSurface(baseInput({
      sheet: { kind: 'turn', focus: null },
      waiting: true,
    }));
    expect(held).toEqual({ kind: 'command' });

    const open = resolveMobileSurface(baseInput({
      sheet: { kind: 'turn', focus: 'players' },
      waiting: false,
    }));
    expect(open).toEqual({ kind: 'turn', focus: 'players' });
  });

  it('does not advertise Turn under RaceLayer while a celebration hold suppresses Turn', () => {
    const surface = resolveMobileSurface(baseInput({
      racing: true,
      sheet: { kind: 'turn', focus: null },
      waiting: true,
    }));
    expect(surface).toEqual({ kind: 'race', under: undefined });
  });

  it('falls back cleanly to command when a unit-card selection goes stale (unit disappeared)', () => {
    const stale = resolveMobileSurface(baseInput({
      sheet: { kind: 'unit-card', unitId: 42 },
      unit: undefined,
    }));
    expect(stale).toEqual({ kind: 'command' });
  });

  it('does not show a full unit card for a different unit or while aiming', () => {
    const u1 = mockUnit(1);
    const u2 = mockUnit(2);
    expect(resolveMobileSurface(baseInput({
      sheet: { kind: 'unit-card', unitId: 1 },
      unit: u1,
      aiming: false,
    }))).toEqual({ kind: 'card', unit: u1 });

    expect(resolveMobileSurface(baseInput({
      sheet: { kind: 'unit-card', unitId: 1 },
      unit: u2,
      aiming: false,
    }))).toEqual({ kind: 'tray', unit: u2 });

    expect(resolveMobileSurface(baseInput({
      sheet: { kind: 'unit-card', unitId: 1 },
      unit: u1,
      aiming: true,
    }))).toEqual({ kind: 'tray', unit: u1 });
  });

  it('resolves aircraft, own city, rival city, menu, and list surfaces with strict priority', () => {
    const plane = mockPlane(7);
    const city = mockCity(3);
    expect(resolveMobileSurface(baseInput({ plane, promotingPlane: true }))).toEqual({ kind: 'promote', unit: plane, air: true });
    expect(resolveMobileSurface(baseInput({ plane }))).toEqual({ kind: 'air', plane });
    expect(resolveMobileSurface(baseInput({ ownCity: city, city }))).toEqual({ kind: 'city', city });
    expect(resolveMobileSurface(baseInput({ city }))).toEqual({ kind: 'look', city });
    expect(resolveMobileSurface(baseInput({ sheet: { kind: 'menu' }, listOpen: true, city }))).toEqual({ kind: 'menu' });
    expect(resolveMobileSurface(baseInput({ listOpen: true, city }))).toEqual({ kind: 'list' });
  });
});

describe('MobileShell component transitions', () => {
  let view: PlayerView;

  beforeEach(async () => {
    storyHolds = false;
    vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {}, removeEventListener: () => {} }));
    vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} });
    const client = new FixtureClient();
    await client.newGame(await client.standardSetup('4545', 'Athens', 'India', 'Ada', 'Bo'));
    view = client.view(0);
    act(() => {
      useGame.setState(useGame.getInitialState(), true);
      useGame.setState({ screen: 'game', client, views: [view], seat: 0, humans: [view.me], orders: [[]], errors: [[]], ready: [false] });
    });
  });

  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
  });

  it('clears ThisTurnSheet when a celebration hold starts so it never stays stuck open after the hold ends', () => {
    const { rerender } = render(<MobileShell />);
    const shell = () => document.querySelector<HTMLElement>('.m-shell')!;
    expect(shell().dataset.bottom).toBe('command');

    // Open ThisTurnSheet via the turn medallion.
    fireEvent.click(document.querySelector<HTMLButtonElement>('.m-turn')!);
    expect(shell().dataset.bottom).toBe('turn');

    // Celebration hold starts -> bottom surface immediately yields back to command and clears Turn.
    storyHolds = true;
    rerender(<MobileShell />);
    expect(shell().dataset.bottom).toBe('command');

    // Celebration hold ends -> Turn must NOT pop back open stuck.
    storyHolds = false;
    rerender(<MobileShell />);
    expect(shell().dataset.bottom).toBe('command');
  });

  it('falls back cleanly to command when selection points to a stale unit id', () => {
    act(() => {
      useGame.setState({ selection: { kind: 'unit', id: 999_999 } });
    });
    render(<MobileShell />);
    expect(document.querySelector<HTMLElement>('.m-shell')!.dataset.bottom).toBe('command');
  });
});
