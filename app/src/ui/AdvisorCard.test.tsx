// @vitest-environment jsdom
import { act } from 'react';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { itemKey } from '../data';
import { useGame } from '../store';
import type { PlayerView, UnitView } from '../types';
import { Advisor, AdvisorRing, cardEdgePosition, garrisonCardCity, targetElement, tileCardBlocker, tileCardTops } from './Advisor';
import { readAdvisorPreferences, useAdvisor } from './advisorModel';
import { setOverlay } from '../map/overlays';
import { CitiesButton } from './CitiesOverview';
import { CityPanel } from './CityPanel';
import { UnitPanel } from './UnitPanel';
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
    useAdvisor.setState({ enabled: true, seen: [], skipped: [], skippedTurn: -1 });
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

it('finds the queue strip and each current or future add-to-queue control', () => {
  const mounted = render(<dialog className="tech-modal" open>
    <div className="research-queue">Research queue</div>
    <article className="era-card" data-tech="Masonry"><button data-testid="queue-add">+ Queue</button></article>
  </dialog>);
  const queueTarget = (value: string) => targetElement({ kind: 'control', name: 'queueTech', value });
  expect(targetElement({ kind: 'control', name: 'researchQueue' })?.className).toBe('research-queue');
  expect(queueTarget('Masonry')?.getAttribute('data-testid')).toBe('queue-add');
  expect(queueTarget('Writing')).toBeNull();
  mounted.rerender(<dialog className="tech-modal tree-mode" open><div className="tree-node" data-tech="Masonry">Masonry</div></dialog>);
  expect(queueTarget('Masonry')).toBeNull();
});

it.each([false, true])('targets real tree queue buttons and the later-era confirmation (touch: %s)', (touch) => {
  vi.stubGlobal('matchMedia', () => ({ matches: touch, addEventListener: () => {}, removeEventListener: () => {} }));
  const onQueue = vi.fn();
  render(<dialog className="tech-modal tree-mode" open><button data-testid="research-view-era">This era</button>
    <TechTree view={view} faction={view.players.find((p) => p.id === view.me)!.faction} queue={[]} schedule={[]} goal={null} locked={false}
      onResearchNow={() => {}} onQueue={onQueue} onRemove={() => {}} onGoal={() => {}} /></dialog>);
  const tech = view.research.available[0].tech;
  const pick = (value: string) => targetElement({ kind: 'control', name: 'queueTech', value });
  expect(pick(tech)?.getAttribute('data-testid')).toBe('tree-queue');
  expect(pick(tech)?.closest('.tree-node')).toBeNull();
  fireEvent.click(pick(tech)!);
  expect(onQueue).toHaveBeenCalledWith(tech);
  onQueue.mockClear();
  const later = document.querySelector<HTMLElement>('.tree-node.locked');
  expect(later).toBeTruthy();
  const laterTech = later!.dataset.tech!;
  fireEvent.click(pick(laterTech)!);
  expect(onQueue).not.toHaveBeenCalled();
  expect(screen.getByTestId('tree-ask').textContent).toContain('Finish');
  expect(pick(laterTech)).toBe(screen.getByTestId('tree-ask-queue'));
  fireEvent.click(pick(laterTech)!);
  expect(onQueue).toHaveBeenCalledWith(laterTech);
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
  expect(control('fortify')?.textContent).toContain('Wait');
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

it('points at the "Also" list when the build it recommends is folded inside it', () => {
  document.body.innerHTML = '<div class="city-panel"><details class="unit-line"><summary>Also: Spearman</summary><div class="production-choice" data-item="u:Spearman"><button class="prod">Build</button></div></details></div>';
  expect(control('build', 'u:Spearman')?.tagName).toBe('SUMMARY');
  document.querySelector('details')!.open = true;
  expect(control('build', 'u:Spearman')?.className).toBe('prod');
  document.body.innerHTML = '';
});

it('points at the recommended technology: its tree node first, else its era card Research now', () => {
  const tech = view.research.available[0].tech;
  const pick = () => targetElement({ kind: 'control', name: 'tech', value: tech });
  const tree = render(<dialog className="tech-modal" open><TechTree view={view} faction={view.players.find((p) => p.id === view.me)!.faction} queue={[]} schedule={[]} goal={null} locked={false}
    onResearchNow={() => {}} onQueue={() => {}} onRemove={() => {}} onGoal={() => {}} /></dialog>);
  expect(pick()?.classList.contains('tree-node')).toBe(true);
  expect(pick()?.dataset.tech).toBe(tech);
  tree.unmount();
  document.body.innerHTML = `<dialog class="tech-modal" open><div class="era-card" data-tech="${tech}"><button data-testid="research-now">Research now</button></div></dialog>`;
  expect(pick()?.getAttribute('data-testid')).toBe('research-now');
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
  useAdvisor.setState({ practice: {}, practised: [], practisedTurn: -1 });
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

it('rings the Make an offer button of a city purchase', () => {
  render(<div className="city-panel"><button data-testid="buy-city-offer">Make an offer (400 Gold)</button></div>);
  expect(targetElement({ kind: 'control', name: 'buyCity' })?.textContent).toBe('Make an offer (400 Gold)');
});

it('targets desktop Diplomacy and leaves the phone lesson without a ring', () => {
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
  useAdvisor.setState({ seen: ['welcome', 'report', 'howToWin'], skipped: [] });
  render(<><button className="phone-vp-strip">Victory race</button><Advisor /></>);
  const card = screen.getByTestId('advisor');
  expect(card.dataset.advisorId).toBe('garrisonLock');
  expect(card.textContent).toContain('Your garrison cannot take orders or shoot until Peace');
  expect(targetElement({ kind: 'control', name: 'diplomacy' })).toBeNull();
  expect(screen.queryByTestId('advisor-ring')).toBeNull();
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
    useAdvisor.setState({ enabled: true, seen: seenBeforeDeals, skipped: [], skippedTurn: -1, discoveryTurn: -1 });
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
    useAdvisor.setState({ enabled: true, seen: seenBeforeDeals, skipped: [], skippedTurn: -1, discoveryTurn: -1 });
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

it('stays visible during matching terrain-improvement placement and hides for unrelated placement', () => {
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
      place: { city: city.id, building: null, improvement: 'LumberMill', intent: 'build', pick: null },
    });
    useAdvisor.setState({ enabled: true, seen: ['welcome', 'report', 'howToWin'], skipped: [], skippedTurn: -1, discoveryTurn: -1 });
  });
  render(<div className="game"><section data-testid="city-placement" /><Advisor /></div>);
  const card = screen.getByTestId('advisor');
  expect(card.dataset.advisorId).toBe('tileImprovements');
  expect(card.classList.contains('in-placement')).toBe(true);
  expect(card.textContent).toContain('Step 2 of 2');
  expect(card.textContent).toContain('Click the marked tile.');
  expect(screen.queryByRole('button', { name: 'Got it' })).toBeNull();
  expect(screen.getByRole('button', { name: 'Not now' })).toBeTruthy();
  // Unrelated placement hides the advisor cleanly.
  act(() => useGame.setState({ place: { city: city.id, building: 'GreatLibrary', improvement: null, intent: 'build', pick: null } }));
  expect(screen.queryByTestId('advisor')).toBeNull();
});

