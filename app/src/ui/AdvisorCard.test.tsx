// @vitest-environment happy-dom
import { act } from 'react';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { itemKey } from '../data';
import { stockRow } from '../test/stockFixture';
import { DISCOVERY_IDS, discoverySuggestion } from './advisorDiscovery';
import { useMissionsUi } from '../missions/state';
import { closePanel, useEmpirePanel } from '../map/empirePanelShown';
import { useGame } from '../store';
import type { Event, PlayerView, UnitView } from '../types';
import { buildCombatPlan } from '../map/combatFx';
import { Advisor, AdvisorRing, advisorGameKey, derivePlacementMode, cardEdgePosition, initialPlacement, onMapSurface, placementEqual, placementStyle, stepInstruction, targetAnchorKind, targetElement, tileCardBlocker, tileCardTops } from './Advisor';
import { cardCovers } from './advisorStage';
import { AdvisorTail } from './AdvisorFigure';
import { EMPTY_TURN_SCOPE, itemsForTurn, readAdvisorPreferences, useAdvisor } from './advisorModel';
import { neighbors } from '../hex';
import { setTouchInfo } from '../map/mapTouch';
import { setOverlay } from '../map/overlays';
import { noteMapTaken, registerMapCamera } from '../map/camera';
import { TableControls } from '../map/TableControls';
import { setMapProjector } from '../map/screenPos';
import { NORMAL, setStance, useStance } from '../map/stance';
import { useAsk } from './ask/askState';
import { CitiesButton } from './CitiesButton';
import { CityPanel } from './CityPanel';
import { UnitPanel } from './UnitPanel';
import { TechTree } from './TechTree';

let view: PlayerView;
let client: FixtureClient;
beforeEach(async () => {
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {}, removeEventListener: () => {} }));
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} });
  vi.spyOn(HTMLElement.prototype, 'getClientRects').mockImplementation(() => [new DOMRect(0, 0, 100, 30)] as unknown as DOMRectList);
  localStorage.removeItem('legatum.game-advisors.v1');
  localStorage.removeItem('legatum.game-advisors-important.v1');
  client = new FixtureClient();
  await client.newGame(await client.standardSetup('4545', 'Athens', 'India', 'Ada', 'Bo'));
  view = client.view(0);
  act(() => {
    useGame.setState(useGame.getInitialState(), true);
    useGame.setState({ client, views: [view], seat: 0, humans: [view.me], orders: [[]], errors: [[]], ready: [false] });
    useAdvisor.setState({ enabled: true, importantOnly: false, seen: [], turnSkipped: EMPTY_TURN_SCOPE, gameKey: advisorGameKey(client), lastObservedTurn: view.turn });
  });
});
afterEach(() => { cleanup(); vi.restoreAllMocks(); vi.unstubAllGlobals(); });

const control = (name: 'found' | 'fortify' | 'explore' | 'ranged' | 'build', value?: string) => targetElement({ kind: 'control', name, value });

it('hides the tail only while it would cross the pinned site details as This Turn grows', () => {
  const frames: FrameRequestCallback[] = [];
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((cb) => frames.push(cb));
  const bubble = document.createElement('aside');
  bubble.getBoundingClientRect = () => new DOMRect(724, 721, 386, 167);
  const { container } = render(<div className="game"><div className="advisor-figure" /><div className="map-touch-card" /><AdvisorTail of={{ current: bubble }} /></div>);
  const man = container.querySelector('.advisor-figure')!, card = container.querySelector('.map-touch-card')!;
  const tail = (dockTop: number) => {
    man.getBoundingClientRect = () => new DOMRect(1284, dockTop - 140, 140, 140);
    frames.shift()!(0);
    return container.querySelector('path')!.getAttribute('d');
  };
  card.getBoundingClientRect = () => new DOMRect(859, 232, 320, 477);
  expect(tail(761)).toMatch(/^M/);
  expect(tail(720)).toBe('');
  card.remove();
  expect(tail(720)).toMatch(/^M/);
});

it('places a tile card beyond one hex radius on the side away from the tile', () => {
  const lower = tileCardBlocker(500, 450, 40);
  expect([lower.left, lower.top, lower.right, lower.bottom]).toEqual([420, 370, 580, 530]);
  expect(tileCardTops(lower, 140, 600)).toEqual([218, 542]);
  const upper = tileCardBlocker(500, 150, 40);
  expect(tileCardTops(upper, 140, 600)).toEqual([242, -82]);
});

it('uses the clear edge when a tile left of centre leaves no vertical slot at 1000x600', () => {
  const leftTile = tileCardBlocker(400, 300, 40);
  const cardWidth = 480, cardHeight = 300, home = 76;
  expect([home, ...tileCardTops(leftTile, cardHeight, 600)].filter((top) => top >= 64 && top <= 600 - cardHeight - 8)
    .every((top) => top + cardHeight + 8 > leftTile.top && top < leftTile.bottom + 8)).toBe(true);
  expect(cardEdgePosition([leftTile], cardWidth, cardHeight, 1000, home)).toBe(744);
  const rightTile = tileCardBlocker(600, 300, 40);
  expect(cardEdgePosition([rightTile], cardWidth, cardHeight, 1000, home)).toBe(256);
});

it('counts as covering only what it overlaps, so a mark may come right up to the card', () => {
  const card = new DOMRect(340, 344, 320, 204);
  expect(cardCovers([new DOMRect(16, 72, 320, 512), new DOMRect(400, 144, 200, 200)], card)).toBe(false);
  expect(cardCovers([new DOMRect(400, 145, 200, 200)], card)).toBe(true);
});

it('stands beside an open panel when both map edges are taken', () => {
  const city = new DOMRect(16, 72, 352, 812), ages = new DOMRect(1128, 252, 296, 341), ribbon = new DOMRect(908, 72, 516, 68);
  const panels = [city, ages, ribbon];
  expect(cardEdgePosition(panels, 340, 204, 1440, 76)).toBeNull();
  expect(cardEdgePosition(panels, 340, 204, 1440, 76, panels)).toBe(368 + 12 + 170);
  // A tile there leaves no free place.
  expect(cardEdgePosition([...panels, new DOMRect(400, 76, 700, 200)], 340, 204, 1440, 76, panels)).toBeNull();
});

it('protects the city the lesson names when another garrison already has Peace queued', () => {
  const city = view.cities.find((c) => c.owner === view.me)!;
  const unit = view.units.find((u) => u.owner === view.me)!;
  const rival = view.players.find((p) => p.team !== view.team)!;
  const second = { ...rival, id: 92, team: 93 };
  const held = { ...city, id: 94, name: 'Alesia', pos: neighbors(city.pos)[0], occupation_lock: second.id };
  unit.pos = city.pos;
  unit.occupation_lock = rival.id;
  view.players.push(second);
  view.cities.push(held);
  view.units.push({ ...unit, id: 95, pos: held.pos, occupation_lock: second.id });
  view.turn = 5;
  useAdvisor.setState({ seen: ['welcome', 'report', 'howToWin'] });
  vi.stubGlobal('innerWidth', 1000);
  vi.stubGlobal('innerHeight', 600);
  // Only the extra clearance for the named garrison reaches the card's column.
  const point = (y: number) => ({ x: 720, y, radius: 32 });
  setMapProjector((h) => h === city.pos ? point(150) : h === held.pos ? point(365) : null);
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    return this.matches('.advisor-card') ? new DOMRect(330, parseFloat(this.style.top) || 76, 340, 160) : new DOMRect();
  });
  try {
    render(<div className="game"><Advisor /></div>);
    const check = (name: string, y: number) => {
      const card = screen.getByTestId('advisor');
      expect(card.textContent).toContain(name);
      expect(cardCovers([tileCardBlocker(720, y, 32)], card.getBoundingClientRect())).toBe(false);
    };
    check(city.name, 150);
    act(() => useGame.setState({ orders: [[{ type: 'ProposeSettlement', to: rival.team, cities: [city.id], impose: true }]] }));
    check(held.name, 365);
    act(() => useGame.setState({ orders: [[]] }));
    check(city.name, 150);
  } finally { setMapProjector(null); }
});

it.each([false, true])('rings the card itself: plain click replaces research, Shift+click queues next (touch: %s)', (touch) => {
  vi.stubGlobal('matchMedia', () => ({ matches: touch, addEventListener: () => {}, removeEventListener: () => {} }));
  const onReplace = vi.fn(), onQueue = vi.fn(), onResearch = vi.fn();
  render(<dialog className="tech-modal" open><TechTree view={view} faction="Athens" queue={[]} schedule={[]} goal={null} locked={false}
    onResearchNow={onResearch} onReplace={onReplace} onQueue={onQueue} onRemove={() => {}} onGoal={() => {}} /></dialog>);
  const tech = view.research.available[1].tech;
  const pick = (value: string) => targetElement({ kind: 'control', name: 'queueTech', value });
  expect(pick(tech)?.classList.contains('tree-node')).toBe(true);
  fireEvent.click(pick(tech)!);
  expect(onReplace).toHaveBeenCalledWith(tech);
  expect(onResearch).not.toHaveBeenCalled();
  fireEvent.click(pick(tech)!, { shiftKey: true });
  expect(onQueue).toHaveBeenCalledWith(tech);
  const later = document.querySelector<HTMLElement>('.tree-node.locked')!;
  expect(pick(later.dataset.tech!)).toBe(later);
  fireEvent.click(later); expect(onReplace).toHaveBeenCalledWith(later.dataset.tech);
});

it('rings the card itself for a research step, even when it is already queued', () => {
  const [first, second] = view.research.available;
  render(<dialog className="tech-modal" open><TechTree view={view} faction="Athens" queue={[first.tech, second.tech]} schedule={[]} goal={null} locked={false}
    onResearchNow={() => {}} onReplace={() => {}} onQueue={() => {}} onRemove={() => {}} onGoal={() => {}} /></dialog>);
  for (const name of ['tech', 'queueTech'] as const) expect(targetElement({ kind: 'control', name, value: second.tech })?.classList.contains('tree-node')).toBe(true);
});

it.each([false, true])('targets the + button, not the card, when teaching queue append (touch: %s)', (touch) => {
  vi.stubGlobal('matchMedia', () => ({ matches: touch, addEventListener: () => {}, removeEventListener: () => {} }));
  const [first, second] = view.research.available;
  const onReplace = vi.fn(), onQueue = vi.fn();
  render(<dialog className="tech-modal" open><TechTree view={view} faction="Athens" queue={[first.tech]} schedule={[]} goal={null} locked={false}
    onResearchNow={() => {}} onReplace={onReplace} onQueue={onQueue} onRemove={() => {}} onGoal={() => {}} /></dialog>);
  // A plain click on the card would replace the path, so the ring sits on + for mouse and touch alike.
  const target = targetElement({ kind: 'control', name: 'queueTech', value: second.tech });
  expect(target?.classList.contains('tn-add-queue')).toBe(true);
  expect(target?.dataset.techAdd).toBe(second.tech);
  fireEvent.click(target!);
  expect(onQueue).toHaveBeenCalledWith(second.tech);
  expect(onReplace).not.toHaveBeenCalled();
});

it('finds real unit action buttons on mounted panels', () => {
  const original = view.units.find((u) => u.owner === view.me && u.military)!;
  const unit: UnitView = { ...original, kind: 'Spearman', military: true, ranged: 3, range: 2 };
  const mounted = render(<div className="unit-panel"><UnitPanel unit={unit} view={view} /></div>);
  expect(control('fortify')?.textContent).toContain('Fortify');
  expect(control('ranged')?.textContent).toContain('Ranged Attack');
  mounted.rerender(<div className="unit-panel"><UnitPanel unit={{ ...unit, hp: 39, resting_heal: { total: 20, parts: [] } }} view={view} /></div>);
  const heal = screen.getByRole('button', { name: /^Heal/i });
  expect(targetElement({ kind: 'control', name: 'heal' })).toBe(heal);
  mounted.rerender(<div className="unit-panel"><UnitPanel unit={{ ...unit, kind: 'Settler', military: false, ranged: 0 }} view={view} /></div>);
  expect(control('found')?.textContent).toContain('Found City');
  expect(control('fortify')?.textContent).toContain('Sleep');
  mounted.rerender(<div className="unit-panel"><UnitPanel unit={{ ...unit, kind: 'Scout', military: false, ranged: 0 }} view={view} /></div>);
  expect(control('explore')?.textContent).toContain('Auto-explore');
});

it('finds Build on the chosen item in a mounted city panel', () => {
  const city = view.cities.find((c) => c.owner === view.me)!;
  const item = city.detail!.options[0].item;
  render(<CityPanel city={city} view={view} />);
  expect(control('build', itemKey(item))).toBeInstanceOf(HTMLButtonElement);
  expect(control('build', itemKey(item))?.getAttribute('aria-label')).toMatch(/^Build /);
});

it('keeps the usual gap around the Build ring', () => {
  render(<div className="city-panel"><div className="production-choice" data-item="b:Granary">
    <button className="prod">Build Granary</button>
    <div className="production-secondary"><button className="btn-buy">Buy</button></div>
  </div></div>);
  const button = screen.getByText('Build Granary');
  vi.spyOn(button, 'getBoundingClientRect').mockReturnValue(new DOMRect(12, 406, 366, 60));
  vi.spyOn(document, 'elementFromPoint').mockReturnValue(button);
  render(<AdvisorRing target={{ kind: 'control', name: 'build', value: 'b:Granary' }} still />);
  const ring = screen.getByTestId('advisor-ring');
  expect(parseFloat(ring.style.top) + parseFloat(ring.style.height)).toBe(472);
  expect(ring.classList.contains('advisor-ring--inset')).toBe(false);
});

it('draws the ring on an Improve button\'s edge, so it stays off the heading above (issue 2522)', () => {
  render(<div className="unit-panel"><div className="improve-row"><button className="act">Upgrade to Stealth Fighter</button></div></div>);
  const button = screen.getByText('Upgrade to Stealth Fighter');
  vi.spyOn(button, 'getBoundingClientRect').mockReturnValue(new DOMRect(20, 300, 240, 34));
  vi.spyOn(document, 'elementFromPoint').mockReturnValue(button);
  render(<AdvisorRing target={{ kind: 'control', name: 'upgrade' }} still />);
  const ring = screen.getByTestId('advisor-ring');
  expect([ring.style.top, ring.style.height]).toEqual(['298px', '38px']);
  expect(ring.classList.contains('advisor-ring--inset')).toBe(true);
});

