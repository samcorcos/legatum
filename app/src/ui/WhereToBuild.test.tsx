// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { useGame } from '../store';
import type { PlayerView, ProductionItem } from '../types';
import { WhereToBuild, WhereToBuildLine } from './WhereToBuild';

let host: HTMLDivElement;
let root: Root;

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  useGame.setState(useGame.getInitialState(), true);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove(); vi.unstubAllGlobals();
});

async function fixture(): Promise<{ view: PlayerView; item: ProductionItem; cityIds: number[] }> {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  // Resolve one turn so the founded capital has current production options.
  client.endTurn({});
  const view = structuredClone(client.view(0));
  const first = view.cities.find((city) => city.owner === view.me)!;
  const second = structuredClone(first); second.id = first.id + 100; second.name = 'Second city';
  const third = structuredClone(first); third.id = first.id + 200; third.name = 'Third city';
  second.detail!.options = structuredClone(first.detail!.options);
  third.detail!.options = structuredClone(first.detail!.options);
  const item = first.detail!.options.find((option) => option.item.kind === 'Building')!.item;
  // Keep this an available item from the real fixture, while making it costly enough to compare.
  for (const city of [first, second, third]) {
    const option = city.detail!.options.find((candidate) => sameItemForTest(candidate.item, item))!;
    option.cost = 400;
    option.turns = city === first ? 8 : city === second ? 3 : 5;
    option.production_stored = city === second ? 40 : 0;
  }
  const unlock = view.research.unlocks.find((candidate) => sameItemForTest(candidate.item, item));
  if (unlock) {
    unlock.cost_breakdown = { total: 200, parts: [['Listed cost', 200]] };
    if (!view.research.known.includes(unlock.tech)) view.research.known.push(unlock.tech);
  }
  view.cities.push(second, third);
  return { view, item, cityIds: [first.id, second.id, third.id] };
}

function sameItemForTest(a: ProductionItem, b: ProductionItem): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

function render(view: PlayerView, item: ProductionItem) {
  useGame.setState({ views: [view], humans: [view.me], seat: 0, orders: [[]] });
  act(() => root.render(<WhereToBuild item={item} open />));
  return host.querySelector<HTMLElement>('[data-testid="where-to-build"]')!;
}

const rows = (list: Element) => [...list.querySelectorAll<HTMLElement>('[data-testid="wtb-row"]')];
const turns = (row: Element) => row.querySelector('.wtb-turns')?.textContent ?? null;

it('lists the fastest city first for the item', async () => {
  const { view, item, cityIds } = await fixture();
  const list = render(view, item);
  expect(rows(list).map((row) => Number(row.dataset.city))).toEqual([cityIds[1], cityIds[2], cityIds[0]]);
  expect(rows(list)[0].textContent).toContain('3 turns');
});

it('while the Royal Tomb stops every city, a row waits for it and only offers Queue', async () => {
  const { view, item, cityIds } = await fixture();
  view.actions = { ...view.actions, tomb: { working: true } } as unknown as PlayerView['actions'];
  for (const city of view.cities) for (const o of city.detail?.options ?? []) if (sameItemForTest(o.item, item)) o.turns = -1;
  const list = render(view, item);
  expect(list.querySelector('[data-testid="where-line"]')!.textContent).toBe('Your cities build nothing while you work on the Royal Tomb');
  for (const row of rows(list)) {
    expect(turns(row)).toBe('Waits for the Royal Tomb');
    expect(row.textContent).not.toContain('pauses');
    expect([...row.querySelectorAll('.wtb-act')].map((b) => b.textContent)).toEqual(['Queue here']);
  }
  // Queueing in an idle city says so in its row, though the choice sits at the head of the queue.
  const target = rows(list).find((row) => row.dataset.city === String(cityIds[1]))!;
  act(() => target.querySelector<HTMLButtonElement>('.wtb-act')!.click());
  const after = rows(list).find((row) => row.dataset.city === String(cityIds[1]))!;
  expect(after.textContent).toContain('queued #1');
  expect(after.querySelector('.wtb-act')).toBeNull();
  // The build a city was already making is not "queued": its row says what it keeps.
  const making = view.cities.find((c) => c.id === cityIds[1])!.detail!;
  making.producing = item;
  const row = rows(render(view, item)).find((r) => r.dataset.city === String(cityIds[1]))!;
  expect([...row.querySelectorAll('.wtb-what > *')].map((x) => x.textContent)).toEqual(['Waits for the Royal Tomb', '40/400 kept']);
});

