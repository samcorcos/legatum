// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { needyCities, sectionColumns, sectionGroups } from '../empireCities';
import type { CityAlarm } from '../siege';
import { useGame } from '../store';
import { stockRow } from '../test/stockFixture';
import { FixtureClient } from '../test/fixtureEngine';
import type { Order, PlayerView } from '../types';
import { answerForge } from '../governorAnswer';
import * as missions from '../missions/model';
import { pendingDecisions } from '../turnFlow';
import { CitiesButton, CitiesOverview } from '../ui/CitiesOverview';
import { panelWidth, shareShown, useEmpire } from './empire';
import { EmpireCities } from './EmpireCities';
import { EmpirePanel } from './EmpirePanel';
import { EmpireView } from './EmpireView';
import { showEmpire, showGood } from './empireOpen';
import { inCities, resetPanel, showCities, toggleCities, useEmpirePanel } from './empirePanelShown';

/** Whether the page has the Empire view at all (not with `?empirezoom=0`). */
const page = vi.hoisted(() => ({ on: false }));
vi.mock('../empireUnlock', async (original) => ({ ...(await original<object>()), empireSwitchOn: () => page.on }));

let root: Root, host: HTMLDivElement, view: PlayerView;
const spearman = { kind: 'Unit', unit: 'Spearman' } as const;
const mine = () => view.cities.filter((c) => c.owner === view.me);
const ids = () => [...host.querySelectorAll<HTMLElement>('[data-testid="empire-city"]')].map((r) => Number(r.dataset.city));
const row = (id: number) => host.querySelector<HTMLElement>(`[data-city="${id}"]`)!;
const button = (text: string) => [...host.querySelectorAll('button')].find((b) => b.textContent!.trim() === text)!;

beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  localStorage.removeItem('legatum.cities-sort.v1');
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  view = structuredClone(client.view(0));
  const first = mine()[0]!;
  first.detail!.producing = { ...spearman };
  for (let i = 1; i < 25; i++) view.cities.push({ ...structuredClone(first), id: first.id + 100 * i, name: `City ${i}`, is_capital: false, population: i });
  mine().forEach((c, i) => { c.detail!.yields.total.production = i; });
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ screen: 'game', client, views: [view], humans: [view.me], seat: 0, orders: [[]], errors: [[]] });
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => {
  act(() => root.unmount());
  host.remove();
  useEmpire.setState({ ready: false, empire: false });
  resetPanel();
  page.on = false;
  vi.unstubAllGlobals();
});
const draw = () => act(() => root.render(<EmpireCities view={view} />));

it('lists cities that build nothing or lack a material first, whatever the order', () => {
  const [, idle, waits] = mine();
  Object.assign(idle!.detail!, { producing: null, production_queue: [] });
  const option = waits!.detail!.options[0]!;
  option.resource_blocker = 'Needs 20 Niter: you have 12.';
  Object.assign(waits!.detail!, { producing: null, production_queue: [option.item] });
  draw();
  expect(ids()).toHaveLength(25);
  expect(ids().slice(0, 2).sort((a, b) => a - b)).toEqual([idle!.id, waits!.id]);
  expect(row(idle!.id).textContent).toContain('Choose a build');
  expect(row(waits!.id).textContent).toContain('8 Niter short');
  expect(host.querySelectorAll('.needs')).toHaveLength(needyCities(view, [], pendingDecisions(view, [])));
  act(() => button('City').click());
  expect(new Set(ids().slice(0, 2))).toEqual(new Set([idle!.id, waits!.id]));
  const rest = ids().slice(2).map((id) => view.cities.find((c) => c.id === id)!.name);
  expect(rest).toEqual([...rest].sort((a, b) => a.localeCompare(b, undefined, { numeric: true })));
});

