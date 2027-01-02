// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { giveOrder, takeBack } from '../armyUpgrades';
import { armyTypes, compareArmies, sortTypes, upgradeType, waitingUnits } from '../empireArmy';
import { unitStatsFor } from '../data';
import { renderHook } from '@testing-library/react';
import { hallFixture } from '../test/hallFixture';
import { useMapPreview } from './MapCards';
import { reachTiles } from './reach';
import { fromOffset, hexAt, neighbors, tileIndex } from '../hex';
import { useGame } from '../store';
import { FixtureClient, idxOf, refreshVision, spawnUnit } from '../test/fixtureEngine';
import { nextStep, pendingDecisions } from '../turnFlow';
import { advisorSuggestion } from '../ui/advisorModel';
import { TurnMore } from '../ui/SeatBar';
import type { Order, PlayerView, StockpileView, UnitKind, UnitView } from '../types';
import { buildVpModel } from '../vpModel';
import { useEmpire } from './empire';
import { EmpireArmy } from './EmpireArmy';
import { EmpirePanel } from './EmpirePanel';
import { useEmpirePanel } from './empirePanelShown';

let root: Root, host: HTMLDivElement, view: PlayerView, like: UnitView, nextId: number;
const orders = () => useGame.getState().orders[0]!;
const types = () => [...host.querySelectorAll<HTMLElement>('[data-testid="empire-type"]')];
const button = (text: string) => [...host.querySelectorAll('button')].find((b) => b.textContent!.trim() === text || new RegExp(`^${text}(,| to )`).test(b.getAttribute('aria-label') ?? ''))!;
const press = (b: HTMLElement) => act(() => b.click());

/** `n` resting units of a kind in the capital; with `to`, each can become that for 85 Gold and 10 Munitions. */
function add(kind: UnitKind, n: number, to?: UnitKind): UnitView[] {
  const { strength, ranged, range, military } = unitStatsFor(view.players.find((p) => p.id === view.me)!.faction, kind);
  const units = Array.from({ length: n }, (_, i): UnitView => ({ ...structuredClone(like), id: nextId++, kind, strength, ranged, range, military, hp: 100, level: i, standing_order: 'Sleep', needs_orders: false, promotion_choices: null,
    upgrade_to: to ?? null, upgrade_steps: to ? [to] : [], upgrade_cost: to ? 85 : null, upgrade_breakdown: to ? { total: 85, parts: [['Base upgrade Gold', 85]] } : null,
    upgrade_supply_needs: to ? [{ kind: 'Munitions', amount: 10 }] : [], upgrade_supply_blocker: null, upgrade_held_back: null }));
  view.units.push(...units);
  return units;
}
const stock = (held: number) => { view.stockpiles = [{ kind: 'Munitions', revealed: true, held, set_aside: 0, set_aside_by: [], income: { total: 0, parts: [] }, coming: [0], deposits: [], hint: '' } as unknown as StockpileView]; };

beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  view = structuredClone(client.view(0));
  like = { ...structuredClone(view.units.find((u) => u.owner === view.me)!), military: true, pos: view.cities.find((c) => c.owner === view.me)!.pos };
  view.units = view.units.filter((u) => u.owner !== view.me);
  view.research.known = [...new Set([...view.research.known, 'Rifling', 'ReplaceableParts'])] as PlayerView['research']['known'];
  nextId = 5000;
  view.economy.gold = 1000;
  stock(1000);
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ screen: 'game', client, humans: [0], seat: 0, orders: [[]], errors: [[]] });
  vi.spyOn(client, 'validate').mockReturnValue([]);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => {
  act(() => root.unmount());
  host.remove();
  useEmpire.setState({ empire: false });
  useEmpirePanel.setState({ shown: false, section: 'Overview', wide: false });
  vi.unstubAllGlobals();
});
const draw = () => { useGame.setState({ views: [view] }); act(() => root.render(<EmpireArmy view={view} />)); };

it('gives sixty units of twelve types twelve rows, and opens one type at a time', () => {
  const kinds: UnitKind[] = ['Scout', 'Settler', 'Spearman', 'Archer', 'Horseman', 'Knight', 'Musketman', 'FieldCannon', 'Cavalry', 'Artillery', 'Tank', 'RocketArtillery'];
  for (const k of kinds) add(k, 5);
  draw();
  expect(types()).toHaveLength(12);
  expect(host.querySelectorAll('[data-testid="empire-unit"]')).toHaveLength(0);
  press(types()[0]!.querySelector('button')!);
  press(types()[1]!.querySelector('button')!);
  expect(host.querySelectorAll('[data-testid="empire-unit"]')).toHaveLength(5);
});

it('keeps the Scout near Sarai until its move actually happens', () => {
  const { fixture, scout } = hallFixture('rival');
  const client = new FixtureClient();
  client.load(JSON.stringify(fixture));
  const v = client.view(0), route = v.units.find((u) => u.id === scout)!.exit_path!;
  const row = (orders: Order[]) => armyTypes(v, orders, [], []).flatMap((g) => g.units).find((u) => u.id === scout)!;
  expect(row([]).place).toBe('near Sarai');
  const moving = row([{ type: 'MoveUnit', unit: scout, to: route.at(-1)! }]);
  expect(moving.place).toBe('near Sarai');
  expect(moving.status).toBe('Order queued');
  expect(moving.withdrawal).toBeUndefined();
});

it('opens a withdrawing unit with the exit route and legal moves from the game', () => {
  const { fixture, scout } = hallFixture('rival');
  const client = new FixtureClient();
  client.load(JSON.stringify(fixture));
  view = client.view(0);
  useGame.setState({ client });
  useEmpire.setState({ empire: true });
  draw();
  press(types()[0]!.querySelector('button')!);
  press(host.querySelector<HTMLElement>(`[data-unit="${scout}"]`)!);
  const { selection, mode, orders } = useGame.getState();
  expect(selection).toEqual({ kind: 'unit', id: scout });
  const ownSel = view.units.find((u) => u.id === scout)!;
  const preview = renderHook(() => useMapPreview({ view, ownSel, seat: 0, mode, orders: orders[0]!, orderErrors: [], client,
    forecastTick: 0, pingMode: false, hover: null, dragTarget: null }));
  expect(ownSel.exit_path?.length).toBeGreaterThan(0);
  expect(preview.result.current.pathInfo?.steps?.map((s) => s.hex)).toEqual(ownSel.exit_path);
  const reach = reachTiles(view, ownSel);
  expect(reach.has(tileIndex(ownSel.exit_path!.at(-1)!, view.width, view.height))).toBe(true);
  for (const tile of reach) expect(client.validate(0, [{ type: 'MoveUnit', unit: scout, to: hexAt(tile, view.width) }])).toEqual([]);
  preview.unmount();
});

