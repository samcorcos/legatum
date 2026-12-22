// @vitest-environment happy-dom
import { cleanup, fireEvent, render } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import type { PlayerView } from '../types';
import { TechTree } from './TechTree';

let view: PlayerView;
beforeEach(async () => {
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {}, removeEventListener: () => {} }));
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} });
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('4545', 'Athens', 'India', 'Ada', 'Bo'));
  view = client.view(0);
});
afterEach(() => { cleanup(); vi.unstubAllGlobals(); });

it('forecasts every unlock of a technology, and names the unit each one upgrades from', () => {
  const { container } = render(<TechTree view={view} faction="Athens" queue={[]} schedule={[]} goal={null} locked={false}
    onResearchNow={() => {}} onReplace={() => {}} onQueue={() => {}} onRemove={() => {}} onGoal={() => {}} />);
  fireEvent.click(container.querySelector('.tree-node[data-tech="StealthTechnology"]')!);
  const unlocks = [...container.querySelectorAll('.research-detail .research-unlock')].map((el) => el.textContent!);
  expect(unlocks).toHaveLength(2);
  const of = (name: string) => unlocks.find((text) => text.startsWith(name));
  expect(of('Stealth Fighter')).toContain('Jet Fighter upgrade');
  expect(of('Stealth Bomber')).toContain('Jet Bomber upgrade');
});