it('brings out the next control of the same step too, when the page it opened cuts it off', () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'requestAnimationFrame', 'cancelAnimationFrame', 'performance'] });
  const scrolled = vi.fn();
  const proto = HTMLElement.prototype as { scrollIntoView?: unknown }, before = proto.scrollIntoView;
  proto.scrollIntoView = function (this: HTMLElement) { scrolled(this.textContent); };
  try {
    const { container } = render(<div className="game"><div className="ep-body"><div data-testid="empire-diplomacy"><ul className="ed-met"><li><button data-team="2">Rome</button></li></ul></div></div></div>);
    vi.spyOn(container.querySelector('.ep-body')!, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 60, 350, 400));
    vi.spyOn(container.querySelector('button')!, 'getBoundingClientRect').mockReturnValue(new DOMRect(10, 100, 200, 40));
    render(<AdvisorRing target={{ kind: 'control', name: 'rivalRow', value: '2', part: 'deal' }} still />);
    act(() => { vi.advanceTimersByTime(400); });
    scrolled.mockClear();
    container.querySelector('[data-testid="empire-diplomacy"]')!.innerHTML = '<section class="ed-do" data-team="2"><button data-testid="make-deal">Make a deal</button></section>';
    vi.spyOn(container.querySelector('button')!, 'getBoundingClientRect').mockReturnValue(new DOMRect(10, 430, 200, 40));
    act(() => { vi.advanceTimersByTime(400); });
    expect(scrolled).toHaveBeenCalledWith('Make a deal');
  } finally { proto.scrollIntoView = before; vi.useRealTimers(); }
});

it('points at the "Also" list when the build it recommends is folded inside it', () => {
  document.body.innerHTML = '<div class="city-panel"><details class="unit-line"><summary>Also: Spearman</summary><div class="production-choice" data-item="u:Spearman"><button class="prod">Build</button></div></details></div>';
  expect(control('build', 'u:Spearman')?.tagName).toBe('SUMMARY');
  document.querySelector('details')!.open = true;
  expect(control('build', 'u:Spearman')?.className).toBe('prod');
  document.body.innerHTML = '';
});

it('turns off, moves on, and pauses for busy, ready and blocking overlays', async () => {
  render(<div className="game"><Advisor /></div>);
  expect(screen.getByTestId('advisor').dataset.advisorId).toBe('welcome');
  act(() => useAdvisor.getState().markSeen('welcome'));
  const first = screen.getByTestId('advisor').dataset.advisorId;
  fireEvent.click(screen.getByRole('button', { name: 'Not now' }));
  expect(screen.queryByTestId('advisor')?.getAttribute('data-advisor-id')).not.toBe(first);
  const pauses: Record<string, object> = {
    busy: { busy: 'working' }, ready: { ready: [true] },
  };
  for (const patch of Object.values(pauses)) {
    act(() => useGame.setState(patch));
    expect(screen.queryByTestId('advisor')).toBeNull();
    act(() => useGame.setState({ busy: null, ready: [false] }));
    expect(screen.queryByTestId('advisor')).not.toBeNull();
  }
  const overlay = document.body.appendChild(document.createElement('div'));
  overlay.setAttribute('data-game-overlay', '');
  await act(async () => { await Promise.resolve(); });
  expect(screen.queryByTestId('advisor')).toBeNull();
  overlay.remove();
  await act(async () => { await Promise.resolve(); });
  expect(screen.queryByTestId('advisor')).not.toBeNull();
  // The card never offers to turn him off: fewer tips, and he stays.
  expect(screen.queryByRole('button', { name: /turn off/i })).toBeNull();
  fireEvent.click(screen.getByRole('button', { name: 'Only important tips' }));
  expect(screen.queryByTestId('advisor')).toBeNull();
  // Chosen on the welcome, so the welcome no longer holds Return (`SeatBar.tsx`).
  expect(useAdvisor.getState()).toMatchObject({ enabled: true, importantOnly: true, seen: ['welcome'] });
});

it('counts routine steps the player does, once per turn', () => {
  useAdvisor.setState({ practice: {}, turnPractised: EMPTY_TURN_SCOPE });
  render(<Advisor />);
  const unit = view.units.find((u) => u.owner === view.me)!;
  act(() => useGame.setState({ orders: [[{ type: 'SkipUnit', unit: unit.id }]] }));
  act(() => useGame.setState({ orders: [[{ type: 'SkipUnit', unit: unit.id }, { type: 'SleepUnit', unit: unit.id }]] }));
  expect(useAdvisor.getState().practice).toEqual({ skip: 1, fortify: 1 });
  act(() => useGame.setState({ views: [{ ...view, turn: view.turn + 1 }], orders: [[]] }));
  expect(useAdvisor.getState().practice.endTurn).toBe(1);
});

it('Not now dismisses the End turn card and ring for this turn without practising', () => {
  const city = view.cities.find((c) => c.owner === view.me)!;
  useGame.setState({ orders: [[
    { type: 'SetProduction', city: city.id, item: city.detail!.options[0].item },
    { type: 'SetResearch', tech: view.research.available[0].tech },
    ...view.units.filter((u) => u.owner === view.me).map((u) => ({ type: 'SkipUnit' as const, unit: u.id })),
  ]] });
  useAdvisor.setState({ seen: ['welcome', 'report'], practice: {}, turnPractised: EMPTY_TURN_SCOPE });
  render(<button data-advisor-target="turn-end">End turn</button>);
  const button = screen.getByText('End turn');
  vi.spyOn(button, 'getBoundingClientRect').mockReturnValue(new DOMRect(700, 500, 200, 50));
  vi.spyOn(document, 'elementFromPoint').mockReturnValue(button);
  render(<Advisor />);
  expect(screen.getByTestId('advisor').dataset.advisorId).toBe('endTurn');
  expect(screen.getByTestId('advisor-ring')).toBeTruthy();
  const orders = structuredClone(useGame.getState().orders);
  fireEvent.click(screen.getByRole('button', { name: 'Not now' }));
  expect(screen.queryByTestId('advisor')).toBeNull();
  expect(screen.queryByTestId('advisor-ring')).toBeNull();
  expect(useGame.getState().orders).toEqual(orders);
  expect(useGame.getState().views![0].turn).toBe(view.turn);
  expect(useAdvisor.getState().practice.endTurn).toBeUndefined();
  act(() => useGame.setState({ views: [{ ...view, turn: view.turn + 1 }] }));
  expect(screen.getByTestId('advisor').dataset.advisorId).toBe('endTurn');
  expect(screen.getByTestId('advisor-ring')).toBeTruthy();
});

it('logs a tip when it shows, and Not now puts it away for the turn', () => {
  useAdvisor.setState({ seen: ['welcome', 'report', 'howToWin'], tips: {} });
  act(() => useGame.setState({ views: [{ ...view, turn: 30, economy: { ...view.economy, gold: 400 }, stockpiles: [] }] }));
  render(<Advisor />);
  expect(screen.getByTestId('advisor').dataset.advisorId).toBe('tip:gold');
  expect(useAdvisor.getState().tips.gold).toBe(30);
  // A tip can be asked about, as a recommendation can; the command bar gets it.
  expect(screen.getByTestId('advisor-reply').textContent).toBe('Ask about this');
  expect(useAsk.getState().advice?.said.id).toBe('tip:gold');
  // A tip with a ring is dismissed by a quiet Not now; the ring is the call to action.
  fireEvent.click(screen.getByRole('button', { name: 'Not now' }));
  expect(screen.queryByTestId('advisor')?.dataset.advisorId).not.toBe('tip:gold');
});

it('stands down while a mission’s city is being chosen', () => {
  useAdvisor.setState({ seen: ['welcome', 'report', 'howToWin'], tips: {} });
  act(() => useGame.setState({ views: [{ ...view, turn: 30, economy: { ...view.economy, gold: 400 }, stockpiles: [] }] }));
  render(<Advisor />);
  expect(screen.getByTestId('advisor')).toBeTruthy();
  act(() => useMissionsUi.setState({ picking: { chapter: 1, route: 1 } }));
  expect(screen.queryByTestId('advisor')).toBeNull();
  act(() => useMissionsUi.setState({ picking: null }));
  expect(screen.getByTestId('advisor')).toBeTruthy();
});

it('a new game starts the tip log over and counts each kind', () => {
  useAdvisor.setState({ tips: { gold: 40, '#gold': 2 } });
  useAdvisor.getState().noteTip('army', 12);
  expect(useAdvisor.getState().tips).toEqual({ army: 12, '#army': 1 });
  useAdvisor.getState().noteTip('gold', 20);
  expect(useAdvisor.getState().tips).toEqual({ army: 12, '#army': 1, gold: 20, '#gold': 1 });
});

it('rings the city panel\'s Buy a tile button', () => {
  render(<div className="city-panel"><button>Build</button><button>Buy a tile · from 50 Gold</button></div>);
  expect(targetElement({ kind: 'control', name: 'buyTile' })?.textContent).toBe('Buy a tile · from 50 Gold');
});

it('rings the Buy button of a city purchase', () => {
  render(<div className="city-panel"><button data-testid="buy-city-offer">Buy Pylos (400 Gold)</button></div>);
  expect(targetElement({ kind: 'control', name: 'buyCity' })?.textContent).toBe('Buy Pylos (400 Gold)');
});

it('rings the Buy button of the build the tip names, opening a folded unit line first', () => {
  render(<div className="city-panel"><div className="production-choice" data-item="b:Granary"><button className="prod">Build</button><button className="btn-buy">Buy 120</button></div>
    <details className="unit-line"><summary>Also: Spearman</summary><div className="production-choice" data-item="u:Spearman"><button className="btn-buy">Buy</button></div></details></div>);
  expect(targetElement({ kind: 'control', name: 'buyItem', value: 'b:Granary' })?.textContent).toBe('Buy 120');
  expect(targetElement({ kind: 'control', name: 'buyItem', value: 'u:Spearman' })?.textContent).toBe('Also: Spearman');
});

it('follows the visible disclosure and then the requested production action', () => {
  const { container } = render(<div className="city-panel">
    <details className="unit-line"><summary>Also: Spearman</summary>
      <div className="production-choice" data-item="u:Spearman">
        <button className="prod">Build</button><button className="queue-add">Queue</button><button className="btn-buy">Buy</button>
      </div>
    </details>
  </div>);
  const line = container.querySelector('details')!;
  const build = { kind: 'control', name: 'build', value: 'u:Spearman' } as const;
  expect(targetElement(build)?.textContent).toBe('Also: Spearman');
  expect(stepInstruction({ instruction: 'Tap Build.', target: build }, targetElement(build))).toContain('Open the highlighted row');
  line.open = true;
  expect(targetElement(build)?.textContent).toBe('Build');
  expect(targetElement({ ...build, name: 'queueBuild' })?.textContent).toBe('Queue');
  expect(targetElement({ ...build, name: 'buyItem' })?.textContent).toBe('Buy');
});

it('targets Diplomacy in the rivals footer, or the toggle that opens it, and shows the garrison lesson', () => {
  const desktop = render(<div className="game"><section className="panel vp"><footer className="rivals-foot"><button>Diplomacy</button></footer></section></div>);
  expect(targetElement({ kind: 'control', name: 'diplomacy' })?.textContent).toBe('Diplomacy');
  desktop.unmount();
  const rival = view.players.find((p) => p.team !== view.team)!;
  const city = view.cities.find((c) => c.owner === view.me)!;
  const unit = view.units.find((u) => u.owner === view.me && u.military)!;
  unit.pos = city.pos;
  unit.occupation_lock = rival.id;
  city.occupation_lock = rival.id;
  view.turn = 5;
  useAdvisor.setState({ seen: ['welcome', 'report', 'howToWin'], turnSkipped: EMPTY_TURN_SCOPE });
  const lesson = render(<Advisor />);
  const card = screen.getByTestId('advisor');
  expect(card.dataset.advisorId).toBe('garrisonLock');
  expect(card.textContent).toContain('it isn’t yours until Peace');
  lesson.unmount();

  // At 1000x600 Rivals is collapsed behind the small toggle: the instruction names opening Rivals first (#2805).
  const collapsed = render(<div className="game"><section className="panel vp"><button data-testid="leader-ribbon-toggle">▼</button></section></div>);
  const toggle = targetElement({ kind: 'control', name: 'diplomacy' });
  expect(toggle?.dataset.testid).toBe('leader-ribbon-toggle');
  const step = { instruction: 'Make Peace with Switzerland in Diplomacy to free your garrison.', target: { kind: 'control' as const, name: 'diplomacy' as const } };
  expect(stepInstruction(step, toggle)).toBe('Open Rivals, then make Peace with Switzerland in Diplomacy to free your garrison.');
  expect(stepInstruction({ ...step, instruction: 'Offer Peace to Switzerland in Diplomacy.' }, toggle)).toBe('Open Rivals, then offer Peace to Switzerland in Diplomacy.');
  expect(stepInstruction({ ...step, instruction: 'Impose Peace on Switzerland in Diplomacy.' }, toggle)).toBe('Open Rivals, then impose Peace on Switzerland in Diplomacy.');
  // Any lesson that points into Rivals says so, whatever its verb, and only once.
  const weary = { ...step, instruction: 'Click Diplomacy to see how tired each side is.' };
  const quick = { ...step, instruction: 'Open Rivals in the leader ribbon, click Diplomacy, then open Trade and choose a material.' };
  expect(stepInstruction(weary, toggle)).toBe('Open Rivals, then click Diplomacy to see how tired each side is.');
  expect(stepInstruction(quick, toggle)).toBe(quick.instruction);
  collapsed.unmount();

  const open = render(<div className="game"><section className="panel vp"><footer className="rivals-foot"><button>Diplomacy</button></footer></section></div>);
  const dipBtn = targetElement({ kind: 'control', name: 'diplomacy' });
  for (const s of [step, weary]) expect(stepInstruction(s, dipBtn)).toBe(s.instruction);
  open.unmount();
});

