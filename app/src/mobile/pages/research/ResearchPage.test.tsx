// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { setResearchQueue } from '../../../orders';
import { useGame } from '../../../store';
import { FixtureClient } from '../../../test/fixtureEngine';
import type { PlayerView, TechId } from '../../../types';
import { queueThrough } from '../../../ui/eraResearch';
import { ResearchPage } from './ResearchPage';

let view: PlayerView;
let queue: TechId[];
beforeEach(async () => {
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {}, removeEventListener: () => {} }));
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} });
  vi.stubGlobal('IntersectionObserver', class { observe() {} disconnect() {} });
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('4545', 'Athens', 'India', 'Ada', 'Bo'));
  view = client.view(0);
  queue = queueThrough(view.research, [], view.research.catalog.find((o) => o.era === 1)!.tech);
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ client, views: [view], seat: 0, humans: [view.me], orders: [setResearchQueue([], queue, view.research)], errors: [[]], ready: [false] });
});
afterEach(() => { cleanup(); vi.unstubAllGlobals(); });

/** The page's texts for a game that ends at `limit`: the Researching now line, the last queued card's line, and the
 *  facts of the first queued, last queued and one unqueued card, each opened in turn. */
function texts(limit: number) {
  act(() => { useGame.setState({ views: [{ ...view, turn_limit: limit }] }); });
  render(<ResearchPage />);
  const card = (tech: string) => document.querySelector(`.m-tc[data-tech="${tech}"]`)!;
  const facts = (tech: string) => {
    fireEvent.click(card(tech).querySelector('.m-tc-hd')!);
    return card(tech).querySelector('.m-tc-body .m-tc-facts:last-of-type')!.textContent!;
  };
  const free = view.research.catalog.find((o) => o.researchable && !queue.includes(o.tech))!.tech;
  return {
    now: document.querySelector('.m-rp-now-card small:last-child')!.textContent!,
    nowBold: document.querySelector('.m-rp-now-card small:last-child b')?.textContent ?? null,
    dock: document.querySelector('.m-rp-q b')!.textContent!,
    label: card(queue.at(-1)!).querySelector('.m-tc-hd')!.getAttribute('aria-label')!,
    first: facts(queue[0]), last: facts(queue.at(-1)!), free: facts(free),
  };
}

it('every date on the phone Research page says "done turn N" (#2133)', () => {
  const t = texts(1_000_000);
  expect(t.now).toMatch(/^\d+ turns? · done turn \d+$/);
  expect(t.dock).toMatch(/^\d+ queued · done turn \d+$/);
  expect(t.label).toMatch(/, done turn \d+\.$/);
  expect(t.first).toMatch(/· \d+ turns? · done turn \d+$/);
  expect(t.last).toMatch(/· done turn \d+$/);
  expect(t.free).toMatch(/· \d+ turns? · done turn \d+ if started now$/);
});

it('a date after the last turn says only "after the game ends", with no length and no turn beside it (#2133)', () => {
  const t = texts(view.turn);
  expect(t.now).toBe('After the game ends');
  expect(t.nowBold).toBe('After the game ends');
  expect(t.dock).toMatch(/^\d+ queued · after the game ends$/);
  expect(t.label).toMatch(/, after the game ends\.$/);
  for (const line of [t.first, t.last, t.free]) {
    expect(line).toMatch(/· after the game ends$/);
    expect(line).not.toMatch(/turns?\b/);
  }
});

it('with a goal and nothing queued, names the goal and fills Done instead of asking (#2777)', () => {
  const now = () => document.querySelector('.m-rp-now-card')!.textContent;
  const done = () => document.querySelector('[data-testid="research-done"]')!.classList.contains('pri');
  act(() => { useGame.setState({ orders: [[]] }); });
  render(<ResearchPage />);
  expect(now()).toContain('Tap a technology to choose');
  expect(done()).toBe(false);
  act(() => { useGame.setState({ orders: [[{ type: 'SetResearchGoal', tech: 'Gunpowder' }]] }); });
  expect(now()).toMatch(/^Heading forGunpowderStarts when the turn ends/);
  expect(done()).toBe(true);
});

