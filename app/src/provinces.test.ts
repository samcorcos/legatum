import { expect, it } from 'vitest';
import { provincePattern } from './map/provinceDots';
import { markRefusedMissions, productionQueue } from './orders';
import { beforeRunByHand, cityAfterTakeover, effectiveFocus, FORGE, forgeAnswer, governedNote, governedWallsReason, joinLabel, joinsText, mayJoinProvince, mayRunByHand, onlyGovernor, runByHandAnswer, withForge, withoutJoin, withoutMove, withProvinceFocus, withRunByHand } from './provinces';
import type { CityView, Order, PlayerView, ProductionItem, Province } from './types';

const P: Province = { id: 7, name: 'Raetia', focus: 'Food', cities: [3] };

it('says who will run a city founded on a tile', () => {
  expect(joinsText('HandRun')).toBe('You will run this city yourself.');
  expect(joinsText({ Province: { id: 1, name: 'Gallia Narbonensis' } })).toBe('Joins Gallia Narbonensis. Its governor will choose what to build.');
  expect(joinsText({ NewProvince: { name: 'Hispania' } })).toContain('Starts a new province, Hispania.');
  expect(joinsText({ NewProvince: { name: null } })).toContain('Starts a new province.');
  expect(joinLabel({ Province: { id: 1, name: 'Hispania' } })).toBe('Join Hispania');
  expect(joinLabel({ NewProvince: { name: 'Hispania' } })).toBe('Start a new province, Hispania');
  expect(joinLabel(null)).toBe('Join a province');
});

it('keeps one focus order a province, and none for the focus it already has', () => {
  const gold = withProvinceFocus([], P, 'Gold'), science = withProvinceFocus(gold, P, 'Science');
  expect(science).toEqual([{ type: 'SetProvinceFocus', province: 7, focus: 'Science' }]);
  expect(effectiveFocus(P, science)).toBe('Science');
  expect(withProvinceFocus(science, P, 'Food')).toEqual([]);
});

it('moves cities freely from the Industrial era, and only bordering ones into a free place before it', () => {
  const own = { hand_run: [1, 2, 4, 5], provinces: [P], next_name: null, replacements: [] as number[], offer: false };
  expect(mayJoinProvince({ provinces: own }, 1)).toBe(false);
  expect(mayRunByHand({ provinces: own }, [], 3)).toBe(false);
  expect(mayRunByHand({ provinces: { ...own, replacements: [3] } }, [], 3)).toBe(true);
  const later = { ...own, free_choice: true };
  expect(mayJoinProvince({ provinces: later }, 1)).toBe(true);
  expect(mayJoinProvince({ provinces: later }, 3)).toBe(false);
  expect(mayRunByHand({ provinces: later }, [], 3)).toBe(true);
  // One place was free and another city already takes it this turn.
  expect(mayRunByHand({ provinces: later }, [{ type: 'RunByHand', city: 9 }], 3)).toBe(false);
});

it('swaps two cities in one turn, and keeps the swap whole when the first is taken back', () => {
  const view = { provinces: { hand_run: [1, 2, 4, 5, 6], provinces: [P], next_name: null, replacements: [], offer: false, free_choice: true } };
  const give = (city: number): Order => ({ type: 'JoinProvince', city }), take = (city: number): Order => ({ type: 'RunByHand', city });
  expect(mayRunByHand(view, [], 3)).toBe(false);
  expect(mayRunByHand(view, [give(1)], 3)).toBe(true);
  expect(mayRunByHand(view, [give(1), take(3)], 7)).toBe(false);
  expect(withoutJoin(view, [give(1), take(3)], 1)).toEqual([]);
  // Two swaps: one place is left, so the later take-over goes. Other orders stay.
  const focus: Order = { type: 'SetProvinceFocus', province: 7, focus: 'Gold' };
  expect(withoutJoin(view, [give(1), focus, give(2), take(3), take(7)], 1)).toEqual([focus, give(2), take(3)]);
  // A place that was free anyway still holds the city taken over.
  const four = { provinces: { ...view.provinces, hand_run: [1, 2, 4, 5] } };
  expect(withoutJoin(four, [give(1), take(3)], 1)).toEqual([take(3)]);
  expect(withoutJoin(four, [take(3), give(1), take(7)], 1)).toEqual([take(3)]);
});