it('finds the race, Diplomacy and the missions in the Empire view’s panel, and names what is there', () => {
  const pick = (name: string, value?: string) => targetElement({ kind: 'control', name, value } as never);
  const says = (name: string, instruction: string, value?: string) => stepInstruction({ instruction, target: { kind: 'control', name, value } as never }, pick(name, value));
  const shown = render(<div className="game"><section className="ep-race"><div className="leader-ribbon"><div className="lr-track"><button data-rival-team="1">India</button><button data-rival-team="2">Rome</button></div>
    <button data-testid="leader-ribbon-ledger">Ledger</button></div><div data-testid="coalition-strip" /></section></div>);
  expect(pick('race')?.className).toBe('leader-ribbon');
  expect(pick('coalition')?.dataset.testid).toBe('coalition-strip');
  expect(pick('rivalRow', '2')?.textContent).toBe('Rome');
  expect(says('rivalRow', 'Click Rome in the rivals list, then click Make a deal.', '2')).toBe('Click Rome in the leader ribbon, then click Make a deal.');
  expect(pick('diplomacy', '2')?.textContent).toBe('Rome');
  expect(says('diplomacy', 'Offer Peace to Rome in Diplomacy and choose who keeps Thun.', '2')).toBe('Select the highlighted empire to open Diplomacy, then offer Peace to Rome and choose who keeps Thun.');
  expect(pick('missionTree')?.textContent).toBe('Ledger');
  expect(says('missionTree', 'Missions and rival capitals score VP. “See all” opens your mission tree.')).toBe('Missions and rival capitals score VP. “Ledger” opens the score ledger, with your missions on the tab beside it.');
  expect(says('mission', 'Click the mission beside the map.', '1-0')).toBe('Click Ledger, then Missions.');
  shown.unmount();
  // Another section covers them: first the way back.
  const cities = render(<div className="game"><nav className="ep-nav"><button data-section="Overview">Overview</button><button data-section="Cities" aria-current="page">Cities</button><button data-section="Trade">Trade</button><button data-section="Diplomacy">Diplomacy</button></nav></div>);
  const PEACE = 'Offer Peace to Rome in Diplomacy and choose who keeps Thun.', WEARY = 'Click Diplomacy to see how tired each side is.', DEAL = 'Click Rome in the leader ribbon, then Make a deal.';
  expect(pick('diplomacy', '2')?.textContent).toBe('Diplomacy');
  expect(says('diplomacy', PEACE, '2')).toBe('Open Diplomacy, then offer Peace to Rome and choose who keeps Thun.');
  expect(says('diplomacy', WEARY)).toBe('Open Diplomacy, then see how tired each side is.');
  expect(says('rivalRow', DEAL, '2')).toBe('Open Diplomacy, click Rome, then Make a deal.');
  expect(says('rivalRow', 'Tap Rome in the leader ribbon to open Diplomacy.', '2')).toBe('Open Diplomacy, then tap Rome.');
  expect(says('panelTrade', 'Open Trade in the panel, then choose a material.')).toBe('Open Trade in the panel, then choose a material.');
  for (const name of ['race', 'coalition', 'missions', 'missionTree', 'mission']) {
    expect(pick(name, '1')?.textContent).toBe('Overview');
    expect(says(name, 'Click Diplomacy.', '1')).toBe('Open Overview in the panel to see this.');
  }
  cities.unmount();
  // In the Diplomacy section: the empire's row, its page, or the way back from another empire's page.
  const list = render(<div className="game"><div data-testid="empire-diplomacy"><ul className="ed-met"><li><button data-team="1">India</button></li><li><button data-team="2">Rome</button></li></ul></div></div>);
  expect(pick('diplomacy', '2')?.textContent).toBe('Rome');
  expect(says('diplomacy', PEACE, '2')).toBe('Click the highlighted empire, then offer Peace to Rome and choose who keeps Thun.');
  expect(says('rivalRow', DEAL, '2')).toBe('Click Rome, then Make a deal.');
  list.unmount();
  const page = render(<div className="game"><div data-testid="empire-diplomacy"><button className="ed-back">All empires</button><section className="ed-do" data-team="2">Rome</section></div></div>);
  expect(says('rivalRow', DEAL, '2')).toBe('Make a deal.');
  expect(says('rivalRow', 'Click Rome in the leader ribbon, then Make a deal, then click What would it take?', '2')).toBe('Make a deal, then click What would it take?');
  // It rings the very button or line, where that is there.
  const part = (name: string, what: string) => targetElement({ kind: 'control', name, value: '2', part: what } as never)?.className;
  expect(part('rivalRow', 'deal')).toBe('ed-do');
  const body = document.querySelector('[data-testid="empire-diplomacy"]')!;
  body.querySelector('.ed-do')!.insertAdjacentHTML('beforeend', '<button class="btn" data-testid="make-deal">Make a deal</button>');
  body.insertAdjacentHTML('beforeend', '<section class="ed-stands"><div class="diplomacy-weariness">War weariness</div></section>');
  expect([part('rivalRow', 'deal'), part('diplomacy', 'weariness')]).toEqual(['btn', 'diplomacy-weariness']);
  expect(stepInstruction({ instruction: DEAL, target: { kind: 'control', name: 'rivalRow', value: '2', part: 'deal' } }, body.querySelector<HTMLElement>('.btn'))).toBe('Make a deal.');
  // A step that names no empire never points at this one's page.
  expect(pick('diplomacy')?.textContent).toBe('All empires');
  expect(says('diplomacy', PEACE, '2')).toBe('Offer Peace to Rome and choose who keeps Thun.');
  expect(pick('rivalRow', '1')?.textContent).toBe('All empires');
  expect(says('rivalRow', 'Click India in the leader ribbon, then Make a deal.', '1')).toBe('Open All empires, click India, then Make a deal.');
  page.unmount();
  // On the Relations sub-tab, rival rows are unmounted and the leader ribbon is hidden: ring the unselected Empires tab, never Active Wars links or the hidden ribbon (#5407).
  const relations = render(<div className="game"><button className="d-faces" data-advisor-target="race">Faces</button><nav className="ep-nav"><button data-section="Diplomacy" aria-current="page">Diplomacy</button></nav><div data-testid="empire-diplomacy"><div className="ed-subtabs" role="tablist"><button id="ed-tab-empires" role="tab" aria-selected="false">Empires</button><button id="ed-tab-relations" role="tab" aria-selected="true">Relations</button></div><div id="ed-panel-relations" data-testid="empire-relations"><button className="link">Rome</button></div></div></div>);
  for (const target of [{ name: 'rivalRow', value: '2', part: 'deal' }, { name: 'diplomacy', value: '2' }, { name: 'diplomacy' }] as const) {
    const el = targetElement({ kind: 'control', ...target });
    expect(el?.id).toBe('ed-tab-empires');
    expect(targetAnchorKind(el)).toBe('panel-empires');
  }
  expect(says('rivalRow', DEAL, '2')).toBe('Open Empires, click Rome, then Make a deal.');
  expect(says('rivalRow', DEAL, '2')).not.toContain('leader ribbon');
  expect(says('rivalRow', 'Tap Rome in the leader ribbon to open Diplomacy.', '2')).toBe('Open Empires, then tap Rome.');
  expect(says('diplomacy', PEACE, '2')).toBe('Open Empires, then offer Peace to Rome and choose who keeps Thun.');
  expect(says('diplomacy', WEARY)).toBe('Open Empires, then see how tired each side is.');
  relations.unmount();
  // On the Empires sub-tab (selected), rival rows win and the Empires tab is never targeted.
  const empires = render(<div className="game"><div data-testid="empire-diplomacy"><div className="ed-subtabs" role="tablist"><button id="ed-tab-empires" role="tab" aria-selected="true">Empires</button><button id="ed-tab-relations" role="tab" aria-selected="false">Relations</button></div><ul className="ed-met"><li><button data-team="1">India</button></li><li><button data-team="2">Rome</button></li></ul></div></div>);
  expect(pick('diplomacy', '2')?.textContent).toBe('Rome');
  expect(targetAnchorKind(pick('diplomacy', '2'))).toBe('panel-empire');
  expect(pick('rivalRow', '2')?.textContent).toBe('Rome');
  expect(says('rivalRow', DEAL, '2')).toBe('Click Rome, then Make a deal.');
  expect(says('diplomacy', PEACE, '2')).toBe('Click the highlighted empire, then offer Peace to Rome and choose who keeps Thun.');
  empires.unmount();
});

it('while a tile is being placed, shows only the tip that asked for it', () => {
  useAdvisor.setState({ seen: ['welcome', 'report', 'howToWin'], tips: {} });
  const city = view.cities.find((c) => c.owner === view.me)!;
  act(() => useGame.setState({ views: [{ ...view, turn: 30, economy: { ...view.economy, gold: 400 }, stockpiles: [] }], place: { city: city.id, building: null, intent: 'tile', pick: null } }));
  render(<Advisor />);
  expect(screen.queryByTestId('advisor')).toBeNull();
});

it('counts the Cities section of the Empire view as using Cities', () => {
  act(() => useAdvisor.setState({ enabled: false, seen: [], discoveryTurn: -1 }));
  render(<Advisor />);
  act(() => useEmpirePanel.setState({ shown: true, section: 'Cities' }));
  expect(readAdvisorPreferences().seen).toContain('cities');
  act(() => useEmpirePanel.setState({ shown: false, section: 'Overview' }));
});

it('remembers Cities and Yields use after closing them, even with advice disabled', () => {
  act(() => { useAdvisor.setState({ enabled: false, seen: [], discoveryTurn: -1 }); setOverlay('yields', false); });
  const mounted = render(<><Advisor /><CitiesButton /></>);
  fireEvent.click(screen.getByTestId('cities-button'));
  expect(useEmpirePanel.getState()).toMatchObject({ beside: true, section: 'Cities' });
  // The panel itself says when it is on the screen (`EmpireView.tsx`).
  act(() => useEmpirePanel.setState({ shown: true }));
  expect(readAdvisorPreferences().seen).toContain('cities');
  act(() => { closePanel(); useEmpirePanel.setState({ shown: false }); setOverlay('yields', true); });
  expect(readAdvisorPreferences().seen).toContain('mapYields');
  act(() => setOverlay('yields', false));
  mounted.unmount();
  // Loading the saved preferences after remount retains learning even while closed.
  act(() => useAdvisor.setState({ ...readAdvisorPreferences(), discoveryTurn: -1 }));
  render(<Advisor />);
  expect(useAdvisor.getState().seen).toEqual(expect.arrayContaining(['cities', 'mapYields']));
});

it('remembers an actually sent team ping, not entering ping mode or receiving a teammate ping', () => {
  act(() => { useAdvisor.setState({ enabled: false, seen: [], discoveryTurn: -1 }); useGame.setState({ canPing: () => true }); });
  render(<Advisor />);
  act(() => useGame.getState().setPingMode(true));
  expect(useAdvisor.getState().seen).not.toContain('teamPing');
  const teammate = view.players.find((p) => p.id !== view.me)!;
  act(() => useGame.setState({ pings: [{ from: teammate.id, team: view.team, hex: { q: 0, r: 0 }, turn: view.turn, seq: 1 }] }));
  expect(useAdvisor.getState().seen).not.toContain('teamPing');
  act(() => { expect(useGame.getState().sendPing({ q: 1, r: 1 })).toBe(true); });
  expect(readAdvisorPreferences().seen).toContain('teamPing');
  act(() => useGame.setState({ pings: [] }));
  expect(readAdvisorPreferences().seen).toContain('teamPing');
});

it.each([false, true])('moves guidance into research when the lazy dialog arrives (held report: %s)', async (held) => {
  const report = { turn: 1, hash: 'held', events: [[]], lines: [[]] };
  act(() => useGame.setState({ techOpen: true, ...(held ? { report, reportOpen: true, heldReportRequest: { report, seat: 0 } } : {}) }));
  render(<Advisor />);
  const dialog = document.createElement('dialog');
  dialog.className = 'tech-modal research-takeover';
  dialog.setAttribute('open', '');
  await act(async () => { document.body.appendChild(dialog); });
  expect(screen.getByTestId('advisor').closest('dialog')).toBe(dialog);
  cleanup(); dialog.remove();
});

it('shows research guidance in the Research dialog on turn 1 instead of a textless welcome bar, then returns welcome on close (#5423)', () => {
  view.turn = 1;
  const city = view.cities.find((c) => c.owner === view.me)!;
  const dialog = document.createElement('dialog');
  dialog.className = 'tech-modal research-takeover';
  dialog.setAttribute('open', '');
  document.body.appendChild(dialog);
  try {
    // Turn 1 starts with the capital selected behind Research.
    act(() => useGame.setState({ selection: { kind: 'city', id: city.id }, techOpen: true }));
    render(<div className="game"><Advisor /></div>);
    const inDialog = screen.getByTestId('advisor');
    expect(inDialog.closest('dialog')).toBe(dialog);
    expect(inDialog.dataset.advisorId).toBe('research');
    expect(inDialog.querySelector('.advisor-step')?.textContent?.trim()).toBeTruthy();
    expect(screen.queryByRole('button', { name: /Continue/i })).toBeNull();
    expect(useAdvisor.getState().seen).not.toContain('welcome');

    // Closing Research brings the welcome card back on turn 1, and Continue dismisses it.
    act(() => {
      dialog.remove();
      useGame.setState({ techOpen: false });
    });
    const welcome = screen.getByTestId('advisor');
    expect(welcome.dataset.advisorId).toBe('welcome');
    fireEvent.click(screen.getByRole('button', { name: /Continue/i }));
    expect(useAdvisor.getState().seen).toContain('welcome');
    expect(screen.queryByTestId('advisor')?.dataset.advisorId).not.toBe('welcome');
  } finally {
    dialog.remove();
  }
});

it('shows reachable What would it take? deals guidance when mounted with a quote-capable client and AI rival', () => {
  const rival = view.players.find((p) => p.team !== view.team && p.alive && !p.is_human)!;
  const dealView: PlayerView = {
    ...view,
    turn: 8,
    units: view.units.filter((u) => u.owner !== view.me),
    research: { ...view.research, current: view.research.available[0]?.tech ?? 'Mining' },
    cities: view.cities.map((c) => (c.owner === view.me ? { ...c, producing: { kind: 'Unit', unit: 'Warrior' } } : c)),
    diplomacy: {
      ...view.diplomacy,
      deals: true,
      commercial_partners: [rival.id],
      met: [view.team, rival.team],
      actions: [{ order: { type: 'ProposeTreaty', to: rival.team, kind: 'OpenBorders' }, effective_turn: 9, cost: 0, blocked_reason: null }],
    },
  };
  const seenBeforeDeals = ['welcome', 'report', 'howToWin', 'cities', 'mapYields', 'diplomacy', 'autoExplore', 'tileImprovements', 'productionQueue'];
  const quoteClient = Object.assign(Object.create(Object.getPrototypeOf(client)), client, {
    suggestDealGold: vi.fn(),
  });
  act(() => {
    useGame.setState({ client: quoteClient, views: [dealView], selection: null });
    useAdvisor.setState({ enabled: true, seen: seenBeforeDeals, turnSkipped: EMPTY_TURN_SCOPE, discoveryTurn: -1 });
  });
  const mounted = render(<div className="game"><Advisor /></div>);
  const card = screen.getByTestId('advisor');
  expect(card.dataset.advisorId).toBe('deals');
  expect(card.textContent).toContain('What would it take?');
  expect(card.textContent).not.toContain('Step 1 of 2');

  // Without suggestDealGold on the client (e.g. remote multiplayer), the mounted card omits it.
  const noQuoteClient = Object.assign(Object.create(Object.getPrototypeOf(client)), client, {
    suggestDealGold: undefined,
  });
  act(() => {
    useGame.setState({ client: noQuoteClient });
  });
  const withoutCap = screen.getByTestId('advisor');
  expect(withoutCap.dataset.advisorId).toBe('deals');
  expect(withoutCap.textContent).not.toContain('What would it take?');
  mounted.unmount();
});

