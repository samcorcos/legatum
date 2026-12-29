// @vitest-environment happy-dom
import { tableStandIn } from '../map/tableStandIn';
import { Board } from '../map/view';
import { act } from 'react';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { itemKey, TECH_NAME } from '../data';
import { useMissionsUi } from '../missions/state';
import { useGame } from '../store';
import type { Event, PlayerView, UnitView, VeteranPerk } from '../types';
import { buildCombatPlan } from '../map/combatFx';
import { Advisor, AdvisorRing, advisorGameKey, derivePlacementMode, expandForAdvisor, cardCovers, cardEdgePosition, garrisonCardCity, initialPlacement, onMapSurface, placementEqual, placementStyle, shellMoveStep, stepInstruction, targetElement, tileCardBlocker, tileCardTops, tileJump } from './Advisor';
import { EMPTY_TURN_SCOPE, itemsForTurn, readAdvisorPreferences, useAdvisor } from './advisorModel';
import { neighbors } from '../hex';
import { setTouchInfo } from '../map/mapTouch';
import { setOverlay } from '../map/overlays';
import { setMapProjector } from '../map/screenPos';
import { NORMAL, setStance, useStance } from '../map/stance';
import { CitiesButton } from './CitiesOverview';
import { CityPanel } from './CityPanel';
import { UnitPanel } from './UnitPanel';
import { UnitTray } from '../mobile/trays/UnitTray';
import { PromotionTray } from '../mobile/trays/PromotionTray';
import { CitySurface } from '../mobile/trays/CityTray';
import { UnitPage } from '../mobile/pages/UnitPage';
import { ResearchPage } from '../mobile/pages/research/ResearchPage';
import { TechTree } from './TechTree';

let view: PlayerView;
let client: FixtureClient;
beforeEach(async () => {
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {}, removeEventListener: () => {} }));
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} });
  vi.spyOn(HTMLElement.prototype, 'getClientRects').mockImplementation(() => [new DOMRect(0, 0, 100, 30)] as unknown as DOMRectList);
  client = new FixtureClient();
  await client.newGame(await client.standardSetup('4545', 'Athens', 'India', 'Ada', 'Bo'));
  view = client.view(0);
  act(() => {
    useGame.setState(useGame.getInitialState(), true);
    useGame.setState({ client, views: [view], seat: 0, humans: [view.me], orders: [[]], errors: [[]], ready: [false] });
    useAdvisor.setState({ enabled: true, seen: [], turnSkipped: EMPTY_TURN_SCOPE, gameKey: null, lastObservedTurn: null });
  });
});
afterEach(() => { cleanup(); vi.restoreAllMocks(); vi.unstubAllGlobals(); });

const control = (name: 'found' | 'fortify' | 'explore' | 'ranged' | 'build', value?: string) => targetElement({ kind: 'control', name, value });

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

it('protects a held city while the garrison card points at Diplomacy', () => {
  const city = view.cities.find((c) => c.owner === view.me)!;
  const unit = view.units.find((u) => u.owner === view.me)!;
  city.occupation_lock = view.players.find((p) => p.team !== view.team)!.id;
  unit.pos = city.pos;
  unit.occupation_lock = city.occupation_lock;
  expect(garrisonCardCity('garrisonLock', view)).toBe(city);
  expect(garrisonCardCity('other', view)).toBeNull();
  unit.occupation_lock = null;
  expect(garrisonCardCity('garrisonLock', view)).toBeNull();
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
    <details className="production-more"><summary>+2 Food · More</summary></details>
  </div></div>);
  const button = screen.getByText('Build Granary');
  vi.spyOn(button, 'getBoundingClientRect').mockReturnValue(new DOMRect(12, 406, 366, 60));
  vi.spyOn(document, 'elementFromPoint').mockReturnValue(button);
  render(<AdvisorRing target={{ kind: 'control', name: 'build', value: 'b:Granary' }} still />);
  const ring = screen.getByTestId('advisor-ring');
  expect(parseFloat(ring.style.top) + parseFloat(ring.style.height)).toBe(472);
  expect(ring.classList.contains('advisor-ring--inset')).toBe(false);
});

it('leaves the scroll to the player once a phone\'s build has had its ring (issue 2131)', () => {
  vi.useFakeTimers();
  try {
    render(<div className="game mobile-game"><div className="city-panel"><div className="production-choice" data-item="b:Granary"><button className="prod">Build Granary</button></div></div></div>);
    const button = screen.getByText('Build Granary');
    const scroll = button.scrollIntoView = vi.fn();
    vi.spyOn(button, 'getBoundingClientRect').mockReturnValue(new DOMRect(12, 406, 366, 60));
    // Not in view yet: it is brought there.
    const hit = vi.spyOn(document, 'elementFromPoint').mockReturnValue(null);
    render(<AdvisorRing target={{ kind: 'control', name: 'build', value: 'b:Granary' }} still />);
    act(() => { vi.advanceTimersByTime(1500); });
    expect(scroll).toHaveBeenCalled();
    hit.mockReturnValue(button);
    act(() => { vi.advanceTimersByTime(100); });
    expect(screen.getByTestId('advisor-ring')).toBeTruthy();
    // The player opens Raze further down, and the build leaves the view.
    scroll.mockClear();
    hit.mockReturnValue(null);
    act(() => { vi.advanceTimersByTime(4000); });
    expect(screen.queryByTestId('advisor-ring')).toBeNull();
    expect(scroll).not.toHaveBeenCalled();
  } finally { vi.useRealTimers(); }
});

