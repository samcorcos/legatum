// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import type { Faction, FactionGoalView, PlayerView } from '../types';
import { HoardReadout } from './FactionGoalProgress';

let host: HTMLElement, root: Root, base: PlayerView;
beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  base = client.view(0);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); });

it('shows the Swiss Gold toward the Reserve in the top bar, and nothing for another people', () => {
  const show = (faction: Faction) => {
    const view: PlayerView = { ...base, players: base.players.map((p) => p.id === base.me ? { ...p, faction } : p),
      faction_goal: { value: 3500, target: 5000, label: '3,500 of 5,000 Gold', live: true, done: false } satisfies FactionGoalView };
    act(() => root.render(<HoardReadout view={view} />));
    return host.querySelector('.gold-hoard-readout')?.textContent ?? '';
  };
  expect(show('Switzerland')).toBe('Reserve 3,500 / 5,000');
  expect(show('India')).toBe('');
});