it('names Offer Peace in mounted deals guidance for a wartime Peace-only rival', () => {
  const rival = view.players.find((p) => p.team !== view.team && p.alive && !p.is_human)!;
  const peaceView: PlayerView = {
    ...view,
    turn: 8,
    units: view.units.filter((u) => u.owner !== view.me),
    research: { ...view.research, current: view.research.available[0]?.tech ?? 'Mining' },
    cities: view.cities.map((c) => (c.owner === view.me ? { ...c, producing: { kind: 'Unit', unit: 'Warrior' } } : c)),
    diplomacy: {
      ...view.diplomacy,
      deals: true,
      met: [view.team, rival.team],
      actions: [{ order: { type: 'ProposeTreaty', to: rival.team, kind: 'Peace' }, effective_turn: 9, cost: 0, blocked_reason: null }],
    },
  };
  const seenBeforeDeals = ['welcome', 'report', 'howToWin', 'cities', 'mapYields', 'diplomacy', 'autoExplore', 'tileImprovements', 'productionQueue'];
  const quoteClient = Object.assign(Object.create(Object.getPrototypeOf(client)), client, {
    suggestDealGold: vi.fn(),
  });
  act(() => {
    useGame.setState({ client: quoteClient, views: [peaceView], selection: null });
    useAdvisor.setState({ enabled: true, seen: seenBeforeDeals, turnSkipped: EMPTY_TURN_SCOPE, discoveryTurn: -1 });
  });
  const mounted = render(<div className="game"><Advisor /></div>);
  const card = screen.getByTestId('advisor');
  expect(card.dataset.advisorId).toBe('deals');
  expect(card.textContent).toContain('Offer Peace');
  expect(card.textContent).toContain('What would it take?');
  expect(card.textContent).not.toContain('Step 1 of 2');
  mounted.unmount();
});

it('drops the old ring when the next target is a tile it cannot find on screen', () => {
  const mounted = render(<div className="game"><section className="panel vp"><footer className="rivals-foot"><button>Diplomacy</button></footer></section>
    <AdvisorRing target={{ kind: 'control', name: 'diplomacy' }} still /></div>);
  const button = screen.getByText('Diplomacy');
  vi.spyOn(button, 'getBoundingClientRect').mockReturnValue(new DOMRect(20, 300, 200, 50));
  vi.stubGlobal('innerHeight', 600);
  vi.stubGlobal('innerWidth', 1000);
  document.elementFromPoint = () => button;
  mounted.rerender(<div className="game"><section className="panel vp"><footer className="rivals-foot"><button>Diplomacy</button></footer></section>
    <AdvisorRing target={{ kind: 'control', name: 'diplomacy', value: 'again' }} still /></div>);
  expect(screen.getByTestId('advisor-ring')).toBeTruthy();
  // A camp under the sidebar: no map point for the tile, so no ring at all, not the Diplomacy one left behind.
  mounted.rerender(<div className="game"><section className="panel vp"><footer className="rivals-foot"><button>Diplomacy</button></footer></section>
    <AdvisorRing target={{ kind: 'tile', hex: { q: 34, r: 8 } }} still /></div>);
  expect(screen.queryByTestId('advisor-ring')).toBeNull();
  delete (document as { elementFromPoint?: unknown }).elementFromPoint;
});

it('rings terrain-improvement and wonder Build/Queue cards even when the AI picks a non-first tile', () => {
  const city = view.cities.find((c) => c.owner === view.me)!;
  const base = city.detail!.options[0];
  const zeroYields = { food: 0, production: 0, gold: 0, science: 0 };
  const firstMill = { q: city.pos.q + 1, r: city.pos.r };
  const secondMill = { q: city.pos.q + 2, r: city.pos.r };
  const ironMine = { q: city.pos.q, r: city.pos.r + 1 };
  const secondIronMine = { q: city.pos.q, r: city.pos.r + 2 };
  const firstBareMine = { q: city.pos.q - 1, r: city.pos.r };
  const secondBareMine = { q: city.pos.q - 2, r: city.pos.r };
  const firstWonder = { q: city.pos.q, r: city.pos.r - 1 };
  const secondWonder = { q: city.pos.q + 1, r: city.pos.r - 1 };
  const patchedCity = {
    ...city,
    detail: {
      ...city.detail!,
      options: [
        ...city.detail!.options,
        { ...base, item: { kind: 'Improvement' as const, tile: firstMill, improvement: 'LumberMill' as const }, improvement: { tile: firstMill, resource: null, gain: { ...zeroYields, production: 1 }, repair: false } },
        { ...base, item: { kind: 'Improvement' as const, tile: secondMill, improvement: 'LumberMill' as const }, improvement: { tile: secondMill, resource: null, gain: { ...zeroYields, production: 1 }, repair: false } },
        { ...base, item: { kind: 'Improvement' as const, tile: ironMine, improvement: 'Mine' as const }, improvement: { tile: ironMine, resource: 'Iron' as const, gain: { ...zeroYields, production: 2 }, repair: false } },
        { ...base, item: { kind: 'Improvement' as const, tile: secondIronMine, improvement: 'Mine' as const }, improvement: { tile: secondIronMine, resource: 'Iron' as const, gain: { ...zeroYields, production: 2 }, repair: false } },
        { ...base, item: { kind: 'Improvement' as const, tile: firstBareMine, improvement: 'Mine' as const }, improvement: { tile: firstBareMine, resource: null, gain: { ...zeroYields, production: 1 }, repair: false } },
        { ...base, item: { kind: 'Improvement' as const, tile: secondBareMine, improvement: 'Mine' as const }, improvement: { tile: secondBareMine, resource: null, gain: { ...zeroYields, production: 1 }, repair: false } },
        { ...base, item: { kind: 'Wonder' as const, tile: firstWonder, building: 'GreatLibrary' as const }, wonder: { tile: firstWonder, lost: zeroYields } },
        { ...base, item: { kind: 'Wonder' as const, tile: secondWonder, building: 'GreatLibrary' as const }, wonder: { tile: secondWonder, lost: zeroYields } },
      ],
    },
  };
  const patchedView: PlayerView = { ...view, cities: view.cities.map((c) => (c.id === city.id ? patchedCity : c)) };
  render(<CityPanel city={patchedCity} view={patchedView} />);
  const millKey = itemKey({ kind: 'Improvement', tile: secondMill, improvement: 'LumberMill' });
  const millBuild = control('build', millKey);
  expect(millBuild).toBeInstanceOf(HTMLButtonElement);
  expect(millBuild?.closest<HTMLElement>('.production-choice')?.dataset.terrainPlace).toBe('LumberMill');
  const millQueue = targetElement({ kind: 'control', name: 'queueBuild', value: millKey });
  expect(millQueue).toBeInstanceOf(HTMLButtonElement);
  expect(millQueue?.closest<HTMLElement>('.production-choice')?.dataset.terrainPlace).toBe('LumberMill');
  // Bare-hill Mine target lands on the terrain-place Mine card, not the stacked Iron Mine card.
  const bareMineKey = itemKey({ kind: 'Improvement', tile: secondBareMine, improvement: 'Mine' });
  expect(control('build', bareMineKey)?.closest<HTMLElement>('.production-choice')?.dataset.terrainPlace).toBe('Mine');
  // Both tiles of a stacked resource Mine hit the stacked Iron Mine card, never the bare-hill Mine card.
  const ironMineKey = itemKey({ kind: 'Improvement', tile: ironMine, improvement: 'Mine' });
  const secondIronMineKey = itemKey({ kind: 'Improvement', tile: secondIronMine, improvement: 'Mine' });
  expect(control('build', ironMineKey)?.closest<HTMLElement>('.production-choice')?.dataset.terrainPlace).toBeUndefined();
  expect(control('build', ironMineKey)?.closest<HTMLElement>('.production-choice')?.dataset.resourceStack).toBe('Mine:Iron');
  expect(control('build', secondIronMineKey)?.closest<HTMLElement>('.production-choice')?.dataset.terrainPlace).toBeUndefined();
  expect(control('build', secondIronMineKey)?.closest<HTMLElement>('.production-choice')?.dataset.resourceStack).toBe('Mine:Iron');
  // World wonder target for a non-first site tile lands on the Great Library card.
  const wonderKey = itemKey({ kind: 'Wonder', tile: secondWonder, building: 'GreatLibrary' });
  const wonderBuild = control('build', wonderKey);
  expect(wonderBuild).toBeInstanceOf(HTMLButtonElement);
  expect(wonderBuild?.closest<HTMLElement>('.production-choice')?.classList.contains('wonder-site')).toBe(true);
  expect(targetElement({ kind: 'control', name: 'queueBuild', value: wonderKey })).toBeInstanceOf(HTMLButtonElement);
});

it('hides discovery lessons during unrelated wonder placement', () => {
  const city = view.cities.find((c) => c.owner === view.me)!;
  const base = city.detail!.options[0];
  const zeroYields = { food: 0, production: 0, gold: 0, science: 0 };
  const millTile = { q: city.pos.q + 1, r: city.pos.r };
  const patchedCity = {
    ...city,
    detail: {
      ...city.detail!,
      producing: null,
      options: [
        { ...base, item: { kind: 'Improvement' as const, tile: millTile, improvement: 'LumberMill' as const }, turns: 3, resource_blocker: null, improvement: { tile: millTile, resource: null, gain: { ...zeroYields, production: 1 }, repair: false } },
        ...city.detail!.options,
      ],
    },
  };
  const patchedView: PlayerView = { ...view, turn: 5, cities: view.cities.map((c) => (c.id === city.id ? patchedCity : c)) };
  act(() => {
    useGame.setState({
      views: [patchedView],
      selection: { kind: 'city', id: city.id },
      place: null,
    });
    useAdvisor.setState({ enabled: true, seen: ['welcome', 'report', 'howToWin'], turnSkipped: EMPTY_TURN_SCOPE, discoveryTurn: -1 });
  });
  render(<div className="game"><section data-testid="city-placement" /><Advisor /></div>);
  const card = screen.getByTestId('advisor');
  expect(card.dataset.advisorId).toBe('tileImprovements');
  expect(card.textContent).not.toContain('Step 2 of 2');
  // Active wonder placement hides unrelated discovery lessons cleanly.
  act(() => useGame.setState({ place: { city: city.id, building: 'GreatLibrary', intent: 'build', pick: null } }));
  expect(screen.queryByTestId('advisor')).toBeNull();
});

it('skips the welcome card on a touch screen, marks welcome seen, and carries the pan/zoom line on the first live step', () => {
  vi.stubGlobal('matchMedia', (q: string) => ({ matches: q.includes('coarse'), addEventListener: () => {}, removeEventListener: () => {} }));
  render(<div className="game"><Advisor /></div>);
  const card = screen.getByTestId('advisor');
  expect(card.dataset.advisorId).not.toBe('welcome');
  expect(card.textContent).toContain('Drag to move the map. Pinch to zoom.');
  expect(useAdvisor.getState().seen).toContain('welcome');
});

it("on the desktop frame the ring lands on the strip's faces, and a control inside the Victory race is one click further", () => {
  const faces = document.body.appendChild(document.createElement('div'));
  faces.className = 'd-faces';
  faces.setAttribute('data-advisor-target', 'race');
  const control = (name: string, value?: string) => ({ kind: 'control', name, value } as Parameters<typeof targetElement>[0]);
  const says = (name: string, instruction: string, value?: string) => stepInstruction({ instruction, target: control(name, value) }, targetElement(control(name, value)));
  for (const name of ['race', 'diplomacy', 'coalition', 'rivalRow']) expect(targetElement(control(name, '1'))).toBe(faces);
  // The race itself is the faces: the line stays as it is.
  expect(says('race', 'Click the Victory race to see who leads.')).toBe('Click the Victory race to see who leads.');
  // What lives inside the race is reached through them.
  expect(says('rivalRow', 'Click Rome in the leader ribbon to open Diplomacy.', '1')).toBe('Click the faces at the top right. Click Rome in the leader ribbon to open Diplomacy.');
  expect(says('coalition', 'Open the Victory race, then tap Join the coalition.')).toBe('Tap the faces at the top right. Open the Victory race, then tap Join the coalition.');
  faces.remove();
});

it('stands down while your fights play one at a time, and returns after Skip or once they are over (#2097)', async () => {
  useAdvisor.setState({ seen: ['welcome', 'report', 'howToWin'], tips: {} });
  act(() => useGame.setState({ views: [{ ...view, turn: 30, economy: { ...view.economy, gold: 400 }, stockpiles: [] }] }));
  const mine = view.units.find((u) => u.owner === view.me)!;
  const rival = view.players.find((p) => p.team !== view.team)!;
  const fight = [{ type: 'Battle', attacker: 9001, attacker_owner: rival.id, defender: { kind: 'Unit', unit: mine.id, owner: view.me, unit_kind: mine.kind }, at: mine.pos,
    damage_to_attacker: 0, damage_to_defender: 10, attacker_hp_after: 100, defender_hp_after: 90, ranged: true, air_strike: true, meeting: false }] as unknown as Event[];
  const playing = (ago: number) => {
    const plan = buildCombatPlan(fight, view, view, { queue: true })!;
    act(() => useGame.setState({ anim: { start: performance.now() - ago, duration: 0, rate: 1, paths: new Map(), plan, moments: null } }));
    return plan;
  };
  render(<Advisor />);
  expect(screen.getByTestId('advisor')).toBeTruthy();
  playing(0);
  expect(screen.queryByTestId('advisor')).toBeNull();
  act(() => useGame.getState().skipFights());
  expect(screen.getByTestId('advisor')).toBeTruthy();
  // A queue already over when it is seen: the card comes back as soon as its timer fires.
  const plan = playing(0);
  expect(screen.queryByTestId('advisor')).toBeNull();
  act(() => useGame.setState({ anim: { ...useGame.getState().anim!, start: performance.now() - plan.queue!.end - 10 } }));
  await act(() => new Promise((r) => setTimeout(r, 20)));
  expect(screen.getByTestId('advisor')).toBeTruthy();
});

it('rings a tile only where the map itself is on top', () => {
  document.body.innerHTML = '<canvas id="map" class="map-canvas" data-game-map></canvas><div class="map-touch-card"><button id="b">Move</button></div>';
  const at = (id: string) => document.getElementById(id);
  expect(onMapSurface(at('map'))).toBe(true);
  expect(onMapSurface(at('b'))).toBe(false);
  expect(onMapSurface(null)).toBe(false);
  document.body.innerHTML = '';
});

