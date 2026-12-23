// @vitest-environment happy-dom
// With nothing queued, a research goal fills the queue when the turn ends (core `follow_research_goal`), so nothing on
// screen may ask for a technology (issue 2777).
import { act, type ReactElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { Strip } from './desktop/Strip';
import { Hud } from './mobile/shell/Hud';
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
  ['the phone', () => <Hud menu={null} />, '.m-research'],
];
it.each(bars)('%s names the goal and asks for nothing; with no goal it asks', (_, bar, chip) => {
  act(() => root.render(bar()));
  const text = () => { const el = host.querySelector(chip)!; return `${el.getAttribute('aria-label') ?? ''} ${el.textContent}`; };
  const asks = () => !!host.querySelector(`${chip}.needs, ${chip} .m-badge.alert`);
  expect(text()).toMatch(/choose a technology/i);
  expect(asks()).toBe(true);
  act(() => useGame.setState({ orders: [[goal]] }));
  expect(text()).toMatch(/heading for Gunpowder/i);
  expect(asks()).toBe(false);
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