it('puts a city an enemy can take before those that build nothing, with its own mark', () => {
  const [, idle, taken, calm] = mine(), d = (c: typeof idle) => c!;
  Object.assign(d(idle).detail!, { producing: null, production_queue: [] });
  const alarm = (cityId: number, level: string) => ({ kind: 'attack', cityId, forecast: { level, text: 'May fall in about 4 turns' } }) as unknown as CityAlarm;
  const asked = pendingDecisions(view, []), groups = sectionGroups(view, [], asked, [alarm(taken!.id, 'holding'), alarm(calm!.id, 'quiet')], { key: 'name', dir: 'asc' });
  expect(groups[0]!.rows.map((r) => [r.id, r.need!.text])).toEqual([[taken!.id, 'Under attack'], [idle!.id, 'Choose a build']]);
  // The most endangered city leads, whatever the table is sorted by.
  for (const two of [[taken!, calm!], [calm!, taken!]]) expect(sectionGroups(view, [], asked, two.map((c) => alarm(c.id, 'holding')), { key: 'name', dir: 'asc' })[0]!.rows.map((r) => r.id)).toEqual([...two.map((c) => c.id), idle!.id]);
});

it('keeps a governor’s question about a Forge in the top group until it is answered', () => {
  const city = mine()[4]!, forge = { kind: 'Building', building: 'Forge' } as const;
  view.provinces = { hand_run: [], provinces: [{ id: 3, name: 'Bihar', focus: 'Food', cities: [city.id] }], next_name: null, replacements: [], offer: false } as PlayerView['provinces'];
  Object.assign(city.detail!, { province: 3, asks_forge: true, options: [{ ...city.detail!.options[0]!, item: forge, resource_blocker: null }] });
  const first = (orders: Order[]) => { const g = sectionGroups(view, orders, [], [], { key: 'name', dir: 'asc' })[0]!; return g.key === 'first' ? g.rows.map((r) => r.need!.text) : []; };
  expect(first([])).toEqual(['Forge?']);
  expect(first([{ type: 'DeclineForge', city: city.id } as Order])).toEqual([]);
});

it('opens the city’s own panel beside the map, and keeps the list', () => {
  useEmpire.setState({ empire: true });
  draw();
  const before = useGame.getState().focus, id = mine()[3]!.id;
  act(() => row(id).click());
  expect(useGame.getState().selection).toEqual({ kind: 'city', id });
  expect(useGame.getState().focus).toBe(before);
  expect(row(id).className).toContain('open');
});

it('takes a close map to the city chosen beside it, and stays open', () => {
  useEmpirePanel.setState({ beside: true });
  draw();
  const city = mine()[3]!;
  act(() => row(city.id).click());
  expect(useGame.getState().focus?.hex).toEqual(city.pos);
  expect(useEmpirePanel.getState().beside).toBe(true);
});

it('opens the city from any cell of its row, those with an explanation too, and the name says what it needs', () => {
  const city = mine()[4]!, forge = { kind: 'Building', building: 'Forge' } as const;
  Object.assign(city.detail!, { asks_forge: true, options: [{ ...city.detail!.options[0]!, item: forge, resource_blocker: null }] });
  view.provinces = { hand_run: [], provinces: [{ id: 3, name: 'Bihar', focus: 'Food', cities: [city.id] }], next_name: null, replacements: [], offer: false } as PlayerView['provinces'];
  city.detail!.province = 3;
  act(() => useEmpirePanel.setState({ wide: true }));
  draw();
  for (const cell of ['build', 'population', 'defence']) {
    act(() => useGame.setState({ selection: null }));
    act(() => row(city.id).querySelector<HTMLElement>(`.ec-${cell} .tip-trigger`)!.click());
    expect(useGame.getState().selection, cell).toEqual({ kind: 'city', id: city.id });
  }
  expect(row(city.id).querySelector('button')!.getAttribute('aria-label')).toBe(`Open ${city.name}. The governor asks to build a Forge.`);
  expect(row(city.id).querySelectorAll('[tabindex="0"]')).toHaveLength(0);
});