it('asks only for a unit with a way out and offers neither stranded unit an upgrade', () => {
  const [walking, blocked] = add('Spearman', 2, 'Rifleman');
  view.tiles[tileIndex(like.pos, view.width, view.height)]!.owner = view.players.find((p) => p.team !== view.team)!.id;
  for (const u of [walking!, blocked!]) Object.assign(u, { standing_order: null, needs_orders: true, exit_path: [] });
  walking!.exit_path = [{ q: like.pos.q + 1, r: like.pos.r }];
  draw();
  expect(rest('land-Spearman')).toBe('1 | - | 1 must leave closed land.');
  expect(types()[0]!.querySelector('.ea-waiting')!.textContent).toBe('1');
  press(types()[0]!.querySelector('button')!);
  const rows = host.querySelectorAll('[data-testid="empire-unit"]');
  expect(rows[0]!.textContent).toContain('Walks out automatically');
  expect(rows[1]!.textContent).toContain('Waiting for a way out');
  for (const row of rows) expect(row.textContent).toMatch(/At Peace, leave .+ land\./);
  expect(host.querySelector('.ea-table')!.textContent).not.toMatch(/Fortified|Sleeping|Skip/);
  expect([...host.querySelectorAll('button')].some((b) => b.textContent!.includes('Upgrade'))).toBe(false);
  press(rows[0]!.querySelector('button')!);
  expect(useGame.getState().selection).toEqual({ kind: 'unit', id: walking!.id });
});

it.each([false, true])('a refused rest stays a failed order in closed land (boxed in: %s)', (boxed) => {
  const { fixture, scout } = hallFixture('rival');
  if (boxed) for (const h of neighbors(fixture.units.find((u) => u.id === scout)!.pos)) fixture.terrain[idxOf(fixture, h)] = 'Mountains';
  const client = new FixtureClient();
  client.load(JSON.stringify(fixture));
  view = client.view(0);
  const unit = view.units.find((u) => u.id === scout)!;
  expect(unit.exit_path?.length === 0).toBe(boxed);
  const plan: Order[] = [{ type: 'SleepUnit', unit: scout }], errors = client.validate(0, plan);
  expect(errors).toHaveLength(1);
  const selection = { kind: 'unit' as const, id: scout };
  useGame.setState({ client, views: [view], orders: [plan], errors: [errors], selection });
  act(() => root.render(<><EmpireArmy view={view} /><TurnMore view={view} open showOrders setShowOrders={() => {}} /></>));
  press(types()[0]!.querySelector('button')!);
  const row = host.querySelector(`[data-unit="${scout}"]`)!;
  expect(row.textContent).toContain('Order failed');
  expect(row.textContent).toContain('At Peace, leave the Mongols’ land.');
  expect(host.querySelector('.ea-do')).toBeNull();
  expect(host.querySelector('.order-item.bad .order-error')!.textContent).toBe(errors[0]!.message);
  const decisions = pendingDecisions(view, plan, errors);
  expect(nextStep(decisions, null, view).next).toMatchObject({ kind: 'unit', id: scout, issue: errors[0]!.message });
  const advice = (orders: Order[]) => advisorSuggestion({ view, orders, errors: client.validate(0, orders), humans: 1, selection, touch: false, plan: [] }, ['welcome', 'report', 'howToWin', 'researchQueue'], []);
  if (boxed) expect(advice(plan)?.id).not.toBe(`unit:${scout}`);
  else {
    expect(advice(plan)?.title).toContain('out of closed land');
    // A refused march already points at this exit. Do not ring the same tile again.
    const to = unit.exit_path!.at(-1)!;
    const march: Order[] = [{ type: 'MoveUnitPath', unit: scout, to, path: [unit.pos, ...unit.exit_path!] }];
    expect(client.validate(0, march)).toHaveLength(1);
    expect(advice(march)?.id).not.toBe(`unit:${scout}`);
  }
});

it('marks exactly the units Return goes through, and counts them on the section button', () => {
  const [a, b] = add('Archer', 3), [c] = add('Spearman', 2);
  for (const u of [a!, c!]) Object.assign(u, { standing_order: null, needs_orders: true });
  Object.assign(a!, { promotion_choices: ['A', 'B'] });
  b!.promotion_choices = ['A', 'B'] as never;
  const decisions = pendingDecisions(view, [], []), list = armyTypes(view, [], [], decisions);
  expect(list.reduce((n, t) => n + t.waiting, 0)).toBe(waitingUnits(decisions));
  expect(waitingUnits(decisions)).toBe(3);
  useGame.setState({ views: [view] });
  useEmpirePanel.setState({ section: 'Army' });
  act(() => root.render(<EmpirePanel view={view} />));
  expect([...host.querySelectorAll('.ep-nav button')].find((x) => x.textContent!.startsWith('Army'))!.textContent).toBe('Army3');
  expect(host.querySelectorAll('.ea-table .needs')).toHaveLength(2);
});

it('upgrades a whole type at the price it showed, and takes it back', () => {
  const units = add('Musketman', 4, 'Rifleman');
  draw();
  expect(host.querySelector('.ea-up')!.textContent).toMatch(/Strength340 Gold/);
  expect(host.querySelector('.ea-up .ea-price')!.textContent).toMatch(/^340 Gold.*40 Munitions$/);
  press(button('Upgrade all 4'));
  expect(orders().map((o) => o.type === 'UpgradeUnit' && o.unit).sort()).toEqual(units.map((u) => u.id));
  expect(host.querySelector('.ea-up.done')!.textContent).toMatch(/Upgrading 4 to .*340 Gold.*40 Munitions/);
  press(button('Undo'));
  expect(orders()).toEqual([]);
});

it('upgrades as many as the materials reach, the highest level first, and says what the rest need', () => {
  const units = add('Musketman', 4, 'Rifleman');
  stock(25);
  draw();
  expect(host.querySelector('.ea-up')!.textContent).toContain('15 more Munitions needed for the other 2');
  press(button('Upgrade 2 of 4'));
  expect(orders().map((o) => o.type === 'UpgradeUnit' && o.unit)).toEqual([units[3]!.id, units[2]!.id]);
});

it('counts what other orders spend, and leaves alone a unit with an order of its own', () => {
  const [other] = add('Spearman', 1, 'Rifleman'), units = add('Musketman', 4, 'Rifleman');
  view.economy.gold = 300;
  const before: Order[] = [{ type: 'UpgradeUnit', unit: other!.id }, { type: 'SleepUnit', unit: units[3]!.id }];
  useGame.setState({ orders: [before] });
  draw();
  const line = host.querySelector('[data-type="land-Musketman"]')!.parentElement!;
  expect(line.textContent).toContain('Upgrade 2 of 4');
  expect(line.textContent).toMatch(/40 more Gold needed for 1 of them/);
  // Every unit the button leaves out has its reason beside it, with the type closed.
  expect(line.textContent).toContain('1 has other orders');
  press(button('Upgrade 2 of 4'));
  expect(orders().slice(0, 2)).toEqual(before);
  expect(orders()).toHaveLength(4);
});