it('Clear goal drops the goal and asks for a technology again; a spectator has no button (#2807)', () => {
  const button = () => document.querySelector<HTMLButtonElement>('[data-testid="clear-goal"]');
  // A goal saved on an earlier turn, so clearing it needs an order.
  act(() => { useGame.setState({ orders: [[]], views: [{ ...view, research: { ...view.research, queue: [], current: null, goal: 'Gunpowder' } }] }); });
  render(<ResearchPage />);
  fireEvent.click(button()!);
  expect(useGame.getState().orders[0]).toEqual([{ type: 'SetResearchGoal', tech: null }]);
  expect(button()).toBeNull();
  expect(document.querySelector('.m-rp-now-card')!.textContent).toContain('Tap a technology to choose');
  expect(document.activeElement).toBe(document.querySelector('[data-testid="research-page"]'));
  cleanup();
  act(() => { useGame.setState({ orders: [[]], views: [{ ...view, finished: true, research: { ...view.research, queue: [], current: null, goal: 'Gunpowder' } }] }); });
  render(<ResearchPage />);
  expect(document.querySelector('.m-rp-now-card')!.textContent).toContain('Gunpowder');
  expect(button()).toBeNull();
  // With nothing researched, someone who can only look is not told to choose.
  act(() => { useGame.setState({ views: [{ ...view, finished: true, research: { ...view.research, queue: [], current: null, goal: null } }] }); });
  expect(document.querySelector('.m-rp-now-card')!.textContent).toMatch(/NothingViewing only$/);
});

it('someone only watching is told whose research it is, and the page never says "your" (#2459)', () => {
  const page = () => document.querySelector('[data-testid="research-page"]')!;
  render(<ResearchPage />);
  expect(page().getAttribute('aria-label')).toBe('Research');
  const none = structuredClone(view);
  none.economy.science_per_turn.total = 0;
  act(() => { useGame.setState((s) => ({ orders: [[]], views: [none], observer: { ...s.observer, active: true, perspective: 'god' } })); });
  expect(page().getAttribute('aria-label')).toBe("Athens' research");
  expect(page().querySelector('h1')!.textContent).toBe("Athens' research");
  expect(page().querySelector('[aria-current="true"]')!.getAttribute('aria-label')).toMatch(/, current era$/);
  expect(page().textContent).toContain('No Science income.');
  // The page's own words; a technology's rule keeps its wording ("to your team").
  for (const part of ['.m-rp-nav', '.m-rp-now', '.m-rp-dock']) expect(page().querySelector(part)!.textContent).not.toMatch(/\byour?\b/i);
  // With every technology known, neither do the choices for half the Science.
  const all = structuredClone(none);
  all.research.known = all.research.catalog.map((o) => o.tech);
  act(() => { useGame.setState({ views: [all] }); });
  expect(page().querySelector('[aria-label="After the last technology"]')!.outerHTML).not.toMatch(/\byour?\b/i);
});

it('a seat number stays with its name when the title wraps (#2459)', () => {
  const twins = structuredClone(view);
  twins.players.forEach((p, i) => { p.faction = 'India'; p.name = `AI ${i + 1}`; });
  act(() => { useGame.setState((s) => ({ views: [twins], observer: { ...s.observer, active: true, perspective: 'god' } })); });
  render(<ResearchPage />);
  expect(document.querySelector('.m-rp h1')!.textContent).toBe("India · AI\u00a01's research");
});

it("with every technology known, only someone who can choose gets the choices, and Science has its separator (#2459)", () => {
  const all = structuredClone(view);
  all.research.known = all.research.catalog.map((o) => o.tech);
  all.economy.science_per_turn.total = 2468;
  const part = () => document.querySelector('[aria-label="After the last technology"]')!;
  act(() => { useGame.setState({ orders: [[]], views: [all] }); });
  render(<ResearchPage />);
  expect(document.querySelector('.m-rp-side b')!.textContent).toBe('2,468');
  expect(part().querySelectorAll('button')).toHaveLength(3);
  // Said once, in the dock that stays in view.
  expect(document.querySelector('.m-rp')!.textContent!.match(/Every technology is known/g)).toHaveLength(1);
  expect(part().textContent).toContain('You can change it every turn.');
  act(() => { useGame.setState({ views: [{ ...all, finished: true }] }); });
  expect(part().querySelector('button')).toBeNull();
  expect(part().querySelector('p')!.textContent).toBe('Half your Science becomes 1,234 Gold a turn.');
  act(() => { useGame.setState((s) => ({ views: [all], observer: { ...s.observer, active: true, perspective: 'god' } })); });
  expect(part().querySelector('button')).toBeNull();
  expect(part().querySelector('p')!.textContent).toBe('Half the Science becomes 1,234 Gold a turn.');
});
