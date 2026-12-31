// @vitest-environment happy-dom
import { act, cleanup, render } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { itemKey } from '../data';
import { useGame } from '../store';
import type { PlayerView, UnitView } from '../types';
import { openMarketChip, stepInstruction, targetElement } from './Advisor';
import { discoverySuggestion } from './advisorDiscovery';
import { CityPanel } from './CityPanel';
import { UnitPanel } from './UnitPanel';
import { SupplyChips } from './SupplyChips';
import { stockRow } from '../test/stockFixture';
import { AirWing } from './AirWing';
import { PingControl } from './PingControl';
import { CitiesButton } from './CitiesOverview';
import { RivalsTable } from './RivalsTable';
import { buildVpModel } from '../vpModel';
import { empireTitle } from '../empires';
import { withThe } from '../resources';
import { TableControls } from '../map/TableControls';
import { NORMAL, setStance, useStance } from '../map/stance';
import { LensSwitcher } from '../map/LensSwitcher';
let view: PlayerView;
beforeEach(async () => {
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {}, removeEventListener: () => {} }));
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} });
  vi.spyOn(HTMLElement.prototype, 'getClientRects').mockImplementation(() => [new DOMRect(0, 0, 100, 30)] as unknown as DOMRectList);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('4545', 'Athens', 'India', 'Ada', 'Bo'));
  view = client.view(0);
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ client, views: [view], humans: [view.me], orders: [[]], errors: [[]], ready: [false] });
});
afterEach(() => { cleanup(); vi.restoreAllMocks(); vi.unstubAllGlobals(); });
it('rings the real Automate and production queue controls', () => {
  const city = view.cities.find((c) => c.owner === view.me)!;
  render(<CityPanel city={city} view={view} />);
  expect(targetElement({ kind: 'control', name: 'automate' })?.getAttribute('aria-label')).toBe(`Automate ${city.name}`);
  const item = city.detail!.options.find((o) => o.item.kind === 'Building')!.item;
  // With a mouse there is no + Queue button: the lesson rings the card's Build, which Shift+click queues.
  expect(targetElement({ kind: 'control', name: 'queueBuild', value: itemKey(item) })?.getAttribute('aria-label')).toMatch(/^Build /);
});
it('rings the button that gives a city to a province', () => {
  const city = view.cities.find((c) => c.owner === view.me)!;
  const own = { ...view, rule_experiments: { ...view.rule_experiments, provinces: true }, provinces: { hand_run: [city.id], provinces: [], next_name: null, replacements: [], offer: false, free_choice: true } };
  render(<CityPanel city={city} view={own} />);
  expect(targetElement({ kind: 'control', name: 'joinProvince' })?.textContent).toBe('Join a province');
});
it('on a touch screen the queue lesson rings + Queue, not Build', () => {
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: query.includes('coarse'), addEventListener: () => {}, removeEventListener: () => {} }));
  const city = view.cities.find((c) => c.owner === view.me)!;
  render(<CityPanel city={city} view={view} />);
  const item = city.detail!.options.find((o) => o.item.kind === 'Building')!.item;
  expect(targetElement({ kind: 'control', name: 'queueBuild', value: itemKey(item) })?.getAttribute('aria-label')).toMatch(/^Queue /);
});
it('rings Heal and Auto-fire on real unit controls', () => {
  const city = view.cities.find((c) => c.owner === view.me)!;
  const original = view.units.find((u) => u.owner === view.me)!;
  const unit: UnitView = { ...original, kind: 'Archer', military: true, ranged: 3, range: 2, hp: 60, pos: city.pos, standing_order: null };
  render(<div className="unit-panel"><UnitPanel unit={unit} view={view} /></div>);
  expect(targetElement({ kind: 'control', name: 'heal' })?.textContent).toContain('Heal');
  expect(targetElement({ kind: 'control', name: 'autoFire' })?.textContent).toContain('Auto-fire from city');
});

