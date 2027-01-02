// @vitest-environment happy-dom
import { cleanup, fireEvent, render } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import type { PlayerView } from '../types';
import { TechTree } from './TechTree';

let view: PlayerView;
beforeEach(async () => {
  localStorage.setItem('legatum.tech-tree-details.v2', 'shown');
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

it('counts the older technologies still missing, one or many', () => {
  const catalog = view.research.catalog!.map((o) => (o.tech === 'StealthTechnology' ? { ...o, missing_foundations: o.missing_foundations!.slice(0, 1) } : o));
  const show = (v: PlayerView) => {
    const { container } = render(<TechTree view={v} faction="Athens" queue={[]} schedule={[]} goal={null} locked={false}
      onResearchNow={() => {}} onReplace={() => {}} onQueue={() => {}} onRemove={() => {}} onGoal={() => {}} />);
    fireEvent.click(container.querySelector('.tree-node[data-tech="StealthTechnology"]')!);
    return container.querySelector('details.tree-requirements summary')!.textContent;
  };
  expect(show(view)).toMatch(/^Complete \d+ older technologies$/);
  cleanup();
  expect(show({ ...view, research: { ...view.research, catalog } })).toBe('Complete 1 older technology');
});

it('resets hovered and hoverAppend state when TechTree closes so reopening shows no stale preview (#3256)', () => {
  const props = {
    view,
    faction: 'Athens' as const,
    queue: ['BronzeWorking' as const],
    schedule: [],
    goal: null,
    locked: false,
    onResearchNow: () => {},
    onReplace: () => {},
    onQueue: () => {},
    onRemove: () => {},
    onGoal: () => {},
  };
  const { container, rerender } = render(<TechTree {...props} open={true} />);
  const addBtn = container.querySelector<HTMLButtonElement>('[data-tech-add="Masonry"]')!;
  fireEvent.pointerEnter(addBtn, { pointerType: 'mouse' });
  expect(container.querySelector('[data-testid="tree-status"]')?.textContent).toContain('Click to add Masonry to queue');
  expect(container.querySelector('[data-testid="tree-preview-badge"]')).not.toBeNull();

  // Close without firing pointerLeave, then reopen: stale hover/append preview must be gone.
  rerender(<TechTree {...props} open={false} />);
  rerender(<TechTree {...props} open={true} />);
  expect(container.querySelector('[data-testid="tree-status"]')?.textContent).not.toContain('Click to add Masonry');
  expect(container.querySelector('[data-testid="tree-preview-badge"]')).toBeNull();
});
