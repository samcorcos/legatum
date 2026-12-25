// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { researchFixture } from '../test/researchFixture';
import { useGame } from '../store';
import { TopBar } from './TopBar';
import { SHOW_DELAY } from './Tip';
import { withV2, withWorldAges } from '../test/vpV2Fixture';
import { payAgeCard } from '../ageCards';
import { useAgePay } from './ageCard/payDialog';
import { decadencePercent } from '../data';

/** A real mouse hover (not touch): opens the hover tooltip after `SHOW_DELAY`, never pins it. */
const hoverIn = (el: Element) => act(() => {
  el.dispatchEvent(new PointerEvent('pointerover', { bubbles: true, pointerType: 'mouse', relatedTarget: document.body }));
});
const hoverOut = (el: Element) => act(() => {
  el.dispatchEvent(new PointerEvent('pointerout', { bubbles: true, pointerType: 'mouse', relatedTarget: document.body }));
});

let container: HTMLDivElement, root: Root;
beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div')); root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('700040', 'India', 'Byzantium', 'Ada', 'Bo'));
  const view = client.view(0);
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0 });
});
afterEach(() => { act(() => root.unmount()); container.remove(); vi.unstubAllGlobals(); });

it('asks for no technology once every one is known, and groups the Gold total (#2459)', () => {
  const view = structuredClone(useGame.getState().views![0]);
  view.research.known = view.research.catalog.map((t) => t.tech); view.research.queue = []; view.research.current = null;
  view.economy.gold = 12345;
  useGame.setState({ views: [view] });
  act(() => root.render(<TopBar />));
  const chip = container.querySelector('.research-chip')!;
  expect(chip.textContent).toContain('Every technology is known');
  expect(chip.classList.contains('needs')).toBe(false);
  expect(container.querySelector('[data-celebration-counter="gold"]')!.textContent).toContain('12,345');
});

it('shows Gold and Science totals', () => {
  act(() => root.render(<TopBar />));
  const stats = [...container.querySelectorAll('.tb-stats > .stat')].map((s) => s.className);
  expect(stats.some((c) => c.includes('gold-stat'))).toBe(true);
  expect(stats.some((c) => c.includes('science-stat'))).toBe(true);
  act(() => (container.querySelector('.gold-stat') as HTMLElement).click());
  expect(document.querySelector('[data-testid="desert-note"]')?.textContent).toContain('a unit deserts');
});

it.each([[1, '4000 BC'], [50, '1 BC'], [100, '1500 AD'], [250, '2026 AD'], [300, '2076 AD']])('shows the calendar year as the primary focus beside turn %i', (turn, year) => {
  const view = structuredClone(useGame.getState().views![0]);
  view.turn = turn;
  useGame.setState({ views: [view] });
  act(() => root.render(<TopBar />));
  const yearEl = container.querySelector('[data-testid="turn-year"]');
  const turnEl = container.querySelector('[data-testid="turn-number"]');
  expect(yearEl?.textContent).toBe(year);
  expect(turnEl?.textContent).toBe(String(turn));
  expect(yearEl?.tagName).toBe('B');
  expect(container.querySelector('.turn')?.textContent).toContain(`${year}·Turn${turn}`);
});

it.each([[81, false], [274, false], [275, true], [300, true]])('keeps the turn limit out of the bar at turn %i until the last 25 turns: %s', (turn, shown) => {
  const view = structuredClone(useGame.getState().views![0]);
  view.turn = turn; view.turn_limit = 300;
  useGame.setState({ views: [view] });
  act(() => root.render(<TopBar />));
  expect(container.querySelector('[data-testid="turn-of"]')?.textContent).toBe(shown ? 'of 300' : undefined);
});

it.each([[1, 'of 40'], [40, 'of 40'], [41, undefined]])('shows a short game\'s turn limit throughout: turn %i', (turn, text) => {
  const view = structuredClone(useGame.getState().views![0]);
  view.turn = turn; view.turn_limit = 40;
  useGame.setState({ views: [view] });
  act(() => root.render(<TopBar />));
  expect(container.querySelector('[data-testid="turn-of"]')?.textContent).toBe(text);
});