it('steps aside while it would cover the card of a tapped tile, but not for a site card', async () => {
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
    return this.classList.contains('advisor-card') ? new DOMRect(innerWidth / 2 - 170, parseFloat((this as HTMLElement).style.top) || 76, 340, 180)
      : this.classList.contains('map-touch-card') ? new DOMRect(innerWidth / 2 - 160, 72, 320, 210) : new DOMRect(0, 0, 0, 0);
  });
  const stage = (card?: 'tile' | 'site') => <div className="game"><Advisor />{card && <div className="map-touch-card" data-settlement={card === 'site'} />}</div>;
  const { rerender } = render(stage());
  const aside = () => screen.getByTestId('advisor').classList.contains('aside');
  for (const [card, steps] of [['tile', true], [undefined, false], ['site', false]] as const) {
    rerender(stage(card));
    await vi.waitFor(() => expect(aside()).toBe(steps));
  }
});

it('says which tile he asks for, and moves on to the next step once it is selected', () => {
  const scout = view.units.find((u) => u.owner === view.me && u.kind === 'Scout')!;
  view.units = view.units.filter((u) => u.owner !== view.me || u === scout);
  view.cities = [];
  useAdvisor.setState({ seen: ['welcome', 'report', 'howToWin'] });
  render(<Advisor />);
  expect(useAdvisor.getState().tileTarget).toEqual(scout.pos);
  act(() => useGame.setState({ selection: { kind: 'unit', id: scout.id } }));
  expect(useAdvisor.getState().tileTarget).not.toEqual(scout.pos);
});

it('on a touch screen, a second step over a panel is cut to the step and a way to the reason, afresh for each step and pointer', async () => {
  let touch = true, room = false;
  const listeners = new Set<() => void>();
  vi.stubGlobal('matchMedia', () => ({ get matches() { return touch; }, addEventListener: (_: string, f: () => void) => listeners.add(f), removeEventListener: (_: string, f: () => void) => listeners.delete(f) }));
  const scout = view.units.find((u) => u.owner === view.me && u.kind === 'Scout')!;
  view.units = view.units.filter((u) => u.owner !== view.me || u === scout);
  view.cities = [];
  useAdvisor.setState({ seen: ['welcome', 'report', 'howToWin'] });
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
    return this.classList.contains('advisor-card') ? new DOMRect(innerWidth / 2 - 170, 76, 340, 280) : this.classList.contains('unit-panel') && !room ? new DOMRect(0, 60, innerWidth, 300) : new DOMRect();
  });
  const select = (on: boolean) => act(() => useGame.setState({ selection: on ? { kind: 'unit', id: scout.id } : null }));
  const settle = () => act(() => new Promise((r) => setTimeout(r, 400))), brief = () => screen.getByTestId('advisor').classList.contains('brief');
  const why = () => screen.queryByRole('button', { name: 'Why?', hidden: true });
  // The lesson starts at its second step: the player never saw the first.
  select(true);
  render(<div className="game"><div className="unit-panel" /><Advisor /></div>);
  await settle();
  expect(screen.getByTestId('advisor').textContent).toContain('Step 2 of 2');
  expect(brief()).toBe(true);
  fireEvent.click(why()!);
  await settle();
  expect([brief(), why()!.getAttribute('aria-expanded')]).toEqual([false, 'true']);
  fireEvent.click(why()!);
  expect(brief()).toBe(true);
  // The same step again, now with room for the whole card.
  select(false); room = true;
  await settle();
  expect(brief()).toBe(false);
  select(true);
  await settle();
  expect([brief(), why()]).toEqual([false, null]);
  // Without room again, then with a mouse, and back.
  room = false;
  await settle();
  expect(brief()).toBe(true);
  for (const on of [false, true]) {
    touch = on;
    act(() => listeners.forEach((f) => f()));
    await settle();
    expect([brief(), !!why()]).toEqual([on, on]);
  }
});

it.each([
  ['keeps the card off the tile an open site card describes', 40, false],
  ['keeps the card off the selected tile when it cannot also clear the described one', 2000, true],
])('%s', async (_, radius, select) => {
  const inspected = { q: 40, r: 40 }, unit = view.units.find((u) => u.owner === view.me)!, small = { x: innerWidth / 2, y: 150, radius: 40 };
  const same = (a: { q: number; r: number }, b: { q: number; r: number }) => a.q === b.q && a.r === b.r;
  setMapProjector((h) => same(h, inspected) ? { ...small, radius } : select && same(h, unit.pos) ? small : null);
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
    return this.classList.contains('advisor-card') ? new DOMRect(innerWidth / 2 - 170, parseFloat((this as HTMLElement).style.top) || 76, 340, 180) : new DOMRect(0, 0, 0, 0);
  });
  try {
    act(() => { setTouchInfo({ hex: inspected, context: true, placement: 'top' }); if (select) useGame.setState({ selection: { kind: 'unit', id: unit.id } }); });
    render(<Advisor />);
    await vi.waitFor(() => {
      const card = screen.getByTestId('advisor').getBoundingClientRect();
      expect(card.top >= small.y + small.radius || card.bottom <= small.y - small.radius).toBe(true);
    });
  } finally { act(() => setTouchInfo(null)); setMapProjector(null); }
});

it('knows the 3D map is learned once its view was moved and put back, or moved unasked', () => {
  const learned = () => useAdvisor.getState().seen.includes('tableView');
  const moved = { lean: 60, turn: 30 };
  try {
    act(() => useStance.setState({ stance: NORMAL }));
    render(<Advisor />);
    // The lesson is up: moving the view leads to Reset view, and only that ends it.
    act(() => useAdvisor.setState({ showing: 'tableView' }));
    act(() => useStance.setState({ held: NORMAL }));
    act(() => setStance(moved));
    act(() => useStance.setState({ held: undefined }));
    expect(learned()).toBe(false);
    act(() => setStance(NORMAL));
    expect(learned()).toBe(true);
    act(() => useAdvisor.setState({ seen: [], showing: null }));
    act(() => setStance(moved));
    expect(learned()).toBe(true);
  } finally { act(() => useStance.setState({ stance: null, held: undefined })); }
});

it('lays the ring along the tile on the 3D table, and leaves it upright in 2D', async () => {
  document.body.insertAdjacentHTML('afterbegin', '<canvas class="map-canvas" data-game-map></canvas>');
  const map = document.querySelector('[data-game-map]')!;
  vi.spyOn(map, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 0, 1000, 600));
  vi.spyOn(document, 'elementFromPoint').mockReturnValue(map);
  let corners: { x: number; y: number }[] | undefined;
  setMapProjector(() => ({ x: 100, y: 100, radius: 40, corners }));
  const ring = () => screen.getByTestId('advisor-ring'), shape = () => ring().querySelector('polygon')!.getAttribute('points');
  try {
    render(<AdvisorRing target={{ kind: 'tile', hex: { q: 3, r: 3 } }} still />);
    expect(shape()).toBe('50,3 97,26 97,74 50,97 3,74 3,26');
    expect([ring().style.left, ring().style.width]).toEqual(['56px', '88px']);
    corners = [[100, 80], [140, 90], [140, 105], [100, 115], [60, 105], [60, 90]].map(([x, y]) => ({ x, y }));
    await vi.waitFor(() => expect(shape()).toBe('40.0,0.0 80.0,10.0 80.0,25.0 40.0,35.0 0.0,25.0 0.0,10.0'));
    expect([ring().style.left, ring().style.top, ring().style.width, ring().style.height]).toEqual(['60px', '80px', '80px', '35px']);
    // Turned within the same box: the ring turns too.
    corners = [[110, 80], [140, 95], [130, 110], [90, 115], [60, 100], [70, 85]].map(([x, y]) => ({ x, y }));
    await vi.waitFor(() => expect(shape()).toBe('50.0,0.0 80.0,15.0 70.0,30.0 30.0,35.0 0.0,20.0 10.0,5.0'));
  } finally { setMapProjector(null); }
});

it.each(['left alone', 'taken between frames', 'already pressed', 'turned with a button'])('brings a tile out from behind a panel unless the player took the map: %s (#4834)', (map) => {
  document.body.insertAdjacentHTML('afterbegin', '<canvas class="map-canvas" data-game-map></canvas>');
  const canvas = document.querySelector('[data-game-map]')!;
  vi.spyOn(canvas, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 0, 1000, 600));
  // A panel stands over the tile.
  vi.spyOn(document, 'elementFromPoint').mockReturnValue(document.body);
  setMapProjector(() => ({ x: 100, y: 100, radius: 40 }));
  let pressed = map === 'already pressed';
  const unregister = registerMapCamera({ viewport: () => ({ x: 0, y: 0, zoom: 1, w: 1000, h: 600 }), center: () => {}, wholeMap: () => {}, pressed: () => pressed });
  const frames: FrameRequestCallback[] = [];
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((cb) => frames.push(cb));
  let now = 1000;
  vi.spyOn(performance, 'now').mockImplementation(() => now);
  const jumpTo = vi.fn(), frame = (at: number) => act(() => { now = 1000 + at; frames.splice(0).forEach((cb) => cb(now)); });
  try {
    act(() => { useGame.setState({ jumpTo }); useStance.setState({ stance: NORMAL }); });
    render(<><TableControls /><AdvisorRing target={{ kind: 'tile', hex: { q: 3, r: 3 } }} still /></>);
    frame(300);
    pressed = false;
    if (map === 'taken between frames') noteMapTaken();
    if (map === 'turned with a button') fireEvent.click(screen.getByRole('button', { name: 'Turn left' }));
    for (const at of [600, 900, 1200, 2000]) frame(at);
    expect(jumpTo).toHaveBeenCalledTimes(map === 'left alone' ? 1 : 0);
  } finally { canvas.remove(); unregister(); setMapProjector(null); act(() => useStance.setState({ stance: null })); }
});

it('models floating card placement explicitly and clears dialogRect when leaving in-dialog', async () => {
  expect(derivePlacementMode({ hidden: true, hasSuggestion: true, hasModal: true, inPlacement: false })).toBe('hidden');
  expect(derivePlacementMode({ hidden: false, hasSuggestion: false, hasModal: true, inPlacement: false })).toBe('hidden');
  expect(derivePlacementMode({ hidden: false, hasSuggestion: true, hasModal: true, inPlacement: true })).toBe('in-dialog');
  expect(derivePlacementMode({ hidden: false, hasSuggestion: true, hasModal: false, inPlacement: true })).toBe('in-placement');
  expect(derivePlacementMode({ hidden: false, hasSuggestion: true, hasModal: false, inPlacement: false })).toBe('desktop');
  expect(placementStyle(initialPlacement('hidden'), 600)).toBeUndefined();
  expect(placementStyle({ kind: 'in-dialog', rect: { left: 100, bottom: 520, width: 800 } }, 600)).toEqual({ left: 100, bottom: 80, width: 800 });
  expect(placementStyle({ kind: 'in-placement', rect: { left: 40, top: 180, width: 320 } }, 600)).toEqual({ left: 40, top: 180, bottom: 'auto', width: 320 });
  expect(placementStyle({ kind: 'desktop', top: 210, left: 400 }, 600)).toEqual({ top: 210, bottom: 'auto', left: 400, transform: 'translateX(-50%)' });
  expect(placementEqual({ kind: 'desktop', top: 210, left: null }, { kind: 'desktop', top: 210, left: null })).toBe(true);
  expect(placementEqual({ kind: 'desktop', top: 210, left: null }, { kind: 'in-dialog', rect: null })).toBe(false);

  const dialog = document.createElement('dialog');
  dialog.className = 'tech-modal research-takeover';
  dialog.setAttribute('open', '');
  vi.spyOn(dialog, 'getBoundingClientRect').mockReturnValue(new DOMRect(80, 40, 840, 500));
  document.body.appendChild(dialog);
  vi.stubGlobal('innerWidth', 1000);
  vi.stubGlobal('innerHeight', 600);
  try {
    act(() => useGame.setState({ techOpen: true }));
    render(<div className="game"><Advisor /></div>);
    await vi.waitFor(() => {
      const card = screen.getByTestId('advisor');
      expect(card.classList.contains('in-dialog')).toBe(true);
      expect(card.style.width).toBe('840px');
      expect(card.style.bottom).toBe('60px');
    });
    // Closing the dialog immediately drops dialogRect geometry instead of carrying stale width/bottom onto desktop.
    act(() => {
      dialog.remove();
      useGame.setState({ techOpen: false });
    });
    const desktopCard = screen.getByTestId('advisor');
    expect(desktopCard.classList.contains('in-dialog')).toBe(false);
    expect(desktopCard.style.width).toBe('');
    expect(desktopCard.style.bottom).not.toBe('60px');
  } finally {
    dialog.remove();
  }
});

it.each([['at the top', 180, null], ['below the unit, when it is too tall for the room above', 290, { x: 640, y: 360, radius: 30 }]])('stands between an open unit and the wide panel of the Empire view, not over the names in it: %s (#5111)', (_, height, at) => {
  vi.stubGlobal('innerWidth', 1280);
  vi.stubGlobal('innerHeight', 720);
  const frames: FrameRequestCallback[] = [], unit = view.units.find((u) => u.owner === view.me)!, was = useGame.getState().selection;
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((cb) => frames.push(cb));
  setMapProjector(() => at);
  const boxes = { '.unit-panel': new DOMRect(16, 76, 320, 500), '.empire-panel': new DOMRect(720, 0, 560, 720) };
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    const box = Object.entries(boxes).find(([s]) => this.matches(s));
    if (box) return box[1];
    if (this.matches('.advisor-card')) return new DOMRect((parseFloat(this.style.left) || 640) - 170, parseFloat(this.style.top) || 76, 340, height);
    return new DOMRect();
  });
  try {
    useGame.setState({ selection: { kind: 'unit', id: unit.id } });
    render(<div className="game"><div className="unit-panel" /><aside className="empire-panel" /><Advisor /></div>);
    for (let i = 0; i < 5; i++) act(() => frames.splice(0).forEach((cb) => cb(performance.now())));
    const card = screen.getByTestId('advisor').getBoundingClientRect();
    if (at) expect(card.top).toBeGreaterThan(at.y + at.radius);
    expect([card.left >= boxes['.unit-panel'].right, card.right <= boxes['.empire-panel'].left]).toEqual([true, true]);
  } finally { setMapProjector(null); act(() => useGame.setState({ selection: was })); }
});