it('gives no orders while watching', () => {
  add('Musketman', 2, 'Rifleman');
  useGame.setState((s) => ({ observer: { ...s.observer, active: true, perspective: 0 } }));
  draw();
  press(types()[0]!.querySelector('button')!);
  expect([...host.querySelectorAll('button')].some((b) => /^(Upgrade|Undo)/.test(b.textContent!))).toBe(false);
  expect(host.textContent).not.toMatch(/\byou/i);
  Object.assign(view.units.at(-1)!, { standing_order: null, needs_orders: true });
  useGame.setState({ views: [{ ...view }] });
  useEmpirePanel.setState({ section: 'Army' });
  act(() => root.render(<EmpirePanel view={{ ...view }} />));
  expect(host.querySelector('.ep-nav .ep-count')).toBeNull();
  // God view is nobody's: a section left open there gives way to the Overview.
  act(() => useGame.setState((s) => ({ observer: { ...s.observer, perspective: 'god' } })));
  expect([...host.querySelectorAll('.ep-nav button')].map((b) => b.textContent)).toEqual(['Overview', 'Trade', 'Diplomacy']);
  expect(host.querySelector('.ea-table')).toBeNull();
});

it('offers no trade in a missing material to someone who only watches', () => {
  add('Musketman', 2, 'Rifleman');
  stock(10);
  view.market = [{ kind: 'Munitions', q: 0, buy_price: 480, sell_price: 320, can_sell: 10 }] as unknown as PlayerView['market'];
  const trades = () => { draw(); press(host.querySelector<HTMLElement>('.ea-material')!); const n = document.querySelectorAll('.market-links button').length; press(host.querySelector<HTMLElement>('.ea-material')!); return n; };
  expect(trades()).toBeGreaterThan(0);
  useGame.setState((s) => ({ observer: { ...s.observer, active: true, perspective: 0 } }));
  expect(trades()).toBe(0);
});

it('marks no unit for someone who only watches', () => {
  const unit = add('Musketman', 1)[0]!, rival = view.players.find((p) => p.team !== view.team)!;
  unit.hp = 20;
  view.units.push({ ...structuredClone(like), id: 9999, owner: rival.id, kind: 'Musketman', hp: 100, pos: { q: like.pos.q + 1, r: like.pos.r } });
  for (const r of view.diplomacy.relations) r.state = 'War';
  const mark = () => host.querySelector('.ea-table [aria-label^="Badly hurt"], .ea-table [title^="Badly hurt"]');
  draw();
  press(types()[0]!.querySelector('button')!);
  expect(mark()).not.toBeNull();
  useGame.setState((s) => ({ observer: { ...s.observer, active: true, perspective: 0 } }));
  draw();
  expect(mark()).toBeNull();
  expect(host.querySelector('.ea-table .needs')).toBeNull();
});

it('takes a unit’s row to the close map', () => {
  const [a] = add('Archer', 2);
  useEmpire.setState({ empire: true });
  draw();
  press(types()[0]!.querySelector('button')!);
  press(host.querySelector<HTMLElement>(`[data-unit="${a!.id}"]`)!);
  expect(useGame.getState().selection).toEqual({ kind: 'unit', id: a!.id });
  expect(useGame.getState().focus?.hex).toEqual(a!.pos);
});

it('says when there are no units, and names no empire you have not met', () => {
  draw();
  expect(host.textContent).toContain('You have no units.');
  const model = buildVpModel(view), c = compareArmies(view, { ...model, rows: model.rows.map((r) => (r.isMine ? r : { ...r, unmet: true })) });
  expect([c.rivals, c.unmet]).toEqual([[], view.players.length - view.players.filter((p) => p.team === view.team).length]);
});

it('puts what waits first, then upgrades, then the other fighting units, then civilians, and keeps an upgraded type in place', () => {
  add('Settler', 1); add('Archer', 1); add('Musketman', 2, 'Rifleman');
  Object.assign(add('Tank', 1)[0]!, { standing_order: null, needs_orders: true });
  draw();
  const names = () => types().map((t) => t.dataset.type);
  const order = ['land-Tank', 'land-Musketman', 'land-Archer', 'land-Settler'];
  expect(names()).toEqual(order);
  press(button('Upgrade all 2'));
  expect(names()).toEqual(order);
});

it('counts the badly hurt, and gives the exact health with every column', () => {
  const [a, b] = add('Archer', 3);
  a!.hp = 59; b!.hp = 60;
  draw();
  expect(types()[0]!.textContent).toMatch(/1 hurt$/);
  useEmpirePanel.setState({ wide: true });
  vi.stubGlobal('innerWidth', 1440);
  draw();
  expect(types()[0]!.textContent).toContain('59–100');
  expect([...types()[0]!.querySelectorAll('.neg')].map((x) => x.textContent)).toEqual(['59']);
});

it('sorts by any column, and by the same one the other way round', () => {
  add('Archer', 1); add('Tank', 3);
  const list = armyTypes(view, [], [], []), names = (key: 'era' | 'count', dir: 1 | -1) => sortTypes(list, { key, dir }).map((t) => t.kind);
  expect(names('era', 1)).toEqual(['Archer', 'Tank']);
  expect(names('era', -1)).toEqual(['Tank', 'Archer']);
  expect(names('count', -1)).toEqual(['Tank', 'Archer']);
});

const strike: Order = { type: 'AirStrike', plane: 53, target: { q: 0, r: 0 } } as never;
/** Four Biplanes at levels 0 to 3, each of which can become a Fighter or a Bomber. Only Gold runs short. */
function biplanes(gold: number) {
  const city = view.cities.find((c) => c.owner === view.me)!.id;
  view.aircraft = [50, 51, 52, 53].map((id, level) => ({ id, owner: view.me, kind: 'Biplane', city, hp: 100, level, upgrade_options: [{ via: 'Fighter', to: 'Fighter', cost: 80 }, { via: 'Bomber', to: 'Bomber', cost: 140 }] })) as unknown as PlayerView['aircraft'];
  view.economy.gold = gold;
  view.stockpiles = ['Oil', 'Machines', 'Steel', 'Munitions', 'Iron', 'Coal'].map((kind) => ({ ...view.stockpiles![0]!, kind, held: 1000 })) as unknown as StockpileView[];
}
const typeText = (key: string) => host.querySelector(`[data-type="${key}"]`)!.parentElement!.textContent!;
const planesOrdered = () => orders().flatMap((o) => (o.type === 'UpgradeAircraft' ? [o.plane] : []));