it('shows a blocked city with a readable reason', async () => {
  const { view, item, cityIds } = await fixture();
  const blocked = view.cities.find((city) => city.id === cityIds[2])!;
  blocked.detail!.options = blocked.detail!.options.filter((option) => !sameItemForTest(option.item, item));
  blocked.detail!.unavailable.push({ item, cost: 400, reason: 'Build in a city with Library', production_banked: 0 });
  const list = render(view, item);
  const row = list.querySelector(`[data-city="${blocked.id}"]`)!;
  expect(row.getAttribute('data-state')).toBe('blocked');
  expect(row.textContent).toContain('Needs a Library first');
});

it('a city short of the resource names it, and offers Queue only behind another build', async () => {
  const { view, item, cityIds } = await fixture();
  for (const city of view.cities) for (const o of city.detail?.options ?? []) if (sameItemForTest(o.item, item)) Object.assign(o, { supply_need: 'Oil', resource_blocker: 'Needs 10 Oil: you have 0. Bring an Oil deposit inside your borders.' });
  const [idle, busy, waiting] = cityIds.map((id) => view.cities.find((c) => c.id === id)!.detail!);
  const market: ProductionItem = { kind: 'Building', building: 'Market' };
  Object.assign(idle, { producing: null, production_queue: [] });
  Object.assign(busy, { producing: market, production_queue: [] });
  Object.assign(waiting, { producing: market, production_queue: [item] });
  const list = render(view, item);
  expect(list.querySelector('[data-testid="where-line"]')!.textContent).toBe('No city can build it now: you need 10 Oil');
  const row = (id: number) => list.querySelector<HTMLElement>(`[data-testid="wtb-row"][data-city="${id}"]`)!;
  const acts = (id: number) => [...row(id).querySelectorAll('.wtb-act')].map((b) => b.textContent);
  expect(cityIds.map(acts)).toEqual([[], ['Queue here'], []]);
  expect(cityIds.map((id) => [...row(id).querySelectorAll('.wtb-what > *')].map((x) => x.textContent))).toEqual([['Needs 10 Oil'], ['Needs 10 Oil'], ['Needs 10 Oil', 'queued #2']]);
});

it('marks a once-per-empire building that is already being built elsewhere', async () => {
  const { view, cityIds } = await fixture();
  const item: ProductionItem = { kind: 'Building', building: 'YamRelayStation' };
  const builder = view.cities.find((city) => city.id === cityIds[0])!;
  const template = builder.detail!.options[0];
  for (const cityId of cityIds) {
    const city = view.cities.find((entry) => entry.id === cityId)!;
    city.detail!.options.push({ ...template, item, cost: 400, turns: 6, production_stored: 0 });
  }
  builder.detail!.producing = item;
  builder.detail!.production_queue = [item];
  const list = render(view, item);
  const second = list.querySelector(`[data-city="${cityIds[1]}"]`)!;
  expect(second.getAttribute('data-state')).toBe('elsewhere');
  expect(second.textContent).toContain(`Already building in ${builder.name}; one per empire`);
});

