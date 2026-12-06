// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { VpTrack } from './VpTrack';
import { useGame } from '../store';
import type { PlayerView } from '../types';

let host: HTMLElement;
let root: Root;
let base: PlayerView;

beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  useGame.setState(useGame.getInitialState(), true);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  base = client.view(0);
  useGame.setState({ client, views: [base], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
  vi.unstubAllGlobals();
});

it('shows self and met leaders as medallions and folds unmet 0-VP empires into a +N chip', () => {
  const metTeam = base.players.find((p) => p.team !== base.team && p.alive)!.team;
  const view: PlayerView = { ...base, diplomacy: { ...base.diplomacy, met: [metTeam] } };
  act(() => {
    useGame.setState({ views: [view] });
    root.render(<div className="game"><VpTrack showGoal /></div>);
  });

  expect(host.querySelector('[data-testid="leader-ribbon"]')).not.toBeNull();
  expect(host.querySelector('[data-testid="leader-ribbon-mine"]')).not.toBeNull();
  expect(host.querySelector(`[data-testid="leader-ribbon-team-${metTeam}"]`)).not.toBeNull();
  // Rivals table is collapsed by default.
  expect(host.querySelector('[data-testid="leader-ribbon-popover"]')).toBeNull();

  const unmetCount = base.standings.filter((s) => s.team !== base.team && s.team !== metTeam && s.vp === 0).length;
  const unmetChip = host.querySelector('[data-testid="leader-ribbon-unmet"]');
  if (unmetCount > 0) {
    expect(unmetChip?.textContent).toContain(`+${unmetCount}`);
  }
  // Turn-1 Age cards empty-state prose is hidden.
  expect(host.querySelector('[data-testid="era-hud"]')).toBeNull();
  // Slim Faction Goal chip renders collapsed.
  const goalChip = host.querySelector<HTMLDetailsElement>('[data-testid="faction-goal-chip"]');
  expect(goalChip).not.toBeNull();
  expect(goalChip?.open).toBe(false);
});

it('opens Diplomacy when clicking a met rival medallion', () => {
  const metTeam = base.players.find((p) => p.team !== base.team && p.alive)!.team;
  const view: PlayerView = { ...base, diplomacy: { ...base.diplomacy, met: [metTeam] } };
  act(() => {
    useGame.setState({ views: [view] });
    root.render(<div className="game"><VpTrack /></div>);
  });

  act(() => host.querySelector<HTMLButtonElement>(`[data-testid="leader-ribbon-team-${metTeam}"]`)!.click());
  expect(useGame.getState().diplomacyOpen).toBe(true);
  expect(useGame.getState().diplomacyTeam).toBe(metTeam);
});

it('expands the full RivalsTable popover on demand and closes it with Escape', () => {
  act(() => root.render(<div className="game"><VpTrack /></div>));
  expect(host.querySelector('[data-testid="leader-ribbon-popover"]')).toBeNull();

  // Click toggle button to open full Rivals table (Gold, Army, Cities, Science, VP).
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="leader-ribbon-toggle"]')!.click());
  const popover = host.querySelector('[data-testid="leader-ribbon-popover"]');
  expect(popover).not.toBeNull();
  expect(popover?.querySelector('.rivals')).not.toBeNull();

  // Escape closes the popover cleanly.
  act(() => window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' })));
  expect(host.querySelector('[data-testid="leader-ribbon-popover"]')).toBeNull();
});

it('opens the Score ledger modal directly from the ribbon Ledger button', () => {
  act(() => root.render(<div className="game"><VpTrack /></div>));
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="leader-ribbon-ledger"]')!.click());
  expect(useGame.getState().vpExpanded).toBe(true);
});