it('opens the phone sheet that holds a control, also when the sheet comes after the first tries', () => {
  vi.useFakeTimers();
  try {
    render(<div className="game mobile-game" />);
    render(<AdvisorRing target={{ kind: 'control', name: 'automate' }} still />);
    act(() => { vi.advanceTimersByTime(700); });
    const host = document.createElement('div'), open = vi.fn();
    host.setAttribute('data-advisor-expand', '');
    host.addEventListener('advisor-expand', open);
    document.querySelector('.mobile-game')!.append(host);
    act(() => { vi.advanceTimersByTime(1000); });
    expect(open).toHaveBeenCalledTimes(1);
  } finally { vi.useRealTimers(); }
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

it('draws the ring on an Age card\'s Pay button, not around it, so it stays off the line above (issue 2147)', () => {
  render(<div data-advisor="age-card" data-era="2"><p>Lose a city and pay again.</p><button className="agc-pay" data-advisor="age-card-pay">Pay 320 Gold</button></div>);
  const button = screen.getByText('Pay 320 Gold');
  vi.spyOn(button, 'getBoundingClientRect').mockReturnValue(new DOMRect(20, 300, 240, 34));
  vi.spyOn(document, 'elementFromPoint').mockReturnValue(button);
  render(<AdvisorRing target={{ kind: 'control', name: 'ageCardPay', value: '2' }} still />);
  const ring = screen.getByTestId('advisor-ring');
  expect([ring.style.top, ring.style.height]).toEqual(['300px', '34px']);
  expect(ring.classList.contains('advisor-ring--inset')).toBe(true);
  expect(ring.classList.contains('advisor-ring--on-fill')).toBe(true);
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
  fireEvent.click(screen.getByRole('button', { name: 'Turn off' }));
  expect(screen.queryByTestId('advisor')).toBeNull();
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

it('logs a tip when it shows, and Not now puts it away for the turn', () => {
  useAdvisor.setState({ seen: ['welcome', 'report', 'howToWin'], tips: {} });
  act(() => useGame.setState({ views: [{ ...view, turn: 30, economy: { ...view.economy, gold: 400 }, supply: [] }] }));
  render(<Advisor />);
  expect(screen.getByTestId('advisor').dataset.advisorId).toBe('tip:gold');
  expect(useAdvisor.getState().tips.gold).toBe(30);
  // A tip with a ring is dismissed by a quiet Not now; the ring is the call to action.
  fireEvent.click(screen.getByRole('button', { name: 'Not now' }));
  expect(screen.queryByTestId('advisor')?.dataset.advisorId).not.toBe('tip:gold');
});

it('stands down while a mission’s city is being chosen', () => {
  useAdvisor.setState({ seen: ['welcome', 'report', 'howToWin'], tips: {} });
  act(() => useGame.setState({ views: [{ ...view, turn: 30, economy: { ...view.economy, gold: 400 }, supply: [] }] }));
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

it('rings the phone aim tray\'s filled button once a tile is previewed', () => {
  render(<section data-testid="city-placement"><button data-testid="city-placement-cancel">Cancel</button><button data-testid="aim-confirm">Buy</button></section>);
  expect(targetElement({ kind: 'control', name: 'buyConfirm' })?.textContent).toBe('Buy');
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
      <details className="prod-picker-row"><summary className="prod-disclosure">Spearman</summary>
        <div className="production-choice" data-item="u:Spearman">
          <button className="prod">Build</button><button className="queue-add">Queue</button><button className="btn-buy">Buy</button>
        </div>
      </details>
    </details>
  </div>);
  const [line, row] = container.querySelectorAll('details');
  const build = { kind: 'control', name: 'build', value: 'u:Spearman' } as const;
  expect(targetElement(build)?.textContent).toBe('Also: Spearman');
  line.open = true;
  expect(targetElement(build)?.textContent).toBe('Spearman');
  row.open = true;
  expect(targetElement(build)?.textContent).toBe('Build');
  expect(targetElement({ ...build, name: 'queueBuild' })?.textContent).toBe('Queue');
  expect(targetElement({ ...build, name: 'buyItem' })?.textContent).toBe('Buy');
  row.open = false;
  expect(stepInstruction({ instruction: 'Tap Build.', target: build }, targetElement(build))).toContain('Open the highlighted row');
});

it("targets desktop Diplomacy and the shell's race pill", () => {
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
  const phone = render(<><button className="m-race" data-advisor-target="race">Victory race</button><Advisor /></>);
  const card = screen.getByTestId('advisor');
  expect(card.dataset.advisorId).toBe('garrisonLock');
  expect(card.textContent).toContain('It cannot leave or shoot until Peace');
  expect(targetElement({ kind: 'control', name: 'race' })?.className).toBe('m-race');
  expect(targetElement({ kind: 'control', name: 'diplomacy' })?.className).toBe('m-race');
  expect(targetElement({ kind: 'control', name: 'rivalRow', value: String(rival.team) })?.className).toBe('m-race');
  phone.unmount();

  // At 1000x600 Rivals is collapsed behind the small toggle: the instruction names opening Rivals first (#2805).
  const collapsed = render(<div className="game"><section className="panel vp"><button data-testid="leader-ribbon-toggle">▼</button></section></div>);
  const toggle = targetElement({ kind: 'control', name: 'diplomacy' });
  expect(toggle?.dataset.testid).toBe('leader-ribbon-toggle');
  const step = { instruction: 'Make Peace with Switzerland in Diplomacy to free your garrison.', target: { kind: 'control' as const, name: 'diplomacy' as const } };
  expect(stepInstruction(step, toggle)).toBe('Open Rivals, then make Peace with Switzerland in Diplomacy to free your garrison.');
  collapsed.unmount();

  const open = render(<div className="game"><section className="panel vp"><footer className="rivals-foot"><button>Diplomacy</button></footer></section></div>);
  const dipBtn = targetElement({ kind: 'control', name: 'diplomacy' });
  expect(stepInstruction(step, dipBtn)).toBe('Make Peace with Switzerland in Diplomacy to free your garrison.');
  open.unmount();
});

it('while a tile is being placed, shows only the tip that asked for it', () => {
  useAdvisor.setState({ seen: ['welcome', 'report', 'howToWin'], tips: {} });
  const city = view.cities.find((c) => c.owner === view.me)!;
  act(() => useGame.setState({ views: [{ ...view, turn: 30, economy: { ...view.economy, gold: 400 }, supply: [] }], place: { city: city.id, building: null, intent: 'tile', pick: null } }));
  render(<Advisor />);
  expect(screen.queryByTestId('advisor')).toBeNull();
});

it('remembers Cities and Yields use after closing them, even with advice disabled', () => {
  act(() => { useAdvisor.setState({ enabled: false, seen: [], discoveryTurn: -1 }); setOverlay('yields', false); });
  const mounted = render(<><Advisor /><CitiesButton /></>);
  fireEvent.click(screen.getByTestId('cities-button'));
  expect(readAdvisorPreferences().seen).toContain('cities');
  act(() => { useGame.setState({ citiesOpen: false }); setOverlay('yields', true); });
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
  const seenBeforeDeals = ['welcome', 'report', 'howToWin', 'cities', 'mapYields', 'diplomacy', 'cityAutomation', 'autoExplore', 'tileImprovements', 'productionQueue'];
  const quoteClient = Object.assign(Object.create(Object.getPrototypeOf(client)), client, {
    suggestDealGold: vi.fn(),
  });
  act(() => {
    useGame.setState({ client: quoteClient, views: [dealView], selection: null, diplomacyOpen: false });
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
  const seenBeforeDeals = ['welcome', 'report', 'howToWin', 'cities', 'mapYields', 'diplomacy', 'cityAutomation', 'autoExplore', 'tileImprovements', 'productionQueue'];
  const quoteClient = Object.assign(Object.create(Object.getPrototypeOf(client)), client, {
    suggestDealGold: vi.fn(),
  });
  act(() => {
    useGame.setState({ client: quoteClient, views: [peaceView], selection: null, diplomacyOpen: false });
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
  // Bare-hill Mine target lands on the terrain-place Mine card, not the direct Iron Mine card.
  const bareMineKey = itemKey({ kind: 'Improvement', tile: secondBareMine, improvement: 'Mine' });
  expect(control('build', bareMineKey)?.closest<HTMLElement>('.production-choice')?.dataset.terrainPlace).toBe('Mine');
  // Direct resource Mine target still hits its exact card.
  const ironMineKey = itemKey({ kind: 'Improvement', tile: ironMine, improvement: 'Mine' });
  expect(control('build', ironMineKey)?.closest<HTMLElement>('.production-choice')?.dataset.terrainPlace).toBeUndefined();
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

it('skips the welcome card on phone, marks welcome seen, and carries the pan/zoom line on the first live step', () => {
  vi.stubGlobal('matchMedia', (q: string) => ({ matches: q.includes('699px') || q.includes('coarse'), addEventListener: () => {}, removeEventListener: () => {} }));
  render(<div className="game"><Advisor /></div>);
  const card = screen.getByTestId('advisor');
  expect(card.dataset.advisorId).not.toBe('welcome');
  expect(card.textContent).toContain('Drag to move the map. Pinch to zoom.');
  expect(useAdvisor.getState().seen).toContain('welcome');
});

it('brings a marked tile into view with the selected unit when a phone can show both', () => {
  // Four tiles apart on one row at zoom 0.9 is 224 px: a 390 px phone shows both whole.
  const map = { x: 900, y: 400, zoom: 0.9, w: 390, h: 664 };
  expect(tileJump({ q: 34, r: 8 }, { q: 30, r: 8 }, map, 390, 664)).toEqual({ q: 32, r: 8 });
  // Too far apart for the screen, or no unit in hand: the tile itself.
  expect(tileJump({ q: 34, r: 8 }, { q: 30, r: 8 }, map, 320, 568)).toEqual({ q: 34, r: 8 });
  expect(tileJump({ q: 30, r: 14 }, { q: 30, r: 8 }, map, 390, 664)).toEqual({ q: 30, r: 14 });
  expect(tileJump({ q: 34, r: 8 }, null, map, 390, 664)).toEqual({ q: 34, r: 8 });
  // Turned a quarter round, the row runs up the leaned 3D table and the same two tiles are too far apart that way.
  const table = (turn: number, lean = 50) => ({ ...map, x: 2050, y: 432, table: { lean, turn, board: new Board(tableStandIn(60, 40, 0)) } });
  expect(tileJump({ q: 34, r: 8 }, { q: 30, r: 8 }, table(0), 390, 664)).toEqual({ q: 32, r: 8 });
  expect(tileJump({ q: 34, r: 8 }, { q: 30, r: 8 }, table(90, 90), 390, 664)).toEqual({ q: 34, r: 8 });
});

it("on the phone shell's unit tray the ring finds the orb, and what has no orb is found behind More", () => {
  const tray = document.body.appendChild(document.createElement('div'));
  tray.setAttribute('data-advisor-actions', '');
  for (const [key, label] of [['explore', 'Explore'], ['upgrade', 'Upgrade'], ['siege', 'Siege'], ['heal', 'Heal'], ['more', 'More']]) {
    const b = tray.appendChild(document.createElement('button'));
    b.dataset.advisorAction = key;
    b.textContent = label;
  }
  const control = (name: string) => ({ kind: 'control', name } as Parameters<typeof targetElement>[0]);
  const says = (name: string, instruction: string) => stepInstruction({ instruction, target: control(name) }, targetElement(control(name)));
  for (const name of ['explore', 'upgrade', 'siege', 'heal']) expect(targetElement(control(name))?.dataset.advisorAction).toBe(name);
  expect(says('explore', 'Tap Auto-explore.')).toBe('Tap Explore.');
  expect(says('upgrade', 'Tap Upgrade to Swordsman.')).toBe('Tap Upgrade.');
  expect(says('siege', 'Tap Siege.')).toBe('Tap Siege.');
  expect(says('heal', 'Tap Heal.')).toBe('Tap Heal.');
  for (const name of ['autoFire', 'pillage']) expect(targetElement(control(name))?.dataset.advisorAction).toBe('more');
  expect(says('autoFire', 'Tap Auto-fire from city.')).toBe('Tap More, then Auto-fire from city.');
  tray.remove();
  // Without a tray (desktop, the old phone layout) nothing changes: no button, no ring.
  expect(targetElement(control('autoFire'))).toBeNull();
});

it("on the desktop frame the ring lands on the strip's faces, and a control inside the Victory race is one click further", () => {
  const faces = document.body.appendChild(document.createElement('div'));
  faces.className = 'd-faces';
  faces.setAttribute('data-advisor-target', 'race');
  const control = (name: string, value?: string) => ({ kind: 'control', name, value } as Parameters<typeof targetElement>[0]);
  const says = (name: string, instruction: string, value?: string) => stepInstruction({ instruction, target: control(name, value) }, targetElement(control(name, value)));
  for (const name of ['race', 'diplomacy', 'coalition', 'rivalRow', 'ageCard']) expect(targetElement(control(name, '1'))).toBe(faces);
  // The race itself is the faces: the line stays as it is.
  expect(says('race', 'Click the Victory race to track your Breach card.')).toBe('Click the Victory race to track your Breach card.');
  // What lives inside the race is reached through them.
  expect(says('rivalRow', 'Click Rome in the leader ribbon to open Diplomacy.', '1')).toBe('Click the faces at the top right. Click Rome in the leader ribbon to open Diplomacy.');
  expect(says('ageCardPay', 'Click Pay on the Classical card in the Victory race.', '1')).toBe('Click the faces at the top right. Click Pay on the Classical card in the Victory race.');
  expect(says('coalition', 'Open the Victory race, then tap Join the coalition.')).toBe('Tap the faces at the top right. Open the Victory race, then tap Join the coalition.');
  faces.remove();
});

it("in the phone shell a rival's row and the coalition are on the Victory race page: the pill opens it, then the row itself", () => {
  const pill = document.body.appendChild(document.createElement('button'));
  pill.className = 'm-fl m-plq m-race';
  pill.setAttribute('data-advisor-target', 'race');
  const control = (name: string, value?: string) => ({ kind: 'control', name, value } as Parameters<typeof targetElement>[0]);
  const says = (name: string, instruction: string, value?: string) => stepInstruction({ instruction, target: control(name, value) }, targetElement(control(name, value)));
  const peace = 'Open the Victory race and tap Diplomacy on Rome, then tap Make a deal and pick Peace.';
  // Closed: the ring is on the race pill, and the empire's row has no Diplomacy button.
  expect(targetElement(control('rivalRow', '1'))).toBe(pill);
  expect(says('rivalRow', peace, '1')).toBe('Open the Victory race and tap Rome, then tap Make a deal and pick Peace.');
  expect(says('rivalRow', 'Tap the Victory race, then Diplomacy on Rome.', '1')).toBe('Tap the Victory race, then Rome.');
  expect(says('diplomacy', 'Tap the Victory race, Diplomacy on any empire, then Quick deals.')).toBe('Tap the Victory race, then Quick deals.');
  expect(says('coalition', 'Open the Victory race, then tap Join the coalition.')).toBe('Open the Victory race, then tap Join the coalition.');
  // Open: the ring is on Rome's row and on the dock's button, one tap each.
  const page = document.body.appendChild(document.createElement('section'));
  page.className = 'm-rpage';
  const row = page.appendChild(document.createElement('button'));
  row.className = 'm-vr-row';
  row.dataset.rivalTeam = '1';
  const join = page.appendChild(document.createElement('button'));
  join.setAttribute('data-advisor-target', 'coalition');
  expect(targetElement(control('rivalRow', '1'))).toBe(row);
  expect(says('rivalRow', peace, '1')).toBe('Tap Rome, then tap Make a deal and pick Peace.');
  expect(says('rivalRow', 'Tap the Victory race, Diplomacy on Rome, then Make a deal.', '1')).toBe('Tap Rome, then Make a deal.');
  const deals = page.appendChild(document.createElement('button'));
  deals.setAttribute('data-advisor-target', 'quick-deals');
  expect(targetElement(control('diplomacy'))).toBe(deals);
  expect(says('diplomacy', 'Tap the Victory race, Diplomacy on any empire, then Quick deals.')).toBe('Tap Quick deals.');
  expect(targetElement(control('coalition'))).toBe(join);
  expect(says('coalition', 'Open the Victory race, then tap Join the coalition.')).toBe('Tap Join the coalition.');
  page.remove();
  pill.remove();
});

it("in the phone shell a diplomacy tip's second step rings the empire page's own Make a deal or Give Gold, never a row under it", () => {
  const pill = document.body.appendChild(document.createElement('button'));
  pill.className = 'm-fl m-plq m-race';
  pill.setAttribute('data-advisor-target', 'race');
  const control = (name: string, value?: string) => ({ kind: 'control', name, value } as Parameters<typeof targetElement>[0]);
  const says = (name: string, instruction: string, value?: string) => stepInstruction({ instruction, target: control(name, value) }, targetElement(control(name, value)));
  const race = document.body.appendChild(document.createElement('section'));
  race.className = 'm-rpage';
  const row = race.appendChild(document.createElement('button'));
  row.className = 'm-vr-row';
  row.dataset.rivalTeam = '1';
  const join = race.appendChild(document.createElement('button'));
  join.setAttribute('data-advisor-target', 'coalition');
  // Rome's page over the race: its dock's buttons are the targets; the row and the coalition below are not.
  const empire = document.body.appendChild(document.createElement('section'));
  empire.className = 'm-rpage m-empire';
  empire.dataset.team = '1';
  const back = empire.appendChild(document.createElement('button'));
  back.className = 'm-ep-back';
  const deal = empire.appendChild(document.createElement('button'));
  deal.setAttribute('data-advisor-target', 'make-deal');
  const gift = empire.appendChild(document.createElement('button'));
  gift.setAttribute('data-advisor-target', 'give-gold');
  expect(targetElement(control('makeDeal', '1'))).toBe(deal);
  expect(says('makeDeal', 'Tap Make a deal and pick Peace.', '1')).toBe('Tap Make a deal and pick Peace.');
  expect(says('makeDeal', 'Tap Make a deal and pick Peace.', '1')).not.toMatch(/Rome/);
  expect(targetElement(control('giveGold', '1'))).toBe(gift);
  expect(targetElement(control('coalition'))).not.toBe(join);
  // Another empire's page on top: the step to Rome's row goes through its back control first.
  empire.dataset.team = '2';
  expect(targetElement(control('makeDeal', '1'))).toBe(back);
  expect(targetElement(control('rivalRow', '1'))).toBe(back);
  expect(says('rivalRow', 'Peace with Rome: tap the Victory race.', '1')).toBe('Tap back, then tap Rome.');
  // A narrow window with a mouse gets the shell too: the step keeps the mouse's verb.
  expect(says('rivalRow', 'Peace with Rome: click the Victory race.', '1')).toBe('Click back, then click Rome.');
  // Back on the race: the row again, then "Tap Rome."
  empire.remove();
  expect(targetElement(control('makeDeal', '1'))).toBe(row);
  expect(says('rivalRow', 'Peace with Rome: tap the Victory race.', '1')).toBe('Tap Rome to make Peace.');
  race.remove();
  pill.remove();
});

it("names the phone shell's own orbs for an idle unit, and sends what the tray lacks through More", () => {
  const unit = view.units.find((u) => u.owner === view.me && u.military && u.kind !== 'Scout')!;
  act(() => useGame.getState().select({ kind: 'unit', id: unit.id }));
  render(<UnitTray unit={unit} view={view} onMore={() => {}} />);
  const labels = [...document.querySelectorAll('[data-advisor-actions] button[data-advisor-action]')].map((b) => b.childNodes[b.childNodes.length - 1]?.textContent);
  expect(labels).toContain('Fortify');
  expect(labels).toContain('Skip turn');
  const target = (name: string) => ({ kind: 'control', name } as Parameters<typeof targetElement>[0]);
  const says = (name: string, instruction: string) => stepInstruction({ instruction, target: target(name) }, targetElement(target(name)));
  // The idle step's two orders are both orbs, by the names on them.
  expect(targetElement(target('fortify'))?.dataset.advisorAction).toBe('fortify');
  expect(says('fortify', 'Tap Fortify, or move it, or tap Skip this turn.')).toBe('Tap Fortify, or move it, or tap Skip turn.');
  // No enemy in range, so no Ranged Attack orb; naming a unit and Move are only on the unit page, behind More.
  for (const name of ['ranged', 'renameVeteran', 'move']) expect(targetElement(target(name))?.dataset.advisorAction).toBe('more');
  expect(says('renameVeteran', 'Tap Name unit.')).toBe('Tap More, then Name unit.');
  // A step onto a tile that holds your own unit: Move first (behind More), then only the tile once the map is aiming.
  const onto = { instruction: 'Tap Move or attack, then tap Athens.', target: { kind: 'tile' as const, hex: { q: 1, r: 1 } } };
  const first = shellMoveStep(onto, false);
  expect(first.target).toEqual({ kind: 'control', name: 'move' });
  expect(stepInstruction(first, targetElement(target('move')))).toBe('Tap More, then Move or attack, then tap Athens.');
  expect(shellMoveStep(onto, true)).toEqual({ instruction: 'Tap Athens.', target: onto.target });
  const plain = { instruction: 'Tap the marked tile, then tap it again.', target: onto.target };
  expect(shellMoveStep(plain, false)).toBe(plain);
});

it("finds what lives on the phone's unit page, behind More: the name, the city row and its orbs, Move among them", () => {
  const city = view.cities.find((c) => c.owner === view.me)!;
  const original = view.units.find((u) => u.owner === view.me && u.military && u.kind !== 'Scout')!;
  const unit: UnitView = { ...original, pos: city.pos, level: 3, name: null, promotion_choices: null };
  const page = { ...view, units: view.units.map((u) => (u.id === unit.id ? unit : u)) };
  act(() => { useGame.setState({ views: [page] }); useGame.getState().select({ kind: 'unit', id: unit.id }); });
  render(<UnitPage unit={unit} view={page} onClose={() => {}} />);
  // It asks no decision, so the advisor keeps teaching over it (its card and ring hide behind a decision only).
  expect(document.querySelector('[data-game-overlay]:not([data-dismissible])')).toBeNull();
  const target = (name: string) => ({ kind: 'control', name } as Parameters<typeof targetElement>[0]);
  expect(targetElement(target('renameVeteran'))?.textContent).toBe('Name unit');
  expect(targetElement(target('openCity'))?.closest('[data-testid="unit-open-city"]')).not.toBeNull();
  const move = targetElement(target('move'));
  expect(move?.closest('[data-testid="unit-more-orders"]')).not.toBeNull();
  expect(move?.dataset.advisorAction).toBe('move');
  expect(move?.textContent).toBe('Move or attack');
  // The step onto a tile that holds your own unit: on the page Move is an orb of its own, so the line drops "More".
  const onto = { instruction: 'Tap Move or attack, then tap Athens.', target: { kind: 'tile' as const, hex: { q: 1, r: 1 } } };
  expect(stepInstruction(shellMoveStep(onto, false), move)).toBe('Tap Move or attack, then tap Athens.');
  // Move is the page's only: the tray never carries it.
  cleanup();
  render(<UnitTray unit={unit} view={page} onMore={() => {}} />);
  expect(document.querySelector('[data-advisor-action="move"]')).toBeNull();
});

it("on the phone's promotion tray the ring names the perk's card, then moves to Choose", () => {
  const original = view.units.find((u) => u.owner === view.me && u.military && u.kind !== 'Scout')!;
  const unit: UnitView = { ...original, level: 1, promotion_choices: ['Bulwark', 'Shock'] as [VeteranPerk, VeteranPerk] };
  const v = { ...view, units: view.units.map((u) => (u.id === unit.id ? unit : u)) };
  act(() => { useGame.setState({ views: [v] }); useGame.getState().select({ kind: 'unit', id: unit.id }); });
  render(<PromotionTray unit={unit} view={v} />);
  const promote = (value?: string) => ({ kind: 'control', name: 'promote', value } as Parameters<typeof targetElement>[0]);
  const says = (instruction: string, value?: string) => stepInstruction({ instruction, target: promote(value) }, targetElement(promote(value)));
  expect(targetElement(promote('Shock'))?.dataset.testid).toBe('promo-choice-Shock');
  expect(says('Tap Shock in the promotion picker.', 'Shock')).toBe('Tap Shock, then tap Choose.');
  expect(targetElement(promote())?.matches('.m-perks')).toBe(true);
  expect(says('Tap a perk in the promotion picker.')).toBe('Tap a perk, then tap Choose.');
  // Another perk picked: the ring stays on the one the step names; a step that names none moves on to Choose.
  fireEvent.click(screen.getByTestId('promo-choice-Bulwark'));
  expect(targetElement(promote('Shock'))?.dataset.testid).toBe('promo-choice-Shock');
  expect(says('Tap a perk in the promotion picker.')).toBe('Tap Choose.');
  fireEvent.click(screen.getByTestId('promo-choice-Shock'));
  expect(targetElement(promote('Shock'))?.dataset.testid).toBe('promo-choose');
  expect(says('Tap Shock in the promotion picker.', 'Shock')).toBe('Tap Choose.');
});

it("calls the tray's ranged orb Ranged Attack (one word per action), Recon without its dots, and its picker's orb Promote", () => {
  const tray = document.body.appendChild(document.createElement('div'));
  tray.setAttribute('data-advisor-actions', '');
  for (const [key, label] of [['ranged', 'Ranged Attack'], ['recon', 'Recon'], ['promote', 'Promote'], ['more', 'More']]) {
    const b = tray.appendChild(document.createElement('button'));
    b.dataset.advisorAction = key;
    b.textContent = label;
  }
  const target = (name: string) => ({ kind: 'control', name } as Parameters<typeof targetElement>[0]);
  const says = (name: string, instruction: string) => stepInstruction({ instruction, target: target(name) }, targetElement(target(name)));
  expect(says('ranged', 'Tap Ranged Attack.')).toBe('Tap Ranged Attack.');
  expect(says('airRecon', 'Tap Recon… to choose a tile to scout.')).toBe('Tap Recon to choose a tile to scout.');
  expect(says('promote', 'Tap Drill in the promotion picker.')).toBe('Tap Promote, then Drill in the promotion picker.');
  tray.remove();
});

it('stands down while your fights play one at a time, and returns after Skip or once they are over (#2097)', async () => {
  useAdvisor.setState({ seen: ['welcome', 'report', 'howToWin'], tips: {} });
  act(() => useGame.setState({ views: [{ ...view, turn: 30, economy: { ...view.economy, gold: 400 }, supply: [] }] }));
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
  // Held while its sprite sheets load, before the first fight: already stood down.
  act(() => useGame.setState({ anim: { start: performance.now(), duration: 0, rate: 1, paths: new Map(), plan: buildCombatPlan(fight, view, view, { queue: true })!, moments: null, hold: true } }));
  expect(screen.queryByTestId('advisor')).toBeNull();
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

it("rings the forecast strip's one button for the strip's step", () => {
  const strip = document.body.appendChild(document.createElement('section'));
  const order = strip.appendChild(document.createElement('button'));
  order.dataset.testid = 'strip-order';
  order.textContent = 'Ranged Attack';
  expect(targetElement({ kind: 'control', name: 'stripOrder' })).toBe(order);
  strip.remove();
});

it('on the phone Research page, rings a technology’s card, then its Research or + Queue once it opens, then Done', () => {
  act(() => useGame.setState({ techOpen: true }));
  render(<ResearchPage />);
  const [first, second] = view.research.available;
  const step = (name: 'tech' | 'queueTech', tech: string, instruction: string) => {
    const el = targetElement({ kind: 'control', name, value: tech });
    return { el, says: stepInstruction({ instruction, target: { kind: 'control', name, value: tech } }, el) };
  };
  const pick = step('tech', first.tech, `Tap ${TECH_NAME[first.tech]}.`);
  expect(pick.el?.classList.contains('m-tc-hd')).toBe(true);
  expect(pick.says).toBe(`Tap ${TECH_NAME[first.tech]}.`);
  fireEvent.click(pick.el!);
  const research = step('tech', first.tech, `Tap ${TECH_NAME[first.tech]}.`);
  expect(research.el?.textContent).toBe('Research');
  expect(research.says).toBe('Tap Research to start it.');
  fireEvent.click(research.el!);
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'SetResearchQueue', techs: [first.tech] });
  const later = step('queueTech', second.tech, `Tap + on ${TECH_NAME[second.tech]} to queue it next.`);
  expect(later.says).toBe(`Tap ${TECH_NAME[second.tech]}, then + Queue.`);
  fireEvent.click(later.el!);
  const queue = step('queueTech', second.tech, `Tap + on ${TECH_NAME[second.tech]} to queue it next.`);
  expect(queue.says).toBe('Tap + Queue.');
  fireEvent.click(queue.el!);
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'SetResearchQueue', techs: [first.tech, second.tech] });
  expect(targetElement({ kind: 'control', name: 'closeResearch' })?.dataset.testid).toBe('research-done');
});

it('on the phone Research page, a technology queued second rings its Research first once its card is open', () => {
  const [first, second] = view.research.available;
  act(() => useGame.setState({ techOpen: true, orders: [[{ type: 'SetResearchQueue', techs: [first.tech, second.tech] }]] }));
  render(<ResearchPage />);
  const target = { kind: 'control', name: 'tech', value: second.tech } as const;
  fireEvent.click(targetElement(target)!);
  const button = document.querySelector<HTMLElement>(`.m-rp .m-tc[data-tech="${second.tech}"] [data-research-first]`);
  expect(button).not.toBeNull();
  expect(targetElement(target)).toBe(button);
  expect(stepInstruction({ instruction: `Tap ${TECH_NAME[second.tech]}.`, target }, targetElement(target))).toBe('Tap Research first.');
});

// The phone shell's city surface (mobile/trays): the strip's card, the build's detail, the city page's rows.
function shellCity(v = view) {
  const city = v.cities.find((c) => c.owner === v.me && c.detail)!;
  act(() => useGame.getState().select({ kind: 'city', id: city.id }));
  render(<div className="m-shell"><CitySurface city={city} view={v} /></div>);
  return city;
}
const shellStep = (name: 'build' | 'queueBuild' | 'buyItem', card: HTMLElement) =>
  ({ instruction: `Build ${card.dataset.name}.`, target: { kind: 'control', name, value: card.dataset.item } as const });

it('the shell city: the step\'s card, then its detail\'s button; a detail open on another build rings the back arrow', () => {
  shellCity();
  const [first, second] = [...document.querySelectorAll<HTMLElement>('[data-testid="build-card"]')].filter((c) => !c.dataset.unavailable);
  expect(first && second).toBeTruthy();
  const build = shellStep('build', first!);
  expect(targetElement(build.target)).toBe(first);
  expect(stepInstruction(build, targetElement(build.target))).toBe(`Tap ${first!.dataset.name} to see it.`);
  fireEvent.click(first!);
  const now = targetElement(build.target);
  expect(now?.dataset.testid).toBe('build-now');
  expect(stepInstruction(build, now)).toBe(`Tap ${now!.textContent}.`);
  const queue = shellStep('queueBuild', first!);
  expect(targetElement(queue.target)?.dataset.testid).toBe('build-queue');
  expect(stepInstruction({ ...queue, instruction: `Tap + Queue beside ${first!.dataset.name}.` }, targetElement(queue.target))).toBe('Tap + Queue.');
  // A sentence after the first still holds once the detail is open.
  expect(stepInstruction({ ...build, instruction: `Build ${first!.dataset.name}. It appears beside Bern.` }, now)).toBe(`Tap ${now!.textContent}. It appears beside Bern.`);
  const other = shellStep('build', second!);
  const back = targetElement(other.target);
  expect(back?.dataset.testid).toBe('build-detail-back');
  expect(stepInstruction(other, back)).toBe('Tap the back arrow, then the highlighted card.');
  fireEvent.click(back!);
  expect(targetElement(other.target)).toBe(document.querySelector(`[data-testid="build-card"][data-item="${second!.dataset.item}"]`));
});

it('the shell city page: the advisor opens it (advisor-expand) and rings Automate, Buy a tile and a folded build through its All row', () => {
  shellCity();
  expect(targetElement({ kind: 'control', name: 'automate' })).toBeNull();
  let release: (() => void) | undefined;
  act(() => { release = expandForAdvisor(); });
  expect(release).toBeTypeOf('function');
  expect(document.querySelector('[data-testid="city-page"]')).not.toBeNull();
  expect(targetElement({ kind: 'control', name: 'automate' })?.closest('[data-testid="city-automate"]')).not.toBeNull();
  const tile = targetElement({ kind: 'control', name: 'buyTile' });
  expect(tile?.dataset.advisorTarget).toBe('buyTile');
  // A build past the fold: the All row first, then the row itself.
  const hidden = document.querySelector<HTMLElement>('li[hidden] [data-advisor-build]');
  expect(hidden).not.toBeNull();
  {
    const step = shellStep('build', hidden!);
    const all = targetElement(step.target);
    expect(all?.matches('[data-advisor-unfold]')).toBe(true);
    expect(stepInstruction(step, all)).toBe(`Open the highlighted list, then tap ${hidden!.dataset.name}.`);
    act(() => { fireEvent.click(all!); });
    const row = targetElement(step.target);
    expect(row?.dataset.item).toBe(hidden!.dataset.item);
    expect(stepInstruction(step, row)).toBe(`Tap ${hidden!.dataset.name} to see it.`);
  }
  act(() => release!());
  expect(document.querySelector('[data-testid="city-page"]')).toBeNull();
});

it('the shell city page rings Egypt\'s Grow instead while the city builds something', async () => {
  const egypt = new FixtureClient();
  await egypt.newGame(await egypt.standardSetup('4545', 'Egypt', 'India', 'Ada', 'Bo'));
  const v = egypt.view(0);
  const city = v.cities.find((c) => c.owner === v.me && c.detail)!;
  const item = city.detail!.options.find((o) => o.item.kind === 'Building')!.item;
  act(() => useGame.setState({ client: egypt, views: [v], orders: [[{ type: 'SetProduction', city: city.id, item }]] }));
  shellCity(v);
  act(() => { expandForAdvisor(); });
  expect(targetElement({ kind: 'control', name: 'egyptGrow' })?.dataset.advisorTarget).toBe('egyptGrow');
});

it('rings a tile only where the map itself is on top, not a card standing in the Rust map\'s wrapper', () => {
  document.body.innerHTML = '<canvas id="ts" data-game-map></canvas><div id="rust" data-game-map><canvas id="rc" class="map-canvas"></canvas><div class="map-touch-card"><button id="b">Move</button></div></div>';
  const at = (id: string) => document.getElementById(id);
  expect(onMapSurface(at('ts'))).toBe(true);
  expect(onMapSurface(at('rust'))).toBe(true);
  expect(onMapSurface(at('rc'))).toBe(true);
  expect(onMapSurface(at('b'))).toBe(false);
  expect(onMapSurface(null)).toBe(false);
  document.body.innerHTML = '';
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
  document.body.insertAdjacentHTML('afterbegin', '<canvas data-game-map></canvas>');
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

it('models floating card placement explicitly and clears dialogRect when leaving in-dialog', async () => {
  expect(derivePlacementMode({ hidden: true, hasSuggestion: true, hasModal: true, inPlacement: false, shell: false })).toBe('hidden');
  expect(derivePlacementMode({ hidden: false, hasSuggestion: false, hasModal: true, inPlacement: false, shell: false })).toBe('hidden');
  expect(derivePlacementMode({ hidden: false, hasSuggestion: true, hasModal: true, inPlacement: true, shell: true })).toBe('in-dialog');
  expect(derivePlacementMode({ hidden: false, hasSuggestion: true, hasModal: false, inPlacement: true, shell: false })).toBe('in-placement');
  expect(derivePlacementMode({ hidden: false, hasSuggestion: true, hasModal: false, inPlacement: false, shell: true })).toBe('phone-slot');
  expect(derivePlacementMode({ hidden: false, hasSuggestion: true, hasModal: false, inPlacement: false, shell: false })).toBe('desktop');
  expect(placementStyle(initialPlacement('hidden'), 600)).toBeUndefined();
  expect(placementStyle(initialPlacement('phone-slot'), 600)).toBeUndefined();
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
    if (this.matches('.age-cards')) return new DOMRect(455, 414, 249, 178);
    if (this.matches('.minimap')) return new DOMRect(16, 76, 100, 50);
    if (this.matches('.advisor-card')) return new DOMRect((parseFloat(this.style.left) || 360) - 140, parseFloat(this.style.top) || 76, 280, 151);
    return new DOMRect();
  });
  try {
    useGame.setState({ views: [{ ...view, cities }] });
    render(<div className="game"><div className="leader-ribbon" /><div className="age-cards" /><div className="minimap" /><Advisor /></div>);
    const card = screen.getByTestId('advisor');
    for (let i = 0; i < 5; i++) {
      expect(card.getBoundingClientRect()).toMatchObject({ left: 16, top: 174 });
      expect(frames.length).toBeGreaterThan(0);
      act(() => frames.splice(0).forEach((cb) => cb(performance.now())));
    }
  } finally { setMapProjector(null); }
});

it('dodges on desktop without restarting the RAF loop, and runs no RAF loop in phone-slot mode', () => {
  vi.stubGlobal('innerWidth', 1000);
  vi.stubGlobal('innerHeight', 600);
  const rafCallbacks: FrameRequestCallback[] = [];
  let nextId = 1;
  const raf = vi.spyOn(window, 'requestAnimationFrame').mockImplementation((cb) => {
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
    const mounted = render(<div className="game"><Advisor /></div>);
    const cancelsBeforeDodge = caf.mock.calls.length;
    // Card dodges the selected unit tile on desktop: top changes, but the placement effect does NOT tear down/restart RAF.
    expect(screen.getByTestId('advisor').style.top).not.toBe('');
    blockerY = 260;
    act(() => {
      const batch = rafCallbacks.splice(0);
      for (const cb of batch) cb(performance.now());
    });
    expect(caf.mock.calls.length).toBe(cancelsBeforeDodge);
    mounted.unmount();

    // In phone-slot mode, placement does not schedule a RAF loop at all (AdvisorRing may schedule only when a target exists).
    raf.mockClear();
    act(() => useAdvisor.setState({ enabled: true, seen: [], turnSkipped: EMPTY_TURN_SCOPE }));
    const phone = render(<div className="game mobile-game"><Advisor shell /></div>);
    // Welcome is skipped on phone; hide via guide/paused or check placement style is untouched.
    expect(screen.getByTestId('advisor').style.top).toBe('');
    expect(screen.getByTestId('advisor').style.left).toBe('');
    phone.unmount();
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
    { type: 'SetCityAutomation' as const, city: city.id, focus: 'Economy' as const },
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
  expect(useAdvisor.getState().seen).toContain('cityAutomation');
  expect(useAdvisor.getState().discoveryTurn).toBe(12);
  expect(itemsForTurn(useAdvisor.getState().turnPractised, 12)).toContain('move');
  expect(screen.queryByTestId('advisor')?.dataset.advisorId).not.toBe('mapYields');
  if (scout) expect(screen.queryByTestId('advisor')?.dataset.advisorId).not.toBe('autoExplore');

  // Editing orders on the same turn must not count the move a second time or allow a second discovery lesson.
  act(() => {
    useGame.setState({
      orders: [[
        { type: 'MoveUnit' as const, unit: mover.id, to: stepB! },
        { type: 'SetCityAutomation' as const, city: city.id, focus: 'Economy' as const },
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