it('upgrades several aircraft at once, the highest level first, and Undo gives each its posture back', () => {
  biplanes(255);
  const [land] = add('Musketman', 1, 'Rifleman'), before: Order[] = [{ type: 'UpgradeUnit', unit: land!.id }, strike];
  useGame.setState({ orders: [before], airHeld: { [view.me]: { turn: view.turn, planes: [50], asleep: [52], healing: [51] } } });
  const waiting = () => waitingUnits(pendingDecisions(view, orders(), [], { humans: [0], orders: [orders()], errors: [[]], airHeld: useGame.getState().airHeld }));
  const was = waiting();
  draw();
  expect(typeText('air-Biplane')).toMatch(/To Fighter · [+−]\d+ air strike · [+−]\d+ against aircraft/);
  expect(typeText('air-Biplane')).toContain('To Bomber');
  expect(typeText('air-Biplane')).toContain('70 more Gold needed for 1 of them');
  press(button('Upgrade 2 of 4'));
  expect(planesOrdered()).toEqual([52, 51]);
  expect(orders().slice(0, 2)).toEqual(before);
  expect(useGame.getState().airHeld[view.me]).toMatchObject({ planes: [50], asleep: [], healing: [] });
  expect(typeText('air-Biplane')).toContain('Upgrading 2 to Fighter');
  press(button('Undo'));
  expect(orders()).toEqual(before);
  expect(useGame.getState().airHeld[view.me]).toMatchObject({ planes: [50], asleep: [52], healing: [51] });
  expect(waiting()).toBe(was);
});

it('names the target of an upgrade ordered from the hangar, and leaves it alone when it takes its own back', () => {
  biplanes(1000);
  for (const p of view.aircraft!) p.upgrade_options = p.upgrade_options!.slice(0, 1);
  const byHand: Order = { type: 'UpgradeAircraft', plane: 50 };
  useGame.setState({ orders: [[byHand]] });
  draw();
  expect(typeText('air-Biplane')).toContain('Upgrading 1 to Fighter');
  expect(button('Undo')).toBeUndefined();
  press(button('Upgrade all 3'));
  expect(typeText('air-Biplane')).toContain('Upgrading 4 to Fighter');
  press(button('Undo 3'));
  expect(orders()).toEqual([byHand]);
});

it('says what the cheapest of several upgrades needs, not the price of them all', () => {
  const units = add('Musketman', 3, 'Rifleman');
  view.economy.gold = 40;
  units.forEach((u, i) => Object.assign(u, { upgrade_cost: 49 + 50 * i, upgrade_breakdown: { total: 49 + 50 * i, parts: [['Base upgrade Gold', 49 + 50 * i]] } }));
  draw();
  expect(typeText('land-Musketman')).toContain('To Rifleman: the cheapest needs 9 more Gold');
  press(types()[0]!.querySelector('button')!);
  expect(typeText('land-Musketman')).toContain('9 more Gold needed for the cheapest');
});

it('shows an upgrade the engine refused as failed, with why and a way to take it back', () => {
  const [a] = add('Musketman', 2, 'Rifleman');
  useGame.setState({ orders: [[{ type: 'UpgradeUnit', unit: a!.id }]], errors: [[{ index: 0, message: 'needs 10 Munitions: you have 0' }]] });
  draw();
  expect(host.querySelector('.ea-up.done')).toBeNull();
  expect(host.querySelector('.ea-up.refused')!.textContent).toContain('Can’t upgrade 1 to Rifleman. Needs 10 Munitions: you have 0.');
  press(types()[0]!.querySelector('button')!);
  expect(host.querySelector(`[data-unit="${a!.id}"]`)!.textContent).toContain('Order failed');
  press(button('Cancel'));
  expect(orders()).toEqual([]);
});

it.each<[string, Order, number, string]>([
  ['a city purchase', { type: 'BuyCity', city: 77 } as Order, 0, 'one needs 50 more Gold'],
  ['a gift', { type: 'GiveGold', to: 1, amount: 250 } as Order, 0, 'one needs 50 more Gold'],
  ['an offer', { type: 'ProposeTreaty', to: 1, kind: 'Trade', gold: 250 } as Order, 0, 'one needs 50 more Gold'],
  ['a deal you accept', { type: 'RespondToProposal', proposal: 9, accept: true } as Order, 0, 'one needs 50 more Gold'],
  ['a sale by hand', { type: 'MarketSell', kind: 'Munitions', amount: 20 } as Order, 35, '2 need 15 more Munitions'],
])('never spends what %s already takes', (_, order, held, gap) => {
  add('Musketman', 3, 'Rifleman');
  view.economy.gold = held ? 1000 : 300;
  stock(held || 1000);
  if (!held) for (const u of view.units) if (u.upgrade_cost) Object.assign(u, { upgrade_cost: 50, upgrade_breakdown: { total: 50, parts: [['Base upgrade Gold', 50]] } });
  view.city_buys = [{ city: 77, buyer: view.me, price: 250 }] as never;
  view.diplomacy.proposals = [{ id: 9, kind: 'Trade', from: view.players.find((p) => p.team !== view.team)!.team, to: view.team, proposer: 1, gold: -250 }] as never;
  useGame.setState({ orders: [[order]] });
  draw();
  press(button('Upgrade 1 of 3'));
  expect(orders()[0]).toEqual(order);
  expect(orders()).toHaveLength(2);
  expect(host.textContent).toContain(gap);
});

it('gives no orders once ready online, or with the empire gone, and marks no rival red for someone who only watches', () => {
  add('Musketman', 2, 'Rifleman');
  useGame.setState({ ready: [true] });
  draw();
  expect(button('Upgrade all 2')).toBeUndefined();
  useGame.setState({ ready: [false] });
  draw();
  expect(button('Upgrade all 2')).toBeDefined();
  view = { ...view, players: view.players.map((p) => (p.id === view.me ? { ...p, alive: false } : p)) };
  draw();
  expect(button('Upgrade all 2')).toBeUndefined();
  useGame.setState((s) => ({ observer: { ...s.observer, active: true, perspective: 0 } }));
  draw();
  expect(host.querySelector('.ea-rivals .neg')).toBeNull();
  press(host.querySelector<HTMLElement>('.ea-rivals button, .ea-rivals [role="button"], .ea-rivals .tip-trigger')!);
  expect(document.body.textContent).toContain('The fighting strength of all units.');
  expect(document.body.textContent).not.toMatch(/\byours?\b/i);
});

it('upgrades a badly hurt unit with an enemy near last, whatever its level', () => {
  const units = add('Musketman', 3, 'Rifleman'), rival = view.players.find((p) => p.team !== view.team)!;
  units[2]!.hp = 20;
  view.units.push({ ...structuredClone(like), id: 9999, owner: rival.id, kind: 'Musketman', hp: 100, pos: { q: like.pos.q + 1, r: like.pos.r } });
  for (const r of view.diplomacy.relations) r.state = 'War';
  stock(20);
  expect(armyTypes(view, [], [], [])[0]!.units.filter((u) => u.danger).map((u) => u.id)).toEqual([units[2]!.id]);
  draw();
  press(button('Upgrade 2 of 3'));
  expect(orders().map((o) => o.type === 'UpgradeUnit' && o.unit)).toEqual([units[1]!.id, units[0]!.id]);
});

it('says what nothing can pay for, for all of them or for the only one', () => {
  add('Musketman', 5, 'Rifleman'); add('Spearman', 1, 'Rifleman');
  stock(5);
  draw();
  const line = (kind: string) => host.querySelector(`[data-type="land-${kind}"]`)!.parentElement!.textContent!;
  expect(line('Musketman')).toBe('Musketman5To Rifleman: 5 need 45 more Munitions');
  expect(line('Spearman')).toMatch(/: needs 5 more Munitions$/);
  press(types()[0]!);
  press(types()[1]!);
  expect(host.textContent).toContain('45 more Munitions needed for all 5');
});