it('rings modernization, aircraft recon and a supported teammate ping', () => {
  const city = view.cities.find((c) => c.owner === view.me)!;
  const original = view.units.find((u) => u.owner === view.me)!;
  view.research.known.push('Feudalism'); view.economy.gold = 1000;
  const unit: UnitView = { ...original, kind: 'Spearman', military: true, pos: city.pos, upgrade_to: 'Pikeman', upgrade_cost: 80, upgrade_breakdown: null, siege_offer: { price: { total: 80, parts: [['Siege', 80]] }, blocker: null } };
  const mounted = render(<div className="unit-panel"><UnitPanel unit={unit} view={view} /></div>);
  expect(targetElement({ kind: 'control', name: 'upgrade' })?.textContent).toContain('Upgrade to');
  expect(targetElement({ kind: 'control', name: 'siege' })?.textContent).toContain('Siege');
  view.aircraft = [{ id: 500, owner: view.me, kind: 'Biplane', city: city.id, hp: 100 }];
  mounted.rerender(<AirWing city={city} view={view} planeId={500} />);
  expect(targetElement({ kind: 'control', name: 'airRecon' })?.textContent).toContain('Recon');
  view.aircraft = [{ id: 500, owner: view.me, kind: 'Biplane', city: city.id, hp: 40, resting_heal: { total: 20, parts: [['Resting in its hangar', 20]] } }];
  mounted.rerender(<AirWing city={city} view={view} planeId={500} />);
  expect(targetElement({ kind: 'control', name: 'heal' })?.textContent).toContain('Heal');
  useGame.setState({ canPing: () => true });
  mounted.rerender(<PingControl />);
  expect(targetElement({ kind: 'control', name: 'ping' })?.textContent).toContain('Ping');
});

it('rings Cities and the map chooser before its hidden Yields control', () => {
  const mounted = render(<><CitiesButton /><LensSwitcher lens="default" onChange={() => {}} sites={[]} onInspect={() => {}} settlerId={null} players={view.players} me={view.me} collapsed /></>);
  expect(targetElement({ kind: 'control', name: 'cities' })?.textContent).toContain('Cities');
  expect(targetElement({ kind: 'control', name: 'mapYields' })?.className).toContain('lens-toggle');
  mounted.rerender(<LensSwitcher lens="default" onChange={() => {}} sites={[]} onInspect={() => {}} settlerId={null} players={view.players} me={view.me} />);
  expect(targetElement({ kind: 'control', name: 'mapYields' })?.getAttribute('data-overlay')).toBe('yields');
});

it.each(['topbar', 'd-strip'])('rings the real chip of a stockpile in the .%s bar', (bar) => {
  view.stockpiles = [stockRow('Iron', 4), stockRow('Coal', 20)];
  render(<div className={bar}><SupplyChips view={view} /></div>);
  expect(targetElement({ kind: 'control', name: 'stockpile', value: 'Iron' })?.className).toContain('supply-iron');
});

it('rings the way to the world market in a stockpile’s open tip', () => {
  view.stockpiles = [stockRow('Iron', 60)];
  view.market = [{ kind: 'Iron', q: 0, buy_price: 480, sell_price: 320, can_sell: 60 }];
  render(<div className="topbar"><SupplyChips view={view} /></div>);
  const link = (name: 'marketBuy' | 'marketSell' = 'marketSell') => targetElement({ kind: 'control', name, value: 'Iron' });
  const chip = link();
  expect(chip?.className).toContain('supply-iron');
  act(() => chip!.click());
  expect(link()?.textContent).toBe('Sell Iron');
  expect(link('marketBuy')?.textContent).toBe('Buy Iron');
});

