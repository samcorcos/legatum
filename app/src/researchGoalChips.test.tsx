// @vitest-environment happy-dom
// With nothing queued, a research goal fills the queue when the turn ends (core `follow_research_goal`), so nothing on
// screen may ask for a technology (issue 2777).
import { act, type ReactElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { Strip } from './desktop/Strip';
import { useGame } from './store';
import { FixtureClient } from './test/fixtureEngine';
import { pendingDecisions } from './turnFlow';
import type { Order, PlayerView } from './types';
import { TopBar } from './ui/TopBar';

let host: HTMLElement, root: Root, view: PlayerView;
const goal: Order = { type: 'SetResearchGoal', tech: 'Gunpowder' };

beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  useGame.setState(useGame.getInitialState(), true);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('700040', 'India', 'Byzantium', 'Ada', 'Bo'));
  view = client.view(0);
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0 });
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); });

const bars: [string, () => ReactElement, string][] = [
  ['the top bar', () => <TopBar />, '.research-chip'],
  ['the desktop strip', () => <Strip view={view} menu={null} onOpenRace={() => {}} />, '.d-research'],
];
it.each(bars)('%s names the goal and asks for nothing; with no goal it asks', (_, bar, chip) => {
  act(() => root.render(bar()));
  const text = () => { const el = host.querySelector(chip)!; return `${el.getAttribute('aria-label') ?? ''} ${el.textContent}`; };
  const asks = () => !!host.querySelector(`${chip}.needs`);
  expect(text()).toMatch(/choose a technology/i);
  expect(asks()).toBe(true);
  act(() => useGame.setState({ orders: [[goal]] }));
  expect(text()).toMatch(/heading for Gunpowder/i);
  expect(asks()).toBe(false);
});

it.each(bars)('%s forecasts no research the core refused', (_, bar, chip) => {
  const done = structuredClone(view); done.turn = 210;
  done.research = { ...done.research, known: done.research.catalog.map((t) => t.tech), queue: [], current: null, goal: null,
    again: { percent: 10, cost: 1510, microchips: 10, under_way: false, gain: 24, turns: 3 } };
  done.economy.science_per_turn = { total: 500, parts: [['Bern', 500]] };
  useGame.setState({ views: [done], orders: [[{ type: 'SetResearch', tech: 'RecursiveAi' }]] });
  const shown = bar(), node = shown.type === Strip ? <Strip view={done} menu={null} onOpenRace={() => {}} /> : shown;
  act(() => root.render(node));
  const text = () => host.querySelector(chip)!.textContent;
  expect(text()).toContain('Recursive AI');
  act(() => useGame.setState({ errors: [[{ index: 0, message: 'Needs 10 Microchips: you have 0. +2 a turn, ready in 5 turns.' }]] }));
  expect(text()).toContain('Every technology is known');
  expect(text()).not.toMatch(/Recursive AI|\d+ turn/);
});

it.each<[string, Order[], boolean]>([
  ['no goal', [], true],
  ['a goal', [goal], false],
  ['a goal, then the queue cleared', [goal, { type: 'SetResearchQueue', techs: [] }], false],
  ['a goal set and cleared', [{ type: 'SetResearchGoal', tech: null }], true],
])('%s: the turn asks for research only when the core would research nothing', (_, orders, asked) => {
  expect(pendingDecisions(view, orders).some((d) => d.kind === 'research')).toBe(asked);
  const client = useGame.getState().client!;
  client.endTurn({ 0: orders });
  expect(client.view(0).research.current === null).toBe(asked);
});