it('asks someone who only watches for nothing', () => {
  Object.assign(mine()[1]!.detail!, { producing: null, production_queue: [] });
  const observer = useGame.getState().observer;
  act(() => useGame.setState({ observer: { ...observer, active: true, perspective: view.me } }));
  draw();
  expect([ids().length, host.querySelectorAll('.needs').length]).toEqual([25, 0]);
  const tabs = () => { act(() => root.render(<EmpirePanel view={view} />)); return [...host.querySelectorAll('.ep-nav button')].map((b) => b.textContent); };
  act(() => useEmpirePanel.setState({ section: 'Cities' }));
  expect([tabs(), host.querySelectorAll('.last-turn').length]).toEqual([['Overview', 'Cities', 'Army', 'Trade', 'Diplomacy'], 0]);
  // Nor does a material: no shortage is marked, whatever a city waits for.
  const first = mine()[0]!.detail!, item = first.options.find((o) => JSON.stringify(o.item) === JSON.stringify(spearman))!;
  Object.assign(first, { producing: null, production_queue: [item.item] });
  item.resource_blocker = 'Needs 10 Iron: you have 4.';
  view.stockpiles = [stockRow('Iron', 4)];
  const shortages = () => { act(() => root.render(<EmpirePanel view={view} />)); return host.querySelectorAll('.ep-materials .short').length; };
  act(() => useEmpirePanel.setState({ section: 'Overview' }));
  expect(shortages()).toBe(0);
  act(() => useGame.setState({ observer }));
  expect(shortages()).toBe(1);
  view = { ...view, finished: true } as PlayerView;
  expect(shortages()).toBe(0);
  view = { ...view, finished: false } as PlayerView;
  act(() => useEmpirePanel.setState({ section: 'Cities' }));
  // God view is nobody's, as in the top bar.
  act(() => useGame.setState({ observer: { ...observer, active: true, perspective: 'god' } }));
  expect([tabs(), ids()]).toEqual([['Overview', 'Trade', 'Diplomacy'], []]);
  // Nor does a finished game, or a player who is out.
  act(() => useGame.setState({ observer }));
  view = { ...view, finished: true } as PlayerView;
  expect(tabs()).toEqual(['Overview', 'Cities', 'Army', 'Trade', 'Diplomacy']);
  view = { ...view, cities: [] };
  tabs();
  expect(host.querySelector('.ec-none')!.textContent).toBe('No cities.');
});

it('marks the cities the turn button asks for, once this turn’s orders apply', () => {
  const [plain, emptied, cleared, joins, held, resists, razed, mission, refused] = mine(), granary = plain!.detail!.options[0]!;
  const musket = { ...structuredClone(granary), item: { kind: 'Unit', unit: 'Musketman' } as const, resource_blocker: 'Needs 20 Niter: you have 12.' };
  const queue = (c: typeof plain, item: typeof granary.item | null) => Object.assign(c!.detail!, { producing: null, production_queue: item ? [item] : [], options: [structuredClone(granary), musket] });
  queue(emptied, granary.item);
  for (const c of [cleared, joins, held, resists]) queue(c, musket.item);
  for (const c of [razed, mission]) queue(c, null);
  queue(refused, null);
  held!.occupation_lock = 1;
  resists!.detail!.resistance = 3;
  Object.assign(razed!, { population: 1, is_capital: false, razing: true });
  view.provinces = { hand_run: mine().map((c) => c.id), provinces: [], next_name: null, replacements: [], offer: false } as PlayerView['provinces'];
  const none = (c: typeof plain): Order => ({ type: 'SetProductionQueue', city: c!.id, queue: [] });
  const orders = [none(emptied), none(cleared), { type: 'JoinProvince', city: joins!.id }, { type: 'SetProduction', city: refused!.id, item: granary.item }] as Order[];
  const errors = [{ index: 3, message: 'Hamburg cannot start Granary: Needs 10 Niter: you have 4.' }];
  act(() => useGame.setState({ views: [view], orders: [orders], errors: [errors] }));
  draw();
  const asked = pendingDecisions(view, orders, errors).filter((d) => d.kind === 'city').map((d) => 'id' in d && d.id);
  const marked = [...host.querySelectorAll<HTMLElement>('.needs')].map((r) => Number(r.dataset.city));
  expect(new Set(marked)).toEqual(new Set(asked));
  expect(marked).toEqual(expect.arrayContaining([emptied!.id, cleared!.id, refused!.id]));
  // A city in resistance asks for a build on the turn button too.
  expect(marked).toContain(resists!.id);
  for (const c of [joins, held, razed]) expect(marked).not.toContain(c!.id);
  for (const c of [emptied, cleared]) expect(row(c!.id).querySelector('.ec-build')!.textContent).toBe('Choose a build');
  expect(row(joins!.id).textContent).toContain('Joins a province');
  expect(row(refused!.id).textContent).toContain('Can’t build');
});