it('stays at the free edge when the centre would dodge a city into a panel (#3896)', () => {
  vi.stubGlobal('innerWidth', 720);
  vi.stubGlobal('innerHeight', 600);
  const frames: FrameRequestCallback[] = [];
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((cb) => frames.push(cb));
  const city = view.cities.find((c) => c.owner === view.me)!;
  const cities = [[154, 192], [360, 255], [595, 186]].map(([x, y], q) => ({
    ...city, id: q, pos: { q, r: 0 }, point: { x, y, radius: 100 / 2.6 },
  }));
  setMapProjector(({ q }) => cities[q]?.point ?? null);
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    if (this.matches('.leader-ribbon')) return new DOMRect(407, 76, 297, 86);
    if (this.matches('.ms-side')) return new DOMRect(455, 414, 249, 178);
    if (this.matches('.minimap')) return new DOMRect(16, 76, 100, 50);
    if (this.matches('.advisor-card')) return new DOMRect((parseFloat(this.style.left) || 360) - 140, parseFloat(this.style.top) || 76, 280, 151);
    return new DOMRect();
  });
  try {
    useGame.setState({ views: [{ ...view, cities }] });
    render(<div className="game"><div className="leader-ribbon" /><div className="ms-side" /><div className="minimap" /><Advisor /></div>);
    const card = screen.getByTestId('advisor');
    for (let i = 0; i < 5; i++) {
      expect(card.getBoundingClientRect()).toMatchObject({ left: 16, top: 174 });
      expect(frames.length).toBeGreaterThan(0);
      act(() => frames.splice(0).forEach((cb) => cb(performance.now())));
    }
  } finally { setMapProjector(null); }
});

it('never stands on the minimap and its map buttons, though the card then hides his figure (#4780)', () => {
  vi.stubGlobal('innerWidth', 1000);
  vi.stubGlobal('innerHeight', 600);
  // Measured on turn 1 at 1000x600 with the capital open: a bubble fits beside him only over the minimap.
  const minimap = new DOMRect(348, 421, 285, 163), layout: Record<string, DOMRect> = {
    'leader-ribbon': new DOMRect(798, 62, 186, 64), 'ms-side': new DOMRect(672, 132, 312, 74), 'hud-bottom-right': new DOMRect(736, 501, 248, 89),
    'turn-action-dock': new DOMRect(736, 501, 248, 89), 'city-panel': new DOMRect(16, 72, 320, 512), minimap, 'map-lenses': new DOMRect(354, 426, 241, 26),
  };
  const frames: FrameRequestCallback[] = [];
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((cb) => frames.push(cb));
  const bubble = (el: Element) => el.classList.contains('beside');
  HTMLElement.prototype.getAnimations = () => [];
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockImplementation(function (this: HTMLElement) { return bubble(this) ? 386 : 320; });
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockImplementation(function (this: HTMLElement) { return bubble(this) ? 187 : 233; });
  const capital = view.cities.find((c) => c.owner === view.me)!;
  setMapProjector(({ q, r }) => q === capital.pos.q && r === capital.pos.r ? { x: 500, y: 300, radius: 32 } : null);
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    const name = Object.keys(layout).find((k) => this.classList.contains(k));
    if (name) return layout[name];
    if (!this.matches('.advisor-card')) return new DOMRect();
    const width = this.offsetWidth;
    return new DOMRect((parseFloat(this.style.left) || 500) - width / 2, parseFloat(this.style.top) || 76, width, this.offsetHeight);
  });
  try {
    act(() => useAdvisor.setState({ seen: ['welcome'] }));
    act(() => useGame.setState({ selection: { kind: 'city', id: capital.id } }));
    render(<div className="game">
      <div className="leader-ribbon" /><div className="ms-side" /><div className="left-dock"><div className="city-panel" /></div>
      <div className="minimap"><div className="map-lenses" /></div><div className="hud-bottom-right"><div className="turn-action-dock" /></div>
      <Advisor />
    </div>);
    const card = screen.getByTestId('advisor');
    for (let i = 0; i < 5; i++) {
      expect(cardCovers([minimap, layout['city-panel'], layout['turn-action-dock'], layout['ms-side']], card.getBoundingClientRect())).toBe(false);
      act(() => frames.splice(0).forEach((cb) => cb(performance.now())));
    }
  } finally { setMapProjector(null); delete (HTMLElement.prototype as Partial<HTMLElement>).getAnimations; }
});

it.each([
  ['with its link', 167],
  ['without the link, whose row would push it off his side (#5279)', 320],
])('keeps his bubble clear of the ring at the widest point of its pulse (#4937), %s', (_, withLink) => {
  vi.stubGlobal('innerWidth', 1000);
  vi.stubGlobal('innerHeight', 600);
  // Measured on turn 1 at 1000x600: the ring round Granary's row pulses from 327 to 345, past the panel's edge at 336.
  const panel = new DOMRect(16, 72, 320, 512), row = new DOMRect(31, 504.7, 290, 64), pulse = new DOMRect(6.9, 494.1, 338.2, 85.2);
  const layout: Record<string, DOMRect> = {
    'leader-ribbon': new DOMRect(798, 62, 186, 64), 'hud-bottom-right': new DOMRect(736, 501, 248, 89),
    'turn-action-dock': new DOMRect(736, 501, 248, 89), 'city-panel': panel,
  };
  const frames: FrameRequestCallback[] = [];
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((cb) => frames.push(cb));
  const part = (el: Element, name: string) => el.classList.contains(name);
  HTMLElement.prototype.getAnimations = () => [];
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockImplementation(function (this: HTMLElement) { return part(this, 'slim') ? 332 : part(this, 'beside') ? 400 : 320; });
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockImplementation(function (this: HTMLElement) { return part(this, 'beside') ? part(this, 'bare') ? 167 : withLink : 233; });
  const capital = view.cities.find((c) => c.owner === view.me)!;
  setMapProjector(({ q, r }) => q === capital.pos.q && r === capital.pos.r ? { x: 500, y: 300, radius: 32 } : null);
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    const name = Object.keys(layout).find((k) => this.classList.contains(k));
    if (name) return layout[name];
    if (this.matches('.production-choice button.prod')) return row;
    if (!this.matches('.advisor-card')) return new DOMRect();
    const width = this.offsetWidth;
    return new DOMRect((parseFloat(this.style.left) || 500) - width / 2, parseFloat(this.style.top) || 76, width, this.offsetHeight);
  });
  try {
    act(() => useAdvisor.setState({ seen: ['welcome'] }));
    act(() => useGame.setState({ selection: { kind: 'city', id: capital.id } }));
    render(<div className="game">
      <div className="leader-ribbon" /><div className="left-dock"><CityPanel city={capital} view={view} /></div>
      <div className="hud-bottom-right"><div className="turn-action-dock" /></div>
      <Advisor />
    </div>);
    const card = screen.getByTestId('advisor');
    for (let i = 0; i < 5; i++) act(() => frames.splice(0).forEach((cb) => cb(performance.now())));
    expect(card.classList.contains('beside')).toBe(true);
    expect(card.classList.contains('bare')).toBe(withLink > 167);
    expect(cardCovers([pulse, panel], card.getBoundingClientRect())).toBe(false);
  } finally { setMapProjector(null); delete (HTMLElement.prototype as Partial<HTMLElement>).getAnimations; }
});

it.each([
  ['recording state', new DOMRect(328, 58, 150, 32)],
  ['question', new DOMRect(347, 58, 90, 338)],
])('keeps the welcome card off the Live game feedback %s in a narrow window with no clear place (#4822)', (_, pill) => {
  vi.stubGlobal('innerWidth', 720);
  vi.stubGlobal('innerHeight', 600);
  // Measured on turn 1 at 720x600 with the capital open.
  const layout: Record<string, DOMRect> = {
    'lf-pill': pill, 'leader-ribbon': new DOMRect(528, 62, 176, 64), 'ms-side': new DOMRect(392, 132, 312, 74), 'turn-action-dock': new DOMRect(480, 496, 224, 94),
    'city-panel': new DOMRect(16, 72, 320, 337), minimap: new DOMRect(16, 421, 285, 163), 'map-lenses': new DOMRect(22, 426, 241, 26),
  };
  const frames: FrameRequestCallback[] = [];
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((cb) => frames.push(cb));
  const capital = view.cities.find((c) => c.owner === view.me)!;
  setMapProjector(({ q, r }) => q === capital.pos.q && r === capital.pos.r ? { x: 420, y: 310, radius: 32 } : null);
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    const name = Object.keys(layout).find((k) => this.classList.contains(k));
    if (name) return layout[name];
    if (!this.matches('.advisor-card')) return new DOMRect();
    return new DOMRect((parseFloat(this.style.left) || 360) - 140, parseFloat(this.style.top) || 76, 280, 252);
  });
  try {
    act(() => useGame.setState({ selection: { kind: 'city', id: capital.id } }));
    render(<div className="game">
      <div className="lf-pill" /><div className="leader-ribbon" /><div className="ms-side" /><div className="left-dock"><div className="city-panel" /></div>
      <div className="minimap"><div className="map-lenses" /></div><div className="turn-action-dock" /><Advisor />
    </div>);
    const card = screen.getByTestId('advisor');
    expect(card.dataset.advisorId).toBe('welcome');
    for (let i = 0; i < 5; i++) {
      expect(cardCovers([pill], card.getBoundingClientRect())).toBe(false);
      act(() => frames.splice(0).forEach((cb) => cb(performance.now())));
    }
  } finally { setMapProjector(null); }
});

it('never clears an open map legend by covering the tile the step is about (#4822)', () => {
  vi.stubGlobal('innerWidth', 720);
  vi.stubGlobal('innerHeight', 600);
  const layout: Record<string, DOMRect> = {
    'lens-legend': new DOMRect(16, 232, 336, 184), 'map-lenses': new DOMRect(22, 426, 241, 26), minimap: new DOMRect(16, 421, 285, 163),
    'leader-ribbon': new DOMRect(528, 62, 176, 64), 'ms-side': new DOMRect(392, 132, 312, 74), 'turn-action-dock': new DOMRect(480, 496, 224, 94),
  };
  const frames: FrameRequestCallback[] = [];
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((cb) => frames.push(cb));
  setMapProjector(() => ({ x: 560, y: 310, radius: 32 }));
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    const name = Object.keys(layout).find((k) => this.classList.contains(k));
    if (name) return layout[name];
    if (!this.matches('.advisor-card')) return new DOMRect();
    return new DOMRect((parseFloat(this.style.left) || 360) - 140, parseFloat(this.style.top) || 76, 280, 252);
  });
  try {
    const scout = view.units.find((u) => u.owner === view.me && u.kind === 'Scout')!;
    act(() => useAdvisor.setState({ seen: ['welcome'] }));
    act(() => useGame.setState({ selection: { kind: 'unit', id: scout.id } }));
    render(<div className="game">
      <div className="leader-ribbon" /><div className="ms-side" /><div className="minimap"><div className="map-lenses" data-docked="true"><div className="lens-legend" /></div></div>
      <div className="turn-action-dock" /><Advisor />
    </div>);
    const card = screen.getByTestId('advisor');
    expect(useAdvisor.getState().tileTarget).not.toBeNull();
    for (let i = 0; i < 5; i++) {
      expect(cardCovers([new DOMRect(528, 278, 64, 64)], card.getBoundingClientRect())).toBe(false);
      act(() => frames.splice(0).forEach((cb) => cb(performance.now())));
    }
  } finally { setMapProjector(null); }
});

it('dodges on desktop without restarting the RAF loop', () => {
  vi.stubGlobal('innerWidth', 1000);
  vi.stubGlobal('innerHeight', 600);
  const rafCallbacks: FrameRequestCallback[] = [];
  let nextId = 1;
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((cb) => {
    rafCallbacks.push(cb);
    return nextId++;
  });
  const caf = vi.spyOn(window, 'cancelAnimationFrame').mockImplementation(() => {});
  const unit = view.units.find((u) => u.owner === view.me)!;
  let blockerY = 140;
  setMapProjector((hex) => (hex.q === unit.pos.q && hex.r === unit.pos.r ? { x: 500, y: blockerY, radius: 40 } : null));
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
    if (this.classList.contains('advisor-card')) {
      const top = parseFloat((this as HTMLElement).style.top) || 76;
      return new DOMRect(330, top, 340, 140);
    }
    return new DOMRect(0, 0, 0, 0);
  });
  try {
    act(() => {
      useAdvisor.setState({ enabled: true, seen: ['welcome'], turnSkipped: EMPTY_TURN_SCOPE });
      useGame.setState({ selection: { kind: 'unit', id: unit.id } });
    });
    render(<div className="game"><Advisor /></div>);
    const cancelsBeforeDodge = caf.mock.calls.length;
    // Card dodges the selected unit tile on desktop: top changes, but the placement effect does NOT tear down/restart RAF.
    expect(screen.getByTestId('advisor').style.top).not.toBe('');
    blockerY = 260;
    act(() => {
      const batch = rafCallbacks.splice(0);
      for (const cb of batch) cb(performance.now());
    });
    expect(caf.mock.calls.length).toBe(cancelsBeforeDodge);
  } finally {
    setMapProjector(null);
  }
});