it('moves the keyboard to the button that takes the pressed one’s place', async () => {
  add('Musketman', 2, 'Rifleman');
  draw();
  const settle = () => act(() => new Promise<void>((done) => requestAnimationFrame(() => done())));
  button('Upgrade all 2').focus();
  press(button('Upgrade all 2'));
  await settle();
  expect(document.activeElement).toBe(button('Undo'));
  press(button('Undo'));
  await settle();
  expect(document.activeElement).toBe(button('Upgrade all 2'));
});

it('leaves out the Waiting column while watching, and gives a Scout no class', () => {
  add('Scout', 1);
  expect(armyTypes(view, [], [], [])[0]!.class).toBe('');
  draw();
  expect(host.querySelector('th.ea-waiting')).not.toBeNull();
  useGame.setState((s) => ({ observer: { ...s.observer, active: true, perspective: 0 } }));
  draw();
  expect(host.querySelector('th.ea-waiting')).toBeNull();
});

/** Makes units ask for orders. */
const ask = (units: UnitView[]) => { for (const u of units) Object.assign(u, { standing_order: null, needs_orders: true }); return units; };
/** An enemy this many tiles from the units' city. */
function enemy(tiles: number) {
  const rival = view.players.find((p) => p.team !== view.team)!;
  for (const r of view.diplomacy.relations) r.state = 'War';
  view.cities = view.cities.filter((c) => c.owner === view.me);
  view.units.push({ ...structuredClone(like), id: nextId++, owner: rival.id, kind: 'Musketman', hp: 100, pos: { q: like.pos.q + tiles, r: like.pos.r } });
}
const waitingNow = () => pendingDecisions(view, orders(), [], useGame.getState()).filter((d) => d.kind === 'unit' || d.kind === 'air').map((d) => 'id' in d && d.id).sort();
const hover = (label: string) => { const tip = button(label).closest('.tip-trigger')!; act(() => { tip.dispatchEvent(new MouseEvent('mouseover', { bubbles: true })); tip.dispatchEvent(new PointerEvent('pointerover', { bubbles: true })); button(label).focus(); }); };
/** How many of a type wait, the button in its row, and the line under it. */
const rest = (key: string) => {
  const body = host.querySelector(`[data-type="${key}"]`)!.parentElement!, label = (b: Element | null) => b?.getAttribute('aria-label')!.split(', ')[0] ?? '-';
  return [body.querySelector('.ea-waiting > div')!.firstElementChild?.textContent!.trim() ?? '', label(body.querySelector('.ea-do, .ea-undo')), ...[...body.querySelectorAll('.ea-rest p')].map((p) => p.textContent!.trim())].join(' | ');
};

it.each([['Scout', 'Sleep'], ['Spearman', 'Fortify'], ['Settler', 'Skip']] as const)(
  '%s in three places: %s only the one at home and walk the other out when possible', (kind, label) => {
    const { fixture, scout } = hallFixture('rival');
    fixture.units = fixture.units.filter((u) => u.id !== scout);
    const idle = spawnUnit(fixture, 0, kind, fromOffset(21, 5), false);
    const walker = spawnUnit(fixture, 0, kind, fromOffset(12, 6), false);
    const boxed = spawnUnit(fixture, 0, kind, fromOffset(7, 5), false);
    for (const h of neighbors(boxed.pos)) fixture.terrain[idxOf(fixture, h)] = 'Mountains';
    refreshVision(fixture);
    const client = new FixtureClient();
    client.load(JSON.stringify(fixture));
    view = client.view(0);
    useGame.setState({ client });
    draw();
    const route = view.units.find((u) => u.id === walker.id)!.exit_path!;
    expect(route.length).toBeGreaterThan(0);
    expect(view.units.find((u) => u.id === boxed.id)!.exit_path).toEqual([]);
    expect(waitingNow()).toEqual([idle.id, walker.id].sort());
    // Even the boxed-in Spartan can choose a promotion. It never counts as waiting for a move.
    const expected = kind === 'Spearman' ? '3 | Fortify 1 of 2 | 1 must leave closed land. 1 has a promotion to choose.'
      : `2 | ${label} 1 of 2 | 1 must leave closed land.`;
    expect(rest(`land-${kind}`)).toBe(expected);
    press(button(`${label} 1 of 2`));
    expect(orders()).toEqual([{ type: label === 'Skip' ? 'SkipUnit' : 'SleepUnit', unit: idle.id }]);
    expect(waitingNow()).toEqual([walker.id]);
    expect(host.querySelector('.ea-rest.done')!.textContent).toContain('1 must leave closed land');
    expect(client.validate(0, orders())).toEqual([]);
    client.endTurn({ 0: orders() });
    const after = client.view(0);
    const pos = (id: number) => after.units.find((u) => u.id === id)!.pos;
    expect(pos(idle.id)).toEqual(idle.pos);
    expect(pos(walker.id)).toEqual(route.at(-1));
    expect(pos(boxed.id)).toEqual(boxed.pos);
  },
);

it('settles twenty waiting units of four types in four clicks', () => {
  view.units = [];
  ask([...add('Musketman', 6), ...add('Cavalry', 6), ...add('Artillery', 5), ...add('Settler', 3)]);
  draw();
  expect(waitingNow()).toHaveLength(20);
  for (const label of ['Fortify all 6', 'Fortify all 6', 'Fortify all 5', 'Skip all 3']) press(button(label));
  expect(waitingNow()).toEqual([]);
  expect(orders().map((o) => o.type)).toEqual([...Array(17).fill('SleepUnit'), ...Array(3).fill('SkipUnit')]);
  expect(orders().some((o) => 'until_healed' in o)).toBe(false);
});

it('leaves units near an enemy in the queue, says how many, and takes the rest back with Undo', () => {
  enemy(3);
  const units = ask(add('Musketman', 5));
  for (const u of units.slice(0, 3)) u.pos = { q: like.pos.q - 3, r: like.pos.r };
  draw();
  expect(rest('land-Musketman')).toBe('5 | Fortify 3 of 5 | 2 near an enemy need your orders.');
  press(button('Fortify 3 of 5'));
  expect(orders()).toEqual(units.slice(0, 3).map((u) => ({ type: 'SleepUnit', unit: u.id })));
  expect(waitingNow()).toEqual(units.slice(3).map((u) => u.id));
  expect(rest('land-Musketman')).toBe('2 | Undo | Fortifying 3 · 2 left near an enemy');
  expect([...host.querySelectorAll('button')].some((b) => b.textContent!.startsWith('Fortify'))).toBe(false);
  press(button('Undo'));
  expect(orders()).toEqual([]);
  expect(waitingNow()).toEqual(units.map((u) => u.id));
});