it('lists each Alliance\'s treaty upkeep in the Gold breakdown as a cost', () => {
  const view = structuredClone(useGame.getState().views![0]);
  view.economy.gold_per_turn = { total: 4, parts: [['Cities', 6], ['Unit upkeep', -1], ['Treaty upkeep: Alliance with Celts', -1]] };
  useGame.setState({ views: [view] });
  act(() => root.render(<TopBar />));
  act(() => (container.querySelector('.gold-stat') as HTMLElement).click());
  const row = [...document.querySelectorAll('.bd-row')].find((r) => r.textContent?.startsWith('Treaty upkeep: Alliance with Celts'))!;
  expect(row).toBeTruthy();
  const value = row.querySelector('span:last-child')!;
  expect(value.textContent).toBe('−1');
  expect(value.className).toBe('neg');
});

it.each(['Athens', 'Byzantium'] as const)("a %s Science hover breaks down Capital, cities, buildings and faction bonus", (faction) => {
  // Athens rename the Library to "Lyceum"; the hover's generic "Buildings" line
  // must still pick it up, since it classifies by the faction's own display name.
  const f = researchFixture(faction);
  const capital = f.cities.find((c) => c.owner === 0 && c.isCapital)!;
  capital.buildings = ['Library'];
  const client = new FixtureClient();
  client.load(JSON.stringify(f));
  const view = client.view(0);
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0, report: null });
  vi.useFakeTimers();
  try {
    act(() => root.render(<TopBar />));
    hoverIn(container.querySelector('.science-stat')!);
    act(() => { vi.advanceTimersByTime(SHOW_DELAY); });
    const summary = document.querySelector('.science-hover')!;
    expect(summary).toBeTruthy();
    const rows = [...summary.querySelectorAll('.science-hover-row')].map((r) => r.textContent ?? '');
    expect(rows.some((t) => t.startsWith('Capital +'))).toBe(true);
    expect(rows.some((t) => /^\d+ cit(y|ies) \+\d/.test(t))).toBe(true);
    expect(rows.some((t) => t.startsWith('Buildings +'))).toBe(true);
    expect(rows.some((t) => /^Total \+\d/.test(t))).toBe(true);
    // No salvage rows: every faction's Science comes from its cities.
    expect(rows.some((t) => t.includes('Salvage') || t.includes('Knowledge from'))).toBe(false);
  } finally {
    vi.useRealTimers();
  }
});

it('explains opted-in decadence below the Gold and Science breakdowns', () => {
  const view = withV2(structuredClone(useGame.getState().views![0]), { era: 2, lead: 60 });
  view.economy.gold_per_turn = { total: -3, parts: [['Rome', 18]] };
  view.economy.gold = 8;
  useGame.setState({ views: [view] });
  act(() => root.render(<TopBar />));
  act(() => (container.querySelector('.gold-stat') as HTMLElement).click());
  const cut = decadencePercent(60, { decadenceSlope: 45 });
  expect(document.querySelector('[data-testid="overreach-note"]')).toBeNull();
  const note = document.querySelector('[data-testid="decadence-note"]')!.textContent!;
  expect(note).toContain(`your Power is 60% above the average empire’s, so your Production, Gold and Science are cut by ${cut}% and your cities grow ${cut}% slower`);
  expect(note).toContain('The rate is in proportion to your lead: the further ahead you are, the more your people grow complacent.');
  expect(note).toContain('Food itself is never cut, so no city starves');
  expect(document.querySelector('[data-testid="desert-note"]')!.textContent).toContain('a unit deserts');
});

it('names opted-in decadence in the Gold summary', () => {
  const view = withV2(structuredClone(useGame.getState().views![0]), { era: 2, lead: 100 });
  view.economy.gold_per_turn = { total: 2, parts: [['Rome', 2]] };
  useGame.setState({ views: [view] });
  vi.useFakeTimers();
  act(() => root.render(<TopBar />));
  const gold = container.querySelector('.gold-stat') as HTMLElement;
  hoverIn(gold);
  act(() => { vi.advanceTimersByTime(SHOW_DELAY + 5); });
  expect(document.querySelector('.tip-hover')?.textContent).toContain(`Decadence −${decadencePercent(100, { decadenceSlope: 45 })}% of growth, Production, Gold and Science`);
  hoverOut(gold);
  vi.useRealTimers();
  act(() => gold.click());
  expect(document.querySelector('[data-testid="overreach-note"]')).toBeNull();
  expect(document.querySelector('[data-testid="decadence-note"]')!.textContent).toContain(`are cut by ${decadencePercent(100, { decadenceSlope: 45 })}%`);
});