it('preserves occupation lock start across Continue (fresh client, same campaign) and clears per-game history when switching games on the same turn', async () => {
  expect(advisorGameKey({ kind: 'wasm' }, 'camp-1')).toBe('campaign:camp-1');
  expect(advisorGameKey({ kind: 'remote', gameId: 'online-1' }, 'camp-1')).toBe('online:online-1');
  expect(advisorGameKey({ kind: 'remote', gameId: null }, 'camp-1')).toBeNull();

  const city = view.cities.find((c) => c.owner === view.me)!;
  const unit = view.units.find((u) => u.owner === view.me && u.military)!;
  const rival = view.players.find((p) => p.team !== view.team)!;
  const lockedView = (turn: number): PlayerView => ({
    ...view,
    turn,
    diplomacy: {
      ...view.diplomacy,
      relations: [{ ...view.diplomacy.relations[0], a: view.team, b: rival.team, state: 'War' as const, declarers: [view.team] }],
    },
    units: view.units.map((u) => (u.id === unit.id ? { ...u, pos: city.pos, occupation_lock: rival.id } : u)),
  });
  const lockKey = `${unit.id}:${rival.id}`;

  act(() => {
    useAdvisor.setState({ enabled: true, seen: ['welcome', 'report', 'howToWin', 'garrisonLock'], locks: {}, tips: {}, turnSkipped: EMPTY_TURN_SCOPE, discoveryTurn: -1, gameKey: null, lastObservedTurn: null });
    useGame.setState({ views: [lockedView(10)] });
  });
  render(<div className="game"><Advisor /></div>);
  expect(useAdvisor.getState().locks).toEqual({ [lockKey]: 10 });

  // Continue creates a fresh client for the same local campaign on turn 19: lock start must remain 10, not reset to 19.
  const resumedClient = new FixtureClient();
  await resumedClient.newGame(await resumedClient.standardSetup('4545', 'Athens', 'India', 'Ada', 'Bo'));
  act(() => {
    useGame.setState({ client: resumedClient, views: [lockedView(19)], orders: [[]], errors: [[]], ready: [false] });
  });
  expect(useAdvisor.getState().locks).toEqual({ [lockKey]: 10 });
  expect(screen.queryByTestId('advisor')?.dataset.advisorId).not.toBe(`tip:garrison:${rival.id}`);

  // Turn 20 hits the 10-turn threshold for "Free your army".
  act(() => {
    useGame.setState({ views: [lockedView(20)] });
  });
  expect(screen.getByTestId('advisor').dataset.advisorId).toBe(`tip:garrison:${rival.id}`);
  expect(screen.getByTestId('advisor').textContent).toContain('Free your army');

  // Switching to a different online game on the SAME turn (turn 20 -> turn 20) clears tips, discoveryTurn, and turn skips.
  const onlineA = Object.assign(Object.create(Object.getPrototypeOf(client)), client, { kind: 'remote' as const, gameId: 'game-a' });
  const onlineB = Object.assign(Object.create(Object.getPrototypeOf(client)), client, { kind: 'remote' as const, gameId: 'game-b' });
  act(() => {
    useGame.setState({ client: onlineA, views: [{ ...view, turn: 20 }], net: { ...useGame.getState().net, conn: 'open' } as never });
  });
  act(() => {
    useAdvisor.getState().noteTip('gold', 20);
    useAdvisor.getState().markSeen('cities', 20);
    useAdvisor.getState().skip('tip:gold', 20);
  });
  expect(useAdvisor.getState().tips).toEqual({ gold: 20, '#gold': 1 });
  expect(useAdvisor.getState().discoveryTurn).toBe(20);

  act(() => {
    useGame.setState({ client: onlineB, views: [{ ...view, turn: 20 }] });
  });
  expect(useAdvisor.getState().gameKey).toBe('online:game-b');
  expect(useAdvisor.getState().tips).toEqual({});
  expect(useAdvisor.getState().discoveryTurn).toBe(-1);
  expect(useAdvisor.getState().turnSkipped).toEqual(EMPTY_TURN_SCOPE);

  // Switching directly from game A (turn 19, locked since turn 10) to game B (turn 20, newly locked) must NOT derive or log a stale garrison tip into B.
  act(() => {
    useAdvisor.setState({ locks: { [lockKey]: 10 }, tips: {}, gameKey: 'online:game-a', lastObservedTurn: 19, discoveryTurn: -1, turnSkipped: EMPTY_TURN_SCOPE });
    useGame.setState({ client: onlineA, views: [lockedView(19)], orders: [[]], errors: [[]], ready: [true] });
  });
  expect(useAdvisor.getState().locks).toEqual({ [lockKey]: 10 });
  expect(useAdvisor.getState().tips).toEqual({});

  act(() => {
    useGame.setState({ client: onlineB, views: [lockedView(20)], orders: [[]], errors: [[]], ready: [false] });
  });
  expect(useAdvisor.getState().gameKey).toBe('online:game-b');
  expect(useAdvisor.getState().locks).toEqual({ [lockKey]: 20 });
  expect(screen.queryByTestId('advisor')?.dataset.advisorId).not.toBe(`tip:garrison:${rival.id}`);
  expect(useAdvisor.getState().tips).toEqual({});
  expect(readAdvisorPreferences().tips).toEqual({});
});

it('establishes the new game scope before recording restored orders so same-turn edits do not double-count practice or show a second discovery lesson', () => {
  const city = view.cities.find((c) => c.owner === view.me)!;
  const mover = view.units.find((u) => u.owner === view.me && u.kind !== 'Settler')!;
  const scout = view.units.find((u) => u.owner === view.me && u.kind === 'Scout');
  const [stepA, stepB] = neighbors(mover.pos);
  const onlineA = Object.assign(Object.create(Object.getPrototypeOf(client)), client, { kind: 'remote' as const, gameId: 'restore-a' });
  const onlineB = Object.assign(Object.create(Object.getPrototypeOf(client)), client, { kind: 'remote' as const, gameId: 'restore-b' });
  const turnView: PlayerView = {
    ...view,
    turn: 12,
    cities: view.cities.map((c) => (c.id === city.id ? { ...c, producing: { kind: 'Unit', unit: 'Spearman' } } : c)),
    research: { ...view.research, current: view.research.available[0]?.tech ?? view.research.current },
  };

  act(() => {
    useAdvisor.setState({
      enabled: true,
      seen: ['welcome', 'report', 'howToWin', 'diplomacy', 'deals', 'quickTrade'],
      practice: {},
      turnPractised: EMPTY_TURN_SCOPE,
      turnSkipped: EMPTY_TURN_SCOPE,
      tips: {},
      locks: {},
      discoveryTurn: -1,
      gameKey: null,
      lastObservedTurn: null,
    });
    useGame.setState({
      client: onlineA,
      views: [turnView],
      orders: [[]],
      errors: [[]],
      ready: [false],
      selection: null,
      net: { ...useGame.getState().net, conn: 'open' } as never,
    });
  });

  render(<div className="game"><Advisor /></div>);
  expect(useAdvisor.getState().gameKey).toBe('online:restore-a');

  // Switch to game B on the same turn with restored orders containing a routine move and a newly discovered action.
  const restoredOrders = [
    { type: 'MoveUnit' as const, unit: mover.id, to: stepA! },
    { type: 'SetProvinceFocus' as const, province: 0, focus: 'Gold' as const },
  ];
  act(() => {
    useGame.setState({
      client: onlineB,
      views: [{ ...turnView }],
      orders: [restoredOrders],
      errors: [[]],
      // Opening the city would trigger the mapYields discovery lesson on turn 12 if discoveryTurn were wiped.
      selection: { kind: 'city', id: city.id },
    });
  });

  expect(useAdvisor.getState().gameKey).toBe('online:restore-b');
  expect(useAdvisor.getState().practice.move).toBe(1);
  expect(useAdvisor.getState().seen).toContain('provinceFocus');
  expect(useAdvisor.getState().discoveryTurn).toBe(12);
  expect(itemsForTurn(useAdvisor.getState().turnPractised, 12)).toContain('move');
  expect(screen.queryByTestId('advisor')?.dataset.advisorId).not.toBe('mapYields');
  if (scout) expect(screen.queryByTestId('advisor')?.dataset.advisorId).not.toBe('autoExplore');

  // Editing orders on the same turn must not count the move a second time or allow a second discovery lesson.
  act(() => {
    useGame.setState({
      orders: [[
        { type: 'MoveUnit' as const, unit: mover.id, to: stepB! },
        { type: 'SetProvinceFocus' as const, province: 0, focus: 'Gold' as const },
      ]],
    });
  });
  expect(useAdvisor.getState().practice.move).toBe(1);
  expect(useAdvisor.getState().discoveryTurn).toBe(12);
  expect(screen.queryByTestId('advisor')?.dataset.advisorId).not.toBe('mapYields');
  if (scout) expect(screen.queryByTestId('advisor')?.dataset.advisorId).not.toBe('autoExplore');
});

it('records previous-turn endTurn before restored current-turn orders when the same game advances so editing a move counts once', () => {
  const mover = view.units.find((u) => u.owner === view.me && u.kind !== 'Settler')!;
  const [stepA, stepB] = neighbors(mover.pos);
  const sameGameClient = Object.assign(Object.create(Object.getPrototypeOf(client)), client, { kind: 'remote' as const, gameId: 'advance-same' });

  act(() => {
    useAdvisor.setState({
      enabled: true,
      seen: ['welcome', 'report', 'howToWin'],
      practice: {},
      turnPractised: EMPTY_TURN_SCOPE,
      turnSkipped: EMPTY_TURN_SCOPE,
      tips: {},
      locks: {},
      discoveryTurn: -1,
      gameKey: null,
      lastObservedTurn: null,
    });
    useGame.setState({
      client: sameGameClient,
      views: [{ ...view, turn: 12 }],
      orders: [[]],
      errors: [[]],
      ready: [false],
      selection: null,
      net: { ...useGame.getState().net, conn: 'open' } as never,
    });
  });

  render(<div className="game"><Advisor /></div>);
  expect(useAdvisor.getState().gameKey).toBe('online:advance-same');

  // Advance from turn 12 to turn 13 in the same game with ready: false and a restored MoveUnit order.
  act(() => {
    useGame.setState({
      views: [{ ...view, turn: 13 }],
      orders: [[{ type: 'MoveUnit', unit: mover.id, to: stepA! }]],
      errors: [[]],
      ready: [false],
    });
  });
  expect(useAdvisor.getState().practice).toEqual({ endTurn: 1, move: 1 });
  expect(itemsForTurn(useAdvisor.getState().turnPractised, 13)).toContain('move');

  // Editing the move destination on turn 13 must not earn a second move credit.
  act(() => {
    useGame.setState({
      orders: [[{ type: 'MoveUnit', unit: mover.id, to: stepB! }]],
    });
  });
  expect(useAdvisor.getState().practice.move).toBe(1);
  expect(useAdvisor.getState().practice.endTurn).toBe(1);
});

it('changes the end-turn reason when a player pauses the online game', () => {
  const city = view.cities.find((c) => c.owner === view.me)!;
  const orders = [{ type: 'SetProduction' as const, city: city.id, item: city.detail!.options[0].item }, { type: 'SetResearch' as const, tech: view.research.available[0].tech },
    ...view.units.filter((u) => u.owner === view.me).map((u) => ({ type: 'SkipUnit' as const, unit: u.id }))];
  const remote = Object.create(client, { kind: { value: 'remote' } }) as typeof client;
  const net = { status: { mode: 'server' as const, has_game: true, turn: view.turn, seats: [], is_local: false }, seats: [], mySeat: 0, conn: 'open' as const, pausedBy: null };
  act(() => {
    useGame.setState({ client: remote, orders: [orders], net });
    useAdvisor.setState({ seen: ['welcome'] });
  });
  render(<Advisor />);
  expect(document.body.textContent).toContain('The turn ends when everyone is ready');
  act(() => useGame.setState({ net: { ...net, pausedBy: 'Bo' } }));
  expect(document.body.textContent).toContain('the turn can’t end until someone chooses Resume.');
});

it.each(['market', 'works', 'keepStock'] as const)('has taught %s once its material is open in the Empire view’s Trade section, and not for another one', (lesson) => {
  const iron = { kind: 'Iron', q: 0, buy_price: 480, sell_price: 320, can_sell: 90 }, short = lesson !== 'market';
  const turn = { ...view, turn: 12, stockpiles: short ? [stockRow('Iron', 0), stockRow('Steel', 0, { works: { standing: 1, running: 0, waits_for: 'Iron' } })] : [stockRow('Iron', 90)],
    market: [{ ...iron, news: lesson === 'keepStock' ? [{ turn: 6, from: 480, to: 490, trades: [[view.me, 10]] }] : [] }] } as PlayerView;
  act(() => {
    useAdvisor.setState({ seen: ['welcome', 'report', 'howToWin', ...DISCOVERY_IDS.filter((id) => id !== lesson)], tips: {}, discoveryTurn: -1 });
    useGame.setState({ views: [turn], orders: [[]], errors: [[]], marketDraft: null });
    useEmpirePanel.setState({ shown: true, section: 'Trade' });
  });
  const first = discoverySuggestion({ view: turn, orders: [], selection: null, humans: 1, touch: false } as never, useAdvisor.getState().seen, [], {});
  expect(first?.id).toBe(lesson);
  const shown = render(<div className="game"><Advisor /></div>);
  const learned = () => useAdvisor.getState().seen.includes(lesson);
  act(() => useGame.setState({ marketDraft: { kind: 'Coal' } }));
  expect(learned()).toBe(false);
  act(() => useGame.setState({ marketDraft: { kind: 'Iron', side: 'sell' } }));
  expect(learned()).toBe(true);
  shown.unmount();
  act(() => useEmpirePanel.setState({ shown: false, section: 'Overview' }));
});

