// @vitest-environment happy-dom
import { act, createElement, type ReactNode } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { TechPanel } from './TechPanel';
import { useGame } from '../store';
import { FixtureClient } from '../test/fixtureEngine';
import type { PlayerView, TechId } from '../types';
import { effectiveResearchQueue } from '../orders';

let container: HTMLDivElement;
let root: Root;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} });
  document.body.innerHTML = '';
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
});
afterEach(() => { act(() => root.unmount()); vi.restoreAllMocks(); vi.unstubAllGlobals(); });
const render = (node: ReactNode) => act(() => root.render(node));
const click = (target: Element) => act(() => (target as HTMLElement).click());
async function game(): Promise<PlayerView> {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const views = [client.view(0), client.view(1)];
  views[0].research.queue = []; views[0].research.current = null;
  useGame.setState({ client, views, humans: [0, 1], orders: [[], []], errors: [[], []], ready: [false, false], techOpen: true });
  return views[0];
}
const node = (tech: string) => container.querySelector<HTMLElement>(`.tree-node[data-tech="${tech}"]`)!;
const button = (id: string) => container.querySelector<HTMLButtonElement>(`[data-testid="${id}"]`)!;
const orders = () => useGame.getState().orders[0];
const queue = () => effectiveResearchQueue(orders(), useGame.getState().views![0].research);
const select = (tech: TechId) => click(node(tech));

it('always opens one full-screen tree, even with an old era-view preference', async () => {
  localStorage.setItem('legatum.research-view.v1', 'era');
  const v = await game(); render(createElement(TechPanel));
  expect(container.querySelector('dialog.research-takeover')).not.toBeNull();
  expect(container.querySelector('.research-mode')).toBeNull();
  expect(container.querySelectorAll('.tree-node')).toHaveLength(v.research.catalog.length);
  expect(container.querySelector('.tree-inspector .benefit-ledger')).not.toBeNull();
});
it('browsing changes the explanation without changing orders; the action starts research', async () => {
  const v = await game(); render(createElement(TechPanel));
  const t = v.research.available[1].tech; select(t);
  expect(queue()).toEqual([]);
  expect(node(t).getAttribute('aria-pressed')).toBe('true');
  click(button('research-now'));
  expect(queue()).toEqual([t]);
  expect(node(t).dataset.state).toBe('researching');
  expect(node(t).querySelector('[data-testid="tree-order-badge"]')?.textContent).toBe('1');
  expect(node(t).querySelector('[role="progressbar"]')).not.toBeNull();
});
it('numbers the committed order, renumbers after removal, and can move a current-era choice first', async () => {
  const v = await game(); const [a,b,c] = v.research.available.map((t) => t.tech); render(createElement(TechPanel));
  select(a); click(button('research-now'));
  select(b); click(button('tree-queue'));
  select(c); click(button('tree-queue'));
  expect(queue()).toEqual([a,b,c]);
  expect(node(c).querySelector('[data-testid="tree-order-badge"]')?.textContent).toBe('3');
  click(button('research-now')); expect(queue()).toEqual([c,a,b]);
  select(a); click(container.querySelector('[aria-label^="Remove"]')!);
  expect(queue()).toEqual([c,b]);
  expect(node(b).querySelector('[data-testid="tree-order-badge"]')?.textContent).toBe('2');
});
it('keeps a future path separate until committed and removes dependent future steps with a prerequisite', async () => {
  const v = await game(); render(createElement(TechPanel));
  const future = v.research.catalog.find((t) => t.era === v.research.era + 1)!.tech;
  select(future);
  expect(button('tree-ask').textContent).toContain('not queued yet');
  expect(queue()).toEqual([]);
  expect(node(future).querySelector('[data-testid="tree-order-badge"]')).toBeNull();
  click(button('tree-ask-queue'));
  expect(queue().at(-1)).toBe(future);
  const first = queue()[0]; select(first); click(container.querySelector('[aria-label^="Remove"]')!);
  expect(queue()).not.toContain(future);
});
it.each(['god', 0] as const)('allows inspecting but no mutations when observing %s', async (perspective) => {
  const v = await game();
  act(() => useGame.setState({ observer: { ...useGame.getState().observer, active: true, perspective } }));
  render(createElement(TechPanel)); select(v.research.available[1].tech);
  expect(container.querySelector('.tree-action')?.textContent).toContain('Viewing only');
  expect(container.querySelector('[data-primary-action]')).toBeNull();
  expect(orders()).toEqual([]);
});
it('retains all three Science conversions and their forecasts after the final technology', async () => {
  const v = await game(); v.research.known = v.research.catalog.map((t) => t.tech);
  v.research.science_conversion = 'Gold';
  const own = { name: 'Test city', owner: v.me } as PlayerView['cities'][number]; v.cities.push(own);
  v.economy.science_per_turn = { total: 11, parts: [[own.name, 11]] };
  render(createElement(TechPanel));
  const options = [...container.querySelectorAll<HTMLButtonElement>('[data-conversion]')];
  expect(options).toHaveLength(3);
  expect(options[1].textContent).toContain('+5 Food per turn');
  click(options[2]); expect(orders()).toContainEqual({ type: 'SetScienceConversion', to: 'Production' });
  act(() => useGame.setState({ observer: { ...useGame.getState().observer, active: true } }));
  expect(options.every((b) => b.disabled)).toBe(true);
});
it('Escape closes the takeover and restores keyboard opener focus', async () => {
  await game(); const opener = document.body.appendChild(document.createElement('button')); opener.focus();
  render(createElement(TechPanel));
  act(() => container.querySelector('dialog')!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })));
  expect(useGame.getState().techOpen).toBe(false); expect(document.activeElement).toBe(opener);
});