it('opens the city tile picker for a Great Work without queuing a building without a tile', async () => {
  const { view, cityIds } = await fixture();
  view.research.known.push('Philosophy');
  const item: ProductionItem = { kind: 'Building', building: 'GreatLibrary' };
  for (const cityId of cityIds) {
    const city = view.cities.find((entry) => entry.id === cityId)!;
    city.detail!.options.push({ ...city.detail!.options[0], item: { kind: 'Wonder', building: 'GreatLibrary', tile: { q: city.pos.q + 1, r: city.pos.r } }, cost: 600, turns: 8, production_stored: 0 });
  }
  const list = render(view, item);
  const action = list.querySelector<HTMLButtonElement>(`[data-city="${cityIds[1]}"] button[aria-label^="Choose tile in Second city:"]`);
  expect(action).not.toBeNull();
  expect(list.querySelector('button[aria-label^="Build here"]')).toBeNull();
  act(() => action!.click());
  expect(useGame.getState().selection).toEqual({ kind: 'city', id: cityIds[1] });
  expect(useGame.getState().orders[0]).toEqual([]);
});

it.each([
  ['Build here', 'Build here in Second city:'],
  ['Queue here', 'Queue here in Second city:'],
] as const)('%s sets the order for that city and leaves the other rows unchanged', async (_label, accessiblePrefix) => {
  const { view, item, cityIds } = await fixture();
  const list = render(view, item);
  const before = rows(list).map((row) => ({ city: row.dataset.city, turns: turns(row) }));
  const targetCity = cityIds[1];
  const target = list.querySelector<HTMLLIElement>(`[data-city="${targetCity}"]`)!;
  const action = target.querySelector<HTMLButtonElement>(`button[aria-label^="${accessiblePrefix}"]`)!;
  expect(action).not.toBeNull();
  act(() => action.click());
  const order = useGame.getState().orders[0].find((candidate) => candidate.type === 'SetProductionQueue' && candidate.city === targetCity);
  expect(order).toBeDefined();
  if (order?.type === 'SetProductionQueue') expect(order.queue).toContainEqual(item);
  expect(useGame.getState().errors[0]).toEqual([]);

  const afterRows = rows(list).map((row) => ({ city: row.dataset.city, turns: turns(row) }));
  expect(afterRows.map((row) => row.city)).toEqual(before.map((row) => row.city));
  expect(afterRows.filter((row) => row.city !== String(targetCity))).toEqual(before.filter((row) => row.city !== String(targetCity)));
});

it('the hovercard lists the cities only when they differ', async () => {
  const { view, item, cityIds } = await fixture();
  const hover = () => {
    useGame.setState({ views: [structuredClone(view)], humans: [view.me], seat: 0, orders: [[]] });
    act(() => root.render(<WhereToBuildLine item={item} />));
    return host.querySelector<HTMLElement>('[data-testid="uc-where"]')!;
  };
  expect(hover().querySelectorAll('li')).toHaveLength(cityIds.length);
  for (const city of view.cities.filter((c) => cityIds.includes(c.id))) {
    Object.assign(city.detail!.options.find((o) => sameItemForTest(o.item, item))!, { supply_need: 'Oil', resource_blocker: 'Needs 10 Oil: you have 0. Bring an Oil deposit inside your borders.' });
  }
  expect(hover().querySelector('p')!.textContent).toBe('No city can build it now: you need 10 Oil');
  expect(hover().querySelectorAll('li')).toHaveLength(0);
  // One city without it: the line names that city, so the rest would only say "Already built".
  const own = view.cities.filter((c) => cityIds.includes(c.id));
  own.forEach((city, i) => {
    city.detail!.options = city.detail!.options.filter((o) => !sameItemForTest(o.item, item));
    city.detail!.unavailable.push({ item, cost: 400, reason: i ? 'The Factory already stands in this city' : 'Build in a city with Library', production_banked: 0 });
  });
  expect(hover().querySelector('p')!.textContent).toBe(`${own[0].name} can't build it now: it needs a Library first`);
  expect(hover().querySelectorAll('li')).toHaveLength(0);
  // Two without it: the rows say which two.
  own[1].detail!.unavailable.at(-1)!.reason = 'Build in a city with Library';
  expect(hover().querySelectorAll('li')).toHaveLength(cityIds.length);
});