it('rings the Pillage action button on UnitPanel when pillage is available', () => {
  const original = view.units.find((u) => u.owner === view.me)!;
  const unit: UnitView = {
    ...original,
    kind: 'Horseman',
    military: true,
    hp: 65,
    pillage: { improvement: 'Farm', heal: 50, gold: 0 },
  };
  render(<div className="unit-panel"><UnitPanel unit={unit} view={view} /></div>);
  expect(targetElement({ kind: 'control', name: 'pillage' })?.textContent).toContain('Pillage Farm');
});

it('rings the inline veteran promotion picker on UnitPanel when promotion_choices is available', () => {
  const original = view.units.find((u) => u.owner === view.me)!;
  const unit: UnitView = {
    ...original,
    kind: 'Spearman',
    military: true,
    xp: 15,
    promotion_choices: ['Bulwark', 'Shock'],
  };
  render(<div className="unit-panel"><UnitPanel unit={unit} view={view} /></div>);
  const el = targetElement({ kind: 'control', name: 'promote' });
  expect(el?.getAttribute('data-testid')).toBe('veteran-promotion-picker');
  expect(el?.textContent).toContain('Bulwark');
  expect(el?.textContent).toContain('Shock');
});

it('rings the inline veteran rename button on UnitPanel when a level-3+ military unit is selected', () => {
  const original = view.units.find((u) => u.owner === view.me)!;
  const unit: UnitView = {
    ...original,
    kind: 'Spearman',
    military: true,
    level: 3,
    name: null,
  };
  render(<div className="unit-panel"><UnitPanel unit={unit} view={view} /></div>);
  const el = targetElement({ kind: 'control', name: 'renameVeteran' });
  expect(el?.getAttribute('data-testid')).toBe('unit-rename-btn');
  expect(el?.textContent).toContain('Name unit');
});

it('rings the exact rival row named in the diplomacy lesson even when another met rival leads on VP', () => {
  const rivals = view.players.filter((p) => p.team !== view.team && p.alive);
  expect(rivals.length).toBeGreaterThanOrEqual(2);
  const [firstMet, higherVp] = rivals;
  // Contact order has firstMet before higherVp, while VP standings place higherVp first in the sidebar.
  view.turn = 8;
  view.diplomacy.met = [view.team, firstMet.team, higherVp.team];
  for (const s of view.standings) {
    if (s.team === higherVp.team) s.vp = 8;
    else if (s.team === firstMet.team) s.vp = 1;
  }
  const advice = discoverySuggestion({ view, orders: [], selection: null, humans: 1, touch: false, plan: [] }, ['welcome', 'report', 'howToWin'], [], {});
  expect(advice?.id).toBe('diplomacy');
  const namedRival = empireTitle(view, firstMet.team);
  expect(advice!.title).toBe(`Talk to ${withThe(namedRival)}`);
  expect(advice!.steps[0].instruction).toContain(namedRival);

  const model = buildVpModel(view);
  render(
    <div className="game">
      <section className="panel vp">
        <RivalsTable view={view} model={model} relationOf={() => ({ kind: 'peace', text: 'Peace', title: 'At Peace' })} onOpen={() => {}} />
        <footer className="rivals-foot"><button>Diplomacy</button></footer>
      </section>
    </div>,
  );
  // Confirm higherVp is indeed rendered before firstMet in the sidebar table.
  const rows = [...document.querySelectorAll<HTMLElement>('.game .panel.vp .rivals button.rv-row')];
  expect(rows[0].dataset.rivalTeam).toBe(String(higherVp.team));
  expect(rows.some((r) => r.dataset.rivalTeam === String(firstMet.team))).toBe(true);

  // Confirm the advisor ring lands on firstMet's row, matching the lesson text.
  const target = advice!.steps[0].target;
  expect(target?.kind).toBe('control');
  const ringed = target?.kind === 'control' ? targetElement(target) : null;
  expect(ringed?.dataset.rivalTeam).toBe(String(firstMet.team));
  expect(ringed?.textContent).toContain(namedRival);
});