it('leaves a city alone that its mission gives work', () => {
  const city = mine()[3]!, next = city.detail!.options[0]!.item;
  Object.assign(city.detail!, { producing: null, production_queue: [] });
  const work = vi.spyOn(missions, 'missionWork').mockImplementation((_, id) => (id === city.id ? { name: 'Nine Ways', next } : null));
  draw();
  expect(host.querySelectorAll('.needs')).toHaveLength(0);
  expect(row(city.id).querySelector('small')?.textContent).toBe('next');
  work.mockRestore();
});

it('stays in the list after a governor’s question is answered, though a unit waits', () => {
  const [, city, idle] = mine(), forge = { kind: 'Building', building: 'Forge' } as const, option = city!.detail!.options[0]!;
  Object.assign(city!.detail!, { province: 3, asks_forge: true, options: [{ ...option, item: forge, resource_blocker: null }] });
  Object.assign(idle!.detail!, { producing: null, production_queue: [] });
  view.turn = 5;
  view.provinces = { hand_run: [], provinces: [{ id: 3, name: 'Bihar', focus: 'Food', cities: [city!.id] }], next_name: null, replacements: [], offer: false } as PlayerView['provinces'];
  act(() => useGame.setState({ views: [view], selection: { kind: 'city', id: city!.id } }));
  useEmpire.setState({ empire: true });
  useEmpirePanel.setState({ section: 'Cities' });
  expect(pendingDecisions(view, [])[0]!.kind).toBe('unit');
  act(() => answerForge(city!, false));
  expect(useGame.getState().selection).toEqual({ kind: 'city', id: idle!.id });
  // With no city left to choose for, neither a unit nor the research that waits takes the player away.
  act(() => useGame.setState({ orders: [[]], errors: [[]], selection: { kind: 'city', id: city!.id } }));
  Object.assign(idle!.detail!, { producing: { ...spearman } });
  act(() => answerForge(city!, false));
  expect([useGame.getState().selection, useGame.getState().techOpen]).toEqual([null, false]);
});

it.each(['city', 'unit', 'air'] as const)('goes back to the narrow panel in a window too narrow for it and an open %s panel, and comes back when that closes', (kind) => {
  act(() => useEmpirePanel.setState({ wide: true }));
  draw();
  const width = window.innerWidth, columns = () => host.querySelectorAll('thead th').length;
  const resize = (w: number) => act(() => { Object.assign(window, { innerWidth: w }); window.dispatchEvent(new Event('resize')); });
  resize(1300);
  act(() => useGame.setState({ selection: { kind, id: mine()[0]!.id } }));
  resize(1280);
  expect(columns()).toBe(8);
  resize(1279);
  expect(columns()).toBe(5);
  act(() => useGame.setState({ selection: null }));
  expect(columns()).toBe(8);
  resize(width);
});

it('puts the map buttons back on the close map, and the panel back for another game', () => {
  useEmpire.setState({ ready: true });
  act(() => root.render(<div className="game"><EmpireView /></div>));
  const game = host.querySelector<HTMLElement>('.game')!, at = (name: string) => game.style.getPropertyValue(name);
  Object.assign(window, { matchMedia: () => ({ matches: true, addEventListener() {}, removeEventListener() {} }) });
  act(() => shareShown(1));
  act(() => useEmpirePanel.setState({ section: 'Cities', wide: true }));
  act(() => window.dispatchEvent(new Event('resize')));
  expect([panelWidth(), at('--ep-beside')]).toEqual([560, '560px']);
  act(() => shareShown(0));
  expect(at('--ep-beside')).toBe('352px');
  act(() => shareShown(1));
  act(() => useGame.setState({ client: new FixtureClient() }));
  expect([panelWidth(), at('--ep-beside'), at('--ep-w'), useEmpirePanel.getState().section]).toEqual([352, '352px', '352px', 'Overview']);
  act(() => shareShown(0));
  useEmpire.setState({ ready: false });
});