it('hides the resting figure whenever an ordinary card stands clear of him, keeps settling/talking exceptions, and keeps him beside a bubble (#5408)', () => {
  const frames = new Map<number, FrameRequestCallback>();
  let nextFrame = 1;
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((cb) => { const id = nextFrame++; frames.set(id, cb); return id; });
  vi.spyOn(window, 'cancelAnimationFrame').mockImplementation((id) => { frames.delete(id); });
  let now = 1000;
  vi.spyOn(performance, 'now').mockImplementation(() => now);
  HTMLElement.prototype.getAnimations = () => [];
  const part = (el: Element, name: string) => el.classList.contains(name);
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockImplementation(function (this: HTMLElement) { return part(this, 'slim') ? 332 : part(this, 'beside') ? 400 : 320; });
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockImplementation(function (this: HTMLElement) { return part(this, 'beside') ? 160 : 210; });

  // 1000x600 with wide panel (like Relations -> Show names): bubble does not fit, ordinary card sits at top:76 clear of the figure at bottom-right.
  vi.stubGlobal('innerWidth', 1000);
  vi.stubGlobal('innerHeight', 600);
  let panelRect = new DOMRect(440, 0, 560, 600);
  let switchRect = new DOMRect(290, 540, 140, 44);
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    if (this.matches('.empire-panel')) return panelRect;
    if (this.matches('.empire-switch')) return switchRect;
    if (this.matches('.advisor-card')) {
      const w = this.offsetWidth;
      return new DOMRect((parseFloat(this.style.left) || innerWidth / 2) - w / 2, parseFloat(this.style.top) || 76, w, this.offsetHeight);
    }
    return new DOMRect();
  });

  const stepFrames = (advanceMs: number, count = 3) => {
    for (let i = 0; i < count; i++) {
      now += advanceMs;
      act(() => {
        const batch = [...frames.values()];
        frames.clear();
        batch.forEach((cb) => cb(now));
      });
    }
  };

  try {
    act(() => {
      useAdvisor.setState({ enabled: true, seen: ['welcome', 'report', 'howToWin'], tips: {} });
      useGame.setState({ views: [{ ...view, turn: 30, economy: { ...view.economy, gold: 400 }, stockpiles: [] }], selection: null });
    });
    const mounted = render(<div className="game"><aside className="empire-panel" /><div className="empire-switch" /><Advisor /></div>);
    // While settling, the figure stays on screen so he never vanishes between steps.
    expect(screen.getByTestId('advisor').classList.contains('settling')).toBe(true);
    expect(screen.getByTestId('advisor-figure')).toBeTruthy();

    // Once settled as an ordinary card (clear of the resting figure), the card keeps its face and the resting figure hides.
    stepFrames(80, 4);
    const card = screen.getByTestId('advisor');
    expect(card.dataset.advisorId).toBe('tip:gold');
    expect(card.classList.contains('settling')).toBe(false);
    expect(card.classList.contains('beside')).toBe(false);
    expect(card.querySelector('.advisor-seal')).toBeTruthy();
    expect(screen.queryByTestId('advisor-figure')).toBeNull();

    // Stepping from one ordinary card to another ("Not now") must not flash the resting figure while the next card settles.
    fireEvent.click(screen.getByRole('button', { name: 'Not now' }));
    const nextCard = screen.getByTestId('advisor');
    expect(nextCard.dataset.advisorId).not.toBe('tip:gold');
    expect(nextCard.classList.contains('settling')).toBe(true);
    expect(screen.queryByTestId('advisor-figure')).toBeNull();
    stepFrames(40, 1);
    expect(screen.getByTestId('advisor').classList.contains('settling')).toBe(true);
    expect(screen.queryByTestId('advisor-figure')).toBeNull();
    stepFrames(80, 4);
    expect(screen.getByTestId('advisor').classList.contains('settling')).toBe(false);
    expect(screen.getByTestId('advisor').classList.contains('beside')).toBe(false);
    expect(screen.queryByTestId('advisor-figure')).toBeNull();

    // Opening a conversation (talking exception) brings the figure back.
    act(() => useAsk.setState({ talking: 'talk' }));
    expect(screen.queryByTestId('advisor')).toBeNull();
    expect(screen.getByTestId('advisor-figure').dataset.stage).toBe('talk');

    // Closing the conversation returns to the ordinary card with no duplicate figure once settled.
    act(() => useAsk.setState({ talking: null }));
    expect(screen.getByTestId('advisor')).toBeTruthy();
    stepFrames(80, 4);
    expect(screen.queryByTestId('advisor-figure')).toBeNull();

    // Dismissing the card brings the resting figure back immediately.
    fireEvent.click(screen.getByRole('button', { name: 'Only important tips' }));
    expect(screen.queryByTestId('advisor')).toBeNull();
    expect(screen.getByTestId('advisor-figure').dataset.stage).toBe('rest');
    mounted.unmount();

    // At 1440x900 with the same wide panel, the speech bubble fits beside him: figure stays visible across steps.
    vi.stubGlobal('innerWidth', 1440);
    vi.stubGlobal('innerHeight', 900);
    panelRect = new DOMRect(880, 0, 560, 900);
    switchRect = new DOMRect(730, 840, 140, 44);
    act(() => useAdvisor.setState({ enabled: true, importantOnly: false, seen: ['welcome', 'report', 'howToWin'], turnSkipped: EMPTY_TURN_SCOPE, tips: {} }));
    const wide = render(<div className="game"><aside className="empire-panel" /><div className="empire-switch" /><Advisor /></div>);
    stepFrames(80, 4);
    const bubbleCard = screen.getByTestId('advisor');
    expect(bubbleCard.classList.contains('settling')).toBe(false);
    expect(bubbleCard.classList.contains('beside')).toBe(true);
    expect(screen.getByTestId('advisor-figure')).toBeTruthy();
    // Stepping between bubbles keeps the figure on screen while the next bubble settles.
    fireEvent.click(screen.getByRole('button', { name: /^(Got it|Not now)$/ }));
    expect(screen.getByTestId('advisor').classList.contains('settling')).toBe(true);
    expect(screen.getByTestId('advisor-figure')).toBeTruthy();
    wide.unmount();
  } finally {
    act(() => useAsk.setState({ talking: null }));
    delete (HTMLElement.prototype as Partial<HTMLElement>).getAnimations;
  }
});

it('hides the resting figure when the docked strip carries his face (#5408)', () => {
  vi.stubGlobal('innerWidth', 800);
  vi.stubGlobal('innerHeight', 600);
  const frames: FrameRequestCallback[] = [];
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((cb) => frames.push(cb));
  const unit = view.units.find((u) => u.owner === view.me)!;
  const dockRect = new DOMRect(16, 72, 320, 420);
  const layout: Record<string, DOMRect> = {
    'left-dock': dockRect,
    'unit-panel': new DOMRect(16, 72, 320, 420),
    'leader-ribbon': new DOMRect(460, 62, 324, 64),
    'ms-side': new DOMRect(460, 132, 324, 240),
    'hud-bottom-right': new DOMRect(540, 500, 244, 90),
    'turn-action-dock': new DOMRect(540, 500, 244, 90),
  };
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    if (this.matches('.left-dock')) return document.querySelector('.advisor-card.dock-foot') ? new DOMRect(16, 72, 320, 348) : dockRect;
    const key = Object.keys(layout).find((k) => this.classList.contains(k));
    if (key) return layout[key];
    if (this.matches('.advisor-card.dock-foot')) return new DOMRect(16, 428, 320, 56);
    if (this.matches('.advisor-card')) return new DOMRect(260, 76, 280, 220);
    return new DOMRect();
  });
  vi.spyOn(Element.prototype, 'scrollWidth', 'get').mockReturnValue(200);
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(240);
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockImplementation(function (this: HTMLElement) { return this.classList.contains('beside') ? 332 : 280; });
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockImplementation(function (this: HTMLElement) { return this.classList.contains('beside') ? 160 : 16; });
  try {
    act(() => {
      useAdvisor.setState({ enabled: true, seen: ['welcome', 'report', 'howToWin'], tips: {} });
      useGame.setState({ selection: { kind: 'unit', id: unit.id } });
    });
    const mounted = render(<div className="game">
      <div className="leader-ribbon" /><div className="ms-side" />
      <div className="left-dock"><div className="unit-panel" /></div>
      <div className="hud-bottom-right"><div className="turn-action-dock" /></div>
      <Advisor />
    </div>);
    for (let i = 0; i < 4; i++) act(() => { frames.splice(0).forEach((cb) => cb(performance.now())); });
    const card = screen.getByTestId('advisor');
    expect(card.classList.contains('dock-foot')).toBe(true);
    expect(card.querySelector('.advisor-seal')).toBeTruthy();
    expect(screen.queryByTestId('advisor-figure')).toBeNull();
    mounted.unmount();
  } finally {
    act(() => useGame.setState({ selection: null }));
  }
});

it('tracks camera motion during the bubble opening animation and immediately clears a newly opened city panel (#5473)', () => {
  vi.stubGlobal('innerWidth', 820);
  vi.stubGlobal('innerHeight', 1180);
  const frames = new Map<number, FrameRequestCallback>();
  let nextFrame = 1;
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((cb) => { const id = nextFrame++; frames.set(id, cb); return id; });
  vi.spyOn(window, 'cancelAnimationFrame').mockImplementation((id) => { frames.delete(id); });
  let now = 1000;
  vi.spyOn(performance, 'now').mockImplementation(() => now);
  let camX = 1100;
  const unregister = registerMapCamera({
    viewport: () => ({ x: camX, y: 1400, zoom: 0.9, w: 820, h: 1180 }),
    center: () => {},
    wholeMap: () => {},
  });
  let animating = false;
  HTMLElement.prototype.getAnimations = () => (animating ? [{} as Animation] : []);
  const part = (el: Element, name: string) => el.classList.contains(name);
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockImplementation(function (this: HTMLElement) { return part(this, 'slim') ? 332 : part(this, 'beside') ? 400 : 280; });
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockImplementation(function (this: HTMLElement) { return part(this, 'beside') ? 167 : 211; });

  const cityPanel = new DOMRect(16, 72, 320, 1092);
  let cityOpen = false;
  const layout: Record<string, DOMRect> = {
    'leader-ribbon': new DOMRect(350, 62, 454, 68),
    'hud-bottom-right': new DOMRect(572, 1088, 232, 80),
    'turn-action-dock': new DOMRect(572, 1088, 232, 80),
  };
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    if (this.classList.contains('city-panel')) return cityOpen ? cityPanel : new DOMRect();
    const key = Object.keys(layout).find((k) => this.classList.contains(k));
    if (key) return layout[key];
    if (!this.matches('.advisor-card')) return new DOMRect();
    const width = this.offsetWidth;
    return new DOMRect((parseFloat(this.style.left) || innerWidth / 2) - width / 2, parseFloat(this.style.top) || 76, width, this.offsetHeight);
  });

  const stepFrames = (advanceMs: number, count = 1) => {
    for (let i = 0; i < count; i++) {
      now += advanceMs;
      act(() => {
        const batch = [...frames.values()];
        frames.clear();
        batch.forEach((cb) => cb(now));
      });
    }
  };

  try {
    act(() => {
      useAdvisor.setState({ enabled: true, seen: ['welcome'], tips: {} });
      useGame.setState({ views: [{ ...view, turn: 117 }], selection: null });
    });
    const mounted = render(<div className="game">
      <div className="leader-ribbon" />
      <div className="left-dock"><div className="city-panel" /></div>
      <div className="hud-bottom-right"><div className="turn-action-dock" /></div>
      <Advisor />
    </div>);
    // Let the advisor settle as a slim speech bubble beside the figure (which overlaps where .city-panel will open).
    stepFrames(60, 4);
    const card = screen.getByTestId('advisor');
    expect(card.classList.contains('beside')).toBe(true);
    expect(card.classList.contains('settling')).toBe(false);
    expect(cardCovers([cityPanel], card.getBoundingClientRect())).toBe(true);

    // Part 1: Camera pans while the bubble's opening animation is active, then stops while still animating.
    // A city banner lies over the bubble's current spot; once the animation ends after >= 400 ms of camera rest,
    // panning must already be false (not restarted from animation end), so the bubble moves off the banner immediately.
    const capital = view.cities.find((c) => c.owner === view.me)!;
    const beforeRect = card.getBoundingClientRect();
    let cityOnBubble = false;
    setMapProjector(({ q, r }) => (cityOnBubble && q === capital.pos.q && r === capital.pos.r
      ? { x: beforeRect.left + beforeRect.width / 2, y: beforeRect.top + beforeRect.height / 2, radius: 32 } : null));
    animating = true;
    camX = 1238;
    stepFrames(50, 2);
    cityOnBubble = true;
    // Camera is now at rest for 450 ms while animation finishes; camera tracking must not defer to animation end.
    stepFrames(150, 3);
    animating = false;
    stepFrames(16, 2);
    expect(card.getBoundingClientRect().top).not.toBe(beforeRect.top);
    cityOnBubble = false;
    stepFrames(16, 2);

    // Part 2: City panel opens right underneath the animating bubble as a new camera glide starts.
    animating = true;
    cityOpen = true;
    camX = 1300;
    act(() => useGame.setState({ selection: { kind: 'city', id: capital.id } }));
    stepFrames(16, 2);

    // Even while the camera is still gliding and the animation flag was active, the advisor immediately leaves the city panel clear
    // without prematurely collapsing into the dock strip.
    expect(card.classList.contains('beside')).toBe(false);
    expect(card.classList.contains('dock-foot')).toBe(false);
    expect(cardCovers([cityPanel], card.getBoundingClientRect())).toBe(false);
    // And once the glide settles, it remains a full card on the free right side of the map.
    animating = false;
    stepFrames(150, 4);
    expect(card.classList.contains('settling')).toBe(false);
    expect(card.classList.contains('dock-foot')).toBe(false);
    expect(cardCovers([cityPanel], card.getBoundingClientRect())).toBe(false);
    mounted.unmount();
  } finally {
    setMapProjector(null);
    unregister();
    act(() => useGame.setState({ selection: null }));
    delete (HTMLElement.prototype as Partial<HTMLElement>).getAnimations;
  }
});

it('holds an ordinary card steady during a pan even when the centre column fits over a non-kept panel (#5473)', () => {
  vi.stubGlobal('innerWidth', 961);
  vi.stubGlobal('innerHeight', 600);
  const frames = new Map<number, FrameRequestCallback>();
  let nextFrame = 1;
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((cb) => { const id = nextFrame++; frames.set(id, cb); return id; });
  vi.spyOn(window, 'cancelAnimationFrame').mockImplementation((id) => { frames.delete(id); });
  let now = 1000;
  vi.spyOn(performance, 'now').mockImplementation(() => now);
  let camY = 1000;
  const unregister = registerMapCamera({
    viewport: () => ({ x: 1000, y: camY, zoom: 1, w: 961, h: 600 }),
    center: () => {},
    wholeMap: () => {},
  });
  // Card at centre x=340..621 overlaps the minimap (16..365, 352..584) while clearing kept panels (.leader-ribbon).
  const layout: Record<string, DOMRect> = {
    minimap: new DOMRect(16, 352, 349, 232),
    'leader-ribbon': new DOMRect(447, 62, 498, 99),
    'ms-side': new DOMRect(633, 167, 312, 112),
    'turn-action-dock': new DOMRect(697, 468, 248, 122),
    'unit-panel': new DOMRect(16, 124, 320, 216),
  };
  const capital = view.cities.find((c) => c.owner === view.me)!;
  let cityY = 250;
  setMapProjector(({ q, r }) => (q === capital.pos.q && r === capital.pos.r ? { x: 480, y: cityY, radius: 32 } : null));
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    const key = Object.keys(layout).find((k) => this.classList.contains(k));
    if (key) return layout[key];
    if (!this.matches('.advisor-card')) return new DOMRect();
    return new DOMRect((parseFloat(this.style.left) || innerWidth / 2) - 140, parseFloat(this.style.top) || 76, 281, 252);
  });

  const stepFrames = (advanceMs: number, count = 1) => {
    for (let i = 0; i < count; i++) {
      now += advanceMs;
      act(() => {
        const batch = [...frames.values()];
        frames.clear();
        batch.forEach((cb) => cb(now));
      });
    }
  };

  try {
    act(() => {
      useAdvisor.setState({ enabled: true, seen: ['welcome'], tips: {} });
      useGame.setState({ views: [{ ...view, turn: 117 }], selection: null });
    });
    const mounted = render(<div className="game">
      <div className="leader-ribbon" /><div className="ms-side" />
      <div className="left-dock"><div className="unit-panel" /></div>
      <div className="minimap" /><div className="hud-bottom-right"><div className="turn-action-dock" /></div>
      <Advisor />
    </div>);
    stepFrames(60, 4);
    const card = screen.getByTestId('advisor');
    const settledTop = card.getBoundingClientRect().top;
    // Card sits below the city banner (overlapping the minimap, clear of the leader ribbon).
    expect(settledTop).toBeGreaterThan(200);
    expect(cardCovers([layout.minimap], card.getBoundingClientRect())).toBe(true);

    // Pan the map upward step by step so the city banner moves through the centre column; the card must hold still.
    const tops = new Set<number>([settledTop]);
    for (let i = 1; i <= 10; i++) {
      camY += 4;
      cityY -= 4;
      stepFrames(30, 1);
      tops.add(card.getBoundingClientRect().top);
    }
    expect(tops.size).toBe(1);
    mounted.unmount();
  } finally {
    setMapProjector(null);
    unregister();
  }
});