it('tells a refused offer from an unanswered one', () => {
  const none: Order[] = [];
  expect(runByHandAnswer(none)).toBeUndefined();
  expect(runByHandAnswer(withRunByHand(none, null))).toBeNull();
  expect(withRunByHand(withRunByHand(none, null), 3)).toEqual([{ type: 'RunByHand', city: 3 }]);
});

it('knows a queue that holds only the governor’s pick', () => {
  const pick: ProductionItem = { kind: 'Building', building: 'Library' }, city = { detail: { governed: true, producing: pick } } as never;
  expect(onlyGovernor(city, [pick])).toBe(true);
  expect(onlyGovernor(city, [pick, pick])).toBe(false);
});

it('gives neighbouring provinces different dots', () => {
  expect(new Set([0, 1, 2, 3, 4].map((id) => provincePattern(id).join())).size).toBe(5);
});

it('says what the governor’s boost adds for each faction', () => {
  const library: ProductionItem = { kind: 'Building', building: 'Library' }, grow: ProductionItem = { kind: 'Project', project: 'Grow' };
  expect(governedNote('Rome', library)).toBe('The governor chose this: +10% Production.');
  expect(governedNote('Egypt', library)).toBe('The governor chose this: +10% build progress.');
  expect(governedNote('Egypt', grow)).toBe('The governor chose this: +10% surplus Food.');
});

it('builds a Forge before a project the player chose, then goes back to it', () => {
  const project: ProductionItem = { kind: 'Project', project: 'Science' };
  const city = { id: 3, detail: { governed: false, producing: project, production_queue: [] } } as never;
  const orders = withForge([], city);
  expect(forgeAnswer(city, orders)).toBe('build');
  expect(productionQueue(orders, 3, project, [])).toEqual([FORGE, project]);
});

it('puts a focus and a declined Forge before the city you take over, whose province may end', () => {
  const taken = withRunByHand([], 3);
  expect(withProvinceFocus(taken, P, 'Gold').map((o) => o.type)).toEqual(['SetProvinceFocus', 'RunByHand']);
  expect(beforeRunByHand(taken, { type: 'DeclineForge', city: 3 }).map((o) => o.type)).toEqual(['DeclineForge', 'RunByHand']);
});

it('explains why the governor chose Walls using each faction’s own fort name', () => {
  const players = [
    { id: 0, name: 'Switzerland', faction: 'Switzerland', team: 0, alive: true },
    { id: 1, name: 'Rome', faction: 'Rome', team: 1, alive: true },
    { id: 2, name: 'Celts', faction: 'Celts', team: 2, alive: true },
    { id: 3, name: 'Germany', faction: 'Germany', team: 3, alive: true },
  ] as PlayerView['players'];
  const view = { players } as PlayerView;
  const city = (owner: number, neighbour?: number) => ({
    owner,
    detail: { governed: true, governor_walls_neighbour: neighbour },
  }) as unknown as CityView;
  expect(governedWallsReason(view, city(0, 1))).toBe('Alpine Redoubt: Rome’s land is within 4 tiles.');
  expect(governedWallsReason(view, city(1, 2))).toBe('Castrum: the Celts’ land is within 4 tiles.');
  expect(governedWallsReason(view, city(3, 1))).toBe('Walls: Rome’s land is within 4 tiles.');
  expect(governedWallsReason(view, city(3, undefined))).toBeNull();
});

