import { expect, it } from 'vitest';
import { provincePattern } from './map/provinceDots';
import { productionQueue } from './orders';
import { beforeRunByHand, effectiveFocus, mayJoinProvince, mayRunByHand, FORGE, forgeAnswer, governedNote, joinLabel, joinsText, onlyGovernor, runByHandAnswer, withForge, withProvinceFocus, withRunByHand } from './provinces';
import type { Order, ProductionItem, Province } from './types';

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