it('rings the exact rival row named in the Diplomatic Deals lesson', () => {
  const rivals = view.players.filter((p) => p.team !== view.team && p.alive);
  const [dealRival, otherRival] = rivals;
  view.turn = 8;
  view.diplomacy.deals = true;
  view.diplomacy.met = [view.team, otherRival.team, dealRival.team];
  view.diplomacy.actions = [
    { order: { type: 'ProposeTreaty', to: dealRival.team, kind: 'OpenBorders' }, effective_turn: 9, cost: 0, blocked_reason: null },
  ];
  const advice = discoverySuggestion({ view, orders: [], selection: null, humans: 1, touch: false, plan: [] }, ['welcome', 'report', 'howToWin', 'diplomacy'], [], {});
  expect(advice?.id).toBe('deals');
  const namedRival = empireTitle(view, dealRival.team);
  expect(advice!.title).toBe(`Negotiate deals with ${withThe(namedRival)}`);

  const model = buildVpModel(view);
  render(
    <div className="game">
      <section className="panel vp">
        <RivalsTable view={view} model={model} relationOf={() => ({ kind: 'peace', text: 'Peace', title: 'At Peace' })} onOpen={() => {}} />
        <footer className="rivals-foot"><button>Diplomacy</button></footer>
      </section>
    </div>,
  );
  const target = advice!.steps[0].target;
  expect(target?.kind).toBe('control');
  const ringed = target?.kind === 'control' ? targetElement(target) : null;
  expect(ringed?.dataset.rivalTeam).toBe(String(dealRival.team));
  expect(ringed?.textContent).toContain(namedRival);
});

it('rings the Diplomacy control for the Quick Trade comparison lesson', () => {
  const [r1, r2] = view.players.filter((p) => p.team !== view.team && p.alive);
  view.turn = 10;
  view.diplomacy.deals = true;
  view.diplomacy.met = [view.team, r1.team, r2.team];
  view.diplomacy.actions = [
    { order: { type: 'ProposeTreaty', to: r1.team, kind: 'OpenBorders' }, effective_turn: 11, cost: 0, blocked_reason: null },
    { order: { type: 'ProposeTreaty', to: r2.team, kind: 'OpenBorders' }, effective_turn: 11, cost: 0, blocked_reason: null },
  ];
  const advice = discoverySuggestion(
    { view, orders: [], selection: null, humans: 1, touch: false, canSuggestDeal: true, plan: [] },
    ['welcome', 'report', 'howToWin', 'diplomacy', 'deals'],
    [],
    {},
  );
  expect(advice?.id).toBe('quickTrade');

  const model = buildVpModel(view);
  render(
    <div className="game">
      <section className="panel vp">
        <RivalsTable view={view} model={model} relationOf={() => ({ kind: 'peace', text: 'Peace', title: 'At Peace' })} onOpen={() => {}} />
        <footer className="rivals-foot"><button>Diplomacy</button></footer>
      </section>
    </div>,
  );
  const target = advice!.steps[0].target;
  expect(target?.kind).toBe('control');
  const ringed = target?.kind === 'control' ? targetElement(target) : null;
  expect(ringed?.textContent?.trim()).toBe('Diplomacy');
});

it('rings the Grow instead control on an Egyptian building CityPanel (and falls back to Project:Grow)', () => {
  const me = view.players.find((p) => p.id === view.me)!;
  me.faction = 'Egypt';
  const city = view.cities.find((c) => c.owner === view.me)!;
  city.population = 2;
  const d = city.detail!;
  d.producing = { kind: 'Building', building: 'Granary' };
  d.turns_to_grow = null;
  // As the engine words it: 3 surplus Food goes into the build.
  d.yields = { ...d.yields, total: { ...d.yields.total, food: 4, production: 3 },
    sources: [...d.yields.sources, { label: 'The Nile: surplus Food builds instead of growing', yields: { food: -3, production: 3, gold: 0, science: 0 } }] };
  d.options.push({ ...d.options[0], item: { kind: 'Project', project: 'Grow' }, turns: 0, resource_blocker: null });

  const mounted = render(<CityPanel city={city} view={view} />);
  const ringed = targetElement({ kind: 'control', name: 'egyptGrow' });
  expect(ringed?.getAttribute('data-testid')).toBe('egypt-grow-instead');
  expect(ringed?.textContent).toContain('Grow instead');

  // When the city is not actively building (so egypt-grow-instead is absent), it falls back to the Grow project card button.
  d.producing = null;
  mounted.rerender(<CityPanel city={city} view={view} />);
  const fallback = targetElement({ kind: 'control', name: 'egyptGrow' });
  expect(fallback?.getAttribute('aria-label')).toBe('Run Grow');
});