it('drops the governor’s boost from a build a mission or the player takes over', () => {
  const gold: ProductionItem = { kind: 'Project', project: 'Gold' }, science: ProductionItem = { kind: 'Project', project: 'Science' };
  const yields = (g: number, food = 10) => ({ total: { food, production: 20, gold: g, science: 0 }, sources: [] });
  const city = { id: 3, owner: 0, population: 4, detail: { governed: true, producing: gold, yields: yields(11), idle_yields: yields(5), normal_speed: { yields: yields(10), turns: null },
    turns_to_complete: null, turns_to_grow: 1, food_stored: 0, growth_threshold: 9, resistance: 0 } } as unknown as CityView;
  const view = (next: ProductionItem) => ({ me: 0, missions: [{ player: 0, chapter: 7, route: 2, status: 'available', cities: [{ city: 3, next }] }] }) as unknown as PlayerView;
  const begin: Order = { type: 'PursueMission', chapter: 7, route: 2, city: 3 };
  const after = (orders: Order[], next = gold) => cityAfterTakeover(view(next), city, orders).detail!;
  expect(after([])).toBe(city.detail);
  // The Mongols’ tank brigade, begun where the governor already runs its Gold project.
  expect(after([begin])).toMatchObject({ governed: false, producing: gold, yields: yields(10), turns_to_grow: 5 });
  expect(after([begin], science)).toBe(city.detail);
  expect(after([{ ...begin, city: 4 }])).toBe(city.detail);
  // Run by hand, the governor's project ends and the city waits for a choice.
  expect(after([{ type: 'RunByHand', city: 3 }])).toMatchObject({ governed: false, producing: null, yields: yields(5) });
  expect(after([{ type: 'RunByHand', city: null }])).toBe(city.detail);
  // A mission that begins there first owns the project, so it goes on.
  for (const both of [[begin, { type: 'RunByHand', city: 3 }], [{ type: 'RunByHand', city: 3 }, begin]] as Order[][])
    expect(after(both)).toMatchObject({ governed: false, producing: gold, yields: yields(10) });
});

it('keeps the governor’s boost and finishing time when a mission that wants its build is refused', () => {
  const yields = (production: number) => ({ total: { food: 8, production, gold: 2, science: 0 }, sources: [] });
  const city = { id: 3, owner: 0, population: 3, detail: { governed: true, producing: FORGE, yields: yields(22), normal_speed: { yields: yields(20), turns: 9 }, turns_to_complete: 8, food_stored: 0, growth_threshold: 9, resistance: 0 } } as unknown as CityView;
  const view = { me: 0, missions: [{ player: 0, chapter: 7, route: 2, status: 'available', cities: [{ city: 3, next: FORGE }] }] } as unknown as PlayerView;
  const begin: Order[] = [{ type: 'PursueMission', chapter: 7, route: 2, city: 3 }];
  const says = (orders: Order[]) => { const d = cityAfterTakeover(view, city, orders).detail!; return [d.governed, d.yields.total.production, d.turns_to_complete]; };
  expect(says([])).toEqual([true, 22, 8]);
  expect(says(begin)).toEqual([false, 20, 9]);
  expect(says(markRefusedMissions(begin, [{ index: 0, message: 'No' }]))).toEqual([true, 22, 8]);
});

it('hands over each of two cities taken in one turn, and undoes them one at a time', () => {
  const y = { total: { food: 8, production: 5, gold: 2, science: 0 }, sources: [] };
  const at = (id: number) => ({ id, owner: 0, population: 3, detail: { province: 1, governed: true, producing: FORGE, governor_next: FORGE, yields: y, normal_speed: { yields: y, turns: 9 }, turns_to_complete: 8, food_stored: 0, growth_threshold: 9, resistance: 0 } }) as unknown as CityView;
  const view = { me: 0, missions: [] } as unknown as PlayerView, both: Order[] = [{ type: 'RunByHand', city: 3 }, { type: 'RunByHand', city: 4 }];
  const governed = (orders: Order[]) => [3, 4].map((id) => { const d = cityAfterTakeover(view, at(id), orders).detail!; return [d.governed, d.province, d.turns_to_complete]; });
  const governor = [true, 1, 8], yours = [false, undefined, 9];
  expect(governed(both)).toEqual([yours, yours]);
  expect(governed(withoutMove(both, 'RunByHand', 3))).toEqual([governor, yours]);
  expect(governed(withoutMove(both, 'RunByHand', 4))).toEqual([yours, governor]);
});
