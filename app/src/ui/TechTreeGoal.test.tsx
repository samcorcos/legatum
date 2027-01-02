// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { TECHS } from '../data';
import type { PlayerView, TechId } from '../types';
import { TechTree } from './TechTree';
import { queueSchedule, queueThrough } from './eraResearch';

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

const tree = (goal: TechId) => render(<TechTree view={view} faction={view.players.find((p) => p.id === view.me)!.faction} queue={[]} schedule={[]}
  goal={goal} locked={false} onResearchNow={() => {}} onReplace={() => {}} onQueue={() => {}} onRemove={() => {}} onGoal={() => {}} />);

it('a goal past the last turn at today’s Science says so instead of naming a turn the game never reaches', () => {
  const far = view.research.catalog[view.research.catalog.length - 1].tech;
  view.turn_limit = 300;
  view.economy.science_per_turn.total = 2;
  tree(far);
  expect(screen.getByTestId('tree-goal').textContent).toContain('Arrives after the game ends.');
  cleanup();
  // A game with no configured limit still ends at the default turn (rules 62).
  view.turn_limit = null;
  tree(far);
  expect(screen.getByTestId('tree-goal').textContent).toContain('Arrives after the game ends.');
  cleanup();
  view.turn_limit = 1_000_000;
  tree(far);
  expect(screen.getByTestId('tree-goal').textContent).toMatch(/About turn \d+\.Clear goal$/);
  expect(screen.getByTestId('tree-status').textContent).toMatch(/^Heading for .+\. Click a technology to research it first\.$/);
});

it('someone who can only look is not told to click a technology', () => {
  render(<TechTree view={view} faction={view.players.find((p) => p.id === view.me)!.faction} queue={[]} schedule={[]}
    goal={null} locked onResearchNow={() => {}} onReplace={() => {}} onQueue={() => {}} onRemove={() => {}} onGoal={() => {}} />);
  expect(screen.getByTestId('tree-status').textContent).toBe('Nothing is being researched.');
  // "Viewing only" is said once, where the actions would be.
  expect(screen.getByTestId('tech-tree').textContent!.match(/Viewing only/g)).toHaveLength(1);
  expect(screen.getByTestId('tech-tree').textContent).not.toMatch(/click/i);
});

it('Clear goal hands the keyboard back to the selected technology (#2807)', () => {
  const onGoal = vi.fn();
  render(<TechTree view={view} faction={view.players.find((p) => p.id === view.me)!.faction} queue={[]} schedule={[]}
    goal={view.research.catalog.at(-1)!.tech} locked={false} onResearchNow={() => {}} onReplace={() => {}} onQueue={() => {}} onRemove={() => {}} onGoal={onGoal} />);
  const button = screen.getByRole('button', { name: 'Clear goal' });
  button.focus();
  fireEvent.click(button);
  expect(onGoal).toHaveBeenCalledWith(null);
  const selected = document.querySelector<HTMLElement>('.tree-inspector')!.dataset.tech;
  expect(document.activeElement).toBe(document.querySelector(`.tree-node[data-tech="${selected}"]`));
});

it('a queued technology that lands after the last turn says the game ends first, on the card, the detail line and the order list (#2133)', () => {
  const queue = queueThrough(view.research, [], view.research.catalog.find((o) => o.era === 1)!.tech);
  const show = (limit: number) => {
    view.turn_limit = limit;
    const schedule = queueSchedule(view.research, queue, view.economy.science_per_turn.total, view.turn);
    render(<TechTree view={view} faction={view.players.find((p) => p.id === view.me)!.faction} queue={queue} schedule={schedule}
      goal={null} locked={false} onResearchNow={() => {}} onReplace={() => {}} onQueue={() => {}} onRemove={() => {}} onGoal={() => {}} />);
    return { last: schedule.at(-1)!.arrivalTurn!, card: document.querySelector(`.tree-node[data-tech="${queue.at(-1)}"] .tn-meta`)!.textContent,
      head: document.querySelector('.tree-detail-head p')!.textContent!, plan: [...document.querySelectorAll('.tree-queue li small')].map((el) => el.textContent) };
  };
  const roomy = show(1_000_000);
  expect(roomy.card).toBe(`Done turn ${roomy.last}`);
  expect(roomy.plan.at(-1)).toBe(`Done turn ${roomy.last}`);
  cleanup();
  // The game now ends before the first technology in the queue lands.
  const short = show(view.turn);
  expect(short.card).toBe('After the game ends');
  expect(short.head).toContain('after the game ends');
  expect(short.head).not.toMatch(/done.turn/);
  // No length beside a date the game never reaches.
  expect(short.head).toMatch(/^\d+ Science · after.the.game.ends$/);
  expect(short.plan).toEqual(queue.map(() => 'After the game ends'));
});

it('each era header shows a pip per technology, filled for the known ones, with the count as its name', () => {
  tree(view.research.catalog[0].tech);
  const ancient = document.querySelector('.tree-era[data-era="0"] .tree-era-head')!;
  const pips = ancient.querySelector('.vh-pips')!;
  const ancientTechs = view.research.catalog.filter((o) => o.era === 0 && TECHS.includes(o.tech)).map((o) => o.tech);
  const known = ancientTechs.filter((t) => view.research.known.includes(t)).length;
  expect(pips.querySelectorAll('i')).toHaveLength(ancientTechs.length);
  expect(pips.querySelectorAll('i.on')).toHaveLength(known);
  expect(pips.getAttribute('aria-label')).toBe(`${known} of ${ancientTechs.length} Ancient technologies known`);
  // The count is no longer printed as "x/y known" text.
  expect(ancient.textContent).not.toMatch(/\d+\/\d+ known/);
});