it.each<[string, (unit: UnitView) => void, boolean]>([
  ['an enemy as far as the unit moves', (u) => { enemy(5); u.max_moves = 5; }, true],
  ['an enemy farther than that', (u) => { enemy(6); u.max_moves = 5; }, false],
  ['an enemy at Peace', () => { enemy(1); for (const r of view.diplomacy.relations) r.state = 'Peace'; }, false],
  ['a declaration of War this turn', () => { enemy(1); for (const r of view.diplomacy.relations) r.state = 'Peace'; useGame.setState({ orders: [[{ type: 'DeclareWar', against: view.players.find((p) => p.team !== view.team)!.team }]] }); }, true],
  ['a declaration of War that was refused', () => { enemy(1); for (const r of view.diplomacy.relations) r.state = 'Peace'; useGame.setState({ orders: [[{ type: 'DeclareWar', against: view.players.find((p) => p.team !== view.team)!.team }]], errors: [[{ index: 0, message: 'no' }]] }); }, false],
  ['an enemy city', () => { enemy(9); const c = structuredClone(view.cities[0]!); view.cities.push({ ...c, id: 999, owner: view.units.at(-1)!.owner, pos: { q: like.pos.q + 3, r: like.pos.r } }); }, true],
])('asks about %s', (_, stage, near) => {
  const [unit] = ask(add('Musketman', 1));
  stage(unit!);
  draw();
  expect(rest('land-Musketman')).toBe(near ? '1 | - | 1 near an enemy needs your orders.' : '1 | Fortify');
});

it('gives each type the order its own card offers', () => {
  ask([...add('Scout', 2), ...add('Settler', 1), ...add('Archer', 2)]);
  draw();
  expect(rest('land-Scout')).toBe('2 | Sleep all 2');
  expect(rest('land-Settler')).toBe('1 | Skip');
  // What it does is in the button's tip, and under the type once it is open.
  press(types().find((t) => t.dataset.type === 'land-Settler')!);
  expect(rest('land-Settler')).toBe('1 | Skip | Do nothing this turn, then ask again');
  expect(rest('land-Archer')).toBe('2 | Fortify all 2');
});

it('leaves a failed order to the player, and an order given by hand alone', () => {
  const [bad, own, idle] = ask(add('Musketman', 3)), failed: Order = { type: 'MoveUnit', unit: bad!.id, to: { q: 0, r: 0 } }, byHand: Order = { type: 'SleepUnit', unit: own!.id };
  useGame.setState({ orders: [[failed, byHand]], errors: [[{ index: 0, message: 'no path' }]] });
  draw();
  expect(rest('land-Musketman')).toBe('2 | Fortify 1 of 2 | 1 has an order that failed.');
  press(button('Fortify 1 of 2'));
  expect(orders()).toEqual([failed, byHand, { type: 'SleepUnit', unit: idle!.id }]);
  press(button('Undo'));
  expect(orders()).toEqual([failed, byHand]);
});

it('gives back the order it replaced, and keeps a promotion in the queue', () => {
  const [a, b] = ask(add('Musketman', 2)), stop: Order = { type: 'SetAutomation', unit: a!.id, automation: null } as Order;
  b!.promotion_choices = ['A', 'B'] as never;
  useGame.setState({ orders: [[stop]] });
  draw();
  expect(rest('land-Musketman')).toBe('2 | Fortify all 2');
  press(button('Fortify all 2'));
  expect(rest('land-Musketman')).toBe('1 | Undo | Fortifying 2 · 1 has a promotion to choose');
  press(button('Undo'));
  expect(orders()).toEqual([stop]);
});

it('rests aircraft as their card does, leaves those with a target, and takes it back', () => {
  biplanes(0);
  const waiting = [50, 51, 52, 53];
  for (const p of view.aircraft!) p.upgrade_options = [];
  useGame.setState({ airHeld: { [view.me]: { turn: view.turn, planes: [], asleep: [53], healing: [] } } });
  draw();
  press(button('Air superiority: all 3'));
  expect(useGame.getState().airHeld[view.me]!.asleep).toEqual([53, 50, 51, 52]);
  expect(waitingNow()).toEqual([]);
  expect(typeText('air-Biplane')).toContain('Air superiority: 3');
  press(button('Undo'));
  expect(useGame.getState().airHeld[view.me]!.asleep).toEqual([53]);
  expect(waitingNow()).toEqual(waiting.slice(0, 3));
  enemy(2);
  view = { ...view };
  draw();
  expect(rest('air-Biplane')).toBe('3 | - | 3 with a target need your orders.');
});

it('wakes only the aircraft the button rested: one changed by hand since is the player’s own', () => {
  biplanes(0);
  for (const p of view.aircraft!) Object.assign(p, { upgrade_options: [], hp: 60, resting_heal: { total: 20, parts: [] } });
  draw();
  const asleep = () => useGame.getState().airHeld[view.me]!.asleep;
  hover('Air superiority: all 4');
  expect(document.body.textContent).toContain('4 heal on turns they don’t fight.');
  press(button('Air superiority: all 4'));
  act(() => { useGame.getState().sleepAir(50); useGame.getState().sleepAir(50); });
  act(() => { useGame.getState().healAir(51); useGame.getState().healAir(51); useGame.getState().sleepAir(51); });
  act(() => { useGame.getState().holdAir(52); });
  expect(asleep()).toEqual([52, 53, 50, 51]);
  expect(typeText('air-Biplane')).toContain('Air superiority: 1');
  press(button('Undo'));
  expect(asleep()).toEqual([52, 50, 51]);
  // Next turn the button's work is done: nothing is left to take back.
  act(() => useGame.getState().restAir([53], true, true));
  view = { ...view, turn: view.turn + 1 };
  draw();
  expect(host.querySelector('.ea-rest.done')).toBeNull();
});

it('still upgrades a type it rested, and Undo gives the rest back', () => {
  const units = ask(add('Musketman', 4, 'Rifleman')), rests = units.map((u) => ({ type: 'SleepUnit', unit: u.id }));
  draw();
  expect([...host.querySelectorAll('.btn')].map((b) => b.getAttribute('aria-label') ?? b.textContent)).toEqual(['Fortify all 4, Musketman', 'Upgrade all 4 to Rifleman, Musketman']);
  press(button('Fortify all 4'));
  expect(rest('land-Musketman')).toBe('4 | Undo');
  expect(host.querySelector('.ea-undo')!.textContent).toBe('Undo');
  press(button('Upgrade all 4'));
  expect(orders().map((o) => o.type)).toEqual(Array(4).fill('UpgradeUnit'));
  expect(host.querySelector('.ea-do, .ea-undo')).toBeNull();
  press(button('Undo'));
  expect(orders()).toEqual(rests);
  press(button('Undo'));
  expect(orders()).toEqual([]);
  // Fortify given by hand is the player's choice for that unit.
  useGame.setState({ orders: [[rests[0] as Order]] });
  draw();
  expect(button('Upgrade 3 of 4')).toBeTruthy();
});