it('rings the coalition pledge when it shows, else the strip\'s Join the coalition button', () => {
  const { container } = render(<div className="game"><section className="panel vp"><div data-testid="coalition-strip">
    <button data-testid="pledge-coalition">Join the coalition</button>
    <button className="link" data-testid="join-coalition">Declare War on the Germans</button>
  </div></section></div>);
  expect(targetElement({ kind: 'control', name: 'coalition' })?.getAttribute('data-testid')).toBe('pledge-coalition');
  container.querySelector('[data-testid="pledge-coalition"]')!.remove();
  expect(targetElement({ kind: 'control', name: 'coalition' })?.getAttribute('data-testid')).toBe('join-coalition');
});

it("rings the 3D map's buttons, then Reset view once the view has moved, and nothing in 2D", () => {
  const target = () => targetElement({ kind: 'control', name: 'tableView' });
  render(<TableControls />);
  expect(target()).toBeNull();
  act(() => useStance.setState({ stance: NORMAL }));
  expect(target()?.getAttribute('aria-label')).toBe('Turn and tilt the map');
  act(() => setStance({ lean: 60, turn: 30 }));
  expect(target()?.textContent).toBe('Reset view');
  act(() => setStance(NORMAL));
  expect(target()?.getAttribute('aria-label')).toBe('Turn and tilt the map');
  act(() => useStance.setState({ stance: null }));
  expect(target()).toBeNull();
});
it('where a narrow touch screen lists the materials, the shortage lesson rings the button, then the row', () => {
  document.body.insertAdjacentHTML('beforeend', '<div class="topbar"><button class="materials-button">Materials</button></div>');
  try {
    const target = { kind: 'control', name: 'stockpile', value: 'Iron' } as const, step = { instruction: 'Tap Iron to see where it comes from.', target };
    expect(targetElement(target)?.textContent).toBe('Materials');
    expect(stepInstruction(step, targetElement(target))).toBe('Tap Materials, then Iron to see where it comes from.');
    expect(stepInstruction({ instruction: 'Tap Iron, then − to keep less.', target }, targetElement(target))).toBe('Tap Materials, then Iron, then − to keep less.');
    document.body.insertAdjacentHTML('beforeend', '<div class="materials-list"><details data-material="Iron"><summary>Iron 4</summary></details></div>');
    expect(targetElement(target)?.textContent).toBe('Iron 4');
    expect(stepInstruction(step, targetElement(target))).toBe('Tap Iron to see where it comes from.');
    // Every row's way to the market is on the page; only an open row shows it.
    const row = document.querySelector('details')!, market = { kind: 'control', name: 'marketBuy', value: 'Iron' } as const;
    row.insertAdjacentHTML('beforeend', '<button data-testid="stockpile-buy-Iron">Buy Iron</button>');
    expect(openMarketChip()).toBeNull();
    expect(targetElement(market)?.textContent).toBe('Iron 4');
    row.open = true;
    expect(openMarketChip()).toBe('Iron');
    expect(targetElement(market)?.textContent).toBe('Buy Iron');
  } finally { document.querySelectorAll('.topbar, .materials-list').forEach((e) => e.remove()); }
});
