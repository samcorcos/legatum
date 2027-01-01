// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { armyTypes, compareArmies, sortTypes, waitingUnits } from '../empireArmy';
import { useGame } from '../store';
import { FixtureClient } from '../test/fixtureEngine';
import { pendingDecisions } from '../turnFlow';
import type { Order, PlayerView, StockpileView, UnitKind, UnitView } from '../types';
import { buildVpModel } from '../vpModel';
import { useEmpire } from './empire';
import { EmpireArmy } from './EmpireArmy';
import { EmpirePanel } from './EmpirePanel';
import { useEmpirePanel } from './empirePanelShown';

let root: Root, host: HTMLDivElement, view: PlayerView, like: UnitView, nextId: number;
const orders = () => useGame.getState().orders[0]!;
const types = () => [...host.querySelectorAll<HTMLElement>('[data-testid="empire-type"]')];
const button = (text: string) => [...host.querySelectorAll('button')].find((b) => b.textContent!.trim() === text)!;
const press = (b: HTMLElement) => act(() => b.click());

/** `n` resting units of a kind in the capital; with `to`, each can become that for 85 Gold and 10 Munitions. */
function add(kind: UnitKind, n: number, to?: UnitKind): UnitView[] {
  const units = Array.from({ length: n }, (_, i): UnitView => ({ ...structuredClone(like), id: nextId++, kind, hp: 100, level: i, standing_order: 'Sleep', needs_orders: false, promotion_choices: null,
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
  expect(host.textContent).toContain('60 units, oldest first');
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
  expect(host.querySelector('.ea-up')!.textContent).toMatch(/340 Gold.*40 Munitions/);
  press(button('Upgrade all 4'));
  expect(orders().map((o) => o.type === 'UpgradeUnit' && o.unit).sort()).toEqual(units.map((u) => u.id));
  expect(host.querySelector('.ea-up.done')!.textContent).toMatch(/4 upgrades to .*340 Gold.*40 Munitions/);
  press(button('Undo'));
  expect(orders()).toEqual([]);
});

it('upgrades as many as the materials reach, the highest level first, and says what the rest need', () => {
  const units = add('Musketman', 4, 'Rifleman');
  stock(25);
  draw();
  expect(host.querySelector('.ea-up')!.textContent).toContain('2 need 15 more Munitions');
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
  expect(line.textContent).toMatch(/1 needs 40 more Gold/);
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
  expect(host.textContent).toContain('5 units, waiting first');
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