it('says where the treasury warning leads, with a true minus, on hover (#2535)', () => {
  const view = structuredClone(useGame.getState().views![0]);
  view.economy.gold_per_turn = { total: -57, parts: [['Upkeep', -57]] };
  view.economy.bankruptcy = { gold: { total: -12, parts: [['Treasury', 45], ['Income', -57]] }, disband: null };
  useGame.setState({ views: [view] });
  vi.useFakeTimers();
  act(() => root.render(<TopBar />));
  const hoverText = (selector: string) => {
    const el = container.querySelector(selector)!;
    hoverIn(el);
    act(() => { vi.advanceTimersByTime(SHOW_DELAY + 5); });
    const text = document.getElementById(el.getAttribute('aria-describedby')!)?.textContent;
    hoverOut(el);
    return text;
  };
  expect(hoverText('.gold-warning')).toBe('Next turn −12 Gold: treasury will reset to 0 (no military unit to disband)');
  expect(hoverText('.gold-stat')).toContain('Gold per turn: −57');
  vi.useRealTimers();
});

it('counts the last turn before the limit in the singular', () => {
  const view = structuredClone(useGame.getState().views![0]);
  view.turn = 299; view.turn_limit = 300;
  useGame.setState({ views: [view] });
  act(() => root.render(<TopBar />));
  act(() => (container.querySelector('.turn') as HTMLElement).click());
  expect(document.body.textContent).toContain('1 turn until turn 300,');
});

it('shows a Post-victory badge and hides the turn limit when continuing after victory', () => {
  const view = structuredClone(useGame.getState().views![0]);
  view.turn = 295;
  view.turn_limit = 300;
  view.continued_after_victory = true;
  useGame.setState({ views: [view] });
  act(() => root.render(<TopBar />));
  expect(container.querySelector('[data-testid="continued-badge"]')?.textContent).toBe('Post-victory');
  expect(container.querySelector('[data-testid="turn-of"]')).toBeNull();
});

it('explains era advancement in the era chip tooltip without the removed strict gate', () => {
  act(() => root.render(<TopBar />));
  act(() => (container.querySelector('.era-chip-tip') as HTMLElement).click());
  const text = [...document.querySelectorAll('.tip-pinned')].map((el) => el.textContent ?? '').join('\n');
  expect(text).toContain('Finishing all technologies in this era enters the next era.');
  expect(text).not.toMatch(/only this era.s technologies can be researched/i);
});

it('says "+1 VP available" beside your VP only while an Age card can be paid, and opens its Pay plate', () => {
  act(() => root.render(<TopBar />));
  // Nothing to pay: the bar stays as it was.
  expect(container.querySelector('[data-testid=point-ready]')).toBeNull();
  const view = withWorldAges(structuredClone(useGame.getState().views![0]));
  const mine = view.standings.find((s) => s.team === view.team)!;
  act(() => useGame.setState({ views: [view] }));
  const chip = container.querySelector<HTMLButtonElement>('[data-testid=point-ready]')!;
  expect(chip.textContent).toBe(`+1${mine.vp} of ${mine.target} VP+1\u00a0VP available`);
  expect(chip.getAttribute('aria-label')).toBe(`${mine.vp} of ${mine.target} VP. +1\u00a0VP available: pay the Tribute (1 VP).`);
  useAgePay.setState({ era: null });
  act(() => chip.click());
  expect(useAgePay.getState().era).toBe(2);
  useAgePay.setState({ era: null });
  // Once the payment is ordered the call is answered: the chip goes.
  act(() => useGame.setState({ orders: [payAgeCard([], 2)] }));
  expect(container.querySelector('[data-testid=point-ready]')).toBeNull();
});