it('keeps an upgrade that only waits for a place or another order for the open type', () => {
  const units = add('Musketman', 2, 'Rifleman');
  useGame.setState({ orders: [units.map((u): Order => ({ type: 'SleepUnit', unit: u.id }))] });
  draw();
  expect(host.querySelector('.ea-up')).toBeNull();
  press(types()[0]!);
  expect(host.querySelector('.ea-up')!.textContent).toContain('2 have other orders');
});

it('leaves a released garrison’s refused order to the player', () => {
  const [held, idle] = add('Musketman', 2), move: Order = { type: 'MoveUnit', unit: held!.id, to: { q: 0, r: 0 } };
  ask([idle!]);
  useGame.setState({ orders: [[move]], errors: [[{ index: 0, message: 'no path' }]], report: { ...useGame.getState().report, released: [[{ unit: held!.id, city: 'Agra' }]] } as never });
  draw();
  expect(rest('land-Musketman')).toBe('2 | Fortify 1 of 2 | 1 has an order that failed.');
  press(button('Fortify 1 of 2'));
  expect(orders()).toEqual([move, { type: 'SleepUnit', unit: idle!.id }]);
});

it('says how a type on land and at sea splits, since a unit at sea can’t fortify', () => {
  const units = ask(add('Musketman', 5));
  view.tiles[0] = { ...view.tiles[0]!, terrain: 'Coast' };
  for (const u of units.slice(3)) u.pos = hexAt(0, view.width);
  draw();
  expect(rest('land-Musketman')).toBe('5 | Rest all 5 | 3 fortify, 2 at sea sleep.');
  press(button('Rest all 5'));
  expect(orders()).toHaveLength(5);
  expect(rest('land-Musketman')).toBe('5 | Undo');
  press(types()[0]!);
  expect(rest('land-Musketman')).toBe('5 | Undo | Fortifying 3, sleeping 2 at sea');
  press(button('Undo'));
  expect(orders()).toEqual([]);
});

it('offers no rest once ready online, nor to someone who only watches, and keeps a rested type in its place', () => {
  ask([...add('Archer', 2), ...add('Tank', 2)]);
  draw();
  const names = () => types().map((t) => t.dataset.type), before = names();
  press(button('Fortify all 2'));
  expect(names()).toEqual(before);
  useGame.setState({ ready: [true] });
  draw();
  expect(host.querySelector('.ea-do, .ea-undo')).toBeNull();
  useGame.setState({ ready: [false], orders: [[]] });
  useGame.setState((s) => ({ observer: { ...s.observer, active: true, perspective: 0 } }));
  draw();
  expect(host.querySelector('.ea-rest, .ea-do, .ea-undo')).toBeNull();
});

it('says that hurt units heal, and what resting does when the line has to say what is left', () => {
  const units = ask(add('Musketman', 3));
  Object.assign(units[0]!, { hp: 50, resting_heal: { total: 20, parts: [] } });
  Object.assign(units[1]!, { hp: 50, resting_heal: { total: 0, parts: [] } });
  draw();
  hover('Fortify all 3');
  expect(document.body.textContent).toContain('1 heals while resting.');
  enemy(3);
  units[2]!.pos = { q: like.pos.q - 3, r: like.pos.r };
  view = { ...view };
  draw();
  hover('Fortify 1 of 3');
  expect(document.body.textContent).toContain('It stays until you give orders or a new enemy comes near.');
});

it('gives a rest back when one unit’s own upgrade is undone, apart from the type’s Undo and an order by hand', () => {
  const units = ask(add('Musketman', 4, 'Rifleman')), [a, , c, d] = units, byHand: Order = { type: 'SleepUnit', unit: d!.id };
  useGame.setState({ orders: [[byHand]] });
  draw();
  press(button('Fortify all 3'));
  const rested = orders(), own = () => host.querySelector<HTMLElement>(`[data-unit="${a!.id}"] .link`)!, sorted = (l: Order[]) => [...l].sort((x, y) => ('unit' in x ? x.unit! : 0) - ('unit' in y ? y.unit! : 0));
  press(types()[0]!.querySelector('button')!);
  press(own());
  expect(orders().find((o) => 'unit' in o && o.unit === a!.id)!.type).toBe('UpgradeUnit');
  // The unit's own Undo stands in its row: the type's button didn't order it.
  expect(host.querySelector('.ea-up.done .btn')).toBeNull();
  press(own());
  expect(sorted(orders())).toEqual(sorted(rested));
  expect(waitingNow()).toEqual([]);
  // Both kinds of upgrade at once: each Undo takes back its own.
  press(own());
  press(button('Upgrade 2 of 3'));
  press(button('Undo 2'));
  expect(orders().filter((o) => o.type === 'UpgradeUnit')).toEqual([{ type: 'UpgradeUnit', unit: a!.id }]);
  expect(orders().find((o) => 'unit' in o && o.unit === c!.id)!.type).toBe('SleepUnit');
  press(own());
  expect(sorted(orders())).toEqual(sorted(rested));
  press(host.querySelector<HTMLElement>('.ea-undo')!);
  expect(orders()).toEqual([byHand]);
});

it('gives an aircraft its rest back when its own upgrade is undone', () => {
  biplanes(1000);
  for (const p of view.aircraft!) p.upgrade_options = p.upgrade_options!.slice(0, 1);
  draw();
  press(button('Air superiority: all 4'));
  press(types()[0]!.querySelector('button')!);
  const own = () => host.querySelector<HTMLElement>('[data-unit="50"] .link')!;
  press(own());
  expect(typeText('air-Biplane')).toContain('Air superiority: 3');
  press(own());
  expect(typeText('air-Biplane')).toContain('Air superiority: 4');
  expect(waitingNow()).toEqual([]);
});

it('keeps a refusal with its own order when a rest before it makes way for an upgrade', () => {
  const units = ask(add('Musketman', 2, 'Rifleman')), [other] = add('Spearman', 1);
  const refused: Order = { type: 'MoveUnit', unit: other!.id, to: like.pos }, why = { index: 0, message: 'No way there.' };
  draw();
  press(button('Fortify all 2'));
  for (const list of [[...orders(), refused], [refused, ...orders()], [orders()[0]!, refused, orders()[1]!]]) {
    const errors = [{ ...why, index: list.indexOf(refused) }] as never;
    const up = armyTypes(view, list, errors, []).find((t) => t.kind === 'Musketman')!.upgrades[0]!;
    expect([up.offers.length, up.gold, up.gaps]).toEqual([2, 170, []]);
    const next = upgradeType(view, list, errors, 'land-Musketman', up.to);
    expect(next.filter((o) => o.type === 'UpgradeUnit').map((o) => 'unit' in o && o.unit).sort()).toEqual(units.map((u) => u.id));
    expect(next).toContain(refused);
  }
  // Every place in the list keeps the refusal, through giving and taking back.
  const start = { orders: [...orders(), refused], errors: [{ ...why, index: 2 }] as never };
  const given = giveOrder(start, { type: 'UpgradeUnit', unit: units[0]!.id }, 'unit'), back = takeBack(given, { id: units[0]!.id, air: false });
  for (const l of [given, back]) expect(l.errors.map((e) => l.orders[e.index])).toEqual([refused]);
  // A replaced order takes its refusal with it.
  expect(giveOrder(start, { type: 'SleepUnit', unit: other!.id }, 'rest').errors).toEqual([]);
});