it('says how long the Royal Tomb stops every city', () => {
  view.actions = { ...view.actions, tomb: { working: true, turns: 6, target: 15 } } as unknown as PlayerView['actions'];
  draw();
  expect(host.querySelector('[data-testid="empire-tomb"]')?.textContent).toMatch(/^Royal Tomb · 6 of 15 turns: no city builds/);
  // A mission that moves the work this turn starts its turns over.
  const moved = { ...view, actions: { ...view.actions, tomb: { ...view.actions!.tomb!, turns: 0 } } }, laid = vi.spyOn(missions, 'missionsLaid').mockReturnValue(moved);
  draw();
  expect(host.querySelector('[data-testid="empire-tomb"]')?.textContent).toMatch(/^Royal Tomb · 0 of 15 turns/);
  laid.mockRestore();
});

it('names the top bar’s button after what it opens', () => {
  act(() => root.render(<CitiesButton />));
  const b = () => host.querySelector('button')!;
  expect([b().title, b().getAttribute('aria-haspopup')]).toEqual(['Every city of yours, plus your army and upgrades (C)', 'dialog']);
  page.on = true;
  act(() => useEmpire.setState({ empire: true }));
  expect([b().title, b().getAttribute('aria-haspopup'), b().getAttribute('aria-expanded')]).toEqual(['Your cities and army (C)', null, 'false']);
  act(() => b().click());
  expect(b().getAttribute('aria-expanded')).toBe('true');
  expect(b().getAttribute('aria-keyshortcuts')).toBe('C');
});

it('calls no city yours to someone who watches through an empire’s eyes, and names no key that does nothing', () => {
  Object.assign(mine()[1]!.detail!, { producing: null, production_queue: [] });
  act(() => useGame.setState({ observer: { ...useGame.getState().observer, active: true, perspective: view.me } }));
  act(() => root.render(<><CitiesButton /><CitiesOverview /></>));
  const b = () => host.querySelector('button')!;
  expect([b().title, b().getAttribute('aria-keyshortcuts')]).toEqual(['Every city of this empire, plus its army and upgrades', null]);
  act(() => useGame.setState({ citiesOpen: true }));
  expect([...host.querySelectorAll('.co-idle')].map((c) => c.textContent)).toEqual(['!Idle']);
  expect(host.querySelector('.co-kick')!.textContent).toMatch(/^\s*Empire · turn/);
  view = { ...view, provinces: { hand_run: mine().slice(0, 5).map((c) => c.id), provinces: [{ id: 3, name: 'Bihar', focus: 'Food', cities: mine().slice(5).map((c) => c.id) }], next_name: null, replacements: [], offer: false } } as PlayerView;
  act(() => useGame.setState({ views: [view] }));
  expect([...host.querySelectorAll('.co-group b')].map((h) => h.textContent)).toEqual(['Run by hand', 'Bihar']);
  page.on = true;
  act(() => useEmpire.setState({ empire: true }));
  expect([b().title, b().getAttribute('aria-keyshortcuts')]).toEqual(['This empire’s cities and army', null]);
});