it('adds a one-time faction act to the VP available and opens the bigger reward first (issue 2107)', () => {
  const view = withWorldAges(structuredClone(useGame.getState().views![0]));
  view.players.find((p) => p.id === view.me)!.faction = 'Russia';
  view.actions = { ...view.actions, scorched_earth: { required: 20, standing: 22, improvements: 22, strategic_deposits: 0, blocker: null } };
  // Scorched Earth counts only once its 2 VP would win.
  const mine = view.standings.find((s) => s.team === view.team)!;
  mine.vp = mine.target - 2;
  act(() => useGame.setState({ views: [view], goalDialog: null }));
  act(() => root.render(<TopBar />));
  const chip = container.querySelector<HTMLButtonElement>('[data-testid=point-ready]')!;
  expect(chip.querySelector('em')?.textContent).toBe('+3\u00a0VP available');
  expect(chip.title).toBe('You can enact Scorched Earth (2 VP) and pay the Tribute (1 VP).');
  act(() => chip.click());
  expect(useGame.getState().goalDialog).toBe('ScorchedEarth');
});

it('names the newest open Age card and your count while nothing can be paid yet', () => {
  const view = withWorldAges(structuredClone(useGame.getState().views![0]));
  for (const p of view.objective_progress) { p.ready = false; if (p.era === 2) { p.current = 300; p.blocker = 'The Tribute costs 450 Gold; you have 300'; } }
  act(() => useGame.setState({ views: [view] }));
  act(() => root.render(<TopBar />));
  expect(container.querySelector('[data-testid=point-ready]')).toBeNull();
  const chip = container.querySelector<HTMLButtonElement>('[data-testid=age-card-chip]')!;
  expect(chip).not.toBeNull();
  expect(chip.getAttribute('aria-label')).toMatch(/card: .+\. Show the card$/);
});

it('says "+2 VP available" for a later Age\'s card', () => {
  const view = withV2(structuredClone(useGame.getState().views![0]), { era: 6, scored: [2, 3, 4, 5], progress: { '6:0': [3, 3] } });
  act(() => useGame.setState({ views: [view] }));
  act(() => root.render(<TopBar />));
  expect(container.querySelector('[data-testid=point-ready] em')?.textContent).toBe('+2\u00a0VP available');
});

it('fits new content immediately without repeating layout on an already loaded font set', async () => {
  const events = new EventTarget();
  const oldFonts = Object.getOwnPropertyDescriptor(document, 'fonts');
  const fonts = Object.assign(events, { ready: Promise.resolve(), status: 'loaded' });
  Object.defineProperty(document, 'fonts', { configurable: true, value: fonts });
  const tracked = new Map<Element, () => void>();
  let observes = 0;
  class Observer {
    node?: Element;
    constructor(readonly fit: () => void) {}
    observe(node: Element) {
      this.node = node;
      tracked.set(node, this.fit);
      if (node.matches('.topbar')) observes++;
    }
    disconnect() { if (this.node) tracked.delete(this.node); }
    unobserve(node: Element) { tracked.delete(node); }
  }
  vi.stubGlobal('ResizeObserver', Observer);
  try {
    await act(async () => root.render(<TopBar />));
    const bar = container.querySelector<HTMLElement>('.topbar')!;
    const stats = bar.querySelector<HTMLElement>('.tb-stats')!;
    let tight = true;
    const reads: string[] = [];
    Object.defineProperties(stats, {
      clientWidth: { get: () => 100 },
      scrollWidth: { get: () => {
        const prefix = bar.dataset.compact ?? '';
        reads.push(prefix);
        return tight && !prefix.includes('tight') ? 102 : 101;
      } },
    });
    const rerender = () => act(async () => root.render(<TopBar />));
    await rerender();
    expect(bar.dataset.compact).toBe('counts cities tomb warning tight');
    expect(observes).toBe(1);
    expect(reads.filter((s) => s === '')).toHaveLength(1);
    expect(reads).not.toContain('counts cities tomb');
    tight = false;
    await rerender();
    expect(bar.dataset.compact).toBe('');
    tight = true;
    tracked.get(bar)!();
    expect(bar.dataset.compact).toBe('counts cities tomb warning tight');
    tight = false;
    events.dispatchEvent(new Event('loadingdone'));
    expect(bar.dataset.compact).toBe('');
    const stale = tracked.get(bar)!;
    act(() => useGame.setState({ views: null }));
    expect(tracked.has(bar)).toBe(false);
    const before = reads.length;
    stale();
    events.dispatchEvent(new Event('loadingdone'));
    expect(reads.length).toBe(before);
    expect(observes).toBe(1);
  } finally {
    if (oldFonts) Object.defineProperty(document, 'fonts', oldFonts);
    else Reflect.deleteProperty(document, 'fonts');
  }
});