it('reports a refused upgrade once, in its own line, and names the type on each upgrade button', () => {
  const [bad, , other] = ask(add('Musketman', 3, 'Rifleman')), label = (b: string) => host.querySelector(`.ea-up${b} .btn`)!.getAttribute('aria-label');
  const upgrade: Order = { type: 'UpgradeUnit', unit: bad!.id }, move: Order = { type: 'MoveUnit', unit: other!.id, to: { q: 0, r: 0 } }, why = 'needs 10 Munitions: you have 0';
  useGame.setState({ orders: [[upgrade]], errors: [[{ index: 0, message: why }]] });
  draw();
  expect(rest('land-Musketman')).toBe('3 | Fortify 2 of 3');
  expect(host.querySelectorAll('.ea-up.refused')).toHaveLength(1);
  expect([label('.refused'), label(':not(.refused)')]).toEqual(['Cancel upgrade, Musketman', 'Upgrade all 2 to Rifleman, Musketman']);
  // Any other failed order still counts.
  act(() => useGame.setState({ orders: [[upgrade, move]], errors: [[{ index: 0, message: why }, { index: 1, message: 'no path' }]] }));
  expect(rest('land-Musketman')).toBe('3 | Fortify 1 of 3 | 1 has an order that failed.');
  // Nothing else waits: no line about it at all.
  view.units = view.units.filter((u) => u.id === bad!.id);
  view = { ...view };
  useGame.setState({ orders: [[upgrade]], errors: [[{ index: 0, message: why }]] });
  draw();
  expect(rest('land-Musketman')).toBe('1 | -');
  act(() => useGame.setState({ errors: [[]] }));
  press(button('Cancel') ?? types()[0]!.querySelector('button')!);
  press(host.querySelector<HTMLElement>('.ea-unit .link')!);
  press(button('Upgrade'));
  expect(label('.done')).toBe('Undo upgrade, Musketman');
});

it('gives every upgrade button of a screen a name of its own, and counts what Undo and Cancel take back', () => {
  biplanes(1000);
  add('Musketman', 3, 'Rifleman');
  const names = () => [...host.querySelectorAll('.ea-up .btn')].map((b) => b.getAttribute('aria-label'));
  draw();
  expect(names()).toEqual(expect.arrayContaining(['Upgrade all 4 to Fighter, Biplane', 'Upgrade all 4 to Bomber, Biplane', 'Upgrade all 3 to Rifleman, Musketman']));
  press(button('Upgrade all 3'));
  expect(names()).toContain('Undo 3 upgrades, Musketman');
  act(() => useGame.setState({ errors: [orders().map((_, index) => ({ index, message: 'no' }))] }));
  expect(names()).toContain('Cancel 3 upgrades, Musketman');
});

it('keeps the mark of a badly hurt unit near an enemy when its rest was refused', () => {
  enemy(2);
  const [unit] = ask(add('Musketman', 1)), sleep: Order = { type: 'SleepUnit', unit: unit!.id };
  unit!.hp = 20;
  const danger = (errors: { index: number; message: string }[]) => armyTypes(view, [sleep], errors as never, [])[0]!.danger;
  expect(danger([])).toBe(false);
  expect(danger([{ index: 0, message: 'no' }])).toBe(true);
});

it('numbers the button when it covers fewer than wait, and lists no units above the table', () => {
  const [a] = ask(add('Musketman', 2)), [promoted] = add('Musketman', 1);
  promoted!.promotion_choices = ['A', 'B'] as never;
  draw();
  expect(host.querySelector('.ea-do')!.textContent).toBe('Fortify 2');
  expect(rest('land-Musketman')).toBe('3 | Fortify 2 | 1 has a promotion to choose.');
  expect([...host.querySelectorAll('.ep-needs li')]).toHaveLength(1);
  expect(host.textContent).not.toContain('need orders');
  press(button('Fortify 2'));
  expect(orders()).toHaveLength(2);
  expect(orders()[0]).toEqual({ type: 'SleepUnit', unit: a!.id });
  expect(rest('land-Musketman')).toBe('1 | Undo | Fortifying 2 · 1 has a promotion to choose');
  // A unit near an enemy with a promotion counts too, and a type that waits for nothing else says so.
  act(() => useGame.setState({ orders: [[]] }));
  view.units = view.units.filter((u) => u.id === promoted!.id || u.owner !== view.me);
  view = { ...view };
  draw();
  expect(rest('land-Musketman')).toBe('1 | - | 1 has a promotion to choose.');
});

it('says what the order does by its name after other words, and names it again in the tip of Undo', () => {
  enemy(3);
  const units = ask(add('Musketman', 3));
  units[0]!.pos = { q: like.pos.q - 3, r: like.pos.r };
  units[1]!.promotion_choices = ['A', 'B'] as never;
  draw();
  press(types()[0]!);
  expect(rest('land-Musketman')).toBe('3 | Fortify 1 of 3 | 2 near an enemy need your orders. Fortify: stay until an enemy comes near.');
  press(types()[0]!);
  press(button('Fortify 1 of 3'));
  expect(rest('land-Musketman')).toBe('2 | Undo | Fortifying 1 · 2 left near an enemy · 1 has a promotion to choose');
  hover('Undo');
  expect(document.body.textContent).toContain('Fortifying 1.');
});

it('shows someone who only watches what each unit does', () => {
  const [unit] = add('Musketman', 1);
  useGame.setState((s) => ({ observer: { ...s.observer, active: true, perspective: 0 } }));
  draw();
  press(types()[0]!);
  expect(host.querySelector(`[data-unit="${unit!.id}"] .ea-status`)!.textContent).toMatch(/\w/);
});

it('ticks a rested type of aircraft once', () => {
  biplanes(0);
  for (const p of view.aircraft!) p.upgrade_options = [];
  draw();
  press(button('Air superiority: all 4'));
  expect(rest('air-Biplane')).toBe(' | Undo | Air superiority: 4');
  expect(host.querySelectorAll('.ea-table .ui-mark')).toHaveLength(1);
});

it('the moneyless Inca upgrade for materials alone, or for nothing, and no price names Gold', () => {
  view.players.find((p) => p.id === view.me)!.faction = 'Inca';
  view.research.known.push('Mathematics');
  add('Spearman', 1, 'Phalangite');
  Object.assign(view.units.at(-1)!, { upgrade_cost: 0, upgrade_breakdown: null, upgrade_supply_needs: [] });
  draw();
  expect(host.querySelector('.ea-up')!.textContent).toContain('No cost');
  expect(host.textContent).not.toMatch(/\d Gold/);
});