it('says who runs each group in plain words to someone who only watches, with nothing to press', () => {
  const [a, ...rest] = mine();
  for (const x of rest) x.detail!.province = 3;
  view.provinces = { hand_run: [a!.id], provinces: [{ id: 3, name: 'Bihar', focus: 'Food', cities: rest.map((x) => x.id) }], next_name: null, replacements: [], offer: false, free_choice: true } as PlayerView['provinces'];
  const heads = () => { draw(); return [...host.querySelectorAll('.ec-group')].map((h) => [h.querySelector('b')!.textContent, h.querySelectorAll('button').length, h.textContent!.includes('Food first')]); };
  const { observer } = useGame.getState();
  expect(heads()).toEqual([['Run by you', 0, false], ['Bihar', 1, true]]);
  act(() => useGame.setState({ observer: { ...observer, active: true, perspective: view.me } }));
  for (const wide of [false, true]) {
    act(() => useEmpirePanel.setState({ wide }));
    expect(heads()).toEqual([['Run by hand', 0, false], ['Bihar', 0, true]]);
  }
  // After your own game ends the cities are still yours, and the focus is settled.
  act(() => useGame.setState({ observer }));
  view = { ...view, finished: true } as PlayerView;
  expect(heads()).toEqual([['Run by you', 0, false], ['Bihar', 0, true]]);
});

it('groups a province’s cities, sets what it puts first, and marks a city on the move', () => {
  const [a, b, c] = mine(), rest = mine().slice(3).map((x) => x.id);
  for (const x of mine().slice(2)) x.detail!.province = 3;
  view.provinces = { hand_run: [a!.id, b!.id], provinces: [{ id: 3, name: 'Bihar', focus: 'Food', cities: [c!.id, ...rest] }], next_name: null, replacements: [], offer: false, free_choice: true } as PlayerView['provinces'];
  Object.assign(c!.detail!, { asks_forge: true, options: [{ ...c!.detail!.options[0]!, item: { kind: 'Building', building: 'Forge' }, resource_blocker: null }] });
  draw();
  // It stands first, and says which province it is in.
  expect(ids()[0]).toBe(c!.id);
  expect(row(c!.id).querySelector('button')!.title).toContain('in Bihar');
  expect(host.textContent).toContain('23 cities, 1 above');
  act(() => button('Food first').click());
  act(() => button('Gold').click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProvinceFocus', province: 3, focus: 'Gold' }]);
  act(() => useGame.setState({ errors: [[]], orders: [[{ type: 'JoinProvince', city: a!.id }, { type: 'RunByHand', city: rest[0]! }] as Order[]] }));
  expect(row(a!.id).textContent).toContain('Joins a province');
  expect(row(rest[0]!).textContent).toContain('Yours next turn');
});

it('gives a free place among your own cities to a province city, and takes it back', () => {
  const [a, b] = mine();
  for (const x of mine().slice(1)) x.detail!.province = 3;
  view.provinces = { hand_run: [a!.id], provinces: [{ id: 3, name: 'Bihar', focus: 'Food', cities: mine().slice(1).map((x) => x.id) }], next_name: null, replacements: [b!.id], offer: false } as PlayerView['provinces'];
  draw();
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="replacement"] button')!.click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'RunByHand', city: b!.id }]);
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="run-by-hand-chosen"] button')!.click());
  expect(useGame.getState().orders[0]).toEqual([]);
});

it('always shows the column the table is sorted by', () => {
  expect(sectionColumns(false, 'production', false)).toEqual(['name', 'population', 'production', 'gold', 'build']);
  expect(sectionColumns(false, 'food', false)).toEqual(['name', 'population', 'production', 'food', 'build']);
  expect(sectionColumns(true, 'food', false)).toHaveLength(8);
  for (const wide of [true, false]) expect(sectionColumns(wide, 'production', true)).not.toContain('gold');
});

it('opens the section in the Empire view, and the window on the close map', () => {
  toggleCities();
  expect(useGame.getState().citiesOpen).toBe(true);
  toggleCities();
  expect(useGame.getState().citiesOpen).toBe(false);
  expect([showGood('Iron', 'buy'), showEmpire(1), useGame.getState().marketDraft, useGame.getState().diplomacyTeam]).toEqual([false, false, null, null]);
  page.on = true;
  useEmpire.setState({ ready: true, empire: true });
  useGame.setState({ views: [{ ...view, world_age: 3 }] });
  showCities();
  expect([inCities(), useGame.getState().citiesOpen]).toEqual([true, false]);
  toggleCities();
  expect(inCities()).toBe(false);
});
